# `rt2`: a thread-per-core executor for spawn, wake, timers, and sockets

`rt2` is a from-scratch, single-threaded async runtime behind the cargo feature `rt2` (off by default, so the default binary stays unchanged). The core is a slab, an intrusive run queue, index wakers, a cross-thread inbox, `spawn` / `JoinHandle`, and `block_on`. Timers (`sleep`) and TCP (`TcpListener` / `TcpStream`) sit on the same owner loop. The latency harness runs `spawn`, `wake`, `timer1ms`, and `echo64` on it, and the throughput harness `echo64r` and `echo4kr`. `fanout64` and `uneven` still exit 2.

The study workloads this runtime is built for:

- `spawn`: `spawn(async {}).await`
- `wake`: a notifier thread wakes a task through `event_listener`
- `timer1ms`: lateness of `sleep(1 ms)` past `t + d`; an early fire counts as 0 and is flagged
- `echo64`: client write, server read, server write, client read, both tasks on one thread, kernel TCP

The design target is the build plan of 2026-12-19: no mutex, no `Vec` per batch, no `Box` per task where the future fits in the slot, no `Rc` join cell, and no `epoll_wait(0)` on the spawn path. While the owner spins, a timer fire is an `Instant` compare and a socket wait is a direct non-blocking call.

## Structure

One `Runtime` owns one core. The thread that calls `block_on` is the owner. Tasks never migrate.

```
owner thread                          any other thread
------------                          ----------------
block_on loop                         waker.wake()
  take up to 1024 remote wakes          pack (generation, index)
  fire up to 64 due timers              inbox.push
  poll up to 64 queued tasks            ready = true
  poll main if it was woken             if parked: eventfd write
  64 units of work since the last
    look: look at the sockets
  nothing to run: spin, or park
```

Every kind of work has a bounded share of a trip, in all three idle modes, so none can shut out another. A unit is one poll, four socket calls or sleeps inside a poll, one fired timer or 16 remote wakes, and a trip counts as one more even if it did nothing. The count starts again only after a real look at the sockets: a deadline that is always due brings the loop round without a wait, and that must not count as a look. `src/rt2/fair_tests.rs` measures the longest gap under very short sleeps, many ready tasks, a busy connection, remote wakes and all of them together: at most 128 polls or timers.

Within one poll a task may complete 128 socket calls, sleeps and children that ran inside it. After that it goes to the back of the queue, also if its socket has more to give or its sleeps are over at once. Code that never waits for anything of `rt2` still keeps the core for as long as it runs, as on every cooperative runtime.

`ARL_KNOBS` for the harness arm: `{"idle":"never_park"|"park"|"prewake","pin_core":N,"prewake_us":N,"direct_sockets":N,"read_ahead":true|false}`. Unknown keys exit 2. Default idle is `never_park`. `prewake_us` goes only with `idle: "prewake"` (default 300, range 1..=100000), `direct_sockets` only with `never_park` (default 8).

## Slab

Tasks live in a slab: a `Vec` that grows only when every slot is live, and never shrinks. Each slot is a `Box`, so growing the `Vec` does not move a future that is being polled. The million spawn+await test checks that capacity stays at the first high-water mark once slots are reused.

Each slot holds the future, then the output, inline in 256 bytes aligned to 16 (the largest size class in the plan). A type that does not fit is boxed for that task only. Join output and the joiner waker live in the same slot. `JoinHandle` is `(index, generation)`.

This is the header layout of the `async-task` crate, without the reference count: state, generation, vtable, inline body. `async-task` boxes every task; `rt2` keeps the body in the slot.

Dropping the runtime drops every unfinished future or unread output exactly once, then bumps the generation so a leftover waker does nothing.

## Run queue

The ready queue is an intrusive FIFO of slot indices. The `next` link lives in the slot. Push and pop are plain writes on the owner thread: no lock, no allocation, no atomic. A `queued` flag stops a double enqueue. The flag is cleared *before* the poll, so a wake that lands during the poll can re-queue the slot (the same lost-wakeup rule as `src/tpc.rs`).

The task that `spawn` just added is remembered as `fresh`. If its spawner awaits the handle before anything else is queued, the child runs right there, inside `JoinHandle::poll`, instead of going through the queue. It keeps its place in the order otherwise. A child runs there only while its chain is less than 64 deep and less than 64 KB of stack is in use since `block_on`; otherwise it is queued. So recursion does not use up the stack, however much each level puts on it. Each such child also counts against the 128 calls of its spawner's poll, so a loop of spawn and await cannot hold the core.

## Wakers

A waker carries `(runtime id, generation, slot index)` packed into the `RawWaker` data word: index in the low 32 bits, generation in the next 24, runtime id in the top 8. Clone copies that word. Drop is a no-op. There is no `Arc` and no refcount.

The runtime id is what lets a wake from another thread find the inbox. Index and generation are the identity the slot checks. A stale waker after slot reuse sees a generation mismatch and does nothing. A waker cloned and woken after its task finished is the same check.

On the owner thread, `wake` reads a thread-local "am I the owner of this runtime" and pushes to the local queue with no atomics. That is the glommio executor rule: the local path never touches a shared queue.

`block_on`'s own future uses the reserved index `u32::MAX` and generation 0. A remote wake of that future is how the `wake` workload resumes after `event_listener::notify`.

## Cross-thread inbox

A wake from another thread cannot touch the slab: the owner may grow it. The remote path pushes `(generation, index)` to a bounded MPSC inbox and sets one `ready` flag. The owner loads that flag every loop while spinning (a plain load on x86). The inbox is a Vyukov bounded queue: each cell is an `AtomicUsize` sequence and an `UnsafeCell` payload, the same shape as `crossbeam_queue::ArrayQueue`, written here with no extra crate.

When the owner is parked (`idle=park` or `idle=prewake`), the remote wake also writes the eventfd (Linux, through `libc`, already a dependency). The owner waits in `epoll_wait`. `never_park` never enters the kernel on this path.

The park/wake handshake uses `SeqCst` on `parked` and on every operation of the `ready` flag (`set`, `take`, `load`). The owner stores `parked`, then loads `ready`; a producer stores `ready`, then loads `parked`. With both pairs `SeqCst`, at least one side sees the other, so a wake cannot land between the idle check and the wait (the store-buffering case that Release/Acquire alone would allow). The inbox itself uses Release/Acquire on its cell sequence numbers, as `crossbeam_queue::ArrayQueue` does.

## Slot lifetime and handles

A slot whose index is still linked in the run queue is never freed: a task that wakes itself and finishes in the same poll leaves a stale queue entry, and freeing the slot would cut the queue there. The slot is marked `pending_free` and freed when `pop` hands that entry out. A `JoinHandle` carries a per-runtime unique id: polling it on another runtime panics, dropping it there does nothing. It is `!Send`. `block_on` restores the previous thread-local runtime pointer when it returns, so a nested `block_on` hands back its outer runtime and no pointer outlives the call. Generations are 24 bits: a waker or handle aliases a slot only after 2^24 reuses of that one slot.

## Timers

`rt2::sleep(d)` and `rt2::sleep_until(t)` hold an `Instant` deadline. On Linux, `Instant` is `CLOCK_MONOTONIC`. A TSC clock is not used: it would change the harness and needs approval.

Live timers sit in slots, their deadlines in a binary heap, so arming and firing cost O(log n) and the next deadline is one look at the top. Dropping a `Sleep` frees its slot and leaves the heap entry, which matches no live timer any more; such entries are swept when they outnumber the live ones four to one. That fits timeouts, which are nearly always cancelled. A timer is named by a number that is never reused, so a late cancel cannot hit another timer. A `Sleep` reads the clock again before it returns, so it is never early. The clock is read only while a timer is set.

`idle: park` sets a `CLOCK_MONOTONIC` timerfd to the earliest deadline, if it is not set to that already, and sleeps in `epoll_wait`. `idle: prewake` sleeps until `deadline - prewake_us`, then spins, and serves the sockets while it does.

## Sockets

`TcpListener` and `TcpStream` are non-blocking from the first call. `bind` takes an IP address and a port and refuses a host name, because looking one up would block the core.

The runtime reaches its sockets in one of two ways:

- **Direct**, for a spinning runtime with at most `direct_sockets` of them open. On every idle turn each waiting task makes its call again. There is no epoll between the kernel's receive queue and the task, which is the shortest way for a handful of feeds.
- **Epoll**, in every other case. Each socket is registered once, edge-triggered. Its readiness is cached, so a call that would only say `WouldBlock` is not made, and a read that returned less than it asked for counts as having emptied the socket. One `epoll_wait` covers every socket: with a zero timeout while spinning, blocking when parked.

A spinning runtime starts direct and changes to epoll for good when one socket too many is opened. The cost of direct mode is one failed call for each socket on each turn, which is why it has a limit.

The peer's close can come in the same event as its last bytes. It is remembered apart from readiness, so the short read that takes those bytes does not hide the end of the stream.

A task may complete 128 socket calls in one poll. After that it is queued again behind the others, so a connection with endless input cannot keep the core. Tokio has the same limit, with the same number.

### `read_ahead`

On by default. A read hands the kernel two buffers in one `readv`: the caller's, and behind it a spare one of 32 KB that belongs to the runtime. What the caller asked for is written where it belongs, and what had arrived behind it is served to the next reads without a call.

- One message at a time costs what it did: one call, one copy. The read comes back short, so the runtime also knows that the socket is empty.
- A stream holds a buffer only while it has unread bytes in it. Idle connections cost no memory, and a stream is at most 32 KB ahead of its caller, so a slow reader still pushes back on its peer.
- Reads from the buffer count toward the 128 calls of a poll.
- A read that is given up loses nothing: the bytes belong to the stream before the caller sees them.
- Every write is still a call of its own.

A socket belongs to the runtime that opened it. Using it on another one is an error, not a hang, and it may be dropped anywhere on its thread, also after its runtime. The eventfd and the timerfd are registered edge-triggered too, so nothing has to read them after a park.

Wakers are cloned, woken and dropped only while no state of the runtime is borrowed, because a waker that is not `rt2`'s own can run any code when that happens.

## `spawn` and `block_on`

`spawn(fut)` takes a free slot (or grows the slab), writes the future, pushes the index, and returns a `JoinHandle`. Awaiting the handle returns the output, and runs the child on the spot if it is still `fresh`. Dropping the handle detaches the task: it still runs, and the output is dropped when the task finishes.

`block_on` pins the caller future, polls it as the main task, and runs the loop until that future is ready. Unfinished spawned tasks stay in the slab until the runtime is dropped.

Pinning (`pin_core`) uses `core_affinity`, already a dependency. A failed pin refuses to run: `Runtime::try_with_config` returns an error (the harness arm prints it and exits 2); `with_config` panics.

## Around the loop

What a program needs besides tasks, timers and sockets. None of this adds a dependency.

- `timeout`, `timeout_at`, `select`, `join`, `join_all`. A future that loses is dropped before the caller goes on; to keep it, lend it (`select(&mut a, b)`). `select` always asks its first future first.
- `channel(capacity)`: bounded, from any thread into the runtime. `try_send` never blocks and gives the value back when the channel is full. The values go through `crossbeam_queue::ArrayQueue`; a mutex guards only the receiver's waker, and only when the receiver has to wait. After 128 values in a row `recv` lets the other tasks and the sockets run first.
- `Shutdown`: one stop signal for the program, given from any thread or by SIGINT and SIGTERM (`Shutdown::on_signals`). Tasks wait for it next to their work and end in their own way; the main future joins them with a time limit.
- `resolve`, `connect_host`, `on_helper_thread`: a host name is looked up on a helper thread, because `getaddrinfo` blocks. A new thread inherits the CPU set of its parent, which for a pinned runtime is the one hot core, so helpers are moved to the other CPUs that the process started with. `connect_host` tries the addresses one after the other, each with a time limit; there is no race between IPv4 and IPv6.

## Network clients (feature `rt2-net`)

A feature of its own on top of `rt2`, so that the measured `rt2` binary stays as it is. `httparse`, `sha1` and `webpki-roots` become direct dependencies; all three were in `Cargo.lock` before.

- **TLS** (`rt2::tls`): `rustls` with `ring`, TLS 1.2 and 1.3. The certificate is always checked, against Mozilla's roots or against roots that the caller gives. There is no switch to turn that off. `rustls` 0.23.48 marks its `ring` provider as deprecated because it has no post-quantum key exchange.
- **HTTP** (`rt2::http`): one `GET` on a connection of its own, for a snapshot next to a stream. Bodies with a length, in chunks, or until the end of the stream. Limits for size and time. No redirects, no compression, no reuse of connections.
- **WebSocket** (`rt2::ws`): RFC 6455 as a client, without extensions, so without compression. Pings are answered, fragments are joined, sizes are limited before a payload is read, UTF-8 is checked, and closing is a handshake with a time limit. Every future can be dropped at any point without losing a byte, so `next` works inside `select` and `timeout`.
- **Coming back** (`ws::Reconnector`, `Backoff`): waits double up to a limit, half of each is random. They start small again only after a connection that lived for 30 s. A `Retry-After` of the server is followed, up to 5 minutes.

A TLS handshake runs on the runtime's thread, so while one connection comes back the others wait for its signature checks. How long that takes has not been measured.

## Exchange feeds (feature `rt2-net`)

`rt2::feeds` turns the public market data of an exchange into one kind of order book and one kind of trade. Market data only: nothing in it can log in, sign or place an order.

An `Adapter` is what differs between exchanges: address, subscriptions, and how a message changes a book. `feeds::run` is the same for all: connect, subscribe, notice gaps and silence, start over. One `run` is one task, so several exchanges share a core.

| Exchange | Book | How a loss is noticed | New snapshot |
|---|---|---|---|
| Coinbase (Advanced Trade) | whole book, then changes | every message has a number, one count per connection | subscribe again |
| Kraken (spot, v2) | 25 levels, then changes | CRC-32 of the best ten levels in every message | subscribe again |
| Binance.US | changes only, numbered; snapshot over HTTPS | numbers have to follow each other | fetch again |
| Hyperliquid | best bid and ask, whole in every message | cannot lose a change, only fall silent | subscribe again |

- **A book out of sync is empty.** Only a snapshot brings it back, so an old price cannot be read by mistake.
- **Silence.** No message at all for 15 s, not even the answer to our ping, ends the connection. A book without a change for 60 s is out of sync and asked for again, even while heartbeats arrive. Both limits are settings (`Timing`); the second one has to be longer than the quietest symbol's pause.
- **Gaps.** The book is emptied, the user is told, and a new snapshot is asked for. More than five gaps within a minute end the connection, and the waits of the reconnect apply.
- **Numbers** are exact: whole numbers of 10^-12, never floats. A number that does not fit is an error, not a rounded value.
- **A message that is not as documented** ends the connection, because a change may be lost.
- **Trades** from before the subscription are left out. Trades during a gap or a reconnect are lost, and the events `Gap` and `Disconnected` say when that can be.

Three things the documentation does not say, or says differently, seen on 2026-12-23: Coinbase counts its messages per connection, not per product. Coinbase's snapshot of BTC-USD has 4.2 MB, which the one core has to parse before it does anything else. Hyperliquid's `l2Book` came only every 17 s, so the adapter uses `bbo`.

`cargo run --release --example rt2_feeds --features rt2-net` prints the best bid and ask of BTC and ETH on all four. `tests/rt2_feeds_live.rs` looks at each real exchange for 20 s and is ignored in a normal test run.

## What this step does not do

There is no work stealing, no `Send` bound on spawned futures, no LIFO slot, no io_uring and no TSC deadline. A task cannot be aborted from outside: it waits for `Shutdown` next to its work, or it is dropped with the runtime. `fanout64` and `uneven` stay refused.

## References

- **Glommio executor.** Thread-per-core, `!Send` tasks, local run queue, owner-thread wake without a shared queue. `rt2` follows that shape.
- **Glommio timer and `spin_before_park`.** Glommio keeps timers on the executor and can spin for a configured window before parking, so a nearby deadline does not pay a full idle-state exit. `rt2`'s `prewake` is that idea with an explicit `prewake_us` guard: park until `deadline - prewake_us`, then spin on `Instant`.
- **Monoio timerfd driver.** Monoio can drive timers from a `CLOCK_MONOTONIC` timerfd. `rt2` arms the same kind of fd with `TFD_TIMER_ABSTIME` when `idle` is `park` or `prewake`, and still confirms the fire with `Instant::now()`.
- **Tokio and `mio` readiness.** Edge-triggered registration, cached readiness, clearing it after a short read, and remembering the peer's close apart from it are how Tokio drives epoll; an eventfd registered edge-triggered and never read is `mio`'s waker. The ideas are used, no code was copied (both are MIT).
- **Tokio LIFO slot and local queue.** Tokio's current-thread and multi-thread schedulers keep a local FIFO and a LIFO slot for the just-woken task. `rt2` takes the local FIFO, and `fresh` in place of the LIFO slot: it never changes the order in which tasks run unless the spawner is waiting for the child. The limit of 128 calls per poll is Tokio's cooperative budget.
- **`async-task` header layout.** State, vtable, and the future/output body in one allocation. `rt2` puts that header in a slab slot and drops the reference count: the waker is an index and a generation.
- **Crossbeam / Vyukov MPSC.** Bounded queue with a sequence counter per cell, Release/Acquire publication, single consumer. Used for the remote inbox so a cross-thread wake does not take a mutex (`mini` takes one) and does not allocate a node.
- **`tungstenite` and `fastwebsockets`.** One state machine that reads, answers pings and flushes in the same call, limits for message and backlog (tungstenite); a message that came in one frame is a view of the read buffer (fastwebsockets). Written from RFC 6455, no code copied (MIT or Apache-2.0, and Apache-2.0).
- **`tokio-rustls`.** The shape of driving `rustls` with non-blocking calls that report `WouldBlock`. No code copied (MIT or Apache-2.0).
- **NautilusTrader.** The waits start over only after a connection has proved stable; Binance's changes are kept until a snapshot fits; Coinbase's numbers are checked once per connection, and a hole puts every book out of sync. Ideas only: its code is LGPL-3.0, and none of it is here.

## Checks that are not in `local-checks.sh`

- The core, the timers and the panic hook under Miri: `MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly miri test --features rt2 --lib rt2` and the same with `--test rt2 --test rt2_timer --test rt2_panic_hook`. Miri knows no timerfd, so tests that park are skipped, and it is not used for the sockets.
- The sockets and the timers under AddressSanitizer: `RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=0 cargo +nightly test --features rt2 --target <host triple> --test rt2_net --test rt2_timer`. Leak detection is off because some tests keep sockets on purpose.

A panic in a task or in a waker of another library leaves `block_on`, and the runtime can be used again: the other wakes of the same batch are made first. A task that panicked is never polled again, and awaiting its handle panics too, so nobody waits for it without end.

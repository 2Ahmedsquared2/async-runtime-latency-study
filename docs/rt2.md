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

`ARL_KNOBS` for the harness arm: `{"idle":"never_park"|"park"|"prewake","pin_core":N,"prewake_us":N,"direct_sockets":N,"read_ahead":true|false,"batch_io":true|false}`. Unknown keys exit 2. Default idle is `never_park`. `prewake_us` goes only with `idle: "prewake"` (default 300, range 1..=100000), `direct_sockets` only with `never_park` (default 8).

## Slab

Tasks live in a slab: a `Vec` that grows only when every slot is live, and never shrinks. Each slot is a `Box`, so growing the `Vec` does not move a future that is being polled. The million spawn+await test checks that capacity stays at the first high-water mark once slots are reused.

Each slot holds the future, then the output, inline in 256 bytes aligned to 16 (the largest size class in the plan). A type that does not fit is boxed for that task only. Join output and the joiner waker live in the same slot. `JoinHandle` is `(index, generation)`.

This is the header layout of the `async-task` crate, without the reference count: state, generation, vtable, inline body. `async-task` boxes every task; `rt2` keeps the body in the slot.

Dropping the runtime drops every unfinished future or unread output exactly once, then bumps the generation so a leftover waker does nothing.

## Run queue

The ready queue is an intrusive FIFO of slot indices. The `next` link lives in the slot. Push and pop are plain writes on the owner thread: no lock, no allocation, no atomic. A `queued` flag stops a double enqueue. The flag is cleared *before* the poll, so a wake that lands during the poll can re-queue the slot (the same lost-wakeup rule as `src/tpc.rs`).

The task that `spawn` just added is remembered as `fresh`. If its spawner awaits the handle before anything else is queued, the child runs right there, inside `JoinHandle::poll`, instead of going through the queue. It keeps its place in the order otherwise. Chains of such children are limited to 64 deep, after which they are queued, so recursion does not use up the stack. Each such child also counts against the 128 calls of its spawner's poll, so a loop of spawn and await cannot hold the core.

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

### `batch_io`

Off by default. The stream also reads ahead, and it also holds a small write back while it still has unread input in hand. Requests that arrived together are then answered with one call as well. Three rules keep this from costing latency:

- a write with no input left in hand goes out at once, so a single message is never held;
- what is held goes out at the latest when the task's poll ends, and there is no timer;
- at most 64 KB are held, and a write that finds no room waits for the socket.

This is not Nagle's algorithm: it needs no acknowledgement from the peer, and `TCP_NODELAY` can stay on. The price is that `write_all` may return before the kernel has the bytes. A failure then shows up in the next call, `flush` waits until they are out, and a dropped stream still sends what it accepted.

The study's servers write once per message (`tests/tput_echo_std.rs`), because a server that answers several with one write does less work for each. So the throughput server of `rt2` has it off, and a run with it on is a setup of its own, like a run with `TCP_NODELAY` off.

A socket belongs to the runtime that opened it. Using it on another one is an error, not a hang, and it may be dropped anywhere on its thread, also after its runtime. The eventfd and the timerfd are registered edge-triggered too, so nothing has to read them after a park.

Wakers are cloned, woken and dropped only while no state of the runtime is borrowed, because a waker that is not `rt2`'s own can run any code when that happens.

## `spawn` and `block_on`

`spawn(fut)` takes a free slot (or grows the slab), writes the future, pushes the index, and returns a `JoinHandle`. Awaiting the handle returns the output, and runs the child on the spot if it is still `fresh`. Dropping the handle detaches the task: it still runs, and the output is dropped when the task finishes.

`block_on` pins the caller future, polls it as the main task, and runs the loop until that future is ready. Unfinished spawned tasks stay in the slab until the runtime is dropped.

Pinning (`pin_core`) uses `core_affinity`, already a dependency. A failed pin refuses to run: `Runtime::try_with_config` returns an error (the harness arm prints it and exits 2); `with_config` panics.

## What this step does not do

There is no work stealing, no `Send` bound on spawned futures, no LIFO slot, no io_uring, no TSC deadline, no DNS lookup and no TLS. `fanout64` and `uneven` stay refused.

## References

- **Glommio executor.** Thread-per-core, `!Send` tasks, local run queue, owner-thread wake without a shared queue. `rt2` follows that shape.
- **Glommio timer and `spin_before_park`.** Glommio keeps timers on the executor and can spin for a configured window before parking, so a nearby deadline does not pay a full idle-state exit. `rt2`'s `prewake` is that idea with an explicit `prewake_us` guard: park until `deadline - prewake_us`, then spin on `Instant`.
- **Monoio timerfd driver.** Monoio can drive timers from a `CLOCK_MONOTONIC` timerfd. `rt2` arms the same kind of fd with `TFD_TIMER_ABSTIME` when `idle` is `park` or `prewake`, and still confirms the fire with `Instant::now()`.
- **Tokio and `mio` readiness.** Edge-triggered registration, cached readiness, clearing it after a short read, and remembering the peer's close apart from it are how Tokio drives epoll; an eventfd registered edge-triggered and never read is `mio`'s waker. The ideas are used, no code was copied (both are MIT).
- **Tokio LIFO slot and local queue.** Tokio's current-thread and multi-thread schedulers keep a local FIFO and a LIFO slot for the just-woken task. `rt2` takes the local FIFO, and `fresh` in place of the LIFO slot: it never changes the order in which tasks run unless the spawner is waiting for the child. The limit of 128 calls per poll is Tokio's cooperative budget.
- **`async-task` header layout.** State, vtable, and the future/output body in one allocation. `rt2` puts that header in a slab slot and drops the reference count: the waker is an index and a generation.
- **Crossbeam / Vyukov MPSC.** Bounded queue with a sequence counter per cell, Release/Acquire publication, single consumer. Used for the remote inbox so a cross-thread wake does not take a mutex (`mini` takes one) and does not allocate a node.

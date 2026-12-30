# `rt2`: a thread-per-core executor for spawn, wake, timers, and sockets

`rt2` is a from-scratch, single-threaded async runtime behind the cargo feature `rt2` (off by default, so the default binary stays unchanged). The core is a slab, an intrusive run queue, index wakers, a cross-thread inbox, `spawn` / `JoinHandle`, and `block_on`. Timers (`sleep`) and TCP (`TcpListener` / `TcpStream`) sit on the same owner loop. The latency harness runs `spawn`, `wake`, `timer1ms`, and `echo64` on it, and the throughput harness `echo64r` and `echo4kr`. `fanout64` and `uneven` still exit 2.

The study workloads this runtime is built for:

- `spawn`: `spawn(async {}).await`
- `wake`: a notifier thread wakes a task through `event_listener`
- `timer1ms`: lateness of `sleep(1 ms)` past `t + d`; an early fire counts as 0 and is flagged
- `echo64`: client write, server read, server write, client read, both tasks on one thread, kernel TCP

The design target is the build plan of 2026-12-19: no mutex, no `Vec` per batch, no `Box` per task where the future fits in the slot, no `Rc` join cell, and no `epoll_wait(0)` on the spawn path. While the owner spins, a timer fire is an `Instant` compare. With `idle: never_park` a socket wait is a direct non-blocking call as long as no more than `direct_sockets` sockets have been open at once.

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

Every kind of work has a bounded share of a trip, in all three idle modes, so none can shut out another. A unit is one poll, four socket calls or sleeps inside a poll (or 16 reads from the runtime's own buffer), one fired timer or 16 remote wakes, and a trip counts as one more even if it did nothing. The count starts again only after a real look at the sockets: a deadline that is always due brings the loop round without a wait, and that must not count as a look. `src/rt2/fair_tests.rs` measures the longest gap under very short sleeps, many ready tasks, a busy connection, reads from a buffer that is never empty, remote wakes and all of them together: at most 128 polls or timers.

A task that wakes itself runs once a trip: it waits in a second list, which goes behind the rest of the queue when the polls of the trip are over. The main future has its turn first if it was woken. So beside up to 64 tasks that yield without end, each of them runs once between two polls of a main future that does the same; with more of them, it has its turn after 64 polls. A task that another task wakes, for example over a channel, runs in the same trip as long as that has fewer than 64 polls, so two tasks can pass messages to and fro without a poll of the main future in between. That does not hold for a task that has already woken itself in this trip: it keeps its place in the second list, whoever wakes it after that. So a task that yields after every message it receives takes one message for each poll of the main future, and if more than one is sent in a trip they pile up.

The other side of this: a task that yields beside a main future that reads without end runs once for each full share of that future, not up to 64 times. And beside two tasks that keep waking each other it runs once in 64 polls, where it would have every second one in a single queue. It is never shut out: it waits for the rest of its trip, at most 63 polls, and one poll of each task that is still queued then. Tokio's scheduler for one thread keeps the two apart as well, but only for its `yield_now`, which is put off until the round of 61 polls is over. A task that wakes itself in another way can run again in the same round there.

Within one poll a task may complete 128 socket calls, sleeps, channel receives and children that ran inside it. A read that is served from the runtime's buffer counts as a quarter of a call. After that it goes to the back of the queue, also if its socket has more to give or its sleeps are over at once. Code that never waits for anything of `rt2` still keeps the core for as long as it runs, as on every cooperative runtime.

`ARL_KNOBS` for the harness arm: `{"idle":"never_park"|"park"|"prewake","pin_core":N,"prewake_us":N,"direct_sockets":N,"read_ahead":true|false}`. Unknown keys exit 2. Default idle is `never_park`. `prewake_us` goes only with `idle: "prewake"` (default 300, range 1..=100000), `direct_sockets` only with `never_park` (default 8).

## Slab

Tasks live in a slab: a `Vec` that grows only when every slot is live, and never shrinks. Each slot is a `Box`, so growing the `Vec` does not move a future that is being polled. The million spawn+await test checks that capacity stays at the first high-water mark once slots are reused.

Each slot holds the future, then the output, inline in 256 bytes aligned to 16 (the largest size class in the plan). A type that does not fit is boxed for that task only. Join output and the joiner waker live in the same slot. `JoinHandle` is `(index, generation)`.

This is the header layout of the `async-task` crate, without the reference count: state, generation, vtable, inline body. `async-task` boxes every task; `rt2` keeps the body in the slot.

Dropping the runtime drops every unfinished future or unread output exactly once, then takes the runtime out of the registry. A `Drop` that runs there may spawn a task, which is dropped in the next round. After 16 rounds the runtime gives up: it writes to stderr how many tasks are left and leaks them, with any sockets in them. Their memory is not freed, because a future that was polled may have pointers to itself elsewhere. The limit also cuts off a chain of more than 16 that would have come to an end. Tokio instead drops a task that is spawned during its shutdown on the spot. A leftover waker finds no runtime there and does nothing. Runtime ids are reused, so if a later runtime has the same id by then, each wake through such a waker can cause one poll too many in it, which a future has to allow for anyway.

## Run queue

The ready queue is an intrusive FIFO of slot indices. The `next` link lives in the slot. Push and pop are plain writes on the owner thread: no lock, no allocation, no atomic. A `queued` flag stops a double enqueue. The flag is cleared *before* the poll, so a wake that lands during the poll can re-queue the slot (the same lost-wakeup rule as `src/tpc.rs`).

The task that `spawn` just added is remembered as `fresh`. If its spawner awaits the handle before anything else is queued, the child runs right there, inside `JoinHandle::poll`, instead of going through the queue. It keeps its place in the order otherwise. A child runs there only while its chain is less than 64 deep and less than 64 KB of stack is in use since `block_on`; otherwise it is queued. So recursion does not use up the stack, however much each level puts on it. Each such child also counts against the 128 calls of its spawner's poll, so a loop of spawn and await cannot hold the core. In such a loop one child in 129 therefore goes through the queue: its await finds the share used up, and the spawner is polled again after that child. With nothing else to run, the runtime looks at the sockets after every second such poll: a poll with 128 children counts 33 units of work, and the look comes at 64. It looks at the timers before each of these polls if the spawner is the main future, and before every second one if it is a spawned task. A `spawn` figure of `rt2` is a mix of the two paths, 128 to 1. The queued one is under 1% of the samples, so it hardly shows at p99 and does at p99.9.

The stack in use is read from the address of a local variable. That is the thread's stack in every ordinary build. AddressSanitizer by default moves such variables to a "fake stack" of its own (`detect_stack_use_after_return`), where the address says nothing about depth: measured on this code, the address moved on with every await while the stack pointer stayed where it was, and the 64 KB rule sent most children through the queue. That is still correct, but it is not the path an ordinary build takes, and there only the 64 levels bound the recursion. So a sanitizer run of `rt2` sets `detect_stack_use_after_return=0`, as in the command below. Miri gives every local its own address too, and the stack rule is off there.

The 64 KB are counted from a point in `block_on`'s own frame, and the main future can lie between that point and its polls. With a main future of more than 64 KB no child of the main task runs on the spot: 1,000 children took 1,001 polls with a 200 KB main future, and 8 with one of 48 KB. The results are the same. Box a main future that large.

For measurements the shortcut is another path than the one `spawn` took before it. Registration A22, point 9, says so: no `spawn` sample of an earlier `rt2` is used or pooled with one of this.

## Wakers

A waker carries `(runtime id, generation, slot index)` packed into the `RawWaker` data word: index in the low 32 bits, generation in the next 24, runtime id in the top 8. Clone copies that word. Drop is a no-op. There is no `Arc` and no refcount.

The runtime id is what lets a wake from another thread find the inbox. Index and generation are the identity the slot checks. A stale waker after slot reuse sees a generation mismatch and does nothing. A waker cloned and woken after its task finished is the same check.

On the owner thread, `wake` reads a thread-local "am I the owner of this runtime" and pushes to the local queue with no atomics. That is the glommio executor rule: the local path never touches a shared queue.

`block_on`'s own future uses the reserved index `u32::MAX` and generation 0. A remote wake of that future is how the `wake` workload resumes after `event_listener::notify`.

## Cross-thread inbox

A wake from another thread cannot touch the slab: the owner may grow it. The remote path pushes `(generation, index)` to a bounded MPSC inbox and sets one `ready` flag. The owner loads that flag every loop while spinning (a plain load on x86). The inbox is a Vyukov bounded queue: each cell is an `AtomicUsize` sequence and an `UnsafeCell` payload, the same shape as `crossbeam_queue::ArrayQueue`, written here with no extra crate.

When the owner is parked (`idle=park` or `idle=prewake`), the remote wake also writes the eventfd (Linux, through `libc`, already a dependency). The owner waits in `epoll_wait`. `never_park` never enters the kernel on this path.

The park/wake handshake uses `SeqCst` on `parked` and on every operation of the `ready` flag (`set`, `take`, `load`). The owner stores `parked`, then loads `ready`; a producer sets `ready`, then loads `parked`. With both pairs `SeqCst`, at least one side sees the other, so a wake cannot land between the idle check and the wait (the store-buffering case that Release/Acquire alone would allow). `set` is a swap and not a store: when two threads set the flag before the owner takes it, the owner reads only the second one's value, and with a store it would not have to see what the first one wrote. The inbox itself uses Release/Acquire on its cell sequence numbers, as `crossbeam_queue::ArrayQueue` does.

## Slot lifetime and handles

A slot whose index is still linked in the run queue is never freed: a task that wakes itself and finishes in the same poll leaves a stale queue entry, and freeing the slot would cut the queue there. The slot is marked `pending_free` and freed when `pop` hands that entry out. A `JoinHandle` carries a per-runtime unique id: polling it on another runtime panics, dropping it there does nothing. It is `!Send`. `block_on` restores the previous thread-local runtime pointer when it returns, so a nested `block_on` hands back its outer runtime and no pointer outlives the call. Generations are 24 bits: a waker or handle aliases a slot only after 2^24 reuses of that one slot.

## Timers

`rt2::sleep(d)` and `rt2::sleep_until(t)` hold an `Instant` deadline. On Linux, `Instant` is `CLOCK_MONOTONIC`. A TSC clock is not used: it would change the harness and needs approval.

Live timers sit in slots, their deadlines in a binary heap, so arming and firing cost O(log n) and the next deadline is one look at the top. Dropping a `Sleep` frees its slot. Its heap entry, which matches no live timer any more, goes when it is at the top of the heap, or in a sweep: that comes when a timer is cancelled or fires while the heap holds more than 64 entries and more than four times the live timers. That fits timeouts, which are nearly always cancelled. A timer is named by a number that is never reused, so a late cancel cannot hit another timer. A `Sleep` reads the clock again before it returns, so it is never early. The clock is read only while a timer is set.

`idle: park` sets a `CLOCK_MONOTONIC` timerfd to the earliest deadline, if it is not set to that already, and sleeps in `epoll_wait`. `idle: prewake` sleeps until `deadline - prewake_us`, then spins, and serves the sockets while it does.

## Sockets

`TcpListener` and `TcpStream` are non-blocking from the first call. `bind` takes an IP address and a port and refuses a host name, because looking one up would block the core. `Resolver`, behind the feature `rt2-dns`, looks names up on other threads ([guide](rt2-guide.md)).

The runtime reaches its sockets in one of two ways:

- **Direct**, for a spinning runtime with at most `direct_sockets` of them open. On every idle turn each waiting task makes its call again. There is no epoll between the kernel's receive queue and the task, which is the shortest way for a handful of feeds.
- **Epoll**, in every other case. Each socket is registered once, edge-triggered. Its readiness is cached, so a call that would only say `WouldBlock` is not made, and a read that returned less than it asked for counts as having emptied the socket. One `epoll_wait` covers every socket: with a zero timeout while spinning, blocking when parked.

A spinning runtime starts direct and changes to epoll for good when one socket too many is opened. The cost of direct mode is one failed call for each socket on each turn, which is why it has a limit.

Urgent data is the exception to the short read: Linux ends a read at the urgent mark also when more bytes wait behind it. So the runtime asks epoll for `EPOLLPRI` too, and after such an event it reads until a call finds nothing. The urgent byte itself is left out of the stream, as the kernel does by default.

One task at a time may wait in `accept` on a listener. For a second task the call is an error of the kind `ResourceBusy`, because there is room for one waker and the first task would never be woken. Two calls in one task share its waker, so with `join` or `select` they may wait together. That goes by the waker, not by the task: a library that gives each of its futures a waker of its own, such as `FuturesUnordered`, gets the error for the second call. And if two calls that wait together move to another task, the one polled first there gets the error, because the other one still stands for the old waker. Tokio and `async-io` keep a list of wakers and wake them all.

A refused call counts towards the 128 below, so a task that tries again at once does not stop the others. It does keep the core busy until the listener is free; one task that accepts and hands the streams on is the better shape.

A call holds the listener until it is done or dropped, also when nobody polls it any more. A call that was leaked with `mem::forget` holds it for good. A task that panicked keeps its future until its handle is dropped, so with `spawn(join(accept, other))` and a panic in `other` the listener is taken until then. An `async` block drops what is in it when it panics, and with that the call.

The peer's close can come in the same event as its last bytes. It is remembered apart from readiness, so the short read that takes those bytes does not hide the end of the stream.

A task may complete 128 socket calls in one poll; sleeps, receives from an `rt2::channel` and children that ran inside it count too. So does every `bind`, a `connect` or a host lookup that fails without a wait, and a call on a socket of another runtime, which is always an error. After that it is queued again behind the others, so a connection with endless input cannot keep the core. Tokio has the same limit, with the same number.

A read that takes bytes out of the runtime's own buffer (`read_ahead`, below) counts as a quarter of a call, because it does not enter the kernel. So a poll takes up to 512 small messages that are already here, where whole calls would stop it at 128 and have the task queued again in the middle of them. A whole call is made only if a whole one is left, so no mix of the two passes 128. Once something is refused, all else that counts is refused too until the next poll, also a read from the buffer that would still fit. Otherwise `select(sleep, read)` in a loop could give the read every time and never the sleep that is over. A read into an empty slice counts in full: it takes nothing out of the buffer, and a loop of them would never end.

What that can cost the others: a task that is ready may wait for 512 such reads of each task in front of it. A task that waits for a timer or for a socket waits longer. The loop looks at both only between trips, and a trip is two such polls of tasks, or one if only one task reads, and one more of the main future, if that reads too. The woken task then goes behind all the tasks that read. So the wait grows with the number of tasks that read from full buffers. This many messages are read between the moment the timer is due, or the byte is in the socket, and the poll of the task that waits for it:

| tasks that read | main future does not read | main future reads too |
|---|---|---|
| 1 | 1,024 for a timer, 1,536 for a socket | 1,536 |
| 2 | 2,048 | 3,072 |
| 3 | 2,560 | 3,584 |
| 4 | 3,072 | 4,608 |

`src/rt2/fair_tests.rs` checks the table in all idle modes, for one `read_exact` per message. For K tasks, two or more, it is (K + 2) x 512. If the main future reads too it is (3K + 6) / 2 x 512, with the half rounded down. **Beyond four tasks that is arithmetic, not a test**: with 32 tasks it gives 17,408 and 26,112 messages.

- **The table is for polls that use their whole share.** Units are rounded down, so with three or more tasks that read, polls that end just before a full unit fit more into a trip: up to 1,518 messages in place of 1,024, and 2,030 in place of 1,536 if the main future reads too (arithmetic).
- **In `select`** the first future is asked again after at most 512 reads of the second. If it waits for a socket it is served only after up to 1,024: asked after 512, it still says `Pending` when the loop has not looked at the sockets yet. The same tests check that. It holds for a `select` that lives on. A loop that makes a new one each round asks the first future only when it comes to its `select`, so the reads of the rest of that round come on top: up to 1,524 messages were seen with 507 reads before each `select`.
- **These waits are four times those with whole calls**, when a poll ended after 128 reads, with two or more tasks that read, and with one before a socket. One reading task has had a shorter trip since it waits for the next one when it wakes itself, so there it is three times if the main future reads too, and 2.7 times before a timer if it does not. A run of the code before both changes gave 384, 512 and 768 for 1, 2 and 4 tasks, and 512, 768 and 1,152 if the main future reads too.
- **The bound counts reads, not messages and not time.** What the tasks do with each message comes on top: at 5 µs a message, 1,536 of them are 7.7 ms, 4,608 are 23 ms and the 26,112 of 32 tasks are 131 ms. A message that is read as header and body costs two reads, so a poll takes 256 of those. With a buffer of the caller's own in front of the stream, only the reads that fill it count: with one of 8 KB a poll can fill it 320 times (one call into the kernel brings 40 KB, for five fills), about 2.6 MB, however many messages that is. With a buffer of one fixed size under 32 KB the most is about 5.6 MB, at one byte short of it: 85 times one call and two reads, 65,535 bytes each time. A caller that takes the rest with a larger buffer, so with one read, gets those bytes 102 times, about 6.7 MB. Both are arithmetic, not a test. A read of 32 KB or more goes past the runtime's buffer and is a whole call, so a poll makes at most 128 of them, each as large as the caller's buffer and the socket allow.

Tokio's `BufReader` does not count such reads at all.

The 128 calls are one share for the whole task, not one for each socket or future in it. **A task that waits for several things and polls a busy socket first can starve the others.** Take a hand-written `select` in a loop that polls the socket first, and a socket that always has more to read. As long as the socket has something, the `select` returns with that and does not reach the rest. When the share is used up it does reach them, but then a second socket that is ready and a sleep that is due say `Pending` too. The next poll starts with the busy socket again, so a timeout may never fire. Two ways out:

- Poll the sleep first, then the socket that is seldom ready, and the busy one last. [`rt2-guide.md`](rt2-guide.md#128-calls-in-one-poll) says more about it.
- Give the busy socket a task of its own. The limit then does what it is for.

`rt2::timeout`, `select`, `join` and `join_all` handle the case in which one of their futures uses up the share: see "Waiting, a channel, a stop signal" below. The two ways out are for a `select` of another library or one written by hand, and for a loop in which the busy future is ready every time.

### `read_ahead`

On by default. A read hands the kernel two buffers in one `readv`: the caller's, and behind it a spare one of 32 KB that belongs to the runtime. What the caller asked for is written where it belongs, and what had arrived behind it is served to the next reads without a call.

- One message at a time costs what it did: one call, one copy. The read comes back short, so the runtime also knows that the socket is empty.
- A stream holds a buffer only while it has unread bytes in it, and one unread byte holds all 32 KB. A buffer that comes back is kept for the next stream and is never given back to the allocator. So the runtime keeps 32 KB for every stream that had unread bytes at the same moment, also after those streams have closed: 2,000 of them took a process from 4 to 58 MB, and it stayed there. A limit on connections bounds it; a limit on the kept buffers is not built yet. A connection with nothing unread holds no buffer, and a stream is at most 32 KB ahead of its caller, so a slow reader still pushes back on its peer.
- Four reads from the buffer count as one of the 128 calls of a poll.
- A read that is given up loses nothing: the bytes belong to the stream before the caller sees them.
- Every write is still a call of its own.

A socket belongs to the runtime that opened it. A read, a write or an accept on another one is an error, not a hang, and the socket may be dropped anywhere on its thread, also after its runtime. The eventfd and the timerfd are registered edge-triggered too, so nothing has to read them after a park.

Wakers are cloned, woken and dropped only while no state of the runtime is borrowed, because a waker that is not `rt2`'s own can run any code when that happens.

### Standard read and write traits

With the feature `rt2-io` (which turns on `rt2`), `TcpStream` implements `AsyncRead` and `AsyncWrite` from `futures-io`. Libraries written against `futures-io`, for example `async-tungstenite` and `futures-rustls`, can then take an `rt2` socket as it is, if they do not ask for `Send`. Libraries written against Tokio's own traits (`tokio-tungstenite`, `tokio-rustls`) and `hyper`, which has traits of its own, need an adapter. The one for `hyper` is `rt2::hyper_io::HyperIo`, described below; there is none here for Tokio's traits. Without the feature nothing here is compiled.

- **Read** returns what is there, and 0 at the end of the stream. A read into an empty buffer returns 0 at once and does not touch the socket.
- **Write** may take only a part of the bytes. A vectored write is one `writev`, of at most 1024 slices. An empty write on a socket that the runtime believes full returns `Pending`, unlike the empty read.
- **Flush** is always ready: the stream keeps no written bytes back, so the kernel has them when the write returns.
- **Close** ends the write side. The peer sees the end of the stream after everything written before, and what it still sends can be read. Read it to the end before the stream is dropped: as with every TCP socket, one that goes away with unread input resets the connection, and the peer can then lose bytes that it had not read yet. A second close does nothing, and a close after the peer has reset the connection is no error. A write through the traits after a close is a `BrokenPipe` error. The stream's own write methods, which are called on a `TcpStream` that is not behind the traits, do not look at the close and leave the answer to the kernel.
- **Split**: `split` gives a `ReadHalf` and a `WriteHalf` for two tasks of the same runtime. Dropping the write half ends the write side, except when a waker drops it while the read half is being polled: then the write side ends with the read half. The wakers of `rt2` never do that. The socket closes when both halves are gone. `ReadHalf::reunite` makes them one stream again. Neither half is `Send`.
- **Share**: a read or write through the traits that completes, with bytes or with an error, counts toward the 128 calls of a poll, as it does without them. After that the next one returns `Pending` and the task is queued again, also if there is more to read. An empty read, a write that is refused after a close, a flush and a close are not counted and do not wait for a new share; they never wait at all, and they do not check which runtime calls them. The share comes back only when the poll of the task ends. So do not run a blocking executor of another library inside a task, around code that uses a stream: once the 128 calls are used, every call answers `Pending` and wakes it at once, and it spins without ever returning to the runtime.

## Libraries

Three ordinary libraries were run on these sockets as published, with no change to them:

| Library | For | Feature here | Tests |
|---|---|---|---|
| `async-tungstenite` | WebSocket | `rt2-io` | `tests/rt2_ws_lib.rs` |
| `futures-rustls` | TLS, under either of the others | `rt2-io` | both files |
| `hyper`, HTTP/1.1 client | HTTP | `rt2-hyper` | `tests/rt2_http_lib.rs` |

`hyper` has read and write traits of its own. `rt2::hyper_io::HyperIo` gives them to any stream with the standard ones. A read goes to a buffer of 16 KB first and is copied from there, so the adapter has no `unsafe`. The feature `rt2-hyper` turns on `rt2-io` and `rt2`. WebSocket and TLS libraries are dev-dependencies only: a program brings its own.

The tests use blocking servers on `std` threads. `tests/rt2_live.rs` runs the examples (`rt2_ws_prices`, `rt2_http_price`, `rt2_soak`) against public feeds and is ignored by default, because it needs the network. `tests/rt2_soak_local.rs` runs `rt2_soak` against local servers that fail in the ways a feed can, and needs none. `tests/rt2_feeds.rs` does the same for `examples/rt2_feeds`, and reads a recording of the exchange; `tests/rt2_feeds_live.rs` is its look at the real one, ignored by default. [`rt2-guide.md`](rt2-guide.md) shows how to use all of this.

## Waiting, a channel, a stop signal

`src/rt2/combine.rs`, `channel.rs`, `backoff.rs` and `shutdown.rs`. They use the core as any program could, and the core does not know them. [`rt2-guide.md`](rt2-guide.md) shows how to use them.

- **`timeout`** polls its future first, so a result that is there when the limit passes counts. If the future has used up the 128 calls, the limit is compared with the clock directly, because the sleep would answer `Pending` even when it is due. If nothing was left before the future was polled, the sleep answers as usual, so a loop of limits that are over at once still leaves its poll. This is tokio's rule. A `timeout` that is polled behind something else that uses up every share, in a `select` of another library, still waits.
- **`select`, `join` and `join_all`** remember who was asked when no call was left, and ask that one first in the next poll. A poll in which there was no share at all, because something around them had used it, does not count as anybody's turn, also not in a new `select`. Otherwise the order is fixed: `select` asks its first future first, as tokio's `select!` does with `biased;`. In a loop of `select`s a first future that is ready every time still hides the second; only the order helps there.
- **`channel`** is `crossbeam_queue::ArrayQueue` with a waker. Sending is `try_send` only. Neither side takes a lock while values keep coming. The receiver sets `waiting`, passes a `SeqCst` fence and looks at the queue once more; a sender pushes, passes a `SeqCst` fence and looks at `waiting`. One of the two sees the other, so no wake is lost. A receiver that goes away and a sender in the middle of `try_send` settle in the same way who drops the value. `ArrayQueue::pop` spins while another thread is between claiming a place and filling it.
- **`Shutdown`** is a flag and a list of wakers behind a mutex. The signal handler writes one byte to a pipe and does nothing else; a thread reads the pipe. A second signal ends the process with `_exit` and 128 plus its number. In a forked child, which has the handler but not the thread, the handler puts the default action back and raises the signal again.
- **`Backoff`** is arithmetic: it neither sleeps nor connects.

## `spawn` and `block_on`

`spawn(fut)` takes a free slot (or grows the slab), writes the future, pushes the index, and returns a `JoinHandle`. Awaiting the handle returns the output, and runs the child on the spot if it is still `fresh`. Dropping the handle detaches the task: it still runs, and the output is dropped when the task finishes. A handle dropped outside `block_on` of its runtime, between two calls or inside another runtime, cannot reach the slab. It goes to a list of the thread, and the next `block_on` of its runtime starts by dropping it properly. If no `block_on` follows, the output and the slot stay until the runtime is dropped.

`block_on` pins the caller future, polls it as the main task, and runs the loop until that future is ready. Unfinished spawned tasks stay in the slab until the runtime is dropped.

Pinning (`pin_core`) uses `core_affinity`, already a dependency. A failed pin refuses to run: `Runtime::try_with_config` returns an error (the harness arm prints it and exits 2); `with_config` panics.

## What this step does not do

There is no work stealing, no `Send` bound on spawned futures, no LIFO slot, no io_uring, no TSC deadline and no TLS. `fanout64` and `uneven` stay refused.

## References

- **Glommio executor.** Thread-per-core, `!Send` tasks, local run queue, owner-thread wake without a shared queue. `rt2` follows that shape.
- **Glommio timer and `spin_before_park`.** Glommio keeps timers on the executor and can spin for a configured window before parking, so a nearby deadline does not pay a full idle-state exit. `rt2`'s `prewake` is that idea with an explicit `prewake_us` guard: park until `deadline - prewake_us`, then spin on `Instant`.
- **A timerfd for the next deadline.** Monoio 0.2.4 has no timerfd of its own; in this study its tuned setup reads one through the harness (`"timer":"timerfd"`, `src/adapters.rs`). `rt2` arms the same kind of fd with `TFD_TIMER_ABSTIME` when `idle` is `park` or `prewake`, and still confirms the fire with `Instant::now()`.
- **Tokio and `mio` readiness.** Edge-triggered registration, cached readiness, clearing it after a short read, and remembering the peer's close apart from it are how Tokio drives epoll; an eventfd registered edge-triggered and never read is `mio`'s waker. The ideas are used, no code was copied (both are MIT).
- **Tokio LIFO slot and local queue.** Tokio's schedulers keep a local FIFO, and the multi-thread one also a LIFO slot for the just-woken task. `rt2` takes the local FIFO, and `fresh` in place of the LIFO slot: it never changes the order in which tasks run unless the spawner is waiting for the child. The limit of 128 calls per poll is Tokio's cooperative budget.
- **`async-task` header layout.** State, vtable, and the future/output body in one allocation. `rt2` puts that header in a slab slot and drops the reference count: the waker is an index and a generation.
- **Crossbeam / Vyukov MPSC.** Bounded queue with a sequence counter per cell, Release/Acquire publication, single consumer. Used for the remote inbox so a cross-thread wake does not take a mutex (`mini` takes one) and does not allocate a node.

## Checks that are not in `local-checks.sh`

- The core, the timers, the event buffer and the panic hook under Miri: `MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly miri test --features rt2 --lib rt2` and the same with `--test rt2 --test rt2_spawn --test rt2_timer --test rt2_panic_hook`. The channel, the stop signal and the waits in several thread orders: `MIRIFLAGS="-Zmiri-disable-isolation -Zmiri-many-seeds=0..8"` with `--test rt2_program`. The ready flag in sixteen: `-Zmiri-many-seeds=0..16` with `--lib rt2::wake_tests`. Miri knows no timerfd and no signals, so tests that park or open sockets are skipped, and of the socket code only the buffer of `epoll_wait` runs there, without its test for a signal.
- The core, the sockets, the timers and `spawn` under AddressSanitizer: `RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=0:detect_stack_use_after_return=0 cargo +nightly test --features rt2 --target <host triple> --lib --test rt2_net --test rt2_timer --test rt2_spawn`. Leak detection is off because some tests keep sockets on purpose. The fake stack is off because of the stack rule above: with it on, hardly any child runs on the spot: `spawn_then_await_does_not_leave_the_main_poll` counts about 1,000 polls where 8 are allowed, and the other tests of `rt2_spawn` that need a child to run on the spot fail for the same reason, all with no memory error.

A panic in a task or in a waker of another library leaves `block_on`, and the runtime can be used again: the other wakes of the same batch are made first. A task that panicked is never polled again, and awaiting its handle panics too, so nobody waits for it without end. That holds as well for a task whose future returned its value and then panicked in its own `Drop`. The slot of a task that panicked goes back when its handle is dropped. If the task panicked in its poll and the handle was dropped before that, or is dropped in an unwind, the task is queued once more: the loop then drops its future and gives the slot back. So the `Drop` of that future does not run in the middle of an unwind; if it panics too, that panic leaves `block_on` like any other. After a panic in the `Drop` of a future that had returned its value nothing is left to run, and the slot goes back at once. Only a task that panicked in its poll and holds its own handle keeps its slot until the runtime is dropped. `local-checks.sh` runs the `rt2` tests in a release build and once in a debug build, because the assertions of `rt2` are on only in the second.

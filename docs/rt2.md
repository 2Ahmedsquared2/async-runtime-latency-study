# `rt2`: a thread-per-core executor for spawn, wake, timers, and sockets

`rt2` is a from-scratch, single-threaded async runtime behind the cargo feature `rt2` (off by default, so the default binary stays unchanged). The core is a slab, an intrusive run queue, index wakers, a cross-thread inbox, `spawn` / `JoinHandle`, and `block_on`. Timers (`sleep`) and TCP (`TcpListener` / `TcpStream`) sit on the same owner loop. The harness arm runs `spawn`, `wake`, `timer1ms`, and `echo64`. `fanout64` and `uneven` still exit 2.

The study workloads this runtime is built for:

- `spawn`: `spawn(async {}).await`
- `wake`: a notifier thread wakes a task through `event_listener`
- `timer1ms`: lateness of `sleep(1 ms)` past `t + d`; an early fire counts as 0 and is flagged
- `echo64`: client write, server read, server write, client read, both tasks on one thread, kernel TCP

The design target is the build plan of 2026-12-19: no mutex, no `Vec` per batch, no `Box` per task where the future fits in the slot, no `Rc` join cell, and no `epoll_wait(0)` on the spawn path. While the owner spins, a timer fire is an `Instant` compare and a socket wait is a direct non-blocking call.

## Structure

One `Runtime` owns one core. The thread that calls `block_on` is the owner. Tasks never migrate.

```
owner thread                         any other thread
-----------                          ----------------
block_on loop                        waker.wake()
  drain inbox                          pack (id, gen, index)
  fire due timers                      inbox.push
  retry sockets (never_park)           ready = true
  poll local FIFO                      if parked: eventfd write
  poll main
  if idle: spin, or park on epoll
           (eventfd + timerfd + sockets)
```

`ARL_KNOBS` for the harness arm: `{"idle":"never_park"|"park"|"prewake","pin_core":N,"prewake_us":N}`. Unknown keys exit 2. Default idle is `never_park`. `prewake_us` is accepted only with `idle: "prewake"`, default 300, range 1..=100000. An unknown `idle` value is refused.

## Slab

Tasks live in a slab: a `Vec` that grows only when every slot is live, and never shrinks. Each slot is a `Box`, so growing the `Vec` does not move a future that is being polled. The million spawn+await test checks that capacity stays at the first high-water mark once slots are reused.

Each slot holds the future, then the output, inline in 256 bytes aligned to 16 (the largest size class in the plan). A type that does not fit is boxed for that task only. Join output and the joiner waker live in the same slot. `JoinHandle` is `(index, generation)`.

This is the header layout of the `async-task` crate, without the reference count: state, generation, vtable, inline body. `async-task` boxes every task; `rt2` keeps the body in the slot.

Dropping the runtime drops every unfinished future or unread output exactly once, then bumps the generation so a leftover waker does nothing.

## Run queue

The ready queue is an intrusive FIFO of slot indices. The `next` link lives in the slot. Push and pop are plain writes on the owner thread: no lock, no allocation, no atomic. A `queued` flag stops a double enqueue. The flag is cleared *before* the poll, so a wake that lands during the poll can re-queue the slot (the same lost-wakeup rule as `src/tpc.rs`).

Tokio's current-thread scheduler keeps a LIFO slot for the task that was just woken, plus a local FIFO. `rt2` uses only the FIFO. The spawn workload is one child and one joiner; a LIFO slot is a later knob if spawn lands above the plan's 45 ns floor. `spawn` does not poll the child; it queues it as the `fresh` tail of the run queue (still in FIFO place: any later push moves it into the list first). When the spawner awaits the handle and the child is still that fresh tail, `JoinHandle::poll` claims it and polls it in place, so a spawn plus await never leaves the caller's poll. Nesting of such inline children is capped at 64; deeper ones go through the queue.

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

`rt2::sleep(Duration)` records `deadline = Instant::now() + d`. On Linux, `Instant` is `CLOCK_MONOTONIC`. A TSC clock is not used: it would change the harness and needs approval.

Live timers sit in a slab of `(deadline, slot, generation, waker)`. Dropping the `Sleep` future cancels that slot and bumps the generation, so a later fire does not wake. The run loop keeps one cached earliest deadline. Every iteration, including while `never_park` spins, it compares `Instant::now()` with that cache and wakes every timer whose deadline has passed, earliest first. A fire is confirmed with `Instant::now()`, so a sleep is never early. The timer1ms path does not enter the kernel between the fire and the sleeper's poll.

With one live timer the data structure does not matter; a hierarchical wheel is left out until a many-timer workload exists. There is no `HashMap` of timer wakers.

`idle: park` arms a `CLOCK_MONOTONIC` timerfd with `TFD_TIMER_ABSTIME` at the earliest deadline and parks in `epoll_wait` together with the eventfd (and any registered sockets). After wake, the loop drains the timerfd and fires due timers.

`idle: prewake` parks until `deadline - prewake_us`, then spins. A sleep longer than `prewake_us` therefore parks at least once. The remaining guard is a spin on `Instant`, so the parked class can approach spinner lateness without burning the whole millisecond in `epoll`.

## Sockets

`TcpListener` and `TcpStream` match `mini`'s surface so the `workloads!` macro works: `bind`, `local_addr`, `accept`, `connect`, `read_exact`, `write_all`, `set_nodelay`. Sockets are non-blocking from the first call. `connect` uses a non-blocking `connect` and waits for writability, then checks `SO_ERROR`.

While spinning (`never_park`), each poll tries `accept` / `read` / `write` directly. On `WouldBlock` the future stores its waker and returns `Pending`. The next loop turn wakes those waiters and retries: poll mode, no `epoll_ctl` and no `epoll_wait`.

In `park` and `prewake`, each fd is registered once with edge-triggered epoll (`EPOLLIN | EPOLLOUT | EPOLLET | EPOLLRDHUP`). The owner parks in `epoll_wait` with the eventfd and the timerfd. Edge-triggered delivery means a ready event is reported when the state changes, so the task must drain `accept` / `read` / `write` until `WouldBlock` before waiting again. `read_exact` and `write_all` already loop that way. A peer close wakes the waiter; `read_exact` returns `UnexpectedEof` or the write returns the kernel error, rather than hanging.

## `spawn` and `block_on`

`spawn(fut)` takes a free slot (or grows the slab), writes the future, pushes the index, and returns a `JoinHandle`. Awaiting the handle returns the output. Dropping the handle detaches the task: it still runs, and the output is dropped when the task finishes.

`block_on` pins the caller future, polls it as the main task, and runs the loop until that future is ready. Unfinished spawned tasks stay in the slab until the runtime is dropped.

Pinning (`pin_core`) uses `core_affinity`, already a dependency. A failed pin refuses to run: `Runtime::try_with_config` returns an error (the harness arm prints it and exits 2); `with_config` panics.

## What this step does not do

There is no work stealing, no `Send` bound on spawned futures, no LIFO slot beyond the fresh tail described above, no io_uring, and no TSC deadline. `fanout64` and `uneven` stay refused.

## References

- **Glommio executor.** Thread-per-core, `!Send` tasks, local run queue, owner-thread wake without a shared queue. `rt2` follows that shape.
- **Glommio timer and `spin_before_park`.** Glommio keeps timers on the executor and can spin for a configured window before parking, so a nearby deadline does not pay a full idle-state exit. `rt2`'s `prewake` is that idea with an explicit `prewake_us` guard: park until `deadline - prewake_us`, then spin on `Instant`.
- **Monoio timerfd driver.** Monoio can drive timers from a `CLOCK_MONOTONIC` timerfd. `rt2` arms the same kind of fd with `TFD_TIMER_ABSTIME` when `idle` is `park` or `prewake`, and still confirms the fire with `Instant::now()`.
- **`epoll(7)` edge-triggered semantics.** With `EPOLLET`, epoll reports a readiness change once. The application must keep reading or writing until `EAGAIN`. `rt2` registers sockets that way in the parked modes and drains in `read_exact` / `write_all` / `accept`.
- **Tokio LIFO slot and local queue.** Tokio's current-thread and multi-thread schedulers keep a local FIFO and a LIFO slot for the just-woken task. `rt2` takes the local FIFO and leaves the LIFO slot for a later spawn-latency pass.
- **`async-task` header layout.** State, vtable, and the future/output body in one allocation. `rt2` puts that header in a slab slot and drops the reference count: the waker is an index and a generation.
- **Crossbeam / Vyukov MPSC.** Bounded queue with a sequence counter per cell, Release/Acquire publication, single consumer. Used for the remote inbox so a cross-thread wake does not take a mutex (`mini` takes one) and does not allocate a node.

# `rt2`: a thread-per-core executor for spawn and wake

`rt2` is a from-scratch, single-threaded async runtime behind the cargo feature `rt2` (off by default, so the default binary stays unchanged). This step covers the core: slab, run queue, wakers, cross-thread inbox, `spawn` / `JoinHandle`, and `block_on`. Timers and sockets are later steps; the harness arm refuses `timer1ms` and `echo64` with exit 2 and writes no record.

The study workloads that this core is built for are `spawn` (`spawn(async {}).await`) and `wake` (a notifier thread wakes a task through `event_listener`). The design target is the build plan of 2026-12-19: no mutex, no `Vec` per batch, no `Box` per task where the future fits in the slot, no `Rc` join cell, and no `epoll_wait(0)` on the spawn path.

## Structure

One `Runtime` owns one core. The thread that calls `block_on` is the owner. Tasks never migrate.

```
owner thread                         any other thread
-----------                          ----------------
block_on loop                        waker.wake()
  pop local FIFO                       pack (id, gen, index)
  poll task                            inbox.push
  drain inbox                          ready = true
  if idle: spin on ready               if parked: eventfd write
           or park on epoll
```

`ARL_KNOBS` for the harness arm: `{"idle":"never_park"|"park","pin_core":N}`. Unknown keys exit 2. Default idle is `never_park`, as the plan says: the owner spins and loads the ready flag every loop.

## Slab

Tasks live in a slab: a `Vec` that grows only when every slot is live, and never shrinks. Each slot is a `Box`, so growing the `Vec` does not move a future that is being polled. The million spawn+await test checks that capacity stays at the first high-water mark once slots are reused.

Each slot holds the future, then the output, inline in 256 bytes aligned to 16 (the largest size class in the plan). A type that does not fit is boxed for that task only. Join output and the joiner waker live in the same slot. `JoinHandle` is `(index, generation)`.

This is the header layout of the `async-task` crate, without the reference count: state, generation, vtable, inline body. `async-task` boxes every task; `rt2` keeps the body in the slot.

Dropping the runtime drops every unfinished future or unread output exactly once, then bumps the generation so a leftover waker does nothing.

## Run queue

The ready queue is an intrusive FIFO of slot indices. The `next` link lives in the slot. Push and pop are plain writes on the owner thread: no lock, no allocation, no atomic. A `queued` flag stops a double enqueue. The flag is cleared *before* the poll, so a wake that lands during the poll can re-queue the slot (the same lost-wakeup rule as `src/tpc.rs`).

Tokio's current-thread scheduler keeps a LIFO slot for the task that was just woken, plus a local FIFO. `rt2` uses only the FIFO. The spawn workload is one child and one joiner; a LIFO slot is a later knob if spawn lands above the plan's 45 ns floor. The child always goes through the run queue: `spawn` does not poll it, and `JoinHandle` does not poll it either.

## Wakers

A waker carries `(runtime id, generation, slot index)` packed into the `RawWaker` data word: index in the low 32 bits, generation in the next 24, runtime id in the top 8. Clone copies that word. Drop is a no-op. There is no `Arc` and no refcount.

The runtime id is what lets a wake from another thread find the inbox. Index and generation are the identity the slot checks. A stale waker after slot reuse sees a generation mismatch and does nothing. A waker cloned and woken after its task finished is the same check.

On the owner thread, `wake` reads a thread-local "am I the owner of this runtime" and pushes to the local queue with no atomics. That is the glommio executor rule: the local path never touches a shared queue.

`block_on`'s own future uses the reserved index `u32::MAX` and generation 0. A remote wake of that future is how the `wake` workload resumes after `event_listener::notify`.

## Cross-thread inbox

A wake from another thread cannot touch the slab: the owner may grow it. The remote path pushes `(generation, index)` to a bounded MPSC inbox and sets one `ready` flag. The owner loads that flag every loop while spinning (a plain load on x86). The inbox is a Vyukov bounded queue: each cell is an `AtomicUsize` sequence and an `UnsafeCell` payload, the same shape as `crossbeam_queue::ArrayQueue`, written here with no extra crate.

When the owner is parked (`idle=park`), the remote wake also writes the eventfd (Linux, through `libc`, already a dependency). The owner waits in `epoll_wait`. `never_park` never enters the kernel on this path.

The park/wake handshake uses `SeqCst` on `parked` and on every operation of the `ready` flag (`set`, `take`, `load`). The owner stores `parked`, then loads `ready`; a producer stores `ready`, then loads `parked`. With both pairs `SeqCst`, at least one side sees the other, so a wake cannot land between the idle check and the wait (the store-buffering case that Release/Acquire alone would allow). The inbox itself uses Release/Acquire on its cell sequence numbers, as `crossbeam_queue::ArrayQueue` does.

## Slot lifetime and handles

A slot whose index is still linked in the run queue is never freed: a task that wakes itself and finishes in the same poll leaves a stale queue entry, and freeing the slot would cut the queue there. The slot is marked `pending_free` and freed when `pop` hands that entry out. A `JoinHandle` carries a per-runtime unique id: polling it on another runtime panics, dropping it there does nothing. It is `!Send`. `block_on` restores the previous thread-local runtime pointer when it returns, so a nested `block_on` hands back its outer runtime and no pointer outlives the call. Generations are 24 bits: a waker or handle aliases a slot only after 2^24 reuses of that one slot.

## `spawn` and `block_on`

`spawn(fut)` takes a free slot (or grows the slab), writes the future, pushes the index, and returns a `JoinHandle`. Awaiting the handle returns the output. Dropping the handle detaches the task: it still runs, and the output is dropped when the task finishes.

`block_on` pins the caller future, polls it as the main task, and runs the loop until that future is ready. Unfinished spawned tasks stay in the slab until the runtime is dropped.

Pinning (`pin_core`) uses `core_affinity`, already a dependency. A failed pin refuses to run: `Runtime::try_with_config` returns an error (the harness arm prints it and exits 2); `with_config` panics.

## What this step does not do

Timers (TSC deadline, timer slab) and sockets (poll-mode while spinning, epoll when parked) are the next build steps. Until then the harness arm refuses those workloads. There is no work stealing, no `Send` bound on spawned futures, and no LIFO slot.

## References

- **Glommio executor.** Thread-per-core, `!Send` tasks, local run queue, owner-thread wake without a shared queue. `rt2` follows that shape; it does not use glommio's `Rc` task or its parking reactor in this step.
- **Tokio LIFO slot and local queue.** Tokio's current-thread and multi-thread schedulers keep a local FIFO and a LIFO slot for the just-woken task. `rt2` takes the local FIFO and leaves the LIFO slot for a later spawn-latency pass.
- **`async-task` header layout.** State, vtable, and the future/output body in one allocation. `rt2` puts that header in a slab slot and drops the reference count: the waker is an index and a generation.
- **Crossbeam / Vyukov MPSC.** Bounded queue with a sequence counter per cell, Release/Acquire publication, single consumer. Used for the remote inbox so a cross-thread wake does not take a mutex (`mini` takes one) and does not allocate a node.

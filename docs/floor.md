# `floor`: the harness measurement floor

`floor` is a control arm in the same binary as the runtimes. It is not a runtime. It does not spawn tasks, park a thread, or drive a reactor. Each cell times the cheapest form of that workload the harness can still observe, so a runtime number can be read against the cost that remains when nothing is scheduling.

The article must never rank `floor` as a runtime. Print it beside each cell as the floor for that workload. A runtime is close to the floor when its extra work is small next to this cost. A runtime is not "faster than `floor`" in the ranking sense: `floor` is the measuring stick.

Pinning matches `ours`: `FLOOR_CORE` (default 1), core 0 refused. The measured thread is pinned before the windows run.

Warm-up and measure windows, histogram recording, `cpu_ms`, and the JSON record are the same as the other arms. The record's `runtime` field is `"floor"`.

## What each workload measures

### spawn

The sample is two back-to-back `Instant` reads with nothing between them. That is the cost of the measurement itself: the clock pair the real spawn cell already pays (`Instant::now()`, then `elapsed()`), with no spawn, join, poll, or wake in the middle.

A runtime spawn cell cannot go below this pair. The difference is the runtime's own work.

### wake

A second thread writes a timestamp into an atomic, then calls `event_listener::Event::notify(1)`. The measured thread polls a pinned `listen()` once with a waker that only sets a flag, spins on that flag, polls once more (it must be ready) and reads the stamp. That is how a runtime task waits: register, learn of the wake through the waker, poll again. Spin-polling the listener instead would take its list lock on every poll and fight `notify` for it, which no runtime cell does, so the floor would not be a lower bound (on macOS that version read 16-50x higher). This is the same cross-thread wake shape as the `wake` workload (notifier stamps, then notifies; waiter observes the listener), with no runtime and no park in between. The harness notify stays inside the timed window, as it does for every runtime wake cell.

The notifier is placed with `placement::spawn_notifier`, the same rule as every other wake arm: it does not inherit the measured thread's pin.

### timer1ms

The measured thread spins on the clock until `t + 1 ms`, then records lateness with `timer_late_ns`, the same function the runtime timer cells use. Early samples count as 0 and increment `early_wakeups`. There is no timer wheel and no sleep syscall. The floor is clock-read granularity plus the spin.

### echo64

One thread owns a non-blocking TCP loopback pair. Each sample: write 64 bytes on the client; spin until 64 bytes arrive on the server; write them back; spin until 64 bytes arrive on the client. The sample is timed like echo64: from the start of that round trip to its end.

These four socket calls are the kernel TCP floor. There is no epoll, no task wake, and no second runtime thread. Loopback still runs in the kernel, so this floor includes that TCP path.

## Why this is not a runtime

A runtime multiplexes tasks, waits, and I/O. `floor` does none of that. Spawn does no work. Wake is a spinning poll of the harness `event_listener`. The timer is a clock spin. Echo is blocking-by-spin on two sockets of one thread.

Use `floor` only as the lower bound printed next to a runtime cell. Do not put it in a ranking of runtimes, and do not treat a win against `floor` as a win against another runtime.

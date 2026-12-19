# Harness knobs (W2)

These optional `ARL_KNOBS` fields sit beside the existing adapter keys. Unknown keys and unknown values are refused (exit 2, no record). Each accepted value is copied into the output record's `knobs` object.

## `timer` = `"timerfd"`

On `tokio-knob` and `smol`, and only for the `timer1ms` workload, the sleep is a Linux `CLOCK_MONOTONIC` timerfd armed with `TFD_TIMER_ABSTIME` at the intended deadline. The runtime waits until the fd is readable (`tokio::io::unix::AsyncFd` on tokio, `async_io::Async` on smol), then reads the 8-byte expiry count. Lateness is still `timer_late_ns` from that deadline, the same as the builtin timer path. The arming syscall sits before the deadline, so it is outside the measured lateness. The record carries `timer_source: "timerfd"` and `timerfd_reads`, which equals the sample count.

Any other `timer` value, or `timer` on another workload or runtime, is refused. On a non-Linux host the knob is refused with `NOT RUN` and exit 3.

Reference: tokio-hrtime (timerfd instead of the runtime timer wheel). monoio-knob already had the same timerfd sleep.

## `spinner_us`

On tokio, smol, monoio, compio and glommio knob adapters, one extra task loops `yield_now` until `spinner_us` microseconds have passed since the last real wake of the measured task, so the runtime thread does not park in that window. `0` means no spinner. `"forever"` means the spinner never stops (`u64::MAX`). `cpu_ms` already records the extra CPU cost. The record also carries `measured_thread_vcsw`, the measuring thread's voluntary context switches during the measured section.

The spinner runs on the measured thread: smol drives it on a `LocalExecutor` inside `block_on`; glommio, monoio and compio spawn it on their thread-per-core runtime; tokio runs it on the worker that holds the driven future.

On tokio, `spinner_us` is accepted only together with `driven=true`. Without that, the measuring thread's `block_on` still parks, so the knob is refused.

On tokio, `spinner_us` also needs `worker_threads=1`. With more than one worker, another idle worker may hold the I/O driver in `epoll_wait`, so the spinning worker's park cannot poll the driver and the spin buys nothing.

On monoio-knob, `spinner_us` on `timer1ms` or `timer100us` is refused unless `timer=timerfd`. The builtin timer wheel is processed only after a park, so a yielding spinner starves it. `spinner_us` on monoio `wake` is refused for the same reason: monoio 0.2 takes a wake sent from another thread only inside park, so a spinner holds the wake until the spin window ends (with `"forever"`, the trial hangs). For monoio the never-park lever is therefore not available on wake; that is a result about monoio's design, not a missing trial.

Reference: glommio `spin_before_park`.

## `driven` = `true`

On `tokio-knob`, `driven=true` runs the measuring future on a runtime worker through `block_on_driven`, the same position as the older `worker_driven` key. The output record carries `"position": "worker"` or `"position": "block_on"` so the two positions are never mixed.

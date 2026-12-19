# Harness knobs (W2)

These optional `ARL_KNOBS` fields sit beside the existing adapter keys. Unknown keys and unknown values are refused (exit 2, no record). Each accepted value is copied into the output record's `knobs` object.

## `timer` = `"timerfd"`

On `tokio-knob` and `smol`, and only for the `timer1ms` workload, the sleep is a Linux `CLOCK_MONOTONIC` timerfd armed for 1 ms. The runtime waits until the fd is readable (`tokio::io::unix::AsyncFd` on tokio, `async_io::Async` on smol), then reads the 8-byte expiry count. Lateness is still `timer_late_ns` from the intended deadline, the same as the builtin timer path.

Any other `timer` value, or `timer` on another workload or runtime, is refused. On a non-Linux host the knob is refused with `NOT RUN` and exit 3.

Reference: tokio-hrtime (timerfd instead of the runtime timer wheel). monoio-knob already had the same timerfd sleep.

## `spinner_us`

On tokio, smol, monoio, compio and glommio knob adapters, one extra task loops `yield_now` until `spinner_us` microseconds have passed since the last real wake of the measured task, so the runtime thread does not park in that window. `0` means no spinner. `"forever"` means the spinner never stops (`u64::MAX`). `cpu_ms` already records the extra CPU cost.

On tokio, `spinner_us` is accepted only together with `driven=true`. Without that, the measuring thread's `block_on` still parks, so the knob is refused.

Reference: glommio `spin_before_park`.

## `driven` = `true`

On `tokio-knob`, `driven=true` runs the measuring future on a runtime worker through `block_on_driven`, the same position as the older `worker_driven` key. The output record carries `"position": "worker"` or `"position": "block_on"` so the two positions are never mixed.

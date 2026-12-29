# Harness knobs (W2, W3)

These optional `ARL_KNOBS` fields sit beside the existing adapter keys. Unknown keys and unknown values are refused (exit 2, no record). Each accepted value is copied into the output record's `knobs` object.

## `timer` = `"timerfd"`

On `tokio-knob` and `smol`, and only for the `timer1ms` workload, the sleep is a Linux `CLOCK_MONOTONIC` timerfd armed with `TFD_TIMER_ABSTIME` at the intended deadline. The runtime waits until the fd is readable (`tokio::io::unix::AsyncFd` on tokio, `async_io::Async` on smol), then reads the 8-byte expiry count. Lateness is still `timer_late_ns` from that deadline, the same as the builtin timer path. The arming syscall sits before the deadline, so it is outside the measured lateness. The record carries `timer_source: "timerfd"` and `timerfd_reads`, which equals the sample count.

Any other `timer` value, or `timer` on another workload or runtime, is refused. On tokio-knob, `timer` without `flavor` is refused and the message names the missing `flavor`. On a non-Linux host the knob is refused with `NOT RUN` and exit 3.

Reference: tokio-hrtime (timerfd instead of the runtime timer wheel). monoio-knob already had the same timerfd sleep.

## `pin_core` on tokio

On `tokio-knob`, `pin_core=<cpu>` pins the measured thread to that CPU: the worker with `flavor=multi_thread`, which then needs `driven=true` and `worker_threads=1`, or the thread that calls `block_on` with `flavor=current_thread`. The older `pinned=true` takes the first CPU that the process may use, whichever that is, so the two are refused together, and so is `pinned_cores`. A pin that fails ends the run.

## `local_executor` = `true`

On smol, the tasks that `spawn`, `echo64` and `echo4k` start run on a `LocalExecutor` on the measured thread, with the same loop and socket options as before. Without it they run on smol's own executor thread. It is refused together with `timer` or `spinner_us`, and in workloads other than these, `wake` and the two timers.

## `awake` = `"turn"`, `"op"`, `"op-null"` or `"helper"`

`"turn"`: on smol together with `local_executor`, and on `compio-knob`, the loop that drives the runtime never sleeps and looks at events once per turn. A turn runs the tasks that are ready (at most 200 on smol, `event_interval` on compio) and then takes the ready sockets and the due timers. With `spinner_us` the thread stays awake too, but an always-ready task runs 200 times on smol, and `event_interval` times on compio, between two looks at events, so a socket or a timer can wait that long.

The loops are in `src/awake.rs` and use public functions only. On smol a future that wakes itself makes `block_on` poll the reactor without waiting. The loop first waits for one timer of 1 ms, before the warmup: smol's helper thread `async-io` holds the reactor while no `block_on` runs, and `spawn` and `wake` have nothing that would make it let go, so every turn would skip the look at events. On compio the loop is that of `Runtime::block_on` with a wait of zero in place of an open one.

`"op"`, on `compio-knob`: `Runtime::block_on` runs unchanged, beside one task that submits an operation that is done at once (a poll for writing on an empty eventfd), waits for it and submits the next. The loop's wait for events therefore always ends at once, and it takes sockets and timers in the same step. The cost is one more task run, submission and completion per turn; `"turn"` pays for a wait of zero instead.

On `monoio-knob`, `"op"` works the same way, with a poll for writing on a socket that nothing is written to. monoio fires timers and takes wakes from other threads only in its park, and it parks only when no task is ready. With the operation it still parks whenever no task is ready, and the park ends at once. While nothing happens that is one `io_uring_enter` per turn. It is a way to use monoio from outside: monoio has no setting for it. In `spawn`, `echo64` and `echo4k` monoio does not sleep anyway, so there the operation is only a cost. Against the same settings without `awake`, on six shared GitHub machines (Xeon 6975P-C, EPYC 7763, EPYC 9V74), the p50 of `spawn` was 1.5 to 2.6 times as long (346 against 227 ns on a Xeon, 841 against 320 ns on an EPYC 7763), and that of `echo64` and `echo4k` 6 to 12% longer. Compare those three with the monoio that sleeps. It is refused with `driver=legacy`, where the wait ends without a park.

`"op-null"`, on `monoio-knob` only: `"op"` with the poll on `/dev/null` in place of the socket. The loop, the task and the one `io_uring_enter` per idle turn are the same. monoio only polls its own types, so `/dev/null` is opened and handed to monoio's `UnixStream`, although it is no socket. Only the poll is ever asked of it. It was tried on two kernels, 7.0.0-1020-azure and 7.0.0-1018-aws of GitHub's machines, and works there; on any other it is untried. `driver=legacy` refuses it, because epoll does not take `/dev/null`.

Against `"op"`, both with `coop_taskrun`, the timerfd and a pinned core, it was measured in 20 shuffled blocks of 2 s runs on each of six shared GitHub machines, twice: first as a second binary (three Xeon 6975P-C, two EPYC 7763, one EPYC 9V74), then with both polls in one binary (two each of EPYC 7763, 9V74 and 9V45). The first run had all six workloads, the second `wake` and the two timers.

- `timer1ms`: p50 lower on all twelve machines, by 1.4 to 2.5%. p99 no clear difference.
- `wake`: p50 lower on all twelve, by 6 to 47%. p99 lower on all six in the second run; in the first it was higher in 15 of 20 blocks on one Xeon (7% at the median) and in 13 of 20 on another (16%).
- `timer100us`: p50 lower on all twelve, by 1.5 to 3.4%. p99 was higher in 15 or more of 20 blocks on two machines in each run, by 6 to 19%.
- `spawn`, `echo64` and `echo4k`, first run only: p50 lower by 10 to 26% in `spawn` and 2 to 4% in the echoes. The monoio that sleeps is still faster in all three.

`"helper"`, on smol only and together with `local_executor`: the same turns as `"turn"`, but the thread runs them under `smol::future::block_on`, which does not know the reactor, so it never looks at events. smol's helper thread `async-io` waits for sockets and timers all the time and wakes the tasks from there. smol's pool is not started, because its idle thread would share that wait. A turn is cheaper, it makes no kernel call to look at events. The cost is that events come from another thread, which also uses a second CPU, and that each new timer has to wake that thread. With `"turn"` and with `"helper"` the measured body is polled on every turn and then tries its own socket or timer again, so only spawned tasks, such as the server of the echo, depend on events alone.

All values are refused beside `spinner_us` and `sqpoll_idle_ms`, on every other runtime, and in workloads other than `spawn`, `wake`, `timer1ms`, `timer100us`, `echo64` and `echo4k`.

## `spinner_us`

On tokio, smol, monoio, compio and glommio knob adapters, one extra task loops `yield_now` until `spinner_us` microseconds have passed since the last real wake of the measured task, so the runtime thread does not park in that window. `0` means no spinner. `"forever"` means the spinner never stops (`u64::MAX`). A finite value is at most 1 000 000 (1 s); a larger one is refused, because a spin longer than the trial acts as `"forever"` and would get past the refusals below. `cpu_ms` already records the extra CPU cost. The record also carries `measured_thread_vcsw`, the measuring thread's voluntary context switches during the measured section.

The spinner runs on the measured thread: smol drives it on a `LocalExecutor` inside `block_on`; glommio, monoio and compio spawn it on their thread-per-core runtime; tokio runs it on the worker that holds the driven future.

On tokio's multi-thread flavor, `spinner_us` is accepted only together with `driven=true`. Without that, the measuring thread's `block_on` still parks, so the knob is refused. With `flavor=current_thread` it needs neither `driven` nor `worker_threads`: the spinner, the spawned tasks and the measured body share the `block_on` thread.

On tokio's multi-thread flavor, `spinner_us` also needs `worker_threads=1`. With more than one worker, another idle worker may hold the I/O driver in `epoll_wait`, so the spinning worker's park cannot poll the driver and the spin buys nothing.

On monoio-knob, `spinner_us` on `timer1ms` or `timer100us` is refused unless `timer=timerfd`. The builtin timer wheel is processed only after a park, so a yielding spinner starves it. `spinner_us` on monoio `wake` is refused for the same reason: monoio 0.2 takes a wake sent from another thread only inside park, so a spinner holds the wake until the spin window ends (with `"forever"`, the trial hangs). For monoio the never-park lever is therefore not available on wake; that is a result about monoio's design, not a missing trial.

On glommio-knob, `spinner_us` on `wake` is refused for the same reason: glommio takes a wake sent from another thread only when it parks or preempts, so a spinner holds the wake until the spin window ends.

`spinner_us="forever"` is refused on monoio-knob and glommio-knob. Those runtimes handle timers and cross-thread wakes only in park or preemption, so a never-ending spinner starves the measurement (monoio hangs; glommio is starved until its preemption at about 100 ms).

On monoio-knob and glommio-knob, a spinner is accepted only on `timer1ms` or `timer100us`, and only up to the timer interval (1000 us and 100 us). While the self-waking spinner keeps the task queue full, these runtimes serve timers and I/O only when the spin window closes, so a longer window, or a spinner on echo, spawn or wake, holds every sample late. `timer=timerfd` does not change this on monoio: the timerfd completion is also taken only when the window closes. The 1000 us cell on timer1ms works because its window closes just before the deadline.

On tokio-knob, `timer` or `driven` without `flavor` is refused and the message names the missing `flavor`. The runtime builder otherwise reports `unknown flavor None`.

Reference: glommio `spin_before_park`.

### What the diagnostic showed

One diagnostic run (`art2-r2-1797660779-96856`) on one c7i.2xlarge, 0.2 s warmup and 0.5 s measure. This is not a registered result: each timer1ms cell has about 500 samples, so its p99 rests on about 5 values. On timer1ms, `spinner_us=1000` against no spinner, at one core of CPU: smol p99 194.7 to 1.5 us, glommio 197.9 to 4.9, monoio-timerfd 191.5 to 5.3, compio 185.9 to 7.4. tokio driven wake with `forever`: p99 4.4 to 1.3 us. smol wake gets worse with a spinner (4.5 to about 35 us). On the same run, `spinner_us=50` on timer1ms left voluntary context switches about equal to the sample count, while `spinner_us=1000` dropped them to 0 or 1 for smol, glommio and monoio-timerfd. compio kept a high switch count because its driver still waits until the next timer.

## `driven` = `true`

On `tokio-knob`, `driven=true` runs the measuring future on a runtime worker through `block_on_driven`, the same position as the older `worker_driven` key. The output record carries `"position": "worker"` or `"position": "block_on"` so the two positions are never mixed. `driven` without `flavor` is refused; the message names the missing `flavor`.

# A planted wait: `ARL_PLANT_NS` = N

An environment variable, not an `ARL_KNOBS` field. In `wake` and `timer1ms` each sample waits at least N ns in a busy loop on `Instant`, the clock that times the samples. The wait is the last thing before the clock read that ends the sample, and it is the same function for every runtime and for the two controls. It is there to test the measuring: a comparison that does not call a runtime slower with 200 ns planted in it would not see a real loss of that size either.

The record then has `planted_ns: N`. Without the variable it has no such field, and a sample pays for one load and one branch. The variable is read once, before the runtime starts. Any other workload refuses it, and so does a value that is not a positive whole number or is above 1000000000, one second (exit 2, no record). `scripts/knob_sweep.sh` takes it from a trial's own line only: set around the sweep it would be in every run, and the sweep ends with exit 2 before the first.

# Where the notifier ran: `notifier_wakes_per_cpu`

No setting: every record of `wake` has it. The thread that sends the wakes may use every CPU of the process except the runtime's own, and it moves between them. A wake from the other hardware thread of the runtime's core takes another time than one from another core, so two runs of one setting can differ by this alone. `{"0": 41210, "2": 388021}` says that 41,210 wakes were sent from CPU 0 and 388,021 from CPU 2; a CPU without a wake is left out. The counts include the warm-up, so they add up to `count` plus the wakes of the warm-up.

The notifier counts right after it has sent a wake, with `sched_getcpu` and an array on its own stack. That is after the stamp, so it is outside the timed span. It is not pinned for this.

# Ring flags (W3)

These `ARL_KNOBS` fields apply to `uring-fixed`. Unknown keys and unknown values are refused (exit 2, no record). A kernel refusal of setup, `register_buffers`, or `register_files` is `NOT RUN` with exit 3, the same as the existing uring-fixed path. `uring-fixed` still needs `registered: true|false`.

The run record carries `uring_probe.flags`, the setup flags that were on the ring, and `uring_probe.sqpoll`. Flags that io-uring 0.6.4 `Parameters` exposes (`sqpoll`, `single_issuer`) come from the params the kernel returned. `coop_taskrun`, `defer_taskrun`, `sq_thread_cpu`, `registered_files` and `linked` are listed under `uring_probe.requested`: that crate version does not expose those bits. `enters_per_rt` is the number of `io_uring_enter` calls in the measured section divided by the measured round-trip count.

W3 adds `uring_probe` and `enters_per_rt` to uring-fixed records, and `requested` to monoio and compio probes. The default path makes the same kernel calls as main, but the record is not text-identical, so cmp base records must not be compared as text with W3 records.

## `coop_taskrun` = `true`

Calls `Builder::setup_coop_taskrun` (`IORING_SETUP_COOP_TASKRUN`). Completions are processed at the next kernel/user transition instead of interrupting the running task. Kernel 5.19 or later.

Reference: liburing `io_uring_setup(2)`, `IORING_SETUP_COOP_TASKRUN`.

## `single_issuer` = `true`

Calls `Builder::setup_single_issuer` (`IORING_SETUP_SINGLE_ISSUER`). The kernel requires that submissions come from one task. Kernel 6.0 or later.

Reference: liburing `io_uring_setup(2)`, `IORING_SETUP_SINGLE_ISSUER`.

## `defer_taskrun` = `true`

Calls `Builder::setup_single_issuer` and `Builder::setup_defer_taskrun` (`IORING_SETUP_DEFER_TASKRUN`). The kernel requires `SINGLE_ISSUER`. Work runs when the application enters with `IORING_ENTER_GETEVENTS`. Kernel 6.1 or later. Combining this with `sqpoll_idle_ms` is refused.

Reference: liburing `io_uring_setup(2)`, `IORING_SETUP_DEFER_TASKRUN`. Jens Axboe's io_uring notes on deferred task run.

## `sqpoll_idle_ms` = N

Calls `Builder::setup_sqpoll(N)` (`IORING_SETUP_SQPOLL`) with idle time N milliseconds. A kernel thread polls the submission queue. After the idle timeout it sleeps and sets `IORING_SQ_NEED_WAKEUP`. Submission then wakes it with `io_uring_enter` only when that flag is set. Completions are read by spinning on the CQ ring; the wait path does not call `submit_and_wait`. The probe records `sqpoll: true` and a live `SqThread` pid.

Unprivileged SQPOLL needs a kernel that allows it (5.13 on many stable kernels; some older kernels need `CAP_SYS_NICE`). A refusal is `NOT RUN`.

Reference: liburing `io_uring_setup(2)`, `IORING_SETUP_SQPOLL`; `io_uring_enter(2)`, `IORING_ENTER_SQ_WAKEUP`. Jens Axboe's io_uring and networking notes on SQPOLL.

## `sq_thread_cpu` = N

Calls `Builder::setup_sqpoll_cpu(N)` (`IORING_SETUP_SQ_AFF`). Pins the SQPOLL thread to CPU N. Refused without `sqpoll_idle_ms`.

On `monoio-knob`, the same knob is accepted with `sqpoll_idle_ms`. monoio 0.2.4 has no `sq_thread_cpu` method of its own; `RuntimeBuilder::uring_builder` takes an `io_uring::Builder`, and io-uring 0.6.4 exposes `setup_sqpoll_cpu`, which is the path used here.

Reference: liburing `io_uring_setup(2)`, `IORING_SETUP_SQ_AFF`.

## `registered_files` = `true`

Registers the client and server socket fds with `IORING_REGISTER_FILES` and submits ops with the `Fixed` fd type (`IOSQE_FIXED_FILE`). The registered-buffers path is unchanged and can be combined with this knob.

Reference: liburing `io_uring_register(2)`, `IORING_REGISTER_FILES`.

## `linked` = `true`

Submits each echo round trip as one chain: client write with `IOSQE_IO_LINK`, server read with `IO_LINK`, server write with `IO_LINK`, client read. One `io_uring_enter` (or one SQPOLL kick) submits the chain, so `enters_per_rt` stays at most 1.05 on a successful run. `entries` must be at least 4. Each hop must transfer the full payload; a short transfer is an error.

Reference: liburing SQE flags, `IOSQE_IO_LINK`.

`coop_taskrun` and `defer_taskrun` are refused with `sqpoll_idle_ms` (exit 2): the kernel refuses both with SQPOLL on every version, so the pair is a bad setting, not a kernel limit. On a 6.1+ kernel the W3 checks treat any NOT RUN as a failure, since every W3 flag exists there.

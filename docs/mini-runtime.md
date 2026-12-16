# `mini`: our own minimal async runtime, one design choice per step (LOCAL)

All numbers here are **LOCAL**: a 2-vCPU Reason cloud VM (x86_64 Intel Xeon), not AWS, no AWS spend.
They show direction and size of effects on this host; they are not the study's final numbers.

## Design steps (cumulative; `MINI_STEP=n`, code in `src/mini.rs`, tests in `tests/mini.rs`)

Since PR 83, `src/mini.rs` checks the results of three system calls (`epoll_wait`, eventfd read and write) inside the timed part. The numbers below were measured before that.

| Step | One change vs previous step | Mechanism hypothesis |
|---|---|---|
| s1 | Baseline design: single-thread FIFO run queue (one lock per batch), edge-triggered epoll I/O driver, binary-heap timers, park in `epoll_wait` when idle (eventfd for cross-thread wakes), unpinned | Reference point |
| s2 | Pin the runtime thread to core 1 (`MINI_CORE`; core 0 refused) | No migrations; warm caches |
| s3 | Busy-poll: `epoll_wait(timeout=0)` every loop, never park, no eventfd writes | Removes wakeup cost and `epoll_wait`'s millisecond timeout rounding |
| s4 | Cache one `Waker` per task slot instead of allocating one per poll | Removes an `Arc` allocation per poll |

Each step was written test-first (the new test failed to compile before the change, then passed).
Not built in this PR: timer wheel, io_uring driver, allocator swap (allocator ablation is in docs/findings/interim-findings-local.md).

## Method

`scripts/knob_sweep.sh` with `configs/mini/trials.txt`: busypoll-base (no-runtime floor, pinned to core 1) and mini-s1..s4;
workloads spawn, wake, timer100us, timer1ms, echo64, echo4k; 5 reps each, 0.5 s warmup + 2 s measurement per run,
seeded shuffled order (seed 20261212). 150 runs, raw JSON + `index.csv` in `results/mini-local/`.
`scripts/mini_summary.py` gives, per percentile, the median across runs and the difference of medians vs the
previous step and vs busypoll-base with a seeded 95% percentile bootstrap CI. Full tables: `results/mini-local/summary.md`.
n = 5 runs per cell, so CIs are wide at p99.9.

## Findings table (LOCAL; µs; Δ = median difference [95% CI])

| Step | Workload | p50 | Δp50 vs prev | p99 | Δp99 vs prev | p99.9 | Δp99.9 vs prev | Δp50 vs busypoll |
|---|---|---|---|---|---|---|---|---|
| s2 pin | wake | 5.8 | +0.1 [-0.0, 0.2] | 6.1 | 0.0 [-0.2, 0.2] | 10.3 | 0.0 [-0.4, 0.4] | 1.6 [1.5, 1.7] |
| s2 pin | echo4k | 5.8 | 0.0 [-0.0, 0.1] | 6.1 | -1.5 [-3.0, -0.1] | 10.2 | -0.2 [-2.3, 0.1] | -2.6 [-2.8, -2.3] |
| s3 busy-poll | timer100us | 0.4 | -955.0 [-955.0, -954.5] | 0.6 | -957.4 [-973.8, -956.4] | 3.6 | -977.3 [-987.1, -964.0] | 0.3 [0.3, 0.4] |
| s3 busy-poll | timer1ms | 0.5 | -54.4 [-54.5, -54.4] | 0.6 | -56.6 [-79.3, -56.5] | 3.9 | -87.2 [-403.6, 677.4] | 0.4 [0.4, 0.4] |
| s3 busy-poll | wake | 0.9 | -4.9 [-4.9, -4.8] | 1.1 | -5.0 [-5.0, -4.8] | 3.8 | -6.5 [-6.6, -6.0] | -3.2 [-3.3, -3.2] |
| s4 cached wakers | spawn | 0.5 | -0.0 [-0.1, -0.0] | 0.5 | -0.0 [-0.1, -0.0] | 0.6 | -0.1 [-0.6, -0.0] | 0.5 [0.4, 0.5] |
| s4 cached wakers | all others | | no CI excludes 0 at p50 | | | | | |
| s1 (start) | spawn / echo64 | 0.5 / 5.3 | n/a | 0.6 / 5.6 | n/a | 0.8 / 9.6 | n/a | +0.5 / -0.9 |

## What this means

1. **Parking in `epoll_wait` is the timer killer.** Its timeout is in whole milliseconds, so s1/s2 wake a 100 µs sleep after ~1 ms
   (+955 µs) and a 1 ms sleep at the next ms boundary (+55 µs). Busy-polling (s3) brings both to 0.4-0.5 µs p50, within 0.3-0.4 µs of the
   no-runtime floor. A parking runtime would need `epoll_pwait2` or a timerfd for sub-ms timers (not tested here).
2. **Pinning alone does not change cross-thread wake** (s2 vs s1: +0.1 µs p50, CI includes 0) once the notifier
   thread is kept off the runtime's core. **Busy-polling then cuts wake by 4.9 µs p50** (6.5 µs p99.9), since no eventfd
   write or `epoll_wait` wakeup is needed. The round-1 numbers (pin −3.5 µs, busy-poll +2.0 µs) were an artefact:
   the notifier inherited the core-1 pin and shared the runtime's core (CI/CD r1, PR #26); fixed and rerun in PR #26; the rerun's source is identical to main merge commit 337b7f5 (`src/`, `scripts/`, Cargo files), which index.csv now cites because the squash merge removed the branch commits.
3. **Waker caching is noise-level here** (spawn p99.9 -0.1 µs, CI barely excludes 0). Allocation per poll costs tens of ns, below these workloads' resolution.
4. **mini beats busypoll-base on echo** (echo4k p50 -2.6 µs). That is a harness asymmetry, not a runtime win: mini runs client and server
   as tasks on one thread, while busypoll-base puts the server on a second spinning thread on another core. Treat echo vs busypoll as non-comparable
   until both use the same topology.
5. Spawn is ~0.5 µs over the floor in every step: the boxed task, `Rc` join state and the mutex-guarded run queue. The next candidate change is
   a lock-free local run queue.

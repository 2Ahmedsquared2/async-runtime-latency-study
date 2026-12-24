# `mini`: our own minimal async runtime, one design choice per step (LOCAL)

The runtime of the article's "My Runtime" section is `rt2` (`docs/rt2.md`), not this one. `mini` is the earlier one.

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

## `mini-knob`: each mechanism as its own switch

Status: **measured in one throughput test; no round of A8 is reported here.** Everything above is LOCAL and was measured before these switches existed. The registration for
the rounds that will use them, **amendment A8, is approved by Ahmed** (2026-12-18 in chat, confirmed again 2026-12-19), and this
page reports no round under it. `mini-knob` ran with its defaults in the first throughput test (T1, runs art2-rtput-1798021656-24936 and
art2-rtput-1798021665-25084; the reports are on the branch `results-article-data`). The smoke runs (0.1 s warmup, 0.2 s measure) only check that every switch runs, so nothing in this section is a result.

Bench of this branch (run art2-r2-1797665980-93750, 10 reps per arm, spawn band ±2%): the default build equals main within noise
at all four loads on every workload, so `mini` and every other runtime measure as before. The feature build's `mini-knob {}` is 4-6%
slower than main's `mini` on spawn. That is the layout effect, so a `mini-knob` setting is only ever compared with `mini-knob {}` from the same feature binary.

`mini-knob` is a **copy** of `mini` (`src/mini_knob.rs`), with its design choices as settings. It is a copy because sharing `mini`'s code cost 3 to 4 percent on spawn in two AWS benches: one with the base and tuned loops split, and one with a single loop. Plain `mini` is meant to be unchanged, so the switches live in the copy and `src/mini.rs` stays the file on main.

The copy is behind the cargo feature `mini-knob`, off by default. Three later AWS benches found plain `mini` spawn about 3% slower than main whenever `mini-knob` was compiled into the same binary, even though `src/mini.rs` was byte-identical to main. The release build uses `lto = "fat"` and `codegen-units = 1`, so added code changes layout and inlining for every runtime in the binary. That is the effect in Mytkowicz et al. 2009, "Producing Wrong Data Without Doing Anything Obviously Wrong!": a measurement can move from layout alone. The default build therefore compiles the same runtime code as main. A default binary has no `mini-knob` arm at all, not even a refusal, since that arm would itself change the layout: it fails as an unknown runtime.

Mini rounds compare `mini-knob` settings against `mini-knob` `{}` inside one binary built with `--features mini-knob`, so layout is the same on both arms.

Run it as `ARL_KNOBS='<json>' <binary> mini-knob <workload> <warmup_s> <measure_s> <out.json>`, after `cargo build --release --features mini-knob --target-dir target/mini-knob`, with `target/mini-knob/release/async-runtime-latency` as the binary. The separate target dir keeps the default binary in `target/release` untouched.
The base is `ARL_KNOBS={}`: the step 1 design (park in `epoll_wait` with a whole-millisecond timeout, I/O polled after every batch, one `Waker`
allocated per poll, unpinned). `MINI_STEP` and the `mini` runtime are unchanged. A key or value that is not in the table is refused with
exit 2, so a trial can never run with a switch that did nothing. A kernel that refuses a switch exits 3 with `NOT RUN`; that trial has no score.
The output JSON records the settings it ran with (`mini_knobs`).

Timer slack is **not** a `mini-knob` switch. Use W1's `ARL_TIMERSLACK_NS` (parsed in `src/lib.rs` `parse_timerslack_ns`, applied in `main` before any runtime starts). The simpler choice was to drop PR 105's `timer_slack_ns` knob and its `src/slack.rs` / `ARL_TIMER_SLACK_NS`, and point at W1.

| Switch (values in the A8 draft) | What it does | Where the idea comes from |
|---|---|---|
| `timer`: `"builtin"` | The base's whole-millisecond `epoll_wait`, named out loud. Same as leaving `timer` out. | The base. |
| `timer`: `"pwait2"` | Parks in `epoll_pwait2` with a nanosecond timeout, so a 100 µs sleep is not rounded up to 1 ms. | Point 1 of "What this means" above: whole-millisecond parking is what costs `mini` its sub-millisecond timers. The A8 draft also cites a large monoio timerfd gain; that figure is in the design note, not checked here. |
| `timer`: `"timerfd"` | One `timerfd` in the epoll set, armed to the earliest deadline, then `epoll_wait(-1)`. | Same. |
| `event_interval`: `61`, `256` | Poll I/O after every N task polls instead of after every batch. Also acts under `never_park`. | compio's `event_interval`; 256 won round 1 for compio (`docs/round3-registration.md`, "Noticed after round 1"). For `mini` the base polls every batch, not every 61 polls, so `61` is also a change from base. |
| `spin_us`: `10`, `50` | Before parking, spin for this long on the run queue and a zero-timeout poll. | glommio's spin-before-park; `glommio-spin10` was the best round 1 glommio score, wake 0.950 and 0.969, no practical difference (`docs/round3-registration.md`). |
| `pin_core`: `3` | Pin the runtime thread to that core (core 0 is refused). | Step 2 above; `pin_core 3` in `docs/round3-registration.md`. The A8 draft cites a smol wake gain from pinning and none for compio or monoio; those numbers are in the design note, not checked here. |
| `cached_wakers`: `true` | One `Waker` per task slot instead of one per poll. | Step 4 above: noise level locally (point 3). |
| `never_park`: `true` | Busy-poll with a zero timeout, never park (step 3). | Step 3 above. It burns a core at 100% when idle, so A8 keeps it out of the main final and reports it as its own labelled run. Refused together with `timer` or `spin_us`, which would have nothing to act on. |
| `local_queue`: `true` | Owner-thread wakes push to an unlocked local queue; other threads still use the mutex and eventfd. | See "Fast queue switches". |
| `reuse_batch`: `true` | Keep one batch `Vec` and `clear()` it each loop. | See "Fast queue switches". |
| `skip_idle_poll`: `true` | Skip `epoll_wait(0)` while the ready queue is non-empty, at most `io_every` batches in a row. Refused together with `event_interval`, which never reaches the skip. | See "Fast queue switches". |
| `io_every`: `1`..=`65536` | Bound on skipped busy batches. Default 61. Accepted only with `skip_idle_poll`. | tokio's `event_interval`. |

Upper bounds (a larger value is refused with exit 2, so a typo cannot turn one switch into another): `spin_us` 1,000,000 (a huge spin is `never_park`), `event_interval` 65,536 (a huge one never polls I/O while the queue is busy), `io_every` 65,536 (same idea), `pin_core` 1023 (`CPU_SETSIZE` minus 1, the highest core `core_affinity` accepts). Timer slack uses W1's cap on `ARL_TIMERSLACK_NS` (1 through `i32::MAX`).

## Fast queue switches

`{}` stays today's path: a `Mutex<VecDeque<usize>>` ready queue, a fresh batch `Vec` each loop, and `epoll_wait(0)` after every batch. Each switch below is off unless it is set.

- `local_queue`: `true` — a wake on the runtime thread (`std::thread::current().id()` equals `Shared.owner`) pushes to an `UnsafeCell<VecDeque<usize>>` with no lock. A wake from another thread still takes the mutex and writes the eventfd. The run loop drains the local queue first, then the locked one. Only the owner thread touches the local queue. The idea is tokio's LIFO slot and local run queue, and glommio's single-thread executor queue.
- `reuse_batch`: `true` — the runtime keeps one batch `Vec` and `clear()`s it each loop, instead of allocating a new one.
- `skip_idle_poll`: `true` — while the ready queue is non-empty, skip the non-blocking `epoll_wait(0)`, but at most `io_every` batches in a row so I/O is never starved. `io_every` defaults to 61, the same idea as tokio's `event_interval`. `io_every` without `skip_idle_poll`, or outside `1..=65536`, is refused with exit 2. `skip_idle_poll` together with `event_interval` is refused with exit 2 (`skip_idle_poll cannot act when event_interval is set`), because the interval path never reaches the skip.

Limits: one thread, no work stealing, no fairness, no timer cancellation, and it was written after the four workloads
(spawn, wake, timer1ms, echo64) were known. The design and the amendment draft are in internal notes,
not in this repo.

Check: `src/mini.rs` is byte-identical to main (`tests/sh/mini_unchanged.sh`, and `mini_rs_matches_main` in `tests/mini.rs`). The default binary fails on `mini-knob` as an unknown runtime (`default_binary_refuses_mini_knob` in `tests/mini.rs`). `tests/mini.rs` cases for the switches run only with `--features mini-knob`. `tests/sh/mini_knob_smoke.sh [binary]` builds with `--features mini-knob` when no binary is given, then runs every workload for the base and for each single switch (0.1 s warmup, 0.2 s measure), and fails
if any run exits non-zero, if the output JSON does not name the settings it ran with, if an unknown key is not refused with exit 2, or if `timer_slack_ns` is accepted as a switch. It needs Linux; `scripts/local-checks.sh` runs it with the other shell tests.

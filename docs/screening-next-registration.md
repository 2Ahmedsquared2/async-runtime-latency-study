# Next screening pass: tokio worker-driven (registration)

Added 2026-12-18 after round 1, from a mechanism found in tokio's source; exploratory.

Round 1's registered files (`configs/round1/screening.trials`, `configs/round1/knobs.json`) are not touched. The trials for this
pass are in `configs/screening-next/screening.trials`. This page says what they test and what a result can and cannot mean.

## The question

Every tokio workload in this harness runs inside `Runtime::block_on`. On a multi-thread runtime, `block_on` runs the future on
the calling thread, which is not a worker. A `tokio::spawn` from a non-worker thread takes the remote path: the task is pushed
to the inject queue and a parked worker is woken (`push_remote_task` and `notify_parked_remote` in tokio's
`scheduler/multi_thread/worker.rs`, tokio 1.54.1, `schedule_task` at line 1354: a thread that holds no worker core falls through to
"Otherwise, use the inject queue", <https://docs.rs/crate/tokio/1.54.1/source/src/runtime/scheduler/multi_thread/worker.rs>). The `JoinHandle` completion then has to wake the `block_on` thread. One
`spawn` sample is therefore two cross-thread wake-ups, where `current_thread` needs none. In echo64 the client loop stays on
the `block_on` thread and the server task runs on a worker, so each round trip crosses threads too.

So part of round 1's multi-thread against current-thread gap (spawn ratio 0.058, echo64 0.134) may come from how the harness
drives tokio, and not from the scheduler. This pass separates the two.

## The trials

| trial | `ARL_KNOBS` | what it is |
|---|---|---|
| `tokio-base` | `{"flavor":"multi_thread"}` | round 1's baseline: measuring loop in `block_on` on the calling thread |
| `tokio-ct` | `{"flavor":"current_thread"}` | round 1's current-thread trial, as before |
| `tokio-worker-driven` | `{"flavor":"multi_thread","worker_driven":true}` | the same loop spawned onto the runtime and awaited, so it runs on a worker |

`worker_driven` is accepted only with `"flavor":"multi_thread"`. The output records `measure_thread`, the name of the thread
the loop ran on, so a result file shows where it ran. Without the setting nothing in the output or the code path changes.

## How to read a result

- A result says how much of the gap is the cost of handing work from a caller thread to the pool, and how much remains when the
  loop sits on a worker. Neither number is "tokio's speed". The article should say what each one measures.
- With the loop on a worker, a spawn from it uses the worker's local queue, and a single worker can be both the producer and the
  consumer. The other workers can still steal, so this variant is not identical to `current_thread` either.
- The other workloads (`wake`, `timer1ms`) also move to the worker. `wake` still has its notifier on a separate thread by design.
- Same rules as the other passes: one process run's p99 is the unit, ratios within one host and one pass, no absolute
  comparison between hosts. This pass has no frozen test plan of its own beyond that and is titled exploratory.

## Not done here

No host has run it. No launcher can run these files yet: `scripts/round2_launch.sh` and `scripts/round2_user_data.sh` pick the trials file
from `ROUND` only (a fixed table, `configs/round$ROUND/trials`) and ignore any path passed in, so a `TRIALS=` setting is dropped
without a word. Running a file from `configs/screening-next/` needs a launcher change and its mock-host test, which come in a
follow-up PR.

# Additions of 2026-12-18 (all exploratory)

Each addition below was written on 2026-12-18, before any host ran it, from a mechanism in the researcher's notes of the same
day. Source for all three: `projects/article-2/knowledge/round1-explanations-2026-12-18.md` of the claude-cto workspace, section
numbers given per addition. The ratios it quotes are round 1's, picked for looking good, and so overstated. No ROUND=3 result
was opened. Each of these is exploratory and has no frozen test plan.

## Idea 1: compio `event_interval` 128, 512, 1024, 2048

- File: `configs/screening-next/compio-event-interval.trials` (base, and 128, 256, 512, 1024, 2048; 256 is round 1's winner and
  is in it as the comparator). Run with `WORKLOADS=spawn`.
- Grid differs from the explanations file (section 2(a) lists 128, 192, 384, 512, 2048): 192 and 384 are not run, 256 and 1024 are
  added. The grid was set in the task brief, not derived from the mechanism. What it costs: the predicted step lies between 128 and
  256, and this grid brackets it without resolving it; a step found there would need a follow-up at 192 to place it.
- Mechanism (explanations, section 1.2): compio polls at most `event_interval` tasks, then makes a zero-timeout driver poll, an
  `io_uring_enter` syscall when the completion queue is empty. In `spawn` one sample is about two task polls, so with 61 about one
  sample in 30 pays the syscall (above 1%, so p99 is in the slow mode), and with 256 about one in 128 (below 1%, so p99 is in the
  fast mode). Round 1's "16x" is then mostly a percentile crossing a threshold. Source: compio-runtime 0.6.3
  `src/runtime/mod.rs`, <https://docs.rs/crate/compio-runtime/0.6.3/source/src/runtime/mod.rs>.
- Prediction (written before the run, can fail): p99 steps down between 128 and 256; p99.9 of 256 still shows the slow mode of about
  4 us and needs about 2,000 to leave it; the mean falls about in proportion to the syscalls per sample.
- Reporting: p50, p99, p99.9 and the mean. `scripts/screening_next_summary.py` prints all four per cell. The index files have no
  mean column, so it reads the mean from each run's JSON file; a cell where any run's file is missing prints n/a. It imports
  `scripts/round1_percentiles.py` and does not change it. A cell is one label (pass) on one host (index file): passes and hosts are
  never pooled, and the table has a label and an index column, and no registered report of round 1 changes. p99.9 is n/a for a cell
  with a run under 100,000 samples, as in round 1.

## Idea 3: a pass with only the CPU idle states turned off

- Script option: `TUNE_ONLY=idle` for `scripts/round2_host_tune.sh`. It turns off every idle state but state0 on `PIN_CPUS` and
  does nothing else: no cpuset partition, no workqueue mask, no governor, no irqbalance stop. `TUNE_FILE` then has a line
  `tune_only=idle`. Any other value is refused with exit 2 before anything is written. Test: `tests/sh/round2_tune_idle_only.sh`.
- Trials: `configs/screening-next/idle-only.trials`, the base trial of each of the five runtimes. All four workloads.
- Mechanism (explanations, section 1.4): in a VM an idle vCPU halts, a VM exit, and waking it needs the host to run the vCPU again.
  Keeping the guest polling should remove most of the 200 us unpinned timer tails seen in round 1, which the pinned pass changed
  together with five other things and measured second, after a reboot. Kernel pages to check (not read by the researcher):
  <https://docs.kernel.org/virt/guest-halt-polling.html>, <https://docs.kernel.org/admin-guide/pm/cpuidle.html>.
- How the pass is meant to run: on a fresh host, no isolation, `PIN_CPUS` set to **all** CPUs of the host for the tune only, and
  not passed to `knob_sweep.sh`, so threads are not pinned. The label is its own (`aws-idleonly`). Compare it with the same
  host's `aws-unpinned` pass (which runs before) and its `aws-pinned` pass: what it can say is how much of the gap between the two
  an idle-state change alone gets, with pass order still confounded.
- Not done: no launcher phase runs it yet. `round2_user_data.sh` has two phases (unpinned, then a reboot and pinned); a third
  phase or a flag there is a change to the launcher and its mock-host test, and is left to the PR that launches this pass.
  Whether the host exposes idle states at all is shown by `idle_states_off=` in `tune.txt`; if it reads `0 of 0` the pass is void.

## Idea 7: glommio `preempt_timer_us` 100 and 1000, echo64 only

- File: `configs/screening-next/glommio-preempt.trials` (base, 100 us, 1000 us). Run with `WORKLOADS=echo64`. 10 us is not in it: it
  hangs (round 1, `rounds3-4-search-plan-2026-12-17.md` section 4). 1000 us is round 1's `glommio-preempt1ms` line unchanged,
  here as the same-pass comparator. This differs from the explanations file (section 2(a) lists 100 and 250 us): 1000 us replaces
  250 us because round 1 measured 1000 us, so it gives a same-pass comparator for a known result, at the price of not testing 250 us.
- Mechanism (explanations, section 1.7): each expiry of the preempt timer forces a trip through the reactor, and with one task
  queue there is nothing to be fair to. 1 ms was 1.8x worse on echo64. The pass looks for where between 10 us and 1 ms the
  harm starts. Source: glommio 0.9.0 `src/reactor.rs` and `src/sys/uring.rs`, <https://docs.rs/crate/glommio/0.9.0/source/src/sys/uring.rs>.
- Timeout: `knob_sweep.sh` already stops a run after warm-up + measure + `TRIAL_GRACE_S` (default 60 s), records it as `FAILED` in
  `status.txt` and goes on, so no new timeout is needed. If 100 us hangs, that costs 60 s a run; set `TRIAL_GRACE_S=15` for this pass.
  A hang is a result: it is counted and reported, not dropped.

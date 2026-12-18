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

No host has run it. The launcher scripts take a trials file path; this file has not been run through them yet.

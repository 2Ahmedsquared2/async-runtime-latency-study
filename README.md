# async-runtime-latency-study

I wanted to know how much tail latency you pay for picking one Rust async runtime over another, so this measures runtimes on the same small workloads.

The repository holds two studies. The first measured tokio multi-thread, tokio current-thread and smol with their defaults (see "The first study" below). The second measured tokio, smol, monoio, glommio and compio with their defaults and after tuning each one, and is the one behind the article on tuning the five runtimes. Most of the repository is about the second.

## The second study: five runtimes, defaults and tuned

Runtimes: tokio, smol, monoio, glommio and compio. A raw io_uring arm with no runtime (`uring-base`) is measured beside them as a reference.

Latency tests, p99 per run:

- `spawn`: start a task and wait for it.
- `wake`: another thread wakes a sleeping task.
- `timer1ms`: how late a 1 ms sleep ends.
- `echo64`: a 64-byte message echoed over loopback TCP, one message at a time.

Throughput tests (`echo64r` with 64-byte messages, `echo4kr` with 4 KB): an echo server on one core with 64 connections and an open-loop load generator. The score is the highest rate of requests per second at which p99 stays at or under 1 ms.

How it was run:

- **Search rounds.** Each runtime got four rounds of changes to its settings, 10 runs per setup on two AWS hosts (c7i.2xlarge). The results of one round decided what the next one tried. The rules are in `docs/feedback-rounds.md` and `docs/round3-registration.md`. The registration was first written before any result was read, and every later change is in it as a dated amendment that says what was known at the time.
- **The comparison.** The defaults and the final setup of every runtime, 30 runs each, on three new hosts, in two passes: an ordinary one (`aws-unpinned`) and a quiet one with cores set aside (`aws-pinned`). The setups are in `configs/comparison/trials`.
- **Throughput.** The defaults and the final setups again, then TCP_NODELAY off on tokio, smol and glommio. The trials are in `configs/throughput/`, the rules in amendments A12 to A21 of the registration.

The final setup of each runtime, as in `configs/comparison/trials`:

| runtime | final setup |
|---|---|
| tokio | `worker_threads` 1 |
| smol | the calling thread pinned to a core, TCP_NODELAY off |
| monoio | `timerfd` timer, `pin_core` 3, `coop_taskrun` |
| glommio | `pin_core` 3, `spin_before_park_us` 7 |
| compio | `event_interval` 256, `pin_core` 3 |

Some of the settings are described in `docs/knobs.md`; the settings each runtime accepts are in `src/adapters.rs`.

## Results

The reports and the raw files are on the branch [`results-article-data`](https://github.com/2Ahmedsquared2/async-runtime-latency-study/tree/results-article-data/results). Its [`results/README.md`](https://github.com/2Ahmedsquared2/async-runtime-latency-study/blob/results-article-data/results/README.md) says which file holds which part of the article, how to read a report, and which lines in a report can mislead. `docs/publishing-results.md` says how a run is checked before it is published and how to score it again.

`results/` on `main` holds the reports of the first search rounds (`results/reports/`), earlier runs and pilots.

## Own runtimes

Two runtimes written for this study are in the same binary:

- `rt2` (`docs/rt2.md`), behind the cargo feature `rt2`, off by default: a single-threaded runtime with spawn, wake, timers and TCP. It is the runtime of the article's "My Runtime" section. It is not one of the five in the comparison. Amendment A22 of the registration says how it is measured beside them.
- `mini` and `mini-knob` (`docs/mini-runtime.md`): an earlier minimal runtime, built one design choice per step. `mini-knob` is behind the cargo feature of the same name and ran with its defaults in the first throughput test.

## Running it

Linux only: glommio and the raw io_uring reference need io_uring.

```bash
cargo build --release --locked
cargo test --release          # unit tests + shell tests for the scripts
./target/release/async-runtime-latency <runtime> <workload> <warmup_s> <measure_s> <out.json>
```

Each process run is one (runtime, workload) cell: the warm-up is thrown away, then the measured time is recorded into an HdrHistogram (3 significant digits). The output JSON has p50/p90/p99/p99.9/p99.99/max plus the full histogram (base64, V2 format) so you can recompute anything later.

A line of a trials file is `name|binary|runtime|ENV=VAL;ENV2=VAL2`: the runtime name to pass and the environment to set. For example, `tokio-final` in `configs/comparison/trials` is the runtime `tokio-knob` with `ARL_KNOBS={"flavor":"multi_thread","worker_threads":1}`.

`scripts/round2_launch.sh` starts the AWS runs (`docs/round2-plan.md`). It prints a plan and launches nothing by default.

## The first study

tokio multi-thread, tokio current-thread and smol with their defaults. Workloads: cross-thread wake (OS thread notifies, task measures notify to poll), spawn+join, timer overshoot at 100 us and 1 ms, and TCP loopback echo with 64 B and 4 KB messages. 5 s warm-up, then 30 s measured. The matrix runs every cell 10 times in a shuffled order, records CPU steal for each run, and is done once pinned and once unpinned.

```bash
scripts/run_matrix.sh                         # unpinned, ~1h45 with defaults
PIN="taskset -c 1" scripts/run_matrix.sh      # pinned
```

Knobs are environment variables: `RUNS`, `WARMUP_S`, `MEASURE_S`, `HOST_LABEL`, `PIN`, `SEED`. Output goes to `data/<host_label>/<pinned|unpinned>/` with `environment.json`, `order.txt`, `seed.txt`, `steal.csv` and one JSON per run. If it gets interrupted, run the same command again and it picks up where it stopped.

`data/local/` is from a 2-vCPU cloud dev VM, not AWS. It shows the harness works end to end. Don't read much into the numbers: a shared 2-core box is noisy and tokio-mt only gets 2 workers there.

## Known limits

- In the first study, the pinned variant only pins the whole process to a CPU set. Runtime worker threads aren't pinned one by one. In the second study, `pin_core` pins the runtime's thread; on smol it pins only the thread that calls into smol, and smol's own threads may use every other CPU.
- On Tokio, `timer100us` measures Tokio's timer granularity (about 1 ms), not a 100 us timer: Tokio rounds sleeps up to its 1 ms wheel tick, so read that cell as granularity overshoot, not runtime quality.
- On smol, `spawn` and `fanout` cross threads: tasks go to the global executor's worker threads, so those cells include a cross-thread handoff that the single-threaded runtimes don't pay.
- Timer overshoot is clamped at 0, so a timer that fires early is recorded as 0 ns. Early fires are counted in `early_wakeups` in the output.
- Every echo is over loopback, and the latency tests are closed-loop: the next request waits for the last answer.

License: MIT or Apache-2.0, at your option. See CONTRIBUTING.md and AGENTS.md.

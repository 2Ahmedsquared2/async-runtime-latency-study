# async-runtime-latency-study

I wanted to know how much tail latency you pay for picking one Rust async runtime over another, so this measures tokio multi-thread, tokio current-thread and smol on the same small workloads.

Workloads: cross-thread wake (OS thread notifies, task measures notify to poll), spawn+join, timer overshoot at 100 us and 1 ms, and TCP loopback echo with 64 B and 4 KB messages.

Each process run is one (runtime, workload) cell: 5 s warm-up thrown away, then 30 s recorded into an HdrHistogram (3 significant digits). The output JSON has p50/p90/p99/p99.9/p99.99/max plus the full histogram (base64, V2 format) so you can recompute anything later. The matrix runs every cell 10 times in a shuffled order, records CPU steal for each run, and is done once pinned and once unpinned.

## Running it

```bash
cargo build --release --locked
cargo test --release          # unit tests + shell tests for the scripts
scripts/run_matrix.sh                         # unpinned, ~1h45 with defaults
PIN="taskset -c 1" scripts/run_matrix.sh      # pinned
```

Knobs are environment variables: `RUNS`, `WARMUP_S`, `MEASURE_S`, `HOST_LABEL`, `PIN`, `SEED`. Output goes to `data/<host_label>/<pinned|unpinned>/` with `environment.json`, `order.txt`, `seed.txt`, `steal.csv` and one JSON per run. If it gets interrupted, run the same command again and it picks up where it stopped.

`scripts/aws_run.sh` launches one on-demand instance that runs the matrix through `user_data.sh` and terminates itself.

## Data

`data/local/` is from a 2-vCPU cloud dev VM, not AWS. It shows the harness works end to end. Don't read much into the numbers: a shared 2-core box is noisy and tokio-mt only gets 2 workers there.

## Known limits

- `aws_run.sh` doesn't bring results back yet. They sit in `/tmp/results.tgz` on the instance until it shuts down. This needs an S3 upload or an SSM pull before any AWS run is worth paying for.
- The pinned variant only pins the whole process to a CPU set. Runtime worker threads aren't pinned one by one.
- On Tokio, `timer100us` measures Tokio's timer granularity (about 1 ms), not a 100 us timer: Tokio rounds sleeps up to its 1 ms wheel tick, so read that cell as granularity overshoot, not runtime quality.
- On smol, `spawn` and `fanout` cross threads: tasks go to the global executor's worker threads, so those cells include a cross-thread handoff that the single-threaded runtimes don't pay.
- The echo workload hands the buffer to the future through a raw pointer to get around the `FnMut` closure. It's sound because `measure` awaits each future before making the next one, but it's ugly.
- Timer overshoot is clamped at 0, so a timer that fires early shows up as 0 ns.

License: MIT or Apache-2.0, at your option. See CONTRIBUTING.md and AGENTS.md.

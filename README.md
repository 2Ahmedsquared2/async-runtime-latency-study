# async-runtime-latency-study

Tail latency of Rust async runtimes (tokio multi-thread, tokio current-thread, smol) on AWS.

Workloads: cross-thread wake (notify -> poll), spawn+join, timer overshoot (100 us, 1 ms), TCP loopback echo (64 B, 4 KB).
Method: per cell 5 s warm-up discarded, 30 s measured, 10 independent process runs, randomized order; HdrHistogram (3 significant digits), p50/p90/p99/p99.9/p99.99/max; CPU steal recorded per run; pinned and unpinned variants.
Data: `data/<instance-type>/<pinned|unpinned>/`, with `environment.json`.

See AGENTS.md for contribution and secret-handling rules.

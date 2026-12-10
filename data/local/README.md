# local, not AWS

Run on a 2-vCPU cloud dev VM ("Intel(R) Xeon(R) Processor"), 2026-12-10. This checks that the harness works end to end. These are not results to publish.

- Binary and runner from commit d07c5f7, which has only tokio-mt, tokio-ct and smol across 6 workloads. The fanout64/uneven/ours/hl-replay cells that were added to main later are not here.
- 5 s warm-up, 30 s measured, 10 runs per cell in shuffled order (`seed.txt`, `order.txt`). Unpinned, then pinned with `taskset -c 1`.
- `steal.csv` is CPU steal per run: up to 0.2% unpinned, about 0 pinned.

The pinned runs used a binary built from d07c5f7, while the checkout was already on the merged tree. The binary and runner match the unpinned run; only `git_commit` in pinned/environment.json shows the later commit.

Things worth knowing before you read the numbers: tokio's timer wheel has 1 ms resolution, so timer100us overshoots by about 0.9 to 1.9 ms on both tokio runtimes, while smol overshoots by about 6 us. Unpinned tokio-mt and smol on 2 cores pay for cross-core wakeups (spawn p50 14.5 us vs 0.5 us for tokio-ct). Pinning to one core removes most of that.

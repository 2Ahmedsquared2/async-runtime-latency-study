# Round 2 plan
Status: the first run finished on 2026-12-14, on code from before the bug fixes; it is a pilot only. The second run is not launched:
its settings, limits and price are in `docs/round2-second-run.md`. Changed on 2026-12-14, before any data of the second run exist: every
round runs on two hosts, because the same setup differed by up to 30% between two hosts (p99 of timer1ms).
Every number below is a PLACEHOLDER until measured.

- Trials: `configs/round2/trials` (mimalloc vs system allocator, monoio 1 ms timer fix, io_uring SQPOLL / COOP_TASKRUN / DEFER_TASKRUN / registered buffers, NIC busy-poll, all runtimes unpinned, n>=10 per cell).
- The io_uring hooks are wired (`sqpoll_idle_ms`, `coop_taskrun`, `defer_taskrun`). `monoio-timer-fix` and `nic-busypoll` are still `# NOT RUN` in the trials file: their method is undecided (reasons are there), so they must be reported NOT RUN, not as results. The binary refuses both lines.
- Measuring code: since PR 83 the small checks in `src/uring_fixed.rs` (each completion carries the number of its op) and `src/mini.rs` (the results of three system calls) sit inside the timed part, so their cost is part of every sample of those two.
- Host (pinned run): `scripts/round2_host_tune.sh` (cpuset partition of type `root` for the isolated CPUs, performance governor, every idle state but polling off on the pinned CPUs). Runs up to 2026-12-14 used `isolcpus` instead, which keeps all threads of a trial on one CPU: their `aws-pinned` rows are not comparable with later ones.
- Launch: `scripts/round2_launch.sh [plan|launch|status|collect|teardown]` (plan/dry run by default). `launch` starts `HOSTS` instances and returns (detached); each host is one block (full trial matrix, results under `host-<i>/`). Auto-tags (`project`, `round`, `run-id`, `host-index`, `auto-terminate`); a failed launch tears down; `status` runs `scripts/round2_budget_guard.sh` summed across hosts and tears down at the cap; user-data also self-shuts down. Pinning uses `scripts/round2_pick_cpus.sh` (whole cores isolated, one thread per core pinned, core 0 kept; on c7i.2xlarge this pins 3 CPUs 1,2,3 vs round 1's 4 CPUs 2-5, a deliberate change). Toolchain pinned by `rust-toolchain.toml` (1.88.0).
- Cost: PLACEHOLDER $0.357/h per host. Each host's deadline is 90% of the hours the budget pays for, shared by all hosts: 20.2 h for round 1 ($16, two hosts) and 7.6 h for round 2 ($6, two hosts). Check the live price before the launch.
- Dry-run: `scripts/round2_launch.sh` and `tests/round2_harness_test.sh`.
- The same launcher runs round 1: `ROUND=1 PHASES=1 scripts/round2_launch.sh plan` (trials `configs/round1/screening.trials`, unpinned phase only). The other settings are in the script header.
- Region: us-east-1, where the host costs $0.357/h (Tokyo: $0.4494/h). Whether the two regions give the same CPU model is not checked; each round stays in one region.
- Between trials the sweep's own steps (shuffle, hash, index row, upload) run on the benchmark CPUs. They do not overlap a measurement.
- Launch, one command per round, two hosts each. Hours and price are measuring time only, from a dry run:
  - Round 1, 78 trials, 13.9 h per host, $9.90 for both, deadline 20.2 h: `CONFIRM_LAUNCH=yes ROUND=1 PHASES=1 HOSTS=2 RUNS=10 MEASURE_S_timer1ms=30 BUDGET_USD=16 scripts/round2_launch.sh launch`
  - Round 2, 14 trials, 4.4 h per host, $3.13 for both, deadline 7.6 h: `CONFIRM_LAUNCH=yes ROUND=2 PHASES=2 HOSTS=2 RUNS=10 MEASURE_S_timer1ms=30 BUDGET_USD=6 scripts/round2_launch.sh launch`
  - Rounds 3, 4 and the comparison: not possible yet. They need a trials file, and the launcher accepts only rounds 1 and 2.

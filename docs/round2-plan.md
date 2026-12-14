# Round 2 plan (harness only; NOTHING LAUNCHED)
Status: harness + local dry-run. No AWS spend without Ahmed's explicit approval (AWS-1).
Every number below is a PLACEHOLDER until measured.

- Trials: `configs/round2/trials` (mimalloc vs system allocator, monoio 1 ms timer fix, io_uring SQPOLL / COOP_TASKRUN / DEFER_TASKRUN / registered buffers, NIC busy-poll, all runtimes unpinned, n>=10 per cell).
- The io_uring hooks are wired (`sqpoll_idle_ms`, `coop_taskrun`, `defer_taskrun`). `monoio-timer-fix` and `nic-busypoll` are still `# NOT RUN` in the trials file: their method is undecided (reasons are there), so they must be reported NOT RUN, not as results. The binary refuses both lines.
- Host (pinned run): `scripts/round2_host_tune.sh` (cpuset partition of type `root` for the isolated CPUs, performance governor, every idle state but polling off on the pinned CPUs). Runs up to 2026-12-14 used `isolcpus` instead, which keeps all threads of a trial on one CPU: their `aws-pinned` rows are not comparable with later ones.
- Launch: `scripts/round2_launch.sh [plan|launch|status|collect|teardown]` (plan/dry run by default). `launch` starts `HOSTS` instances and returns (detached); each host is one block (full trial matrix, results under `host-<i>/`). Auto-tags (`project`, `round`, `run-id`, `host-index`, `auto-terminate`); a failed launch tears down; `status` runs `scripts/round2_budget_guard.sh` summed across hosts and tears down at the cap; user-data also self-shuts down. Pinning uses `scripts/round2_pick_cpus.sh` (whole cores isolated, one thread per core pinned, core 0 kept; on c7i.2xlarge this pins 3 CPUs 1,2,3 vs round 1's 4 CPUs 2-5, a deliberate change). Toolchain pinned by `rust-toolchain.toml` (1.88.0).
- Cost: PLACEHOLDER $0.357/h x MAX_HOURS (budget $15 => about 37 h cap, expected run far shorter). Confirm the live price before approval.
- Dry-run: `scripts/round2_launch.sh` and `tests/round2_harness_test.sh`.
- The same launcher runs round 1: `ROUND=1 PHASES=1 scripts/round2_launch.sh plan` (trials `configs/round1/screening.trials`, unpinned phase only). The other settings are in the script header.

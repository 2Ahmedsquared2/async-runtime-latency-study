# Round 2 plan (harness only; NOTHING LAUNCHED)
Status: harness + local dry-run. No AWS spend without Ahmed's explicit approval (AWS-1).
Every number below is a PLACEHOLDER until measured.

- Trials: `configs/round2/trials` (mimalloc vs system allocator, monoio 1 ms timer fix, io_uring SQPOLL / COOP_TASKRUN / DEFER_TASKRUN / registered buffers, NIC busy-poll, all runtimes unpinned, n>=10 per cell).
- Hooks marked PLACEHOLDER in the trials file (`timer_1ms_fix`, `uring`, `ARL_NIC_BUSY_POLL_US`) need runtime wiring in `src/` before launch; until then those trials must be reported NOT RUN, not as results.
- Host (pinned run): `scripts/round2_host_tune.sh` (isolcpus via GRUB `isolcpus=2-5`, performance governor, C-states off, busy_poll sysctls).
- Launch: `scripts/round2_launch.sh` (dry run by default). Auto-tags (`project`, `round`, `run-id`, `auto-terminate`), terminates on every exit, `scripts/round2_budget_guard.sh` stops at $15, user-data also self-shuts down.
- Cost: PLACEHOLDER $0.357/h x MAX_HOURS (budget $15 => about 37 h cap, expected run far shorter). Confirm the live price before approval.
- Dry-run: `scripts/round2_launch.sh` and `tests/round2_harness_test.sh`.

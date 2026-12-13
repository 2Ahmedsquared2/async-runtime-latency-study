# Article 2 audit: async Rust runtime tail-latency study

Scope: this repo (`async-runtime-latency-study`) at `main` 85b6a36. The earlier study repo `rust-async-runtime-latency` (private) was **not** reviewed; it holds Article 1-era runtimes (Glommio, Monoio, compio, busy-poll) and none of Article 2's data of record. Researcher (the author) cannot be messaged, so its view is not included.

Method: one review method for every role. Each finding has Severity (High/Med/Low), Area (methodology, code, numbers, reproducibility, CI), Evidence (file:line), Opinion and Decision. **FOR AHMED** marks a logic or method flaw that needs Ahmed's call. The role reviews were run as independent read-only reviews from each role's perspective (Rust, Latency, CI/CD, Agents); the live Reasons were not messaged, to avoid paying for a full turn on each (team rule CFO-3).

## Verdict

The harness is solid: `cargo test --release --locked` passed (about 180 tests, 0 failures) and clippy with `-D warnings` came back clean, both run by the Rust review. The study is **not publication-ready**. No number in the draft is measured on the final protocol yet (all stamped PLACEHOLDER). On top of that, round 1 measured echo with an older workload design, the article's winner rule drifted from the frozen preregistration, and the only merge gate skips the Python statistics tests.

## Must-decide items (FOR AHMED)

1. **Round-1 echo64 numbers measure the timer, not the network.** Round 1 ran at commit d6c4169, where echo was timer-paced (`tokio::time::sleep_until` every 100 µs, latency measured from the due time). Tokio's timer ticks in 1 ms steps, so tokio echo64 p50 is about 1.1 ms on AWS against about 10 µs locally, and every run has exactly 30,000 samples. The current code (`src/workloads.rs:230-238`) is closed-loop. Recommendation: treat round-1 echo64 as invalid and leave it out of the article. (CTO's own finding; the Latency review flagged the same cell's ~5 ms p99 as an artifact and suspected Nagle, which this explains better: TCP_NODELAY is on by default.)
2. **Winner rule drift.** `docs/round2-preregistration.md` is FROZEN: Holm across all contrasts in a label, 10% practical margin, CI past the margin. `scripts/article2/analyze.py:134-161` (PR #62) uses Holm per workload and a 2×-noise threshold, and its docstring claims to be the preregistered test. `docs/article2-multiround-plan.md` names a third method (Welch / Mann-Whitney, Cliff's delta). Recommendation: preregistration is confirmatory, the noise rule is a named exploratory analysis.
3. **Closed-loop tails.** spawn, wake, timer and echo are closed-loop, so stalls are counted once (coordinated omission) and p99/p99.9 read low. Only `uneven` is open-loop. Recommendation: call them "closed-loop service time" in the article, or fund an open-loop echo/wake re-run before making tail claims.
4. **Run count.** Round 1 is 2 hosts × 5 reps = 10 runs, pooled as if the hosts were identical; the plan says 30. Recommendation: 30 runs for head-to-head cells, host as a factor.
5. **Raw data.** Round-1 raw per-run JSON is not committed and may be gone from S3, so round 1 cannot be recomputed. Decide: archive raw data (non-identifying) for every round, or publish summaries only and say so.
6. **Spend.** The plan assumes 4 hosts at $1.43/h; the launcher defaults to 1 host and a placeholder price of $0.357/h. The plan's high case already reaches the $30 hard maximum. Approve the 30-run baseline only after a re-forecast from the live price and the measured run time.
7. **Gate trust.** With no GitHub Actions, decide whether every PR must include pasted `scripts/local-checks.sh` output.

## Methodology

| Sev | Evidence | Finding |
|---|---|---|
| High | `src/main.rs:18-24`, `src/workloads.rs` | Closed-loop workloads (see item 3). |
| High | d6c4169 `src/workloads.rs:198-208` vs current `:230-238` | Round-1 echo design differs from current code (item 1). |
| Med | `src/main.rs:44` | Early timer wakeups are clamped to 0 and recorded as 1 ns, which hides early firing. Count them separately. |
| Med | README "Known limits" | Tokio `timer100us` measures 1 ms timer granularity; report timer cells as timer resolution, not runtime quality. |
| Med | docs above | Three different winner rules (item 2). |
| Low | `scripts/run_matrix.sh` | CPU steal is recorded but no exclusion threshold is set in advance. |
| Low | tuned tier | Tuned tokio vs base smol is not a fair fight; compare base vs base and tuned vs tuned only. |
| Low | `results/round1` host field `4cpu` | Round-1 hosts report 4 CPUs; the launcher default is c7i.2xlarge (8 vCPU). Record the instance type per round. |

## Code

| Sev | Evidence | Finding |
|---|---|---|
| Med | `src/main.rs:77-80` | Echo buffer goes through an unsafe raw pointer with a `RefCell` borrow held across `.await`; sound only because `measure` awaits sequentially, with no SAFETY comment. Remove the unsafe. |
| Low | `src/mini.rs:47,75-79,154,171` | `epoll_create1`/`eventfd`/`write`/`close` results are not checked; use `OwnedFd`. |
| Low | `src/uring_fixed.rs:43-63` | Completion is not matched by `user_data`; fine at queue depth 1, which should be documented. |
| Low | `src/tuned_rt.rs` | Per-core tokio and `tokio_unstable` settings are refused. The article must not claim results for them. |
| Low | `configs/round2/trials:10-14` | sqpoll / coop_taskrun / defer_taskrun are marked "NOT RUN (not wired)", but they have been wired since PR #42. |
| Low | round-1 NOTE.md | mimalloc trials ran with the binary missing (0 rows); round 2 points at the same path. Add a pre-launch check that every binary exists. |

## Numbers

- Every article number is PLACEHOLDER until the 30-run baseline runs; `analyze.py` stamps any cell with fewer than 30 runs, and a test pins that. Good.
- Round 1 (`results/round1/PERCENTILES.md`): spawn/wake cells look stable (for example tokio-ct spawn p50 0.5 µs, multi-thread 6.9 µs). echo64 is invalid (item 1). timer1ms p99.9 is n/a (about 30 tail samples per run).
- `data/local` and `docs/findings/interim-findings-local.md` come from a 2-vCPU dev VM and are labelled correctly. Use them as pilot data only.
- `results/sweep2` has a contaminated index that was correctly discarded and replaced.

## Reproducibility

- Rust side is pinned: `rust-toolchain.toml` 1.88.0, `Cargo.lock`, `--locked`, `configs/FROZEN.lock`.
- Python dependencies (matplotlib, python-docx) are not pinned; add `requirements.txt`.
- README is stale: it lists 3 runtimes and says results are not brought back from AWS. Point it at `docs/handoff/THINGS-YOU-NEED.md`.
- Raw round-1 JSON is missing (item 5).

## CI

| Sev | Evidence | Finding |
|---|---|---|
| High | `scripts/local-checks.sh:15-19` | The only gate runs cargo + gitleaks, never the 7 Python test files that hold the verdict/percentile maths. Add a pytest step. |
| High | `tests/scripts.rs:10-17` | 3 of 11 `tests/sh` scripts (cleanup window, adversarial env capture, runner interrupt) plus `tests/round2_*_test.sh` never run. |
| Med | `.pre-commit-config.yaml` | Pre-commit runs gitleaks only; nothing records that the checks passed. |
| Med | `.gitleaks.toml` | `data/*.json` is allowlisted wholesale; a real ID in a non-histogram field would pass. |
| Low | `round2_launch.sh:54` | Budget guard acts only when `status` is polled; on-box shutdown timer is the real cap (verified for `user_data.sh`, not for `round2_user_data.sh`). |
| Low | `aws_run.sh:44`, `round2_launch.sh:29-37` | Layered launch safety (EXIT trap, shutdown-terminate, `CONFIRM_LAUNCH=yes`). Good. |
| Low | grep of data/results/docs/configs | No ARNs, bucket URLs or confirmed account/instance IDs found. |

## Role opinions and decisions

**Rust** (key in building the harness). Verdict: the code is sound enough to publish from; tests and clippy pass. Decisions: ship the Rust code; follow-up PRs by the Rust owner to remove the echo `unsafe` and add fd/errno checks in `mini.rs`; FOR AHMED, confirm the article reports nothing for per-core tokio or `disable_lifo_slot`.

**Latency** (key in designing the measurement). Verdict: the plumbing is good (randomized order, steal logging, full HdrHistogram, Holm), but the tails aren't publication-grade yet. Decisions: FOR AHMED, closed-loop wording or an open-loop re-run; FOR AHMED, one winner rule (10% margin + Holm) and 30 runs before round 2; hold echo64; report timers as granularity with early wakeups counted; re-run round 1 with raw histograms or label it a pilot.

**CI/CD** (merge gate owner). Verdict: block publication until the gate runs the Python tests, round-2 tests and every `tests/sh` script; no leak found. Decisions: add pytest and raise `EXPECTED` to 6; wire all shell tests; FOR AHMED, archive raw data and require pasted check output; AWS launches stay with the AWS Reason.

**Agents** (agent architecture / process). Verdict: the handoff is usable and the 56 PRs are small and tested, but the method drifted in the article PRs (#61-#64) with no fresh method sign-off. Decisions: FOR AHMED, preregistration as confirmatory; fix the stale plan, trials comments, README and binary check before any launch; any change to the stats code needs sign-off from the method owner again.

**CTO** (consolidation). Agree with all four. Order of work before any spend: (1) gate fixes (pytest, shell tests), (2) align `analyze.py` to the preregistration or relabel it exploratory, (3) config/README fixes and binary check, (4) Ahmed's decisions 1-7, then (5) the 30-run baseline through the AWS Reason.

## Not covered

- Private repo `rust-async-runtime-latency`: not reviewed.
- `scripts/local-checks.sh` was not run end to end in this audit (cargo test and clippy were run separately; gitleaks was not).
- `results/round2/report` was read only through its summary.

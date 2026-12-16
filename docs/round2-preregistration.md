# Round 2 pre-registration: confirmatory knob verdicts

Status: FROZEN before any round-2 measured run. Nothing has been launched; every number in a verdict table
is a PLACEHOLDER until measured. A change after the first measured run is a new, named analysis, reported as
exploratory, never an edit to this file. Implementation: `scripts/round2_verdict.py`; tests:
`tests/round2_verdict_test.py`. Sign-off: Math (method) and Data Science (data), recorded in the PR.

## Question
For each knob in `configs/round2/trials`, does it change p99 latency against its own runtime's stock base?

## Contrasts (the confirmatory family)
- Each knob trial is compared only with the base trial of the same runtime column (`tokio-mimalloc` vs
  `tokio-base`, `smol-mimalloc` vs `smol-base`, `monoio-legacy` vs `monoio-base`, `nic-busypoll` vs `tokio-base`).
  Never against another runtime, never against a global baseline.
- One contrast per (label, knob, workload). Labels (for example pinned and unpinned hosts) are separate
  families and are never pooled. Workloads: spawn, wake, timer1ms, echo64.
- Knobs commented `# NOT RUN` in the trials file are listed as NOT RUN, not tested and not in the family.
- Base-vs-base runtime comparisons, p50 and p99.9 are exploratory and live in `round2_analysis.py` output.

## Metric and unit
- Unit of analysis: one process run (one row of the index CSV). Samples inside a run are not independent.
- Metric: that run's p99 in ns. Effect: exp(median log knob p99 - median log base p99), used for the margin and the CI alike; below 1 is faster.
- Planned n: 10 runs per arm. An arm with fewer than 5 runs gives INSUFFICIENT DATA and leaves the family.

## Test and multiplicity
- Two-sided permutation test on the difference of mean log p99: exact when C(n1+n2,n1) <= 200000, else 20000 seeded
  shuffles, p = (hits+1)/(20000+1). The p is a screening gate for the sharp null (no effect on the run distribution),
  valid because run order is randomized (order-*-seed files); the CI condition carries the median claim.
- Assumption: all arms of one label run on the same instance type, interleaved in that randomized order.
- INSUFFICIENT POWER: a contrast whose smallest attainable p (2/C(n1+n2,n1)) exceeds 0.05/m leaves the family
  (depends on n only). m is the initial count of contrasts with data (the power gate uses this initial m, which is conservative); Holm then runs over the testable ones; claims are per label (two labels: up to 0.10 overall).
- Holm step-down over every testable contrast within one label, family-wise alpha 0.05.
- 95% CI: seeded bootstrap (4000) of the ratio of medians, each arm resampled on its own. Seed 20261211.

## Practical margin: 10%
| Verdict | Rule (first match wins) |
|---|---|
| NOT RUN | the knob arm has zero runs (not launched, or every run failed) |
| INSUFFICIENT DATA | fewer than 5 runs in either arm |
| INSUFFICIENT POWER | smallest attainable p > 0.05/m |
| BETTER | Holm p < 0.05, ratio <= 0.90, CI upper < 1 |
| WORSE | Holm p < 0.05, ratio >= 1.10, CI lower > 1 |
| NO PRACTICAL DIFFERENCE | whole 95% CI inside (0.90, 1.10) |
| SIGNIFICANT, BELOW MARGIN | Holm p < 0.05 and CI excludes 1, but not past the margin |
| INCONCLUSIVE | anything else |

BETTER/WORSE mean "point estimate at least 10% and distinguishable from no effect", not "true effect >= 10%".
NO PRACTICAL DIFFERENCE is not multiplicity-adjusted (about 2.5% error per contrast). Only BETTER and WORSE are reported as a knob "helping" or "hurting". The CI condition stops a tight base arm
from making a noisy knob arm look significant (shown by Math's Monte Carlo for balanced arms; not pinned by a frozen test). The error guarantee assumes similar n and spread across arms: a small noisy arm against a large tight one (e.g. n=6, sd 0.4 vs n=10, sd 0.05) gave about 5% false BETTER/WORSE in simulation.

## Verdict table (PLACEHOLDER, no data)
Produced by `python3 scripts/round2_verdict.py <index.csv>... --out <dir>` into `VERDICTS.md`, columns:
label, knob, base, workload, n knob/base, p99 ratio [95% CI], p, Holm p (m), verdict.

## Input checks and disclosures

- The script exits non-zero (no table) on: an active knob without a `-base` trial for its runtime, two `-base` trials for one runtime, a missing column or a `p99_ns` that is not finite and > 0 (reported as file:line), a duplicate (label, trial, workload, rep) with different data, or more than one commit inside a label (unless `--allow-mixed-commits`). Exact duplicate rows are dropped.
- `--labels` lists expected labels; one with zero rows still gets all its cells and a warning.
- Power (Math Monte Carlo, n=10, m=12, mean-log statistic): sd 0.1 log p99 and +15%: 0.45; sd 0.2 and +30%: 0.37;
  sd 0.2 and +50%: 0.83. INCONCLUSIVE means underpowered, not "no effect"; above sd ~0.15 the 10% margin is not
  resolvable at n=10. Raising n or splitting the family is Ahmed's call before launch.
- Run validity, frozen before data: exactly one commit per label (else exit); failed runs write no row and show as
  a smaller n; no outcome-based exclusion; labels are fixed by `--labels aws-unpinned aws-pinned`.
- timer1ms runs hold about 2,900 samples, so each run's p99 rests on about 29 tail samples.

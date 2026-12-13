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
- Metric: that run's p99 in ns. Effect: median(knob p99) / median(base p99); below 1 is faster.
- Planned n: 10 runs per arm. An arm with fewer than 5 runs gives INSUFFICIENT DATA and leaves the family.

## Test and multiplicity
- Two-sided permutation test on the difference of median log p99, 4000 seeded shuffles, p = (hits+1)/(4000+1).
- Holm step-down over every testable contrast within one label, family-wise alpha 0.05.
- 95% CI: seeded bootstrap (4000) of the ratio of medians, each arm resampled on its own. Seed 20261211.

## Practical margin: 10%
| Verdict | Rule (first match wins) |
|---|---|
| NO BASE | the knob's runtime has no `-base` trial in the trials file (a typo or a missing base); not tested |
| INSUFFICIENT DATA | fewer than 5 runs in either arm |
| BETTER | Holm p < 0.05, ratio <= 0.90, CI upper < 1 |
| WORSE | Holm p < 0.05, ratio >= 1.10, CI lower > 1 |
| NO PRACTICAL DIFFERENCE | whole 95% CI inside (0.90, 1.10) |
| SIGNIFICANT, BELOW MARGIN | Holm p < 0.05 and CI excludes 1, but not past the margin |
| INCONCLUSIVE | anything else |
| NOT RUN | knob not wired or not launched |

Only BETTER and WORSE are reported as a knob "helping" or "hurting". The CI condition stops a tight base arm
from making a noisy knob arm look significant (pinned by the noisy case in the test).

## Verdict table (PLACEHOLDER, no data)
Produced by `python3 scripts/round2_verdict.py <index.csv>... --out <dir>` into `VERDICTS.md`, columns:
label, knob, base, workload, n knob/base, p99 ratio [95% CI], p, Holm p (m), verdict.

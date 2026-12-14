# Round-2 confirmatory verdicts (pre-registered: docs/round2-preregistration.md)

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | a-all | a-base | spawn | 10/10 | 0.700 [0.694, 0.705] | 0.0000 | 0.0000 (3) | BETTER |
| L | a-all-no-x | a-base | spawn | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | b-all | b-base | spawn | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |


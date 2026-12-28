# Round-3 verdicts

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | a-all | a-base | spawn | 6/10 | 0.697 [0.691, 0.702] | 0.0001 | 0.0002 (2) | BETTER |
| L | a-all | a-base | wake | 0/0 | - | - | - | NOT RUN |
| L | a-all-no-x | a-base | spawn | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (2) | NO PRACTICAL DIFFERENCE |
| L | a-all-no-x | a-base | wake | 0/0 | - | - | - | NOT RUN |
| L | b-all | b-base | spawn | 0/10 | - | - | - | NOT RUN |
| L | b-all | b-base | wake | 0/0 | - | - | - | NOT RUN |


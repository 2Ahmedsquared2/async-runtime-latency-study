# Round-2 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | a-all | a-base | spawn | 10/10 | 0.700 [0.694, 0.705] | 0.0000 | 0.0000 (3) | BETTER |
| L | a-all-no-x | a-base | spawn | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | b-all | b-base | spawn | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |

## host-1

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | a-all | a-base | spawn | 10/10 | 0.700 [0.694, 0.705] | 0.0000 | 0.0000 (3) | BETTER |
| L | a-all-no-x | a-base | spawn | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | b-all | b-base | spawn | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |


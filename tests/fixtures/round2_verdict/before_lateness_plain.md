# Comparison verdicts per host: 3 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 3 hosts is 3 families of 0.05: up to 0.15; all 1 label(s): up to 0.15. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | compio-base | smol-base | spawn | 10/10 | 1.000 [0.991, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | compio-final | compio-base | spawn | 10/10 | 0.300 [0.298, 0.302] | 0.0000 | 0.0000 (3) | BETTER |
| L | compio-final | smol-base | spawn | 10/10 | 0.300 [0.297, 0.303] | 0.0000 | 0.0000 (3) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | compio-base | smol-base | spawn | 10/10 | 1.000 [0.991, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | compio-final | compio-base | spawn | 10/10 | 0.800 [0.794, 0.806] | 0.0000 | 0.0000 (3) | BETTER |
| L | compio-final | smol-base | spawn | 10/10 | 0.800 [0.793, 0.807] | 0.0000 | 0.0000 (3) | BETTER |

## host-2

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| L | compio-base | smol-base | spawn | 10/10 | 1.000 [0.991, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | compio-final | compio-base | spawn | 10/10 | 1.000 [0.992, 1.008] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |
| L | compio-final | smol-base | spawn | 10/10 | 1.000 [0.991, 1.009] | 1.0000 | 1.0000 (3) | NO PRACTICAL DIFFERENCE |


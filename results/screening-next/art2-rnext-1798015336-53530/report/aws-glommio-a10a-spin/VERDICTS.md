# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a-spin | glommio-aa | glommio-base | timer1ms | 10/10 | 0.992 [0.974, 1.007] | 0.1092 | 0.1092 (4) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a-spin | glommio-final | glommio-base | timer1ms | 10/10 | 0.993 [0.975, 1.000] | 0.0128 | 0.0256 (4) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-base | timer1ms | 10/10 | 0.021 [0.021, 0.021] | 0.0000 | 0.0000 (4) | BETTER |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-final | timer1ms | 10/10 | 0.021 [0.021, 0.022] | 0.0000 | 0.0000 (4) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a-spin | glommio-aa | glommio-base | timer1ms | 10/10 | 1.006 [0.980, 1.027] | 0.5099 | 1.0000 (4) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a-spin | glommio-final | glommio-base | timer1ms | 10/10 | 1.014 [0.983, 1.028] | 0.5217 | 1.0000 (4) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-base | timer1ms | 10/10 | 0.016 [0.016, 0.016] | 0.0000 | 0.0000 (4) | BETTER |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-final | timer1ms | 10/10 | 0.016 [0.016, 0.016] | 0.0000 | 0.0000 (4) | BETTER |

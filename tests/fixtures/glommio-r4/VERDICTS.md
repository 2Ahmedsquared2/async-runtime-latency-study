# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 1.011 [1.005, 1.019] | 0.0004 | 0.0038 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.1150 | 0.5751 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 1.014 [0.998, 1.035] | 0.2367 | 0.7110 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.550 [0.541, 0.559] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | echo64 | 10/10 | 1.009 [1.002, 1.015] | 0.0087 | 0.0700 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | spawn | 10/10 | 1.011 [0.994, 1.011] | 0.3698 | 0.7110 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | timer1ms | 10/10 | 1.013 [0.996, 1.047] | 0.0519 | 0.3114 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | wake | 10/10 | 0.552 [0.543, 0.561] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | echo64 | 10/10 | 1.007 [1.001, 1.013] | 0.0118 | 0.0828 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | spawn | 10/10 | 1.000 [0.989, 1.000] | 0.3034 | 0.7110 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | timer1ms | 10/10 | 1.013 [0.997, 1.041] | 0.1778 | 0.7110 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | wake | 10/10 | 0.555 [0.542, 0.564] | 0.0000 | 0.0001 (12) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 0.999 [0.996, 1.004] | 0.7167 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.023 [1.011, 1.023] | 0.0001 | 0.0011 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 0.999 [0.981, 1.016] | 0.7697 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.539 [0.530, 0.566] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | echo64 | 10/10 | 1.002 [0.998, 1.007] | 0.5392 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | spawn | 10/10 | 1.023 [1.011, 1.023] | 0.0007 | 0.0057 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | timer1ms | 10/10 | 1.000 [0.983, 1.033] | 0.7536 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin18 | glommio-base | wake | 10/10 | 0.544 [0.532, 0.571] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | echo64 | 10/10 | 1.001 [0.984, 1.004] | 0.6916 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.006] | 1.0000 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | timer1ms | 10/10 | 0.999 [0.980, 1.004] | 0.3752 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r4 | glommio-pin3-spin7 | glommio-base | wake | 10/10 | 0.541 [0.533, 0.571] | 0.0000 | 0.0001 (12) | BETTER |

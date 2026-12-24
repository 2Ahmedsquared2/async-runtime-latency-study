# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 0.999 [0.995, 1.001] | 0.3759 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0031 | 0.0217 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 1.007 [1.002, 1.026] | 0.0004 | 0.0035 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.540 [0.534, 0.556] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | echo64 | 10/10 | 0.998 [0.995, 1.001] | 0.0761 | 0.3044 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0031 | 0.0217 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | timer1ms | 10/10 | 1.006 [1.003, 1.028] | 0.0233 | 0.1163 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | wake | 10/10 | 0.543 [0.533, 0.555] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | echo64 | 10/10 | 1.000 [0.997, 1.002] | 0.8665 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | spawn | 10/10 | 1.011 [1.011, 1.011] | 0.0001 | 0.0011 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | timer1ms | 10/10 | 1.003 [0.969, 1.019] | 0.8736 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | wake | 10/10 | 0.542 [0.533, 0.554] | 0.0000 | 0.0001 (12) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 0.992 [0.976, 1.004] | 0.2655 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.006 [0.989, 1.041] | 0.0923 | 0.6461 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 0.992 [0.947, 1.054] | 0.7156 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.524 [0.518, 0.546] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | echo64 | 10/10 | 0.982 [0.967, 0.999] | 0.0592 | 0.4736 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | spawn | 10/10 | 1.000 [0.989, 1.041] | 0.0402 | 0.3619 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | timer1ms | 10/10 | 0.992 [0.946, 1.028] | 0.5184 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin32 | glommio-base | wake | 10/10 | 0.527 [0.516, 0.549] | 0.0000 | 0.0001 (12) | BETTER |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | echo64 | 10/10 | 0.997 [0.985, 1.011] | 0.5720 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | spawn | 10/10 | 1.000 [0.977, 1.035] | 0.2476 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | timer1ms | 10/10 | 1.037 [0.977, 1.063] | 0.6724 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r3 | glommio-pin3-spin5 | glommio-base | wake | 10/10 | 0.523 [0.509, 0.544] | 0.0000 | 0.0001 (12) | BETTER |

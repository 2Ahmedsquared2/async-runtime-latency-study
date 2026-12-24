# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r2 | glommio-pin3 | glommio-base | echo64 | 10/10 | 0.995 [0.990, 0.998] | 0.0020 | 0.0262 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | spawn | 10/10 | 1.011 [1.011, 1.011] | 0.0000 | 0.0002 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | timer1ms | 10/10 | 0.993 [0.941, 1.062] | 0.8475 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | wake | 10/10 | 1.039 [0.953, 1.083] | 0.7485 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 0.996 [0.991, 1.001] | 0.0583 | 0.6995 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.023 [1.011, 1.023] | 0.0007 | 0.0100 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 0.995 [0.955, 1.107] | 0.4334 | 1.0000 (16) | INCONCLUSIVE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.532 [0.510, 0.548] | 0.0000 | 0.0002 (16) | BETTER |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | echo64 | 10/10 | 1.001 [0.997, 1.005] | 0.5696 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | timer1ms | 10/10 | 1.004 [0.943, 1.054] | 0.8188 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | wake | 10/10 | 0.966 [0.931, 1.011] | 0.1420 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | echo64 | 10/10 | 0.999 [0.994, 1.003] | 0.4947 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | timer1ms | 10/10 | 0.956 [0.916, 1.021] | 0.0718 | 0.7894 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | wake | 10/10 | 0.974 [0.938, 1.017] | 0.1993 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-r2 | glommio-pin3 | glommio-base | echo64 | 10/10 | 1.003 [0.997, 1.011] | 0.2425 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | timer1ms | 10/10 | 1.009 [0.990, 1.041] | 0.0992 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3 | glommio-base | wake | 10/10 | 1.023 [1.009, 1.040] | 0.0007 | 0.0099 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | echo64 | 10/10 | 1.002 [0.997, 1.011] | 0.1914 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | spawn | 10/10 | 1.011 [1.006, 1.011] | 0.0007 | 0.0100 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | timer1ms | 10/10 | 1.027 [0.996, 1.053] | 0.0518 | 0.6738 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-pin3-spin10 | glommio-base | wake | 10/10 | 0.546 [0.538, 0.559] | 0.0000 | 0.0002 (16) | BETTER |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | echo64 | 10/10 | 1.003 [0.994, 1.011] | 0.7311 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | timer1ms | 10/10 | 1.004 [0.988, 1.035] | 0.1439 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-preempt10s | glommio-base | wake | 10/10 | 1.000 [0.979, 1.021] | 0.6728 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | echo64 | 10/10 | 0.995 [0.988, 1.007] | 0.2764 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | timer1ms | 10/10 | 1.002 [0.986, 1.040] | 0.1367 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-glommio-r2 | glommio-spin10 | glommio-base | wake | 10/10 | 0.994 [0.977, 1.012] | 0.5757 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |

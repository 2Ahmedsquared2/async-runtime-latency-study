# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-r4 | tokio-workers1 | tokio-base | echo64 | 10/10 | 0.997 [0.955, 1.014] | 0.5920 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.956 [0.914, 0.981] | 0.0009 | 0.0104 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.000 [0.990, 1.012] | 0.9940 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1 | tokio-base | wake | 10/10 | 1.003 [0.859, 1.342] | 0.4651 | 1.0000 (12) | INCONCLUSIVE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | echo64 | 10/10 | 1.006 [0.995, 1.031] | 0.2156 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | spawn | 10/10 | 0.932 [0.881, 0.965] | 0.0002 | 0.0029 (12) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | timer1ms | 10/10 | 1.002 [0.991, 1.013] | 0.3796 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | wake | 10/10 | 1.084 [0.924, 1.456] | 0.1789 | 1.0000 (12) | INCONCLUSIVE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | echo64 | 10/10 | 1.006 [0.987, 1.030] | 0.3337 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | spawn | 10/10 | 0.943 [0.866, 0.980] | 0.0015 | 0.0155 (12) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | timer1ms | 10/10 | 1.003 [0.994, 1.015] | 0.3467 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | wake | 10/10 | 1.012 [0.838, 1.069] | 0.3119 | 1.0000 (12) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-r4 | tokio-workers1 | tokio-base | echo64 | 10/10 | 1.027 [0.964, 1.045] | 0.9584 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.884 [0.860, 0.940] | 0.0001 | 0.0008 (12) | BETTER |
| aws-tokio-r4 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 0.997 [0.981, 1.007] | 0.3062 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1 | tokio-base | wake | 10/10 | 0.961 [0.858, 1.106] | 0.7554 | 1.0000 (12) | INCONCLUSIVE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | echo64 | 10/10 | 1.019 [0.963, 1.039] | 0.9768 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | spawn | 10/10 | 0.902 [0.875, 0.935] | 0.0000 | 0.0001 (12) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | timer1ms | 10/10 | 0.999 [0.989, 1.005] | 0.3012 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | wake | 10/10 | 0.959 [0.856, 1.090] | 0.6253 | 1.0000 (12) | INCONCLUSIVE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | echo64 | 10/10 | 1.014 [0.976, 1.038] | 0.6115 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | spawn | 10/10 | 0.883 [0.856, 0.926] | 0.0000 | 0.0001 (12) | BETTER |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | timer1ms | 10/10 | 0.988 [0.973, 1.003] | 0.0760 | 0.6841 (12) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | wake | 10/10 | 1.066 [0.893, 1.314] | 0.2301 | 1.0000 (12) | INCONCLUSIVE |

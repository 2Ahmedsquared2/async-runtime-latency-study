# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-r3 | tokio-aa | tokio-base | echo64 | 10/10 | 1.007 [0.964, 1.046] | 0.9010 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | spawn | 10/10 | 1.014 [0.967, 1.042] | 0.5526 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | timer1ms | 10/10 | 1.004 [0.954, 1.046] | 0.7124 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | wake | 10/10 | 1.023 [0.937, 1.081] | 0.9921 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | echo64 | 10/10 | 1.003 [0.954, 1.049] | 0.9049 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | spawn | 10/10 | 0.986 [0.953, 1.012] | 0.2183 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | timer1ms | 10/10 | 1.011 [0.969, 1.048] | 0.7897 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | wake | 10/10 | 1.038 [0.957, 1.282] | 0.3900 | 1.0000 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | echo64 | 10/10 | 1.001 [0.953, 1.048] | 0.9670 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | spawn | 10/10 | 0.994 [0.962, 1.022] | 0.7124 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | timer1ms | 10/10 | 1.014 [0.970, 1.053] | 0.4187 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | wake | 10/10 | 1.036 [0.940, 1.202] | 0.5797 | 1.0000 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | echo64 | 10/10 | 1.010 [0.960, 1.051] | 0.9127 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.962 [0.892, 0.997] | 0.0122 | 0.1949 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.014 [0.966, 1.059] | 0.4020 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | wake | 10/10 | 0.990 [0.913, 1.109] | 0.8320 | 1.0000 (16) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-r3 | tokio-aa | tokio-base | echo64 | 10/10 | 0.995 [0.967, 1.030] | 0.7748 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | spawn | 10/10 | 0.983 [0.956, 1.010] | 0.1135 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | timer1ms | 10/10 | 1.009 [0.992, 1.055] | 0.0547 | 0.8203 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-aa | tokio-base | wake | 10/10 | 0.988 [0.788, 1.059] | 0.3699 | 1.0000 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | echo64 | 10/10 | 1.021 [0.993, 1.045] | 0.6124 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | spawn | 10/10 | 0.984 [0.951, 1.008] | 0.6674 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | timer1ms | 10/10 | 0.995 [0.932, 1.041] | 0.8135 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-gqi127 | tokio-base | wake | 10/10 | 0.987 [0.783, 1.052] | 0.1664 | 1.0000 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | echo64 | 10/10 | 1.000 [0.974, 1.028] | 0.9471 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | spawn | 10/10 | 1.006 [0.973, 1.043] | 0.5962 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | timer1ms | 10/10 | 0.995 [0.975, 1.043] | 0.8710 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-keepalive100 | tokio-base | wake | 10/10 | 1.015 [0.809, 1.187] | 0.9738 | 1.0000 (16) | INCONCLUSIVE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | echo64 | 10/10 | 1.019 [0.961, 1.043] | 0.6901 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.906 [0.871, 0.923] | 0.0000 | 0.0002 (16) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-r3 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.010 [0.995, 1.055] | 0.4387 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-tokio-r3 | tokio-workers1 | tokio-base | wake | 10/10 | 0.998 [0.794, 1.050] | 0.3184 | 1.0000 (16) | INCONCLUSIVE |

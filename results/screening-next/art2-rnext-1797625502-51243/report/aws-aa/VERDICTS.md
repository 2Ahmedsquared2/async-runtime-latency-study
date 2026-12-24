# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-aa | compio-aa | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.8685 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | compio-aa | compio-base | spawn | 10/10 | 0.997 [0.975, 1.025] | 0.9731 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | compio-aa | compio-base | timer1ms | 10/10 | 0.976 [0.742, 1.161] | 0.4468 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | compio-aa | compio-base | wake | 10/10 | 0.973 [0.921, 1.033] | 0.3484 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | echo64 | 10/10 | 0.999 [0.994, 1.002] | 0.5372 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | timer1ms | 10/10 | 0.947 [0.800, 1.086] | 0.2661 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | glommio-aa | glommio-base | wake | 10/10 | 0.987 [0.933, 1.035] | 0.4157 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | echo64 | 10/10 | 0.999 [0.995, 1.006] | 0.8602 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | spawn | 10/10 | 1.002 [0.996, 1.004] | 0.7170 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | timer1ms | 10/10 | 1.003 [0.987, 1.026] | 0.7326 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | wake | 10/10 | 1.094 [0.895, 1.237] | 0.2369 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | smol-aa | smol-base | echo64 | 10/10 | 1.003 [0.929, 1.076] | 0.9030 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | smol-aa | smol-base | spawn | 10/10 | 1.002 [0.977, 1.039] | 0.4873 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | smol-aa | smol-base | timer1ms | 10/10 | 1.072 [0.908, 1.240] | 0.4874 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | smol-aa | smol-base | wake | 10/10 | 1.027 [0.817, 1.146] | 0.8299 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | tokio-aa | tokio-base | echo64 | 10/10 | 0.975 [0.878, 1.121] | 0.6540 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | tokio-aa | tokio-base | spawn | 10/10 | 0.984 [0.948, 1.034] | 0.4294 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | tokio-aa | tokio-base | timer1ms | 10/10 | 1.013 [0.970, 1.048] | 0.4722 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | tokio-aa | tokio-base | wake | 10/10 | 1.062 [0.926, 1.258] | 0.3354 | 1.0000 (20) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-aa | compio-aa | compio-base | echo64 | 10/10 | 1.000 [0.998, 1.003] | 0.4778 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | compio-aa | compio-base | spawn | 10/10 | 1.001 [0.995, 1.007] | 0.5982 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | compio-aa | compio-base | timer1ms | 10/10 | 0.970 [0.896, 1.025] | 0.3285 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | compio-aa | compio-base | wake | 10/10 | 0.914 [0.832, 1.040] | 0.1736 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | glommio-aa | glommio-base | echo64 | 10/10 | 0.994 [0.988, 0.998] | 0.0214 | 0.4276 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | timer1ms | 10/10 | 1.029 [0.969, 1.057] | 0.8266 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | glommio-aa | glommio-base | wake | 10/10 | 1.007 [0.987, 1.033] | 0.6372 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | echo64 | 10/10 | 0.998 [0.995, 1.000] | 0.0572 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | spawn | 10/10 | 1.006 [0.996, 1.108] | 0.2939 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | monoio-aa | monoio-base | timer1ms | 10/10 | 1.000 [0.995, 1.004] | 0.8456 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | monoio-aa | monoio-base | wake | 10/10 | 1.164 [0.856, 1.379] | 0.2996 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | smol-aa | smol-base | echo64 | 10/10 | 0.997 [0.958, 1.035] | 0.7432 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | smol-aa | smol-base | spawn | 10/10 | 0.993 [0.973, 1.021] | 0.4916 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | smol-aa | smol-base | timer1ms | 10/10 | 0.985 [0.940, 1.042] | 0.8869 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | smol-aa | smol-base | wake | 10/10 | 1.051 [0.836, 1.363] | 0.6180 | 1.0000 (20) | INCONCLUSIVE |
| aws-aa | tokio-aa | tokio-base | echo64 | 10/10 | 0.993 [0.965, 1.021] | 0.5217 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | tokio-aa | tokio-base | spawn | 10/10 | 0.983 [0.928, 1.023] | 0.1706 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.984, 1.021] | 0.7869 | 1.0000 (20) | NO PRACTICAL DIFFERENCE |
| aws-aa | tokio-aa | tokio-base | wake | 10/10 | 1.000 [0.659, 1.033] | 0.1310 | 1.0000 (20) | INCONCLUSIVE |

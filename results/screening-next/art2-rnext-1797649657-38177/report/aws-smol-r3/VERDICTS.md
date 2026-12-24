# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-r3 | smol-pin3 | smol-base | echo64 | 10/10 | 0.998 [0.893, 1.104] | 0.5552 | 1.0000 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3 | smol-base | spawn | 10/10 | 0.830 [0.765, 1.023] | 0.0041 | 0.0451 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3 | smol-base | timer1ms | 10/10 | 0.995 [0.789, 1.163] | 0.3401 | 1.0000 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3 | smol-base | wake | 10/10 | 0.665 [0.631, 0.699] | 0.0000 | 0.0002 (16) | BETTER |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.995 [0.900, 1.017] | 0.2699 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.823 [0.748, 1.017] | 0.0034 | 0.0412 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 0.945 [0.729, 1.150] | 0.2848 | 1.0000 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.662 [0.618, 0.891] | 0.0025 | 0.0324 (16) | BETTER |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | echo64 | 10/10 | 0.999 [0.900, 1.076] | 0.4311 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | spawn | 10/10 | 0.862 [0.754, 1.025] | 0.0069 | 0.0692 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | timer1ms | 10/10 | 1.125 [0.821, 1.252] | 0.8951 | 1.0000 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | wake | 10/10 | 0.650 [0.616, 0.681] | 0.0000 | 0.0002 (16) | BETTER |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | echo64 | 10/10 | 1.022 [0.916, 1.087] | 0.9451 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | spawn | 10/10 | 0.919 [0.777, 1.028] | 0.0141 | 0.1270 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | timer1ms | 10/10 | 0.995 [0.782, 1.147] | 0.5098 | 1.0000 (16) | INCONCLUSIVE |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | wake | 10/10 | 0.639 [0.619, 0.672] | 0.0001 | 0.0011 (16) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-r3 | smol-pin3 | smol-base | echo64 | 10/10 | 0.999 [0.953, 1.046] | 0.8592 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3 | smol-base | spawn | 10/10 | 0.774 [0.762, 0.823] | 0.0000 | 0.0002 (16) | BETTER |
| aws-smol-r3 | smol-pin3 | smol-base | timer1ms | 10/10 | 1.001 [0.974, 1.026] | 0.9556 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3 | smol-base | wake | 10/10 | 0.590 [0.537, 0.647] | 0.0000 | 0.0002 (16) | BETTER |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.992 [0.965, 1.041] | 0.9449 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.813 [0.794, 0.931] | 0.0000 | 0.0003 (16) | BETTER |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 1.011 [0.987, 1.031] | 0.2417 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.598 [0.538, 0.646] | 0.0001 | 0.0007 (16) | BETTER |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | echo64 | 10/10 | 1.001 [0.976, 1.047] | 0.8671 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | spawn | 10/10 | 0.804 [0.787, 0.832] | 0.0000 | 0.0002 (16) | BETTER |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | timer1ms | 10/10 | 1.000 [0.977, 1.018] | 0.8789 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-rcvbuf16k | smol-base | wake | 10/10 | 0.592 [0.536, 0.721] | 0.0002 | 0.0018 (16) | BETTER |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | echo64 | 10/10 | 0.997 [0.951, 1.042] | 0.7123 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | spawn | 10/10 | 0.859 [0.805, 0.936] | 0.0000 | 0.0003 (16) | BETTER |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | timer1ms | 10/10 | 1.003 [0.983, 1.030] | 0.3937 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-smol-r3 | smol-pin3-sndbuf16k | smol-base | wake | 10/10 | 0.619 [0.559, 0.958] | 0.0006 | 0.0058 (16) | BETTER |

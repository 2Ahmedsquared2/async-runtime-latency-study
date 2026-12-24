# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.999 [0.959, 1.015] | 0.3717 | 0.7435 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.842 [0.773, 1.038] | 0.0153 | 0.0861 (12) | INCONCLUSIVE |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 0.985 [0.956, 1.014] | 0.1538 | 0.4615 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.652 [0.550, 0.668] | 0.0001 | 0.0010 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | echo64 | 10/10 | 0.983 [0.913, 1.001] | 0.0374 | 0.1495 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | spawn | 10/10 | 0.805 [0.786, 1.038] | 0.0031 | 0.0249 (12) | INCONCLUSIVE |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | timer1ms | 10/10 | 0.983 [0.966, 0.999] | 0.0144 | 0.0861 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | wake | 10/10 | 0.647 [0.545, 0.654] | 0.0000 | 0.0001 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | echo64 | 10/10 | 0.997 [0.991, 1.008] | 0.6213 | 0.7435 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | spawn | 10/10 | 0.782 [0.760, 0.892] | 0.0006 | 0.0061 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | timer1ms | 10/10 | 0.965 [0.953, 0.986] | 0.0020 | 0.0177 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | wake | 10/10 | 0.660 [0.560, 1.144] | 0.0037 | 0.0260 (12) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.997 [0.984, 1.068] | 0.4408 | 0.8816 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.790 [0.775, 0.868] | 0.0002 | 0.0016 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 0.995 [0.964, 1.010] | 0.1090 | 0.6216 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.631 [0.521, 0.667] | 0.0000 | 0.0001 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | echo64 | 10/10 | 1.006 [0.998, 1.078] | 0.1036 | 0.6216 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | spawn | 10/10 | 0.815 [0.789, 0.970] | 0.0036 | 0.0254 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | timer1ms | 10/10 | 0.993 [0.961, 1.012] | 0.1751 | 0.6778 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | wake | 10/10 | 0.622 [0.516, 0.659] | 0.0000 | 0.0001 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | echo64 | 10/10 | 1.004 [0.988, 1.075] | 0.1694 | 0.6778 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | spawn | 10/10 | 0.793 [0.777, 0.829] | 0.0000 | 0.0004 (12) | BETTER |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | timer1ms | 10/10 | 1.016 [0.981, 1.033] | 0.5908 | 0.8816 (12) | NO PRACTICAL DIFFERENCE |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | wake | 10/10 | 0.645 [0.537, 0.905] | 0.0015 | 0.0120 (12) | BETTER |

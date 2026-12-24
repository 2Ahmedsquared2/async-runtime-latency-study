# Screening-next verdicts per host: 2 hosts, exploratory

CPU time beside every contrast (docs/round3-registration.md, A10 and A15). The rows and their first nine columns are those of VERDICTS.md.
cpu ms: median over the runs of user + system CPU time of the whole process in the measured part of a run (`cpu_ms` of the raw file). CPU ratio: knob over
base. ops: median operations per run (`count`). More CPU time for more operations is not a higher cost per operation, so read the two together.
"not recorded": a run has no such number. A 0 counts as that too, because the binary writes 0 when nothing was charged. No test is made on these numbers.

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.999 [0.959, 1.015] | 0.3717 | 0.7435 (12) | NO PRACTICAL DIFFERENCE | 8947.5 | 8890.5 | 1.006 | 431211 | 438288 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.842 [0.773, 1.038] | 0.0153 | 0.0861 (12) | INCONCLUSIVE | 10141.0 | 10066.5 | 1.007 | 1872982 | 1532406 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 0.985 [0.956, 1.014] | 0.1538 | 0.4615 (12) | NO PRACTICAL DIFFERENCE | 695.5 | 703.0 | 0.989 | 28790 | 28762 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.652 [0.550, 0.668] | 0.0001 | 0.0010 (12) | BETTER | 9816.5 | 9902.0 | 0.991 | 1726838 | 1393862 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | echo64 | 10/10 | 0.983 [0.913, 1.001] | 0.0374 | 0.1495 (12) | NO PRACTICAL DIFFERENCE | 9066.5 | 8890.5 | 1.020 | 466962 | 438288 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | spawn | 10/10 | 0.805 [0.786, 1.038] | 0.0031 | 0.0249 (12) | INCONCLUSIVE | 10032.0 | 10066.5 | 0.997 | 1804268 | 1532406 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | timer1ms | 10/10 | 0.983 [0.966, 0.999] | 0.0144 | 0.0861 (12) | NO PRACTICAL DIFFERENCE | 697.0 | 703.0 | 0.991 | 28786 | 28762 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | wake | 10/10 | 0.647 [0.545, 0.654] | 0.0000 | 0.0001 (12) | BETTER | 9893.0 | 9902.0 | 0.999 | 1747576 | 1393862 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | echo64 | 10/10 | 0.997 [0.991, 1.008] | 0.6213 | 0.7435 (12) | NO PRACTICAL DIFFERENCE | 8915.5 | 8890.5 | 1.003 | 432030 | 438288 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | spawn | 10/10 | 0.782 [0.760, 0.892] | 0.0006 | 0.0061 (12) | BETTER | 10103.5 | 10066.5 | 1.004 | 1864920 | 1532406 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | timer1ms | 10/10 | 0.965 [0.953, 0.986] | 0.0020 | 0.0177 (12) | NO PRACTICAL DIFFERENCE | 696.5 | 703.0 | 0.991 | 28796 | 28762 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | wake | 10/10 | 0.660 [0.560, 1.144] | 0.0037 | 0.0260 (12) | INCONCLUSIVE | 9832.5 | 9902.0 | 0.993 | 1748212 | 1393862 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | echo64 | 10/10 | 0.997 [0.984, 1.068] | 0.4408 | 0.8816 (12) | NO PRACTICAL DIFFERENCE | 8825.0 | 8812.0 | 1.001 | 434321 | 436106 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | spawn | 10/10 | 0.790 [0.775, 0.868] | 0.0002 | 0.0016 (12) | BETTER | 9992.5 | 9941.5 | 1.005 | 1805728 | 1453995 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | timer1ms | 10/10 | 0.995 [0.964, 1.010] | 0.1090 | 0.6216 (12) | NO PRACTICAL DIFFERENCE | 705.5 | 713.0 | 0.989 | 27885 | 27864 |
| aws-smol-r4 | smol-pin3-nodelayoff | smol-base | wake | 10/10 | 0.631 [0.521, 0.667] | 0.0000 | 0.0001 (12) | BETTER | 9793.0 | 9859.5 | 0.993 | 1714526 | 1469750 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | echo64 | 10/10 | 1.006 [0.998, 1.078] | 0.1036 | 0.6216 (12) | NO PRACTICAL DIFFERENCE | 8800.5 | 8812.0 | 0.999 | 436428 | 436106 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | spawn | 10/10 | 0.815 [0.789, 0.970] | 0.0036 | 0.0254 (12) | BETTER | 10056.5 | 9941.5 | 1.012 | 1785591 | 1453995 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | timer1ms | 10/10 | 0.993 [0.961, 1.012] | 0.1751 | 0.6778 (12) | NO PRACTICAL DIFFERENCE | 703.0 | 713.0 | 0.986 | 27889 | 27864 |
| aws-smol-r4 | smol-pin3-nodelayoff-rcvbuf16k | smol-base | wake | 10/10 | 0.622 [0.516, 0.659] | 0.0000 | 0.0001 (12) | BETTER | 9768.0 | 9859.5 | 0.991 | 1720642 | 1469750 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | echo64 | 10/10 | 1.004 [0.988, 1.075] | 0.1694 | 0.6778 (12) | NO PRACTICAL DIFFERENCE | 8808.0 | 8812.0 | 1.000 | 431030 | 436106 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | spawn | 10/10 | 0.793 [0.777, 0.829] | 0.0000 | 0.0004 (12) | BETTER | 9925.0 | 9941.5 | 0.998 | 1790270 | 1453995 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | timer1ms | 10/10 | 1.016 [0.981, 1.033] | 0.5908 | 0.8816 (12) | NO PRACTICAL DIFFERENCE | 707.0 | 713.0 | 0.992 | 27870 | 27864 |
| aws-smol-r4 | smol-pin3-nodelayoff-sndbuf16k | smol-base | wake | 10/10 | 0.645 [0.537, 0.905] | 0.0015 | 0.0120 (12) | BETTER | 9758.0 | 9859.5 | 0.990 | 1691268 | 1469750 |

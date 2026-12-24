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
| aws-compio-a10a | compio-aa | compio-base | echo64 | 10/10 | 0.997 [0.992, 1.009] | 0.8618 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2164188 | 2126620 |
| aws-compio-a10a | compio-aa | compio-base | spawn | 10/10 | 0.998 [0.950, 1.055] | 0.9046 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9976.5 | 9971.5 | 1.001 | 24916191 | 24872140 |
| aws-compio-a10a | compio-aa | compio-base | timer1ms | 10/10 | 0.974 [0.894, 1.039] | 0.3694 | 1.0000 (40) | INCONCLUSIVE | 415.0 | 415.5 | 0.999 | 28888 | 28867 |
| aws-compio-a10a | compio-aa | compio-base | wake | 10/10 | 0.967 [0.899, 1.050] | 0.2861 | 1.0000 (40) | INCONCLUSIVE | 9602.5 | 9619.0 | 0.998 | 1505238 | 1579900 |
| aws-compio-a10a | compio-final | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.011] | 0.6762 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2084246 | 2126620 |
| aws-compio-a10a | compio-final | compio-base | spawn | 10/10 | 0.064 [0.061, 0.064] | 0.0000 | 0.0004 (40) | BETTER | 9992.5 | 9971.5 | 1.002 | 33021164 | 24872140 |
| aws-compio-a10a | compio-final | compio-base | timer1ms | 10/10 | 0.973 [0.870, 1.030] | 0.2848 | 1.0000 (40) | INCONCLUSIVE | 409.5 | 415.5 | 0.986 | 28914 | 28867 |
| aws-compio-a10a | compio-final | compio-base | wake | 10/10 | 0.904 [0.841, 0.968] | 0.0000 | 0.0005 (40) | SIGNIFICANT, BELOW MARGIN | 9609.0 | 9619.0 | 0.999 | 1462496 | 1579900 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | echo64 | 10/10 | 1.005 [1.002, 1.019] | 0.1119 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2114280 | 2126620 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | spawn | 10/10 | 0.072 [0.067, 0.073] | 0.0000 | 0.0004 (40) | BETTER | 9997.0 | 9971.5 | 1.003 | 32208690 | 24872140 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | timer1ms | 10/10 | 0.973 [0.888, 1.034] | 0.3096 | 1.0000 (40) | INCONCLUSIVE | 407.5 | 415.5 | 0.981 | 28894 | 28867 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | wake | 10/10 | 0.946 [0.883, 1.023] | 0.1097 | 1.0000 (40) | INCONCLUSIVE | 9622.5 | 9619.0 | 1.000 | 1432772 | 1579900 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | echo64 | 10/10 | 1.006 [1.002, 1.011] | 0.1675 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2114280 | 2084246 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | spawn | 10/10 | 1.124 [1.105, 1.144] | 0.0000 | 0.0004 (40) | WORSE | 9997.0 | 9992.5 | 1.000 | 32208690 | 33021164 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | timer1ms | 10/10 | 1.001 [0.911, 1.114] | 0.9455 | 1.0000 (40) | INCONCLUSIVE | 407.5 | 409.5 | 0.995 | 28894 | 28914 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | wake | 10/10 | 1.045 [1.023, 1.101] | 0.0001 | 0.0029 (40) | SIGNIFICANT, BELOW MARGIN | 9622.5 | 9609.0 | 1.001 | 1432772 | 1462496 |
| aws-compio-a10a | compio-final-slack1 | compio-base | echo64 | 10/10 | 1.002 [1.000, 1.015] | 0.3215 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2167732 | 2126620 |
| aws-compio-a10a | compio-final-slack1 | compio-base | spawn | 10/10 | 0.064 [0.061, 0.065] | 0.0000 | 0.0004 (40) | BETTER | 9990.0 | 9971.5 | 1.002 | 32761212 | 24872140 |
| aws-compio-a10a | compio-final-slack1 | compio-base | timer1ms | 10/10 | 0.983 [0.948, 1.051] | 0.7954 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 410.0 | 415.5 | 0.987 | 28898 | 28867 |
| aws-compio-a10a | compio-final-slack1 | compio-base | wake | 10/10 | 0.918 [0.854, 0.988] | 0.0113 | 0.2260 (40) | INCONCLUSIVE | 9641.5 | 9619.0 | 1.002 | 1450308 | 1579900 |
| aws-compio-a10a | compio-final-slack1 | compio-final | echo64 | 10/10 | 1.003 [0.999, 1.006] | 0.5088 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2167732 | 2084246 |
| aws-compio-a10a | compio-final-slack1 | compio-final | spawn | 10/10 | 1.008 [0.994, 1.022] | 0.3392 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9990.0 | 9992.5 | 1.000 | 32761212 | 33021164 |
| aws-compio-a10a | compio-final-slack1 | compio-final | timer1ms | 10/10 | 1.011 [0.975, 1.131] | 0.1929 | 1.0000 (40) | INCONCLUSIVE | 410.0 | 409.5 | 1.001 | 28898 | 28914 |
| aws-compio-a10a | compio-final-slack1 | compio-final | wake | 10/10 | 1.015 [0.987, 1.051] | 0.0916 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9641.5 | 9609.0 | 1.003 | 1450308 | 1462496 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | echo64 | 10/10 | 14.901 [14.791, 15.328] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 152004 | 2126620 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | spawn | 10/10 | 1.042 [0.990, 1.085] | 0.0044 | 0.0934 (40) | NO PRACTICAL DIFFERENCE | 9994.0 | 9971.5 | 1.002 | 16326154 | 24872140 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | timer1ms | 10/10 | 0.029 [0.026, 0.034] | 0.0000 | 0.0004 (40) | BETTER | 29964.5 | 415.5 | 72.117 | 29882 | 28867 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | wake | 10/10 | 1.150 [1.047, 1.256] | 0.0000 | 0.0005 (40) | WORSE | 15147.5 | 9619.0 | 1.575 | 1794796 | 1579900 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | echo64 | 10/10 | 14.912 [14.796, 15.305] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 152004 | 2084246 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | spawn | 10/10 | 16.370 [16.260, 16.961] | 0.0000 | 0.0004 (40) | WORSE | 9994.0 | 9992.5 | 1.000 | 16326154 | 33021164 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | timer1ms | 10/10 | 0.030 [0.026, 0.036] | 0.0000 | 0.0004 (40) | BETTER | 29964.5 | 409.5 | 73.173 | 29882 | 28914 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | wake | 10/10 | 1.271 [1.211, 1.335] | 0.0000 | 0.0004 (40) | WORSE | 15147.5 | 9609.0 | 1.576 | 1794796 | 1462496 |
| aws-compio-a10a | compio-final-spinforever | compio-base | echo64 | 10/10 | 11.765 [11.635, 12.130] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 193852 | 2126620 |
| aws-compio-a10a | compio-final-spinforever | compio-base | spawn | 10/10 | 1.032 [0.979, 1.071] | 0.0424 | 0.8060 (40) | NO PRACTICAL DIFFERENCE | 9993.0 | 9971.5 | 1.002 | 17833240 | 24872140 |
| aws-compio-a10a | compio-final-spinforever | compio-base | timer1ms | 10/10 | 0.158 [0.153, 0.168] | 0.0000 | 0.0004 (40) | BETTER | 29961.5 | 415.5 | 72.110 | 29580 | 28867 |
| aws-compio-a10a | compio-final-spinforever | compio-base | wake | 10/10 | 1.008 [0.947, 1.086] | 0.6518 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 15158.5 | 9619.0 | 1.576 | 1765348 | 1579900 |
| aws-compio-a10a | compio-final-spinforever | compio-final | echo64 | 10/10 | 11.774 [11.647, 12.130] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 193852 | 2084246 |
| aws-compio-a10a | compio-final-spinforever | compio-final | spawn | 10/10 | 16.214 [16.058, 16.743] | 0.0000 | 0.0004 (40) | WORSE | 9993.0 | 9992.5 | 1.000 | 17833240 | 33021164 |
| aws-compio-a10a | compio-final-spinforever | compio-final | timer1ms | 10/10 | 0.162 [0.158, 0.181] | 0.0000 | 0.0004 (40) | BETTER | 29961.5 | 409.5 | 73.166 | 29580 | 28914 |
| aws-compio-a10a | compio-final-spinforever | compio-final | wake | 10/10 | 1.115 [1.094, 1.155] | 0.0000 | 0.0004 (40) | WORSE | 15158.5 | 9609.0 | 1.578 | 1765348 | 1462496 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-compio-a10a | compio-aa | compio-base | echo64 | 10/10 | 0.998 [0.994, 1.002] | 0.1795 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2143846 | 2147490 |
| aws-compio-a10a | compio-aa | compio-base | spawn | 10/10 | 1.001 [0.997, 1.013] | 0.5851 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9994.0 | 9994.0 | 1.000 | 24405742 | 24427242 |
| aws-compio-a10a | compio-aa | compio-base | timer1ms | 10/10 | 1.003 [0.981, 1.030] | 0.6205 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 429.5 | 429.0 | 1.001 | 27981 | 27974 |
| aws-compio-a10a | compio-aa | compio-base | wake | 10/10 | 0.992 [0.958, 1.067] | 0.6669 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9523.0 | 9573.5 | 0.995 | 1392989 | 1401085 |
| aws-compio-a10a | compio-final | compio-base | echo64 | 10/10 | 0.998 [0.994, 1.004] | 0.6064 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2143740 | 2147490 |
| aws-compio-a10a | compio-final | compio-base | spawn | 10/10 | 0.062 [0.062, 0.062] | 0.0000 | 0.0004 (40) | BETTER | 9998.0 | 9994.0 | 1.000 | 32307692 | 24427242 |
| aws-compio-a10a | compio-final | compio-base | timer1ms | 10/10 | 0.993 [0.969, 1.024] | 0.6003 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 422.0 | 429.0 | 0.984 | 28020 | 27974 |
| aws-compio-a10a | compio-final | compio-base | wake | 10/10 | 0.942 [0.914, 0.997] | 0.1341 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9593.0 | 9573.5 | 1.002 | 1399474 | 1401085 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | echo64 | 10/10 | 1.010 [1.005, 1.016] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE | 9998.0 | 9999.0 | 1.000 | 2125080 | 2147490 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | spawn | 10/10 | 0.070 [0.069, 0.070] | 0.0000 | 0.0004 (40) | BETTER | 9998.0 | 9994.0 | 1.000 | 31944294 | 24427242 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | timer1ms | 10/10 | 1.003 [0.989, 1.031] | 0.2818 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 424.0 | 429.0 | 0.988 | 27994 | 27974 |
| aws-compio-a10a | compio-final-mimalloc | compio-base | wake | 10/10 | 0.946 [0.917, 0.995] | 0.0158 | 0.2843 (40) | NO PRACTICAL DIFFERENCE | 9592.5 | 9573.5 | 1.002 | 1444216 | 1401085 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | echo64 | 10/10 | 1.012 [1.006, 1.018] | 0.0000 | 0.0007 (40) | NO PRACTICAL DIFFERENCE | 9998.0 | 9999.0 | 1.000 | 2125080 | 2143740 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | spawn | 10/10 | 1.117 [1.117, 1.121] | 0.0000 | 0.0004 (40) | WORSE | 9998.0 | 9998.0 | 1.000 | 31944294 | 32307692 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | timer1ms | 10/10 | 1.011 [0.993, 1.036] | 0.0990 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 424.0 | 422.0 | 1.005 | 27994 | 28020 |
| aws-compio-a10a | compio-final-mimalloc | compio-final | wake | 10/10 | 1.004 [0.946, 1.036] | 0.5713 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9592.5 | 9593.0 | 1.000 | 1444216 | 1399474 |
| aws-compio-a10a | compio-final-slack1 | compio-base | echo64 | 10/10 | 1.000 [0.996, 1.004] | 0.9790 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2148118 | 2147490 |
| aws-compio-a10a | compio-final-slack1 | compio-base | spawn | 10/10 | 0.063 [0.062, 0.063] | 0.0000 | 0.0004 (40) | BETTER | 9998.0 | 9994.0 | 1.000 | 32080588 | 24427242 |
| aws-compio-a10a | compio-final-slack1 | compio-base | timer1ms | 10/10 | 1.001 [0.987, 1.028] | 0.5736 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 421.5 | 429.0 | 0.983 | 27996 | 27974 |
| aws-compio-a10a | compio-final-slack1 | compio-base | wake | 10/10 | 0.911 [0.881, 0.975] | 0.0099 | 0.1886 (40) | INCONCLUSIVE | 9582.0 | 9573.5 | 1.001 | 1447482 | 1401085 |
| aws-compio-a10a | compio-final-slack1 | compio-final | echo64 | 10/10 | 1.002 [0.996, 1.005] | 0.5712 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2148118 | 2143740 |
| aws-compio-a10a | compio-final-slack1 | compio-final | spawn | 10/10 | 1.006 [1.004, 1.012] | 0.0001 | 0.0017 (40) | NO PRACTICAL DIFFERENCE | 9998.0 | 9998.0 | 1.000 | 32080588 | 32307692 |
| aws-compio-a10a | compio-final-slack1 | compio-final | timer1ms | 10/10 | 1.008 [0.991, 1.033] | 0.2626 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 421.5 | 422.0 | 0.999 | 27996 | 28020 |
| aws-compio-a10a | compio-final-slack1 | compio-final | wake | 10/10 | 0.967 [0.926, 1.016] | 0.1993 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9582.0 | 9593.0 | 0.999 | 1447482 | 1399474 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | echo64 | 10/10 | 14.932 [14.834, 15.000] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 148317 | 2147490 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | spawn | 10/10 | 1.041 [1.036, 1.044] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE | 9998.0 | 9994.0 | 1.000 | 15973192 | 24427242 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | timer1ms | 10/10 | 0.018 [0.018, 0.019] | 0.0000 | 0.0004 (40) | BETTER | 29987.0 | 429.0 | 69.900 | 29879 | 27974 |
| aws-compio-a10a | compio-final-spin1000 | compio-base | wake | 10/10 | 1.099 [1.068, 1.161] | 0.0000 | 0.0007 (40) | SIGNIFICANT, BELOW MARGIN | 15074.0 | 9573.5 | 1.575 | 1795696 | 1401085 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | echo64 | 10/10 | 14.955 [14.846, 15.022] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 148317 | 2143740 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | spawn | 10/10 | 16.704 [16.658, 16.743] | 0.0000 | 0.0004 (40) | WORSE | 9998.0 | 9998.0 | 1.000 | 15973192 | 32307692 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | timer1ms | 10/10 | 0.018 [0.018, 0.019] | 0.0000 | 0.0004 (40) | BETTER | 29987.0 | 422.0 | 71.059 | 29879 | 28020 |
| aws-compio-a10a | compio-final-spin1000 | compio-final | wake | 10/10 | 1.167 [1.108, 1.215] | 0.0000 | 0.0005 (40) | WORSE | 15074.0 | 9593.0 | 1.571 | 1795696 | 1399474 |
| aws-compio-a10a | compio-final-spinforever | compio-base | echo64 | 10/10 | 11.784 [11.739, 11.853] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 189747 | 2147490 |
| aws-compio-a10a | compio-final-spinforever | compio-base | spawn | 10/10 | 1.027 [1.022, 1.032] | 0.0000 | 0.0005 (40) | NO PRACTICAL DIFFERENCE | 9998.0 | 9994.0 | 1.000 | 17532780 | 24427242 |
| aws-compio-a10a | compio-final-spinforever | compio-base | timer1ms | 10/10 | 0.104 [0.104, 0.107] | 0.0000 | 0.0004 (40) | BETTER | 29984.0 | 429.0 | 69.893 | 29582 | 27974 |
| aws-compio-a10a | compio-final-spinforever | compio-base | wake | 10/10 | 0.964 [0.933, 1.007] | 0.1581 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 15124.0 | 9573.5 | 1.580 | 1814302 | 1401085 |
| aws-compio-a10a | compio-final-spinforever | compio-final | echo64 | 10/10 | 11.803 [11.743, 11.870] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 189747 | 2143740 |
| aws-compio-a10a | compio-final-spinforever | compio-final | spawn | 10/10 | 16.471 [16.432, 16.580] | 0.0000 | 0.0004 (40) | WORSE | 9998.0 | 9998.0 | 1.000 | 17532780 | 32307692 |
| aws-compio-a10a | compio-final-spinforever | compio-final | timer1ms | 10/10 | 0.105 [0.104, 0.108] | 0.0000 | 0.0004 (40) | BETTER | 29984.0 | 422.0 | 71.052 | 29582 | 28020 |
| aws-compio-a10a | compio-final-spinforever | compio-final | wake | 10/10 | 1.023 [0.966, 1.049] | 0.6839 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 15124.0 | 9593.0 | 1.577 | 1814302 | 1399474 |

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
| aws-glommio-a10a | glommio-aa | glommio-base | echo64 | 10/10 | 0.996 [0.988, 1.003] | 0.2132 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 937182 | 934182 |
| aws-glommio-a10a | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [0.989, 1.011] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73220836 | 73391404 |
| aws-glommio-a10a | glommio-aa | glommio-base | timer1ms | 10/10 | 0.982 [0.973, 0.995] | 0.0024 | 0.0636 (40) | NO PRACTICAL DIFFERENCE | 938.0 | 939.0 | 0.999 | 28358 | 28333 |
| aws-glommio-a10a | glommio-aa | glommio-base | wake | 10/10 | 1.000 [0.959, 1.032] | 0.7781 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 14564.0 | 14560.5 | 1.000 | 1082202 | 1074733 |
| aws-glommio-a10a | glommio-final | glommio-base | echo64 | 10/10 | 0.998 [0.988, 1.011] | 0.9885 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 936968 | 934182 |
| aws-glommio-a10a | glommio-final | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0698 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73244945 | 73391404 |
| aws-glommio-a10a | glommio-final | glommio-base | timer1ms | 10/10 | 0.980 [0.973, 0.988] | 0.0008 | 0.0230 (40) | NO PRACTICAL DIFFERENCE | 1101.5 | 939.0 | 1.173 | 28382 | 28333 |
| aws-glommio-a10a | glommio-final | glommio-base | wake | 10/10 | 0.567 [0.551, 0.577] | 0.0000 | 0.0004 (40) | BETTER | 13162.0 | 14560.5 | 0.904 | 1560376 | 1074733 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | echo64 | 10/10 | 1.005 [0.996, 1.014] | 0.1281 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 927239 | 934182 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | spawn | 10/10 | 1.080 [1.067, 1.102] | 0.0000 | 0.0004 (40) | SIGNIFICANT, BELOW MARGIN | 9999.0 | 9999.0 | 1.000 | 74603348 | 73391404 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | timer1ms | 10/10 | 0.994 [0.981, 1.014] | 0.6741 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 1123.5 | 939.0 | 1.196 | 28352 | 28333 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | wake | 10/10 | 0.586 [0.569, 0.596] | 0.0000 | 0.0004 (40) | BETTER | 13341.5 | 14560.5 | 0.916 | 1530630 | 1074733 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | echo64 | 10/10 | 1.007 [0.993, 1.017] | 0.2736 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 927239 | 936968 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | spawn | 10/10 | 1.067 [1.067, 1.095] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 74603348 | 73244945 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | timer1ms | 10/10 | 1.014 [1.004, 1.033] | 0.0277 | 0.6364 (40) | NO PRACTICAL DIFFERENCE | 1123.5 | 1101.5 | 1.020 | 28352 | 28382 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | wake | 10/10 | 1.033 [1.016, 1.048] | 0.0003 | 0.0081 (40) | NO PRACTICAL DIFFERENCE | 13341.5 | 13162.0 | 1.014 | 1530630 | 1560376 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | echo64 | 10/10 | 0.999 [0.990, 1.003] | 0.3879 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 933568 | 934182 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0698 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73254796 | 73391404 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | timer1ms | 10/10 | 0.983 [0.974, 0.988] | 0.0005 | 0.0157 (40) | NO PRACTICAL DIFFERENCE | 1104.5 | 939.0 | 1.176 | 28373 | 28333 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | wake | 10/10 | 0.543 [0.527, 0.557] | 0.0000 | 0.0004 (40) | BETTER | 13015.5 | 14560.5 | 0.894 | 1586886 | 1074733 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | echo64 | 10/10 | 1.001 [0.986, 1.008] | 0.5650 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 933568 | 936968 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | spawn | 10/10 | 1.000 [0.994, 1.006] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73254796 | 73244945 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | timer1ms | 10/10 | 1.002 [0.997, 1.006] | 0.6812 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 1104.5 | 1101.5 | 1.003 | 28373 | 28382 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | wake | 10/10 | 0.957 [0.939, 0.982] | 0.0002 | 0.0054 (40) | NO PRACTICAL DIFFERENCE | 13015.5 | 13162.0 | 0.989 | 1586886 | 1560376 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | echo64 | 10/10 | 0.994 [0.986, 1.000] | 0.0511 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 938708 | 934182 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | spawn | 10/10 | 1.006 [0.994, 1.011] | 0.6499 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73129849 | 73391404 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | timer1ms | 10/10 | 0.019 [0.019, 0.020] | 0.0000 | 0.0004 (40) | BETTER | 29999.0 | 939.0 | 31.948 | 29904 | 28333 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | wake | 10/10 | 0.555 [0.539, 0.565] | 0.0000 | 0.0004 (40) | BETTER | 13084.0 | 14560.5 | 0.899 | 1568266 | 1074733 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | echo64 | 10/10 | 0.996 [0.982, 1.004] | 0.2093 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 938708 | 936968 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | spawn | 10/10 | 0.994 [0.989, 1.000] | 0.3498 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73129849 | 73244945 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | timer1ms | 10/10 | 0.020 [0.020, 0.020] | 0.0000 | 0.0004 (40) | BETTER | 29999.0 | 1101.5 | 27.235 | 29904 | 28382 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | wake | 10/10 | 0.977 [0.965, 0.994] | 0.0203 | 0.4863 (40) | NO PRACTICAL DIFFERENCE | 13084.0 | 13162.0 | 0.994 | 1568266 | 1560376 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | echo64 | 10/10 | 0.995 [0.986, 1.002] | 0.2286 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 937846 | 934182 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.1789 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73135070 | 73391404 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | timer1ms | 10/10 | 0.980 [0.971, 0.986] | 0.0077 | 0.1919 (40) | NO PRACTICAL DIFFERENCE | 2300.0 | 939.0 | 2.449 | 28482 | 28333 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | wake | 10/10 | 0.541 [0.526, 0.556] | 0.0000 | 0.0004 (40) | BETTER | 13040.5 | 14560.5 | 0.896 | 1589616 | 1074733 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | echo64 | 10/10 | 0.997 [0.983, 1.006] | 0.3962 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 937846 | 936968 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | spawn | 10/10 | 1.000 [0.989, 1.006] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 73135070 | 73244945 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | timer1ms | 10/10 | 0.999 [0.994, 1.004] | 0.9785 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 2300.0 | 1101.5 | 2.088 | 28482 | 28382 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | wake | 10/10 | 0.953 [0.936, 0.980] | 0.0020 | 0.0538 (40) | NO PRACTICAL DIFFERENCE | 13040.5 | 13162.0 | 0.991 | 1589616 | 1560376 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a | glommio-aa | glommio-base | echo64 | 10/10 | 0.999 [0.992, 1.007] | 0.7183 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 916542 | 917872 |
| aws-glommio-a10a | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.011] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71437818 | 71551921 |
| aws-glommio-a10a | glommio-aa | glommio-base | timer1ms | 10/10 | 0.980 [0.964, 1.006] | 0.1516 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 977.0 | 979.5 | 0.997 | 27532 | 27499 |
| aws-glommio-a10a | glommio-aa | glommio-base | wake | 10/10 | 0.976 [0.960, 1.007] | 0.2031 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 14589.0 | 14471.5 | 1.008 | 1060177 | 1055470 |
| aws-glommio-a10a | glommio-final | glommio-base | echo64 | 10/10 | 0.997 [0.991, 1.003] | 0.2968 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 916148 | 917872 |
| aws-glommio-a10a | glommio-final | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71365136 | 71551921 |
| aws-glommio-a10a | glommio-final | glommio-base | timer1ms | 10/10 | 0.989 [0.973, 0.997] | 0.0142 | 0.3695 (40) | NO PRACTICAL DIFFERENCE | 1138.0 | 979.5 | 1.162 | 27565 | 27499 |
| aws-glommio-a10a | glommio-final | glommio-base | wake | 10/10 | 0.554 [0.542, 0.568] | 0.0000 | 0.0004 (40) | BETTER | 13030.5 | 14471.5 | 0.900 | 1512751 | 1055470 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | echo64 | 10/10 | 1.009 [1.004, 1.018] | 0.0009 | 0.0251 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 905612 | 917872 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | spawn | 10/10 | 1.102 [1.102, 1.114] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 72908226 | 71551921 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | timer1ms | 10/10 | 0.993 [0.971, 1.000] | 0.0383 | 0.9189 (40) | NO PRACTICAL DIFFERENCE | 1156.5 | 979.5 | 1.181 | 27558 | 27499 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | wake | 10/10 | 0.583 [0.576, 0.596] | 0.0000 | 0.0004 (40) | BETTER | 13337.5 | 14471.5 | 0.922 | 1469552 | 1055470 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | echo64 | 10/10 | 1.012 [1.007, 1.020] | 0.0002 | 0.0045 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 905612 | 916148 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | spawn | 10/10 | 1.102 [1.102, 1.114] | 0.0000 | 0.0004 (40) | WORSE | 9999.0 | 9999.0 | 1.000 | 72908226 | 71365136 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | timer1ms | 10/10 | 1.004 [0.984, 1.017] | 0.6040 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 1156.5 | 1138.0 | 1.016 | 27558 | 27565 |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | wake | 10/10 | 1.053 [1.031, 1.077] | 0.0000 | 0.0010 (40) | NO PRACTICAL DIFFERENCE | 13337.5 | 13030.5 | 1.024 | 1469552 | 1512751 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | echo64 | 10/10 | 0.993 [0.988, 1.000] | 0.0916 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 919882 | 917872 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71277926 | 71551921 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | timer1ms | 10/10 | 0.989 [0.973, 0.997] | 0.0277 | 0.6925 (40) | NO PRACTICAL DIFFERENCE | 1139.0 | 979.5 | 1.163 | 27554 | 27499 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | wake | 10/10 | 0.542 [0.523, 0.552] | 0.0000 | 0.0004 (40) | BETTER | 13086.0 | 14471.5 | 0.904 | 1522552 | 1055470 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | echo64 | 10/10 | 0.996 [0.991, 1.002] | 0.4190 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 919882 | 916148 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71277926 | 71365136 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | timer1ms | 10/10 | 1.000 [0.986, 1.014] | 0.7742 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 1139.0 | 1138.0 | 1.001 | 27554 | 27565 |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | wake | 10/10 | 0.978 [0.937, 1.000] | 0.0106 | 0.2864 (40) | NO PRACTICAL DIFFERENCE | 13086.0 | 13030.5 | 1.004 | 1522552 | 1512751 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | echo64 | 10/10 | 0.997 [0.989, 1.003] | 0.1576 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 915666 | 917872 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71424064 | 71551921 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | timer1ms | 10/10 | 0.015 [0.015, 0.015] | 0.0000 | 0.0004 (40) | BETTER | 29999.0 | 979.5 | 30.627 | 29898 | 27499 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | wake | 10/10 | 0.542 [0.535, 0.554] | 0.0000 | 0.0004 (40) | BETTER | 13042.0 | 14471.5 | 0.901 | 1551589 | 1055470 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | echo64 | 10/10 | 1.000 [0.992, 1.006] | 0.6836 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 915666 | 916148 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71424064 | 71365136 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | timer1ms | 10/10 | 0.015 [0.015, 0.015] | 0.0000 | 0.0004 (40) | BETTER | 29999.0 | 1138.0 | 26.361 | 29898 | 27565 |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | wake | 10/10 | 0.977 [0.955, 1.002] | 0.0411 | 0.9464 (40) | NO PRACTICAL DIFFERENCE | 13042.0 | 13030.5 | 1.001 | 1551589 | 1512751 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | echo64 | 10/10 | 0.997 [0.991, 1.005] | 0.7269 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 916501 | 917872 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 0.4737 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71592410 | 71551921 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | timer1ms | 10/10 | 0.975 [0.960, 0.986] | 0.0011 | 0.0300 (40) | NO PRACTICAL DIFFERENCE | 2306.5 | 979.5 | 2.355 | 27660 | 27499 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | wake | 10/10 | 0.539 [0.532, 0.552] | 0.0000 | 0.0004 (40) | BETTER | 13056.0 | 14471.5 | 0.902 | 1540250 | 1055470 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | echo64 | 10/10 | 1.000 [0.995, 1.008] | 0.5252 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 916501 | 916148 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 71592410 | 71365136 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | timer1ms | 10/10 | 0.986 [0.972, 1.002] | 0.2549 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 2306.5 | 1138.0 | 2.027 | 27660 | 27565 |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | wake | 10/10 | 0.973 [0.951, 0.999] | 0.0455 | 1.0000 (40) | NO PRACTICAL DIFFERENCE | 13056.0 | 13030.5 | 1.002 | 1540250 | 1512751 |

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
| aws-smol-a10a | smol-aa | smol-base | echo64 | 10/10 | 0.995 [0.983, 1.014] | 0.9681 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8907.5 | 8907.5 | 1.000 | 453262 | 440861 |
| aws-smol-a10a | smol-aa | smol-base | spawn | 10/10 | 0.999 [0.975, 1.026] | 0.8818 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 10009.0 | 9989.5 | 1.002 | 1457545 | 1488881 |
| aws-smol-a10a | smol-aa | smol-base | timer1ms | 10/10 | 1.005 [0.990, 1.020] | 0.5308 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 683.0 | 681.5 | 1.002 | 29088 | 29090 |
| aws-smol-a10a | smol-aa | smol-base | wake | 10/10 | 1.015 [0.875, 1.262] | 0.6209 | 1.0000 (56) | INCONCLUSIVE | 9962.5 | 9863.5 | 1.010 | 1477512 | 1528806 |
| aws-smol-a10a | smol-final | smol-base | echo64 | 10/10 | 0.999 [0.969, 1.019] | 0.4697 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8937.0 | 8907.5 | 1.003 | 433880 | 440861 |
| aws-smol-a10a | smol-final | smol-base | spawn | 10/10 | 0.793 [0.770, 0.940] | 0.0000 | 0.0006 (56) | BETTER | 10020.0 | 9989.5 | 1.003 | 1836220 | 1488881 |
| aws-smol-a10a | smol-final | smol-base | timer1ms | 10/10 | 0.971 [0.956, 0.998] | 0.0115 | 0.2757 (56) | NO PRACTICAL DIFFERENCE | 679.0 | 681.5 | 0.996 | 29102 | 29090 |
| aws-smol-a10a | smol-final | smol-base | wake | 10/10 | 0.649 [0.558, 0.821] | 0.0034 | 0.0881 (56) | INCONCLUSIVE | 9735.0 | 9863.5 | 0.987 | 1780742 | 1528806 |
| aws-smol-a10a | smol-final-knobpath | smol-base | echo64 | 10/10 | 1.003 [0.976, 1.024] | 0.8908 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8898.5 | 8907.5 | 0.999 | 437311 | 440861 |
| aws-smol-a10a | smol-final-knobpath | smol-base | spawn | 10/10 | 0.778 [0.763, 0.860] | 0.0000 | 0.0006 (56) | BETTER | 10058.5 | 9989.5 | 1.007 | 1847512 | 1488881 |
| aws-smol-a10a | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.994 [0.955, 1.008] | 0.0718 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 689.0 | 681.5 | 1.011 | 29096 | 29090 |
| aws-smol-a10a | smol-final-knobpath | smol-base | wake | 10/10 | 0.632 [0.546, 0.714] | 0.0002 | 0.0045 (56) | BETTER | 9852.0 | 9863.5 | 0.999 | 1818858 | 1528806 |
| aws-smol-a10a | smol-final-knobpath | smol-final | echo64 | 10/10 | 1.004 [0.976, 1.037] | 0.5310 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8898.5 | 8937.0 | 0.996 | 437311 | 433880 |
| aws-smol-a10a | smol-final-knobpath | smol-final | spawn | 10/10 | 0.981 [0.827, 1.072] | 0.5515 | 1.0000 (56) | INCONCLUSIVE | 10058.5 | 10020.0 | 1.004 | 1847512 | 1836220 |
| aws-smol-a10a | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.023 [0.977, 1.041] | 0.6523 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 689.0 | 679.0 | 1.015 | 29096 | 29102 |
| aws-smol-a10a | smol-final-knobpath | smol-final | wake | 10/10 | 0.974 [0.755, 1.052] | 0.3438 | 1.0000 (56) | INCONCLUSIVE | 9852.0 | 9735.0 | 1.012 | 1818858 | 1780742 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | echo64 | 10/10 | 1.001 [0.991, 1.019] | 0.4940 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8866.0 | 8907.5 | 0.995 | 434724 | 440861 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | spawn | 10/10 | 0.816 [0.792, 0.969] | 0.0004 | 0.0102 (56) | BETTER | 9852.0 | 9989.5 | 0.986 | 1765421 | 1488881 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | timer1ms | 10/10 | 1.006 [0.988, 1.020] | 0.9455 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 689.5 | 681.5 | 1.012 | 29090 | 29090 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | wake | 10/10 | 0.655 [0.562, 0.746] | 0.0001 | 0.0038 (56) | BETTER | 9791.0 | 9863.5 | 0.993 | 1716715 | 1528806 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | echo64 | 10/10 | 1.003 [0.994, 1.033] | 0.1852 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8866.0 | 8937.0 | 0.992 | 434724 | 433880 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | spawn | 10/10 | 1.029 [0.865, 1.220] | 0.5300 | 1.0000 (56) | INCONCLUSIVE | 9852.0 | 10020.0 | 0.983 | 1765421 | 1836220 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | timer1ms | 10/10 | 1.036 [1.008, 1.053] | 0.0285 | 0.6558 (56) | NO PRACTICAL DIFFERENCE | 689.5 | 679.0 | 1.015 | 29090 | 29102 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | wake | 10/10 | 1.009 [0.784, 1.061] | 0.4983 | 1.0000 (56) | INCONCLUSIVE | 9791.0 | 9735.0 | 1.006 | 1716715 | 1780742 |
| aws-smol-a10a | smol-final-slack1 | smol-base | echo64 | 10/10 | 1.001 [0.954, 1.024] | 0.5021 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8910.0 | 8907.5 | 1.000 | 435560 | 440861 |
| aws-smol-a10a | smol-final-slack1 | smol-base | spawn | 10/10 | 0.794 [0.769, 0.862] | 0.0000 | 0.0006 (56) | BETTER | 9971.5 | 9989.5 | 0.998 | 1848332 | 1488881 |
| aws-smol-a10a | smol-final-slack1 | smol-base | timer1ms | 10/10 | 0.983 [0.946, 1.013] | 0.0913 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 678.5 | 681.5 | 0.996 | 29104 | 29090 |
| aws-smol-a10a | smol-final-slack1 | smol-base | wake | 10/10 | 0.670 [0.574, 0.838] | 0.0068 | 0.1705 (56) | INCONCLUSIVE | 9769.0 | 9863.5 | 0.990 | 1774971 | 1528806 |
| aws-smol-a10a | smol-final-slack1 | smol-final | echo64 | 10/10 | 1.002 [0.952, 1.037] | 0.9093 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8910.0 | 8937.0 | 0.997 | 435560 | 433880 |
| aws-smol-a10a | smol-final-slack1 | smol-final | spawn | 10/10 | 1.002 [0.841, 1.078] | 0.7324 | 1.0000 (56) | INCONCLUSIVE | 9971.5 | 10020.0 | 0.995 | 1848332 | 1836220 |
| aws-smol-a10a | smol-final-slack1 | smol-final | timer1ms | 10/10 | 1.012 [0.970, 1.042] | 0.7523 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 678.5 | 679.0 | 0.999 | 29104 | 29102 |
| aws-smol-a10a | smol-final-slack1 | smol-final | wake | 10/10 | 1.031 [0.795, 1.341] | 0.5996 | 1.0000 (56) | INCONCLUSIVE | 9769.0 | 9735.0 | 1.003 | 1774971 | 1780742 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | echo64 | 10/10 | 1.626 [1.611, 1.664] | 0.0000 | 0.0006 (56) | WORSE | 11911.0 | 8907.5 | 1.337 | 231966 | 440861 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | spawn | 10/10 | 5.915 [5.762, 6.050] | 0.0000 | 0.0006 (56) | WORSE | 10714.0 | 9989.5 | 1.073 | 257353 | 1488881 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | timer1ms | 10/10 | 0.010 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER | 30041.5 | 681.5 | 44.081 | 29960 | 29090 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | wake | 10/10 | 8.622 [7.486, 9.680] | 0.0000 | 0.0006 (56) | WORSE | 10726.5 | 9863.5 | 1.087 | 258954 | 1528806 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | echo64 | 10/10 | 1.628 [1.616, 1.681] | 0.0000 | 0.0006 (56) | WORSE | 11911.0 | 8937.0 | 1.333 | 231966 | 433880 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | spawn | 10/10 | 7.459 [6.282, 7.611] | 0.0000 | 0.0006 (56) | WORSE | 10714.0 | 10020.0 | 1.069 | 257353 | 1836220 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | timer1ms | 10/10 | 0.011 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER | 30041.5 | 679.0 | 44.244 | 29960 | 29102 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | wake | 10/10 | 13.279 [10.415, 14.208] | 0.0000 | 0.0006 (56) | WORSE | 10726.5 | 9735.0 | 1.102 | 258954 | 1780742 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | echo64 | 10/10 | 1.621 [1.608, 1.669] | 0.0000 | 0.0006 (56) | WORSE | 11911.0 | 8898.5 | 1.339 | 231966 | 437311 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | spawn | 10/10 | 7.604 [6.833, 7.674] | 0.0000 | 0.0006 (56) | WORSE | 10714.0 | 10058.5 | 1.065 | 257353 | 1847512 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.010 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER | 30041.5 | 689.0 | 43.602 | 29960 | 29096 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | wake | 10/10 | 13.635 [12.781, 14.529] | 0.0000 | 0.0006 (56) | WORSE | 10726.5 | 9852.0 | 1.089 | 258954 | 1818858 |
| aws-smol-a10a | smol-final-spinforever | smol-base | echo64 | 10/10 | 1.417 [1.399, 1.449] | 0.0000 | 0.0006 (56) | WORSE | 12193.0 | 8907.5 | 1.369 | 266199 | 440861 |
| aws-smol-a10a | smol-final-spinforever | smol-base | spawn | 10/10 | 5.077 [4.940, 5.190] | 0.0000 | 0.0006 (56) | WORSE | 10843.0 | 9989.5 | 1.085 | 301892 | 1488881 |
| aws-smol-a10a | smol-final-spinforever | smol-base | timer1ms | 10/10 | 0.229 [0.227, 0.233] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 681.5 | 44.082 | 29410 | 29090 |
| aws-smol-a10a | smol-final-spinforever | smol-base | wake | 10/10 | 7.059 [6.040, 8.092] | 0.0000 | 0.0006 (56) | WORSE | 10939.0 | 9863.5 | 1.109 | 304608 | 1528806 |
| aws-smol-a10a | smol-final-spinforever | smol-final | echo64 | 10/10 | 1.419 [1.403, 1.465] | 0.0000 | 0.0006 (56) | WORSE | 12193.0 | 8937.0 | 1.364 | 266199 | 433880 |
| aws-smol-a10a | smol-final-spinforever | smol-final | spawn | 10/10 | 6.402 [5.385, 6.528] | 0.0000 | 0.0006 (56) | WORSE | 10843.0 | 10020.0 | 1.082 | 301892 | 1836220 |
| aws-smol-a10a | smol-final-spinforever | smol-final | timer1ms | 10/10 | 0.236 [0.231, 0.240] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 679.0 | 44.244 | 29410 | 29102 |
| aws-smol-a10a | smol-final-spinforever | smol-final | wake | 10/10 | 10.872 [8.383, 11.352] | 0.0000 | 0.0006 (56) | WORSE | 10939.0 | 9735.0 | 1.124 | 304608 | 1780742 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | echo64 | 10/10 | 1.413 [1.394, 1.453] | 0.0000 | 0.0006 (56) | WORSE | 12193.0 | 8898.5 | 1.370 | 266199 | 437311 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | spawn | 10/10 | 6.526 [5.890, 6.584] | 0.0000 | 0.0006 (56) | WORSE | 10843.0 | 10058.5 | 1.078 | 301892 | 1847512 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | timer1ms | 10/10 | 0.231 [0.229, 0.240] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 689.0 | 43.602 | 29410 | 29096 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | wake | 10/10 | 11.163 [10.471, 11.493] | 0.0000 | 0.0006 (56) | WORSE | 10939.0 | 9852.0 | 1.110 | 304608 | 1818858 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a | smol-aa | smol-base | echo64 | 10/10 | 1.020 [0.996, 1.045] | 0.0459 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8807.5 | 8894.0 | 0.990 | 435310 | 436065 |
| aws-smol-a10a | smol-aa | smol-base | spawn | 10/10 | 1.025 [0.975, 1.064] | 0.6103 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 10076.0 | 10135.5 | 0.994 | 1438430 | 1387996 |
| aws-smol-a10a | smol-aa | smol-base | timer1ms | 10/10 | 0.994 [0.963, 1.031] | 0.7995 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 734.5 | 738.5 | 0.995 | 28859 | 28853 |
| aws-smol-a10a | smol-aa | smol-base | wake | 10/10 | 0.971 [0.811, 1.142] | 0.3661 | 1.0000 (56) | INCONCLUSIVE | 9998.5 | 10003.5 | 1.000 | 1458354 | 1355662 |
| aws-smol-a10a | smol-final | smol-base | echo64 | 10/10 | 0.992 [0.973, 1.017] | 0.8135 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8907.0 | 8894.0 | 1.001 | 443906 | 436065 |
| aws-smol-a10a | smol-final | smol-base | spawn | 10/10 | 0.834 [0.791, 1.051] | 0.0159 | 0.4288 (56) | INCONCLUSIVE | 10024.5 | 10135.5 | 0.989 | 1712192 | 1387996 |
| aws-smol-a10a | smol-final | smol-base | timer1ms | 10/10 | 0.997 [0.967, 1.010] | 0.4475 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 745.0 | 738.5 | 1.009 | 28851 | 28853 |
| aws-smol-a10a | smol-final | smol-base | wake | 10/10 | 0.644 [0.540, 0.683] | 0.0001 | 0.0035 (56) | BETTER | 9827.0 | 10003.5 | 0.982 | 1626466 | 1355662 |
| aws-smol-a10a | smol-final-knobpath | smol-base | echo64 | 10/10 | 1.004 [0.984, 1.033] | 0.7033 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8814.5 | 8894.0 | 0.991 | 434913 | 436065 |
| aws-smol-a10a | smol-final-knobpath | smol-base | spawn | 10/10 | 0.815 [0.777, 0.982] | 0.0036 | 0.1058 (56) | INCONCLUSIVE | 9988.0 | 10135.5 | 0.985 | 1754046 | 1387996 |
| aws-smol-a10a | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.998 [0.968, 1.028] | 0.9765 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 755.5 | 738.5 | 1.023 | 28833 | 28853 |
| aws-smol-a10a | smol-final-knobpath | smol-base | wake | 10/10 | 0.654 [0.548, 0.819] | 0.0029 | 0.0877 (56) | INCONCLUSIVE | 9864.5 | 10003.5 | 0.986 | 1658442 | 1355662 |
| aws-smol-a10a | smol-final-knobpath | smol-final | echo64 | 10/10 | 1.011 [0.990, 1.040] | 0.5800 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8814.5 | 8907.0 | 0.990 | 434913 | 443906 |
| aws-smol-a10a | smol-final-knobpath | smol-final | spawn | 10/10 | 0.977 [0.772, 1.178] | 0.5730 | 1.0000 (56) | INCONCLUSIVE | 9988.0 | 10024.5 | 0.996 | 1754046 | 1712192 |
| aws-smol-a10a | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.002 [0.992, 1.030] | 0.4415 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 755.5 | 745.0 | 1.014 | 28833 | 28851 |
| aws-smol-a10a | smol-final-knobpath | smol-final | wake | 10/10 | 1.015 [0.964, 1.381] | 0.5169 | 1.0000 (56) | INCONCLUSIVE | 9864.5 | 9827.0 | 1.004 | 1658442 | 1626466 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | echo64 | 10/10 | 1.005 [0.991, 1.044] | 0.3533 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8827.0 | 8894.0 | 0.992 | 428338 | 436065 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | spawn | 10/10 | 0.825 [0.785, 1.042] | 0.0097 | 0.2719 (56) | INCONCLUSIVE | 10142.0 | 10135.5 | 1.001 | 1713239 | 1387996 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | timer1ms | 10/10 | 0.996 [0.966, 1.030] | 0.8669 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 756.5 | 738.5 | 1.024 | 28841 | 28853 |
| aws-smol-a10a | smol-final-mimalloc | smol-base | wake | 10/10 | 0.675 [0.565, 0.977] | 0.0188 | 0.4900 (56) | INCONCLUSIVE | 9823.5 | 10003.5 | 0.982 | 1616028 | 1355662 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | echo64 | 10/10 | 1.013 [0.992, 1.050] | 0.2942 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8827.0 | 8907.0 | 0.991 | 428338 | 443906 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | spawn | 10/10 | 0.989 [0.792, 1.233] | 0.8601 | 1.0000 (56) | INCONCLUSIVE | 10142.0 | 10024.5 | 1.012 | 1713239 | 1712192 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | timer1ms | 10/10 | 0.999 [0.991, 1.034] | 0.5421 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 756.5 | 745.0 | 1.015 | 28841 | 28851 |
| aws-smol-a10a | smol-final-mimalloc | smol-final | wake | 10/10 | 1.048 [1.003, 1.619] | 0.1449 | 1.0000 (56) | INCONCLUSIVE | 9823.5 | 9827.0 | 1.000 | 1616028 | 1626466 |
| aws-smol-a10a | smol-final-slack1 | smol-base | echo64 | 10/10 | 1.003 [0.931, 1.036] | 0.5328 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8864.0 | 8894.0 | 0.997 | 434834 | 436065 |
| aws-smol-a10a | smol-final-slack1 | smol-base | spawn | 10/10 | 0.829 [0.786, 1.060] | 0.0234 | 0.5846 (56) | INCONCLUSIVE | 10144.0 | 10135.5 | 1.001 | 1756088 | 1387996 |
| aws-smol-a10a | smol-final-slack1 | smol-base | timer1ms | 10/10 | 0.995 [0.964, 1.009] | 0.1439 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 745.5 | 738.5 | 1.009 | 28852 | 28853 |
| aws-smol-a10a | smol-final-slack1 | smol-base | wake | 10/10 | 0.648 [0.541, 0.715] | 0.0002 | 0.0067 (56) | BETTER | 9842.0 | 10003.5 | 0.984 | 1613118 | 1355662 |
| aws-smol-a10a | smol-final-slack1 | smol-final | echo64 | 10/10 | 1.011 [0.935, 1.044] | 0.6157 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 8864.0 | 8907.0 | 0.995 | 434834 | 443906 |
| aws-smol-a10a | smol-final-slack1 | smol-final | spawn | 10/10 | 0.994 [0.792, 1.279] | 0.9704 | 1.0000 (56) | INCONCLUSIVE | 10144.0 | 10024.5 | 1.012 | 1756088 | 1712192 |
| aws-smol-a10a | smol-final-slack1 | smol-final | timer1ms | 10/10 | 0.998 [0.989, 1.010] | 0.6549 | 1.0000 (56) | NO PRACTICAL DIFFERENCE | 745.5 | 745.0 | 1.001 | 28852 | 28851 |
| aws-smol-a10a | smol-final-slack1 | smol-final | wake | 10/10 | 1.006 [0.949, 1.119] | 0.8698 | 1.0000 (56) | INCONCLUSIVE | 9842.0 | 9827.0 | 1.002 | 1613118 | 1626466 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | echo64 | 10/10 | 1.772 [1.757, 1.812] | 0.0000 | 0.0006 (56) | WORSE | 11779.5 | 8894.0 | 1.324 | 207813 | 436065 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | spawn | 10/10 | 6.184 [5.944, 6.339] | 0.0000 | 0.0006 (56) | WORSE | 10567.0 | 10135.5 | 1.043 | 227880 | 1387996 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | timer1ms | 10/10 | 0.009 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER | 30045.5 | 738.5 | 40.684 | 29955 | 28853 |
| aws-smol-a10a | smol-final-spin1000 | smol-base | wake | 10/10 | 8.329 [6.979, 8.755] | 0.0000 | 0.0006 (56) | WORSE | 10609.5 | 10003.5 | 1.061 | 230426 | 1355662 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | echo64 | 10/10 | 1.786 [1.758, 1.819] | 0.0000 | 0.0006 (56) | WORSE | 11779.5 | 8907.0 | 1.322 | 207813 | 443906 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | spawn | 10/10 | 7.414 [5.906, 7.691] | 0.0000 | 0.0006 (56) | WORSE | 10567.0 | 10024.5 | 1.054 | 227880 | 1712192 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | timer1ms | 10/10 | 0.010 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER | 30045.5 | 745.0 | 40.330 | 29955 | 28851 |
| aws-smol-a10a | smol-final-spin1000 | smol-final | wake | 10/10 | 12.932 [12.454, 13.367] | 0.0000 | 0.0006 (56) | WORSE | 10609.5 | 9827.0 | 1.080 | 230426 | 1626466 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | echo64 | 10/10 | 1.766 [1.727, 1.801] | 0.0000 | 0.0006 (56) | WORSE | 11779.5 | 8814.5 | 1.336 | 207813 | 434913 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | spawn | 10/10 | 7.586 [6.327, 7.826] | 0.0000 | 0.0006 (56) | WORSE | 10567.0 | 9988.0 | 1.058 | 227880 | 1754046 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.009 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER | 30045.5 | 755.5 | 39.769 | 29955 | 28833 |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | wake | 10/10 | 12.746 [9.315, 13.310] | 0.0000 | 0.0006 (56) | WORSE | 10609.5 | 9864.5 | 1.076 | 230426 | 1658442 |
| aws-smol-a10a | smol-final-spinforever | smol-base | echo64 | 10/10 | 1.555 [1.537, 1.587] | 0.0000 | 0.0006 (56) | WORSE | 12039.0 | 8894.0 | 1.354 | 237791 | 436065 |
| aws-smol-a10a | smol-final-spinforever | smol-base | spawn | 10/10 | 5.288 [5.077, 5.403] | 0.0000 | 0.0006 (56) | WORSE | 10647.5 | 10135.5 | 1.051 | 270789 | 1387996 |
| aws-smol-a10a | smol-final-spinforever | smol-base | timer1ms | 10/10 | 0.203 [0.197, 0.205] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 738.5 | 40.680 | 29480 | 28853 |
| aws-smol-a10a | smol-final-spinforever | smol-base | wake | 10/10 | 6.933 [5.806, 7.239] | 0.0000 | 0.0006 (56) | WORSE | 10770.0 | 10003.5 | 1.077 | 272090 | 1355662 |
| aws-smol-a10a | smol-final-spinforever | smol-final | echo64 | 10/10 | 1.567 [1.536, 1.595] | 0.0000 | 0.0006 (56) | WORSE | 12039.0 | 8907.0 | 1.352 | 237791 | 443906 |
| aws-smol-a10a | smol-final-spinforever | smol-final | spawn | 10/10 | 6.340 [5.044, 6.549] | 0.0000 | 0.0006 (56) | WORSE | 10647.5 | 10024.5 | 1.062 | 270789 | 1712192 |
| aws-smol-a10a | smol-final-spinforever | smol-final | timer1ms | 10/10 | 0.204 [0.202, 0.206] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 745.0 | 40.325 | 29480 | 28851 |
| aws-smol-a10a | smol-final-spinforever | smol-final | wake | 10/10 | 10.765 [10.356, 11.045] | 0.0000 | 0.0006 (56) | WORSE | 10770.0 | 9827.0 | 1.096 | 272090 | 1626466 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | echo64 | 10/10 | 1.550 [1.511, 1.577] | 0.0000 | 0.0006 (56) | WORSE | 12039.0 | 8814.5 | 1.366 | 237791 | 434913 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | spawn | 10/10 | 6.487 [5.420, 6.679] | 0.0000 | 0.0006 (56) | WORSE | 10647.5 | 9988.0 | 1.066 | 270789 | 1754046 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | timer1ms | 10/10 | 0.204 [0.198, 0.205] | 0.0000 | 0.0006 (56) | BETTER | 30042.0 | 755.5 | 39.764 | 29480 | 28833 |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | wake | 10/10 | 10.610 [7.850, 11.033] | 0.0000 | 0.0006 (56) | WORSE | 10770.0 | 9864.5 | 1.092 | 272090 | 1658442 |

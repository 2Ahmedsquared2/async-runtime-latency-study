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
| aws-tokio-r4 | tokio-workers1 | tokio-base | echo64 | 10/10 | 0.997 [0.955, 1.014] | 0.5920 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8452.5 | 8351.5 | 1.012 | 494404 | 481272 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.956 [0.914, 0.981] | 0.0009 | 0.0104 (12) | NO PRACTICAL DIFFERENCE | 9855.5 | 12642.5 | 0.780 | 1593429 | 1384448 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.000 [0.990, 1.012] | 0.9940 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 626.0 | 631.5 | 0.991 | 13525 | 13445 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | wake | 10/10 | 1.003 [0.859, 1.342] | 0.4651 | 1.0000 (12) | INCONCLUSIVE | 9943.0 | 9707.5 | 1.024 | 1746540 | 1744238 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | echo64 | 10/10 | 1.006 [0.995, 1.031] | 0.2156 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8338.5 | 8351.5 | 0.998 | 472854 | 481272 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | spawn | 10/10 | 0.932 [0.881, 0.965] | 0.0002 | 0.0029 (12) | SIGNIFICANT, BELOW MARGIN | 9868.5 | 12642.5 | 0.781 | 1563874 | 1384448 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | timer1ms | 10/10 | 1.002 [0.991, 1.013] | 0.3796 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 629.5 | 631.5 | 0.997 | 13510 | 13445 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | wake | 10/10 | 1.084 [0.924, 1.456] | 0.1789 | 1.0000 (12) | INCONCLUSIVE | 9711.0 | 9707.5 | 1.000 | 1798169 | 1744238 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | echo64 | 10/10 | 1.006 [0.987, 1.030] | 0.3337 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8454.0 | 8351.5 | 1.012 | 490436 | 481272 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | spawn | 10/10 | 0.943 [0.866, 0.980] | 0.0015 | 0.0155 (12) | SIGNIFICANT, BELOW MARGIN | 9869.0 | 12642.5 | 0.781 | 1621497 | 1384448 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | timer1ms | 10/10 | 1.003 [0.994, 1.015] | 0.3467 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 630.5 | 631.5 | 0.998 | 13476 | 13445 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | wake | 10/10 | 1.012 [0.838, 1.069] | 0.3119 | 1.0000 (12) | INCONCLUSIVE | 9963.5 | 9707.5 | 1.026 | 1686188 | 1744238 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-tokio-r4 | tokio-workers1 | tokio-base | echo64 | 10/10 | 1.027 [0.964, 1.045] | 0.9584 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8371.0 | 8409.0 | 0.995 | 478412 | 508498 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | spawn | 10/10 | 0.884 [0.860, 0.940] | 0.0001 | 0.0008 (12) | BETTER | 9764.0 | 12527.0 | 0.779 | 1528218 | 1359844 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | timer1ms | 10/10 | 0.997 [0.981, 1.007] | 0.3062 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 597.5 | 603.5 | 0.990 | 13226 | 13148 |
| aws-tokio-r4 | tokio-workers1 | tokio-base | wake | 10/10 | 0.961 [0.858, 1.106] | 0.7554 | 1.0000 (12) | INCONCLUSIVE | 9855.0 | 9663.5 | 1.020 | 1705854 | 1745706 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | echo64 | 10/10 | 1.019 [0.963, 1.039] | 0.9768 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8330.5 | 8409.0 | 0.991 | 471302 | 508498 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | spawn | 10/10 | 0.902 [0.875, 0.935] | 0.0000 | 0.0001 (12) | SIGNIFICANT, BELOW MARGIN | 9772.0 | 12527.0 | 0.780 | 1530512 | 1359844 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | timer1ms | 10/10 | 0.999 [0.989, 1.005] | 0.3012 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 601.0 | 603.5 | 0.996 | 13112 | 13148 |
| aws-tokio-r4 | tokio-workers1-gqi127 | tokio-base | wake | 10/10 | 0.959 [0.856, 1.090] | 0.6253 | 1.0000 (12) | INCONCLUSIVE | 9609.0 | 9663.5 | 0.994 | 1727562 | 1745706 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | echo64 | 10/10 | 1.014 [0.976, 1.038] | 0.6115 | 1.0000 (12) | NO PRACTICAL DIFFERENCE | 8461.5 | 8409.0 | 1.006 | 515558 | 508498 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | spawn | 10/10 | 0.883 [0.856, 0.926] | 0.0000 | 0.0001 (12) | BETTER | 9736.0 | 12527.0 | 0.777 | 1524262 | 1359844 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | timer1ms | 10/10 | 0.988 [0.973, 1.003] | 0.0760 | 0.6841 (12) | NO PRACTICAL DIFFERENCE | 571.0 | 603.5 | 0.946 | 13310 | 13148 |
| aws-tokio-r4 | tokio-workers1-keepalive100 | tokio-base | wake | 10/10 | 1.066 [0.893, 1.314] | 0.2301 | 1.0000 (12) | INCONCLUSIVE | 9799.5 | 9663.5 | 1.014 | 1821330 | 1745706 |

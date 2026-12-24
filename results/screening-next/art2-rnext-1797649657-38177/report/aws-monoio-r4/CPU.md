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
| aws-monoio-r4 | monoio-timerfd | monoio-base | echo64 | 10/10 | 1.000 [0.984, 1.020] | 0.5042 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2484888 | 2484202 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | spawn | 10/10 | 0.998 [0.986, 1.007] | 0.1663 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42544777 | 42522605 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | timer1ms | 10/10 | 0.113 [0.103, 0.131] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 29125 | 14724 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | wake | 10/10 | 0.944 [0.780, 1.065] | 0.3165 | 1.0000 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1408487 | 1423456 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | echo64 | 10/10 | 1.004 [0.995, 1.027] | 0.1199 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2471920 | 2484202 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | spawn | 10/10 | 0.998 [0.987, 1.016] | 0.9720 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42488933 | 42522605 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | timer1ms | 10/10 | 0.130 [0.116, 0.137] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28995 | 14724 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | wake | 10/10 | 0.929 [0.742, 1.254] | 0.6235 | 1.0000 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1518746 | 1423456 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | echo64 | 10/10 | 0.999 [0.980, 1.019] | 0.8595 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2488498 | 2484202 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | spawn | 10/10 | 1.007 [0.993, 1.014] | 0.8557 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42277410 | 42522605 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | timer1ms | 10/10 | 0.119 [0.105, 0.135] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 29112 | 14724 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | wake | 10/10 | 0.858 [0.707, 0.990] | 0.0753 | 0.9795 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1491201 | 1423456 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | echo64 | 10/10 | 0.998 [0.980, 1.019] | 0.9521 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2489196 | 2484202 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | spawn | 10/10 | 1.000 [0.991, 1.012] | 0.6487 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42402130 | 42522605 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | timer1ms | 10/10 | 0.119 [0.104, 0.124] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 29097 | 14724 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | wake | 10/10 | 0.875 [0.724, 0.967] | 0.0015 | 0.0231 (20) | BETTER | not recorded | not recorded | - | 1463551 | 1423456 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | echo64 | 10/10 | 1.000 [0.980, 1.020] | 0.6921 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2485300 | 2484202 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | spawn | 10/10 | 1.007 [0.993, 1.014] | 0.6819 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42389218 | 42522605 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | timer1ms | 10/10 | 0.119 [0.104, 0.127] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 29096 | 14724 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | wake | 10/10 | 0.867 [0.720, 0.964] | 0.0152 | 0.2122 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1431934 | 1423456 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-monoio-r4 | monoio-timerfd | monoio-base | echo64 | 10/10 | 1.000 [0.998, 1.002] | 0.8278 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2430530 | 2432897 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | spawn | 10/10 | 0.998 [0.991, 1.009] | 0.9903 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 43069000 | 42986100 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | timer1ms | 10/10 | 0.157 [0.156, 0.161] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28972 | 14693 |
| aws-monoio-r4 | monoio-timerfd | monoio-base | wake | 10/10 | 1.001 [0.822, 1.178] | 0.8300 | 1.0000 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1384523 | 1422470 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | echo64 | 10/10 | 1.002 [0.999, 1.007] | 0.1094 | 0.9844 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2426020 | 2432897 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | spawn | 10/10 | 1.004 [1.002, 1.009] | 0.0006 | 0.0089 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42685991 | 42986100 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | timer1ms | 10/10 | 0.157 [0.156, 0.161] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28971 | 14693 |
| aws-monoio-r4 | monoio-timerfd-pin3 | monoio-base | wake | 10/10 | 0.930 [0.764, 0.987] | 0.0390 | 0.4288 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1390902 | 1422470 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | echo64 | 10/10 | 0.998 [0.997, 1.002] | 0.5377 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2435937 | 2432897 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | spawn | 10/10 | 1.004 [1.000, 1.009] | 0.2022 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42729731 | 42986100 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | timer1ms | 10/10 | 0.157 [0.156, 0.158] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28966 | 14693 |
| aws-monoio-r4 | monoio-timerfd-pin3-coop | monoio-base | wake | 10/10 | 0.930 [0.765, 0.982] | 0.0058 | 0.0814 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1383922 | 1422470 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | echo64 | 10/10 | 1.001 [1.000, 1.004] | 0.2214 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2429532 | 2432897 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | spawn | 10/10 | 1.004 [1.000, 1.009] | 0.0204 | 0.2656 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42733948 | 42986100 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | timer1ms | 10/10 | 0.157 [0.156, 0.158] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28968 | 14693 |
| aws-monoio-r4 | monoio-timerfd-pin3-cq4096 | monoio-base | wake | 10/10 | 0.957 [0.788, 1.143] | 0.3867 | 1.0000 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1384959 | 1422470 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | echo64 | 10/10 | 1.000 [0.998, 1.003] | 0.7350 | 1.0000 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 2436306 | 2432897 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | spawn | 10/10 | 1.004 [1.000, 1.009] | 0.0234 | 0.2805 (20) | NO PRACTICAL DIFFERENCE | not recorded | not recorded | - | 42702247 | 42986100 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | timer1ms | 10/10 | 0.158 [0.156, 0.160] | 0.0000 | 0.0002 (20) | BETTER | not recorded | not recorded | - | 28976 | 14693 |
| aws-monoio-r4 | monoio-timerfd-pin3-entries4096 | monoio-base | wake | 10/10 | 0.923 [0.765, 0.982] | 0.0431 | 0.4315 (20) | INCONCLUSIVE | not recorded | not recorded | - | 1391576 | 1422470 |

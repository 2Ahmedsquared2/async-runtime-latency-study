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
| aws-smol-a10a-timer | smol-aa | smol-base | timer1ms | 10/10 | 0.998 [0.982, 1.004] | 0.4447 | 0.5884 (11) | NO PRACTICAL DIFFERENCE | 691.0 | 684.5 | 1.009 | 29087 | 29094 |
| aws-smol-a10a-timer | smol-final | smol-base | timer1ms | 10/10 | 0.963 [0.948, 0.988] | 0.0024 | 0.0120 (11) | NO PRACTICAL DIFFERENCE | 678.0 | 684.5 | 0.991 | 29108 | 29094 |
| aws-smol-a10a-timer | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.990 [0.979, 1.004] | 0.2942 | 0.5884 (11) | NO PRACTICAL DIFFERENCE | 691.0 | 684.5 | 1.009 | 29086 | 29094 |
| aws-smol-a10a-timer | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.029 [1.004, 1.049] | 0.0324 | 0.0972 (11) | NO PRACTICAL DIFFERENCE | 691.0 | 678.0 | 1.019 | 29086 | 29108 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-base | timer1ms | 10/10 | 0.942 [0.934, 0.964] | 0.0000 | 0.0002 (11) | NO PRACTICAL DIFFERENCE | 566.0 | 684.5 | 0.827 | 29140 | 29094 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final | timer1ms | 10/10 | 0.978 [0.958, 1.005] | 0.0238 | 0.0952 (11) | NO PRACTICAL DIFFERENCE | 566.0 | 678.0 | 0.835 | 29140 | 29108 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final-knobpath | timer1ms | 10/10 | 0.951 [0.937, 0.976] | 0.0002 | 0.0015 (11) | NO PRACTICAL DIFFERENCE | 566.0 | 691.0 | 0.819 | 29140 | 29086 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-base | timer1ms | 10/10 | 0.034 [0.034, 0.034] | 0.0000 | 0.0001 (11) | BETTER | 30041.5 | 684.5 | 43.888 | 29876 | 29094 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final | timer1ms | 10/10 | 0.035 [0.035, 0.036] | 0.0000 | 0.0001 (11) | BETTER | 30041.5 | 678.0 | 44.309 | 29876 | 29108 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.034 [0.034, 0.035] | 0.0000 | 0.0001 (11) | BETTER | 30041.5 | 691.0 | 43.475 | 29876 | 29086 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-timerfd | timer1ms | 10/10 | 0.036 [0.035, 0.037] | 0.0000 | 0.0001 (11) | BETTER | 30041.5 | 566.0 | 53.077 | 29876 | 29140 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a-timer | smol-aa | smol-base | timer1ms | 10/10 | 0.999 [0.988, 1.010] | 0.8685 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 741.5 | 734.0 | 1.010 | 28846 | 28866 |
| aws-smol-a10a-timer | smol-final | smol-base | timer1ms | 10/10 | 0.999 [0.987, 1.007] | 0.7508 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 741.0 | 734.0 | 1.010 | 28862 | 28866 |
| aws-smol-a10a-timer | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.998 [0.988, 1.013] | 0.9283 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 756.0 | 734.0 | 1.030 | 28844 | 28866 |
| aws-smol-a10a-timer | smol-final-knobpath | smol-final | timer1ms | 10/10 | 0.999 [0.995, 1.014] | 0.7822 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 756.0 | 741.0 | 1.020 | 28844 | 28862 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-base | timer1ms | 10/10 | 0.995 [0.982, 1.003] | 0.2300 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 622.0 | 734.0 | 0.847 | 28893 | 28866 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final | timer1ms | 10/10 | 0.997 [0.989, 1.001] | 0.4751 | 1.0000 (11) | NO PRACTICAL DIFFERENCE | 622.0 | 741.0 | 0.839 | 28893 | 28862 |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final-knobpath | timer1ms | 10/10 | 0.997 [0.983, 1.002] | 0.1022 | 0.7155 (11) | NO PRACTICAL DIFFERENCE | 622.0 | 756.0 | 0.823 | 28893 | 28844 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-base | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER | 30042.5 | 734.0 | 40.930 | 29861 | 28866 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER | 30042.5 | 741.0 | 40.543 | 29861 | 28862 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER | 30042.5 | 756.0 | 39.739 | 29861 | 28844 |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-timerfd | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER | 30042.5 | 622.0 | 48.300 | 29861 | 28893 |

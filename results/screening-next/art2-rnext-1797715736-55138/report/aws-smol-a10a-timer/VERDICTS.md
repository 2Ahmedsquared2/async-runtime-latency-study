# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a-timer | smol-aa | smol-base | timer1ms | 10/10 | 0.998 [0.982, 1.004] | 0.4447 | 0.5884 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final | smol-base | timer1ms | 10/10 | 0.963 [0.948, 0.988] | 0.0024 | 0.0120 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.990 [0.979, 1.004] | 0.2942 | 0.5884 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.029 [1.004, 1.049] | 0.0324 | 0.0972 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-base | timer1ms | 10/10 | 0.942 [0.934, 0.964] | 0.0000 | 0.0002 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final | timer1ms | 10/10 | 0.978 [0.958, 1.005] | 0.0238 | 0.0952 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final-knobpath | timer1ms | 10/10 | 0.951 [0.937, 0.976] | 0.0002 | 0.0015 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-base | timer1ms | 10/10 | 0.034 [0.034, 0.034] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final | timer1ms | 10/10 | 0.035 [0.035, 0.036] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.034 [0.034, 0.035] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-timerfd | timer1ms | 10/10 | 0.036 [0.035, 0.037] | 0.0000 | 0.0001 (11) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a-timer | smol-aa | smol-base | timer1ms | 10/10 | 0.999 [0.988, 1.010] | 0.8685 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final | smol-base | timer1ms | 10/10 | 0.999 [0.987, 1.007] | 0.7508 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.998 [0.988, 1.013] | 0.9283 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-knobpath | smol-final | timer1ms | 10/10 | 0.999 [0.995, 1.014] | 0.7822 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-base | timer1ms | 10/10 | 0.995 [0.982, 1.003] | 0.2300 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final | timer1ms | 10/10 | 0.997 [0.989, 1.001] | 0.4751 | 1.0000 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd | smol-final-knobpath | timer1ms | 10/10 | 0.997 [0.983, 1.002] | 0.1022 | 0.7155 (11) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-base | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER |
| aws-smol-a10a-timer | smol-final-timerfd-spin1000 | smol-final-timerfd | timer1ms | 10/10 | 0.030 [0.030, 0.031] | 0.0000 | 0.0001 (11) | BETTER |

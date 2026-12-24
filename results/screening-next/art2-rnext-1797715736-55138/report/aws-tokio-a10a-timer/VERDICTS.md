# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a-timer | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.980, 1.024] | 0.4968 | 0.4968 (8) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a-timer | tokio-final | tokio-base | timer1ms | 10/10 | 1.012 [0.994, 1.028] | 0.0222 | 0.0444 (8) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-base | timer1ms | 10/10 | 0.288 [0.283, 0.292] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-final | timer1ms | 10/10 | 0.285 [0.281, 0.286] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-base | timer1ms | 10/10 | 0.095 [0.093, 0.096] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-final | timer1ms | 10/10 | 0.093 [0.092, 0.095] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a-timer | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.997, 1.012] | 0.1925 | 0.3851 (8) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a-timer | tokio-final | tokio-base | timer1ms | 10/10 | 1.003 [0.994, 1.009] | 0.4626 | 0.4626 (8) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-base | timer1ms | 10/10 | 0.309 [0.309, 0.316] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-final | timer1ms | 10/10 | 0.309 [0.307, 0.315] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-base | timer1ms | 10/10 | 0.106 [0.106, 0.107] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-final | timer1ms | 10/10 | 0.106 [0.105, 0.107] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER |

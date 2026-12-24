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
| aws-tokio-a10a-timer | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.980, 1.024] | 0.4968 | 0.4968 (8) | NO PRACTICAL DIFFERENCE | 599.0 | 566.5 | 1.057 | 13710 | 13728 |
| aws-tokio-a10a-timer | tokio-final | tokio-base | timer1ms | 10/10 | 1.012 [0.994, 1.028] | 0.0222 | 0.0444 (8) | NO PRACTICAL DIFFERENCE | 600.0 | 566.5 | 1.059 | 13628 | 13728 |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-base | timer1ms | 10/10 | 0.288 [0.283, 0.292] | 0.0000 | 0.0001 (8) | BETTER | 801.0 | 566.5 | 1.414 | 24142 | 13728 |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-final | timer1ms | 10/10 | 0.285 [0.281, 0.286] | 0.0000 | 0.0001 (8) | BETTER | 801.0 | 600.0 | 1.335 | 24142 | 13628 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-base | timer1ms | 10/10 | 0.095 [0.093, 0.096] | 0.0000 | 0.0001 (8) | BETTER | 549.0 | 566.5 | 0.969 | 29124 | 13728 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-final | timer1ms | 10/10 | 0.093 [0.092, 0.095] | 0.0000 | 0.0001 (8) | BETTER | 549.0 | 600.0 | 0.915 | 29124 | 13628 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER | 30000.0 | 566.5 | 52.957 | 29882 | 13728 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER | 30000.0 | 600.0 | 50.000 | 29882 | 13628 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a-timer | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.997, 1.012] | 0.1925 | 0.3851 (8) | NO PRACTICAL DIFFERENCE | 628.0 | 620.0 | 1.013 | 13597 | 13598 |
| aws-tokio-a10a-timer | tokio-final | tokio-base | timer1ms | 10/10 | 1.003 [0.994, 1.009] | 0.4626 | 0.4626 (8) | NO PRACTICAL DIFFERENCE | 646.0 | 620.0 | 1.042 | 13472 | 13598 |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-base | timer1ms | 10/10 | 0.309 [0.309, 0.316] | 0.0000 | 0.0001 (8) | BETTER | 849.5 | 620.0 | 1.370 | 23340 | 13598 |
| aws-tokio-a10a-timer | tokio-final-timerfd | tokio-final | timer1ms | 10/10 | 0.309 [0.307, 0.315] | 0.0000 | 0.0001 (8) | BETTER | 849.5 | 646.0 | 1.315 | 23340 | 13472 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-base | timer1ms | 10/10 | 0.106 [0.106, 0.107] | 0.0000 | 0.0001 (8) | BETTER | 585.5 | 620.0 | 0.944 | 28906 | 13598 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven | tokio-final | timer1ms | 10/10 | 0.106 [0.105, 0.107] | 0.0000 | 0.0001 (8) | BETTER | 585.5 | 646.0 | 0.906 | 28906 | 13472 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER | 29999.0 | 620.0 | 48.385 | 29868 | 13598 |
| aws-tokio-a10a-timer | tokio-final-timerfd-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0001 (8) | BETTER | 29999.0 | 646.0 | 46.438 | 29868 | 13472 |

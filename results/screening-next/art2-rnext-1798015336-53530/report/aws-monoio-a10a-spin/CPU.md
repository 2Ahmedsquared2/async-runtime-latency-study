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
| aws-monoio-a10a-spin | monoio-aa | monoio-base | timer1ms | 10/10 | 0.999 [0.996, 1.005] | 0.9291 | 0.9291 (4) | NO PRACTICAL DIFFERENCE | 276.0 | 272.0 | 1.015 | 14633 | 14633 |
| aws-monoio-a10a-spin | monoio-final | monoio-base | timer1ms | 10/10 | 0.157 [0.154, 0.158] | 0.0000 | 0.0000 (4) | BETTER | 537.0 | 272.0 | 1.974 | 28844 | 14633 |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0000 (4) | BETTER | 30000.0 | 272.0 | 110.294 | 29899 | 14633 |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-final | timer1ms | 10/10 | 0.022 [0.022, 0.022] | 0.0000 | 0.0000 (4) | BETTER | 30000.0 | 537.0 | 55.866 | 29899 | 28844 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-monoio-a10a-spin | monoio-aa | monoio-base | timer1ms | 10/10 | 1.000 [0.998, 1.004] | 0.5146 | 0.5146 (4) | NO PRACTICAL DIFFERENCE | 291.5 | 291.0 | 1.002 | 14368 | 14368 |
| aws-monoio-a10a-spin | monoio-final | monoio-base | timer1ms | 10/10 | 0.217 [0.215, 0.222] | 0.0000 | 0.0000 (4) | BETTER | 573.0 | 291.0 | 1.969 | 27918 | 14368 |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0000 (4) | BETTER | 29999.0 | 291.0 | 103.089 | 29893 | 14368 |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-final | timer1ms | 10/10 | 0.016 [0.015, 0.016] | 0.0000 | 0.0000 (4) | BETTER | 29999.0 | 573.0 | 52.354 | 29893 | 27918 |

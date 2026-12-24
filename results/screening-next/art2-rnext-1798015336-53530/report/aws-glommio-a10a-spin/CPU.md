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
| aws-glommio-a10a-spin | glommio-aa | glommio-base | timer1ms | 10/10 | 0.992 [0.974, 1.007] | 0.1092 | 0.1092 (4) | NO PRACTICAL DIFFERENCE | 941.5 | 938.0 | 1.004 | 28350 | 28340 |
| aws-glommio-a10a-spin | glommio-final | glommio-base | timer1ms | 10/10 | 0.993 [0.975, 1.000] | 0.0128 | 0.0256 (4) | NO PRACTICAL DIFFERENCE | 1100.0 | 938.0 | 1.173 | 28385 | 28340 |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-base | timer1ms | 10/10 | 0.021 [0.021, 0.021] | 0.0000 | 0.0000 (4) | BETTER | 29969.5 | 938.0 | 31.950 | 29866 | 28340 |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-final | timer1ms | 10/10 | 0.021 [0.021, 0.022] | 0.0000 | 0.0000 (4) | BETTER | 29969.5 | 1100.0 | 27.245 | 29866 | 28385 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a-spin | glommio-aa | glommio-base | timer1ms | 10/10 | 1.006 [0.980, 1.027] | 0.5099 | 1.0000 (4) | NO PRACTICAL DIFFERENCE | 984.5 | 983.0 | 1.002 | 27527 | 27538 |
| aws-glommio-a10a-spin | glommio-final | glommio-base | timer1ms | 10/10 | 1.014 [0.983, 1.028] | 0.5217 | 1.0000 (4) | NO PRACTICAL DIFFERENCE | 1147.5 | 983.0 | 1.167 | 27555 | 27538 |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-base | timer1ms | 10/10 | 0.016 [0.016, 0.016] | 0.0000 | 0.0000 (4) | BETTER | 29973.5 | 983.0 | 30.492 | 29866 | 27538 |
| aws-glommio-a10a-spin | glommio-final-spin1000 | glommio-final | timer1ms | 10/10 | 0.016 [0.016, 0.016] | 0.0000 | 0.0000 (4) | BETTER | 29973.5 | 1147.5 | 26.121 | 29866 | 27555 |

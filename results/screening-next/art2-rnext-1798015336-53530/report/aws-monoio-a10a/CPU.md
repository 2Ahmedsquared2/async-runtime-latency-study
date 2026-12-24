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
| aws-monoio-a10a | monoio-aa | monoio-base | echo64 | 10/10 | 0.996 [0.992, 0.999] | 0.0200 | 0.3404 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2346162 | 2329287 |
| aws-monoio-a10a | monoio-aa | monoio-base | spawn | 10/10 | 1.012 [0.980, 1.033] | 0.4069 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 40161956 | 40497070 |
| aws-monoio-a10a | monoio-aa | monoio-base | timer1ms | 10/10 | 0.996 [0.993, 1.003] | 0.5423 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 273.5 | 272.5 | 1.004 | 14632 | 14626 |
| aws-monoio-a10a | monoio-aa | monoio-base | wake | 10/10 | 1.146 [0.928, 1.328] | 0.1819 | 1.0000 (24) | INCONCLUSIVE | 9986.0 | 9978.0 | 1.001 | 1402788 | 1373646 |
| aws-monoio-a10a | monoio-final | monoio-base | echo64 | 10/10 | 1.003 [0.995, 1.007] | 0.8172 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2332018 | 2329287 |
| aws-monoio-a10a | monoio-final | monoio-base | spawn | 10/10 | 1.019 [1.006, 1.036] | 0.0002 | 0.0048 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39964394 | 40497070 |
| aws-monoio-a10a | monoio-final | monoio-base | timer1ms | 10/10 | 0.155 [0.153, 0.157] | 0.0000 | 0.0003 (24) | BETTER | 538.0 | 272.5 | 1.974 | 28831 | 14626 |
| aws-monoio-a10a | monoio-final | monoio-base | wake | 10/10 | 0.987 [0.856, 1.024] | 0.3270 | 1.0000 (24) | INCONCLUSIVE | 10028.5 | 9978.0 | 1.005 | 1388666 | 1373646 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | echo64 | 10/10 | 1.000 [0.995, 1.003] | 0.2257 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2338901 | 2329287 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | spawn | 10/10 | 1.025 [1.012, 1.040] | 0.0001 | 0.0011 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39928892 | 40497070 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | timer1ms | 10/10 | 0.156 [0.154, 0.164] | 0.0000 | 0.0003 (24) | BETTER | 541.0 | 272.5 | 1.985 | 28849 | 14626 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | wake | 10/10 | 0.988 [0.860, 1.023] | 0.3946 | 1.0000 (24) | INCONCLUSIVE | 10022.0 | 9978.0 | 1.004 | 1370854 | 1373646 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | echo64 | 10/10 | 0.997 [0.993, 1.004] | 0.2846 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2338901 | 2332018 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | spawn | 10/10 | 1.006 [0.998, 1.012] | 0.0720 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39928892 | 39964394 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | timer1ms | 10/10 | 1.004 [0.988, 1.048] | 0.4021 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 541.0 | 538.0 | 1.006 | 28849 | 28831 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | wake | 10/10 | 1.001 [0.984, 1.029] | 0.7401 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 10022.0 | 10028.5 | 0.999 | 1370854 | 1388666 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | echo64 | 10/10 | 0.996 [0.992, 1.000] | 0.0069 | 0.1233 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2337777 | 2329287 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | spawn | 10/10 | 1.019 [1.006, 1.034] | 0.0003 | 0.0053 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 40132754 | 40497070 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | timer1ms | 10/10 | 0.156 [0.155, 0.162] | 0.0000 | 0.0003 (24) | BETTER | 540.0 | 272.5 | 1.982 | 28848 | 14626 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | wake | 10/10 | 0.969 [0.831, 1.130] | 0.5952 | 1.0000 (24) | INCONCLUSIVE | 10018.5 | 9978.0 | 1.004 | 1422418 | 1373646 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | echo64 | 10/10 | 0.993 [0.990, 1.001] | 0.0285 | 0.4557 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2337777 | 2332018 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | spawn | 10/10 | 1.000 [0.992, 1.004] | 0.8240 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 40132754 | 39964394 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | timer1ms | 10/10 | 1.006 [0.992, 1.046] | 0.3730 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 540.0 | 538.0 | 1.004 | 28848 | 28831 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | wake | 10/10 | 0.981 [0.946, 1.137] | 0.8413 | 1.0000 (24) | INCONCLUSIVE | 10018.5 | 10028.5 | 0.999 | 1422418 | 1388666 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-monoio-a10a | monoio-aa | monoio-base | echo64 | 10/10 | 1.003 [0.998, 1.005] | 0.0645 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2277524 | 2280632 |
| aws-monoio-a10a | monoio-aa | monoio-base | spawn | 10/10 | 1.000 [0.994, 1.006] | 0.8813 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39934271 | 39866882 |
| aws-monoio-a10a | monoio-aa | monoio-base | timer1ms | 10/10 | 0.998 [0.994, 1.005] | 0.5623 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 285.5 | 282.5 | 1.011 | 14365 | 14364 |
| aws-monoio-a10a | monoio-aa | monoio-base | wake | 10/10 | 0.866 [0.768, 1.064] | 0.1781 | 1.0000 (24) | INCONCLUSIVE | 9932.0 | 9987.5 | 0.994 | 1358914 | 1393486 |
| aws-monoio-a10a | monoio-final | monoio-base | echo64 | 10/10 | 1.006 [1.002, 1.009] | 0.0006 | 0.0115 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2266956 | 2280632 |
| aws-monoio-a10a | monoio-final | monoio-base | spawn | 10/10 | 0.996 [0.992, 1.002] | 0.5800 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39950591 | 39866882 |
| aws-monoio-a10a | monoio-final | monoio-base | timer1ms | 10/10 | 0.215 [0.212, 0.217] | 0.0000 | 0.0003 (24) | BETTER | 569.0 | 282.5 | 2.014 | 27938 | 14364 |
| aws-monoio-a10a | monoio-final | monoio-base | wake | 10/10 | 0.840 [0.753, 1.104] | 0.1408 | 1.0000 (24) | INCONCLUSIVE | 10049.0 | 9987.5 | 1.006 | 1375148 | 1393486 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | echo64 | 10/10 | 1.003 [0.998, 1.006] | 0.2568 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2273886 | 2280632 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | spawn | 10/10 | 1.013 [1.004, 1.019] | 0.0001 | 0.0011 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39732738 | 39866882 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | timer1ms | 10/10 | 0.216 [0.212, 0.222] | 0.0000 | 0.0003 (24) | BETTER | 571.0 | 282.5 | 2.021 | 27928 | 14364 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-base | wake | 10/10 | 0.846 [0.758, 0.971] | 0.0189 | 0.3219 (24) | INCONCLUSIVE | 9992.5 | 9987.5 | 1.001 | 1344860 | 1393486 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | echo64 | 10/10 | 0.997 [0.993, 1.000] | 0.0167 | 0.3009 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2273886 | 2266956 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | spawn | 10/10 | 1.017 [1.008, 1.021] | 0.0000 | 0.0003 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 39732738 | 39950591 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | timer1ms | 10/10 | 1.005 [0.984, 1.032] | 0.3930 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 571.0 | 569.0 | 1.004 | 27928 | 27938 |
| aws-monoio-a10a | monoio-final-mimalloc | monoio-final | wake | 10/10 | 1.007 [0.774, 1.054] | 0.5539 | 1.0000 (24) | INCONCLUSIVE | 9992.5 | 10049.0 | 0.994 | 1344860 | 1375148 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | echo64 | 10/10 | 1.003 [0.998, 1.008] | 0.1097 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2271960 | 2280632 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | spawn | 10/10 | 1.000 [0.992, 1.004] | 0.8522 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 40021648 | 39866882 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | timer1ms | 10/10 | 0.215 [0.213, 0.220] | 0.0000 | 0.0003 (24) | BETTER | 569.0 | 282.5 | 2.014 | 27922 | 14364 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-base | wake | 10/10 | 0.804 [0.726, 1.067] | 0.0699 | 1.0000 (24) | INCONCLUSIVE | 9972.5 | 9987.5 | 0.998 | 1404212 | 1393486 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | echo64 | 10/10 | 0.997 [0.993, 1.001] | 0.0901 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 2271960 | 2266956 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | spawn | 10/10 | 1.004 [0.996, 1.004] | 0.5926 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 9999.0 | 9999.0 | 1.000 | 40021648 | 39950591 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | timer1ms | 10/10 | 0.999 [0.989, 1.023] | 0.4873 | 1.0000 (24) | NO PRACTICAL DIFFERENCE | 569.0 | 569.0 | 1.000 | 27922 | 27938 |
| aws-monoio-a10a | monoio-final-slack1 | monoio-final | wake | 10/10 | 0.957 [0.735, 1.247] | 0.6402 | 1.0000 (24) | INCONCLUSIVE | 9972.5 | 10049.0 | 0.992 | 1404212 | 1375148 |

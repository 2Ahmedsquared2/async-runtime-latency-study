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
| aws-tokio-a10a | tokio-aa | tokio-base | echo64 | 10/10 | 0.960 [0.939, 1.034] | 0.3990 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8597.0 | 8479.5 | 1.014 | 546494 | 515965 |
| aws-tokio-a10a | tokio-aa | tokio-base | spawn | 10/10 | 1.006 [0.977, 1.031] | 0.8038 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 12576.5 | 12451.5 | 1.010 | 1435456 | 1420210 |
| aws-tokio-a10a | tokio-aa | tokio-base | timer1ms | 10/10 | 0.994 [0.971, 1.019] | 0.6609 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 578.5 | 584.5 | 0.990 | 13769 | 13788 |
| aws-tokio-a10a | tokio-aa | tokio-base | wake | 10/10 | 1.003 [0.905, 1.138] | 0.9059 | 1.0000 (80) | INCONCLUSIVE | 9744.5 | 9734.0 | 1.001 | 1842624 | 1816611 |
| aws-tokio-a10a | tokio-final | tokio-base | echo64 | 10/10 | 0.986 [0.965, 1.031] | 0.8087 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8580.5 | 8479.5 | 1.012 | 520536 | 515965 |
| aws-tokio-a10a | tokio-final | tokio-base | spawn | 10/10 | 0.904 [0.882, 0.944] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN | 9735.0 | 12451.5 | 0.782 | 1546380 | 1420210 |
| aws-tokio-a10a | tokio-final | tokio-base | timer1ms | 10/10 | 1.001 [0.993, 1.027] | 0.1829 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 603.5 | 584.5 | 1.033 | 13660 | 13788 |
| aws-tokio-a10a | tokio-final | tokio-base | wake | 10/10 | 0.988 [0.924, 1.061] | 0.8183 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 9842.5 | 9734.0 | 1.011 | 1713464 | 1816611 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | echo64 | 10/10 | 0.148 [0.146, 0.154] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2471195 | 515965 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | spawn | 10/10 | 0.060 [0.058, 0.061] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 20343333 | 1420210 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER | 293.0 | 584.5 | 0.501 | 14401 | 13788 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | wake | 10/10 | 1.112 [1.037, 1.209] | 0.0047 | 0.0944 (80) | INCONCLUSIVE | 9784.5 | 9734.0 | 1.005 | 1682634 | 1816611 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | echo64 | 10/10 | 0.150 [0.147, 0.152] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2471195 | 520536 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | spawn | 10/10 | 0.066 [0.064, 0.067] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 20343333 | 1546380 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | timer1ms | 10/10 | 0.790 [0.785, 0.798] | 0.0000 | 0.0009 (80) | BETTER | 293.0 | 603.5 | 0.486 | 14401 | 13660 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | wake | 10/10 | 1.126 [1.071, 1.197] | 0.0009 | 0.0202 (80) | WORSE | 9784.5 | 9842.5 | 0.994 | 1682634 | 1713464 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | echo64 | 10/10 | 0.169 [0.166, 0.176] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2161044 | 515965 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.042] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 29829132 | 1420210 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER | 322.5 | 584.5 | 0.552 | 14388 | 13788 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | wake | 10/10 | 1.389 [1.290, 1.479] | 0.0000 | 0.0009 (80) | WORSE | 9864.0 | 9734.0 | 1.013 | 1458655 | 1816611 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.174] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2161044 | 520536 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | spawn | 10/10 | 0.046 [0.044, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 29829132 | 1546380 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | timer1ms | 10/10 | 0.790 [0.785, 0.798] | 0.0000 | 0.0009 (80) | BETTER | 322.5 | 603.5 | 0.534 | 14388 | 13660 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | wake | 10/10 | 1.407 [1.337, 1.439] | 0.0000 | 0.0009 (80) | WORSE | 9864.0 | 9842.5 | 1.002 | 1458655 | 1713464 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | echo64 | 10/10 | 0.168 [0.166, 0.175] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2168438 | 515965 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | spawn | 10/10 | 0.040 [0.039, 0.041] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 29523329 | 1420210 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | timer1ms | 10/10 | 0.792 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER | 322.0 | 584.5 | 0.551 | 14390 | 13788 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | wake | 10/10 | 1.352 [1.258, 1.446] | 0.0000 | 0.0009 (80) | WORSE | 9891.0 | 9734.0 | 1.016 | 1446461 | 1816611 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.173] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2168438 | 520536 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | spawn | 10/10 | 0.045 [0.043, 0.045] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 29523329 | 1546380 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | timer1ms | 10/10 | 0.791 [0.786, 0.798] | 0.0000 | 0.0009 (80) | BETTER | 322.0 | 603.5 | 0.534 | 14390 | 13660 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | wake | 10/10 | 1.369 [1.312, 1.420] | 0.0000 | 0.0009 (80) | WORSE | 9891.0 | 9842.5 | 1.005 | 1446461 | 1713464 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | echo64 | 10/10 | 0.169 [0.166, 0.176] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2163152 | 515965 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | spawn | 10/10 | 0.040 [0.039, 0.041] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 29445589 | 1420210 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | timer1ms | 10/10 | 0.791 [0.787, 0.811] | 0.0000 | 0.0009 (80) | BETTER | 324.5 | 584.5 | 0.555 | 14387 | 13788 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | wake | 10/10 | 1.359 [1.265, 1.459] | 0.0000 | 0.0009 (80) | WORSE | 9943.0 | 9734.0 | 1.021 | 1534892 | 1816611 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.174] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2163152 | 520536 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | spawn | 10/10 | 0.045 [0.043, 0.045] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 29445589 | 1546380 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | timer1ms | 10/10 | 0.790 [0.784, 0.797] | 0.0000 | 0.0009 (80) | BETTER | 324.5 | 603.5 | 0.538 | 14387 | 13660 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | wake | 10/10 | 1.376 [1.316, 1.428] | 0.0000 | 0.0009 (80) | WORSE | 9943.0 | 9842.5 | 1.010 | 1534892 | 1713464 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | echo64 | 10/10 | 0.168 [0.166, 0.175] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2173858 | 515965 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.042] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 29873448 | 1420210 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER | 321.5 | 584.5 | 0.550 | 14387 | 13788 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | wake | 10/10 | 1.352 [1.256, 1.449] | 0.0000 | 0.0009 (80) | WORSE | 9840.0 | 9734.0 | 1.011 | 1454430 | 1816611 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.173] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2173858 | 520536 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | spawn | 10/10 | 0.046 [0.044, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 29873448 | 1546380 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | timer1ms | 10/10 | 0.790 [0.786, 0.799] | 0.0000 | 0.0009 (80) | BETTER | 321.5 | 603.5 | 0.533 | 14387 | 13660 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | wake | 10/10 | 1.369 [1.311, 1.422] | 0.0000 | 0.0009 (80) | WORSE | 9840.0 | 9842.5 | 1.000 | 1454430 | 1713464 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | echo64 | 10/10 | 0.193 [0.190, 0.201] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2034892 | 515965 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 25828036 | 1420210 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.785 [0.782, 0.805] | 0.0000 | 0.0009 (80) | BETTER | 14657.5 | 584.5 | 25.077 | 14450 | 13788 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | wake | 10/10 | 0.420 [0.391, 0.453] | 0.0000 | 0.0009 (80) | BETTER | 15240.0 | 9734.0 | 1.566 | 2466460 | 1816611 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | echo64 | 10/10 | 0.195 [0.192, 0.199] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2034892 | 520536 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | spawn | 10/10 | 0.047 [0.045, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 25828036 | 1546380 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.784 [0.779, 0.792] | 0.0000 | 0.0009 (80) | BETTER | 14657.5 | 603.5 | 24.287 | 14450 | 13660 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | wake | 10/10 | 0.425 [0.406, 0.446] | 0.0000 | 0.0009 (80) | BETTER | 15240.0 | 9842.5 | 1.548 | 2466460 | 1713464 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | echo64 | 10/10 | 0.189 [0.186, 0.197] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8479.5 | 1.179 | 2064483 | 515965 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12451.5 | 0.803 | 25845294 | 1420210 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | timer1ms | 10/10 | 0.660 [0.657, 0.676] | 0.0000 | 0.0009 (80) | BETTER | 30001.0 | 584.5 | 51.328 | 15001 | 13788 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | wake | 10/10 | 0.424 [0.383, 0.452] | 0.0000 | 0.0009 (80) | BETTER | 15364.5 | 9734.0 | 1.578 | 2410456 | 1816611 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | echo64 | 10/10 | 0.192 [0.189, 0.195] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8580.5 | 1.165 | 2064483 | 520536 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | spawn | 10/10 | 0.047 [0.045, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9735.0 | 1.027 | 25845294 | 1546380 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | timer1ms | 10/10 | 0.659 [0.655, 0.665] | 0.0000 | 0.0009 (80) | BETTER | 30001.0 | 603.5 | 49.712 | 15001 | 13660 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | wake | 10/10 | 0.429 [0.397, 0.448] | 0.0000 | 0.0009 (80) | BETTER | 15364.5 | 9842.5 | 1.561 | 2410456 | 1713464 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | echo64 | 10/10 | 1.001 [0.980, 1.049] | 0.2274 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8513.0 | 8479.5 | 1.004 | 476182 | 515965 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | spawn | 10/10 | 0.907 [0.847, 0.950] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN | 9698.0 | 12451.5 | 0.779 | 1620611 | 1420210 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | timer1ms | 10/10 | 1.004 [0.996, 1.029] | 0.0766 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 604.5 | 584.5 | 1.034 | 13714 | 13788 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | wake | 10/10 | 0.952 [0.888, 1.019] | 0.8584 | 1.0000 (80) | INCONCLUSIVE | 9943.5 | 9734.0 | 1.022 | 1756255 | 1816611 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | echo64 | 10/10 | 1.016 [0.993, 1.041] | 0.0564 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8513.0 | 8580.5 | 0.992 | 476182 | 520536 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | spawn | 10/10 | 1.004 [0.932, 1.045] | 0.3108 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 9698.0 | 9735.0 | 0.996 | 1620611 | 1546380 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | timer1ms | 10/10 | 1.002 [0.992, 1.014] | 0.4790 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 604.5 | 603.5 | 1.002 | 13714 | 13660 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | wake | 10/10 | 0.964 [0.927, 1.004] | 0.9647 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 9943.5 | 9842.5 | 1.010 | 1756255 | 1713464 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | echo64 | 10/10 | 0.990 [0.973, 1.042] | 0.9002 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8522.5 | 8479.5 | 1.005 | 491530 | 515965 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | spawn | 10/10 | 0.913 [0.875, 0.951] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN | 9741.5 | 12451.5 | 0.782 | 1627491 | 1420210 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | timer1ms | 10/10 | 0.958 [0.947, 0.983] | 0.0009 | 0.0202 (80) | NO PRACTICAL DIFFERENCE | 621.5 | 584.5 | 1.063 | 14014 | 13788 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | wake | 10/10 | 0.983 [0.910, 1.167] | 0.4983 | 1.0000 (80) | INCONCLUSIVE | 9779.0 | 9734.0 | 1.005 | 1711402 | 1816611 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | echo64 | 10/10 | 1.005 [0.985, 1.033] | 0.9824 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8522.5 | 8580.5 | 0.993 | 491530 | 520536 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | spawn | 10/10 | 1.010 [0.958, 1.052] | 0.8373 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 9741.5 | 9735.0 | 1.001 | 1627491 | 1546380 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | timer1ms | 10/10 | 0.957 [0.945, 0.972] | 0.0000 | 0.0009 (80) | NO PRACTICAL DIFFERENCE | 621.5 | 603.5 | 1.030 | 14014 | 13660 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | wake | 10/10 | 0.996 [0.943, 1.197] | 0.3993 | 1.0000 (80) | INCONCLUSIVE | 9779.0 | 9842.5 | 0.994 | 1711402 | 1713464 |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | cpu ms knob | cpu ms base | CPU ratio | ops knob | ops base |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a | tokio-aa | tokio-base | echo64 | 10/10 | 0.992 [0.931, 1.024] | 0.3423 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8370.0 | 8327.5 | 1.005 | 493392 | 467296 |
| aws-tokio-a10a | tokio-aa | tokio-base | spawn | 10/10 | 0.993 [0.960, 1.045] | 0.8213 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 12659.0 | 12712.5 | 0.996 | 1344408 | 1332101 |
| aws-tokio-a10a | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.978, 1.017] | 0.8868 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 618.5 | 614.5 | 1.007 | 13647 | 13744 |
| aws-tokio-a10a | tokio-aa | tokio-base | wake | 10/10 | 1.079 [0.912, 1.245] | 0.2614 | 1.0000 (80) | INCONCLUSIVE | 9731.0 | 9886.5 | 0.984 | 1798220 | 1638138 |
| aws-tokio-a10a | tokio-final | tokio-base | echo64 | 10/10 | 1.004 [0.973, 1.037] | 0.8939 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8421.5 | 8327.5 | 1.011 | 484052 | 467296 |
| aws-tokio-a10a | tokio-final | tokio-base | spawn | 10/10 | 1.028 [0.909, 1.061] | 0.4849 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 9855.0 | 12712.5 | 0.775 | 1522351 | 1332101 |
| aws-tokio-a10a | tokio-final | tokio-base | timer1ms | 10/10 | 1.004 [0.994, 1.020] | 0.1722 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 644.5 | 614.5 | 1.049 | 13581 | 13744 |
| aws-tokio-a10a | tokio-final | tokio-base | wake | 10/10 | 1.127 [0.969, 1.569] | 0.0557 | 1.0000 (80) | INCONCLUSIVE | 9879.0 | 9886.5 | 0.999 | 1733128 | 1638138 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | echo64 | 10/10 | 0.155 [0.153, 0.160] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 2198208 | 467296 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | spawn | 10/10 | 0.059 [0.059, 0.061] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 18142750 | 1332101 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | timer1ms | 10/10 | 0.785 [0.776, 0.797] | 0.0000 | 0.0009 (80) | BETTER | 322.5 | 614.5 | 0.525 | 14319 | 13744 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | wake | 10/10 | 1.272 [1.106, 1.398] | 0.0006 | 0.0160 (80) | WORSE | 9902.5 | 9886.5 | 1.002 | 1559778 | 1638138 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | echo64 | 10/10 | 0.154 [0.153, 0.160] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 2198208 | 484052 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | spawn | 10/10 | 0.058 [0.057, 0.065] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 18142750 | 1522351 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | timer1ms | 10/10 | 0.782 [0.776, 0.785] | 0.0000 | 0.0009 (80) | BETTER | 322.5 | 644.5 | 0.500 | 14319 | 13581 |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | wake | 10/10 | 1.129 [0.812, 1.287] | 0.3601 | 1.0000 (80) | INCONCLUSIVE | 9902.5 | 9879.0 | 1.002 | 1559778 | 1733128 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | echo64 | 10/10 | 0.181 [0.178, 0.187] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1907484 | 467296 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 26655721 | 1332101 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | timer1ms | 10/10 | 0.785 [0.777, 0.798] | 0.0000 | 0.0009 (80) | BETTER | 354.5 | 614.5 | 0.577 | 14312 | 13744 |
| aws-tokio-a10a | tokio-final-driven | tokio-base | wake | 10/10 | 1.469 [1.304, 1.562] | 0.0000 | 0.0009 (80) | WORSE | 10042.5 | 9886.5 | 1.016 | 1417796 | 1638138 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | echo64 | 10/10 | 0.181 [0.178, 0.186] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1907484 | 484052 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | spawn | 10/10 | 0.041 [0.040, 0.046] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 26655721 | 1522351 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | timer1ms | 10/10 | 0.782 [0.777, 0.785] | 0.0000 | 0.0009 (80) | BETTER | 354.5 | 644.5 | 0.550 | 14312 | 13581 |
| aws-tokio-a10a | tokio-final-driven | tokio-final | wake | 10/10 | 1.304 [0.938, 1.479] | 0.0078 | 0.2176 (80) | INCONCLUSIVE | 10042.5 | 9879.0 | 1.017 | 1417796 | 1733128 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | echo64 | 10/10 | 0.182 [0.180, 0.188] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1908148 | 467296 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | spawn | 10/10 | 0.040 [0.040, 0.041] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 26340148 | 1332101 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.800] | 0.0000 | 0.0009 (80) | BETTER | 358.5 | 614.5 | 0.583 | 14313 | 13744 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | wake | 10/10 | 1.439 [1.288, 1.536] | 0.0000 | 0.0009 (80) | WORSE | 9991.0 | 9886.5 | 1.011 | 1386242 | 1638138 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | echo64 | 10/10 | 0.181 [0.180, 0.188] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1908148 | 484052 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | spawn | 10/10 | 0.039 [0.039, 0.044] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 26340148 | 1522351 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.789] | 0.0000 | 0.0009 (80) | BETTER | 358.5 | 644.5 | 0.556 | 14313 | 13581 |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | wake | 10/10 | 1.278 [0.925, 1.438] | 0.0094 | 0.2549 (80) | INCONCLUSIVE | 9991.0 | 9879.0 | 1.011 | 1386242 | 1733128 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | echo64 | 10/10 | 0.180 [0.177, 0.187] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1906754 | 467296 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | spawn | 10/10 | 0.041 [0.040, 0.042] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 26299410 | 1332101 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.801] | 0.0000 | 0.0009 (80) | BETTER | 357.5 | 614.5 | 0.582 | 14307 | 13744 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | wake | 10/10 | 1.458 [1.294, 1.519] | 0.0000 | 0.0009 (80) | WORSE | 10012.5 | 9886.5 | 1.013 | 1393283 | 1638138 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | echo64 | 10/10 | 0.180 [0.178, 0.186] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1906754 | 484052 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | spawn | 10/10 | 0.039 [0.039, 0.044] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 26299410 | 1522351 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.788] | 0.0000 | 0.0009 (80) | BETTER | 357.5 | 644.5 | 0.555 | 14307 | 13581 |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | wake | 10/10 | 1.294 [0.931, 1.438] | 0.0118 | 0.3071 (80) | INCONCLUSIVE | 10012.5 | 9879.0 | 1.014 | 1393283 | 1733128 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | echo64 | 10/10 | 0.179 [0.176, 0.185] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1919078 | 467296 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 26679262 | 1332101 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.801] | 0.0000 | 0.0009 (80) | BETTER | 357.5 | 614.5 | 0.582 | 14312 | 13744 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | wake | 10/10 | 1.429 [1.268, 1.507] | 0.0000 | 0.0009 (80) | WORSE | 10048.5 | 9886.5 | 1.016 | 1441562 | 1638138 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | echo64 | 10/10 | 0.178 [0.177, 0.185] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1919078 | 484052 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | spawn | 10/10 | 0.041 [0.040, 0.046] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 26679262 | 1522351 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.789] | 0.0000 | 0.0009 (80) | BETTER | 357.5 | 644.5 | 0.555 | 14312 | 13581 |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | wake | 10/10 | 1.268 [0.914, 1.414] | 0.0149 | 0.3729 (80) | INCONCLUSIVE | 10048.5 | 9879.0 | 1.017 | 1441562 | 1733128 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | echo64 | 10/10 | 0.203 [0.200, 0.210] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1798883 | 467296 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | spawn | 10/10 | 0.043 [0.042, 0.044] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 23056103 | 1332101 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.782 [0.774, 0.794] | 0.0000 | 0.0009 (80) | BETTER | 14612.5 | 614.5 | 23.779 | 14380 | 13744 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | wake | 10/10 | 0.464 [0.411, 0.504] | 0.0000 | 0.0009 (80) | BETTER | 15373.5 | 9886.5 | 1.555 | 2374999 | 1638138 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | echo64 | 10/10 | 0.203 [0.201, 0.211] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1798883 | 484052 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | spawn | 10/10 | 0.042 [0.041, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 23056103 | 1522351 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.779 [0.774, 0.783] | 0.0000 | 0.0009 (80) | BETTER | 14612.5 | 644.5 | 22.673 | 14380 | 13581 |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | wake | 10/10 | 0.412 [0.297, 0.475] | 0.0000 | 0.0009 (80) | BETTER | 15373.5 | 9879.0 | 1.556 | 2374999 | 1733128 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | echo64 | 10/10 | 0.200 [0.198, 0.206] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8327.5 | 1.201 | 1821274 | 467296 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | spawn | 10/10 | 0.043 [0.042, 0.044] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 12712.5 | 0.787 | 23073064 | 1332101 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | timer1ms | 10/10 | 0.640 [0.634, 0.651] | 0.0000 | 0.0009 (80) | BETTER | 30001.0 | 614.5 | 48.822 | 15001 | 13744 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | wake | 10/10 | 0.445 [0.389, 0.471] | 0.0000 | 0.0009 (80) | BETTER | 15410.5 | 9886.5 | 1.559 | 2353878 | 1638138 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | echo64 | 10/10 | 0.199 [0.198, 0.207] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 8421.5 | 1.187 | 1821274 | 484052 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | spawn | 10/10 | 0.042 [0.041, 0.047] | 0.0000 | 0.0009 (80) | BETTER | 9999.0 | 9855.0 | 1.015 | 23073064 | 1522351 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | timer1ms | 10/10 | 0.638 [0.634, 0.640] | 0.0000 | 0.0009 (80) | BETTER | 30001.0 | 644.5 | 46.549 | 15001 | 13581 |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | wake | 10/10 | 0.395 [0.285, 0.445] | 0.0000 | 0.0009 (80) | BETTER | 15410.5 | 9879.0 | 1.560 | 2353878 | 1733128 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | echo64 | 10/10 | 0.994 [0.969, 1.029] | 0.7563 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8440.0 | 8327.5 | 1.014 | 474814 | 467296 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | spawn | 10/10 | 0.910 [0.868, 1.029] | 0.0258 | 0.5928 (80) | INCONCLUSIVE | 9760.5 | 12712.5 | 0.768 | 1478612 | 1332101 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | timer1ms | 10/10 | 1.004 [0.994, 1.020] | 0.3453 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 648.5 | 614.5 | 1.055 | 13517 | 13744 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | wake | 10/10 | 1.038 [0.914, 1.236] | 0.3299 | 1.0000 (80) | INCONCLUSIVE | 9920.0 | 9886.5 | 1.003 | 1693450 | 1638138 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | echo64 | 10/10 | 0.989 [0.970, 1.024] | 0.6665 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8440.0 | 8421.5 | 1.002 | 474814 | 484052 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | spawn | 10/10 | 0.885 [0.844, 1.047] | 0.1538 | 1.0000 (80) | INCONCLUSIVE | 9760.5 | 9855.0 | 0.990 | 1478612 | 1522351 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | timer1ms | 10/10 | 1.000 [0.994, 1.004] | 0.5761 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 648.5 | 644.5 | 1.006 | 13517 | 13581 |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | wake | 10/10 | 0.922 [0.661, 1.077] | 0.3835 | 1.0000 (80) | INCONCLUSIVE | 9920.0 | 9879.0 | 1.004 | 1693450 | 1733128 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | echo64 | 10/10 | 0.991 [0.968, 1.028] | 0.8177 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8499.0 | 8327.5 | 1.021 | 502395 | 467296 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | spawn | 10/10 | 0.905 [0.886, 1.020] | 0.0244 | 0.5853 (80) | INCONCLUSIVE | 9881.0 | 12712.5 | 0.777 | 1472030 | 1332101 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | timer1ms | 10/10 | 0.977 [0.968, 0.994] | 0.0732 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 679.5 | 614.5 | 1.106 | 13756 | 13744 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | wake | 10/10 | 1.005 [0.898, 1.119] | 0.8988 | 1.0000 (80) | INCONCLUSIVE | 9944.5 | 9886.5 | 1.006 | 1633469 | 1638138 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | echo64 | 10/10 | 0.986 [0.969, 1.025] | 0.9052 | 1.0000 (80) | NO PRACTICAL DIFFERENCE | 8499.0 | 8421.5 | 1.009 | 502395 | 484052 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | spawn | 10/10 | 0.880 [0.862, 1.029] | 0.1634 | 1.0000 (80) | INCONCLUSIVE | 9881.0 | 9855.0 | 1.003 | 1472030 | 1522351 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | timer1ms | 10/10 | 0.974 [0.968, 0.980] | 0.0000 | 0.0009 (80) | NO PRACTICAL DIFFERENCE | 679.5 | 644.5 | 1.054 | 13756 | 13581 |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | wake | 10/10 | 0.892 [0.640, 1.037] | 0.0608 | 1.0000 (80) | INCONCLUSIVE | 9944.5 | 9879.0 | 1.007 | 1633469 | 1733128 |

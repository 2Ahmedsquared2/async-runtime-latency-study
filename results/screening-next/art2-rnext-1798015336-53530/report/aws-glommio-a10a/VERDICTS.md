# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a | glommio-aa | glommio-base | echo64 | 10/10 | 0.996 [0.988, 1.003] | 0.2132 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [0.989, 1.011] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | timer1ms | 10/10 | 0.982 [0.973, 0.995] | 0.0024 | 0.0636 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | wake | 10/10 | 1.000 [0.959, 1.032] | 0.7781 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | echo64 | 10/10 | 0.998 [0.988, 1.011] | 0.9885 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0698 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | timer1ms | 10/10 | 0.980 [0.973, 0.988] | 0.0008 | 0.0230 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | wake | 10/10 | 0.567 [0.551, 0.577] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | echo64 | 10/10 | 1.005 [0.996, 1.014] | 0.1281 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | spawn | 10/10 | 1.080 [1.067, 1.102] | 0.0000 | 0.0004 (40) | SIGNIFICANT, BELOW MARGIN |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | timer1ms | 10/10 | 0.994 [0.981, 1.014] | 0.6741 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | wake | 10/10 | 0.586 [0.569, 0.596] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | echo64 | 10/10 | 1.007 [0.993, 1.017] | 0.2736 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | spawn | 10/10 | 1.067 [1.067, 1.095] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | timer1ms | 10/10 | 1.014 [1.004, 1.033] | 0.0277 | 0.6364 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | wake | 10/10 | 1.033 [1.016, 1.048] | 0.0003 | 0.0081 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | echo64 | 10/10 | 0.999 [0.990, 1.003] | 0.3879 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.0698 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | timer1ms | 10/10 | 0.983 [0.974, 0.988] | 0.0005 | 0.0157 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | wake | 10/10 | 0.543 [0.527, 0.557] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | echo64 | 10/10 | 1.001 [0.986, 1.008] | 0.5650 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | spawn | 10/10 | 1.000 [0.994, 1.006] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | timer1ms | 10/10 | 1.002 [0.997, 1.006] | 0.6812 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | wake | 10/10 | 0.957 [0.939, 0.982] | 0.0002 | 0.0054 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | echo64 | 10/10 | 0.994 [0.986, 1.000] | 0.0511 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | spawn | 10/10 | 1.006 [0.994, 1.011] | 0.6499 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | timer1ms | 10/10 | 0.019 [0.019, 0.020] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | wake | 10/10 | 0.555 [0.539, 0.565] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | echo64 | 10/10 | 0.996 [0.982, 1.004] | 0.2093 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | spawn | 10/10 | 0.994 [0.989, 1.000] | 0.3498 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | timer1ms | 10/10 | 0.020 [0.020, 0.020] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | wake | 10/10 | 0.977 [0.965, 0.994] | 0.0203 | 0.4863 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | echo64 | 10/10 | 0.995 [0.986, 1.002] | 0.2286 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.011] | 0.1789 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | timer1ms | 10/10 | 0.980 [0.971, 0.986] | 0.0077 | 0.1919 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | wake | 10/10 | 0.541 [0.526, 0.556] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | echo64 | 10/10 | 0.997 [0.983, 1.006] | 0.3962 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | spawn | 10/10 | 1.000 [0.989, 1.006] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | timer1ms | 10/10 | 0.999 [0.994, 1.004] | 0.9785 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | wake | 10/10 | 0.953 [0.936, 0.980] | 0.0020 | 0.0538 (40) | NO PRACTICAL DIFFERENCE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-glommio-a10a | glommio-aa | glommio-base | echo64 | 10/10 | 0.999 [0.992, 1.007] | 0.7183 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.011] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | timer1ms | 10/10 | 0.980 [0.964, 1.006] | 0.1516 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-aa | glommio-base | wake | 10/10 | 0.976 [0.960, 1.007] | 0.2031 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | echo64 | 10/10 | 0.997 [0.991, 1.003] | 0.2968 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | timer1ms | 10/10 | 0.989 [0.973, 0.997] | 0.0142 | 0.3695 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final | glommio-base | wake | 10/10 | 0.554 [0.542, 0.568] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | echo64 | 10/10 | 1.009 [1.004, 1.018] | 0.0009 | 0.0251 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | spawn | 10/10 | 1.102 [1.102, 1.114] | 0.0000 | 0.0004 (40) | WORSE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | timer1ms | 10/10 | 0.993 [0.971, 1.000] | 0.0383 | 0.9189 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-base | wake | 10/10 | 0.583 [0.576, 0.596] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | echo64 | 10/10 | 1.012 [1.007, 1.020] | 0.0002 | 0.0045 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | spawn | 10/10 | 1.102 [1.102, 1.114] | 0.0000 | 0.0004 (40) | WORSE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | timer1ms | 10/10 | 1.004 [0.984, 1.017] | 0.6040 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-mimalloc | glommio-final | wake | 10/10 | 1.053 [1.031, 1.077] | 0.0000 | 0.0010 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | echo64 | 10/10 | 0.993 [0.988, 1.000] | 0.0916 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | timer1ms | 10/10 | 0.989 [0.973, 0.997] | 0.0277 | 0.6925 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-base | wake | 10/10 | 0.542 [0.523, 0.552] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | echo64 | 10/10 | 0.996 [0.991, 1.002] | 0.4190 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | timer1ms | 10/10 | 1.000 [0.986, 1.014] | 0.7742 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-slack1 | glommio-final | wake | 10/10 | 0.978 [0.937, 1.000] | 0.0106 | 0.2864 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | echo64 | 10/10 | 0.997 [0.989, 1.003] | 0.1576 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | timer1ms | 10/10 | 0.015 [0.015, 0.015] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-base | wake | 10/10 | 0.542 [0.535, 0.554] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | echo64 | 10/10 | 1.000 [0.992, 1.006] | 0.6836 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | timer1ms | 10/10 | 0.015 [0.015, 0.015] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp1000 | glommio-final | wake | 10/10 | 0.977 [0.955, 1.002] | 0.0411 | 0.9464 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | echo64 | 10/10 | 0.997 [0.991, 1.005] | 0.7269 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | spawn | 10/10 | 1.000 [0.994, 1.000] | 0.4737 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | timer1ms | 10/10 | 0.975 [0.960, 0.986] | 0.0011 | 0.0300 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-base | wake | 10/10 | 0.539 [0.532, 0.552] | 0.0000 | 0.0004 (40) | BETTER |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | echo64 | 10/10 | 1.000 [0.995, 1.008] | 0.5252 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | timer1ms | 10/10 | 0.986 [0.972, 1.002] | 0.2549 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-glommio-a10a | glommio-final-spbp50 | glommio-final | wake | 10/10 | 0.973 [0.951, 0.999] | 0.0455 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |

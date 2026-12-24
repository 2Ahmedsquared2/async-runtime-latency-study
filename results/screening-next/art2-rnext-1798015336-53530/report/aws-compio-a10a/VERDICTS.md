# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-compio-a10a | compio-aa | compio-base | echo64 | 10/10 | 0.997 [0.992, 1.009] | 0.8618 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-aa | compio-base | spawn | 10/10 | 0.998 [0.950, 1.055] | 0.9046 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-aa | compio-base | timer1ms | 10/10 | 0.974 [0.894, 1.039] | 0.3694 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-aa | compio-base | wake | 10/10 | 0.967 [0.899, 1.050] | 0.2861 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.011] | 0.6762 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final | compio-base | spawn | 10/10 | 0.064 [0.061, 0.064] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final | compio-base | timer1ms | 10/10 | 0.973 [0.870, 1.030] | 0.2848 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final | compio-base | wake | 10/10 | 0.904 [0.841, 0.968] | 0.0000 | 0.0005 (40) | SIGNIFICANT, BELOW MARGIN |
| aws-compio-a10a | compio-final-mimalloc | compio-base | echo64 | 10/10 | 1.005 [1.002, 1.019] | 0.1119 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-base | spawn | 10/10 | 0.072 [0.067, 0.073] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-mimalloc | compio-base | timer1ms | 10/10 | 0.973 [0.888, 1.034] | 0.3096 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-mimalloc | compio-base | wake | 10/10 | 0.946 [0.883, 1.023] | 0.1097 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | echo64 | 10/10 | 1.006 [1.002, 1.011] | 0.1675 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | spawn | 10/10 | 1.124 [1.105, 1.144] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | timer1ms | 10/10 | 1.001 [0.911, 1.114] | 0.9455 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | wake | 10/10 | 1.045 [1.023, 1.101] | 0.0001 | 0.0029 (40) | SIGNIFICANT, BELOW MARGIN |
| aws-compio-a10a | compio-final-slack1 | compio-base | echo64 | 10/10 | 1.002 [1.000, 1.015] | 0.3215 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-base | spawn | 10/10 | 0.064 [0.061, 0.065] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-slack1 | compio-base | timer1ms | 10/10 | 0.983 [0.948, 1.051] | 0.7954 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-base | wake | 10/10 | 0.918 [0.854, 0.988] | 0.0113 | 0.2260 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-slack1 | compio-final | echo64 | 10/10 | 1.003 [0.999, 1.006] | 0.5088 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-final | spawn | 10/10 | 1.008 [0.994, 1.022] | 0.3392 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-final | timer1ms | 10/10 | 1.011 [0.975, 1.131] | 0.1929 | 1.0000 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-slack1 | compio-final | wake | 10/10 | 1.015 [0.987, 1.051] | 0.0916 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | echo64 | 10/10 | 14.901 [14.791, 15.328] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | spawn | 10/10 | 1.042 [0.990, 1.085] | 0.0044 | 0.0934 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | timer1ms | 10/10 | 0.029 [0.026, 0.034] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spin1000 | compio-base | wake | 10/10 | 1.150 [1.047, 1.256] | 0.0000 | 0.0005 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-final | echo64 | 10/10 | 14.912 [14.796, 15.305] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-final | spawn | 10/10 | 16.370 [16.260, 16.961] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-final | timer1ms | 10/10 | 0.030 [0.026, 0.036] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spin1000 | compio-final | wake | 10/10 | 1.271 [1.211, 1.335] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-base | echo64 | 10/10 | 11.765 [11.635, 12.130] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-base | spawn | 10/10 | 1.032 [0.979, 1.071] | 0.0424 | 0.8060 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spinforever | compio-base | timer1ms | 10/10 | 0.158 [0.153, 0.168] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spinforever | compio-base | wake | 10/10 | 1.008 [0.947, 1.086] | 0.6518 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spinforever | compio-final | echo64 | 10/10 | 11.774 [11.647, 12.130] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-final | spawn | 10/10 | 16.214 [16.058, 16.743] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-final | timer1ms | 10/10 | 0.162 [0.158, 0.181] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spinforever | compio-final | wake | 10/10 | 1.115 [1.094, 1.155] | 0.0000 | 0.0004 (40) | WORSE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-compio-a10a | compio-aa | compio-base | echo64 | 10/10 | 0.998 [0.994, 1.002] | 0.1795 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-aa | compio-base | spawn | 10/10 | 1.001 [0.997, 1.013] | 0.5851 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-aa | compio-base | timer1ms | 10/10 | 1.003 [0.981, 1.030] | 0.6205 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-aa | compio-base | wake | 10/10 | 0.992 [0.958, 1.067] | 0.6669 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final | compio-base | echo64 | 10/10 | 0.998 [0.994, 1.004] | 0.6064 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final | compio-base | spawn | 10/10 | 0.062 [0.062, 0.062] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final | compio-base | timer1ms | 10/10 | 0.993 [0.969, 1.024] | 0.6003 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final | compio-base | wake | 10/10 | 0.942 [0.914, 0.997] | 0.1341 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-base | echo64 | 10/10 | 1.010 [1.005, 1.016] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-base | spawn | 10/10 | 0.070 [0.069, 0.070] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-mimalloc | compio-base | timer1ms | 10/10 | 1.003 [0.989, 1.031] | 0.2818 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-base | wake | 10/10 | 0.946 [0.917, 0.995] | 0.0158 | 0.2843 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | echo64 | 10/10 | 1.012 [1.006, 1.018] | 0.0000 | 0.0007 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | spawn | 10/10 | 1.117 [1.117, 1.121] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | timer1ms | 10/10 | 1.011 [0.993, 1.036] | 0.0990 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-mimalloc | compio-final | wake | 10/10 | 1.004 [0.946, 1.036] | 0.5713 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-base | echo64 | 10/10 | 1.000 [0.996, 1.004] | 0.9790 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-base | spawn | 10/10 | 0.063 [0.062, 0.063] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-slack1 | compio-base | timer1ms | 10/10 | 1.001 [0.987, 1.028] | 0.5736 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-base | wake | 10/10 | 0.911 [0.881, 0.975] | 0.0099 | 0.1886 (40) | INCONCLUSIVE |
| aws-compio-a10a | compio-final-slack1 | compio-final | echo64 | 10/10 | 1.002 [0.996, 1.005] | 0.5712 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-final | spawn | 10/10 | 1.006 [1.004, 1.012] | 0.0001 | 0.0017 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-final | timer1ms | 10/10 | 1.008 [0.991, 1.033] | 0.2626 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-slack1 | compio-final | wake | 10/10 | 0.967 [0.926, 1.016] | 0.1993 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | echo64 | 10/10 | 14.932 [14.834, 15.000] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | spawn | 10/10 | 1.041 [1.036, 1.044] | 0.0000 | 0.0004 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spin1000 | compio-base | timer1ms | 10/10 | 0.018 [0.018, 0.019] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spin1000 | compio-base | wake | 10/10 | 1.099 [1.068, 1.161] | 0.0000 | 0.0007 (40) | SIGNIFICANT, BELOW MARGIN |
| aws-compio-a10a | compio-final-spin1000 | compio-final | echo64 | 10/10 | 14.955 [14.846, 15.022] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-final | spawn | 10/10 | 16.704 [16.658, 16.743] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spin1000 | compio-final | timer1ms | 10/10 | 0.018 [0.018, 0.019] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spin1000 | compio-final | wake | 10/10 | 1.167 [1.108, 1.215] | 0.0000 | 0.0005 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-base | echo64 | 10/10 | 11.784 [11.739, 11.853] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-base | spawn | 10/10 | 1.027 [1.022, 1.032] | 0.0000 | 0.0005 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spinforever | compio-base | timer1ms | 10/10 | 0.104 [0.104, 0.107] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spinforever | compio-base | wake | 10/10 | 0.964 [0.933, 1.007] | 0.1581 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |
| aws-compio-a10a | compio-final-spinforever | compio-final | echo64 | 10/10 | 11.803 [11.743, 11.870] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-final | spawn | 10/10 | 16.471 [16.432, 16.580] | 0.0000 | 0.0004 (40) | WORSE |
| aws-compio-a10a | compio-final-spinforever | compio-final | timer1ms | 10/10 | 0.105 [0.104, 0.108] | 0.0000 | 0.0004 (40) | BETTER |
| aws-compio-a10a | compio-final-spinforever | compio-final | wake | 10/10 | 1.023 [0.966, 1.049] | 0.6839 | 1.0000 (40) | NO PRACTICAL DIFFERENCE |

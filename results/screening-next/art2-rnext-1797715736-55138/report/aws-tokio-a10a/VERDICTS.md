# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a | tokio-aa | tokio-base | echo64 | 10/10 | 0.960 [0.939, 1.034] | 0.3990 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | spawn | 10/10 | 1.006 [0.977, 1.031] | 0.8038 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | timer1ms | 10/10 | 0.994 [0.971, 1.019] | 0.6609 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | wake | 10/10 | 1.003 [0.905, 1.138] | 0.9059 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final | tokio-base | echo64 | 10/10 | 0.986 [0.965, 1.031] | 0.8087 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final | tokio-base | spawn | 10/10 | 0.904 [0.882, 0.944] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-a10a | tokio-final | tokio-base | timer1ms | 10/10 | 1.001 [0.993, 1.027] | 0.1829 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final | tokio-base | wake | 10/10 | 0.988 [0.924, 1.061] | 0.8183 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | echo64 | 10/10 | 0.148 [0.146, 0.154] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | spawn | 10/10 | 0.060 [0.058, 0.061] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | wake | 10/10 | 1.112 [1.037, 1.209] | 0.0047 | 0.0944 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | echo64 | 10/10 | 0.150 [0.147, 0.152] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | spawn | 10/10 | 0.066 [0.064, 0.067] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | timer1ms | 10/10 | 0.790 [0.785, 0.798] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | wake | 10/10 | 1.126 [1.071, 1.197] | 0.0009 | 0.0202 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven | tokio-base | echo64 | 10/10 | 0.169 [0.166, 0.176] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.042] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | wake | 10/10 | 1.389 [1.290, 1.479] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.174] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | spawn | 10/10 | 0.046 [0.044, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | timer1ms | 10/10 | 0.790 [0.785, 0.798] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | wake | 10/10 | 1.407 [1.337, 1.439] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | echo64 | 10/10 | 0.168 [0.166, 0.175] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | spawn | 10/10 | 0.040 [0.039, 0.041] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | timer1ms | 10/10 | 0.792 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | wake | 10/10 | 1.352 [1.258, 1.446] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.173] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | spawn | 10/10 | 0.045 [0.043, 0.045] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | timer1ms | 10/10 | 0.791 [0.786, 0.798] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | wake | 10/10 | 1.369 [1.312, 1.420] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | echo64 | 10/10 | 0.169 [0.166, 0.176] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | spawn | 10/10 | 0.040 [0.039, 0.041] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | timer1ms | 10/10 | 0.791 [0.787, 0.811] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | wake | 10/10 | 1.359 [1.265, 1.459] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.174] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | spawn | 10/10 | 0.045 [0.043, 0.045] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | timer1ms | 10/10 | 0.790 [0.784, 0.797] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | wake | 10/10 | 1.376 [1.316, 1.428] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | echo64 | 10/10 | 0.168 [0.166, 0.175] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.042] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | timer1ms | 10/10 | 0.791 [0.788, 0.812] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | wake | 10/10 | 1.352 [1.256, 1.449] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | echo64 | 10/10 | 0.171 [0.168, 0.173] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | spawn | 10/10 | 0.046 [0.044, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | timer1ms | 10/10 | 0.790 [0.786, 0.799] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | wake | 10/10 | 1.369 [1.311, 1.422] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | echo64 | 10/10 | 0.193 [0.190, 0.201] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.785 [0.782, 0.805] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | wake | 10/10 | 0.420 [0.391, 0.453] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | echo64 | 10/10 | 0.195 [0.192, 0.199] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | spawn | 10/10 | 0.047 [0.045, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.784 [0.779, 0.792] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | wake | 10/10 | 0.425 [0.406, 0.446] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | echo64 | 10/10 | 0.189 [0.186, 0.197] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | timer1ms | 10/10 | 0.660 [0.657, 0.676] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | wake | 10/10 | 0.424 [0.383, 0.452] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | echo64 | 10/10 | 0.192 [0.189, 0.195] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | spawn | 10/10 | 0.047 [0.045, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | timer1ms | 10/10 | 0.659 [0.655, 0.665] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | wake | 10/10 | 0.429 [0.397, 0.448] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | echo64 | 10/10 | 1.001 [0.980, 1.049] | 0.2274 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | spawn | 10/10 | 0.907 [0.847, 0.950] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | timer1ms | 10/10 | 1.004 [0.996, 1.029] | 0.0766 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | wake | 10/10 | 0.952 [0.888, 1.019] | 0.8584 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | echo64 | 10/10 | 1.016 [0.993, 1.041] | 0.0564 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | spawn | 10/10 | 1.004 [0.932, 1.045] | 0.3108 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | timer1ms | 10/10 | 1.002 [0.992, 1.014] | 0.4790 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | wake | 10/10 | 0.964 [0.927, 1.004] | 0.9647 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | echo64 | 10/10 | 0.990 [0.973, 1.042] | 0.9002 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | spawn | 10/10 | 0.913 [0.875, 0.951] | 0.0000 | 0.0009 (80) | SIGNIFICANT, BELOW MARGIN |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | timer1ms | 10/10 | 0.958 [0.947, 0.983] | 0.0009 | 0.0202 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | wake | 10/10 | 0.983 [0.910, 1.167] | 0.4983 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | echo64 | 10/10 | 1.005 [0.985, 1.033] | 0.9824 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | spawn | 10/10 | 1.010 [0.958, 1.052] | 0.8373 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | timer1ms | 10/10 | 0.957 [0.945, 0.972] | 0.0000 | 0.0009 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | wake | 10/10 | 0.996 [0.943, 1.197] | 0.3993 | 1.0000 (80) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-tokio-a10a | tokio-aa | tokio-base | echo64 | 10/10 | 0.992 [0.931, 1.024] | 0.3423 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | spawn | 10/10 | 0.993 [0.960, 1.045] | 0.8213 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | timer1ms | 10/10 | 1.003 [0.978, 1.017] | 0.8868 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-aa | tokio-base | wake | 10/10 | 1.079 [0.912, 1.245] | 0.2614 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final | tokio-base | echo64 | 10/10 | 1.004 [0.973, 1.037] | 0.8939 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final | tokio-base | spawn | 10/10 | 1.028 [0.909, 1.061] | 0.4849 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final | tokio-base | timer1ms | 10/10 | 1.004 [0.994, 1.020] | 0.1722 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final | tokio-base | wake | 10/10 | 1.127 [0.969, 1.569] | 0.0557 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | echo64 | 10/10 | 0.155 [0.153, 0.160] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | spawn | 10/10 | 0.059 [0.059, 0.061] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | timer1ms | 10/10 | 0.785 [0.776, 0.797] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-base | wake | 10/10 | 1.272 [1.106, 1.398] | 0.0006 | 0.0160 (80) | WORSE |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | echo64 | 10/10 | 0.154 [0.153, 0.160] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | spawn | 10/10 | 0.058 [0.057, 0.065] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | timer1ms | 10/10 | 0.782 [0.776, 0.785] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-currentthread | tokio-final | wake | 10/10 | 1.129 [0.812, 1.287] | 0.3601 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-driven | tokio-base | echo64 | 10/10 | 0.181 [0.178, 0.187] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | timer1ms | 10/10 | 0.785 [0.777, 0.798] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-base | wake | 10/10 | 1.469 [1.304, 1.562] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven | tokio-final | echo64 | 10/10 | 0.181 [0.178, 0.186] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | spawn | 10/10 | 0.041 [0.040, 0.046] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | timer1ms | 10/10 | 0.782 [0.777, 0.785] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven | tokio-final | wake | 10/10 | 1.304 [0.938, 1.479] | 0.0078 | 0.2176 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | echo64 | 10/10 | 0.182 [0.180, 0.188] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | spawn | 10/10 | 0.040 [0.040, 0.041] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.800] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-base | wake | 10/10 | 1.439 [1.288, 1.536] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | echo64 | 10/10 | 0.181 [0.180, 0.188] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | spawn | 10/10 | 0.039 [0.039, 0.044] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.789] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev1024 | tokio-final | wake | 10/10 | 1.278 [0.925, 1.438] | 0.0094 | 0.2549 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | echo64 | 10/10 | 0.180 [0.177, 0.187] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | spawn | 10/10 | 0.041 [0.040, 0.042] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.801] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-base | wake | 10/10 | 1.458 [1.294, 1.519] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | echo64 | 10/10 | 0.180 [0.178, 0.186] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | spawn | 10/10 | 0.039 [0.039, 0.044] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.788] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-ev255 | tokio-final | wake | 10/10 | 1.294 [0.931, 1.438] | 0.0118 | 0.3071 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | echo64 | 10/10 | 0.179 [0.176, 0.185] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | spawn | 10/10 | 0.042 [0.041, 0.043] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | timer1ms | 10/10 | 0.788 [0.780, 0.801] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-base | wake | 10/10 | 1.429 [1.268, 1.507] | 0.0000 | 0.0009 (80) | WORSE |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | echo64 | 10/10 | 0.178 [0.177, 0.185] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | spawn | 10/10 | 0.041 [0.040, 0.046] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | timer1ms | 10/10 | 0.785 [0.780, 0.789] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-gq127 | tokio-final | wake | 10/10 | 1.268 [0.914, 1.414] | 0.0149 | 0.3729 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | echo64 | 10/10 | 0.203 [0.200, 0.210] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | spawn | 10/10 | 0.043 [0.042, 0.044] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | timer1ms | 10/10 | 0.782 [0.774, 0.794] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-base | wake | 10/10 | 0.464 [0.411, 0.504] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | echo64 | 10/10 | 0.203 [0.201, 0.211] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | spawn | 10/10 | 0.042 [0.041, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | timer1ms | 10/10 | 0.779 [0.774, 0.783] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spin1000 | tokio-final | wake | 10/10 | 0.412 [0.297, 0.475] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | echo64 | 10/10 | 0.200 [0.198, 0.206] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | spawn | 10/10 | 0.043 [0.042, 0.044] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | timer1ms | 10/10 | 0.640 [0.634, 0.651] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-base | wake | 10/10 | 0.445 [0.389, 0.471] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | echo64 | 10/10 | 0.199 [0.198, 0.207] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | spawn | 10/10 | 0.042 [0.041, 0.047] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | timer1ms | 10/10 | 0.638 [0.634, 0.640] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-driven-spinforever | tokio-final | wake | 10/10 | 0.395 [0.285, 0.445] | 0.0000 | 0.0009 (80) | BETTER |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | echo64 | 10/10 | 0.994 [0.969, 1.029] | 0.7563 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | spawn | 10/10 | 0.910 [0.868, 1.029] | 0.0258 | 0.5928 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | timer1ms | 10/10 | 1.004 [0.994, 1.020] | 0.3453 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-base | wake | 10/10 | 1.038 [0.914, 1.236] | 0.3299 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | echo64 | 10/10 | 0.989 [0.970, 1.024] | 0.6665 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | spawn | 10/10 | 0.885 [0.844, 1.047] | 0.1538 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | timer1ms | 10/10 | 1.000 [0.994, 1.004] | 0.5761 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-mimalloc | tokio-final | wake | 10/10 | 0.922 [0.661, 1.077] | 0.3835 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | echo64 | 10/10 | 0.991 [0.968, 1.028] | 0.8177 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | spawn | 10/10 | 0.905 [0.886, 1.020] | 0.0244 | 0.5853 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | timer1ms | 10/10 | 0.977 [0.968, 0.994] | 0.0732 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-base | wake | 10/10 | 1.005 [0.898, 1.119] | 0.8988 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | echo64 | 10/10 | 0.986 [0.969, 1.025] | 0.9052 | 1.0000 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | spawn | 10/10 | 0.880 [0.862, 1.029] | 0.1634 | 1.0000 (80) | INCONCLUSIVE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | timer1ms | 10/10 | 0.974 [0.968, 0.980] | 0.0000 | 0.0009 (80) | NO PRACTICAL DIFFERENCE |
| aws-tokio-a10a | tokio-final-slack1 | tokio-final | wake | 10/10 | 0.892 [0.640, 1.037] | 0.0608 | 1.0000 (80) | INCONCLUSIVE |

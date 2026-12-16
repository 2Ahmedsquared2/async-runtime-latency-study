# Round-1 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-unpinned | compio-ei1 | compio-base | echo64 | 10/10 | 3.021 [3.007, 3.042] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei1 | compio-base | spawn | 10/10 | 2.615 [2.610, 2.628] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei1 | compio-base | timer1ms | 10/10 | 0.998 [0.977, 1.018] | 0.6920 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei1 | compio-base | wake | 10/10 | 0.978 [0.953, 1.067] | 0.8370 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | echo64 | 10/10 | 0.999 [0.995, 1.001] | 0.1558 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | spawn | 10/10 | 0.062 [0.062, 0.062] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | compio-ei256 | compio-base | timer1ms | 10/10 | 0.998 [0.975, 1.020] | 0.7053 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | wake | 10/10 | 0.997 [0.965, 1.046] | 0.7506 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | echo64 | 10/10 | 0.996 [0.994, 0.999] | 0.0113 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | spawn | 10/10 | 1.037 [1.036, 1.041] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | timer1ms | 10/10 | 0.994 [0.959, 1.011] | 0.5321 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | wake | 10/10 | 1.019 [0.976, 1.065] | 0.2426 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei8 | compio-base | echo64 | 10/10 | 1.001 [0.997, 1.004] | 0.8224 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei8 | compio-base | spawn | 10/10 | 1.166 [1.164, 1.171] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei8 | compio-base | timer1ms | 10/10 | 0.996 [0.974, 1.019] | 0.5997 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei8 | compio-base | wake | 10/10 | 0.997 [0.979, 1.025] | 0.7734 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.004] | 0.7729 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | spawn | 10/10 | 1.000 [0.998, 1.005] | 0.2768 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | timer1ms | 10/10 | 0.997 [0.971, 1.013] | 0.6479 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | wake | 10/10 | 0.983 [0.954, 1.069] | 0.7392 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | echo64 | 10/10 | 1.000 [0.996, 1.003] | 0.5965 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | spawn | 10/10 | 1.000 [0.997, 1.004] | 0.6947 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | timer1ms | 10/10 | 0.998 [0.976, 1.026] | 0.6836 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | wake | 10/10 | 1.003 [0.964, 1.031] | 0.8809 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | echo64 | 10/10 | 0.997 [0.995, 1.000] | 0.0660 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | spawn | 10/10 | 1.001 [0.999, 1.004] | 0.2904 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | timer1ms | 10/10 | 0.997 [0.975, 1.012] | 0.5646 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | wake | 10/10 | 0.988 [0.962, 1.026] | 0.6984 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | echo64 | 10/10 | 1.013 [1.009, 1.015] | 0.0000 | 0.0056 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | spawn | 10/10 | 1.002 [0.999, 1.006] | 0.1703 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | timer1ms | 10/10 | 0.997 [0.969, 1.011] | 0.5459 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | wake | 10/10 | 1.020 [1.002, 1.067] | 0.0293 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.001] | 0.1411 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | spawn | 10/10 | 1.000 [0.997, 1.004] | 0.4988 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | timer1ms | 10/10 | 1.000 [0.967, 1.014] | 0.9200 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | wake | 10/10 | 1.007 [0.987, 1.031] | 0.4212 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | echo64 | 10/10 | 0.997 [0.995, 0.999] | 0.0168 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | spawn | 10/10 | 1.001 [0.999, 1.005] | 0.1118 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | timer1ms | 10/10 | 0.993 [0.963, 1.015] | 0.5420 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | wake | 10/10 | 0.932 [0.914, 0.964] | 0.0033 | 0.8002 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | echo64 | 10/10 | 0.997 [0.995, 1.000] | 0.0286 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | spawn | 10/10 | 1.001 [0.999, 1.005] | 0.1954 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | timer1ms | 10/10 | 0.998 [0.976, 1.013] | 0.6714 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | wake | 10/10 | 0.954 [0.938, 0.980] | 0.0022 | 0.5393 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.3372 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | spawn | 10/10 | 1.001 [0.999, 1.005] | 0.0898 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | timer1ms | 10/10 | 0.995 [0.962, 1.007] | 0.4977 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | wake | 10/10 | 0.970 [0.944, 1.030] | 0.3748 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-sqpoll1 | compio-base | echo64 | 10/10 | 2.112 [2.081, 2.137] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll1 | compio-base | spawn | 10/10 | 1.123 [1.114, 1.143] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll1 | compio-base | timer1ms | 10/10 | 1.011 [0.946, 1.041] | 0.6730 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-sqpoll1 | compio-base | wake | 10/10 | 1.087 [1.058, 1.166] | 0.0001 | 0.0139 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | compio-sqpoll100 | compio-base | echo64 | 10/10 | 2.091 [2.038, 2.192] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll100 | compio-base | spawn | 10/10 | 1.126 [1.109, 1.137] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll100 | compio-base | timer1ms | 10/10 | 1.003 [0.855, 1.036] | 0.6568 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll100 | compio-base | wake | 10/10 | 1.189 [1.112, 1.230] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | glommio-iomem2m | glommio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.4616 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | timer1ms | 10/10 | 0.998 [0.985, 1.022] | 0.6289 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | wake | 10/10 | 0.981 [0.941, 1.012] | 0.2140 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | echo64 | 10/10 | 1.000 [0.997, 1.004] | 0.6941 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | timer1ms | 10/10 | 0.995 [0.983, 1.019] | 0.6131 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | wake | 10/10 | 0.958 [0.937, 0.989] | 0.0198 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | echo64 | 10/10 | 1.008 [1.004, 1.013] | 0.2276 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | spawn | 10/10 | 1.046 [1.034, 1.115] | 0.0000 | 0.0031 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | glommio-mimalloc | glommio-base | timer1ms | 10/10 | 1.000 [0.989, 1.025] | 0.6483 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | wake | 10/10 | 0.991 [0.974, 1.026] | 0.9608 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | echo64 | 10/10 | 1.001 [0.997, 1.004] | 0.7554 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | timer1ms | 10/10 | 0.997 [0.970, 1.022] | 0.8732 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | wake | 10/10 | 0.984 [0.959, 1.015] | 0.2762 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | echo64 | 10/10 | 0.998 [0.995, 1.001] | 0.0860 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | spawn | 10/10 | 1.023 [1.000, 1.023] | 0.0108 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | timer1ms | 10/10 | 0.999 [0.988, 1.021] | 0.7214 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | wake | 10/10 | 0.997 [0.967, 1.032] | 0.5955 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | echo64 | 10/10 | 0.998 [0.995, 1.001] | 0.0790 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | spawn | 10/10 | 1.023 [1.000, 1.023] | 0.0031 | 0.7461 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | timer1ms | 10/10 | 0.996 [0.979, 1.018] | 0.9456 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | wake | 10/10 | 0.991 [0.972, 1.030] | 0.6783 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt10us | glommio-base | echo64 | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt10us | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt10us | glommio-base | timer1ms | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt10us | glommio-base | wake | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt1ms | glommio-base | echo64 | 9/10 | 1.802 [1.791, 1.836] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | glommio-preempt1ms | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1ms | glommio-base | timer1ms | 10/10 | 1.006 [0.993, 1.032] | 0.5134 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1ms | glommio-base | wake | 10/10 | 1.979 [1.941, 2.043] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | glommio-preempt1s | glommio-base | echo64 | 10/10 | 1.001 [0.997, 1.005] | 0.8030 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | timer1ms | 10/10 | 0.997 [0.975, 1.018] | 0.6380 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | wake | 10/10 | 0.967 [0.954, 1.009] | 0.5442 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | echo64 | 10/10 | 1.002 [0.999, 1.008] | 0.8642 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | timer1ms | 10/10 | 0.996 [0.984, 1.020] | 0.8490 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | wake | 10/10 | 0.959 [0.933, 0.993] | 0.0419 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | echo64 | 10/10 | 0.998 [0.994, 1.008] | 0.9344 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | timer1ms | 10/10 | 0.997 [0.983, 1.021] | 0.7574 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | wake | 10/10 | 0.985 [0.956, 1.024] | 0.4602 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | echo64 | 10/10 | 1.006 [1.001, 1.012] | 0.3584 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | timer1ms | 10/10 | 0.997 [0.989, 1.021] | 0.9929 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | wake | 10/10 | 0.967 [0.947, 1.002] | 0.0913 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | echo64 | 10/10 | 0.999 [0.996, 1.005] | 0.7155 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | timer1ms | 10/10 | 0.998 [0.989, 1.023] | 0.6880 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | wake | 10/10 | 0.950 [0.936, 0.986] | 0.0076 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | echo64 | 10/10 | 1.002 [0.998, 1.004] | 0.6183 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | timer1ms | 10/10 | 0.998 [0.980, 1.021] | 0.6429 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | wake | 10/10 | 0.978 [0.938, 1.035] | 0.6780 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | echo64 | 10/10 | 1.001 [0.998, 1.004] | 0.6056 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | timer1ms | 10/10 | 1.000 [0.990, 1.022] | 0.8067 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | wake | 10/10 | 0.962 [0.947, 0.999] | 0.1344 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | echo64 | 10/10 | 0.998 [0.992, 1.003] | 0.4012 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | spawn | 10/10 | 0.998 [0.981, 1.002] | 0.1101 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | timer1ms | 10/10 | 1.001 [0.995, 1.007] | 0.6134 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | wake | 10/10 | 1.134 [0.863, 1.231] | 0.4908 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-cq4096 | monoio-base | echo64 | 10/10 | 1.000 [0.995, 1.004] | 0.9031 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | spawn | 10/10 | 1.004 [0.987, 1.011] | 0.8876 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | timer1ms | 10/10 | 1.000 [0.994, 1.006] | 0.7316 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | wake | 10/10 | 1.108 [0.843, 1.244] | 0.4458 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-defer | monoio-base | echo64 | 10/10 | 0.970 [0.966, 0.975] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | spawn | 10/10 | 1.000 [0.983, 1.004] | 0.2622 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | timer1ms | 10/10 | 1.001 [0.995, 1.008] | 0.6049 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | wake | 10/10 | 0.964 [0.769, 1.181] | 0.5199 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries256 | monoio-base | echo64 | 10/10 | 1.002 [0.996, 1.007] | 0.8848 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | spawn | 10/10 | 1.004 [0.985, 1.011] | 0.6802 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | timer1ms | 10/10 | 1.001 [0.995, 1.008] | 0.2556 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | wake | 10/10 | 1.216 [0.858, 1.294] | 0.4536 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries4096 | monoio-base | echo64 | 10/10 | 0.999 [0.993, 1.003] | 0.2983 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | spawn | 10/10 | 1.002 [0.985, 1.015] | 0.8898 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | timer1ms | 10/10 | 1.001 [0.994, 1.006] | 0.7446 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | wake | 10/10 | 1.014 [0.811, 1.135] | 0.7139 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries64 | monoio-base | echo64 | 10/10 | 1.001 [0.997, 1.007] | 0.7613 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | spawn | 10/10 | 0.998 [0.983, 1.004] | 0.5632 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | timer1ms | 10/10 | 1.000 [0.994, 1.006] | 0.5840 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | wake | 10/10 | 1.159 [0.891, 1.247] | 0.3460 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.926 [0.922, 0.931] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.107 [1.087, 1.124] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.040 [1.032, 1.046] | 0.0010 | 0.2493 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | wake | 10/10 | 0.933 [0.757, 1.000] | 0.0093 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-mimalloc | monoio-base | echo64 | 10/10 | 1.006 [1.002, 1.011] | 0.0342 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | spawn | 10/10 | 1.017 [0.998, 1.026] | 0.0556 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | timer1ms | 10/10 | 1.000 [0.993, 1.007] | 0.5835 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | wake | 10/10 | 1.185 [0.915, 1.269] | 0.1596 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-nodelayoff | monoio-base | echo64 | 10/10 | 1.005 [0.998, 1.011] | 0.1785 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | spawn | 10/10 | 1.002 [0.985, 1.009] | 0.6336 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | timer1ms | 10/10 | 1.001 [0.994, 1.006] | 0.8113 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | wake | 10/10 | 1.218 [0.995, 1.297] | 0.0058 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-pin1 | monoio-base | echo64 | 10/10 | 0.996 [0.991, 1.002] | 0.3851 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | spawn | 10/10 | 1.002 [0.985, 1.006] | 0.8770 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | timer1ms | 10/10 | 1.000 [0.994, 1.007] | 0.4201 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | wake | 10/10 | 0.961 [0.787, 1.047] | 0.2385 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-pin3 | monoio-base | echo64 | 10/10 | 0.996 [0.992, 1.001] | 0.0551 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | spawn | 10/10 | 0.996 [0.979, 1.009] | 0.4291 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | timer1ms | 10/10 | 1.000 [0.991, 1.006] | 0.8047 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | wake | 10/10 | 0.972 [0.794, 1.036] | 0.0564 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-singleissuer | monoio-base | echo64 | 10/10 | 1.000 [0.995, 1.006] | 0.9823 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | spawn | 10/10 | 1.004 [0.983, 1.009] | 0.5839 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | timer1ms | 10/10 | 1.001 [0.995, 1.007] | 0.6734 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | wake | 10/10 | 1.048 [0.815, 1.226] | 0.8719 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | echo64 | 10/10 | 2.164 [2.122, 2.185] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | spawn | 10/10 | 1.220 [1.087, 1.391] | 0.0007 | 0.1758 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | timer1ms | 10/10 | 1.003 [0.985, 1.009] | 0.9858 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | wake | 10/10 | 0.961 [0.788, 1.033] | 0.0531 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | echo64 | 10/10 | 2.108 [2.073, 2.227] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | spawn | 10/10 | 1.237 [1.118, 1.382] | 0.0002 | 0.0591 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | timer1ms | 10/10 | 1.001 [0.994, 1.007] | 0.6944 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | wake | 10/10 | 0.989 [0.810, 1.052] | 0.0960 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-timerfd | monoio-base | echo64 | 10/10 | 0.999 [0.995, 1.004] | 0.4461 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-timerfd | monoio-base | spawn | 10/10 | 1.002 [0.985, 1.011] | 0.6796 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-timerfd | monoio-base | timer1ms | 10/10 | 0.186 [0.183, 0.192] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | monoio-timerfd | monoio-base | wake | 10/10 | 1.002 [0.811, 1.193] | 0.9962 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-busypoll50 | smol-base | echo64 | 10/10 | 0.998 [0.957, 1.029] | 0.8089 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | spawn | 10/10 | 0.993 [0.976, 1.009] | 0.2357 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | timer1ms | 10/10 | 1.014 [0.977, 1.036] | 0.5726 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | wake | 10/10 | 1.032 [0.924, 1.241] | 0.1374 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | echo64 | 10/10 | 0.977 [0.927, 1.046] | 0.5392 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | spawn | 10/10 | 1.019 [1.001, 1.035] | 0.9974 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 1.006 [0.979, 1.029] | 0.5450 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | wake | 10/10 | 1.084 [0.982, 1.218] | 0.0267 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-nodelayoff | smol-base | echo64 | 10/10 | 1.031 [0.995, 1.055] | 0.1769 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | spawn | 10/10 | 0.998 [0.982, 1.015] | 0.9230 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | timer1ms | 10/10 | 1.004 [0.960, 1.024] | 0.8531 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | wake | 10/10 | 0.971 [0.885, 1.028] | 0.6849 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-pin | smol-base | echo64 | 10/10 | 1.024 [0.932, 1.050] | 0.7346 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin | smol-base | spawn | 10/10 | 0.829 [0.800, 0.881] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | smol-pin | smol-base | timer1ms | 10/10 | 1.001 [0.971, 1.029] | 0.9421 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin | smol-base | wake | 10/10 | 0.664 [0.620, 0.709] | 0.0001 | 0.0246 (289) | BETTER |
| aws-unpinned | smol-pin3 | smol-base | echo64 | 10/10 | 1.032 [0.998, 1.061] | 0.6724 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin3 | smol-base | spawn | 10/10 | 0.885 [0.819, 0.965] | 0.0026 | 0.6182 (289) | INCONCLUSIVE |
| aws-unpinned | smol-pin3 | smol-base | timer1ms | 10/10 | 0.987 [0.960, 1.019] | 0.9320 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin3 | smol-base | wake | 10/10 | 0.681 [0.630, 0.710] | 0.0001 | 0.0192 (289) | BETTER |
| aws-unpinned | smol-quickack | smol-base | echo64 | 10/10 | 1.029 [0.984, 1.063] | 0.0540 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | spawn | 10/10 | 1.000 [0.986, 1.020] | 0.5794 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | timer1ms | 10/10 | 1.008 [0.975, 1.032] | 0.9971 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | wake | 10/10 | 1.055 [0.914, 1.215] | 0.6705 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-rcvbuf16k | smol-base | echo64 | 10/10 | 1.028 [0.982, 1.051] | 0.3402 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | spawn | 10/10 | 1.009 [0.981, 1.024] | 0.9009 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | timer1ms | 10/10 | 0.986 [0.965, 1.017] | 0.8157 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | wake | 10/10 | 0.983 [0.879, 1.222] | 0.4212 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-sndbuf16k | smol-base | echo64 | 10/10 | 1.023 [0.989, 1.053] | 0.1617 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | spawn | 10/10 | 0.993 [0.977, 1.008] | 0.3009 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | timer1ms | 10/10 | 0.999 [0.971, 1.029] | 0.9241 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | wake | 10/10 | 1.000 [0.910, 1.093] | 0.9874 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | echo64 | 10/10 | 1.022 [0.956, 1.049] | 0.8286 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | spawn | 10/10 | 0.983 [0.965, 1.015] | 0.1852 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | timer1ms | 10/10 | 1.015 [0.981, 1.035] | 0.3392 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | wake | 10/10 | 0.998 [0.775, 1.101] | 0.4538 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads16 | smol-base | echo64 | 10/10 | 1.746 [1.676, 1.850] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads16 | smol-base | spawn | 10/10 | 1.123 [1.085, 1.144] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads16 | smol-base | timer1ms | 10/10 | 0.995 [0.967, 1.031] | 0.7886 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads16 | smol-base | wake | 10/10 | 0.968 [0.880, 1.016] | 0.3028 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads2 | smol-base | echo64 | 10/10 | 1.720 [1.622, 1.803] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads2 | smol-base | spawn | 10/10 | 1.191 [1.153, 1.217] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads2 | smol-base | timer1ms | 10/10 | 1.002 [0.982, 1.025] | 0.7564 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads2 | smol-base | wake | 10/10 | 1.024 [0.910, 1.172] | 0.8993 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads3 | smol-base | echo64 | 10/10 | 1.711 [1.592, 1.813] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads3 | smol-base | spawn | 10/10 | 1.173 [1.077, 1.213] | 0.0001 | 0.0139 (289) | WORSE |
| aws-unpinned | smol-threads3 | smol-base | timer1ms | 10/10 | 1.002 [0.973, 1.029] | 0.6523 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads3 | smol-base | wake | 10/10 | 1.085 [0.959, 1.158] | 0.0714 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads4 | smol-base | echo64 | 10/10 | 1.738 [1.655, 1.815] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads4 | smol-base | spawn | 10/10 | 1.163 [1.086, 1.256] | 0.0000 | 0.0056 (289) | WORSE |
| aws-unpinned | smol-threads4 | smol-base | timer1ms | 10/10 | 1.000 [0.968, 1.026] | 0.9639 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads4 | smol-base | wake | 10/10 | 1.040 [0.914, 1.178] | 0.7700 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads6 | smol-base | echo64 | 10/10 | 1.737 [1.661, 1.803] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads6 | smol-base | spawn | 10/10 | 1.115 [1.018, 1.201] | 0.0003 | 0.0668 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads6 | smol-base | timer1ms | 10/10 | 0.995 [0.964, 1.029] | 0.6563 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads6 | smol-base | wake | 10/10 | 1.010 [0.914, 1.209] | 0.5595 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads8 | smol-base | echo64 | 10/10 | 1.756 [1.668, 1.839] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads8 | smol-base | spawn | 10/10 | 1.083 [1.037, 1.135] | 0.0002 | 0.0406 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | smol-threads8 | smol-base | timer1ms | 10/10 | 0.986 [0.962, 1.024] | 0.7342 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads8 | smol-base | wake | 10/10 | 1.052 [0.938, 1.207] | 0.1392 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ct | tokio-base | echo64 | 10/10 | 0.134 [0.133, 0.138] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | spawn | 10/10 | 0.058 [0.057, 0.058] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | timer1ms | 10/10 | 0.798 [0.778, 0.808] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | wake | 10/10 | 1.226 [0.980, 1.317] | 0.0193 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei1 | tokio-base | echo64 | 10/10 | 1.000 [0.960, 1.034] | 0.7438 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | spawn | 10/10 | 1.026 [1.006, 1.043] | 0.0085 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | timer1ms | 10/10 | 1.017 [0.986, 1.031] | 0.8495 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | wake | 10/10 | 1.023 [0.819, 1.124] | 0.9217 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei255 | tokio-base | echo64 | 10/10 | 1.004 [0.975, 1.035] | 0.9500 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | spawn | 10/10 | 0.996 [0.989, 1.015] | 0.3874 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | timer1ms | 10/10 | 1.009 [0.982, 1.024] | 0.9414 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | wake | 10/10 | 0.993 [0.802, 1.125] | 0.6055 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei7 | tokio-base | echo64 | 10/10 | 1.010 [0.978, 1.041] | 0.5860 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | spawn | 10/10 | 0.998 [0.988, 1.015] | 0.6062 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | timer1ms | 10/10 | 1.003 [0.978, 1.022] | 0.9871 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | wake | 10/10 | 1.012 [0.807, 1.060] | 0.5414 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-gqi1 | tokio-base | echo64 | 10/10 | 0.990 [0.975, 1.024] | 0.7203 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | spawn | 10/10 | 0.990 [0.965, 1.019] | 0.9075 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | timer1ms | 10/10 | 1.012 [0.985, 1.035] | 0.2141 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | wake | 10/10 | 1.062 [0.854, 1.210] | 0.7367 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-gqi127 | tokio-base | echo64 | 10/10 | 0.995 [0.967, 1.026] | 0.6641 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | spawn | 10/10 | 1.012 [0.999, 1.029] | 0.0542 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | timer1ms | 10/10 | 0.990 [0.957, 1.016] | 0.2860 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | wake | 10/10 | 1.002 [0.813, 1.133] | 0.8799 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-keepalive | tokio-base | echo64 | 10/10 | 1.012 [0.977, 1.039] | 0.4707 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | spawn | 10/10 | 1.010 [0.992, 1.034] | 0.0812 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | timer1ms | 10/10 | 1.000 [0.973, 1.028] | 0.9493 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | wake | 10/10 | 0.964 [0.769, 1.049] | 0.2117 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | echo64 | 10/10 | 1.006 [0.932, 1.036] | 0.7185 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | spawn | 10/10 | 1.004 [0.989, 1.025] | 0.5487 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | timer1ms | 10/10 | 1.009 [0.969, 1.025] | 0.7382 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | wake | 10/10 | 0.991 [0.793, 1.024] | 0.2607 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 0.981 [0.956, 1.029] | 0.8065 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.960 [0.943, 0.977] | 0.0001 | 0.0300 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 1.018 [0.994, 1.032] | 0.0746 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.032 [0.837, 1.308] | 0.7021 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-nodelayoff | tokio-base | echo64 | 10/10 | 1.000 [0.947, 1.031] | 0.7123 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | spawn | 10/10 | 0.993 [0.976, 1.009] | 0.9005 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | timer1ms | 10/10 | 1.004 [0.977, 1.026] | 0.9339 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | wake | 10/10 | 1.077 [0.863, 1.262] | 0.3724 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-pinned | tokio-base | echo64 | 10/10 | 1.013 [0.989, 1.046] | 0.2754 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | spawn | 10/10 | 0.958 [0.941, 0.983] | 0.0018 | 0.4437 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | timer1ms | 10/10 | 1.015 [0.980, 1.031] | 0.7570 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | wake | 10/10 | 1.033 [0.828, 1.153] | 0.8016 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers1 | tokio-base | echo64 | 10/10 | 1.004 [0.975, 1.034] | 0.7633 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers1 | tokio-base | spawn | 10/10 | 0.909 [0.887, 0.931] | 0.0001 | 0.0300 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.015 [0.986, 1.029] | 0.4871 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers1 | tokio-base | wake | 10/10 | 0.999 [0.804, 1.187] | 0.7420 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers2 | tokio-base | echo64 | 10/10 | 1.004 [0.984, 1.033] | 0.6667 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers2 | tokio-base | spawn | 10/10 | 1.053 [1.023, 1.137] | 0.0002 | 0.0485 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | tokio-workers2 | tokio-base | timer1ms | 10/10 | 1.012 [0.988, 1.029] | 0.1715 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers2 | tokio-base | wake | 10/10 | 1.019 [0.814, 1.121] | 0.8796 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers4 | tokio-base | echo64 | 10/10 | 1.010 [0.980, 1.036] | 0.3862 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | spawn | 10/10 | 0.989 [0.967, 1.022] | 0.9916 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | timer1ms | 10/10 | 1.011 [0.985, 1.026] | 0.5893 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | wake | 10/10 | 1.012 [0.810, 1.079] | 0.3743 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-nolifo | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |

## host-1

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-unpinned | compio-ei1 | compio-base | echo64 | 10/10 | 2.968 [2.944, 3.010] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei1 | compio-base | spawn | 10/10 | 2.650 [2.629, 2.670] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei1 | compio-base | timer1ms | 10/10 | 1.001 [0.955, 1.091] | 0.6022 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei1 | compio-base | wake | 10/10 | 0.995 [0.936, 1.059] | 0.6372 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | echo64 | 10/10 | 1.000 [0.995, 1.005] | 0.9619 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | spawn | 10/10 | 0.062 [0.061, 0.062] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | compio-ei256 | compio-base | timer1ms | 10/10 | 0.995 [0.948, 1.091] | 0.4361 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei256 | compio-base | wake | 10/10 | 0.990 [0.933, 1.094] | 0.8672 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | echo64 | 10/10 | 1.000 [0.995, 1.004] | 0.9692 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | spawn | 10/10 | 1.018 [1.005, 1.033] | 0.0042 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | timer1ms | 10/10 | 0.992 [0.958, 1.089] | 0.4034 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei32 | compio-base | wake | 10/10 | 1.017 [0.944, 1.081] | 0.9238 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei8 | compio-base | echo64 | 10/10 | 0.999 [0.993, 1.004] | 0.7175 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-ei8 | compio-base | spawn | 10/10 | 1.150 [1.125, 1.159] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-ei8 | compio-base | timer1ms | 10/10 | 0.951 [0.898, 1.072] | 0.5524 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-ei8 | compio-base | wake | 10/10 | 0.966 [0.904, 1.026] | 0.0971 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | echo64 | 10/10 | 1.002 [0.998, 1.006] | 0.2748 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | spawn | 10/10 | 1.006 [0.996, 1.020] | 0.2416 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | timer1ms | 10/10 | 0.968 [0.919, 1.096] | 0.9704 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries1024 | compio-base | wake | 10/10 | 0.983 [0.937, 1.047] | 0.5080 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | echo64 | 10/10 | 1.002 [0.996, 1.006] | 0.3620 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | spawn | 10/10 | 1.011 [0.994, 1.020] | 0.2915 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | timer1ms | 10/10 | 0.972 [0.946, 1.078] | 0.6847 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries256 | compio-base | wake | 10/10 | 0.962 [0.910, 1.064] | 0.5643 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | echo64 | 10/10 | 1.001 [0.996, 1.006] | 0.6811 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | spawn | 10/10 | 1.004 [0.993, 1.013] | 0.6255 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | timer1ms | 10/10 | 0.999 [0.916, 1.088] | 0.8532 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-entries4096 | compio-base | wake | 10/10 | 0.968 [0.908, 1.049] | 0.2243 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | echo64 | 10/10 | 1.012 [1.008, 1.016] | 0.0000 | 0.0055 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | spawn | 10/10 | 1.011 [1.000, 1.022] | 0.1060 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | timer1ms | 10/10 | 0.968 [0.938, 1.086] | 0.5635 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-mimalloc | compio-base | wake | 10/10 | 0.993 [0.936, 1.078] | 0.7984 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | echo64 | 10/10 | 1.000 [0.996, 1.003] | 0.6544 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | spawn | 10/10 | 1.004 [0.997, 1.018] | 0.2687 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | timer1ms | 10/10 | 0.939 [0.921, 1.037] | 0.4743 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-nodelayoff | compio-base | wake | 10/10 | 0.982 [0.925, 1.074] | 0.7399 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | echo64 | 10/10 | 1.000 [0.994, 1.004] | 0.6917 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | spawn | 10/10 | 1.006 [0.999, 1.018] | 0.1660 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin1 | compio-base | timer1ms | 10/10 | 0.995 [0.941, 1.102] | 0.3092 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-pin1 | compio-base | wake | 10/10 | 0.912 [0.866, 0.967] | 0.0000 | 0.0031 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | compio-pin3 | compio-base | echo64 | 10/10 | 1.000 [0.995, 1.008] | 0.5648 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | spawn | 10/10 | 1.011 [1.001, 1.019] | 0.1262 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | timer1ms | 10/10 | 0.989 [0.954, 1.091] | 0.3354 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pin3 | compio-base | wake | 10/10 | 0.919 [0.876, 0.987] | 0.0180 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-pool1 | compio-base | echo64 | 10/10 | 1.001 [0.997, 1.004] | 0.8106 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | spawn | 10/10 | 1.010 [1.003, 1.017] | 0.1341 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | timer1ms | 10/10 | 0.965 [0.935, 1.058] | 0.6989 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-pool1 | compio-base | wake | 10/10 | 0.971 [0.919, 1.033] | 0.3622 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-sqpoll1 | compio-base | echo64 | 10/10 | 2.189 [2.070, 2.242] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll1 | compio-base | spawn | 10/10 | 1.138 [1.116, 1.154] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll1 | compio-base | timer1ms | 10/10 | 1.018 [0.947, 1.129] | 0.6039 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll1 | compio-base | wake | 10/10 | 1.091 [1.000, 1.271] | 0.0204 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll100 | compio-base | echo64 | 10/10 | 2.145 [2.097, 2.200] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll100 | compio-base | spawn | 10/10 | 1.129 [1.101, 1.175] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | compio-sqpoll100 | compio-base | timer1ms | 10/10 | 0.984 [0.913, 1.105] | 0.8927 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll100 | compio-base | wake | 10/10 | 1.156 [1.018, 1.284] | 0.0029 | 0.6913 (289) | INCONCLUSIVE |
| aws-unpinned | glommio-iomem2m | glommio-base | echo64 | 10/10 | 0.997 [0.993, 1.001] | 0.0931 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | timer1ms | 10/10 | 1.025 [0.979, 1.087] | 0.0910 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem2m | glommio-base | wake | 10/10 | 0.975 [0.947, 1.045] | 0.6761 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | echo64 | 10/10 | 0.997 [0.993, 1.002] | 0.1933 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | timer1ms | 10/10 | 1.000 [0.973, 1.078] | 0.2837 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-iomem64m | glommio-base | wake | 10/10 | 1.007 [0.964, 1.043] | 0.9259 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | echo64 | 10/10 | 1.008 [1.004, 1.011] | 0.0001 | 0.0189 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | spawn | 10/10 | 1.069 [1.063, 1.103] | 0.0000 | 0.0031 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | glommio-mimalloc | glommio-base | timer1ms | 10/10 | 1.008 [0.953, 1.072] | 0.6399 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-mimalloc | glommio-base | wake | 10/10 | 1.003 [0.969, 1.049] | 0.5598 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.7947 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | timer1ms | 10/10 | 1.026 [0.978, 1.083] | 0.2226 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-nodelayoff | glommio-base | wake | 10/10 | 0.966 [0.930, 1.012] | 0.0826 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | echo64 | 10/10 | 0.994 [0.990, 1.001] | 0.0291 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | spawn | 10/10 | 1.023 [1.023, 1.023] | 0.0000 | 0.0055 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | timer1ms | 10/10 | 0.997 [0.941, 1.065] | 0.7523 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin1 | glommio-base | wake | 10/10 | 0.997 [0.973, 1.040] | 0.8051 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | echo64 | 10/10 | 1.000 [0.997, 1.005] | 0.4922 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | spawn | 10/10 | 1.011 [1.000, 1.023] | 0.0102 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | timer1ms | 10/10 | 1.024 [0.973, 1.082] | 0.3451 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-pin3 | glommio-base | wake | 10/10 | 1.006 [0.947, 1.047] | 0.7762 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt10us | glommio-base | echo64 | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt10us | glommio-base | spawn | 8/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt10us | glommio-base | timer1ms | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt10us | glommio-base | wake | 0/10 | - | - | - | NOT RUN |
| aws-unpinned | glommio-preempt1ms | glommio-base | echo64 | 10/10 | 1.804 [1.797, 1.820] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | glommio-preempt1ms | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1ms | glommio-base | timer1ms | 10/10 | 0.976 [0.936, 1.056] | 0.8480 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1ms | glommio-base | wake | 10/10 | 2.000 [1.951, 2.079] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | glommio-preempt1s | glommio-base | echo64 | 10/10 | 0.999 [0.996, 1.006] | 0.4030 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | timer1ms | 10/10 | 0.994 [0.966, 1.052] | 0.6189 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-preempt1s | glommio-base | wake | 10/10 | 0.965 [0.942, 1.006] | 0.1976 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | echo64 | 10/10 | 0.998 [0.993, 1.002] | 0.1858 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | timer1ms | 10/10 | 1.025 [0.982, 1.080] | 0.0944 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring2048 | glommio-base | wake | 10/10 | 0.981 [0.933, 1.034] | 0.3580 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | echo64 | 10/10 | 0.996 [0.991, 1.001] | 0.2653 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | timer1ms | 10/10 | 1.021 [0.977, 1.085] | 0.1840 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring32 | glommio-base | wake | 10/10 | 0.977 [0.930, 1.021] | 0.3169 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | echo64 | 10/10 | 1.002 [0.998, 1.005] | 0.1585 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.006] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | timer1ms | 10/10 | 0.984 [0.944, 1.046] | 0.8539 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-ring512 | glommio-base | wake | 10/10 | 1.020 [0.993, 1.060] | 0.0457 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | echo64 | 10/10 | 1.000 [0.996, 1.006] | 0.4047 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | timer1ms | 10/10 | 0.992 [0.942, 1.047] | 0.8533 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin10 | glommio-base | wake | 10/10 | 0.969 [0.945, 1.029] | 0.6099 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | echo64 | 10/10 | 0.997 [0.995, 1.001] | 0.2394 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | timer1ms | 10/10 | 1.008 [0.968, 1.078] | 0.6567 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin100 | glommio-base | wake | 10/10 | 0.992 [0.957, 1.033] | 0.9294 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | echo64 | 10/10 | 0.999 [0.995, 1.002] | 0.6552 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | spawn | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | timer1ms | 10/10 | 0.994 [0.963, 1.056] | 0.8897 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | glommio-spin1000 | glommio-base | wake | 10/10 | 0.986 [0.944, 1.028] | 0.3715 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | echo64 | 10/10 | 0.997 [0.994, 1.002] | 0.1150 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.012] | 0.7890 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | timer1ms | 10/10 | 1.005 [0.998, 1.012] | 0.0613 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop | monoio-base | wake | 10/10 | 1.056 [0.790, 1.258] | 0.8891 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-cq4096 | monoio-base | echo64 | 10/10 | 1.001 [0.995, 1.006] | 0.4438 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.008] | 0.5181 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | timer1ms | 10/10 | 1.001 [0.998, 1.008] | 0.4227 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-cq4096 | monoio-base | wake | 10/10 | 0.932 [0.778, 1.022] | 0.1880 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-defer | monoio-base | echo64 | 10/10 | 0.971 [0.966, 0.974] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | spawn | 10/10 | 1.000 [0.988, 1.008] | 0.9560 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | timer1ms | 10/10 | 1.005 [1.000, 1.012] | 0.0189 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer | monoio-base | wake | 10/10 | 0.908 [0.736, 1.056] | 0.0640 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries256 | monoio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.5309 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | spawn | 10/10 | 1.006 [0.992, 1.012] | 0.4111 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | timer1ms | 10/10 | 1.003 [0.996, 1.011] | 0.3735 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries256 | monoio-base | wake | 10/10 | 1.060 [0.782, 1.257] | 0.9355 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries4096 | monoio-base | echo64 | 10/10 | 1.000 [0.995, 1.005] | 0.9901 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.008] | 0.5112 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | timer1ms | 10/10 | 1.004 [0.998, 1.012] | 0.1122 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries4096 | monoio-base | wake | 10/10 | 1.133 [0.848, 1.252] | 0.6071 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-entries64 | monoio-base | echo64 | 10/10 | 0.999 [0.996, 1.003] | 0.9738 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.016] | 0.3576 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | timer1ms | 10/10 | 1.000 [0.996, 1.011] | 0.3021 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-entries64 | monoio-base | wake | 10/10 | 0.961 [0.803, 1.022] | 0.1011 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.934 [0.930, 0.938] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.118 [1.102, 1.120] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.042 [1.032, 1.051] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | wake | 10/10 | 0.884 [0.740, 0.949] | 0.0003 | 0.0695 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-mimalloc | monoio-base | echo64 | 10/10 | 1.003 [0.998, 1.009] | 0.0509 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | spawn | 10/10 | 1.026 [1.012, 1.033] | 0.0000 | 0.0031 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | timer1ms | 10/10 | 1.003 [0.994, 1.011] | 0.3338 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-mimalloc | monoio-base | wake | 10/10 | 1.048 [0.848, 1.195] | 0.8314 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-nodelayoff | monoio-base | echo64 | 10/10 | 0.999 [0.996, 1.002] | 0.4307 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.010] | 0.6851 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | timer1ms | 10/10 | 1.000 [0.998, 1.008] | 0.5894 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-nodelayoff | monoio-base | wake | 10/10 | 1.189 [0.902, 1.269] | 0.2631 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-pin1 | monoio-base | echo64 | 10/10 | 0.995 [0.992, 0.999] | 0.0038 | 0.9041 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.006] | 0.9000 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | timer1ms | 10/10 | 1.002 [0.987, 1.010] | 0.9413 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin1 | monoio-base | wake | 10/10 | 0.915 [0.749, 0.972] | 0.0191 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-pin3 | monoio-base | echo64 | 10/10 | 0.997 [0.995, 1.000] | 0.1217 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | spawn | 10/10 | 1.012 [1.000, 1.016] | 0.0046 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | timer1ms | 10/10 | 1.002 [0.999, 1.009] | 0.1192 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-pin3 | monoio-base | wake | 10/10 | 0.907 [0.754, 0.977] | 0.0008 | 0.1857 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-singleissuer | monoio-base | echo64 | 10/10 | 0.999 [0.995, 1.004] | 0.8873 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | spawn | 10/10 | 1.004 [0.992, 1.020] | 0.1685 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | timer1ms | 10/10 | 1.000 [0.990, 1.006] | 0.8342 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-singleissuer | monoio-base | wake | 10/10 | 1.173 [0.834, 1.245] | 0.5957 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | echo64 | 10/10 | 2.110 [2.080, 2.182] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | spawn | 10/10 | 1.337 [1.289, 1.363] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | timer1ms | 10/10 | 1.001 [0.984, 1.009] | 0.8594 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll1 | monoio-base | wake | 10/10 | 0.935 [0.784, 0.999] | 0.0133 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | echo64 | 10/10 | 2.125 [2.109, 2.181] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | spawn | 10/10 | 1.358 [1.311, 1.385] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | timer1ms | 10/10 | 1.007 [0.994, 1.016] | 0.1733 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll100 | monoio-base | wake | 10/10 | 0.925 [0.776, 0.984] | 0.0045 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | monoio-timerfd | monoio-base | echo64 | 10/10 | 0.997 [0.995, 1.002] | 0.2327 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-timerfd | monoio-base | spawn | 10/10 | 1.002 [0.990, 1.008] | 0.9766 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-timerfd | monoio-base | timer1ms | 10/10 | 0.192 [0.185, 0.196] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | monoio-timerfd | monoio-base | wake | 10/10 | 0.971 [0.794, 1.074] | 0.2906 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-busypoll50 | smol-base | echo64 | 10/10 | 1.002 [0.973, 1.047] | 0.3312 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | spawn | 10/10 | 1.006 [0.971, 1.027] | 0.7291 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | timer1ms | 10/10 | 0.996 [0.960, 1.050] | 0.8890 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-busypoll50 | smol-base | wake | 10/10 | 1.066 [0.960, 1.247] | 0.1602 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | echo64 | 10/10 | 0.995 [0.956, 1.038] | 0.7967 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | spawn | 10/10 | 0.989 [0.967, 1.026] | 0.5059 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 0.986 [0.920, 1.045] | 0.5753 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | wake | 10/10 | 1.002 [0.914, 1.238] | 0.5974 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-nodelayoff | smol-base | echo64 | 10/10 | 1.002 [0.974, 1.041] | 0.8925 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | spawn | 10/10 | 0.991 [0.965, 1.022] | 0.4106 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | timer1ms | 10/10 | 0.998 [0.967, 1.020] | 0.5872 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-nodelayoff | smol-base | wake | 10/10 | 0.975 [0.927, 1.051] | 0.7466 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin | smol-base | echo64 | 10/10 | 1.004 [0.985, 1.053] | 0.9592 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin | smol-base | spawn | 10/10 | 0.782 [0.760, 0.802] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | smol-pin | smol-base | timer1ms | 10/10 | 0.994 [0.962, 1.054] | 0.8801 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin | smol-base | wake | 10/10 | 0.656 [0.608, 0.692] | 0.0002 | 0.0564 (289) | INCONCLUSIVE |
| aws-unpinned | smol-pin3 | smol-base | echo64 | 10/10 | 0.997 [0.927, 1.040] | 0.4439 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin3 | smol-base | spawn | 10/10 | 0.781 [0.769, 0.860] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | smol-pin3 | smol-base | timer1ms | 10/10 | 0.992 [0.939, 1.024] | 0.5413 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-pin3 | smol-base | wake | 10/10 | 0.659 [0.614, 0.694] | 0.0001 | 0.0216 (289) | BETTER |
| aws-unpinned | smol-quickack | smol-base | echo64 | 10/10 | 1.020 [0.997, 1.063] | 0.0416 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | spawn | 10/10 | 0.990 [0.977, 1.018] | 0.8984 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | timer1ms | 10/10 | 0.991 [0.940, 1.025] | 0.4758 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-quickack | smol-base | wake | 10/10 | 1.000 [0.941, 1.147] | 0.3809 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-rcvbuf16k | smol-base | echo64 | 10/10 | 1.008 [0.981, 1.052] | 0.3131 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | spawn | 10/10 | 0.989 [0.968, 1.021] | 0.4496 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | timer1ms | 10/10 | 1.021 [0.976, 1.057] | 0.2220 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-rcvbuf16k | smol-base | wake | 10/10 | 1.000 [0.921, 1.160] | 0.4482 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-sndbuf16k | smol-base | echo64 | 10/10 | 0.995 [0.974, 1.041] | 0.8622 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | spawn | 10/10 | 0.989 [0.968, 1.015] | 0.4422 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | timer1ms | 10/10 | 1.010 [0.954, 1.047] | 0.7681 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-sndbuf16k | smol-base | wake | 10/10 | 0.991 [0.925, 1.140] | 0.4900 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads1 | smol-base | echo64 | 10/10 | 1.009 [0.961, 1.051] | 0.7340 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | spawn | 10/10 | 0.977 [0.953, 1.006] | 0.0937 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | timer1ms | 10/10 | 0.992 [0.934, 1.034] | 0.6959 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads1 | smol-base | wake | 10/10 | 0.987 [0.924, 1.062] | 0.7619 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads16 | smol-base | echo64 | 10/10 | 1.659 [1.601, 1.748] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads16 | smol-base | spawn | 10/10 | 1.099 [1.047, 1.164] | 0.0000 | 0.0109 (289) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | smol-threads16 | smol-base | timer1ms | 10/10 | 0.986 [0.957, 1.049] | 0.9221 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads16 | smol-base | wake | 10/10 | 1.026 [0.917, 1.232] | 0.3377 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads2 | smol-base | echo64 | 10/10 | 1.544 [1.468, 1.725] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads2 | smol-base | spawn | 10/10 | 1.181 [1.154, 1.218] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads2 | smol-base | timer1ms | 10/10 | 1.006 [0.960, 1.071] | 0.5192 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads2 | smol-base | wake | 10/10 | 0.993 [0.927, 1.096] | 0.7384 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads3 | smol-base | echo64 | 10/10 | 1.651 [1.585, 1.731] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads3 | smol-base | spawn | 10/10 | 1.135 [1.108, 1.200] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads3 | smol-base | timer1ms | 10/10 | 1.012 [0.991, 1.052] | 0.1771 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads3 | smol-base | wake | 10/10 | 1.005 [0.950, 1.085] | 0.4777 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads4 | smol-base | echo64 | 10/10 | 1.727 [1.674, 1.794] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads4 | smol-base | spawn | 10/10 | 1.115 [1.009, 1.207] | 0.0024 | 0.5894 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads4 | smol-base | timer1ms | 10/10 | 1.028 [0.976, 1.059] | 0.2319 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads4 | smol-base | wake | 10/10 | 1.019 [0.943, 1.108] | 0.4369 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads6 | smol-base | echo64 | 10/10 | 1.670 [1.566, 1.772] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads6 | smol-base | spawn | 10/10 | 1.052 [1.015, 1.128] | 0.0017 | 0.4025 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads6 | smol-base | timer1ms | 10/10 | 1.004 [0.970, 1.053] | 0.6996 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads6 | smol-base | wake | 10/10 | 1.020 [0.949, 1.235] | 0.2028 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | smol-threads8 | smol-base | echo64 | 10/10 | 1.653 [1.602, 1.776] | 0.0000 | 0.0031 (289) | WORSE |
| aws-unpinned | smol-threads8 | smol-base | spawn | 10/10 | 1.005 [0.989, 1.031] | 0.2142 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads8 | smol-base | timer1ms | 10/10 | 0.995 [0.952, 1.036] | 0.7021 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-threads8 | smol-base | wake | 10/10 | 0.996 [0.929, 1.060] | 0.7199 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ct | tokio-base | echo64 | 10/10 | 0.132 [0.130, 0.133] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | spawn | 10/10 | 0.057 [0.057, 0.059] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | timer1ms | 10/10 | 0.812 [0.788, 0.845] | 0.0000 | 0.0031 (289) | BETTER |
| aws-unpinned | tokio-ct | tokio-base | wake | 10/10 | 1.108 [0.965, 1.303] | 0.0350 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei1 | tokio-base | echo64 | 10/10 | 0.999 [0.978, 1.022] | 0.5274 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | spawn | 10/10 | 1.006 [0.982, 1.030] | 0.6078 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | timer1ms | 10/10 | 1.021 [0.926, 1.060] | 0.7349 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei1 | tokio-base | wake | 10/10 | 0.989 [0.865, 1.098] | 0.9113 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei255 | tokio-base | echo64 | 10/10 | 0.993 [0.976, 1.003] | 0.1242 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | spawn | 10/10 | 1.001 [0.975, 1.047] | 0.6437 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | timer1ms | 10/10 | 1.024 [0.985, 1.069] | 0.2183 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei255 | tokio-base | wake | 10/10 | 1.012 [0.883, 1.200] | 0.6341 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-ei7 | tokio-base | echo64 | 10/10 | 0.999 [0.978, 1.012] | 0.3837 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | spawn | 10/10 | 0.991 [0.975, 1.012] | 0.3612 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | timer1ms | 10/10 | 1.023 [0.987, 1.068] | 0.2396 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-ei7 | tokio-base | wake | 10/10 | 1.031 [0.902, 1.246] | 0.3260 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-gqi1 | tokio-base | echo64 | 10/10 | 1.017 [0.956, 1.025] | 0.6413 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | spawn | 10/10 | 0.980 [0.955, 1.009] | 0.1640 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | timer1ms | 10/10 | 1.017 [0.973, 1.061] | 0.5107 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi1 | tokio-base | wake | 10/10 | 1.180 [0.911, 1.400] | 0.1193 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-gqi127 | tokio-base | echo64 | 10/10 | 0.988 [0.953, 1.015] | 0.1495 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | spawn | 10/10 | 0.988 [0.974, 1.026] | 0.9688 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | timer1ms | 10/10 | 1.017 [0.985, 1.061] | 0.8272 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-gqi127 | tokio-base | wake | 10/10 | 0.996 [0.871, 1.134] | 0.8549 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-keepalive | tokio-base | echo64 | 10/10 | 0.999 [0.964, 1.022] | 0.5262 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | spawn | 10/10 | 1.011 [0.980, 1.051] | 0.2695 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | timer1ms | 10/10 | 1.027 [0.989, 1.069] | 0.2443 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-keepalive | tokio-base | wake | 10/10 | 0.956 [0.834, 1.190] | 0.8497 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | echo64 | 10/10 | 1.010 [0.993, 1.022] | 0.6906 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | spawn | 10/10 | 0.988 [0.968, 1.025] | 0.5465 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | timer1ms | 10/10 | 1.010 [0.963, 1.059] | 0.8516 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-maxblocking8 | tokio-base | wake | 10/10 | 1.075 [0.917, 1.319] | 0.2139 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 0.996 [0.974, 1.011] | 0.2948 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.937 [0.921, 0.968] | 0.0006 | 0.1385 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 1.017 [0.984, 1.059] | 0.1488 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.056 [0.910, 1.206] | 0.3776 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-nodelayoff | tokio-base | echo64 | 10/10 | 0.998 [0.962, 1.009] | 0.1201 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | spawn | 10/10 | 0.984 [0.967, 1.006] | 0.1665 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | timer1ms | 10/10 | 1.021 [0.982, 1.060] | 0.1775 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-nodelayoff | tokio-base | wake | 10/10 | 0.963 [0.842, 1.059] | 0.1953 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-pinned | tokio-base | echo64 | 10/10 | 1.012 [0.996, 1.028] | 0.9811 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | spawn | 10/10 | 0.952 [0.926, 0.978] | 0.0013 | 0.3143 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | timer1ms | 10/10 | 1.030 [0.992, 1.072] | 0.7297 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-pinned | tokio-base | wake | 10/10 | 0.970 [0.847, 1.128] | 0.8073 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers1 | tokio-base | echo64 | 10/10 | 0.997 [0.981, 1.008] | 0.4231 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers1 | tokio-base | spawn | 10/10 | 0.886 [0.867, 0.929] | 0.0000 | 0.0082 (289) | BETTER |
| aws-unpinned | tokio-workers1 | tokio-base | timer1ms | 10/10 | 1.026 [0.997, 1.071] | 0.0182 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers1 | tokio-base | wake | 10/10 | 0.999 [0.868, 1.106] | 0.9324 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers2 | tokio-base | echo64 | 10/10 | 1.000 [0.949, 1.016] | 0.2332 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers2 | tokio-base | spawn | 10/10 | 1.025 [1.005, 1.082] | 0.0176 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers2 | tokio-base | timer1ms | 10/10 | 1.028 [0.992, 1.067] | 0.0253 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers2 | tokio-base | wake | 10/10 | 0.997 [0.874, 1.253] | 0.5367 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-workers4 | tokio-base | echo64 | 10/10 | 0.996 [0.977, 1.017] | 0.6238 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | spawn | 10/10 | 0.977 [0.957, 1.033] | 0.6983 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | timer1ms | 10/10 | 1.014 [0.980, 1.059] | 0.8835 | 1.0000 (289) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-workers4 | tokio-base | wake | 10/10 | 0.981 [0.858, 1.087] | 0.8895 | 1.0000 (289) | INCONCLUSIVE |
| aws-unpinned | tokio-nolifo | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | tokio-nolifo | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |

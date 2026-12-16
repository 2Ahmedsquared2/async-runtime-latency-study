# Round-2 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 2 label(s): up to 0.20. There is no combined verdict.

## host-0

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-sqpoll | compio-base | echo64 | 10/10 | 1.806 [1.754, 2.104] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | compio-sqpoll | compio-base | spawn | 10/10 | 1.123 [1.097, 1.130] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | compio-sqpoll | compio-base | timer1ms | 10/10 | 1.074 [1.051, 1.095] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-sqpoll | compio-base | wake | 10/10 | 1.093 [1.061, 1.147] | 0.0000 | 0.0005 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-coop-taskrun | monoio-base | echo64 | 10/10 | 0.994 [0.871, 1.002] | 0.1734 | 1.0000 (29) | INCONCLUSIVE |
| aws-pinned | monoio-coop-taskrun | monoio-base | spawn | 10/10 | 1.000 [0.994, 1.004] | 0.4042 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-coop-taskrun | monoio-base | timer1ms | 10/10 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-coop-taskrun | monoio-base | wake | 10/10 | 0.959 [0.938, 0.989] | 0.0113 | 0.1689 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | echo64 | 10/10 | 0.946 [0.849, 1.013] | 0.0336 | 0.4364 (29) | INCONCLUSIVE |
| aws-pinned | monoio-defer-taskrun | monoio-base | spawn | 10/10 | 1.000 [0.994, 1.011] | 0.5731 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | timer1ms | 10/10 | 1.000 [1.000, 1.001] | 0.1409 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | wake | 10/10 | 0.912 [0.876, 0.940] | 0.0000 | 0.0003 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.883 [0.842, 0.945] | 0.0005 | 0.0088 (29) | BETTER |
| aws-pinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.117 [1.106, 1.123] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.099 [1.099, 1.099] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-legacy | monoio-base | wake | 10/10 | 0.917 [0.877, 0.953] | 0.0001 | 0.0016 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-sqpoll | monoio-base | echo64 | 10/10 | 1.831 [1.803, 1.956] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | monoio-sqpoll | monoio-base | spawn | 10/10 | 1.223 [1.063, 1.326] | 0.0007 | 0.0121 (29) | WORSE |
| aws-pinned | monoio-sqpoll | monoio-base | timer1ms | 10/10 | 1.001 [1.001, 1.001] | 0.0000 | 0.0009 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-sqpoll | monoio-base | wake | 10/10 | 1.010 [0.977, 1.039] | 0.8808 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | echo64 | 10/10 | 1.012 [0.999, 1.023] | 0.0226 | 0.3161 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | spawn | 10/10 | 1.026 [0.989, 1.043] | 0.1470 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 1.007 [0.984, 1.022] | 0.7352 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | wake | 10/10 | 1.029 [0.993, 1.053] | 0.0960 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 0.993 [0.975, 1.009] | 0.1176 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.966 [0.953, 0.991] | 0.0000 | 0.0007 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 1.001 [0.999, 1.001] | 0.6563 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.007 [0.969, 1.031] | 0.8837 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | uring-regbuf | uring-base | echo64 | 10/10 | 1.004 [1.001, 1.070] | 0.0064 | 0.1031 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | uring-regbuf | uring-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | uring-regbuf | uring-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | uring-regbuf | uring-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | compio-sqpoll | compio-base | echo64 | 10/10 | 2.164 [2.121, 2.286] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | compio-sqpoll | compio-base | spawn | 10/10 | 1.131 [1.106, 1.145] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | compio-sqpoll | compio-base | timer1ms | 10/10 | 0.971 [0.837, 0.998] | 0.0187 | 0.3033 (29) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll | compio-base | wake | 10/10 | 1.047 [0.988, 1.223] | 0.0222 | 0.3329 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | echo64 | 10/10 | 1.001 [1.000, 1.006] | 0.0441 | 0.5729 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | spawn | 10/10 | 1.028 [1.021, 1.034] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | timer1ms | 10/10 | 0.998 [0.994, 1.002] | 0.6938 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | wake | 10/10 | 1.230 [0.999, 1.286] | 0.0178 | 0.3033 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | echo64 | 10/10 | 0.972 [0.971, 0.975] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | spawn | 10/10 | 1.026 [1.021, 1.032] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | timer1ms | 10/10 | 1.000 [0.996, 1.001] | 0.9491 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | wake | 10/10 | 0.939 [0.763, 1.009] | 0.1459 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.930 [0.927, 0.936] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.111 [1.102, 1.128] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.038 [1.036, 1.044] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-legacy | monoio-base | wake | 10/10 | 0.926 [0.758, 1.027] | 0.0225 | 0.3329 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll | monoio-base | echo64 | 10/10 | 2.181 [2.101, 2.245] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | monoio-sqpoll | monoio-base | spawn | 10/10 | 1.265 [0.998, 1.478] | 0.0031 | 0.0568 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll | monoio-base | timer1ms | 10/10 | 1.001 [1.000, 1.005] | 0.6693 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll | monoio-base | wake | 10/10 | 0.969 [0.787, 1.054] | 0.1924 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | echo64 | 10/10 | 0.990 [0.964, 1.031] | 0.9447 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | spawn | 10/10 | 0.990 [0.964, 1.022] | 0.9757 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 0.997 [0.982, 1.011] | 0.6400 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | wake | 10/10 | 0.958 [0.802, 1.017] | 0.0599 | 0.6588 (29) | INCONCLUSIVE |
| aws-unpinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 1.000 [0.966, 1.052] | 0.9064 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.973 [0.903, 0.987] | 0.0030 | 0.0568 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 1.016 [0.994, 1.035] | 0.0524 | 0.6294 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.054 [0.934, 1.101] | 0.9724 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | uring-regbuf | uring-base | echo64 | 10/10 | 1.014 [1.010, 1.017] | 0.0000 | 0.0003 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | uring-regbuf | uring-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | uring-regbuf | uring-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | uring-regbuf | uring-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |

## host-1

Metric p99 per run; each knob vs its own runtime base; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-sqpoll | compio-base | echo64 | 10/10 | 1.997 [1.957, 2.036] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | compio-sqpoll | compio-base | spawn | 10/10 | 1.112 [1.103, 1.126] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | compio-sqpoll | compio-base | timer1ms | 10/10 | 1.103 [1.006, 1.210] | 0.0422 | 0.7177 (29) | INCONCLUSIVE |
| aws-pinned | compio-sqpoll | compio-base | wake | 10/10 | 1.117 [1.051, 1.168] | 0.0001 | 0.0013 (29) | WORSE |
| aws-pinned | monoio-coop-taskrun | monoio-base | echo64 | 10/10 | 0.989 [0.886, 1.105] | 0.7302 | 1.0000 (29) | INCONCLUSIVE |
| aws-pinned | monoio-coop-taskrun | monoio-base | spawn | 10/10 | 1.016 [0.975, 1.078] | 0.3391 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-coop-taskrun | monoio-base | timer1ms | 10/10 | 1.000 [0.999, 1.001] | 0.4634 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-coop-taskrun | monoio-base | wake | 10/10 | 0.985 [0.925, 1.032] | 0.1755 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | echo64 | 10/10 | 1.014 [0.882, 1.083] | 0.8735 | 1.0000 (29) | INCONCLUSIVE |
| aws-pinned | monoio-defer-taskrun | monoio-base | spawn | 10/10 | 0.998 [0.965, 1.074] | 0.7128 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | timer1ms | 10/10 | 1.000 [0.999, 1.001] | 0.7700 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-defer-taskrun | monoio-base | wake | 10/10 | 0.914 [0.869, 0.948] | 0.0000 | 0.0003 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.920 [0.822, 0.988] | 0.0158 | 0.3163 (29) | INCONCLUSIVE |
| aws-pinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.104 [1.020, 1.184] | 0.0061 | 0.1341 (29) | INCONCLUSIVE |
| aws-pinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.099 [1.098, 1.100] | 0.0000 | 0.0003 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-legacy | monoio-base | wake | 10/10 | 0.931 [0.870, 0.971] | 0.0006 | 0.0139 (29) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-sqpoll | monoio-base | echo64 | 10/10 | 1.927 [1.723, 1.984] | 0.0000 | 0.0003 (29) | WORSE |
| aws-pinned | monoio-sqpoll | monoio-base | spawn | 10/10 | 1.105 [0.975, 1.287] | 0.0138 | 0.2894 (29) | INCONCLUSIVE |
| aws-pinned | monoio-sqpoll | monoio-base | timer1ms | 10/10 | 1.001 [1.000, 1.001] | 0.0248 | 0.4472 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-sqpoll | monoio-base | wake | 10/10 | 1.014 [0.940, 1.054] | 0.6938 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | echo64 | 10/10 | 1.002 [0.993, 1.021] | 0.5565 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | spawn | 10/10 | 1.042 [1.017, 1.060] | 0.0425 | 0.7177 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 1.033 [0.911, 1.124] | 0.5069 | 1.0000 (29) | INCONCLUSIVE |
| aws-pinned | smol-mimalloc | smol-base | wake | 10/10 | 1.027 [1.001, 1.064] | 0.0202 | 0.3830 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 0.996 [0.939, 1.020] | 0.1496 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.997 [0.962, 1.034] | 0.9150 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 1.000 [1.000, 1.001] | 0.5177 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.016 [0.962, 1.039] | 0.6207 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-pinned | uring-regbuf | uring-base | echo64 | 10/10 | 1.004 [0.894, 1.135] | 0.5502 | 1.0000 (29) | INCONCLUSIVE |
| aws-pinned | uring-regbuf | uring-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | uring-regbuf | uring-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | uring-regbuf | uring-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | compio-sqpoll | compio-base | echo64 | 10/10 | 2.087 [1.961, 2.237] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | compio-sqpoll | compio-base | spawn | 10/10 | 1.145 [1.044, 1.240] | 0.0002 | 0.0047 (29) | WORSE |
| aws-unpinned | compio-sqpoll | compio-base | timer1ms | 10/10 | 0.947 [0.689, 1.639] | 0.9728 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | compio-sqpoll | compio-base | wake | 10/10 | 1.060 [0.983, 1.252] | 0.0456 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | echo64 | 10/10 | 1.004 [0.933, 1.158] | 0.4241 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | spawn | 10/10 | 1.048 [0.988, 1.091] | 0.1776 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | timer1ms | 10/10 | 0.988 [0.933, 1.063] | 0.7328 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-coop-taskrun | monoio-base | wake | 10/10 | 1.184 [0.929, 1.320] | 0.2758 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | echo64 | 10/10 | 0.975 [0.841, 1.121] | 0.4680 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | spawn | 10/10 | 1.027 [0.976, 1.080] | 0.2449 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | timer1ms | 10/10 | 0.996 [0.918, 1.070] | 0.8018 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-defer-taskrun | monoio-base | wake | 10/10 | 0.907 [0.755, 1.251] | 0.4378 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | echo64 | 10/10 | 0.929 [0.862, 1.071] | 0.0796 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | spawn | 10/10 | 1.115 [1.008, 1.143] | 0.0015 | 0.0377 (29) | WORSE |
| aws-unpinned | monoio-legacy | monoio-base | timer1ms | 10/10 | 1.041 [0.978, 1.107] | 0.0632 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-legacy | monoio-base | wake | 10/10 | 0.910 [0.743, 1.027] | 0.0182 | 0.4552 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll | monoio-base | echo64 | 10/10 | 2.140 [2.078, 2.514] | 0.0000 | 0.0003 (29) | WORSE |
| aws-unpinned | monoio-sqpoll | monoio-base | spawn | 10/10 | 1.138 [0.956, 1.275] | 0.0220 | 0.5282 (29) | INCONCLUSIVE |
| aws-unpinned | monoio-sqpoll | monoio-base | timer1ms | 10/10 | 0.997 [0.939, 1.064] | 0.8417 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-sqpoll | monoio-base | wake | 10/10 | 0.962 [0.788, 1.026] | 0.0589 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | echo64 | 10/10 | 0.980 [0.894, 1.090] | 0.6453 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | spawn | 10/10 | 1.025 [0.944, 1.099] | 0.5890 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-mimalloc | smol-base | timer1ms | 10/10 | 1.056 [0.719, 1.434] | 0.8160 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | smol-mimalloc | smol-base | wake | 10/10 | 1.040 [0.934, 1.245] | 0.4515 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | tokio-mimalloc | tokio-base | echo64 | 10/10 | 0.990 [0.890, 1.113] | 0.7301 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | tokio-mimalloc | tokio-base | spawn | 10/10 | 0.949 [0.906, 1.023] | 0.2921 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | timer1ms | 10/10 | 0.991 [0.912, 1.060] | 0.5674 | 1.0000 (29) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | tokio-mimalloc | tokio-base | wake | 10/10 | 1.019 [0.930, 1.181] | 0.6185 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | uring-regbuf | uring-base | echo64 | 10/10 | 1.015 [0.871, 1.086] | 0.9918 | 1.0000 (29) | INCONCLUSIVE |
| aws-unpinned | uring-regbuf | uring-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | uring-regbuf | uring-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | uring-regbuf | uring-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | monoio-timer-fix | monoio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-pinned | nic-busypoll | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | monoio-timer-fix | monoio-base | echo64 | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | spawn | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | wake | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | timer1ms | 0/0 | - | - | - | NOT RUN |
| aws-unpinned | nic-busypoll | tokio-base | echo64 | 0/0 | - | - | - | NOT RUN |

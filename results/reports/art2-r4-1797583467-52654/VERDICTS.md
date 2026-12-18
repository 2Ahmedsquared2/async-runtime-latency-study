# Round-4 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 2 label(s): up to 0.20. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-best | compio-base | echo64 | 10/10 | 0.934 [0.872, 1.006] | 0.2092 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best | compio-base | spawn | 10/10 | 0.061 [0.060, 0.063] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best | compio-base | timer1ms | 10/10 | 0.996 [0.988, 1.005] | 0.3794 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best | compio-base | wake | 10/10 | 1.005 [0.961, 1.022] | 0.7282 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-512 | compio-base | echo64 | 10/10 | 0.933 [0.872, 1.002] | 0.0665 | 0.9313 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-512 | compio-base | spawn | 10/10 | 0.060 [0.060, 0.061] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best-event-interval-512 | compio-base | timer1ms | 10/10 | 1.001 [0.987, 1.013] | 0.7776 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-512 | compio-base | wake | 10/10 | 0.968 [0.944, 1.000] | 0.0130 | 0.2205 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | echo64 | 10/10 | 1.000 [0.935, 1.067] | 0.9421 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | spawn | 10/10 | 0.994 [0.987, 0.999] | 0.0020 | 0.0398 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | timer1ms | 10/10 | 0.999 [0.988, 1.010] | 0.6201 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | wake | 10/10 | 0.956 [0.944, 0.995] | 0.0350 | 0.5603 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-pin-core-3 | compio-base | echo64 | 10/10 | 0.870 [0.867, 0.928] | 0.0000 | 0.0010 (28) | BETTER |
| aws-pinned | compio-best-pin-core-3 | compio-base | spawn | 10/10 | 0.061 [0.060, 0.061] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best-pin-core-3 | compio-base | timer1ms | 10/10 | 0.986 [0.966, 0.996] | 0.0079 | 0.1420 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-pin-core-3 | compio-base | wake | 10/10 | 0.966 [0.937, 0.996] | 0.0444 | 0.6656 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best | monoio-base | echo64 | 10/10 | 1.000 [0.993, 1.144] | 0.4534 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | monoio-best | monoio-base | spawn | 10/10 | 1.000 [0.996, 1.000] | 0.2290 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.005] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best | monoio-base | wake | 10/10 | 0.992 [0.951, 1.028] | 0.2212 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | echo64 | 10/10 | 0.974 [0.966, 1.090] | 0.7550 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | spawn | 10/10 | 0.996 [0.991, 1.000] | 0.0072 | 0.1364 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.005] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | wake | 10/10 | 0.923 [0.895, 0.954] | 0.0001 | 0.0030 (28) | SIGNIFICANT, BELOW MARGIN |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | echo64 | 10/10 | 1.001 [0.994, 1.005] | 0.8211 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | spawn | 10/10 | 0.996 [0.994, 1.000] | 0.1032 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.005] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | wake | 10/10 | 0.982 [0.944, 1.014] | 0.0951 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | echo64 | 10/10 | 0.999 [0.997, 1.005] | 0.6099 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | spawn | 10/10 | 0.062 [0.062, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best | compio-base | timer1ms | 10/10 | 1.000 [0.997, 1.004] | 0.5233 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | wake | 10/10 | 0.977 [0.925, 1.037] | 0.3192 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | echo64 | 10/10 | 1.001 [1.000, 1.005] | 0.0702 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | spawn | 10/10 | 0.062 [0.061, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best-event-interval-512 | compio-base | timer1ms | 10/10 | 1.000 [0.997, 1.003] | 0.5533 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | wake | 10/10 | 1.013 [0.945, 1.080] | 0.4989 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | echo64 | 10/10 | 1.002 [0.998, 1.005] | 0.5489 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | spawn | 10/10 | 0.996 [0.993, 0.997] | 0.0001 | 0.0016 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | timer1ms | 10/10 | 1.000 [0.996, 1.003] | 0.7869 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | wake | 10/10 | 0.988 [0.935, 1.058] | 0.8279 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | echo64 | 10/10 | 0.998 [0.997, 1.002] | 0.5955 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | spawn | 10/10 | 0.062 [0.062, 0.063] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best-pin-core-3 | compio-base | timer1ms | 10/10 | 1.000 [0.996, 1.003] | 0.3025 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | wake | 10/10 | 0.942 [0.886, 0.989] | 0.0029 | 0.0582 (28) | INCONCLUSIVE |
| aws-unpinned | monoio-best | monoio-base | echo64 | 10/10 | 1.000 [0.996, 1.004] | 0.9580 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best | monoio-base | spawn | 10/10 | 1.004 [0.996, 1.017] | 0.2276 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best | monoio-base | timer1ms | 10/10 | 0.162 [0.161, 0.163] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best | monoio-base | wake | 10/10 | 1.192 [1.042, 1.239] | 0.0148 | 0.2805 (28) | INCONCLUSIVE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | echo64 | 10/10 | 0.971 [0.967, 0.977] | 0.0000 | 0.0003 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | spawn | 10/10 | 1.000 [0.992, 1.004] | 0.7785 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | timer1ms | 10/10 | 0.160 [0.160, 0.163] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | wake | 10/10 | 0.976 [0.892, 1.072] | 0.5060 | 1.0000 (28) | INCONCLUSIVE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | echo64 | 10/10 | 0.999 [0.997, 1.003] | 0.9788 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | spawn | 10/10 | 1.000 [0.992, 1.004] | 0.9321 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | timer1ms | 10/10 | 0.161 [0.159, 0.162] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | wake | 10/10 | 0.989 [0.899, 1.183] | 0.9581 | 1.0000 (28) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-best | compio-base | echo64 | 10/10 | 0.939 [0.874, 1.140] | 0.7265 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best | compio-base | spawn | 10/10 | 0.061 [0.061, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best | compio-base | timer1ms | 10/10 | 1.016 [0.966, 1.210] | 0.3077 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best | compio-base | wake | 10/10 | 1.002 [0.970, 1.029] | 0.9865 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-512 | compio-base | echo64 | 10/10 | 0.936 [0.873, 1.006] | 0.1995 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-512 | compio-base | spawn | 10/10 | 0.061 [0.061, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best-event-interval-512 | compio-base | timer1ms | 10/10 | 0.994 [0.972, 1.200] | 0.2952 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-512 | compio-base | wake | 10/10 | 0.997 [0.968, 1.018] | 0.9737 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | echo64 | 10/10 | 1.000 [0.873, 1.142] | 0.8412 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-91 | compio-base | spawn | 10/10 | 0.999 [0.992, 1.003] | 0.1962 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | timer1ms | 10/10 | 1.019 [0.956, 1.093] | 0.7238 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-91 | compio-base | wake | 10/10 | 1.006 [0.951, 1.027] | 0.8085 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-pin-core-3 | compio-base | echo64 | 10/10 | 0.932 [0.871, 1.000] | 0.0041 | 0.0855 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-pin-core-3 | compio-base | spawn | 10/10 | 0.061 [0.061, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | compio-best-pin-core-3 | compio-base | timer1ms | 10/10 | 0.979 [0.930, 1.172] | 0.8502 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | compio-best-pin-core-3 | compio-base | wake | 10/10 | 0.972 [0.907, 1.003] | 0.0440 | 0.8794 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best | monoio-base | echo64 | 10/10 | 0.998 [0.875, 1.130] | 0.6518 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | monoio-best | monoio-base | spawn | 10/10 | 1.000 [0.988, 1.006] | 0.5263 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.006] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best | monoio-base | wake | 10/10 | 1.021 [0.950, 1.048] | 0.9871 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | echo64 | 10/10 | 0.973 [0.853, 1.075] | 0.1970 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | spawn | 10/10 | 1.000 [0.987, 1.008] | 0.8532 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.006] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best-defer-taskrun | monoio-base | wake | 10/10 | 0.950 [0.884, 0.985] | 0.0036 | 0.0781 (28) | INCONCLUSIVE |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | echo64 | 10/10 | 1.001 [0.877, 1.003] | 0.5152 | 1.0000 (28) | INCONCLUSIVE |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | spawn | 10/10 | 1.000 [0.996, 1.006] | 0.4191 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | timer1ms | 10/10 | 0.005 [0.005, 0.006] | 0.0000 | 0.0003 (28) | BETTER |
| aws-pinned | monoio-best-pin-core-3 | monoio-base | wake | 10/10 | 1.030 [0.968, 1.044] | 0.3945 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | echo64 | 10/10 | 1.002 [0.998, 1.005] | 0.5766 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | spawn | 10/10 | 0.062 [0.062, 0.063] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best | compio-base | timer1ms | 10/10 | 0.997 [0.922, 1.079] | 0.6703 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | wake | 10/10 | 0.966 [0.908, 1.031] | 0.1011 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | echo64 | 10/10 | 0.998 [0.996, 1.003] | 0.6826 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | spawn | 10/10 | 0.062 [0.062, 0.062] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best-event-interval-512 | compio-base | timer1ms | 10/10 | 0.991 [0.940, 1.057] | 0.9909 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-512 | compio-base | wake | 10/10 | 0.974 [0.933, 0.999] | 0.1388 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | echo64 | 10/10 | 1.000 [0.996, 1.002] | 0.3737 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | spawn | 10/10 | 0.994 [0.991, 0.997] | 0.0001 | 0.0011 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | timer1ms | 10/10 | 0.995 [0.929, 1.067] | 0.9697 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-91 | compio-base | wake | 10/10 | 0.963 [0.914, 0.999] | 0.0479 | 0.8151 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | echo64 | 10/10 | 0.998 [0.995, 1.000] | 0.0389 | 0.7009 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | spawn | 10/10 | 0.063 [0.062, 0.064] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | compio-best-pin-core-3 | compio-base | timer1ms | 10/10 | 0.998 [0.933, 1.070] | 0.8422 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-pin-core-3 | compio-base | wake | 10/10 | 0.912 [0.861, 0.946] | 0.0000 | 0.0009 (28) | SIGNIFICANT, BELOW MARGIN |
| aws-unpinned | monoio-best | monoio-base | echo64 | 10/10 | 1.000 [0.997, 1.004] | 0.6814 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best | monoio-base | spawn | 10/10 | 0.992 [0.987, 1.008] | 0.4742 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best | monoio-base | timer1ms | 10/10 | 0.146 [0.142, 0.151] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best | monoio-base | wake | 10/10 | 1.027 [0.864, 1.127] | 0.7970 | 1.0000 (28) | INCONCLUSIVE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | echo64 | 10/10 | 0.972 [0.969, 0.975] | 0.0000 | 0.0003 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | spawn | 10/10 | 0.998 [0.985, 1.008] | 0.3463 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | timer1ms | 10/10 | 0.147 [0.141, 0.151] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best-defer-taskrun | monoio-base | wake | 10/10 | 1.148 [0.881, 1.195] | 0.7094 | 1.0000 (28) | INCONCLUSIVE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | echo64 | 10/10 | 1.001 [0.996, 1.004] | 0.9973 | 1.0000 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | spawn | 10/10 | 1.004 [0.998, 1.014] | 0.0618 | 0.9883 (28) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | timer1ms | 10/10 | 0.148 [0.142, 0.151] | 0.0000 | 0.0003 (28) | BETTER |
| aws-unpinned | monoio-best-pin-core-3 | monoio-base | wake | 10/10 | 0.900 [0.783, 0.945] | 0.0235 | 0.4463 (28) | INCONCLUSIVE |

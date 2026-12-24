# Round-5 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 2 label(s): up to 0.20. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-best | compio-base | echo64 | 10/10 | 0.999 [0.874, 1.002] | 0.2367 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best | compio-base | spawn | 10/10 | 0.060 [0.060, 0.061] | 0.0000 | 0.0001 (12) | BETTER |
| aws-pinned | compio-best | compio-base | timer1ms | 10/10 | 0.977 [0.936, 1.104] | 0.7886 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best | compio-base | wake | 10/10 | 0.960 [0.929, 0.998] | 0.0778 | 0.6222 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-153 | compio-base | echo64 | 10/10 | 1.002 [0.877, 1.007] | 0.3316 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-153 | compio-base | spawn | 10/10 | 0.979 [0.965, 0.996] | 0.0063 | 0.0633 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-153 | compio-base | timer1ms | 10/10 | 0.990 [0.947, 1.101] | 0.6614 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-153 | compio-base | wake | 10/10 | 0.954 [0.932, 0.988] | 0.0569 | 0.5121 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-362 | compio-base | echo64 | 10/10 | 1.002 [0.876, 1.004] | 0.2817 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-362 | compio-base | spawn | 10/10 | 0.059 [0.059, 0.060] | 0.0000 | 0.0001 (12) | BETTER |
| aws-pinned | compio-best-event-interval-362 | compio-base | timer1ms | 10/10 | 1.029 [0.969, 1.105] | 0.3502 | 1.0000 (12) | INCONCLUSIVE |
| aws-pinned | compio-best-event-interval-362 | compio-base | wake | 10/10 | 0.968 [0.943, 1.035] | 0.8343 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | echo64 | 10/10 | 0.998 [0.994, 1.002] | 0.2588 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | spawn | 10/10 | 0.061 [0.060, 0.063] | 0.0000 | 0.0001 (12) | BETTER |
| aws-unpinned | compio-best | compio-base | timer1ms | 10/10 | 1.001 [0.974, 1.031] | 0.5791 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | wake | 10/10 | 0.885 [0.849, 0.947] | 0.0014 | 0.0114 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-153 | compio-base | echo64 | 10/10 | 0.996 [0.993, 1.000] | 0.0077 | 0.0464 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | spawn | 10/10 | 0.986 [0.971, 0.997] | 0.0001 | 0.0009 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | timer1ms | 10/10 | 0.996 [0.985, 1.023] | 0.8720 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | wake | 10/10 | 0.896 [0.855, 0.968] | 0.0037 | 0.0261 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-362 | compio-base | echo64 | 10/10 | 0.998 [0.993, 1.002] | 0.1030 | 0.5152 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-362 | compio-base | spawn | 10/10 | 0.062 [0.061, 0.063] | 0.0000 | 0.0001 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-362 | compio-base | timer1ms | 10/10 | 0.999 [0.949, 1.008] | 0.5742 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-362 | compio-base | wake | 10/10 | 0.872 [0.843, 0.925] | 0.0001 | 0.0010 (12) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-best | compio-base | echo64 | 10/10 | 0.872 [0.868, 0.933] | 0.0039 | 0.0312 (12) | BETTER |
| aws-pinned | compio-best | compio-base | spawn | 10/10 | 0.060 [0.060, 0.062] | 0.0000 | 0.0001 (12) | BETTER |
| aws-pinned | compio-best | compio-base | timer1ms | 10/10 | 0.950 [0.922, 0.998] | 0.1177 | 0.4706 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best | compio-base | wake | 10/10 | 0.977 [0.945, 1.012] | 0.1685 | 0.5054 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-153 | compio-base | echo64 | 10/10 | 0.871 [0.866, 0.931] | 0.0010 | 0.0097 (12) | BETTER |
| aws-pinned | compio-best-event-interval-153 | compio-base | spawn | 10/10 | 0.971 [0.943, 1.006] | 0.0279 | 0.1737 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-153 | compio-base | timer1ms | 10/10 | 0.938 [0.911, 0.984] | 0.0269 | 0.1737 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-153 | compio-base | wake | 10/10 | 0.964 [0.931, 1.006] | 0.0248 | 0.1737 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-362 | compio-base | echo64 | 10/10 | 0.872 [0.867, 0.933] | 0.0023 | 0.0208 (12) | BETTER |
| aws-pinned | compio-best-event-interval-362 | compio-base | spawn | 10/10 | 0.059 [0.058, 0.061] | 0.0000 | 0.0001 (12) | BETTER |
| aws-pinned | compio-best-event-interval-362 | compio-base | timer1ms | 10/10 | 0.963 [0.932, 1.095] | 0.7065 | 0.8284 (12) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-best-event-interval-362 | compio-base | wake | 10/10 | 0.989 [0.947, 1.031] | 0.4142 | 0.8284 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | echo64 | 10/10 | 0.999 [0.991, 1.006] | 0.9126 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | spawn | 10/10 | 0.060 [0.059, 0.062] | 0.0000 | 0.0001 (12) | BETTER |
| aws-unpinned | compio-best | compio-base | timer1ms | 10/10 | 0.976 [0.955, 1.025] | 0.3187 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best | compio-base | wake | 10/10 | 0.854 [0.827, 0.899] | 0.0001 | 0.0011 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-153 | compio-base | echo64 | 10/10 | 0.999 [0.991, 1.002] | 0.5448 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | spawn | 10/10 | 0.965 [0.945, 0.994] | 0.0000 | 0.0001 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | timer1ms | 10/10 | 0.991 [0.976, 1.032] | 0.7279 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-153 | compio-base | wake | 10/10 | 0.865 [0.839, 0.912] | 0.0008 | 0.0068 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-362 | compio-base | echo64 | 10/10 | 1.000 [0.992, 1.003] | 0.5296 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-362 | compio-base | spawn | 10/10 | 0.061 [0.060, 0.063] | 0.0000 | 0.0001 (12) | BETTER |
| aws-unpinned | compio-best-event-interval-362 | compio-base | timer1ms | 10/10 | 1.001 [0.969, 1.042] | 0.8277 | 1.0000 (12) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-best-event-interval-362 | compio-base | wake | 10/10 | 0.874 [0.840, 0.942] | 0.0015 | 0.0102 (12) | BETTER |

# Comparison verdicts per host: 3 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 3 hosts is 3 families of 0.05: up to 0.15; all 2 label(s): up to 0.30. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-aa | compio-base | echo64 | 30/30 | 0.999 [0.996, 1.000] | 0.0050 | 0.0404 (8) | NO PRACTICAL DIFFERENCE | 1.004 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | spawn | 30/30 | 1.001 [1.000, 1.002] | 0.0372 | 0.2232 (8) | NO PRACTICAL DIFFERENCE | 1.002 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | timer1ms | 30/30 | 0.999 [0.993, 1.006] | 0.3939 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.007 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | wake | 30/30 | 1.021 [0.993, 1.037] | 0.1537 | 0.7685 (8) | NO PRACTICAL DIFFERENCE | 1.037 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | echo64 | 30/30 | 1.009 [0.997, 1.018] | 0.0145 | 0.1018 (8) | NO PRACTICAL DIFFERENCE | 1.018 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | spawn | 30/30 | 1.006 [0.988, 1.017] | 0.6534 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.017 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | timer1ms | 30/30 | 0.997 [0.991, 1.005] | 0.3666 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.009 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | wake | 30/30 | 1.004 [0.973, 1.031] | 0.9222 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.031 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | echo64 | 30/30 | 1.000 [0.997, 1.004] | 0.5034 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.004 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | spawn | 30/30 | 1.001 [0.999, 1.005] | 0.2957 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.005 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | timer1ms | 30/30 | 0.993 [0.970, 1.010] | 0.2671 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.031 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | wake | 30/30 | 0.997 [0.956, 1.018] | 0.6989 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.047 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | echo64 | 30/30 | 1.004 [0.985, 1.027] | 0.9382 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.027 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | spawn | 30/30 | 1.006 [0.977, 1.024] | 0.5445 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.024 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | timer1ms | 30/30 | 0.991 [0.977, 1.014] | 0.7605 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.024 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | wake | 30/30 | 0.994 [0.910, 1.029] | 0.9183 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.099 | - | A/A stable | A/A stable |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-aa | compio-base | echo64 | 30/30 | 0.998 [0.995, 1.002] | 0.5905 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.005 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | spawn | 30/30 | 1.000 [0.993, 1.003] | 0.3184 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.008 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | timer1ms | 30/30 | 1.009 [0.978, 1.032] | 0.4622 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.032 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | wake | 30/30 | 0.997 [0.982, 1.014] | 0.9246 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.018 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | echo64 | 30/30 | 1.004 [0.991, 1.011] | 0.6392 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.011 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | spawn | 30/30 | 0.992 [0.973, 1.012] | 0.3103 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.028 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | timer1ms | 30/30 | 0.992 [0.980, 1.034] | 0.7811 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.034 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | wake | 30/30 | 1.001 [0.980, 1.030] | 0.9865 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.030 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | echo64 | 30/30 | 1.001 [0.999, 1.005] | 0.1088 | 0.8708 (8) | NO PRACTICAL DIFFERENCE | 1.005 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | spawn | 30/30 | 0.997 [0.993, 1.003] | 0.5635 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.007 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | timer1ms | 30/30 | 0.979 [0.950, 1.024] | 0.7615 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.052 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | wake | 30/30 | 0.992 [0.934, 1.031] | 0.4695 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.071 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | echo64 | 30/30 | 1.001 [0.978, 1.029] | 0.7030 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.029 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | spawn | 30/30 | 0.990 [0.970, 1.011] | 0.9977 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.031 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | timer1ms | 30/30 | 1.018 [0.969, 1.067] | 0.3218 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.067 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | wake | 30/30 | 0.983 [0.918, 1.084] | 0.8944 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.090 | - | A/A stable | A/A stable |

## host-2

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-aa | compio-base | echo64 | 30/30 | 1.000 [0.985, 1.004] | 0.0739 | 0.5912 (8) | NO PRACTICAL DIFFERENCE | 1.015 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | spawn | 30/30 | 0.996 [0.941, 1.021] | 0.6469 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.062 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | timer1ms | 30/30 | 0.994 [0.902, 1.085] | 0.7016 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.109 | - | A/A stable | A/A stable |
| aws-pinned | compio-aa | compio-base | wake | 30/30 | 1.004 [0.973, 1.033] | 0.9987 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.033 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | echo64 | 30/30 | 1.008 [0.988, 1.030] | 0.7210 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.030 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | spawn | 30/30 | 1.002 [0.975, 1.021] | 0.9330 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.026 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | timer1ms | 30/30 | 1.011 [0.934, 1.078] | 0.8338 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.078 | - | A/A stable | A/A stable |
| aws-pinned | smol-aa | smol-base | wake | 30/30 | 0.996 [0.976, 1.026] | 0.5739 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.026 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | echo64 | 30/30 | 0.999 [0.995, 1.002] | 0.7518 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.005 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | spawn | 30/30 | 0.997 [0.969, 1.026] | 0.9275 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.032 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | timer1ms | 30/30 | 0.954 [0.858, 1.034] | 0.6408 | 1.0000 (8) | INCONCLUSIVE | 1.166 | - | A/A stable | A/A stable |
| aws-unpinned | compio-aa | compio-base | wake | 30/30 | 0.995 [0.960, 1.048] | 0.9909 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.048 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | echo64 | 30/30 | 0.966 [0.939, 1.021] | 0.5401 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.065 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | spawn | 30/30 | 1.001 [0.988, 1.012] | 0.7079 | 1.0000 (8) | NO PRACTICAL DIFFERENCE | 1.012 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | timer1ms | 30/30 | 0.997 [0.896, 1.117] | 0.7785 | 1.0000 (8) | INCONCLUSIVE | 1.117 | - | A/A stable | A/A stable |
| aws-unpinned | smol-aa | smol-base | wake | 30/30 | 0.989 [0.851, 1.134] | 0.9450 | 1.0000 (8) | INCONCLUSIVE | 1.176 | - | A/A stable | A/A stable |

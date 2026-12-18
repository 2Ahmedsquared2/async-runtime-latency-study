# Round-3 verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 2 label(s): up to 0.20. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-all | compio-base | echo64 | 10/10 | 1.000 [0.940, 1.009] | 0.7952 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-all | compio-base | spawn | 10/10 | 0.059 [0.059, 0.060] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | compio-all | compio-base | timer1ms | 10/10 | 0.991 [0.967, 1.054] | 0.6339 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-all | compio-base | wake | 10/10 | 1.003 [0.983, 1.039] | 0.3707 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-all | monoio-base | echo64 | 10/10 | 0.997 [0.880, 1.010] | 0.6113 | 1.0000 (16) | INCONCLUSIVE |
| aws-pinned | monoio-all | monoio-base | spawn | 10/10 | 1.004 [0.990, 1.020] | 0.6421 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-all | monoio-base | timer1ms | 10/10 | 0.006 [0.005, 0.006] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | monoio-all | monoio-base | wake | 10/10 | 0.948 [0.917, 0.993] | 0.0038 | 0.0303 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-all | smol-base | echo64 | 10/10 | 1.007 [0.993, 1.019] | 0.5064 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-all | smol-base | spawn | 10/10 | 0.806 [0.782, 0.821] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | smol-all | smol-base | timer1ms | 10/10 | 1.004 [0.966, 1.037] | 0.8099 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-all | smol-base | wake | 10/10 | 0.654 [0.616, 0.668] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | echo64 | 10/10 | 0.370 [0.338, 0.375] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | spawn | 10/10 | 0.065 [0.064, 0.066] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | timer1ms | 10/10 | 0.995 [0.995, 0.995] | 0.0000 | 0.0002 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-all | tokio-base | wake | 10/10 | 1.161 [1.131, 1.179] | 0.0000 | 0.0002 (16) | WORSE |
| aws-unpinned | compio-all | compio-base | echo64 | 10/10 | 1.004 [0.996, 1.016] | 0.3957 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-all | compio-base | spawn | 10/10 | 0.060 [0.059, 0.060] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | compio-all | compio-base | timer1ms | 10/10 | 1.010 [0.978, 1.028] | 0.6704 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-all | compio-base | wake | 10/10 | 1.019 [0.930, 1.098] | 0.9367 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | echo64 | 10/10 | 1.003 [0.995, 1.008] | 0.9185 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | spawn | 10/10 | 1.002 [0.992, 1.010] | 0.9441 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | timer1ms | 10/10 | 0.135 [0.135, 0.137] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | monoio-all | monoio-base | wake | 10/10 | 1.002 [0.710, 1.421] | 0.9510 | 1.0000 (16) | INCONCLUSIVE |
| aws-unpinned | smol-all | smol-base | echo64 | 10/10 | 1.009 [0.909, 1.128] | 0.6176 | 1.0000 (16) | INCONCLUSIVE |
| aws-unpinned | smol-all | smol-base | spawn | 10/10 | 0.765 [0.744, 0.782] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | smol-all | smol-base | timer1ms | 10/10 | 1.000 [0.983, 1.026] | 0.8057 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-all | smol-base | wake | 10/10 | 0.664 [0.620, 0.793] | 0.0033 | 0.0334 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | echo64 | 10/10 | 0.144 [0.142, 0.147] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | spawn | 10/10 | 0.069 [0.068, 0.071] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | timer1ms | 10/10 | 0.781 [0.775, 0.787] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | wake | 10/10 | 1.163 [0.925, 1.231] | 0.2011 | 1.0000 (16) | INCONCLUSIVE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-all | compio-base | echo64 | 10/10 | 1.001 [0.939, 1.135] | 0.6652 | 1.0000 (16) | INCONCLUSIVE |
| aws-pinned | compio-all | compio-base | spawn | 10/10 | 0.059 [0.058, 0.060] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | compio-all | compio-base | timer1ms | 10/10 | 1.031 [0.946, 1.072] | 0.9862 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | compio-all | compio-base | wake | 10/10 | 0.983 [0.943, 1.050] | 0.8612 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-all | monoio-base | echo64 | 10/10 | 0.985 [0.878, 1.138] | 0.9048 | 1.0000 (16) | INCONCLUSIVE |
| aws-pinned | monoio-all | monoio-base | spawn | 10/10 | 1.010 [0.988, 1.032] | 0.4077 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | monoio-all | monoio-base | timer1ms | 10/10 | 0.007 [0.006, 0.007] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | monoio-all | monoio-base | wake | 10/10 | 0.985 [0.941, 1.020] | 0.1824 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-all | smol-base | echo64 | 10/10 | 0.993 [0.975, 1.006] | 0.2608 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | smol-all | smol-base | spawn | 10/10 | 0.794 [0.762, 0.826] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | smol-all | smol-base | timer1ms | 10/10 | 0.959 [0.893, 1.028] | 0.0567 | 0.4536 (16) | INCONCLUSIVE |
| aws-pinned | smol-all | smol-base | wake | 10/10 | 0.691 [0.645, 0.720] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | echo64 | 10/10 | 0.367 [0.351, 0.372] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | spawn | 10/10 | 0.063 [0.060, 0.064] | 0.0000 | 0.0002 (16) | BETTER |
| aws-pinned | tokio-all | tokio-base | timer1ms | 10/10 | 0.994 [0.994, 0.995] | 0.0000 | 0.0002 (16) | NO PRACTICAL DIFFERENCE |
| aws-pinned | tokio-all | tokio-base | wake | 10/10 | 1.118 [1.084, 1.184] | 0.0000 | 0.0002 (16) | WORSE |
| aws-unpinned | compio-all | compio-base | echo64 | 10/10 | 1.001 [0.997, 1.013] | 0.5595 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | compio-all | compio-base | spawn | 10/10 | 0.062 [0.061, 0.062] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | compio-all | compio-base | timer1ms | 10/10 | 1.032 [0.953, 1.172] | 0.2469 | 1.0000 (16) | INCONCLUSIVE |
| aws-unpinned | compio-all | compio-base | wake | 10/10 | 0.986 [0.946, 1.042] | 0.7145 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | echo64 | 10/10 | 1.003 [0.996, 1.014] | 0.6875 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | spawn | 10/10 | 0.994 [0.978, 1.006] | 0.2290 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | monoio-all | monoio-base | timer1ms | 10/10 | 0.131 [0.125, 0.138] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | monoio-all | monoio-base | wake | 10/10 | 0.894 [0.759, 1.078] | 0.2146 | 1.0000 (16) | INCONCLUSIVE |
| aws-unpinned | smol-all | smol-base | echo64 | 10/10 | 1.011 [0.965, 1.054] | 0.7644 | 1.0000 (16) | NO PRACTICAL DIFFERENCE |
| aws-unpinned | smol-all | smol-base | spawn | 10/10 | 0.815 [0.762, 1.011] | 0.0051 | 0.0455 (16) | INCONCLUSIVE |
| aws-unpinned | smol-all | smol-base | timer1ms | 10/10 | 0.998 [0.881, 1.082] | 0.7357 | 1.0000 (16) | INCONCLUSIVE |
| aws-unpinned | smol-all | smol-base | wake | 10/10 | 0.621 [0.490, 0.672] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | echo64 | 10/10 | 0.142 [0.140, 0.147] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | spawn | 10/10 | 0.066 [0.065, 0.068] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | timer1ms | 10/10 | 0.780 [0.761, 0.795] | 0.0000 | 0.0002 (16) | BETTER |
| aws-unpinned | tokio-all | tokio-base | wake | 10/10 | 1.193 [1.050, 1.387] | 0.0025 | 0.0252 (16) | WORSE |

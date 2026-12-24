# Comparison verdicts per host: 3 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 3 hosts is 3 families of 0.05: up to 0.15; all 2 label(s): up to 0.30. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | glommio-base | echo64 | 30/30 | 0.467 [0.466, 0.468] | 0.0000 | 0.0050 (100) | BETTER | 1.004 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | spawn | 30/30 | 44.989 [44.966, 45.011] | 0.0000 | 0.0050 (100) | WORSE | 1.002 | yes | - | ranked WORSE |
| aws-pinned | compio-base | glommio-base | timer1ms | 30/30 | 0.448 [0.445, 0.451] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | wake | 30/30 | 0.507 [0.501, 0.520] | 0.0000 | 0.0050 (100) | BETTER | 1.037 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | echo64 | 30/30 | 1.072 [1.070, 1.074] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.004 | yes | - | tie |
| aws-pinned | compio-base | monoio-base | spawn | 30/30 | 16.427 [16.351, 16.436] | 0.0000 | 0.0050 (100) | WORSE | 1.002 | yes | - | ranked WORSE |
| aws-pinned | compio-base | monoio-base | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | wake | 30/30 | 0.920 [0.905, 0.940] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | yes | - | tie |
| aws-pinned | compio-base | smol-base | echo64 | 30/30 | 0.394 [0.392, 0.396] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | spawn | 30/30 | 0.565 [0.559, 0.571] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | timer1ms | 30/30 | 0.666 [0.661, 0.670] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | wake | 30/30 | 0.966 [0.941, 0.993] | 0.3862 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.037 | no | tie | tie |
| aws-pinned | compio-base | tokio-base | echo64 | 30/30 | 0.448 [0.444, 0.451] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | spawn | 30/30 | 0.506 [0.501, 0.515] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | timer1ms | 30/30 | 0.005 [0.004, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | wake | 30/30 | 1.375 [1.343, 1.406] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | compio-final | compio-base | echo64 | 30/30 | 0.999 [0.998, 1.001] | 0.3869 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-pinned | compio-final | compio-base | spawn | 30/30 | 0.061 [0.061, 0.061] | 0.0000 | 0.0050 (100) | BETTER | 1.002 | yes | - | ranked BETTER |
| aws-pinned | compio-final | compio-base | timer1ms | 30/30 | 0.983 [0.979, 0.992] | 0.0108 | 0.1512 (100) | NO PRACTICAL DIFFERENCE | 1.007 | yes | - | tie |
| aws-pinned | compio-final | compio-base | wake | 30/30 | 0.966 [0.942, 0.985] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | no | tie | tie |
| aws-pinned | compio-final | glommio-final | echo64 | 30/30 | 0.467 [0.466, 0.468] | 0.0000 | 0.0050 (100) | BETTER | 1.004 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | spawn | 30/30 | 2.761 [2.761, 2.761] | 0.0000 | 0.0050 (100) | WORSE | 1.002 | yes | - | ranked WORSE |
| aws-pinned | compio-final | glommio-final | timer1ms | 30/30 | 0.443 [0.440, 0.446] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | wake | 30/30 | 0.948 [0.930, 0.965] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | echo64 | 30/30 | 1.070 [1.069, 1.072] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.004 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | spawn | 30/30 | 1.004 [1.000, 1.008] | 0.0032 | 0.0487 (100) | NO PRACTICAL DIFFERENCE | 1.002 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | timer1ms | 30/30 | 0.908 [0.904, 0.914] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.007 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | wake | 30/30 | 0.940 [0.919, 0.962] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | yes | - | tie |
| aws-pinned | compio-final | smol-final | echo64 | 30/30 | 0.397 [0.393, 0.400] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | spawn | 30/30 | 0.044 [0.043, 0.044] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | timer1ms | 30/30 | 0.659 [0.651, 0.663] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | wake | 30/30 | 1.489 [1.457, 1.523] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | compio-final | tokio-final | echo64 | 30/30 | 0.449 [0.445, 0.451] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | spawn | 30/30 | 0.035 [0.035, 0.035] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | timer1ms | 30/30 | 0.004 [0.004, 0.004] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | wake | 30/30 | 1.356 [1.325, 1.386] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | echo64 | 30/30 | 2.297 [2.292, 2.301] | 0.0000 | 0.0050 (100) | WORSE | 1.004 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | spawn | 30/30 | 0.365 [0.364, 0.365] | 0.0000 | 0.0050 (100) | BETTER | 1.002 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.011 [0.011, 0.011] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | wake | 30/30 | 1.815 [1.779, 1.833] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | echo64 | 30/30 | 0.844 [0.839, 0.847] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | spawn | 30/30 | 0.013 [0.012, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | timer1ms | 30/30 | 1.486 [1.477, 1.496] | 0.0000 | 0.0050 (100) | WORSE | 1.009 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | wake | 30/30 | 1.905 [1.847, 1.945] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | tokio-base | echo64 | 30/30 | 0.959 [0.951, 0.966] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | not separated |
| aws-pinned | glommio-base | tokio-base | spawn | 30/30 | 0.011 [0.011, 0.011] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.010 [0.010, 0.010] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | wake | 30/30 | 2.711 [2.639, 2.742] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | glommio-base | echo64 | 30/30 | 0.999 [0.997, 1.001] | 0.3832 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | spawn | 30/30 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.002 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | timer1ms | 30/30 | 0.996 [0.989, 1.004] | 0.1023 | 0.9207 (100) | NO PRACTICAL DIFFERENCE | 1.007 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | wake | 30/30 | 0.517 [0.513, 0.525] | 0.0000 | 0.0050 (100) | BETTER | 1.037 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | echo64 | 30/30 | 2.292 [2.287, 2.297] | 0.0000 | 0.0050 (100) | WORSE | 1.004 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | spawn | 30/30 | 0.364 [0.362, 0.365] | 0.0000 | 0.0050 (100) | BETTER | 1.002 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | timer1ms | 30/30 | 2.051 [2.040, 2.065] | 0.0000 | 0.0050 (100) | WORSE | 1.007 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | wake | 30/30 | 0.992 [0.976, 1.004] | 0.0430 | 0.4735 (100) | NO PRACTICAL DIFFERENCE | 1.037 | no | tie | tie |
| aws-pinned | glommio-final | smol-final | echo64 | 30/30 | 0.851 [0.842, 0.856] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | spawn | 30/30 | 0.016 [0.016, 0.016] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | timer1ms | 30/30 | 1.488 [1.469, 1.500] | 0.0000 | 0.0050 (100) | WORSE | 1.009 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | smol-final | wake | 30/30 | 1.570 [1.549, 1.590] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | tokio-final | echo64 | 30/30 | 0.962 [0.952, 0.967] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | glommio-final | tokio-final | spawn | 30/30 | 0.013 [0.013, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.010 [0.010, 0.010] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | wake | 30/30 | 1.431 [1.408, 1.450] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | echo64 | 30/30 | 0.368 [0.365, 0.369] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | spawn | 30/30 | 0.034 [0.034, 0.035] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | timer1ms | 30/30 | 133.760 [133.335, 134.367] | 0.0000 | 0.0050 (100) | WORSE | 1.009 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | wake | 30/30 | 1.049 [1.021, 1.074] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | yes | - | tie |
| aws-pinned | monoio-base | tokio-base | echo64 | 30/30 | 0.418 [0.414, 0.420] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | spawn | 30/30 | 0.031 [0.031, 0.031] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.904 [0.904, 0.904] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.009 | yes | - | tie |
| aws-pinned | monoio-base | tokio-base | wake | 30/30 | 1.494 [1.460, 1.519] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | monoio-base | echo64 | 30/30 | 1.001 [0.999, 1.003] | 0.2742 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-pinned | monoio-final | monoio-base | spawn | 30/30 | 1.004 [0.996, 1.008] | 0.1742 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.002 | yes | - | tie |
| aws-pinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | monoio-base | wake | 30/30 | 0.945 [0.929, 0.963] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.037 | yes | - | tie |
| aws-pinned | monoio-final | smol-final | echo64 | 30/30 | 0.371 [0.368, 0.373] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | spawn | 30/30 | 0.044 [0.043, 0.044] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | timer1ms | 30/30 | 0.726 [0.716, 0.729] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | wake | 30/30 | 1.583 [1.555, 1.616] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | tokio-final | echo64 | 30/30 | 0.420 [0.416, 0.422] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | spawn | 30/30 | 0.035 [0.035, 0.035] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | wake | 30/30 | 1.442 [1.413, 1.473] | 0.0000 | 0.0050 (100) | WORSE | 1.037 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | echo64 | 30/30 | 1.136 [1.126, 1.145] | 0.0000 | 0.0050 (100) | WORSE | 1.018 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | spawn | 30/30 | 0.897 [0.884, 0.917] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | not separated |
| aws-pinned | smol-base | tokio-base | timer1ms | 30/30 | 0.007 [0.007, 0.007] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | smol-base | tokio-base | wake | 30/30 | 1.424 [1.381, 1.463] | 0.0000 | 0.0050 (100) | WORSE | 1.031 | yes | - | ranked WORSE |
| aws-pinned | smol-final | smol-base | echo64 | 30/30 | 0.992 [0.984, 1.002] | 0.0370 | 0.4446 (100) | NO PRACTICAL DIFFERENCE | 1.018 | no | tie | tie |
| aws-pinned | smol-final | smol-base | spawn | 30/30 | 0.791 [0.781, 0.802] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | smol-final | smol-base | timer1ms | 30/30 | 0.994 [0.989, 1.007] | 0.2662 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| aws-pinned | smol-final | smol-base | wake | 30/30 | 0.626 [0.608, 0.642] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | echo64 | 30/30 | 1.131 [1.120, 1.143] | 0.0000 | 0.0050 (100) | WORSE | 1.018 | yes | - | ranked WORSE |
| aws-pinned | smol-final | tokio-final | spawn | 30/30 | 0.806 [0.796, 0.814] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | timer1ms | 30/30 | 0.007 [0.007, 0.007] | 0.0000 | 0.0050 (100) | BETTER | 1.009 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | wake | 30/30 | 0.911 [0.892, 0.927] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-pinned | tokio-final | tokio-base | echo64 | 30/30 | 0.996 [0.986, 1.007] | 0.9408 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.018 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | spawn | 30/30 | 0.881 [0.871, 0.899] | 0.0000 | 0.0050 (100) | BETTER | 1.017 | yes | - | ranked BETTER |
| aws-pinned | tokio-final | tokio-base | timer1ms | 30/30 | 1.000 [1.000, 1.000] | 0.0754 | 0.7545 (100) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | wake | 30/30 | 0.979 [0.955, 0.998] | 0.0331 | 0.4303 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | compio-base | glommio-base | echo64 | 30/30 | 0.428 [0.427, 0.429] | 0.0000 | 0.0050 (100) | BETTER | 1.004 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | glommio-base | spawn | 30/30 | 43.584 [43.551, 44.080] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | glommio-base | timer1ms | 30/30 | 0.911 [0.898, 0.925] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-unpinned | compio-base | glommio-base | wake | 30/30 | 0.587 [0.571, 0.610] | 0.0000 | 0.0050 (100) | BETTER | 1.047 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | echo64 | 30/30 | 1.074 [1.070, 1.076] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.004 | yes | - | tie |
| aws-unpinned | compio-base | monoio-base | spawn | 30/30 | 16.029 [15.959, 16.054] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | monoio-base | timer1ms | 30/30 | 0.171 [0.169, 0.173] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | wake | 30/30 | 0.900 [0.784, 0.950] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.047 | yes | - | not separated |
| aws-unpinned | compio-base | smol-base | echo64 | 30/30 | 0.166 [0.163, 0.169] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | spawn | 30/30 | 0.518 [0.507, 0.522] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | timer1ms | 30/30 | 0.975 [0.959, 0.993] | 0.0414 | 0.6592 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | compio-base | smol-base | wake | 30/30 | 0.961 [0.891, 1.001] | 0.0412 | 0.6592 (100) | INCONCLUSIVE | 1.099 | no | tie | tie |
| aws-unpinned | compio-base | tokio-base | echo64 | 30/30 | 0.170 [0.168, 0.171] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | spawn | 30/30 | 0.468 [0.463, 0.476] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | timer1ms | 30/30 | 0.129 [0.128, 0.131] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | wake | 30/30 | 1.414 [1.374, 1.487] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | compio-base | echo64 | 30/30 | 0.998 [0.995, 1.002] | 0.6977 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | spawn | 30/30 | 0.063 [0.063, 0.063] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | compio-base | timer1ms | 30/30 | 0.998 [0.975, 1.025] | 0.3948 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | wake | 30/30 | 0.972 [0.933, 0.991] | 0.0371 | 0.6315 (100) | NO PRACTICAL DIFFERENCE | 1.047 | no | tie | not separated |
| aws-unpinned | compio-final | glommio-final | echo64 | 30/30 | 0.429 [0.427, 0.430] | 0.0000 | 0.0050 (100) | BETTER | 1.004 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | glommio-final | spawn | 30/30 | 2.761 [2.761, 2.761] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | glommio-final | timer1ms | 30/30 | 0.919 [0.896, 0.945] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-unpinned | compio-final | glommio-final | wake | 30/30 | 1.068 [1.051, 1.086] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.047 | yes | - | not separated |
| aws-unpinned | compio-final | monoio-final | echo64 | 30/30 | 1.074 [1.070, 1.077] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.004 | yes | - | tie |
| aws-unpinned | compio-final | monoio-final | spawn | 30/30 | 1.012 [1.008, 1.012] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | compio-final | monoio-final | timer1ms | 30/30 | 0.997 [0.967, 1.021] | 0.1427 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | compio-final | monoio-final | wake | 30/30 | 0.954 [0.935, 0.980] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.047 | yes | - | tie |
| aws-unpinned | compio-final | smol-final | echo64 | 30/30 | 0.165 [0.164, 0.166] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | spawn | 30/30 | 0.041 [0.039, 0.041] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | timer1ms | 30/30 | 0.983 [0.951, 1.008] | 0.0039 | 0.0750 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | compio-final | smol-final | wake | 30/30 | 1.442 [1.394, 1.467] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | tokio-final | echo64 | 30/30 | 0.168 [0.166, 0.170] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | spawn | 30/30 | 0.033 [0.032, 0.034] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | timer1ms | 30/30 | 0.129 [0.126, 0.132] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | wake | 30/30 | 1.411 [1.353, 1.446] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | echo64 | 30/30 | 2.508 [2.503, 2.514] | 0.0000 | 0.0050 (100) | WORSE | 1.004 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | spawn | 30/30 | 0.368 [0.364, 0.368] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.187 [0.186, 0.189] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | wake | 30/30 | 1.533 [1.336, 1.598] | 0.0000 | 0.0050 (100) | WORSE | 1.047 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | smol-base | echo64 | 30/30 | 0.387 [0.382, 0.395] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | spawn | 30/30 | 0.012 [0.012, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | timer1ms | 30/30 | 1.071 [1.056, 1.085] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.031 | yes | - | not separated |
| aws-unpinned | glommio-base | smol-base | wake | 30/30 | 1.636 [1.509, 1.690] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | tokio-base | echo64 | 30/30 | 0.397 [0.392, 0.401] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | spawn | 30/30 | 0.011 [0.011, 0.011] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.142 [0.141, 0.144] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | wake | 30/30 | 2.408 [2.340, 2.498] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | glommio-base | echo64 | 30/30 | 0.997 [0.994, 0.998] | 0.0016 | 0.0320 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | spawn | 30/30 | 0.989 [0.989, 1.000] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | glommio-final | glommio-base | timer1ms | 30/30 | 0.989 [0.972, 1.008] | 0.2317 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | wake | 30/30 | 0.534 [0.521, 0.543] | 0.0000 | 0.0050 (100) | BETTER | 1.047 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | echo64 | 30/30 | 2.505 [2.498, 2.510] | 0.0000 | 0.0050 (100) | WORSE | 1.004 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | monoio-final | spawn | 30/30 | 0.367 [0.365, 0.367] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | timer1ms | 30/30 | 1.084 [1.054, 1.103] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-unpinned | glommio-final | monoio-final | wake | 30/30 | 0.893 [0.881, 0.914] | 0.0000 | 0.0050 (100) | BETTER | 1.047 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | echo64 | 30/30 | 0.385 [0.383, 0.387] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | spawn | 30/30 | 0.015 [0.014, 0.015] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | timer1ms | 30/30 | 1.070 [1.038, 1.089] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.031 | yes | - | tie |
| aws-unpinned | glommio-final | smol-final | wake | 30/30 | 1.350 [1.311, 1.364] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | tokio-final | echo64 | 30/30 | 0.392 [0.388, 0.397] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | spawn | 30/30 | 0.012 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.140 [0.138, 0.143] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | wake | 30/30 | 1.320 [1.272, 1.350] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | echo64 | 30/30 | 0.154 [0.152, 0.157] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | spawn | 30/30 | 0.032 [0.032, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | timer1ms | 30/30 | 5.720 [5.643, 5.781] | 0.0000 | 0.0050 (100) | WORSE | 1.031 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | wake | 30/30 | 1.068 [0.981, 1.227] | 0.0139 | 0.2511 (100) | INCONCLUSIVE | 1.099 | no | tie | not separated |
| aws-unpinned | monoio-base | tokio-base | echo64 | 30/30 | 0.158 [0.156, 0.160] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | spawn | 30/30 | 0.029 [0.029, 0.030] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.758 [0.752, 0.764] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | wake | 30/30 | 1.571 [1.503, 1.804] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | monoio-base | echo64 | 30/30 | 0.998 [0.996, 1.001] | 0.0976 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.004 | no | tie | tie |
| aws-unpinned | monoio-final | monoio-base | spawn | 30/30 | 0.992 [0.988, 0.996] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.171 [0.170, 0.175] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | monoio-base | wake | 30/30 | 0.917 [0.795, 0.950] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.047 | yes | - | not separated |
| aws-unpinned | monoio-final | smol-final | echo64 | 30/30 | 0.154 [0.153, 0.154] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | spawn | 30/30 | 0.040 [0.039, 0.041] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | timer1ms | 30/30 | 0.987 [0.962, 1.010] | 0.1212 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.031 | no | tie | tie |
| aws-unpinned | monoio-final | smol-final | wake | 30/30 | 1.512 [1.453, 1.536] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | tokio-final | echo64 | 30/30 | 0.157 [0.155, 0.158] | 0.0000 | 0.0050 (100) | BETTER | 1.027 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | spawn | 30/30 | 0.032 [0.031, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.129 [0.128, 0.133] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | wake | 30/30 | 1.479 [1.414, 1.517] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | smol-base | tokio-base | echo64 | 30/30 | 1.025 [1.002, 1.042] | 0.1324 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.027 | no | tie | tie |
| aws-unpinned | smol-base | tokio-base | spawn | 30/30 | 0.905 [0.890, 0.931] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.024 | yes | - | not separated |
| aws-unpinned | smol-base | tokio-base | timer1ms | 30/30 | 0.133 [0.131, 0.134] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | smol-base | tokio-base | wake | 30/30 | 1.472 [1.422, 1.608] | 0.0000 | 0.0050 (100) | WORSE | 1.099 | yes | - | ranked WORSE |
| aws-unpinned | smol-final | smol-base | echo64 | 30/30 | 1.002 [0.988, 1.024] | 0.6915 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.027 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | spawn | 30/30 | 0.796 [0.773, 0.825] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | smol-base | timer1ms | 30/30 | 0.990 [0.977, 1.020] | 0.8978 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.024 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | wake | 30/30 | 0.648 [0.596, 0.671] | 0.0000 | 0.0050 (100) | BETTER | 1.099 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | echo64 | 30/30 | 1.019 [1.008, 1.033] | 0.3255 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.027 | no | tie | tie |
| aws-unpinned | smol-final | tokio-final | spawn | 30/30 | 0.799 [0.772, 0.843] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | timer1ms | 30/30 | 0.131 [0.130, 0.135] | 0.0000 | 0.0050 (100) | BETTER | 1.024 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | wake | 30/30 | 0.978 [0.942, 1.018] | 0.7146 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.099 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | echo64 | 30/30 | 1.008 [0.991, 1.023] | 0.3262 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.027 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | spawn | 30/30 | 0.901 [0.866, 0.931] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.024 | yes | - | not separated |
| aws-unpinned | tokio-final | tokio-base | timer1ms | 30/30 | 1.000 [0.990, 1.012] | 0.9473 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.024 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | wake | 30/30 | 0.975 [0.940, 1.021] | 0.8426 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.099 | no | tie | tie |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | glommio-base | echo64 | 30/30 | 0.426 [0.425, 0.428] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | spawn | 30/30 | 45.170 [45.011, 45.489] | 0.0000 | 0.0050 (100) | WORSE | 1.008 | yes | - | ranked WORSE |
| aws-pinned | compio-base | glommio-base | timer1ms | 30/30 | 0.476 [0.468, 0.487] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | wake | 30/30 | 0.525 [0.516, 0.542] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | echo64 | 30/30 | 1.074 [1.072, 1.077] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-pinned | compio-base | monoio-base | spawn | 30/30 | 15.932 [15.828, 16.113] | 0.0000 | 0.0050 (100) | WORSE | 1.008 | yes | - | ranked WORSE |
| aws-pinned | compio-base | monoio-base | timer1ms | 30/30 | 0.005 [0.005, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | wake | 30/30 | 0.932 [0.915, 0.947] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | compio-base | smol-base | echo64 | 30/30 | 0.341 [0.339, 0.343] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | spawn | 30/30 | 0.566 [0.558, 0.575] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | timer1ms | 30/30 | 0.660 [0.647, 0.677] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | wake | 30/30 | 0.985 [0.961, 1.003] | 0.6697 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.030 | no | tie | tie |
| aws-pinned | compio-base | tokio-base | echo64 | 30/30 | 0.391 [0.389, 0.393] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | spawn | 30/30 | 0.516 [0.510, 0.522] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | wake | 30/30 | 1.456 [1.430, 1.483] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | compio-final | compio-base | echo64 | 30/30 | 1.000 [0.996, 1.003] | 0.5788 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-pinned | compio-final | compio-base | spawn | 30/30 | 0.061 [0.061, 0.062] | 0.0000 | 0.0050 (100) | BETTER | 1.008 | yes | - | ranked BETTER |
| aws-pinned | compio-final | compio-base | timer1ms | 30/30 | 0.980 [0.961, 1.012] | 0.1499 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.032 | no | tie | tie |
| aws-pinned | compio-final | compio-base | wake | 30/30 | 0.956 [0.945, 0.978] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | compio-final | glommio-final | echo64 | 30/30 | 0.426 [0.425, 0.428] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | spawn | 30/30 | 2.773 [2.761, 2.773] | 0.0000 | 0.0050 (100) | WORSE | 1.008 | yes | - | ranked WORSE |
| aws-pinned | compio-final | glommio-final | timer1ms | 30/30 | 0.469 [0.466, 0.483] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | wake | 30/30 | 0.962 [0.949, 0.978] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | echo64 | 30/30 | 1.072 [1.067, 1.075] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | spawn | 30/30 | 0.968 [0.964, 0.968] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.008 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | timer1ms | 30/30 | 0.915 [0.904, 0.942] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.032 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | wake | 30/30 | 0.955 [0.935, 0.976] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | compio-final | smol-final | echo64 | 30/30 | 0.344 [0.341, 0.348] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | spawn | 30/30 | 0.044 [0.043, 0.044] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | timer1ms | 30/30 | 0.650 [0.635, 0.671] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | wake | 30/30 | 1.558 [1.528, 1.587] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | compio-final | tokio-final | echo64 | 30/30 | 0.389 [0.386, 0.391] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | spawn | 30/30 | 0.036 [0.036, 0.036] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | wake | 30/30 | 1.425 [1.412, 1.462] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | echo64 | 30/30 | 2.518 [2.512, 2.525] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | spawn | 30/30 | 0.353 [0.351, 0.356] | 0.0000 | 0.0050 (100) | BETTER | 1.008 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.012 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | wake | 30/30 | 1.773 [1.725, 1.796] | 0.0000 | 0.0050 (100) | WORSE | 1.018 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | echo64 | 30/30 | 0.800 [0.795, 0.805] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | spawn | 30/30 | 0.013 [0.012, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | timer1ms | 30/30 | 1.387 [1.363, 1.406] | 0.0000 | 0.0050 (100) | WORSE | 1.034 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | wake | 30/30 | 1.876 [1.818, 1.900] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | tokio-base | echo64 | 30/30 | 0.917 [0.913, 0.923] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.011 | yes | - | not separated |
| aws-pinned | glommio-base | tokio-base | spawn | 30/30 | 0.011 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.010 [0.010, 0.010] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | wake | 30/30 | 2.772 [2.691, 2.814] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | glommio-base | echo64 | 30/30 | 1.000 [0.996, 1.004] | 0.5607 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | spawn | 30/30 | 1.000 [1.000, 1.000] | 1.0000 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.008 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | timer1ms | 30/30 | 0.995 [0.988, 1.008] | 0.4046 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.032 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | wake | 30/30 | 0.522 [0.517, 0.539] | 0.0000 | 0.0050 (100) | BETTER | 1.018 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | echo64 | 30/30 | 2.514 [2.501, 2.524] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | spawn | 30/30 | 0.349 [0.348, 0.349] | 0.0000 | 0.0050 (100) | BETTER | 1.008 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | timer1ms | 30/30 | 1.951 [1.927, 1.971] | 0.0000 | 0.0050 (100) | WORSE | 1.032 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | wake | 30/30 | 0.993 [0.971, 1.014] | 0.1859 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.018 | no | tie | tie |
| aws-pinned | glommio-final | smol-final | echo64 | 30/30 | 0.807 [0.800, 0.816] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | spawn | 30/30 | 0.016 [0.016, 0.016] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | timer1ms | 30/30 | 1.386 [1.353, 1.407] | 0.0000 | 0.0050 (100) | WORSE | 1.034 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | smol-final | wake | 30/30 | 1.620 [1.586, 1.646] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | tokio-final | echo64 | 30/30 | 0.913 [0.904, 0.919] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.011 | yes | - | tie |
| aws-pinned | glommio-final | tokio-final | spawn | 30/30 | 0.013 [0.013, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.010 [0.010, 0.010] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | wake | 30/30 | 1.482 [1.464, 1.516] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | echo64 | 30/30 | 0.318 [0.316, 0.319] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | spawn | 30/30 | 0.036 [0.035, 0.036] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | timer1ms | 30/30 | 120.488 [119.291, 121.887] | 0.0000 | 0.0050 (100) | WORSE | 1.034 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | wake | 30/30 | 1.058 [1.035, 1.077] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.030 | yes | - | tie |
| aws-pinned | monoio-base | tokio-base | echo64 | 30/30 | 0.364 [0.363, 0.366] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | spawn | 30/30 | 0.032 [0.032, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.904 [0.904, 0.905] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.034 | yes | - | tie |
| aws-pinned | monoio-base | tokio-base | wake | 30/30 | 1.563 [1.540, 1.586] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | monoio-base | echo64 | 30/30 | 1.002 [1.000, 1.006] | 0.0034 | 0.0448 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-pinned | monoio-final | monoio-base | spawn | 30/30 | 1.010 [1.004, 1.020] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.008 | yes | - | tie |
| aws-pinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.006 [0.006, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | monoio-base | wake | 30/30 | 0.933 [0.917, 0.955] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.018 | yes | - | tie |
| aws-pinned | monoio-final | smol-final | echo64 | 30/30 | 0.321 [0.318, 0.324] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | spawn | 30/30 | 0.045 [0.044, 0.046] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | timer1ms | 30/30 | 0.710 [0.693, 0.724] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | wake | 30/30 | 1.632 [1.590, 1.667] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | tokio-final | echo64 | 30/30 | 0.363 [0.360, 0.365] | 0.0000 | 0.0050 (100) | BETTER | 1.011 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | spawn | 30/30 | 0.037 [0.037, 0.037] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.005 [0.005, 0.005] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | wake | 30/30 | 1.493 [1.465, 1.534] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | echo64 | 30/30 | 1.146 [1.139, 1.155] | 0.0000 | 0.0050 (100) | WORSE | 1.011 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | spawn | 30/30 | 0.912 [0.896, 0.927] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.028 | yes | - | not separated |
| aws-pinned | smol-base | tokio-base | timer1ms | 30/30 | 0.008 [0.007, 0.008] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | smol-base | tokio-base | wake | 30/30 | 1.478 [1.453, 1.511] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | smol-final | smol-base | echo64 | 30/30 | 0.991 [0.980, 1.001] | 0.1958 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.011 | no | tie | tie |
| aws-pinned | smol-final | smol-base | spawn | 30/30 | 0.793 [0.778, 0.814] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | smol-final | smol-base | timer1ms | 30/30 | 0.995 [0.976, 1.026] | 0.2693 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.034 | no | tie | tie |
| aws-pinned | smol-final | smol-base | wake | 30/30 | 0.605 [0.592, 0.619] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | echo64 | 30/30 | 1.131 [1.115, 1.142] | 0.0000 | 0.0050 (100) | WORSE | 1.011 | yes | - | ranked WORSE |
| aws-pinned | smol-final | tokio-final | spawn | 30/30 | 0.822 [0.809, 0.840] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | timer1ms | 30/30 | 0.007 [0.007, 0.008] | 0.0000 | 0.0050 (100) | BETTER | 1.034 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | wake | 30/30 | 0.915 [0.902, 0.942] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.030 | yes | - | not separated |
| aws-pinned | tokio-final | tokio-base | echo64 | 30/30 | 1.004 [0.998, 1.015] | 0.4549 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.011 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | spawn | 30/30 | 0.880 [0.869, 0.893] | 0.0000 | 0.0050 (100) | BETTER | 1.028 | yes | - | ranked BETTER |
| aws-pinned | tokio-final | tokio-base | timer1ms | 30/30 | 0.999 [0.999, 1.000] | 0.6037 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.034 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | wake | 30/30 | 0.977 [0.957, 0.994] | 0.0155 | 0.1860 (100) | NO PRACTICAL DIFFERENCE | 1.030 | no | tie | tie |
| aws-unpinned | compio-base | glommio-base | echo64 | 30/30 | 0.427 [0.426, 0.428] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | glommio-base | spawn | 30/30 | 44.180 [44.045, 44.270] | 0.0000 | 0.0050 (100) | WORSE | 1.007 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | glommio-base | timer1ms | 30/30 | 0.910 [0.874, 0.936] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.052 | yes | - | not separated |
| aws-unpinned | compio-base | glommio-base | wake | 30/30 | 0.608 [0.581, 0.646] | 0.0000 | 0.0050 (100) | BETTER | 1.071 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | echo64 | 30/30 | 1.072 [1.071, 1.075] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | compio-base | monoio-base | spawn | 30/30 | 15.791 [15.743, 15.891] | 0.0000 | 0.0050 (100) | WORSE | 1.007 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | monoio-base | timer1ms | 30/30 | 0.161 [0.156, 0.164] | 0.0000 | 0.0050 (100) | BETTER | 1.052 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | wake | 30/30 | 0.882 [0.766, 0.996] | 0.0000 | 0.0050 (100) | BETTER | 1.071 | yes | - | not separated |
| aws-unpinned | compio-base | smol-base | echo64 | 30/30 | 0.156 [0.154, 0.160] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | spawn | 30/30 | 0.515 [0.509, 0.524] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | timer1ms | 30/30 | 0.985 [0.934, 1.010] | 0.0893 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.067 | no | tie | tie |
| aws-unpinned | compio-base | smol-base | wake | 30/30 | 0.985 [0.914, 1.044] | 0.0149 | 0.2312 (100) | NO PRACTICAL DIFFERENCE | 1.090 | no | tie | tie |
| aws-unpinned | compio-base | tokio-base | echo64 | 30/30 | 0.156 [0.153, 0.159] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | spawn | 30/30 | 0.467 [0.465, 0.474] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | timer1ms | 30/30 | 0.122 [0.118, 0.125] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | wake | 30/30 | 1.397 [1.287, 1.529] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | compio-base | echo64 | 30/30 | 0.997 [0.994, 0.999] | 0.0103 | 0.1854 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | spawn | 30/30 | 0.062 [0.062, 0.062] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | compio-base | timer1ms | 30/30 | 1.050 [1.004, 1.091] | 0.0031 | 0.0598 (100) | NO PRACTICAL DIFFERENCE | 1.052 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | wake | 30/30 | 0.934 [0.880, 0.974] | 0.0003 | 0.0063 (100) | SIGNIFICANT, BELOW MARGIN | 1.071 | yes | - | not separated |
| aws-unpinned | compio-final | glommio-final | echo64 | 30/30 | 0.426 [0.425, 0.427] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | glommio-final | spawn | 30/30 | 2.761 [2.761, 2.773] | 0.0000 | 0.0050 (100) | WORSE | 1.007 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | glommio-final | timer1ms | 30/30 | 0.926 [0.886, 0.951] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.052 | yes | - | not separated |
| aws-unpinned | compio-final | glommio-final | wake | 30/30 | 1.053 [1.031, 1.072] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.071 | no | tie | not separated |
| aws-unpinned | compio-final | monoio-final | echo64 | 30/30 | 1.073 [1.070, 1.074] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | compio-final | monoio-final | spawn | 30/30 | 0.976 [0.976, 0.980] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.007 | yes | - | tie |
| aws-unpinned | compio-final | monoio-final | timer1ms | 30/30 | 0.988 [0.941, 1.031] | 0.1151 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.052 | no | tie | tie |
| aws-unpinned | compio-final | monoio-final | wake | 30/30 | 0.936 [0.903, 0.958] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.071 | no | tie | tie |
| aws-unpinned | compio-final | smol-final | echo64 | 30/30 | 0.155 [0.152, 0.156] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | spawn | 30/30 | 0.039 [0.033, 0.040] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | timer1ms | 30/30 | 0.987 [0.941, 1.027] | 0.1911 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.067 | no | tie | tie |
| aws-unpinned | compio-final | smol-final | wake | 30/30 | 1.409 [1.370, 1.449] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | tokio-final | echo64 | 30/30 | 0.154 [0.152, 0.156] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | spawn | 30/30 | 0.032 [0.031, 0.032] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | timer1ms | 30/30 | 0.128 [0.123, 0.131] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | wake | 30/30 | 1.408 [1.343, 1.457] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | echo64 | 30/30 | 2.512 [2.508, 2.517] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | spawn | 30/30 | 0.357 [0.357, 0.360] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.176 [0.173, 0.181] | 0.0000 | 0.0050 (100) | BETTER | 1.052 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | wake | 30/30 | 1.451 [1.261, 1.599] | 0.0000 | 0.0050 (100) | WORSE | 1.071 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | smol-base | echo64 | 30/30 | 0.365 [0.360, 0.374] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | spawn | 30/30 | 0.012 [0.012, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | timer1ms | 30/30 | 1.083 [1.036, 1.113] | 0.0001 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.067 | yes | - | not separated |
| aws-unpinned | glommio-base | smol-base | wake | 30/30 | 1.620 [1.500, 1.675] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | tokio-base | echo64 | 30/30 | 0.366 [0.358, 0.373] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | spawn | 30/30 | 0.011 [0.011, 0.011] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.134 [0.132, 0.138] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | wake | 30/30 | 2.299 [2.123, 2.468] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | glommio-base | echo64 | 30/30 | 0.998 [0.997, 1.001] | 0.1992 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | spawn | 30/30 | 0.989 [0.989, 0.989] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.007 | yes | - | tie |
| aws-unpinned | glommio-final | glommio-base | timer1ms | 30/30 | 1.032 [0.999, 1.062] | 0.0193 | 0.2515 (100) | NO PRACTICAL DIFFERENCE | 1.052 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | wake | 30/30 | 0.539 [0.524, 0.554] | 0.0000 | 0.0050 (100) | BETTER | 1.071 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | echo64 | 30/30 | 2.516 [2.513, 2.521] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | monoio-final | spawn | 30/30 | 0.353 [0.353, 0.354] | 0.0000 | 0.0050 (100) | BETTER | 1.007 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | timer1ms | 30/30 | 1.067 [1.028, 1.114] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.052 | yes | - | not separated |
| aws-unpinned | glommio-final | monoio-final | wake | 30/30 | 0.889 [0.864, 0.905] | 0.0000 | 0.0050 (100) | BETTER | 1.071 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | echo64 | 30/30 | 0.363 [0.356, 0.367] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | spawn | 30/30 | 0.014 [0.012, 0.015] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | timer1ms | 30/30 | 1.066 [1.027, 1.107] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.067 | no | tie | tie |
| aws-unpinned | glommio-final | smol-final | wake | 30/30 | 1.338 [1.314, 1.367] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | tokio-final | echo64 | 30/30 | 0.361 [0.357, 0.367] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | spawn | 30/30 | 0.011 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.138 [0.136, 0.141] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | wake | 30/30 | 1.337 [1.288, 1.376] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | echo64 | 30/30 | 0.145 [0.143, 0.149] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | spawn | 30/30 | 0.033 [0.032, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | timer1ms | 30/30 | 6.135 [5.872, 6.231] | 0.0000 | 0.0050 (100) | WORSE | 1.067 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | wake | 30/30 | 1.116 [0.978, 1.279] | 0.0122 | 0.2074 (100) | INCONCLUSIVE | 1.090 | yes | - | not separated |
| aws-unpinned | monoio-base | tokio-base | echo64 | 30/30 | 0.146 [0.143, 0.148] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | spawn | 30/30 | 0.030 [0.029, 0.030] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.760 [0.753, 0.768] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | wake | 30/30 | 1.584 [1.389, 1.866] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | monoio-base | echo64 | 30/30 | 0.997 [0.996, 0.998] | 0.0005 | 0.0110 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | monoio-final | monoio-base | spawn | 30/30 | 1.000 [0.998, 1.006] | 0.0144 | 0.2312 (100) | NO PRACTICAL DIFFERENCE | 1.007 | no | tie | tie |
| aws-unpinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.171 [0.165, 0.177] | 0.0000 | 0.0050 (100) | BETTER | 1.052 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | monoio-base | wake | 30/30 | 0.880 [0.768, 0.973] | 0.0001 | 0.0050 (100) | BETTER | 1.071 | yes | - | not separated |
| aws-unpinned | monoio-final | smol-final | echo64 | 30/30 | 0.144 [0.141, 0.146] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | spawn | 30/30 | 0.040 [0.034, 0.041] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | timer1ms | 30/30 | 0.998 [0.952, 1.043] | 0.7654 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.067 | no | tie | tie |
| aws-unpinned | monoio-final | smol-final | wake | 30/30 | 1.505 [1.468, 1.554] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | tokio-final | echo64 | 30/30 | 0.143 [0.142, 0.146] | 0.0000 | 0.0050 (100) | BETTER | 1.029 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | spawn | 30/30 | 0.032 [0.032, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.130 [0.125, 0.134] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | wake | 30/30 | 1.504 [1.438, 1.572] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | smol-base | tokio-base | echo64 | 30/30 | 1.002 [0.970, 1.026] | 0.3657 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.029 | no | tie | tie |
| aws-unpinned | smol-base | tokio-base | spawn | 30/30 | 0.908 [0.892, 0.922] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-unpinned | smol-base | tokio-base | timer1ms | 30/30 | 0.124 [0.122, 0.129] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | smol-base | tokio-base | wake | 30/30 | 1.419 [1.316, 1.565] | 0.0000 | 0.0050 (100) | WORSE | 1.090 | yes | - | ranked WORSE |
| aws-unpinned | smol-final | smol-base | echo64 | 30/30 | 1.004 [0.987, 1.036] | 0.7840 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.029 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | spawn | 30/30 | 0.823 [0.791, 0.967] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | smol-base | timer1ms | 30/30 | 1.048 [0.996, 1.085] | 0.0160 | 0.2312 (100) | NO PRACTICAL DIFFERENCE | 1.067 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | wake | 30/30 | 0.653 [0.609, 0.671] | 0.0000 | 0.0050 (100) | BETTER | 1.090 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | echo64 | 30/30 | 0.995 [0.978, 1.021] | 0.4196 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.029 | no | tie | tie |
| aws-unpinned | smol-final | tokio-final | spawn | 30/30 | 0.817 [0.784, 0.962] | 0.0000 | 0.0050 (100) | BETTER | 1.031 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | timer1ms | 30/30 | 0.130 [0.126, 0.134] | 0.0000 | 0.0050 (100) | BETTER | 1.067 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | wake | 30/30 | 1.000 [0.953, 1.036] | 0.7033 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.090 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | echo64 | 30/30 | 1.012 [0.985, 1.036] | 0.9813 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.029 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | spawn | 30/30 | 0.915 [0.896, 0.933] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.031 | yes | - | not separated |
| aws-unpinned | tokio-final | tokio-base | timer1ms | 30/30 | 1.000 [0.994, 1.013] | 0.5219 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.067 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | wake | 30/30 | 0.927 [0.849, 1.006] | 0.0943 | 1.0000 (100) | INCONCLUSIVE | 1.090 | no | tie | tie |

## host-2

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | glommio-base | echo64 | 30/30 | 0.415 [0.413, 0.430] | 0.0000 | 0.0050 (100) | BETTER | 1.015 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | spawn | 30/30 | 47.831 [47.539, 48.489] | 0.0000 | 0.0050 (100) | WORSE | 1.062 | yes | - | ranked WORSE |
| aws-pinned | compio-base | glommio-base | timer1ms | 30/30 | 0.482 [0.452, 0.530] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-base | glommio-base | wake | 30/30 | 0.544 [0.527, 0.557] | 0.0000 | 0.0050 (100) | BETTER | 1.033 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | echo64 | 30/30 | 1.076 [1.071, 1.091] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.015 | yes | - | tie |
| aws-pinned | compio-base | monoio-base | spawn | 30/30 | 16.960 [16.849, 17.254] | 0.0000 | 0.0050 (100) | WORSE | 1.062 | yes | - | ranked WORSE |
| aws-pinned | compio-base | monoio-base | timer1ms | 30/30 | 0.006 [0.006, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-base | monoio-base | wake | 30/30 | 0.938 [0.912, 0.973] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.033 | yes | - | tie |
| aws-pinned | compio-base | smol-base | echo64 | 30/30 | 0.339 [0.334, 0.346] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | spawn | 30/30 | 0.589 [0.579, 0.595] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | timer1ms | 30/30 | 0.609 [0.571, 0.676] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-base | smol-base | wake | 30/30 | 0.977 [0.948, 1.011] | 0.4035 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.033 | no | tie | tie |
| aws-pinned | compio-base | tokio-base | echo64 | 30/30 | 0.387 [0.382, 0.393] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | spawn | 30/30 | 0.535 [0.527, 0.545] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | timer1ms | 30/30 | 0.005 [0.005, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-base | tokio-base | wake | 30/30 | 1.402 [1.356, 1.441] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | compio-final | compio-base | echo64 | 30/30 | 1.004 [0.990, 1.013] | 0.6779 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.015 | no | tie | tie |
| aws-pinned | compio-final | compio-base | spawn | 30/30 | 0.061 [0.059, 0.061] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | compio-final | compio-base | timer1ms | 30/30 | 1.013 [0.914, 1.094] | 0.5829 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.109 | no | tie | tie |
| aws-pinned | compio-final | compio-base | wake | 30/30 | 0.950 [0.916, 0.986] | 0.0001 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.033 | yes | - | tie |
| aws-pinned | compio-final | glommio-final | echo64 | 30/30 | 0.415 [0.412, 0.427] | 0.0000 | 0.0050 (100) | BETTER | 1.015 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | spawn | 30/30 | 2.899 [2.814, 2.943] | 0.0000 | 0.0050 (100) | WORSE | 1.062 | yes | - | ranked WORSE |
| aws-pinned | compio-final | glommio-final | timer1ms | 30/30 | 0.481 [0.446, 0.514] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-final | glommio-final | wake | 30/30 | 0.980 [0.952, 1.009] | 0.3822 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.033 | no | tie | tie |
| aws-pinned | compio-final | monoio-final | echo64 | 30/30 | 1.076 [1.064, 1.088] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.015 | yes | - | tie |
| aws-pinned | compio-final | monoio-final | spawn | 30/30 | 1.008 [0.977, 1.032] | 0.9487 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.062 | no | tie | tie |
| aws-pinned | compio-final | monoio-final | timer1ms | 30/30 | 0.919 [0.839, 1.003] | 0.0003 | 0.0051 (100) | INCONCLUSIVE | 1.109 | no | tie | tie |
| aws-pinned | compio-final | monoio-final | wake | 30/30 | 0.961 [0.926, 0.994] | 0.0002 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.033 | yes | - | tie |
| aws-pinned | compio-final | smol-final | echo64 | 30/30 | 0.341 [0.338, 0.348] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | spawn | 30/30 | 0.045 [0.043, 0.045] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | timer1ms | 30/30 | 0.648 [0.590, 0.703] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-final | smol-final | wake | 30/30 | 1.466 [1.411, 1.518] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | compio-final | tokio-final | echo64 | 30/30 | 0.387 [0.384, 0.394] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | spawn | 30/30 | 0.037 [0.036, 0.037] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | timer1ms | 30/30 | 0.005 [0.005, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | compio-final | tokio-final | wake | 30/30 | 1.343 [1.300, 1.412] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | echo64 | 30/30 | 2.590 [2.506, 2.608] | 0.0000 | 0.0050 (100) | WORSE | 1.015 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | monoio-base | spawn | 30/30 | 0.355 [0.351, 0.360] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.012 [0.012, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | monoio-base | wake | 30/30 | 1.725 [1.701, 1.784] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | echo64 | 30/30 | 0.816 [0.788, 0.830] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | spawn | 30/30 | 0.012 [0.012, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | smol-base | timer1ms | 30/30 | 1.263 [1.197, 1.361] | 0.0000 | 0.0050 (100) | WORSE | 1.109 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | smol-base | wake | 30/30 | 1.796 [1.770, 1.854] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | glommio-base | tokio-base | echo64 | 30/30 | 0.932 [0.899, 0.940] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.030 | yes | - | not separated |
| aws-pinned | glommio-base | tokio-base | spawn | 30/30 | 0.011 [0.011, 0.011] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.011 [0.010, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | glommio-base | tokio-base | wake | 30/30 | 2.576 [2.515, 2.644] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | glommio-base | echo64 | 30/30 | 1.005 [0.982, 1.039] | 0.3011 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.015 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | spawn | 30/30 | 1.000 [0.989, 1.011] | 0.8246 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.062 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | timer1ms | 30/30 | 1.016 [0.958, 1.080] | 0.4219 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.109 | no | tie | tie |
| aws-pinned | glommio-final | glommio-base | wake | 30/30 | 0.528 [0.513, 0.535] | 0.0000 | 0.0050 (100) | BETTER | 1.033 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | echo64 | 30/30 | 2.594 [2.525, 2.613] | 0.0000 | 0.0050 (100) | WORSE | 1.015 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | spawn | 30/30 | 0.348 [0.342, 0.355] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | monoio-final | timer1ms | 30/30 | 1.912 [1.776, 2.051] | 0.0000 | 0.0050 (100) | WORSE | 1.109 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | monoio-final | wake | 30/30 | 0.981 [0.955, 1.006] | 0.0022 | 0.0337 (100) | NO PRACTICAL DIFFERENCE | 1.033 | no | tie | tie |
| aws-pinned | glommio-final | smol-final | echo64 | 30/30 | 0.822 [0.803, 0.835] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | spawn | 30/30 | 0.015 [0.015, 0.016] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | smol-final | timer1ms | 30/30 | 1.348 [1.249, 1.460] | 0.0000 | 0.0050 (100) | WORSE | 1.109 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | smol-final | wake | 30/30 | 1.497 [1.451, 1.540] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | glommio-final | tokio-final | echo64 | 30/30 | 0.933 [0.910, 0.946] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.030 | yes | - | tie |
| aws-pinned | glommio-final | tokio-final | spawn | 30/30 | 0.013 [0.012, 0.013] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.011 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | glommio-final | tokio-final | wake | 30/30 | 1.371 [1.333, 1.428] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | echo64 | 30/30 | 0.315 [0.310, 0.321] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | spawn | 30/30 | 0.035 [0.034, 0.035] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | smol-base | timer1ms | 30/30 | 105.012 [100.472, 109.724] | 0.0000 | 0.0050 (100) | WORSE | 1.109 | yes | - | ranked WORSE |
| aws-pinned | monoio-base | smol-base | wake | 30/30 | 1.041 [1.013, 1.069] | 0.0001 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.033 | yes | - | tie |
| aws-pinned | monoio-base | tokio-base | echo64 | 30/30 | 0.360 [0.354, 0.363] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | spawn | 30/30 | 0.032 [0.031, 0.032] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.904 [0.903, 0.905] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.109 | no | tie | tie |
| aws-pinned | monoio-base | tokio-base | wake | 30/30 | 1.493 [1.443, 1.520] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | monoio-base | echo64 | 30/30 | 1.004 [0.996, 1.016] | 0.0526 | 0.7371 (100) | NO PRACTICAL DIFFERENCE | 1.015 | no | tie | tie |
| aws-pinned | monoio-final | monoio-base | spawn | 30/30 | 1.020 [0.998, 1.040] | 0.0010 | 0.0160 (100) | NO PRACTICAL DIFFERENCE | 1.062 | no | tie | tie |
| aws-pinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.006 [0.006, 0.007] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | monoio-base | wake | 30/30 | 0.928 [0.906, 0.963] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.033 | yes | - | tie |
| aws-pinned | monoio-final | smol-final | echo64 | 30/30 | 0.317 [0.314, 0.323] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | spawn | 30/30 | 0.044 [0.043, 0.045] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | timer1ms | 30/30 | 0.705 [0.639, 0.775] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | smol-final | wake | 30/30 | 1.526 [1.471, 1.582] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | monoio-final | tokio-final | echo64 | 30/30 | 0.360 [0.356, 0.366] | 0.0000 | 0.0050 (100) | BETTER | 1.030 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | spawn | 30/30 | 0.036 [0.036, 0.037] | 0.0000 | 0.0050 (100) | BETTER | 1.062 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.006 [0.006, 0.006] | 0.0000 | 0.0050 (100) | BETTER | 1.109 | yes | - | ranked BETTER |
| aws-pinned | monoio-final | tokio-final | wake | 30/30 | 1.397 [1.354, 1.467] | 0.0000 | 0.0050 (100) | WORSE | 1.033 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | echo64 | 30/30 | 1.141 [1.116, 1.162] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | smol-base | tokio-base | spawn | 30/30 | 0.908 [0.894, 0.931] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.026 | yes | - | not separated |
| aws-pinned | smol-base | tokio-base | timer1ms | 30/30 | 0.009 [0.008, 0.009] | 0.0000 | 0.0050 (100) | BETTER | 1.078 | yes | - | ranked BETTER |
| aws-pinned | smol-base | tokio-base | wake | 30/30 | 1.434 [1.385, 1.462] | 0.0000 | 0.0050 (100) | WORSE | 1.026 | yes | - | ranked WORSE |
| aws-pinned | smol-final | smol-base | echo64 | 30/30 | 0.998 [0.975, 1.018] | 0.1067 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.030 | no | tie | tie |
| aws-pinned | smol-final | smol-base | spawn | 30/30 | 0.796 [0.779, 0.805] | 0.0000 | 0.0050 (100) | BETTER | 1.026 | yes | - | ranked BETTER |
| aws-pinned | smol-final | smol-base | timer1ms | 30/30 | 0.952 [0.883, 1.046] | 0.0913 | 1.0000 (100) | INCONCLUSIVE | 1.078 | no | tie | tie |
| aws-pinned | smol-final | smol-base | wake | 30/30 | 0.633 [0.615, 0.657] | 0.0000 | 0.0050 (100) | BETTER | 1.026 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | echo64 | 30/30 | 1.134 [1.115, 1.153] | 0.0000 | 0.0050 (100) | WORSE | 1.030 | yes | - | ranked WORSE |
| aws-pinned | smol-final | tokio-final | spawn | 30/30 | 0.818 [0.805, 0.830] | 0.0000 | 0.0050 (100) | BETTER | 1.026 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | timer1ms | 30/30 | 0.008 [0.008, 0.009] | 0.0000 | 0.0050 (100) | BETTER | 1.078 | yes | - | ranked BETTER |
| aws-pinned | smol-final | tokio-final | wake | 30/30 | 0.916 [0.886, 0.962] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.026 | yes | - | not separated |
| aws-pinned | tokio-final | tokio-base | echo64 | 30/30 | 1.005 [0.984, 1.015] | 0.4953 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.030 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | spawn | 30/30 | 0.884 [0.867, 0.901] | 0.0000 | 0.0050 (100) | BETTER | 1.026 | yes | - | ranked BETTER |
| aws-pinned | tokio-final | tokio-base | timer1ms | 30/30 | 1.000 [0.998, 1.001] | 0.6160 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.078 | no | tie | tie |
| aws-pinned | tokio-final | tokio-base | wake | 30/30 | 0.992 [0.946, 1.018] | 0.1421 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.026 | no | tie | tie |
| aws-unpinned | compio-base | glommio-base | echo64 | 30/30 | 0.430 [0.425, 0.432] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | glommio-base | spawn | 30/30 | 46.056 [44.865, 46.580] | 0.0000 | 0.0050 (100) | WORSE | 1.032 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | glommio-base | timer1ms | 30/30 | 0.945 [0.875, 0.961] | 0.0064 | 0.1483 (100) | INCONCLUSIVE | 1.166 | no | tie | not separated |
| aws-unpinned | compio-base | glommio-base | wake | 30/30 | 0.607 [0.581, 0.624] | 0.0000 | 0.0050 (100) | BETTER | 1.048 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | echo64 | 30/30 | 1.077 [1.072, 1.081] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | compio-base | monoio-base | spawn | 30/30 | 16.731 [16.279, 16.832] | 0.0000 | 0.0050 (100) | WORSE | 1.032 | yes | - | ranked WORSE |
| aws-unpinned | compio-base | monoio-base | timer1ms | 30/30 | 0.171 [0.163, 0.176] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | monoio-base | wake | 30/30 | 0.905 [0.762, 0.948] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.048 | yes | - | not separated |
| aws-unpinned | compio-base | smol-base | echo64 | 30/30 | 0.158 [0.155, 0.163] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | spawn | 30/30 | 0.532 [0.516, 0.536] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | smol-base | timer1ms | 30/30 | 1.003 [0.946, 1.131] | 0.8166 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | compio-base | smol-base | wake | 30/30 | 0.946 [0.813, 0.993] | 0.0005 | 0.0130 (100) | SIGNIFICANT, BELOW MARGIN | 1.176 | no | tie | tie |
| aws-unpinned | compio-base | tokio-base | echo64 | 30/30 | 0.154 [0.152, 0.159] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | spawn | 30/30 | 0.480 [0.464, 0.483] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | timer1ms | 30/30 | 0.128 [0.122, 0.135] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | compio-base | tokio-base | wake | 30/30 | 1.325 [1.251, 1.414] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | compio-base | echo64 | 30/30 | 1.001 [0.996, 1.004] | 0.7442 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | spawn | 30/30 | 0.061 [0.060, 0.062] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | compio-base | timer1ms | 30/30 | 0.946 [0.866, 1.025] | 0.4933 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | compio-final | compio-base | wake | 30/30 | 0.960 [0.929, 1.003] | 0.0038 | 0.0912 (100) | NO PRACTICAL DIFFERENCE | 1.048 | no | tie | not separated |
| aws-unpinned | compio-final | glommio-final | echo64 | 30/30 | 0.429 [0.424, 0.431] | 0.0000 | 0.0050 (100) | BETTER | 1.005 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | glommio-final | spawn | 30/30 | 2.818 [2.778, 2.841] | 0.0000 | 0.0050 (100) | WORSE | 1.032 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | glommio-final | timer1ms | 30/30 | 0.920 [0.827, 1.033] | 0.0015 | 0.0387 (100) | INCONCLUSIVE | 1.166 | no | tie | not separated |
| aws-unpinned | compio-final | glommio-final | wake | 30/30 | 1.088 [1.065, 1.113] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.048 | yes | - | not separated |
| aws-unpinned | compio-final | monoio-final | echo64 | 30/30 | 1.081 [1.077, 1.083] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.005 | yes | - | tie |
| aws-unpinned | compio-final | monoio-final | spawn | 30/30 | 1.016 [1.000, 1.025] | 0.0004 | 0.0121 (100) | NO PRACTICAL DIFFERENCE | 1.032 | no | tie | tie |
| aws-unpinned | compio-final | monoio-final | timer1ms | 30/30 | 0.965 [0.883, 1.107] | 0.4106 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | compio-final | monoio-final | wake | 30/30 | 0.930 [0.906, 0.957] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.048 | yes | - | tie |
| aws-unpinned | compio-final | smol-final | echo64 | 30/30 | 0.155 [0.153, 0.164] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | spawn | 30/30 | 0.040 [0.039, 0.040] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | smol-final | timer1ms | 30/30 | 0.962 [0.871, 1.074] | 0.2640 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | compio-final | smol-final | wake | 30/30 | 1.372 [1.340, 1.402] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | compio-final | tokio-final | echo64 | 30/30 | 0.152 [0.151, 0.155] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | spawn | 30/30 | 0.032 [0.032, 0.033] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | timer1ms | 30/30 | 0.122 [0.110, 0.130] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | compio-final | tokio-final | wake | 30/30 | 1.366 [1.323, 1.403] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | echo64 | 30/30 | 2.505 [2.496, 2.530] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | monoio-base | spawn | 30/30 | 0.363 [0.359, 0.365] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | timer1ms | 30/30 | 0.181 [0.179, 0.190] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | monoio-base | wake | 30/30 | 1.492 [1.278, 1.549] | 0.0000 | 0.0050 (100) | WORSE | 1.048 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | smol-base | echo64 | 30/30 | 0.367 [0.362, 0.381] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | spawn | 30/30 | 0.012 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | smol-base | timer1ms | 30/30 | 1.062 [1.022, 1.203] | 0.0119 | 0.2499 (100) | INCONCLUSIVE | 1.166 | no | tie | not separated |
| aws-unpinned | glommio-base | smol-base | wake | 30/30 | 1.559 [1.338, 1.623] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | glommio-base | tokio-base | echo64 | 30/30 | 0.359 [0.353, 0.369] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | spawn | 30/30 | 0.010 [0.010, 0.010] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | timer1ms | 30/30 | 0.136 [0.134, 0.147] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | glommio-base | tokio-base | wake | 30/30 | 2.183 [2.104, 2.319] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | glommio-base | echo64 | 30/30 | 1.002 [0.992, 1.014] | 0.5895 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | spawn | 30/30 | 0.989 [0.989, 1.000] | 0.0000 | 0.0050 (100) | NO PRACTICAL DIFFERENCE | 1.032 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | timer1ms | 30/30 | 0.971 [0.856, 1.038] | 0.4201 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | glommio-final | glommio-base | wake | 30/30 | 0.536 [0.524, 0.542] | 0.0000 | 0.0050 (100) | BETTER | 1.048 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | echo64 | 30/30 | 2.519 [2.510, 2.545] | 0.0000 | 0.0050 (100) | WORSE | 1.005 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | monoio-final | spawn | 30/30 | 0.361 [0.359, 0.362] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | monoio-final | timer1ms | 30/30 | 1.049 [0.953, 1.224] | 0.0225 | 0.4510 (100) | INCONCLUSIVE | 1.166 | no | tie | not separated |
| aws-unpinned | glommio-final | monoio-final | wake | 30/30 | 0.855 [0.835, 0.879] | 0.0000 | 0.0050 (100) | BETTER | 1.048 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | echo64 | 30/30 | 0.362 [0.358, 0.383] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | spawn | 30/30 | 0.014 [0.014, 0.014] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | smol-final | timer1ms | 30/30 | 1.046 [0.945, 1.205] | 0.0427 | 0.7686 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | glommio-final | smol-final | wake | 30/30 | 1.261 [1.233, 1.286] | 0.0004 | 0.0112 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | glommio-final | tokio-final | echo64 | 30/30 | 0.355 [0.352, 0.364] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | spawn | 30/30 | 0.011 [0.011, 0.012] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | timer1ms | 30/30 | 0.133 [0.119, 0.142] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | glommio-final | tokio-final | wake | 30/30 | 1.256 [1.218, 1.287] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | echo64 | 30/30 | 0.146 [0.144, 0.152] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | spawn | 30/30 | 0.032 [0.031, 0.032] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | smol-base | timer1ms | 30/30 | 5.869 [5.627, 6.600] | 0.0000 | 0.0050 (100) | WORSE | 1.166 | yes | - | ranked WORSE |
| aws-unpinned | monoio-base | smol-base | wake | 30/30 | 1.045 [0.911, 1.238] | 0.0777 | 1.0000 (100) | INCONCLUSIVE | 1.176 | no | tie | not separated |
| aws-unpinned | monoio-base | tokio-base | echo64 | 30/30 | 0.143 [0.141, 0.147] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | spawn | 30/30 | 0.029 [0.028, 0.029] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | timer1ms | 30/30 | 0.750 [0.730, 0.786] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | monoio-base | tokio-base | wake | 30/30 | 1.464 [1.386, 1.754] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | monoio-base | echo64 | 30/30 | 0.997 [0.994, 1.000] | 0.0105 | 0.2310 (100) | NO PRACTICAL DIFFERENCE | 1.005 | no | tie | tie |
| aws-unpinned | monoio-final | monoio-base | spawn | 30/30 | 0.996 [0.992, 1.002] | 0.6646 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.032 | no | tie | tie |
| aws-unpinned | monoio-final | monoio-base | timer1ms | 30/30 | 0.167 [0.148, 0.175] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | monoio-base | wake | 30/30 | 0.934 [0.795, 0.973] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.048 | yes | - | not separated |
| aws-unpinned | monoio-final | smol-final | echo64 | 30/30 | 0.144 [0.142, 0.151] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | spawn | 30/30 | 0.039 [0.039, 0.040] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | smol-final | timer1ms | 30/30 | 0.997 [0.868, 1.117] | 0.7697 | 1.0000 (100) | INCONCLUSIVE | 1.166 | no | tie | tie |
| aws-unpinned | monoio-final | smol-final | wake | 30/30 | 1.475 [1.432, 1.508] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | monoio-final | tokio-final | echo64 | 30/30 | 0.141 [0.140, 0.143] | 0.0000 | 0.0050 (100) | BETTER | 1.065 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | spawn | 30/30 | 0.032 [0.031, 0.032] | 0.0000 | 0.0050 (100) | BETTER | 1.032 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | timer1ms | 30/30 | 0.126 [0.111, 0.132] | 0.0000 | 0.0050 (100) | BETTER | 1.166 | yes | - | ranked BETTER |
| aws-unpinned | monoio-final | tokio-final | wake | 30/30 | 1.469 [1.414, 1.512] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | smol-base | tokio-base | echo64 | 30/30 | 0.980 [0.943, 1.007] | 0.4656 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.065 | no | tie | tie |
| aws-unpinned | smol-base | tokio-base | spawn | 30/30 | 0.903 [0.887, 0.914] | 0.0000 | 0.0050 (100) | SIGNIFICANT, BELOW MARGIN | 1.012 | yes | - | not separated |
| aws-unpinned | smol-base | tokio-base | timer1ms | 30/30 | 0.128 [0.114, 0.136] | 0.0000 | 0.0050 (100) | BETTER | 1.117 | yes | - | ranked BETTER |
| aws-unpinned | smol-base | tokio-base | wake | 30/30 | 1.401 [1.325, 1.632] | 0.0000 | 0.0050 (100) | WORSE | 1.176 | yes | - | ranked WORSE |
| aws-unpinned | smol-final | smol-base | echo64 | 30/30 | 1.016 [0.962, 1.052] | 0.9016 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.065 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | spawn | 30/30 | 0.807 [0.795, 0.818] | 0.0000 | 0.0050 (100) | BETTER | 1.012 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | smol-base | timer1ms | 30/30 | 0.986 [0.883, 1.126] | 0.9531 | 1.0000 (100) | INCONCLUSIVE | 1.117 | no | tie | tie |
| aws-unpinned | smol-final | smol-base | wake | 30/30 | 0.662 [0.568, 0.690] | 0.0000 | 0.0050 (100) | BETTER | 1.176 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | echo64 | 30/30 | 0.981 [0.932, 1.004] | 0.3088 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.065 | no | tie | tie |
| aws-unpinned | smol-final | tokio-final | spawn | 30/30 | 0.810 [0.796, 0.823] | 0.0000 | 0.0050 (100) | BETTER | 1.012 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | timer1ms | 30/30 | 0.127 [0.113, 0.135] | 0.0000 | 0.0050 (100) | BETTER | 1.117 | yes | - | ranked BETTER |
| aws-unpinned | smol-final | tokio-final | wake | 30/30 | 0.996 [0.967, 1.023] | 0.1739 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.176 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | echo64 | 30/30 | 1.016 [0.987, 1.043] | 0.5871 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.065 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | spawn | 30/30 | 0.900 [0.883, 0.915] | 0.0000 | 0.0050 (100) | BETTER | 1.012 | yes | - | not separated |
| aws-unpinned | tokio-final | tokio-base | timer1ms | 30/30 | 0.994 [0.965, 1.051] | 0.6321 | 1.0000 (100) | NO PRACTICAL DIFFERENCE | 1.117 | no | tie | tie |
| aws-unpinned | tokio-final | tokio-base | wake | 30/30 | 0.931 [0.892, 0.995] | 0.0388 | 0.7381 (100) | INCONCLUSIVE | 1.176 | no | tie | tie |

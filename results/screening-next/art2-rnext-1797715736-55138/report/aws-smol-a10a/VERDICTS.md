# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a | smol-aa | smol-base | echo64 | 10/10 | 0.995 [0.983, 1.014] | 0.9681 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | spawn | 10/10 | 0.999 [0.975, 1.026] | 0.8818 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | timer1ms | 10/10 | 1.005 [0.990, 1.020] | 0.5308 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | wake | 10/10 | 1.015 [0.875, 1.262] | 0.6209 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final | smol-base | echo64 | 10/10 | 0.999 [0.969, 1.019] | 0.4697 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final | smol-base | spawn | 10/10 | 0.793 [0.770, 0.940] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final | smol-base | timer1ms | 10/10 | 0.971 [0.956, 0.998] | 0.0115 | 0.2757 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final | smol-base | wake | 10/10 | 0.649 [0.558, 0.821] | 0.0034 | 0.0881 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-knobpath | smol-base | echo64 | 10/10 | 1.003 [0.976, 1.024] | 0.8908 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-base | spawn | 10/10 | 0.778 [0.763, 0.860] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.994 [0.955, 1.008] | 0.0718 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-base | wake | 10/10 | 0.632 [0.546, 0.714] | 0.0002 | 0.0045 (56) | BETTER |
| aws-smol-a10a | smol-final-knobpath | smol-final | echo64 | 10/10 | 1.004 [0.976, 1.037] | 0.5310 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-final | spawn | 10/10 | 0.981 [0.827, 1.072] | 0.5515 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.023 [0.977, 1.041] | 0.6523 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-final | wake | 10/10 | 0.974 [0.755, 1.052] | 0.3438 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | echo64 | 10/10 | 1.001 [0.991, 1.019] | 0.4940 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | spawn | 10/10 | 0.816 [0.792, 0.969] | 0.0004 | 0.0102 (56) | BETTER |
| aws-smol-a10a | smol-final-mimalloc | smol-base | timer1ms | 10/10 | 1.006 [0.988, 1.020] | 0.9455 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | wake | 10/10 | 0.655 [0.562, 0.746] | 0.0001 | 0.0038 (56) | BETTER |
| aws-smol-a10a | smol-final-mimalloc | smol-final | echo64 | 10/10 | 1.003 [0.994, 1.033] | 0.1852 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | spawn | 10/10 | 1.029 [0.865, 1.220] | 0.5300 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | timer1ms | 10/10 | 1.036 [1.008, 1.053] | 0.0285 | 0.6558 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | wake | 10/10 | 1.009 [0.784, 1.061] | 0.4983 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-base | echo64 | 10/10 | 1.001 [0.954, 1.024] | 0.5021 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-base | spawn | 10/10 | 0.794 [0.769, 0.862] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-slack1 | smol-base | timer1ms | 10/10 | 0.983 [0.946, 1.013] | 0.0913 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-base | wake | 10/10 | 0.670 [0.574, 0.838] | 0.0068 | 0.1705 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-final | echo64 | 10/10 | 1.002 [0.952, 1.037] | 0.9093 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-final | spawn | 10/10 | 1.002 [0.841, 1.078] | 0.7324 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-final | timer1ms | 10/10 | 1.012 [0.970, 1.042] | 0.7523 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-final | wake | 10/10 | 1.031 [0.795, 1.341] | 0.5996 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | echo64 | 10/10 | 1.626 [1.611, 1.664] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | spawn | 10/10 | 5.915 [5.762, 6.050] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | timer1ms | 10/10 | 0.010 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-base | wake | 10/10 | 8.622 [7.486, 9.680] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | echo64 | 10/10 | 1.628 [1.616, 1.681] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | spawn | 10/10 | 7.459 [6.282, 7.611] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | timer1ms | 10/10 | 0.011 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-final | wake | 10/10 | 13.279 [10.415, 14.208] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | echo64 | 10/10 | 1.621 [1.608, 1.669] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | spawn | 10/10 | 7.604 [6.833, 7.674] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.010 [0.010, 0.011] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | wake | 10/10 | 13.635 [12.781, 14.529] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | echo64 | 10/10 | 1.417 [1.399, 1.449] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | spawn | 10/10 | 5.077 [4.940, 5.190] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | timer1ms | 10/10 | 0.229 [0.227, 0.233] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-base | wake | 10/10 | 7.059 [6.040, 8.092] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | echo64 | 10/10 | 1.419 [1.403, 1.465] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | spawn | 10/10 | 6.402 [5.385, 6.528] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | timer1ms | 10/10 | 0.236 [0.231, 0.240] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-final | wake | 10/10 | 10.872 [8.383, 11.352] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | echo64 | 10/10 | 1.413 [1.394, 1.453] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | spawn | 10/10 | 6.526 [5.890, 6.584] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | timer1ms | 10/10 | 0.231 [0.229, 0.240] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | wake | 10/10 | 11.163 [10.471, 11.493] | 0.0000 | 0.0006 (56) | WORSE |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a | smol-aa | smol-base | echo64 | 10/10 | 1.020 [0.996, 1.045] | 0.0459 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | spawn | 10/10 | 1.025 [0.975, 1.064] | 0.6103 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | timer1ms | 10/10 | 0.994 [0.963, 1.031] | 0.7995 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-aa | smol-base | wake | 10/10 | 0.971 [0.811, 1.142] | 0.3661 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final | smol-base | echo64 | 10/10 | 0.992 [0.973, 1.017] | 0.8135 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final | smol-base | spawn | 10/10 | 0.834 [0.791, 1.051] | 0.0159 | 0.4288 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final | smol-base | timer1ms | 10/10 | 0.997 [0.967, 1.010] | 0.4475 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final | smol-base | wake | 10/10 | 0.644 [0.540, 0.683] | 0.0001 | 0.0035 (56) | BETTER |
| aws-smol-a10a | smol-final-knobpath | smol-base | echo64 | 10/10 | 1.004 [0.984, 1.033] | 0.7033 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-base | spawn | 10/10 | 0.815 [0.777, 0.982] | 0.0036 | 0.1058 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-knobpath | smol-base | timer1ms | 10/10 | 0.998 [0.968, 1.028] | 0.9765 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-base | wake | 10/10 | 0.654 [0.548, 0.819] | 0.0029 | 0.0877 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-knobpath | smol-final | echo64 | 10/10 | 1.011 [0.990, 1.040] | 0.5800 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-final | spawn | 10/10 | 0.977 [0.772, 1.178] | 0.5730 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-knobpath | smol-final | timer1ms | 10/10 | 1.002 [0.992, 1.030] | 0.4415 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-knobpath | smol-final | wake | 10/10 | 1.015 [0.964, 1.381] | 0.5169 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | echo64 | 10/10 | 1.005 [0.991, 1.044] | 0.3533 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | spawn | 10/10 | 0.825 [0.785, 1.042] | 0.0097 | 0.2719 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | timer1ms | 10/10 | 0.996 [0.966, 1.030] | 0.8669 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-base | wake | 10/10 | 0.675 [0.565, 0.977] | 0.0188 | 0.4900 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | echo64 | 10/10 | 1.013 [0.992, 1.050] | 0.2942 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | spawn | 10/10 | 0.989 [0.792, 1.233] | 0.8601 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | timer1ms | 10/10 | 0.999 [0.991, 1.034] | 0.5421 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-mimalloc | smol-final | wake | 10/10 | 1.048 [1.003, 1.619] | 0.1449 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-base | echo64 | 10/10 | 1.003 [0.931, 1.036] | 0.5328 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-base | spawn | 10/10 | 0.829 [0.786, 1.060] | 0.0234 | 0.5846 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-base | timer1ms | 10/10 | 0.995 [0.964, 1.009] | 0.1439 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-base | wake | 10/10 | 0.648 [0.541, 0.715] | 0.0002 | 0.0067 (56) | BETTER |
| aws-smol-a10a | smol-final-slack1 | smol-final | echo64 | 10/10 | 1.011 [0.935, 1.044] | 0.6157 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-final | spawn | 10/10 | 0.994 [0.792, 1.279] | 0.9704 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-slack1 | smol-final | timer1ms | 10/10 | 0.998 [0.989, 1.010] | 0.6549 | 1.0000 (56) | NO PRACTICAL DIFFERENCE |
| aws-smol-a10a | smol-final-slack1 | smol-final | wake | 10/10 | 1.006 [0.949, 1.119] | 0.8698 | 1.0000 (56) | INCONCLUSIVE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | echo64 | 10/10 | 1.772 [1.757, 1.812] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | spawn | 10/10 | 6.184 [5.944, 6.339] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-base | timer1ms | 10/10 | 0.009 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-base | wake | 10/10 | 8.329 [6.979, 8.755] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | echo64 | 10/10 | 1.786 [1.758, 1.819] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | spawn | 10/10 | 7.414 [5.906, 7.691] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final | timer1ms | 10/10 | 0.010 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-final | wake | 10/10 | 12.932 [12.454, 13.367] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | echo64 | 10/10 | 1.766 [1.727, 1.801] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | spawn | 10/10 | 7.586 [6.327, 7.826] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | timer1ms | 10/10 | 0.009 [0.009, 0.010] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spin1000 | smol-final-knobpath | wake | 10/10 | 12.746 [9.315, 13.310] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | echo64 | 10/10 | 1.555 [1.537, 1.587] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | spawn | 10/10 | 5.288 [5.077, 5.403] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-base | timer1ms | 10/10 | 0.203 [0.197, 0.205] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-base | wake | 10/10 | 6.933 [5.806, 7.239] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | echo64 | 10/10 | 1.567 [1.536, 1.595] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | spawn | 10/10 | 6.340 [5.044, 6.549] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final | timer1ms | 10/10 | 0.204 [0.202, 0.206] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-final | wake | 10/10 | 10.765 [10.356, 11.045] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | echo64 | 10/10 | 1.550 [1.511, 1.577] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | spawn | 10/10 | 6.487 [5.420, 6.679] | 0.0000 | 0.0006 (56) | WORSE |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | timer1ms | 10/10 | 0.204 [0.198, 0.205] | 0.0000 | 0.0006 (56) | BETTER |
| aws-smol-a10a | smol-final-spinforever | smol-final-knobpath | wake | 10/10 | 10.610 [7.850, 11.033] | 0.0000 | 0.0006 (56) | WORSE |

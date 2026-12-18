# Round-3 percentiles per host: 2 hosts

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.

## host-0: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=4a0591b08637f9256c5e0be87ff2f1b9b7ed6c03 index_sha256=508af3654ea2 seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | tokio-base | spawn | ok | 6.8 [6.8, 7.0] | 7.7 [7.6, 7.8] | 11.6 [11.5, 12.0] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.8 [2.7, 2.8] | 2.9 [2.9, 3.0] | 4.8 [4.0, 5.9] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1061.9 [1060.9, 1061.9] | 1115.1 [1115.1, 1115.6] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 12.3 [12.1, 12.5] | 13.3 [13.2, 13.5] | 21.2 [21.0, 21.4] | baseline |
| aws-pinned | tokio-all | spawn | ok | 0.5 [0.5, 0.5] | 0.5 [0.5, 0.5] | 0.6 [0.6, 0.6] | -93.5% |
| aws-pinned | tokio-all | wake | ok | 3.2 [3.2, 3.3] | 3.4 [3.4, 3.4] | 6.5 [6.4, 6.6] | +16.1% |
| aws-pinned | tokio-all | timer1ms | ok | 1055.7 [1055.7, 1055.7] | 1110.0 [1109.5, 1110.0] | n/a (<100000 samples) | -0.5% |
| aws-pinned | tokio-all | echo64 | ok | 4.7 [4.4, 4.8] | 4.9 [4.5, 5.0] | 10.0 [9.6, 10.1] | -63.0% |
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.4 [4.4, 4.4] | 4.6 [4.6, 4.7] | baseline |
| aws-pinned | compio-base | wake | ok | 3.9 [3.7, 3.9] | 4.2 [4.1, 4.2] | 7.5 [7.4, 7.6] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 4.2 [4.2, 4.3] | 5.3 [5.0, 5.4] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.6 [5.3, 5.7] | 5.8 [5.8, 5.9] | 11.2 [11.1, 11.3] | baseline |
| aws-pinned | compio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.5 [4.5, 4.5] | -94.1% |
| aws-pinned | compio-all | wake | ok | 3.8 [3.7, 4.0] | 4.2 [4.1, 4.3] | 7.5 [7.4, 7.7] | +0.3% |
| aws-pinned | compio-all | timer1ms | ok | 4.2 [4.2, 4.3] | 5.2 [5.2, 5.3] | n/a (<100000 samples) | -0.9% |
| aws-pinned | compio-all | echo64 | ok | 5.7 [5.3, 5.7] | 5.8 [5.5, 5.9] | 11.2 [10.9, 11.3] | +0.0% |
| aws-pinned | smol-base | spawn | ok | 6.5 [6.4, 6.7] | 6.9 [6.8, 7.1] | 11.0 [10.9, 11.2] | baseline |
| aws-pinned | smol-base | wake | ok | 4.0 [3.9, 4.1] | 4.2 [4.1, 4.3] | 7.6 [7.4, 7.7] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 6.6 [6.6, 6.7] | 7.8 [7.6, 7.9] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 13.9 [13.7, 14.0] | 14.9 [14.8, 15.0] | 22.9 [22.7, 23.0] | baseline |
| aws-pinned | smol-all | spawn | ok | 5.3 [5.2, 5.4] | 5.6 [5.5, 5.7] | 9.6 [9.5, 9.7] | -19.4% |
| aws-pinned | smol-all | wake | ok | 2.6 [2.5, 2.7] | 2.7 [2.6, 2.8] | 3.8 [3.6, 4.8] | -34.6% |
| aws-pinned | smol-all | timer1ms | ok | 6.5 [6.4, 6.6] | 7.8 [7.5, 8.0] | n/a (<100000 samples) | +0.4% |
| aws-pinned | smol-all | echo64 | ok | 13.9 [13.8, 14.1] | 15.1 [14.9, 15.2] | 22.9 [22.6, 23.2] | +0.7% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.3 [4.1, 4.4] | 4.5 [4.3, 4.6] | 8.1 [7.8, 8.3] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.8 [1004.5, 1005.1] | 1008.6 [1008.6, 1009.2] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 5.3 [4.6, 5.3] | 5.4 [5.1, 5.5] | 10.6 [9.9, 10.7] | baseline |
| aws-pinned | monoio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +0.4% |
| aws-pinned | monoio-all | wake | ok | 4.1 [4.0, 4.2] | 4.3 [4.2, 4.4] | 7.8 [7.6, 8.0] | -5.2% |
| aws-pinned | monoio-all | timer1ms | ok | 4.6 [4.5, 4.7] | 5.6 [5.5, 5.8] | n/a (<100000 samples) | -99.4% |
| aws-pinned | monoio-all | echo64 | ok | 4.9 [4.6, 5.3] | 5.4 [4.8, 5.5] | 10.3 [9.9, 10.6] | -0.3% |
| aws-unpinned | tokio-base | spawn | ok | 7.2 [7.0, 7.4] | 8.3 [8.1, 8.5] | 14.6 [13.7, 15.7] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.8 [2.7, 3.0] | 3.3 [3.2, 4.3] | 6.3 [5.9, 6.4] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1287.7 [1157.1, 1334.3] | 1550.3 [1540.1, 1563.6] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 21.0 [20.8, 21.1] | 31.3 [30.6, 31.7] | 48.3 [45.4, 51.2] | baseline |
| aws-unpinned | tokio-all | spawn | ok | 0.5 [0.5, 0.5] | 0.6 [0.6, 0.6] | 0.7 [0.7, 0.7] | -93.1% |
| aws-unpinned | tokio-all | wake | ok | 3.5 [3.5, 3.6] | 3.8 [3.7, 4.0] | 7.3 [7.2, 7.5] | +16.3% |
| aws-unpinned | tokio-all | timer1ms | ok | 1083.4 [1082.4, 1085.4] | 1211.4 [1209.9, 1212.4] | n/a (<100000 samples) | -21.9% |
| aws-unpinned | tokio-all | echo64 | ok | 4.3 [4.2, 4.3] | 4.5 [4.5, 4.6] | 9.6 [9.3, 9.6] | -85.6% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.4 [4.3, 4.4] | 4.6 [4.6, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.1 [4.1, 4.3] | 4.6 [4.5, 5.1] | 8.7 [8.3, 18.5] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 24.9 [24.4, 25.2] | 152.7 [150.5, 155.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.9 [4.8, 4.9] | 5.1 [5.1, 5.1] | 10.5 [10.4, 10.5] | baseline |
| aws-unpinned | compio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.5 [4.5, 4.5] | -94.0% |
| aws-unpinned | compio-all | wake | ok | 4.1 [4.0, 4.2] | 4.7 [4.5, 5.0] | 10.8 [8.3, 14.7] | +2.0% |
| aws-unpinned | compio-all | timer1ms | ok | 24.3 [23.9, 25.0] | 154.3 [150.1, 156.4] | n/a (<100000 samples) | +1.0% |
| aws-unpinned | compio-all | echo64 | ok | 4.9 [4.7, 4.9] | 5.1 [5.1, 5.2] | 10.6 [10.4, 10.6] | +0.4% |
| aws-unpinned | smol-base | spawn | ok | 6.9 [6.7, 7.1] | 7.6 [7.5, 7.7] | 14.3 [12.8, 22.5] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.2 [3.6, 4.4] | 4.5 [3.8, 4.8] | 8.3 [7.3, 8.7] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 29.9 [29.6, 30.7] | 157.3 [156.9, 160.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 22.4 [10.0, 22.8] | 31.3 [27.8, 32.0] | 46.7 [37.9, 48.8] | baseline |
| aws-unpinned | smol-all | spawn | ok | 5.4 [5.3, 5.4] | 5.8 [5.7, 5.9] | 9.7 [9.6, 9.8] | -23.5% |
| aws-unpinned | smol-all | wake | ok | 2.8 [2.6, 2.8] | 3.0 [2.9, 3.5] | 5.8 [4.1, 5.9] | -33.6% |
| aws-unpinned | smol-all | timer1ms | ok | 30.8 [30.7, 30.9] | 157.4 [156.5, 161.4] | n/a (<100000 samples) | +0.0% |
| aws-unpinned | smol-all | echo64 | ok | 22.7 [10.0, 23.2] | 31.6 [28.5, 32.0] | 45.5 [38.7, 47.2] | +0.9% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.4 [4.4, 4.5] | 5.7 [4.7, 6.7] | 8.6 [8.4, 8.7] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1028.6 [1028.6, 1029.1] | 1159.2 [1157.1, 1161.2] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.5 [4.5, 4.5] | 4.8 [4.7, 4.8] | 9.9 [9.8, 10.0] | baseline |
| aws-unpinned | monoio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | +0.2% |
| aws-unpinned | monoio-all | wake | ok | 4.4 [4.4, 4.5] | 5.7 [4.7, 6.7] | 8.6 [8.4, 8.9] | +0.0% |
| aws-unpinned | monoio-all | timer1ms | ok | 28.8 [28.3, 29.1] | 156.6 [155.8, 159.0] | n/a (<100000 samples) | -86.5% |
| aws-unpinned | monoio-all | echo64 | ok | 4.5 [4.5, 4.6] | 4.8 [4.7, 4.8] | 9.9 [9.8, 10.0] | +0.3% |

## host-1: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=4a0591b08637f9256c5e0be87ff2f1b9b7ed6c03 index_sha256=508af3654ea2 seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | tokio-base | spawn | ok | 6.9 [6.8, 7.2] | 7.8 [7.7, 8.1] | 12.7 [12.6, 12.9] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.9 [2.8, 3.0] | 3.1 [2.9, 3.1] | 6.0 [5.6, 6.0] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1061.9 [1061.4, 1062.9] | 1116.2 [1115.1, 1116.7] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 12.3 [12.2, 12.4] | 13.5 [13.3, 13.6] | 21.4 [20.8, 21.6] | baseline |
| aws-pinned | tokio-all | spawn | ok | 0.5 [0.4, 0.5] | 0.5 [0.5, 0.5] | 0.6 [0.6, 0.7] | -93.7% |
| aws-pinned | tokio-all | wake | ok | 3.3 [3.1, 3.4] | 3.5 [3.4, 3.6] | 6.8 [6.7, 7.0] | +11.8% |
| aws-pinned | tokio-all | timer1ms | ok | 1055.7 [1055.7, 1056.3] | 1110.0 [1110.0, 1110.0] | n/a (<100000 samples) | -0.6% |
| aws-pinned | tokio-all | echo64 | ok | 4.7 [4.3, 4.7] | 4.9 [4.7, 4.9] | 10.5 [9.9, 10.6] | -63.3% |
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.4 [4.4, 4.4] | 4.7 [4.6, 4.7] | baseline |
| aws-pinned | compio-base | wake | ok | 3.9 [3.8, 4.0] | 4.3 [4.1, 4.4] | 8.1 [8.0, 8.4] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 4.3 [4.2, 4.4] | 6.1 [5.9, 6.3] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.6 [4.9, 5.6] | 5.8 [5.1, 5.8] | 12.0 [11.2, 12.1] | baseline |
| aws-pinned | compio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.5 [4.3, 4.6] | -94.1% |
| aws-pinned | compio-all | wake | ok | 3.8 [3.8, 4.1] | 4.2 [4.1, 4.4] | 8.0 [7.9, 8.3] | -1.7% |
| aws-pinned | compio-all | timer1ms | ok | 4.4 [4.2, 4.6] | 6.3 [5.8, 6.4] | n/a (<100000 samples) | +3.1% |
| aws-pinned | compio-all | echo64 | ok | 5.5 [4.9, 5.6] | 5.8 [5.5, 5.9] | 11.9 [11.2, 12.0] | +0.1% |
| aws-pinned | smol-base | spawn | ok | 6.7 [6.5, 6.8] | 7.1 [6.9, 7.3] | 12.1 [12.0, 12.3] | baseline |
| aws-pinned | smol-base | wake | ok | 4.0 [3.9, 4.1] | 4.2 [4.1, 4.3] | 8.2 [8.0, 8.3] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 7.0 [6.9, 7.4] | 9.7 [9.5, 10.2] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 14.0 [13.7, 14.2] | 15.2 [15.1, 15.5] | 23.0 [22.6, 23.7] | baseline |
| aws-pinned | smol-all | spawn | ok | 5.3 [5.1, 5.4] | 5.7 [5.5, 5.8] | 10.2 [10.0, 10.6] | -20.6% |
| aws-pinned | smol-all | wake | ok | 2.8 [2.6, 2.8] | 2.9 [2.8, 3.0] | 4.7 [3.9, 5.7] | -30.9% |
| aws-pinned | smol-all | timer1ms | ok | 6.8 [6.7, 7.1] | 9.3 [8.9, 9.9] | n/a (<100000 samples) | -4.1% |
| aws-pinned | smol-all | echo64 | ok | 13.9 [13.8, 14.0] | 15.1 [15.0, 15.2] | 23.1 [22.8, 23.2] | -0.7% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.3 [4.2, 4.3] | 4.5 [4.4, 4.6] | 8.7 [8.4, 8.8] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1005.1 [1005.1, 1005.6] | 1009.2 [1009.2, 1009.7] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.8 [4.5, 5.3] | 5.1 [4.8, 5.4] | 10.6 [10.3, 11.3] | baseline |
| aws-pinned | monoio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +1.0% |
| aws-pinned | monoio-all | wake | ok | 4.2 [4.0, 4.3] | 4.4 [4.2, 4.5] | 8.5 [8.3, 8.7] | -1.5% |
| aws-pinned | monoio-all | timer1ms | ok | 4.8 [4.8, 5.0] | 6.7 [6.5, 6.9] | n/a (<100000 samples) | -99.3% |
| aws-pinned | monoio-all | echo64 | ok | 4.7 [4.6, 5.2] | 5.0 [4.8, 5.4] | 10.6 [10.2, 11.3] | -1.5% |
| aws-unpinned | tokio-base | spawn | ok | 7.1 [7.1, 7.4] | 8.5 [8.3, 8.7] | 15.3 [14.6, 15.7] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.8 [2.7, 2.9] | 3.1 [3.1, 3.6] | 6.3 [6.2, 6.9] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1313.8 [1211.4, 1339.9] | 1549.3 [1524.2, 1581.1] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 21.1 [20.8, 21.2] | 31.4 [30.6, 31.8] | 42.2 [39.8, 44.4] | baseline |
| aws-unpinned | tokio-all | spawn | ok | 0.5 [0.5, 0.5] | 0.6 [0.6, 0.6] | 0.7 [0.7, 0.7] | -93.4% |
| aws-unpinned | tokio-all | wake | ok | 3.4 [3.4, 3.4] | 3.8 [3.7, 4.4] | 7.8 [7.6, 9.9] | +19.3% |
| aws-unpinned | tokio-all | timer1ms | ok | 1084.9 [1082.4, 1087.5] | 1208.3 [1200.1, 1224.7] | n/a (<100000 samples) | -22.0% |
| aws-unpinned | tokio-all | echo64 | ok | 4.0 [4.0, 4.2] | 4.5 [4.4, 4.5] | 9.7 [9.6, 9.9] | -85.8% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.1] | 4.6 [4.5, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.0 [3.8, 4.1] | 4.7 [4.5, 4.9] | 9.2 [8.8, 13.2] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 23.8 [23.6, 24.1] | 146.9 [146.3, 156.5] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.5 [4.5, 4.6] | 5.1 [5.0, 5.1] | 10.9 [10.7, 11.1] | baseline |
| aws-unpinned | compio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.3 [4.2, 4.4] | -93.8% |
| aws-unpinned | compio-all | wake | ok | 4.1 [4.0, 4.2] | 4.6 [4.5, 4.8] | 9.2 [9.0, 14.3] | -1.4% |
| aws-unpinned | compio-all | timer1ms | ok | 23.7 [23.5, 24.5] | 151.6 [145.3, 174.3] | n/a (<100000 samples) | +3.2% |
| aws-unpinned | compio-all | echo64 | ok | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.9 [10.8, 11.0] | +0.1% |
| aws-unpinned | smol-base | spawn | ok | 6.8 [6.6, 7.0] | 7.6 [7.6, 7.9] | 14.2 [13.0, 17.1] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.0 [3.4, 4.2] | 4.8 [4.4, 6.1] | 8.8 [8.0, 10.3] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 28.7 [28.5, 29.6] | 153.1 [150.9, 171.6] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 23.0 [22.0, 23.1] | 31.6 [30.5, 32.8] | 44.9 [42.1, 47.1] | baseline |
| aws-unpinned | smol-all | spawn | ok | 5.2 [4.6, 5.5] | 6.2 [5.8, 7.7] | 11.0 [10.7, 18.8] | -18.5% |
| aws-unpinned | smol-all | wake | ok | 2.8 [2.7, 2.8] | 3.0 [2.9, 3.0] | 5.4 [5.0, 5.8] | -37.9% |
| aws-unpinned | smol-all | timer1ms | ok | 28.1 [27.6, 29.4] | 152.8 [145.3, 166.4] | n/a (<100000 samples) | -0.2% |
| aws-unpinned | smol-all | echo64 | ok | 23.3 [16.2, 23.5] | 32.0 [30.5, 32.4] | 42.0 [39.8, 44.6] | +1.1% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.4 [4.2, 4.4] | 5.7 [4.8, 6.3] | 9.3 [9.0, 9.6] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1029.9 [1029.1, 1034.5] | 1155.1 [1151.0, 1175.6] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.3 [4.2, 4.3] | 4.7 [4.7, 4.8] | 10.1 [10.0, 10.3] | baseline |
| aws-unpinned | monoio-all | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | -0.6% |
| aws-unpinned | monoio-all | wake | ok | 4.3 [4.2, 4.4] | 5.1 [4.6, 5.8] | 9.4 [8.6, 9.5] | -10.8% |
| aws-unpinned | monoio-all | timer1ms | ok | 27.7 [27.4, 28.4] | 151.7 [145.3, 160.6] | n/a (<100000 samples) | -86.9% |
| aws-unpinned | monoio-all | echo64 | ok | 4.3 [4.2, 4.3] | 4.7 [4.7, 4.8] | 10.1 [10.0, 10.3] | +0.3% |

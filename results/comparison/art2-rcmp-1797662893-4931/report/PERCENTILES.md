# Comparison percentiles per host: 3 hosts

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.

## host-0: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=30f7295e0739b63b27c38fd9cf95423e29babb79 index_sha256=7a0156531b88 seed=20261211 reps_expected=30 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 6.5 [6.5, 6.5] | baseline |
| aws-pinned | compio-base | wake | ok | 3.6 [3.5, 3.6] | 4.0 [4.0, 4.1] | 6.9 [6.9, 7.0] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.7 [3.7, 3.7] | 5.0 [5.0, 5.0] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.0 [4.9, 5.0] | 5.8 [5.8, 5.8] | 10.2 [10.1, 10.2] | baseline |
| aws-pinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.1] | -93.9% |
| aws-pinned | compio-final | wake | ok | 3.5 [3.4, 3.5] | 3.9 [3.8, 4.0] | 6.7 [6.6, 6.8] | -3.4% |
| aws-pinned | compio-final | timer1ms | ok | 3.6 [3.6, 3.6] | 4.9 [4.9, 5.0] | n/a (<100000 samples) | -1.7% |
| aws-pinned | compio-final | echo64 | ok | 5.0 [5.0, 5.0] | 5.8 [5.8, 5.8] | 10.1 [10.1, 10.2] | -0.1% |
| aws-pinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 6.5 [6.5, 6.5] | +0.1% |
| aws-pinned | compio-aa | wake | ok | 3.6 [3.6, 3.7] | 4.1 [4.0, 4.2] | 7.1 [6.9, 7.1] | +2.1% |
| aws-pinned | compio-aa | timer1ms | ok | 3.7 [3.7, 3.7] | 5.0 [5.0, 5.0] | n/a (<100000 samples) | -0.1% |
| aws-pinned | compio-aa | echo64 | ok | 5.0 [4.9, 5.0] | 5.8 [5.8, 5.8] | 10.1 [10.1, 10.2] | -0.1% |
| aws-pinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-pinned | glommio-base | wake | ok | 6.2 [6.1, 6.2] | 8.0 [7.8, 8.0] | 12.1 [11.9, 12.2] | baseline |
| aws-pinned | glommio-base | timer1ms | ok | 9.1 [9.1, 9.2] | 11.2 [11.1, 11.3] | n/a (<100000 samples) | baseline |
| aws-pinned | glommio-base | echo64 | ok | 10.7 [10.6, 10.7] | 12.5 [12.5, 12.5] | 18.5 [18.5, 18.6] | baseline |
| aws-pinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | +0.0% |
| aws-pinned | glommio-final | wake | ok | 3.5 [3.4, 3.5] | 4.1 [4.1, 4.1] | 7.4 [7.3, 7.4] | -48.3% |
| aws-pinned | glommio-final | timer1ms | ok | 9.1 [9.1, 9.1] | 11.1 [11.1, 11.2] | n/a (<100000 samples) | -0.4% |
| aws-pinned | glommio-final | echo64 | ok | 10.7 [10.7, 10.7] | 12.5 [12.5, 12.5] | 18.5 [18.4, 18.5] | -0.1% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 3.9 [3.9, 4.0] | 4.4 [4.3, 4.4] | 7.4 [7.4, 7.5] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.0 [1004.0, 1004.0] | 1007.6 [1007.6, 1007.6] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.6 [4.6, 4.6] | 5.4 [5.4, 5.4] | 9.3 [9.3, 9.4] | baseline |
| aws-pinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +0.4% |
| aws-pinned | monoio-final | wake | ok | 3.7 [3.7, 3.8] | 4.1 [4.1, 4.2] | 7.1 [7.1, 7.2] | -5.5% |
| aws-pinned | monoio-final | timer1ms | ok | 4.0 [4.0, 4.0] | 5.4 [5.4, 5.5] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-final | echo64 | ok | 4.6 [4.6, 4.6] | 5.4 [5.4, 5.5] | 9.3 [9.3, 9.3] | +0.1% |
| aws-pinned | smol-base | spawn | ok | 6.2 [6.1, 6.2] | 7.0 [6.9, 7.1] | 10.8 [10.7, 10.9] | baseline |
| aws-pinned | smol-base | wake | ok | 3.8 [3.7, 3.9] | 4.2 [4.1, 4.3] | 7.1 [7.0, 7.3] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 5.9 [5.9, 5.9] | 7.5 [7.5, 7.6] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 13.0 [13.0, 13.1] | 14.8 [14.8, 14.9] | 20.9 [20.8, 21.0] | baseline |
| aws-pinned | smol-final | spawn | ok | 4.9 [4.9, 5.0] | 5.5 [5.5, 5.6] | 8.8 [8.8, 8.9] | -20.9% |
| aws-pinned | smol-final | wake | ok | 2.4 [2.3, 2.4] | 2.6 [2.6, 2.7] | 3.6 [3.6, 3.7] | -37.4% |
| aws-pinned | smol-final | timer1ms | ok | 5.9 [5.8, 5.9] | 7.5 [7.5, 7.6] | n/a (<100000 samples) | -0.6% |
| aws-pinned | smol-final | echo64 | ok | 12.9 [12.8, 13.1] | 14.7 [14.6, 14.8] | 20.8 [20.7, 20.9] | -0.8% |
| aws-pinned | smol-aa | spawn | ok | 6.2 [6.1, 6.3] | 7.1 [7.0, 7.1] | 10.8 [10.7, 10.9] | +0.6% |
| aws-pinned | smol-aa | wake | ok | 3.8 [3.7, 3.8] | 4.2 [4.1, 4.3] | 7.1 [7.0, 7.2] | +0.4% |
| aws-pinned | smol-aa | timer1ms | ok | 5.9 [5.9, 5.9] | 7.5 [7.5, 7.6] | n/a (<100000 samples) | -0.3% |
| aws-pinned | smol-aa | echo64 | ok | 13.2 [13.0, 13.3] | 14.9 [14.8, 15.1] | 21.1 [20.9, 21.2] | +0.9% |
| aws-pinned | tokio-base | spawn | ok | 6.7 [6.6, 6.7] | 7.8 [7.7, 7.9] | 11.8 [11.6, 11.9] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.6 [2.6, 2.7] | 2.9 [2.9, 3.0] | 4.1 [4.0, 4.2] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1060.9 [1060.9, 1060.9] | 1114.1 [1114.1, 1114.1] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 11.5 [11.4, 11.6] | 13.0 [12.9, 13.1] | 19.1 [19.1, 19.3] | baseline |
| aws-pinned | tokio-final | spawn | ok | 5.9 [5.9, 6.0] | 6.9 [6.9, 6.9] | 10.6 [10.5, 10.7] | -11.9% |
| aws-pinned | tokio-final | wake | ok | 2.6 [2.5, 2.6] | 2.9 [2.8, 2.9] | 4.0 [3.9, 4.0] | -2.1% |
| aws-pinned | tokio-final | timer1ms | ok | 1060.9 [1060.9, 1060.9] | 1114.1 [1114.1, 1114.1] | n/a (<100000 samples) | +0.0% |
| aws-pinned | tokio-final | echo64 | ok | 11.4 [11.4, 11.6] | 13.0 [12.9, 13.1] | 19.1 [19.0, 19.3] | -0.4% |
| aws-pinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | echo64 | ok | 3.9 [3.9, 4.0] | 4.6 [4.6, 4.6] | 8.3 [8.3, 8.3] | baseline |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 6.5 [6.5, 6.5] | baseline |
| aws-unpinned | compio-base | wake | ok | 3.8 [3.6, 3.8] | 4.5 [4.4, 4.6] | 8.0 [7.8, 8.6] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 24.0 [23.7, 24.2] | 208.3 [206.3, 211.3] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.2 [4.2, 4.3] | 5.1 [5.1, 5.1] | 9.3 [9.3, 9.3] | baseline |
| aws-unpinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.4 [4.3, 4.4] | -93.7% |
| aws-unpinned | compio-final | wake | ok | 3.8 [3.7, 3.8] | 4.3 [4.3, 4.4] | 7.5 [7.5, 7.7] | -2.8% |
| aws-unpinned | compio-final | timer1ms | ok | 22.9 [22.6, 23.3] | 207.8 [204.0, 213.2] | n/a (<100000 samples) | -0.2% |
| aws-unpinned | compio-final | echo64 | ok | 4.2 [4.2, 4.3] | 5.1 [5.1, 5.1] | 9.2 [9.2, 9.3] | -0.2% |
| aws-unpinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 6.5 [6.5, 6.5] | +0.1% |
| aws-unpinned | compio-aa | wake | ok | 3.8 [3.7, 3.8] | 4.5 [4.4, 4.5] | 8.1 [7.8, 9.7] | -0.3% |
| aws-unpinned | compio-aa | timer1ms | ok | 23.8 [23.4, 24.2] | 206.8 [203.1, 208.5] | n/a (<100000 samples) | -0.7% |
| aws-unpinned | compio-aa | echo64 | ok | 4.2 [4.2, 4.3] | 5.1 [5.1, 5.1] | 9.3 [9.3, 9.4] | +0.0% |
| aws-unpinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-unpinned | glommio-base | wake | ok | 6.0 [6.0, 6.1] | 7.6 [7.5, 7.8] | 12.3 [12.2, 12.6] | baseline |
| aws-unpinned | glommio-base | timer1ms | ok | 43.9 [43.4, 44.3] | 228.7 [227.5, 230.1] | n/a (<100000 samples) | baseline |
| aws-unpinned | glommio-base | echo64 | ok | 10.0 [9.9, 10.0] | 11.9 [11.9, 12.0] | 18.0 [18.0, 18.1] | baseline |
| aws-unpinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | -1.1% |
| aws-unpinned | glommio-final | wake | ok | 3.4 [3.3, 3.4] | 4.1 [4.0, 4.1] | 7.5 [7.4, 7.5] | -46.6% |
| aws-unpinned | glommio-final | timer1ms | ok | 41.8 [41.5, 42.2] | 226.0 [222.8, 229.8] | n/a (<100000 samples) | -1.1% |
| aws-unpinned | glommio-final | echo64 | ok | 9.9 [9.9, 10.0] | 11.9 [11.9, 11.9] | 17.9 [17.9, 17.9] | -0.3% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.2 [4.2, 4.3] | 5.0 [4.8, 5.7] | 8.2 [8.0, 8.3] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1037.3 [1037.3, 1037.8] | 1221.6 [1217.5, 1223.7] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.0 [4.0, 4.0] | 4.8 [4.8, 4.8] | 8.6 [8.6, 8.6] | baseline |
| aws-unpinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | -0.8% |
| aws-unpinned | monoio-final | wake | ok | 4.0 [4.0, 4.1] | 4.6 [4.4, 4.6] | 7.8 [7.7, 7.9] | -8.3% |
| aws-unpinned | monoio-final | timer1ms | ok | 26.7 [26.4, 26.8] | 208.5 [207.8, 213.6] | n/a (<100000 samples) | -82.9% |
| aws-unpinned | monoio-final | echo64 | ok | 3.9 [3.9, 4.0] | 4.8 [4.7, 4.8] | 8.6 [8.6, 8.6] | -0.2% |
| aws-unpinned | smol-base | spawn | ok | 6.5 [6.4, 6.6] | 7.5 [7.4, 7.7] | 12.7 [12.0, 16.2] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.0 [3.9, 4.0] | 4.7 [4.5, 5.0] | 7.8 [7.7, 8.0] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 29.3 [28.6, 29.5] | 213.6 [211.3, 216.3] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 22.8 [22.6, 23.0] | 30.9 [30.2, 31.3] | 42.3 [40.6, 46.5] | baseline |
| aws-unpinned | smol-final | spawn | ok | 5.1 [5.1, 5.2] | 6.0 [5.9, 6.2] | 9.6 [9.5, 9.8] | -20.4% |
| aws-unpinned | smol-final | wake | ok | 2.7 [2.6, 2.7] | 3.0 [3.0, 3.1] | 5.2 [5.0, 5.5] | -35.2% |
| aws-unpinned | smol-final | timer1ms | ok | 27.9 [27.7, 28.1] | 211.3 [210.1, 217.3] | n/a (<100000 samples) | -1.0% |
| aws-unpinned | smol-final | echo64 | ok | 23.0 [22.9, 23.1] | 30.9 [30.8, 31.1] | 41.3 [40.5, 42.2] | +0.2% |
| aws-unpinned | smol-aa | spawn | ok | 6.5 [6.4, 6.6] | 7.5 [7.4, 7.6] | 12.1 [12.0, 12.6] | +0.6% |
| aws-unpinned | smol-aa | wake | ok | 4.0 [3.9, 4.1] | 4.6 [4.5, 4.8] | 7.9 [7.8, 8.0] | -0.6% |
| aws-unpinned | smol-aa | timer1ms | ok | 29.2 [28.7, 29.3] | 211.6 [210.0, 215.7] | n/a (<100000 samples) | -0.9% |
| aws-unpinned | smol-aa | echo64 | ok | 22.8 [22.6, 22.9] | 31.0 [30.6, 31.3] | 44.3 [42.6, 45.8] | +0.4% |
| aws-unpinned | tokio-base | spawn | ok | 6.8 [6.8, 7.0] | 8.3 [8.1, 8.4] | 13.4 [12.8, 14.1] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.6 [2.6, 2.7] | 3.2 [3.1, 3.2] | 5.9 [5.6, 6.0] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1335.3 [1309.7, 1344.5] | 1611.8 [1600.5, 1622.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 20.8 [20.7, 21.0] | 30.1 [29.8, 30.4] | 42.0 [40.8, 44.0] | baseline |
| aws-unpinned | tokio-final | spawn | ok | 6.2 [6.1, 6.2] | 7.5 [7.2, 7.7] | 11.9 [11.6, 14.0] | -9.9% |
| aws-unpinned | tokio-final | wake | ok | 2.6 [2.6, 2.7] | 3.1 [3.0, 3.2] | 5.6 [5.3, 5.8] | -2.5% |
| aws-unpinned | tokio-final | timer1ms | ok | 1344.5 [1329.7, 1345.5] | 1611.8 [1601.0, 1621.5] | n/a (<100000 samples) | +0.0% |
| aws-unpinned | tokio-final | echo64 | ok | 20.8 [20.7, 20.9] | 30.4 [30.0, 30.7] | 43.7 [41.2, 45.7] | +0.8% |
| aws-unpinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | echo64 | ok | 3.4 [3.4, 3.4] | 4.1 [4.1, 4.1] | 7.6 [7.5, 7.6] | baseline |

## host-1: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=30f7295e0739b63b27c38fd9cf95423e29babb79 index_sha256=7a0156531b88 seed=20261211 reps_expected=30 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 4.6 [4.6, 4.6] | baseline |
| aws-pinned | compio-base | wake | ok | 3.7 [3.7, 3.8] | 4.2 [4.1, 4.2] | 7.5 [7.4, 7.7] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.9 [3.8, 4.0] | 5.5 [5.4, 5.6] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 4.4 [4.3, 4.4] | 5.1 [5.1, 5.1] | 9.9 [9.8, 10.1] | baseline |
| aws-pinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.2] | -93.9% |
| aws-pinned | compio-final | wake | ok | 3.6 [3.5, 3.6] | 4.0 [4.0, 4.1] | 7.2 [7.2, 7.4] | -4.4% |
| aws-pinned | compio-final | timer1ms | ok | 3.8 [3.8, 3.9] | 5.4 [5.4, 5.6] | n/a (<100000 samples) | -2.0% |
| aws-pinned | compio-final | echo64 | ok | 4.4 [4.3, 4.4] | 5.1 [5.1, 5.1] | 10.0 [9.8, 10.1] | +0.0% |
| aws-pinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 4.6 [4.6, 4.6] | -0.0% |
| aws-pinned | compio-aa | wake | ok | 3.7 [3.7, 3.8] | 4.2 [4.2, 4.2] | 7.5 [7.4, 7.6] | -0.3% |
| aws-pinned | compio-aa | timer1ms | ok | 3.9 [3.8, 4.0] | 5.6 [5.4, 5.7] | n/a (<100000 samples) | +0.9% |
| aws-pinned | compio-aa | echo64 | ok | 4.3 [4.3, 4.4] | 5.1 [5.1, 5.1] | 10.0 [9.9, 10.1] | -0.2% |
| aws-pinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-pinned | glommio-base | wake | ok | 6.3 [6.3, 6.4] | 8.0 [7.8, 8.0] | 12.8 [12.7, 12.9] | baseline |
| aws-pinned | glommio-base | timer1ms | ok | 9.3 [9.2, 9.4] | 11.6 [11.5, 11.7] | n/a (<100000 samples) | baseline |
| aws-pinned | glommio-base | echo64 | ok | 10.3 [10.2, 10.3] | 11.9 [11.9, 12.0] | 18.7 [18.7, 18.8] | baseline |
| aws-pinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | +0.0% |
| aws-pinned | glommio-final | wake | ok | 3.5 [3.4, 3.5] | 4.2 [4.1, 4.2] | 7.7 [7.6, 7.7] | -47.8% |
| aws-pinned | glommio-final | timer1ms | ok | 9.3 [9.3, 9.4] | 11.5 [11.5, 11.6] | n/a (<100000 samples) | -0.5% |
| aws-pinned | glommio-final | echo64 | ok | 10.3 [10.2, 10.3] | 11.9 [11.9, 12.0] | 18.7 [18.6, 18.7] | +0.0% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.1 [4.0, 4.1] | 4.5 [4.5, 4.5] | 8.1 [7.9, 8.2] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.5 [1004.5, 1004.5] | 1008.1 [1008.1, 1008.4] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.0 [4.0, 4.1] | 4.7 [4.7, 4.7] | 9.1 [9.1, 9.3] | baseline |
| aws-pinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +1.0% |
| aws-pinned | monoio-final | wake | ok | 3.8 [3.8, 3.9] | 4.2 [4.1, 4.3] | 7.6 [7.4, 7.8] | -6.7% |
| aws-pinned | monoio-final | timer1ms | ok | 4.2 [4.2, 4.3] | 5.9 [5.9, 6.0] | n/a (<100000 samples) | -99.4% |
| aws-pinned | monoio-final | echo64 | ok | 4.1 [4.0, 4.1] | 4.7 [4.7, 4.8] | 9.1 [9.1, 9.3] | +0.2% |
| aws-pinned | smol-base | spawn | ok | 6.2 [6.2, 6.4] | 7.0 [6.9, 7.1] | 11.4 [11.3, 11.5] | baseline |
| aws-pinned | smol-base | wake | ok | 3.9 [3.8, 3.9] | 4.3 [4.2, 4.3] | 7.6 [7.5, 7.8] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 6.1 [6.1, 6.2] | 8.4 [8.3, 8.5] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 13.2 [13.1, 13.3] | 14.9 [14.9, 15.0] | 21.2 [21.2, 21.5] | baseline |
| aws-pinned | smol-final | spawn | ok | 4.9 [4.8, 5.0] | 5.6 [5.5, 5.7] | 9.5 [9.5, 9.6] | -20.7% |
| aws-pinned | smol-final | wake | ok | 2.3 [2.3, 2.4] | 2.6 [2.6, 2.6] | 3.6 [3.6, 3.6] | -39.5% |
| aws-pinned | smol-final | timer1ms | ok | 6.1 [6.0, 6.2] | 8.3 [8.2, 8.5] | n/a (<100000 samples) | -0.5% |
| aws-pinned | smol-final | echo64 | ok | 13.1 [12.9, 13.2] | 14.8 [14.7, 14.9] | 21.2 [21.0, 21.4] | -0.9% |
| aws-pinned | smol-aa | spawn | ok | 6.2 [6.1, 6.3] | 7.0 [6.9, 7.1] | 11.4 [11.3, 11.5] | -0.8% |
| aws-pinned | smol-aa | wake | ok | 3.9 [3.8, 4.0] | 4.3 [4.2, 4.4] | 7.7 [7.5, 7.8] | +0.1% |
| aws-pinned | smol-aa | timer1ms | ok | 6.1 [6.0, 6.2] | 8.3 [8.3, 8.6] | n/a (<100000 samples) | -0.8% |
| aws-pinned | smol-aa | echo64 | ok | 13.2 [13.1, 13.3] | 15.0 [14.8, 15.1] | 21.3 [21.2, 21.6] | +0.4% |
| aws-pinned | tokio-base | spawn | ok | 6.6 [6.6, 6.7] | 7.7 [7.6, 7.8] | 12.2 [12.1, 12.4] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.6 [2.5, 2.6] | 2.9 [2.8, 2.9] | 3.9 [3.9, 4.0] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1060.9 [1060.9, 1061.9] | 1115.1 [1114.1, 1115.1] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 11.5 [11.5, 11.6] | 13.0 [13.0, 13.1] | 19.4 [19.3, 19.5] | baseline |
| aws-pinned | tokio-final | spawn | ok | 5.8 [5.8, 5.9] | 6.8 [6.7, 6.9] | 11.0 [11.0, 11.1] | -12.0% |
| aws-pinned | tokio-final | wake | ok | 2.5 [2.5, 2.6] | 2.8 [2.8, 2.8] | 3.8 [3.8, 3.9] | -2.3% |
| aws-pinned | tokio-final | timer1ms | ok | 1060.9 [1060.9, 1061.9] | 1114.1 [1114.1, 1115.1] | n/a (<100000 samples) | -0.1% |
| aws-pinned | tokio-final | echo64 | ok | 11.5 [11.5, 11.6] | 13.1 [13.0, 13.2] | 19.5 [19.5, 19.6] | +0.4% |
| aws-pinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | echo64 | ok | 3.5 [3.5, 3.5] | 4.1 [4.1, 4.1] | 7.8 [7.7, 7.9] | baseline |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.7 [4.7, 4.7] | baseline |
| aws-unpinned | compio-base | wake | ok | 3.8 [3.7, 3.9] | 4.6 [4.5, 4.9] | 9.4 [9.0, 13.0] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 23.9 [23.6, 24.1] | 195.5 [189.8, 199.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 10.3 [10.2, 10.4] | baseline |
| aws-unpinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | -93.8% |
| aws-unpinned | compio-final | wake | ok | 3.8 [3.7, 3.9] | 4.3 [4.3, 4.4] | 8.0 [7.9, 8.2] | -6.6% |
| aws-unpinned | compio-final | timer1ms | ok | 24.4 [24.1, 24.6] | 205.3 [198.0, 208.6] | n/a (<100000 samples) | +5.0% |
| aws-unpinned | compio-final | echo64 | ok | 4.3 [4.2, 4.3] | 5.1 [5.1, 5.1] | 10.1 [10.0, 10.2] | -0.3% |
| aws-unpinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.9 [4.6, 5.0] | -0.3% |
| aws-unpinned | compio-aa | wake | ok | 3.9 [3.7, 3.9] | 4.6 [4.4, 4.7] | 8.9 [8.8, 11.2] | -0.8% |
| aws-unpinned | compio-aa | timer1ms | ok | 24.0 [23.6, 24.2] | 191.4 [187.8, 197.3] | n/a (<100000 samples) | -2.1% |
| aws-unpinned | compio-aa | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 10.2 [10.1, 10.3] | +0.1% |
| aws-unpinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-unpinned | glommio-base | wake | ok | 6.1 [6.1, 6.2] | 7.6 [7.4, 7.8] | 13.1 [12.9, 13.2] | baseline |
| aws-unpinned | glommio-base | timer1ms | ok | 43.3 [42.9, 43.9] | 214.8 [211.8, 219.8] | n/a (<100000 samples) | baseline |
| aws-unpinned | glommio-base | echo64 | ok | 10.1 [10.0, 10.2] | 11.9 [11.9, 11.9] | 18.7 [18.6, 18.7] | baseline |
| aws-unpinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | -1.1% |
| aws-unpinned | glommio-final | wake | ok | 3.4 [3.4, 3.5] | 4.1 [4.1, 4.1] | 7.9 [7.8, 8.0] | -46.1% |
| aws-unpinned | glommio-final | timer1ms | ok | 43.2 [43.0, 43.9] | 221.7 [217.7, 226.4] | n/a (<100000 samples) | +3.2% |
| aws-unpinned | glommio-final | echo64 | ok | 10.2 [10.0, 10.2] | 11.9 [11.9, 11.9] | 18.6 [18.6, 18.7] | -0.2% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.2 [4.1, 4.3] | 5.3 [4.8, 6.0] | 8.7 [8.5, 8.9] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1030.4 [1029.6, 1032.4] | 1217.5 [1205.2, 1223.7] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.0 [4.0, 4.0] | 4.7 [4.7, 4.7] | 9.3 [9.3, 9.3] | baseline |
| aws-unpinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +0.0% |
| aws-unpinned | monoio-final | wake | ok | 4.1 [4.1, 4.2] | 4.6 [4.5, 4.8] | 8.5 [8.4, 8.7] | -12.1% |
| aws-unpinned | monoio-final | timer1ms | ok | 28.4 [28.2, 28.8] | 207.7 [201.3, 214.1] | n/a (<100000 samples) | -82.9% |
| aws-unpinned | monoio-final | echo64 | ok | 4.0 [4.0, 4.0] | 4.7 [4.7, 4.7] | 9.2 [9.1, 9.2] | -0.3% |
| aws-unpinned | smol-base | spawn | ok | 6.6 [6.5, 6.7] | 7.6 [7.5, 7.7] | 14.3 [13.0, 16.5] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.0 [4.0, 4.1] | 4.7 [4.6, 5.0] | 8.6 [8.4, 8.7] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 29.3 [28.8, 29.6] | 198.5 [195.7, 207.2] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 23.0 [22.9, 23.2] | 32.7 [31.9, 33.1] | 48.4 [47.3, 50.6] | baseline |
| aws-unpinned | smol-final | spawn | ok | 5.1 [5.0, 5.3] | 6.3 [6.1, 7.4] | 10.7 [10.3, 17.2] | -17.7% |
| aws-unpinned | smol-final | wake | ok | 2.7 [2.7, 2.8] | 3.1 [3.0, 3.1] | 5.6 [5.3, 5.7] | -34.7% |
| aws-unpinned | smol-final | timer1ms | ok | 29.6 [29.4, 29.8] | 208.1 [201.3, 214.5] | n/a (<100000 samples) | +4.8% |
| aws-unpinned | smol-final | echo64 | ok | 23.3 [23.1, 23.4] | 32.8 [32.4, 33.4] | 46.8 [45.2, 47.7] | +0.4% |
| aws-unpinned | smol-aa | spawn | ok | 6.5 [6.5, 6.6] | 7.6 [7.4, 7.7] | 13.4 [12.8, 14.8] | -1.0% |
| aws-unpinned | smol-aa | wake | ok | 4.1 [4.0, 4.1] | 4.6 [4.5, 5.1] | 8.5 [8.5, 8.7] | -1.7% |
| aws-unpinned | smol-aa | timer1ms | ok | 29.5 [29.0, 30.0] | 202.0 [198.2, 210.6] | n/a (<100000 samples) | +1.8% |
| aws-unpinned | smol-aa | echo64 | ok | 22.9 [22.7, 23.0] | 32.7 [32.1, 33.1] | 48.3 [45.9, 50.1] | +0.1% |
| aws-unpinned | tokio-base | spawn | ok | 6.9 [6.8, 7.0] | 8.4 [8.3, 8.5] | 14.4 [14.1, 14.8] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.7 [2.7, 2.7] | 3.3 [3.1, 3.6] | 6.3 [6.0, 6.6] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1325.1 [1314.8, 1341.4] | 1601.5 [1590.3, 1606.7] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 21.2 [21.0, 21.3] | 32.6 [32.0, 33.3] | 48.1 [45.7, 50.6] | baseline |
| aws-unpinned | tokio-final | spawn | ok | 6.2 [6.1, 6.3] | 7.7 [7.5, 7.8] | 14.8 [13.1, 16.2] | -8.5% |
| aws-unpinned | tokio-final | wake | ok | 2.7 [2.6, 2.7] | 3.1 [3.0, 3.2] | 5.8 [5.7, 6.2] | -7.3% |
| aws-unpinned | tokio-final | timer1ms | ok | 1340.9 [1319.4, 1345.0] | 1601.5 [1591.3, 1619.5] | n/a (<100000 samples) | +0.0% |
| aws-unpinned | tokio-final | echo64 | ok | 21.0 [20.9, 21.1] | 33.0 [32.5, 33.4] | 48.6 [47.9, 49.6] | +1.2% |
| aws-unpinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | echo64 | ok | 3.5 [3.4, 3.5] | 4.1 [4.1, 4.1] | 8.0 [7.9, 8.0] | baseline |

## host-2: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=30f7295e0739b63b27c38fd9cf95423e29babb79 index_sha256=7a0156531b88 seed=20261211 reps_expected=30 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.3 [4.2, 4.3] | 4.6 [4.6, 4.6] | baseline |
| aws-pinned | compio-base | wake | ok | 3.8 [3.7, 3.9] | 4.5 [4.3, 4.5] | 7.5 [7.4, 7.6] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 4.3 [4.0, 4.6] | 5.9 [5.6, 6.4] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 4.9 [4.9, 4.9] | 5.1 [5.1, 5.2] | 10.6 [10.6, 10.7] | baseline |
| aws-pinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 4.5 [4.3, 4.5] | -93.9% |
| aws-pinned | compio-final | wake | ok | 3.6 [3.5, 3.7] | 4.2 [4.1, 4.3] | 7.3 [7.1, 7.3] | -5.0% |
| aws-pinned | compio-final | timer1ms | ok | 4.3 [4.2, 4.6] | 5.9 [5.6, 6.3] | n/a (<100000 samples) | +1.3% |
| aws-pinned | compio-final | echo64 | ok | 4.9 [4.9, 4.9] | 5.2 [5.1, 5.2] | 10.6 [10.6, 10.7] | +0.4% |
| aws-pinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 4.2 [4.0, 4.3] | 4.6 [4.6, 4.7] | -0.4% |
| aws-pinned | compio-aa | wake | ok | 3.8 [3.7, 3.9] | 4.5 [4.4, 4.5] | 7.6 [7.4, 7.6] | +0.4% |
| aws-pinned | compio-aa | timer1ms | ok | 4.3 [4.0, 4.6] | 5.8 [5.6, 6.3] | n/a (<100000 samples) | -0.6% |
| aws-pinned | compio-aa | echo64 | ok | 4.9 [4.4, 4.9] | 5.1 [5.1, 5.2] | 10.5 [10.1, 10.6] | -0.0% |
| aws-pinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-pinned | glommio-base | wake | ok | 6.8 [6.4, 6.8] | 8.2 [8.1, 8.3] | 13.1 [12.9, 13.2] | baseline |
| aws-pinned | glommio-base | timer1ms | ok | 10.1 [9.4, 10.7] | 12.1 [11.7, 12.8] | n/a (<100000 samples) | baseline |
| aws-pinned | glommio-base | echo64 | ok | 11.3 [10.3, 11.4] | 12.4 [12.0, 12.4] | 19.5 [18.7, 21.5] | baseline |
| aws-pinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | +0.0% |
| aws-pinned | glommio-final | wake | ok | 3.8 [3.5, 3.8] | 4.3 [4.2, 4.3] | 7.9 [7.7, 8.1] | -47.2% |
| aws-pinned | glommio-final | timer1ms | ok | 10.4 [10.2, 10.7] | 12.3 [12.2, 12.9] | n/a (<100000 samples) | +1.6% |
| aws-pinned | glommio-final | echo64 | ok | 11.4 [10.7, 11.5] | 12.4 [12.1, 12.5] | 21.0 [19.1, 21.5] | +0.5% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.1 [4.0, 4.2] | 4.7 [4.6, 4.8] | 8.0 [7.8, 8.1] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1005.1 [1005.1, 1005.6] | 1009.2 [1008.6, 1009.7] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.5 [4.3, 4.6] | 4.8 [4.8, 4.8] | 9.9 [9.2, 10.0] | baseline |
| aws-pinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +2.0% |
| aws-pinned | monoio-final | wake | ok | 3.8 [3.7, 3.9] | 4.4 [4.3, 4.5] | 7.6 [7.4, 7.7] | -7.2% |
| aws-pinned | monoio-final | timer1ms | ok | 4.7 [4.7, 5.0] | 6.5 [6.3, 6.9] | n/a (<100000 samples) | -99.4% |
| aws-pinned | monoio-final | echo64 | ok | 4.6 [4.5, 4.6] | 4.8 [4.8, 4.9] | 10.0 [9.9, 10.0] | +0.4% |
| aws-pinned | smol-base | spawn | ok | 6.4 [6.2, 6.5] | 7.2 [7.2, 7.3] | 11.3 [11.1, 11.4] | baseline |
| aws-pinned | smol-base | wake | ok | 3.9 [3.8, 4.0] | 4.6 [4.4, 4.6] | 7.5 [7.4, 7.6] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 7.1 [6.8, 7.8] | 9.6 [9.2, 10.0] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 13.7 [13.1, 13.8] | 15.2 [14.9, 15.4] | 23.0 [21.0, 23.5] | baseline |
| aws-pinned | smol-final | spawn | ok | 5.0 [5.0, 5.0] | 5.8 [5.7, 5.8] | 9.5 [9.5, 9.5] | -20.4% |
| aws-pinned | smol-final | wake | ok | 2.4 [2.4, 2.5] | 2.9 [2.8, 3.0] | 4.0 [3.9, 4.1] | -36.7% |
| aws-pinned | smol-final | timer1ms | ok | 6.8 [6.3, 7.7] | 9.1 [8.6, 9.9] | n/a (<100000 samples) | -4.8% |
| aws-pinned | smol-final | echo64 | ok | 13.4 [13.3, 13.6] | 15.1 [14.9, 15.3] | 22.9 [21.8, 23.3] | -0.2% |
| aws-pinned | smol-aa | spawn | ok | 6.4 [6.2, 6.4] | 7.2 [7.1, 7.4] | 11.3 [11.1, 11.4] | +0.2% |
| aws-pinned | smol-aa | wake | ok | 3.9 [3.9, 4.0] | 4.5 [4.5, 4.6] | 7.5 [7.5, 7.6] | -0.4% |
| aws-pinned | smol-aa | timer1ms | ok | 7.2 [6.9, 7.8] | 9.7 [9.2, 10.1] | n/a (<100000 samples) | +1.1% |
| aws-pinned | smol-aa | echo64 | ok | 13.7 [13.3, 13.8] | 15.3 [15.1, 15.5] | 22.9 [21.3, 23.6] | +0.8% |
| aws-pinned | tokio-base | spawn | ok | 6.8 [6.7, 6.9] | 8.0 [7.8, 8.1] | 12.9 [12.6, 13.1] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.7 [2.7, 2.7] | 3.2 [3.1, 3.2] | 4.8 [4.4, 5.0] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1063.4 [1062.4, 1065.0] | 1116.2 [1115.1, 1117.7] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 11.9 [11.7, 12.0] | 13.3 [13.2, 13.5] | 21.1 [19.9, 21.5] | baseline |
| aws-pinned | tokio-final | spawn | ok | 6.1 [6.0, 6.1] | 7.0 [7.0, 7.1] | 11.4 [11.1, 11.6] | -11.6% |
| aws-pinned | tokio-final | wake | ok | 2.7 [2.6, 2.7] | 3.2 [3.0, 3.2] | 4.4 [4.2, 5.0] | -0.8% |
| aws-pinned | tokio-final | timer1ms | ok | 1062.9 [1061.9, 1065.0] | 1116.2 [1115.1, 1117.2] | n/a (<100000 samples) | +0.0% |
| aws-pinned | tokio-final | echo64 | ok | 11.9 [11.6, 12.0] | 13.3 [13.2, 13.4] | 20.7 [19.7, 21.6] | +0.5% |
| aws-pinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | echo64 | ok | 3.9 [3.5, 3.9] | 4.1 [4.1, 4.1] | 8.1 [7.7, 8.2] | baseline |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | 4.6 [4.6, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 3.9 [3.8, 3.9] | 4.7 [4.5, 4.8] | 8.2 [8.0, 11.8] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 25.7 [24.3, 28.3] | 207.2 [197.8, 209.9] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.6 [4.4, 4.6] | 5.1 [5.1, 5.2] | 10.3 [10.0, 10.4] | baseline |
| aws-unpinned | compio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.3 [4.3, 4.4] | -93.9% |
| aws-unpinned | compio-final | wake | ok | 3.8 [3.7, 3.8] | 4.5 [4.4, 4.6] | 7.7 [7.6, 7.9] | -4.0% |
| aws-unpinned | compio-final | timer1ms | ok | 24.4 [22.7, 26.2] | 196.0 [180.4, 207.7] | n/a (<100000 samples) | -5.4% |
| aws-unpinned | compio-final | echo64 | ok | 4.6 [4.4, 4.6] | 5.1 [5.1, 5.2] | 10.3 [10.1, 10.3] | +0.1% |
| aws-unpinned | compio-aa | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | 4.6 [4.6, 4.6] | -0.3% |
| aws-unpinned | compio-aa | wake | ok | 3.9 [3.8, 4.0] | 4.7 [4.6, 4.8] | 8.2 [8.1, 8.6] | -0.5% |
| aws-unpinned | compio-aa | timer1ms | ok | 25.4 [22.7, 27.1] | 197.8 [178.9, 207.9] | n/a (<100000 samples) | -4.6% |
| aws-unpinned | compio-aa | echo64 | ok | 4.5 [4.4, 4.6] | 5.1 [5.1, 5.1] | 10.2 [10.0, 10.4] | -0.1% |
| aws-unpinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-unpinned | glommio-base | wake | ok | 6.4 [6.0, 6.5] | 7.8 [7.7, 7.8] | 12.6 [12.6, 12.8] | baseline |
| aws-unpinned | glommio-base | timer1ms | ok | 46.2 [44.4, 48.2] | 219.3 [217.9, 228.6] | n/a (<100000 samples) | baseline |
| aws-unpinned | glommio-base | echo64 | ok | 10.5 [10.1, 10.8] | 12.0 [11.9, 12.1] | 19.3 [18.5, 20.4] | baseline |
| aws-unpinned | glommio-final | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | -1.1% |
| aws-unpinned | glommio-final | wake | ok | 3.5 [3.4, 3.6] | 4.2 [4.1, 4.2] | 7.6 [7.5, 7.6] | -46.4% |
| aws-unpinned | glommio-final | timer1ms | ok | 44.4 [40.9, 46.9] | 213.1 [193.4, 227.5] | n/a (<100000 samples) | -2.9% |
| aws-unpinned | glommio-final | echo64 | ok | 10.7 [10.3, 10.8] | 12.0 [12.0, 12.1] | 19.6 [18.7, 20.4] | +0.2% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.2 [4.2, 4.3] | 5.2 [5.0, 6.0] | 8.5 [8.3, 8.6] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1037.3 [1027.6, 1040.4] | 1212.4 [1182.7, 1217.5] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.2 [4.1, 4.3] | 4.8 [4.8, 4.8] | 9.1 [9.0, 9.3] | baseline |
| aws-unpinned | monoio-final | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | -0.4% |
| aws-unpinned | monoio-final | wake | ok | 4.1 [4.1, 4.2] | 4.9 [4.7, 4.9] | 8.1 [8.0, 8.2] | -6.6% |
| aws-unpinned | monoio-final | timer1ms | ok | 29.5 [26.6, 32.0] | 203.1 [179.6, 210.8] | n/a (<100000 samples) | -83.3% |
| aws-unpinned | monoio-final | echo64 | ok | 4.1 [4.0, 4.3] | 4.8 [4.8, 4.8] | 9.1 [9.0, 9.2] | -0.3% |
| aws-unpinned | smol-base | spawn | ok | 6.6 [6.5, 6.7] | 7.7 [7.7, 7.8] | 12.8 [12.5, 13.4] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.1 [4.0, 4.1] | 5.0 [4.8, 5.8] | 8.0 [8.0, 8.3] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 31.1 [28.4, 33.6] | 206.6 [184.1, 214.4] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 22.9 [22.8, 23.0] | 32.6 [31.6, 33.1] | 47.1 [44.3, 49.1] | baseline |
| aws-unpinned | smol-final | spawn | ok | 5.3 [5.3, 5.4] | 6.2 [6.2, 6.3] | 10.0 [10.0, 10.1] | -19.3% |
| aws-unpinned | smol-final | wake | ok | 2.8 [2.7, 2.8] | 3.3 [3.2, 3.3] | 5.7 [5.5, 5.8] | -33.8% |
| aws-unpinned | smol-final | timer1ms | ok | 30.6 [28.0, 33.5] | 203.6 [183.0, 216.7] | n/a (<100000 samples) | -1.4% |
| aws-unpinned | smol-final | echo64 | ok | 23.0 [22.9, 23.1] | 33.2 [31.5, 33.5] | 45.8 [42.9, 47.1] | +1.6% |
| aws-unpinned | smol-aa | spawn | ok | 6.7 [6.5, 6.8] | 7.7 [7.7, 7.8] | 12.9 [12.7, 14.7] | +0.1% |
| aws-unpinned | smol-aa | wake | ok | 4.1 [4.0, 4.1] | 4.9 [4.9, 5.6] | 8.1 [8.0, 8.4] | -1.1% |
| aws-unpinned | smol-aa | timer1ms | ok | 30.6 [28.7, 33.4] | 205.9 [186.2, 213.2] | n/a (<100000 samples) | -0.3% |
| aws-unpinned | smol-aa | echo64 | ok | 22.8 [22.7, 22.9] | 31.5 [30.8, 32.7] | 45.0 [41.6, 47.8] | -3.4% |
| aws-unpinned | tokio-base | spawn | ok | 7.1 [7.0, 7.1] | 8.5 [8.5, 8.7] | 14.1 [13.8, 14.9] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.7 [2.7, 2.8] | 3.6 [3.4, 3.7] | 6.1 [6.0, 6.3] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1308.7 [1215.5, 1350.7] | 1616.9 [1542.7, 1632.3] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 20.9 [20.8, 21.1] | 33.3 [32.5, 33.9] | 47.1 [44.4, 48.3] | baseline |
| aws-unpinned | tokio-final | spawn | ok | 6.3 [6.3, 6.5] | 7.7 [7.6, 7.8] | 12.9 [12.6, 14.5] | -10.0% |
| aws-unpinned | tokio-final | wake | ok | 2.7 [2.7, 2.8] | 3.3 [3.2, 3.4] | 6.0 [5.8, 6.1] | -6.9% |
| aws-unpinned | tokio-final | timer1ms | ok | 1321.0 [1294.3, 1349.6] | 1607.7 [1564.7, 1642.0] | n/a (<100000 samples) | -0.6% |
| aws-unpinned | tokio-final | echo64 | ok | 20.8 [20.7, 20.9] | 33.8 [33.2, 34.0] | 48.8 [46.6, 49.8] | +1.6% |
| aws-unpinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | echo64 | ok | 3.7 [3.5, 3.7] | 4.1 [4.1, 4.1] | 7.8 [7.7, 7.9] | baseline |

# Round-4 percentiles per host: 2 hosts

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.

## host-0: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=fabdb6cf31173e17521a80d7660643546c9488d0 index_sha256=1e1a58c3f3bf seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 4.6 [4.6, 4.7] | baseline |
| aws-pinned | compio-base | wake | ok | 3.8 [3.7, 3.8] | 4.2 [4.2, 4.3] | 7.4 [7.3, 7.4] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.7 [3.6, 3.7] | 5.0 [5.0, 5.0] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.0 [4.4, 5.0] | 5.8 [5.4, 5.8] | 10.9 [10.0, 11.0] | baseline |
| aws-pinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 4.2 [4.2, 4.2] | -93.9% |
| aws-pinned | compio-best | wake | ok | 3.8 [3.6, 3.9] | 4.2 [4.0, 4.3] | 7.4 [7.1, 7.5] | +0.5% |
| aws-pinned | compio-best | timer1ms | ok | 3.6 [3.6, 3.7] | 5.0 [4.9, 5.0] | n/a (<100000 samples) | -0.4% |
| aws-pinned | compio-best | echo64 | ok | 4.6 [4.3, 5.0] | 5.4 [5.1, 5.8] | 10.1 [9.4, 10.9] | -6.4% |
| aws-pinned | compio-best-event-interval-91 | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | 4.6 [4.6, 4.6] | -0.6% |
| aws-pinned | compio-best-event-interval-91 | wake | ok | 3.6 [3.5, 3.8] | 4.0 [4.0, 4.2] | 7.2 [7.0, 7.3] | -4.4% |
| aws-pinned | compio-best-event-interval-91 | timer1ms | ok | 3.7 [3.7, 3.7] | 5.0 [4.9, 5.0] | n/a (<100000 samples) | -0.1% |
| aws-pinned | compio-best-event-interval-91 | echo64 | ok | 5.0 [4.6, 5.0] | 5.8 [5.4, 5.8] | 10.9 [10.1, 11.0] | +0.0% |
| aws-pinned | compio-best-event-interval-512 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | -94.0% |
| aws-pinned | compio-best-event-interval-512 | wake | ok | 3.6 [3.6, 3.8] | 4.1 [4.0, 4.2] | 7.2 [7.0, 7.4] | -3.2% |
| aws-pinned | compio-best-event-interval-512 | timer1ms | ok | 3.7 [3.6, 3.7] | 5.0 [4.9, 5.0] | n/a (<100000 samples) | +0.1% |
| aws-pinned | compio-best-event-interval-512 | echo64 | ok | 4.6 [4.3, 5.0] | 5.4 [5.1, 5.8] | 9.8 [9.4, 10.9] | -6.5% |
| aws-pinned | compio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.2] | -93.9% |
| aws-pinned | compio-best-pin-core-3 | wake | ok | 3.7 [3.5, 3.8] | 4.1 [4.0, 4.2] | 7.2 [7.0, 7.3] | -3.4% |
| aws-pinned | compio-best-pin-core-3 | timer1ms | ok | 3.6 [3.6, 3.6] | 4.9 [4.8, 5.0] | n/a (<100000 samples) | -1.4% |
| aws-pinned | compio-best-pin-core-3 | echo64 | ok | 4.3 [4.3, 4.3] | 5.0 [5.0, 5.1] | 9.4 [9.3, 9.4] | -13.0% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.1 [4.0, 4.2] | 4.5 [4.4, 4.6] | 7.7 [7.6, 7.9] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.0 [1004.0, 1004.0] | 1007.6 [1007.6, 1008.1] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.1 [4.0, 4.1] | 4.7 [4.7, 4.8] | 8.7 [8.7, 8.8] | baseline |
| aws-pinned | monoio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-best | wake | ok | 4.1 [4.0, 4.2] | 4.5 [4.3, 4.6] | 7.7 [7.6, 7.8] | -0.8% |
| aws-pinned | monoio-best | timer1ms | ok | 4.1 [4.0, 4.1] | 5.5 [5.4, 5.5] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best | echo64 | ok | 4.1 [4.1, 4.6] | 4.7 [4.7, 5.4] | 8.7 [8.7, 9.7] | +0.0% |
| aws-pinned | monoio-best-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | -0.4% |
| aws-pinned | monoio-best-defer-taskrun | wake | ok | 3.8 [3.7, 3.9] | 4.2 [4.1, 4.3] | 7.3 [7.2, 7.5] | -7.7% |
| aws-pinned | monoio-best-defer-taskrun | timer1ms | ok | 3.9 [3.9, 4.0] | 5.3 [5.2, 5.4] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best-defer-taskrun | echo64 | ok | 4.0 [3.9, 4.4] | 4.6 [4.6, 5.2] | 8.6 [8.5, 9.2] | -2.6% |
| aws-pinned | monoio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | -0.4% |
| aws-pinned | monoio-best-pin-core-3 | wake | ok | 4.0 [3.9, 4.1] | 4.4 [4.3, 4.5] | 7.5 [7.5, 7.7] | -1.8% |
| aws-pinned | monoio-best-pin-core-3 | timer1ms | ok | 4.0 [4.0, 4.0] | 5.4 [5.3, 5.4] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best-pin-core-3 | echo64 | ok | 4.1 [4.1, 4.1] | 4.7 [4.7, 4.8] | 8.7 [8.7, 8.8] | +0.1% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.7 [4.6, 5.0] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.0 [3.6, 4.2] | 4.7 [4.5, 5.0] | 8.6 [8.2, 21.3] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 25.4 [25.3, 26.0] | 187.8 [187.3, 188.4] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 9.4 [9.3, 10.0] | baseline |
| aws-unpinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.1] | -93.8% |
| aws-unpinned | compio-best | wake | ok | 4.0 [3.9, 4.2] | 4.6 [4.5, 4.8] | 8.8 [8.4, 10.2] | -2.3% |
| aws-unpinned | compio-best | timer1ms | ok | 25.8 [25.4, 26.0] | 187.8 [187.6, 188.7] | n/a (<100000 samples) | +0.0% |
| aws-unpinned | compio-best | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 9.5 [9.4, 10.0] | -0.1% |
| aws-unpinned | compio-best-event-interval-91 | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.6 [4.5, 4.6] | -0.4% |
| aws-unpinned | compio-best-event-interval-91 | wake | ok | 4.0 [3.8, 4.1] | 4.7 [4.6, 4.9] | 10.6 [8.5, 18.9] | -1.2% |
| aws-unpinned | compio-best-event-interval-91 | timer1ms | ok | 25.6 [25.1, 26.0] | 187.8 [187.5, 188.2] | n/a (<100000 samples) | -0.0% |
| aws-unpinned | compio-best-event-interval-91 | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 9.4 [9.2, 10.5] | +0.2% |
| aws-unpinned | compio-best-event-interval-512 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | -93.8% |
| aws-unpinned | compio-best-event-interval-512 | wake | ok | 4.0 [3.8, 4.1] | 4.8 [4.6, 5.0] | 12.7 [8.4, 20.6] | +1.3% |
| aws-unpinned | compio-best-event-interval-512 | timer1ms | ok | 25.9 [25.4, 26.2] | 187.8 [187.6, 188.0] | n/a (<100000 samples) | -0.0% |
| aws-unpinned | compio-best-event-interval-512 | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 9.4 [9.4, 10.3] | +0.1% |
| aws-unpinned | compio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | -93.8% |
| aws-unpinned | compio-best-pin-core-3 | wake | ok | 3.9 [3.7, 4.0] | 4.5 [4.3, 4.5] | 7.7 [7.6, 8.0] | -5.8% |
| aws-unpinned | compio-best-pin-core-3 | timer1ms | ok | 24.6 [24.5, 24.8] | 187.8 [187.5, 188.0] | n/a (<100000 samples) | -0.0% |
| aws-unpinned | compio-best-pin-core-3 | echo64 | ok | 4.3 [4.3, 4.3] | 5.1 [5.1, 5.1] | 9.3 [9.2, 9.3] | -0.2% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.4 [4.2, 4.4] | 4.9 [4.8, 5.4] | 8.7 [8.3, 8.9] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1036.0 [1033.2, 1036.8] | 1195.5 [1194.0, 1201.2] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.0 [4.0, 4.1] | 4.8 [4.7, 4.8] | 8.8 [8.6, 10.0] | baseline |
| aws-unpinned | monoio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | +0.4% |
| aws-unpinned | monoio-best | wake | ok | 4.3 [3.7, 4.5] | 5.9 [5.3, 6.1] | 8.4 [7.7, 8.9] | +19.2% |
| aws-unpinned | monoio-best | timer1ms | ok | 29.8 [29.5, 30.4] | 194.0 [193.2, 194.8] | n/a (<100000 samples) | -83.8% |
| aws-unpinned | monoio-best | echo64 | ok | 4.0 [4.0, 4.1] | 4.8 [4.7, 4.8] | 8.7 [8.7, 9.3] | +0.0% |
| aws-unpinned | monoio-best-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | +0.0% |
| aws-unpinned | monoio-best-defer-taskrun | wake | ok | 4.2 [4.0, 4.3] | 4.8 [4.6, 5.3] | 8.6 [7.8, 8.9] | -2.4% |
| aws-unpinned | monoio-best-defer-taskrun | timer1ms | ok | 29.4 [29.1, 29.7] | 191.8 [191.1, 194.4] | n/a (<100000 samples) | -84.0% |
| aws-unpinned | monoio-best-defer-taskrun | echo64 | ok | 3.9 [3.9, 3.9] | 4.6 [4.6, 4.6] | 8.6 [8.6, 9.9] | -2.9% |
| aws-unpinned | monoio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | +0.0% |
| aws-unpinned | monoio-best-pin-core-3 | wake | ok | 4.3 [4.2, 4.3] | 4.9 [4.7, 5.8] | 8.1 [7.8, 8.4] | -1.1% |
| aws-unpinned | monoio-best-pin-core-3 | timer1ms | ok | 29.1 [28.9, 29.1] | 192.3 [190.4, 194.1] | n/a (<100000 samples) | -83.9% |
| aws-unpinned | monoio-best-pin-core-3 | echo64 | ok | 4.0 [4.0, 4.1] | 4.8 [4.7, 4.8] | 8.7 [8.7, 8.7] | -0.1% |

## host-1: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=fabdb6cf31173e17521a80d7660643546c9488d0 index_sha256=1e1a58c3f3bf seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.7 [4.6, 5.2] | baseline |
| aws-pinned | compio-base | wake | ok | 3.7 [3.6, 3.8] | 4.1 [4.1, 4.3] | 7.9 [7.7, 8.1] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.6 [3.6, 3.8] | 4.8 [4.7, 5.2] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 4.6 [4.2, 4.8] | 5.4 [5.1, 5.8] | 10.9 [10.1, 11.5] | baseline |
| aws-pinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.1] | -93.9% |
| aws-pinned | compio-best | wake | ok | 3.7 [3.6, 3.8] | 4.2 [4.0, 4.3] | 7.9 [7.7, 8.1] | +0.2% |
| aws-pinned | compio-best | timer1ms | ok | 3.6 [3.6, 4.0] | 4.9 [4.7, 5.8] | n/a (<100000 samples) | +1.6% |
| aws-pinned | compio-best | echo64 | ok | 4.3 [4.2, 4.8] | 5.1 [5.0, 5.8] | 10.5 [10.0, 11.4] | -6.3% |
| aws-pinned | compio-best-event-interval-91 | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.6 [4.6, 4.7] | -0.1% |
| aws-pinned | compio-best-event-interval-91 | wake | ok | 3.7 [3.5, 3.8] | 4.2 [4.0, 4.2] | 7.8 [7.7, 8.0] | +0.6% |
| aws-pinned | compio-best-event-interval-91 | timer1ms | ok | 3.6 [3.6, 3.8] | 4.9 [4.8, 5.3] | n/a (<100000 samples) | +1.9% |
| aws-pinned | compio-best-event-interval-91 | echo64 | ok | 4.5 [4.2, 4.9] | 5.4 [5.0, 5.8] | 10.9 [10.0, 11.6] | -0.0% |
| aws-pinned | compio-best-event-interval-512 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | -93.9% |
| aws-pinned | compio-best-event-interval-512 | wake | ok | 3.7 [3.6, 3.7] | 4.1 [4.1, 4.2] | 7.9 [7.7, 8.0] | -0.3% |
| aws-pinned | compio-best-event-interval-512 | timer1ms | ok | 3.6 [3.6, 4.1] | 4.8 [4.8, 5.8] | n/a (<100000 samples) | -0.6% |
| aws-pinned | compio-best-event-interval-512 | echo64 | ok | 4.3 [4.2, 4.6] | 5.1 [5.0, 5.4] | 10.2 [10.0, 11.1] | -6.6% |
| aws-pinned | compio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | -93.9% |
| aws-pinned | compio-best-pin-core-3 | wake | ok | 3.6 [3.4, 3.7] | 4.0 [3.8, 4.2] | 7.7 [7.3, 8.0] | -2.8% |
| aws-pinned | compio-best-pin-core-3 | timer1ms | ok | 3.5 [3.5, 4.0] | 4.7 [4.7, 5.7] | n/a (<100000 samples) | -2.1% |
| aws-pinned | compio-best-pin-core-3 | echo64 | ok | 4.2 [4.2, 4.3] | 5.0 [5.0, 5.1] | 10.0 [9.9, 10.1] | -7.0% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 3.9 [3.8, 4.1] | 4.3 [4.3, 4.5] | 8.3 [8.1, 8.5] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.0 [1004.0, 1004.5] | 1007.6 [1007.6, 1008.1] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.0 [4.0, 4.5] | 4.7 [4.7, 5.4] | 9.6 [9.2, 10.4] | baseline |
| aws-pinned | monoio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-best | wake | ok | 4.0 [3.8, 4.1] | 4.4 [4.2, 4.5] | 8.3 [8.0, 8.6] | +2.1% |
| aws-pinned | monoio-best | timer1ms | ok | 4.0 [3.9, 4.3] | 5.3 [5.2, 6.3] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best | echo64 | ok | 4.0 [4.0, 4.3] | 4.7 [4.7, 5.4] | 9.3 [9.2, 10.1] | -0.2% |
| aws-pinned | monoio-best-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-best-defer-taskrun | wake | ok | 3.7 [3.5, 3.9] | 4.1 [3.9, 4.3] | 7.9 [7.6, 8.2] | -4.9% |
| aws-pinned | monoio-best-defer-taskrun | timer1ms | ok | 3.9 [3.8, 4.3] | 5.2 [5.1, 6.0] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best-defer-taskrun | echo64 | ok | 3.9 [3.8, 4.1] | 4.6 [4.6, 5.1] | 9.0 [8.9, 9.6] | -2.7% |
| aws-pinned | monoio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-best-pin-core-3 | wake | ok | 4.0 [3.9, 4.1] | 4.5 [4.3, 4.5] | 8.3 [8.2, 8.4] | +3.0% |
| aws-pinned | monoio-best-pin-core-3 | timer1ms | ok | 4.0 [3.9, 4.4] | 5.4 [5.2, 6.2] | n/a (<100000 samples) | -99.5% |
| aws-pinned | monoio-best-pin-core-3 | echo64 | ok | 4.0 [4.0, 4.0] | 4.7 [4.7, 4.8] | 9.2 [9.2, 9.5] | +0.1% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.7 [4.7, 4.7] | baseline |
| aws-unpinned | compio-base | wake | ok | 3.9 [3.8, 4.0] | 4.8 [4.7, 4.9] | 11.7 [9.1, 15.4] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 22.6 [22.3, 23.1] | 168.7 [158.8, 172.3] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.2 [4.2, 4.2] | 5.1 [5.1, 5.1] | 10.8 [10.7, 10.9] | baseline |
| aws-unpinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.1] | -93.8% |
| aws-unpinned | compio-best | wake | ok | 3.9 [3.8, 4.0] | 4.6 [4.4, 4.9] | 8.8 [8.7, 12.5] | -3.4% |
| aws-unpinned | compio-best | timer1ms | ok | 22.7 [22.0, 23.2] | 168.3 [157.0, 174.8] | n/a (<100000 samples) | -0.3% |
| aws-unpinned | compio-best | echo64 | ok | 4.2 [4.2, 4.2] | 5.1 [5.1, 5.1] | 10.8 [10.7, 10.8] | +0.2% |
| aws-unpinned | compio-best-event-interval-91 | spawn | ok | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | 4.6 [4.6, 4.6] | -0.6% |
| aws-unpinned | compio-best-event-interval-91 | wake | ok | 3.8 [3.7, 4.0] | 4.6 [4.4, 4.8] | 8.9 [8.7, 11.2] | -3.7% |
| aws-unpinned | compio-best-event-interval-91 | timer1ms | ok | 22.5 [22.1, 23.0] | 167.9 [156.7, 172.4] | n/a (<100000 samples) | -0.5% |
| aws-unpinned | compio-best-event-interval-91 | echo64 | ok | 4.2 [4.2, 4.2] | 5.1 [5.1, 5.1] | 10.8 [10.6, 10.9] | +0.0% |
| aws-unpinned | compio-best-event-interval-512 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 3.9 [3.9, 3.9] | -93.8% |
| aws-unpinned | compio-best-event-interval-512 | wake | ok | 3.9 [3.8, 4.0] | 4.6 [4.6, 4.7] | 9.2 [8.9, 12.9] | -2.6% |
| aws-unpinned | compio-best-event-interval-512 | timer1ms | ok | 22.8 [22.6, 23.1] | 167.2 [158.6, 170.6] | n/a (<100000 samples) | -0.9% |
| aws-unpinned | compio-best-event-interval-512 | echo64 | ok | 4.2 [4.2, 4.2] | 5.1 [5.1, 5.1] | 10.8 [10.4, 10.9] | -0.2% |
| aws-unpinned | compio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.0] | -93.7% |
| aws-unpinned | compio-best-pin-core-3 | wake | ok | 3.7 [3.6, 3.9] | 4.3 [4.2, 4.5] | 8.2 [8.1, 8.5] | -8.8% |
| aws-unpinned | compio-best-pin-core-3 | timer1ms | ok | 22.7 [22.5, 22.9] | 168.3 [157.4, 173.2] | n/a (<100000 samples) | -0.2% |
| aws-unpinned | compio-best-pin-core-3 | echo64 | ok | 4.2 [4.2, 4.2] | 5.1 [5.0, 5.1] | 10.8 [10.8, 10.8] | -0.2% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.3 [4.1, 4.4] | 5.0 [4.9, 5.7] | 9.0 [8.8, 9.4] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1027.6 [1027.1, 1027.8] | 1177.1 [1169.4, 1181.7] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.0 [3.9, 4.0] | 4.7 [4.7, 4.8] | 9.8 [9.7, 9.9] | baseline |
| aws-unpinned | monoio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | -0.8% |
| aws-unpinned | monoio-best | wake | ok | 4.2 [4.1, 4.3] | 5.2 [4.6, 5.7] | 8.9 [8.7, 9.3] | +2.7% |
| aws-unpinned | monoio-best | timer1ms | ok | 26.5 [25.8, 27.2] | 172.0 [166.7, 177.0] | n/a (<100000 samples) | -85.4% |
| aws-unpinned | monoio-best | echo64 | ok | 4.0 [3.9, 4.0] | 4.7 [4.7, 4.8] | 9.7 [9.6, 9.9] | +0.0% |
| aws-unpinned | monoio-best-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | -0.2% |
| aws-unpinned | monoio-best-defer-taskrun | wake | ok | 3.9 [3.1, 4.0] | 5.8 [4.5, 5.9] | 8.3 [7.7, 8.7] | +14.8% |
| aws-unpinned | monoio-best-defer-taskrun | timer1ms | ok | 26.1 [25.7, 26.5] | 173.4 [167.0, 177.9] | n/a (<100000 samples) | -85.3% |
| aws-unpinned | monoio-best-defer-taskrun | echo64 | ok | 3.8 [3.8, 3.9] | 4.6 [4.6, 4.6] | 9.5 [9.4, 9.5] | -2.8% |
| aws-unpinned | monoio-best-pin-core-3 | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +0.4% |
| aws-unpinned | monoio-best-pin-core-3 | wake | ok | 4.0 [4.0, 4.1] | 4.5 [4.4, 4.7] | 8.6 [8.3, 8.8] | -10.0% |
| aws-unpinned | monoio-best-pin-core-3 | timer1ms | ok | 26.8 [26.6, 27.2] | 174.3 [167.7, 177.5] | n/a (<100000 samples) | -85.2% |
| aws-unpinned | monoio-best-pin-core-3 | echo64 | ok | 4.0 [3.9, 4.0] | 4.7 [4.7, 4.8] | 9.7 [9.7, 9.9] | +0.1% |

# Round-2 percentiles per host: 2 hosts

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.

## host-0: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=18e55e4aafdc9c2049765fa7ee93f5ffeeaaf5dd index_sha256=20794007077b seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | tokio-base | spawn | ok | 6.9 [6.9, 7.1] | 8.0 [7.9, 8.1] | 12.0 [11.9, 12.3] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.8 [2.7, 2.9] | 3.0 [3.0, 3.1] | 4.9 [4.1, 5.6] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1060.9 [1060.9, 1060.9] | 1114.1 [1114.1, 1115.1] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 12.1 [12.0, 12.3] | 13.4 [13.3, 13.6] | 20.5 [20.4, 20.6] | baseline |
| aws-pinned | tokio-mimalloc | spawn | ok | 6.9 [6.8, 7.1] | 7.7 [7.6, 7.9] | 11.7 [11.5, 11.8] | -3.4% |
| aws-pinned | tokio-mimalloc | wake | ok | 2.8 [2.7, 2.8] | 3.0 [3.0, 3.1] | 4.7 [4.2, 5.5] | +0.7% |
| aws-pinned | tokio-mimalloc | timer1ms | ok | 1060.9 [1060.9, 1060.9] | 1115.1 [1114.1, 1115.1] | n/a (<100000 samples) | +0.1% |
| aws-pinned | tokio-mimalloc | echo64 | ok | 12.0 [11.9, 12.2] | 13.3 [13.2, 13.5] | 20.3 [20.1, 20.4] | -0.7% |
| aws-pinned | smol-base | spawn | ok | 6.5 [6.2, 6.6] | 7.2 [7.1, 7.3] | 11.1 [10.9, 11.2] | baseline |
| aws-pinned | smol-base | wake | ok | 3.9 [3.8, 4.0] | 4.2 [4.2, 4.3] | 7.5 [7.4, 7.6] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 6.1 [6.1, 6.2] | 7.8 [7.7, 7.9] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 13.6 [13.5, 13.7] | 15.1 [15.0, 15.2] | 21.9 [21.8, 22.1] | baseline |
| aws-pinned | smol-mimalloc | spawn | ok | 6.6 [6.4, 6.7] | 7.3 [7.1, 7.5] | 11.3 [11.1, 11.3] | +2.6% |
| aws-pinned | smol-mimalloc | wake | ok | 4.0 [3.9, 4.1] | 4.4 [4.2, 4.5] | 7.6 [7.4, 7.7] | +2.9% |
| aws-pinned | smol-mimalloc | timer1ms | ok | 6.1 [6.1, 6.2] | 7.9 [7.7, 8.0] | n/a (<100000 samples) | +0.7% |
| aws-pinned | smol-mimalloc | echo64 | ok | 13.8 [13.6, 13.9] | 15.3 [15.1, 15.4] | 22.1 [22.0, 22.2] | +1.2% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.2 [4.1, 4.3] | 4.5 [4.4, 4.6] | 8.0 [7.8, 8.1] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.5 [1004.5, 1004.5] | 1008.1 [1008.1, 1008.1] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.9 [4.6, 4.9] | 5.4 [5.1, 5.4] | 10.3 [9.7, 10.4] | baseline |
| aws-pinned | monoio-legacy | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +11.7% |
| aws-pinned | monoio-legacy | wake | ok | 3.8 [3.7, 3.9] | 4.2 [4.0, 4.3] | 7.4 [7.1, 7.5] | -8.3% |
| aws-pinned | monoio-legacy | timer1ms | ok | 1054.7 [1054.7, 1054.7] | 1108.0 [1108.0, 1108.0] | n/a (<100000 samples) | +9.9% |
| aws-pinned | monoio-legacy | echo64 | ok | 4.3 [4.1, 4.3] | 4.8 [4.6, 4.8] | 9.3 [9.0, 9.5] | -11.7% |
| aws-pinned | monoio-sqpoll | spawn | ok | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +22.3% |
| aws-pinned | monoio-sqpoll | wake | ok | 4.2 [4.1, 4.3] | 4.6 [4.4, 4.6] | 7.9 [7.7, 7.9] | +1.0% |
| aws-pinned | monoio-sqpoll | timer1ms | ok | 1005.1 [1004.5, 1005.1] | 1009.2 [1008.6, 1009.2] | n/a (<100000 samples) | +0.1% |
| aws-pinned | monoio-sqpoll | echo64 | ok | 8.9 [8.9, 9.1] | 9.9 [9.8, 10.0] | 14.8 [14.7, 15.0] | +83.1% |
| aws-pinned | monoio-coop-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-coop-taskrun | wake | ok | 4.0 [4.0, 4.1] | 4.4 [4.3, 4.4] | 7.7 [7.6, 7.9] | -4.1% |
| aws-pinned | monoio-coop-taskrun | timer1ms | ok | 1004.5 [1004.5, 1004.5] | 1008.1 [1008.1, 1008.4] | n/a (<100000 samples) | +0.0% |
| aws-pinned | monoio-coop-taskrun | echo64 | ok | 4.7 [4.3, 4.9] | 5.4 [4.7, 5.4] | 9.9 [9.2, 10.3] | -0.6% |
| aws-pinned | monoio-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +0.0% |
| aws-pinned | monoio-defer-taskrun | wake | ok | 3.8 [3.7, 3.9] | 4.1 [4.0, 4.2] | 7.5 [7.2, 7.6] | -8.8% |
| aws-pinned | monoio-defer-taskrun | timer1ms | ok | 1004.5 [1004.5, 1004.5] | 1008.4 [1008.1, 1008.6] | n/a (<100000 samples) | +0.0% |
| aws-pinned | monoio-defer-taskrun | echo64 | ok | 4.4 [4.2, 4.6] | 5.1 [4.6, 5.2] | 9.6 [9.2, 10.0] | -5.4% |
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.2] | 4.6 [4.6, 4.6] | baseline |
| aws-pinned | compio-base | wake | ok | 3.8 [3.7, 3.9] | 4.2 [4.1, 4.3] | 7.4 [7.3, 7.6] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.8 [3.8, 3.9] | 5.1 [5.0, 5.2] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.2 [4.6, 5.2] | 5.8 [5.1, 5.8] | 11.0 [10.1, 11.0] | baseline |
| aws-pinned | compio-sqpoll | spawn | ok | 0.2 [0.2, 0.2] | 4.6 [4.5, 4.6] | 5.1 [5.0, 5.1] | +12.3% |
| aws-pinned | compio-sqpoll | wake | ok | 4.2 [4.0, 4.3] | 4.6 [4.5, 4.8] | 7.9 [7.8, 8.2] | +9.3% |
| aws-pinned | compio-sqpoll | timer1ms | ok | 4.3 [4.2, 4.3] | 5.5 [5.4, 5.6] | n/a (<100000 samples) | +7.4% |
| aws-pinned | compio-sqpoll | echo64 | ok | 9.5 [9.2, 9.9] | 10.5 [10.2, 10.8] | 16.3 [15.6, 17.2] | +80.6% |
| aws-pinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | echo64 | ok | 4.2 [3.9, 4.2] | 4.6 [4.4, 4.6] | 8.9 [8.3, 8.9] | baseline |
| aws-pinned | uring-regbuf | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | echo64 | ok | 4.2 [4.2, 4.2] | 4.7 [4.6, 4.7] | 9.0 [9.0, 9.0] | +0.4% |
| aws-pinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-pinned | glommio-base | wake | ok | 6.6 [6.5, 7.0] | 8.1 [7.9, 8.3] | 12.7 [12.4, 12.9] | baseline |
| aws-pinned | glommio-base | timer1ms | ok | 9.6 [9.5, 9.7] | 11.4 [11.4, 11.6] | n/a (<100000 samples) | baseline |
| aws-pinned | glommio-base | echo64 | ok | 11.3 [11.2, 11.3] | 12.6 [12.5, 12.6] | 19.6 [19.6, 19.7] | baseline |
| aws-pinned | monoio-timer-fix | spawn | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | wake | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | echo64 | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | spawn | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | wake | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | echo64 | NOT RUN | - | - | - | - |
| aws-unpinned | tokio-base | spawn | ok | 7.3 [7.2, 7.4] | 8.5 [8.4, 9.2] | 16.1 [15.5, 17.0] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.9 [2.8, 2.9] | 3.2 [3.2, 3.7] | 6.2 [5.9, 6.5] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1252.9 [1127.4, 1352.7] | 1591.3 [1567.7, 1621.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 21.4 [21.2, 21.7] | 34.0 [32.3, 34.3] | 51.8 [45.0, 57.8] | baseline |
| aws-unpinned | tokio-mimalloc | spawn | ok | 7.1 [7.0, 7.2] | 8.3 [8.1, 8.4] | 15.3 [14.3, 16.1] | -2.7% |
| aws-unpinned | tokio-mimalloc | wake | ok | 2.9 [2.9, 3.1] | 3.4 [3.2, 3.5] | 6.1 [6.0, 10.2] | +5.4% |
| aws-unpinned | tokio-mimalloc | timer1ms | ok | 1325.1 [1241.1, 1354.8] | 1617.4 [1601.5, 1629.2] | n/a (<100000 samples) | +1.6% |
| aws-unpinned | tokio-mimalloc | echo64 | ok | 21.4 [20.9, 21.6] | 34.0 [32.8, 34.6] | 52.6 [47.5, 67.1] | +0.0% |
| aws-unpinned | smol-base | spawn | ok | 7.0 [6.9, 7.0] | 7.9 [7.8, 7.9] | 13.3 [12.8, 14.7] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.3 [4.1, 4.4] | 4.8 [4.6, 5.8] | 9.2 [8.8, 16.1] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 31.4 [31.1, 32.1] | 208.0 [205.8, 208.4] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 23.3 [23.0, 23.5] | 33.4 [32.3, 33.8] | 50.8 [48.5, 52.2] | baseline |
| aws-unpinned | smol-mimalloc | spawn | ok | 6.9 [6.7, 7.0] | 7.8 [7.6, 8.0] | 13.4 [13.0, 17.9] | -1.0% |
| aws-unpinned | smol-mimalloc | wake | ok | 4.2 [4.0, 4.2] | 4.6 [4.6, 4.9] | 8.2 [8.0, 8.7] | -4.3% |
| aws-unpinned | smol-mimalloc | timer1ms | ok | 32.1 [31.7, 32.4] | 207.4 [204.9, 209.5] | n/a (<100000 samples) | -0.3% |
| aws-unpinned | smol-mimalloc | echo64 | ok | 23.7 [23.3, 23.9] | 33.1 [32.1, 33.6] | 49.3 [47.4, 51.4] | -1.0% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.4 [4.3, 4.5] | 5.0 [4.8, 6.2] | 8.8 [8.5, 9.2] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1035.8 [1031.7, 1036.8] | 1211.4 [1209.9, 1212.4] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.2 [4.2, 4.2] | 4.7 [4.7, 4.7] | 9.1 [8.9, 9.7] | baseline |
| aws-unpinned | monoio-legacy | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +11.1% |
| aws-unpinned | monoio-legacy | wake | ok | 4.1 [4.0, 4.2] | 4.7 [4.5, 5.1] | 10.7 [8.7, 18.5] | -7.4% |
| aws-unpinned | monoio-legacy | timer1ms | ok | 1083.9 [1082.4, 1086.5] | 1257.5 [1255.4, 1263.6] | n/a (<100000 samples) | +3.8% |
| aws-unpinned | monoio-legacy | echo64 | ok | 3.9 [3.9, 3.9] | 4.4 [4.4, 4.4] | 8.6 [8.3, 8.7] | -7.0% |
| aws-unpinned | monoio-sqpoll | spawn | ok | 0.3 [0.2, 0.3] | 0.3 [0.2, 0.3] | 0.3 [0.2, 0.4] | +26.5% |
| aws-unpinned | monoio-sqpoll | wake | ok | 4.4 [4.3, 4.6] | 4.9 [4.7, 5.3] | 9.5 [8.9, 10.1] | -3.1% |
| aws-unpinned | monoio-sqpoll | timer1ms | ok | 1034.8 [1030.1, 1037.3] | 1212.4 [1210.9, 1217.0] | n/a (<100000 samples) | +0.1% |
| aws-unpinned | monoio-sqpoll | echo64 | ok | 9.0 [8.8, 9.4] | 10.3 [10.0, 10.6] | 16.2 [15.8, 16.9] | +118.1% |
| aws-unpinned | monoio-coop-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +2.8% |
| aws-unpinned | monoio-coop-taskrun | wake | ok | 4.4 [4.3, 4.5] | 6.2 [5.8, 6.2] | 8.4 [8.3, 9.0] | +23.0% |
| aws-unpinned | monoio-coop-taskrun | timer1ms | ok | 1033.0 [1031.2, 1035.8] | 1209.3 [1204.2, 1213.4] | n/a (<100000 samples) | -0.2% |
| aws-unpinned | monoio-coop-taskrun | echo64 | ok | 4.2 [4.2, 4.2] | 4.7 [4.7, 4.8] | 9.3 [9.1, 9.9] | +0.1% |
| aws-unpinned | monoio-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | +2.6% |
| aws-unpinned | monoio-defer-taskrun | wake | ok | 4.2 [4.0, 4.3] | 4.7 [4.5, 5.4] | 8.3 [7.9, 8.7] | -6.1% |
| aws-unpinned | monoio-defer-taskrun | timer1ms | ok | 1035.3 [1032.2, 1035.8] | 1211.4 [1206.3, 1212.9] | n/a (<100000 samples) | +0.0% |
| aws-unpinned | monoio-defer-taskrun | echo64 | ok | 4.1 [4.0, 4.1] | 4.6 [4.6, 4.6] | 9.0 [8.9, 9.9] | -2.8% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.1] | 4.6 [4.5, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.1 [4.0, 4.2] | 5.0 [4.7, 5.2] | 9.5 [9.0, 15.7] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 26.2 [26.0, 26.7] | 203.2 [200.2, 207.2] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.5 [4.5, 4.5] | 5.1 [5.1, 5.1] | 10.0 [9.6, 11.3] | baseline |
| aws-unpinned | compio-sqpoll | spawn | ok | 0.2 [0.2, 0.2] | 4.6 [4.5, 4.7] | 5.1 [5.0, 5.1] | +13.1% |
| aws-unpinned | compio-sqpoll | wake | ok | 4.4 [4.3, 4.5] | 5.2 [5.1, 6.0] | 10.3 [9.6, 16.7] | +4.7% |
| aws-unpinned | compio-sqpoll | timer1ms | ok | 24.0 [7.3, 26.3] | 197.3 [169.8, 202.2] | n/a (<100000 samples) | -2.9% |
| aws-unpinned | compio-sqpoll | echo64 | ok | 9.8 [9.5, 10.2] | 11.0 [10.8, 11.6] | 17.8 [17.3, 18.6] | +116.4% |
| aws-unpinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | echo64 | ok | 3.6 [3.6, 3.6] | 4.1 [4.1, 4.1] | 7.6 [7.4, 7.9] | baseline |
| aws-unpinned | uring-regbuf | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | echo64 | ok | 3.6 [3.6, 3.6] | 4.1 [4.1, 4.1] | 7.9 [7.6, 9.2] | +1.4% |
| aws-unpinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-unpinned | glommio-base | wake | ok | 6.3 [6.2, 6.5] | 7.6 [7.5, 7.7] | 13.1 [13.0, 13.6] | baseline |
| aws-unpinned | glommio-base | timer1ms | ok | 45.3 [45.2, 46.0] | 224.6 [219.9, 227.1] | n/a (<100000 samples) | baseline |
| aws-unpinned | glommio-base | echo64 | ok | 10.4 [10.4, 10.5] | 11.9 [11.9, 11.9] | 19.2 [19.0, 19.3] | baseline |
| aws-unpinned | monoio-timer-fix | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | wake | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | echo64 | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | wake | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | echo64 | NOT RUN | - | - | - | - |

## host-1: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=18e55e4aafdc9c2049765fa7ee93f5ffeeaaf5dd index_sha256=20794007077b seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | tokio-base | spawn | ok | 6.9 [6.7, 7.1] | 7.7 [7.5, 8.0] | 11.7 [11.5, 11.9] | baseline |
| aws-pinned | tokio-base | wake | ok | 2.7 [2.7, 2.8] | 2.9 [2.9, 3.0] | 4.5 [4.2, 5.1] | baseline |
| aws-pinned | tokio-base | timer1ms | ok | 1060.9 [1060.9, 1061.4] | 1114.6 [1114.1, 1115.1] | n/a (<100000 samples) | baseline |
| aws-pinned | tokio-base | echo64 | ok | 12.3 [12.1, 12.5] | 13.4 [13.2, 13.6] | 21.0 [20.6, 21.3] | baseline |
| aws-pinned | tokio-mimalloc | spawn | ok | 7.0 [6.8, 7.0] | 7.7 [7.6, 7.8] | 11.6 [11.4, 11.7] | -0.3% |
| aws-pinned | tokio-mimalloc | wake | ok | 2.7 [2.7, 2.8] | 3.0 [2.9, 3.0] | 4.7 [4.3, 5.6] | +1.6% |
| aws-pinned | tokio-mimalloc | timer1ms | ok | 1060.9 [1060.9, 1061.4] | 1115.1 [1114.6, 1115.1] | n/a (<100000 samples) | +0.0% |
| aws-pinned | tokio-mimalloc | echo64 | ok | 12.2 [11.7, 12.4] | 13.3 [12.6, 13.5] | 20.8 [19.2, 21.1] | -0.4% |
| aws-pinned | smol-base | spawn | ok | 6.5 [6.3, 6.6] | 6.9 [6.8, 7.0] | 10.9 [10.8, 11.1] | baseline |
| aws-pinned | smol-base | wake | ok | 4.0 [3.9, 4.1] | 4.2 [4.1, 4.3] | 7.5 [7.3, 7.6] | baseline |
| aws-pinned | smol-base | timer1ms | ok | 6.5 [6.4, 6.6] | 7.5 [7.3, 8.3] | n/a (<100000 samples) | baseline |
| aws-pinned | smol-base | echo64 | ok | 14.0 [13.7, 14.1] | 15.2 [15.0, 15.3] | 22.8 [22.4, 22.9] | baseline |
| aws-pinned | smol-mimalloc | spawn | ok | 6.7 [6.5, 6.7] | 7.2 [7.1, 7.3] | 11.1 [11.1, 11.2] | +4.2% |
| aws-pinned | smol-mimalloc | wake | ok | 4.1 [4.0, 4.1] | 4.3 [4.2, 4.4] | 7.7 [7.5, 7.7] | +2.7% |
| aws-pinned | smol-mimalloc | timer1ms | ok | 6.5 [6.5, 6.6] | 7.7 [7.4, 8.5] | n/a (<100000 samples) | +3.3% |
| aws-pinned | smol-mimalloc | echo64 | ok | 14.1 [14.0, 14.2] | 15.2 [15.2, 15.4] | 22.8 [22.7, 23.0] | +0.2% |
| aws-pinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 0.3 [0.2, 0.3] | baseline |
| aws-pinned | monoio-base | wake | ok | 4.2 [4.1, 4.4] | 4.5 [4.3, 4.7] | 8.0 [7.9, 8.2] | baseline |
| aws-pinned | monoio-base | timer1ms | ok | 1004.5 [1004.3, 1005.1] | 1008.6 [1007.9, 1009.2] | n/a (<100000 samples) | baseline |
| aws-pinned | monoio-base | echo64 | ok | 4.7 [4.6, 5.0] | 4.9 [4.8, 5.5] | 9.9 [9.7, 10.2] | baseline |
| aws-pinned | monoio-legacy | spawn | ok | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | +10.4% |
| aws-pinned | monoio-legacy | wake | ok | 3.9 [3.8, 4.0] | 4.1 [4.0, 4.2] | 7.3 [7.2, 7.4] | -6.9% |
| aws-pinned | monoio-legacy | timer1ms | ok | 1054.7 [1054.7, 1054.7] | 1109.0 [1108.0, 1109.0] | n/a (<100000 samples) | +9.9% |
| aws-pinned | monoio-legacy | echo64 | ok | 4.3 [4.3, 4.3] | 4.5 [4.4, 4.8] | 9.4 [9.1, 9.5] | -8.0% |
| aws-pinned | monoio-sqpoll | spawn | ok | 0.2 [0.2, 0.3] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | +11.0% |
| aws-pinned | monoio-sqpoll | wake | ok | 4.2 [4.1, 4.3] | 4.5 [4.3, 4.6] | 7.9 [7.5, 8.0] | +1.4% |
| aws-pinned | monoio-sqpoll | timer1ms | ok | 1005.1 [1004.5, 1005.1] | 1009.2 [1009.2, 1009.9] | n/a (<100000 samples) | +0.1% |
| aws-pinned | monoio-sqpoll | echo64 | ok | 8.8 [8.6, 9.0] | 9.4 [9.2, 9.7] | 14.5 [14.3, 14.8] | +92.7% |
| aws-pinned | monoio-coop-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | +1.6% |
| aws-pinned | monoio-coop-taskrun | wake | ok | 4.2 [4.0, 4.2] | 4.4 [4.2, 4.5] | 7.9 [7.7, 8.0] | -1.5% |
| aws-pinned | monoio-coop-taskrun | timer1ms | ok | 1004.5 [1004.5, 1004.5] | 1008.6 [1008.6, 1008.9] | n/a (<100000 samples) | +0.0% |
| aws-pinned | monoio-coop-taskrun | echo64 | ok | 4.6 [4.6, 4.7] | 4.8 [4.8, 5.4] | 9.9 [9.7, 9.9] | -1.1% |
| aws-pinned | monoio-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 0.3 [0.3, 0.3] | -0.2% |
| aws-pinned | monoio-defer-taskrun | wake | ok | 3.9 [3.8, 3.9] | 4.1 [4.0, 4.1] | 7.5 [7.4, 7.6] | -8.6% |
| aws-pinned | monoio-defer-taskrun | timer1ms | ok | 1004.5 [1004.5, 1004.8] | 1008.6 [1008.4, 1008.9] | n/a (<100000 samples) | +0.0% |
| aws-pinned | monoio-defer-taskrun | echo64 | ok | 4.7 [4.5, 5.1] | 5.0 [4.7, 5.2] | 9.9 [9.7, 10.3] | +1.5% |
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.4 [4.4, 4.4] | 4.6 [4.6, 4.6] | baseline |
| aws-pinned | compio-base | wake | ok | 3.8 [3.7, 3.9] | 4.1 [4.0, 4.3] | 7.5 [7.3, 7.6] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 4.1 [3.8, 4.2] | 4.9 [4.5, 5.3] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.0 [4.8, 5.0] | 5.2 [5.1, 5.2] | 10.5 [10.1, 10.5] | baseline |
| aws-pinned | compio-sqpoll | spawn | ok | 0.2 [0.2, 0.2] | 4.9 [4.9, 4.9] | 5.1 [5.1, 5.2] | +11.2% |
| aws-pinned | compio-sqpoll | wake | ok | 4.2 [4.1, 4.3] | 4.6 [4.4, 4.8] | 8.0 [7.9, 8.1] | +11.8% |
| aws-pinned | compio-sqpoll | timer1ms | ok | 4.5 [4.4, 4.7] | 5.4 [5.3, 5.7] | n/a (<100000 samples) | +10.2% |
| aws-pinned | compio-sqpoll | echo64 | ok | 9.7 [9.5, 9.9] | 10.3 [10.2, 10.5] | 16.4 [15.9, 17.4] | +99.7% |
| aws-pinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-base | echo64 | ok | 4.0 [3.7, 4.4] | 4.1 [3.8, 4.7] | 8.9 [7.7, 9.5] | baseline |
| aws-pinned | uring-regbuf | spawn | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | wake | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | uring-regbuf | echo64 | ok | 4.0 [3.8, 4.6] | 4.1 [4.1, 4.7] | 8.9 [8.3, 9.6] | +0.4% |
| aws-pinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-pinned | glommio-base | wake | ok | 6.9 [6.8, 7.0] | 8.2 [8.0, 8.4] | 12.7 [12.4, 12.9] | baseline |
| aws-pinned | glommio-base | timer1ms | ok | 10.4 [10.2, 10.6] | 11.6 [11.4, 12.4] | n/a (<100000 samples) | baseline |
| aws-pinned | glommio-base | echo64 | ok | 11.7 [11.4, 12.0] | 12.6 [12.4, 12.9] | 20.6 [20.4, 20.9] | baseline |
| aws-pinned | monoio-timer-fix | spawn | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | wake | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | monoio-timer-fix | echo64 | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | spawn | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | wake | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | timer1ms | NOT RUN | - | - | - | - |
| aws-pinned | nic-busypoll | echo64 | NOT RUN | - | - | - | - |
| aws-unpinned | tokio-base | spawn | ok | 7.2 [7.0, 7.3] | 8.5 [7.9, 8.6] | 14.2 [12.8, 15.6] | baseline |
| aws-unpinned | tokio-base | wake | ok | 2.8 [2.8, 3.0] | 3.3 [3.2, 3.4] | 6.2 [5.7, 6.4] | baseline |
| aws-unpinned | tokio-base | timer1ms | ok | 1334.8 [1247.7, 1386.5] | 1596.4 [1528.3, 1684.5] | n/a (<100000 samples) | baseline |
| aws-unpinned | tokio-base | echo64 | ok | 21.2 [20.9, 21.3] | 32.5 [28.9, 33.2] | 46.5 [37.9, 49.4] | baseline |
| aws-unpinned | tokio-mimalloc | spawn | ok | 7.0 [6.7, 7.2] | 8.0 [7.7, 8.5] | 13.1 [11.6, 14.4] | -5.1% |
| aws-unpinned | tokio-mimalloc | wake | ok | 2.9 [2.8, 3.0] | 3.3 [3.2, 3.9] | 6.3 [5.7, 9.1] | +1.9% |
| aws-unpinned | tokio-mimalloc | timer1ms | ok | 1309.7 [1179.1, 1356.3] | 1581.6 [1494.0, 1663.0] | n/a (<100000 samples) | -0.9% |
| aws-unpinned | tokio-mimalloc | echo64 | ok | 20.9 [20.7, 21.1] | 32.2 [28.9, 33.3] | 45.1 [38.0, 52.3] | -1.0% |
| aws-unpinned | smol-base | spawn | ok | 6.8 [6.5, 7.1] | 7.6 [7.1, 8.0] | 12.5 [11.7, 18.4] | baseline |
| aws-unpinned | smol-base | wake | ok | 4.2 [3.9, 4.3] | 4.7 [4.4, 5.3] | 8.1 [7.6, 8.3] | baseline |
| aws-unpinned | smol-base | timer1ms | ok | 31.2 [28.4, 54.6] | 186.4 [150.9, 238.8] | n/a (<100000 samples) | baseline |
| aws-unpinned | smol-base | echo64 | ok | 23.0 [22.7, 23.1] | 31.6 [29.8, 34.1] | 46.5 [40.1, 50.8] | baseline |
| aws-unpinned | smol-mimalloc | spawn | ok | 6.9 [6.1, 7.1] | 7.7 [7.3, 8.0] | 14.3 [12.7, 19.0] | +2.5% |
| aws-unpinned | smol-mimalloc | wake | ok | 4.1 [3.9, 4.3] | 4.9 [4.6, 5.8] | 8.9 [7.8, 11.7] | +4.0% |
| aws-unpinned | smol-mimalloc | timer1ms | ok | 31.3 [29.0, 45.8] | 196.5 [146.0, 239.1] | n/a (<100000 samples) | +5.5% |
| aws-unpinned | smol-mimalloc | echo64 | ok | 22.9 [16.3, 23.2] | 30.9 [29.1, 33.4] | 44.3 [38.7, 48.6] | -2.0% |
| aws-unpinned | monoio-base | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | baseline |
| aws-unpinned | monoio-base | wake | ok | 4.3 [4.2, 4.5] | 5.0 [4.7, 5.9] | 8.3 [7.8, 8.8] | baseline |
| aws-unpinned | monoio-base | timer1ms | ok | 1031.2 [1028.4, 1069.1] | 1205.8 [1148.4, 1249.3] | n/a (<100000 samples) | baseline |
| aws-unpinned | monoio-base | echo64 | ok | 4.3 [4.0, 4.5] | 4.8 [4.1, 4.8] | 9.2 [8.4, 9.6] | baseline |
| aws-unpinned | monoio-legacy | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | +11.5% |
| aws-unpinned | monoio-legacy | wake | ok | 4.0 [3.9, 4.1] | 4.5 [4.1, 5.0] | 7.9 [7.5, 13.9] | -9.1% |
| aws-unpinned | monoio-legacy | timer1ms | ok | 1081.3 [1077.8, 1119.7] | 1255.4 [1201.2, 1303.6] | n/a (<100000 samples) | +4.1% |
| aws-unpinned | monoio-legacy | echo64 | ok | 4.2 [3.9, 4.2] | 4.4 [4.1, 4.5] | 9.0 [8.3, 9.3] | -7.1% |
| aws-unpinned | monoio-sqpoll | spawn | ok | 0.2 [0.2, 0.3] | 0.3 [0.2, 0.3] | 0.3 [0.2, 0.3] | +13.8% |
| aws-unpinned | monoio-sqpoll | wake | ok | 4.4 [4.3, 4.5] | 4.8 [4.6, 5.0] | 8.7 [8.3, 9.0] | -3.8% |
| aws-unpinned | monoio-sqpoll | timer1ms | ok | 1029.4 [1026.6, 1039.4] | 1202.2 [1156.1, 1243.1] | n/a (<100000 samples) | -0.3% |
| aws-unpinned | monoio-sqpoll | echo64 | ok | 9.1 [8.9, 9.4] | 10.2 [9.9, 11.4] | 15.8 [14.7, 17.1] | +114.1% |
| aws-unpinned | monoio-coop-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 0.3 [0.2, 0.3] | +4.8% |
| aws-unpinned | monoio-coop-taskrun | wake | ok | 4.3 [4.2, 4.5] | 5.9 [5.0, 6.5] | 8.1 [7.5, 8.6] | +18.4% |
| aws-unpinned | monoio-coop-taskrun | timer1ms | ok | 1031.2 [1026.6, 1065.0] | 1191.4 [1142.3, 1253.4] | n/a (<100000 samples) | -1.2% |
| aws-unpinned | monoio-coop-taskrun | echo64 | ok | 4.5 [4.0, 4.5] | 4.8 [4.4, 4.8] | 9.6 [8.7, 9.8] | +0.4% |
| aws-unpinned | monoio-defer-taskrun | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | +2.7% |
| aws-unpinned | monoio-defer-taskrun | wake | ok | 4.0 [3.9, 4.2] | 4.5 [4.3, 6.2] | 7.6 [7.4, 8.0] | -9.3% |
| aws-unpinned | monoio-defer-taskrun | timer1ms | ok | 1029.4 [1026.0, 1070.1] | 1201.2 [1129.5, 1254.4] | n/a (<100000 samples) | -0.4% |
| aws-unpinned | monoio-defer-taskrun | echo64 | ok | 4.2 [3.8, 4.4] | 4.6 [4.0, 4.7] | 8.9 [8.3, 9.4] | -2.5% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [3.9, 4.3] | 4.6 [4.6, 6.5] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.0 [3.8, 4.3] | 4.9 [4.8, 5.1] | 12.2 [8.5, 18.2] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 29.1 [22.6, 47.6] | 207.3 [121.3, 236.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.8 [4.4, 4.9] | 5.1 [4.8, 5.2] | 10.4 [9.5, 10.5] | baseline |
| aws-unpinned | compio-sqpoll | spawn | ok | 0.2 [0.2, 0.2] | 4.7 [4.4, 4.9] | 5.2 [5.1, 6.1] | +14.4% |
| aws-unpinned | compio-sqpoll | wake | ok | 4.4 [4.0, 4.4] | 5.2 [4.9, 6.1] | 9.4 [8.5, 16.2] | +6.1% |
| aws-unpinned | compio-sqpoll | timer1ms | ok | 25.8 [22.8, 35.0] | 196.1 [139.5, 239.1] | n/a (<100000 samples) | -5.4% |
| aws-unpinned | compio-sqpoll | echo64 | ok | 9.8 [9.4, 10.0] | 10.7 [10.0, 11.3] | 17.8 [16.0, 19.1] | +108.7% |
| aws-unpinned | uring-base | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-base | echo64 | ok | 3.8 [3.6, 3.9] | 4.1 [3.8, 4.1] | 8.1 [7.3, 8.3] | baseline |
| aws-unpinned | uring-regbuf | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | wake | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | uring-regbuf | echo64 | ok | 3.9 [3.4, 3.9] | 4.1 [3.6, 4.2] | 8.1 [6.7, 8.4] | +1.5% |
| aws-unpinned | glommio-base | spawn | ok | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | baseline |
| aws-unpinned | glommio-base | wake | ok | 6.4 [6.0, 6.7] | 7.5 [6.9, 7.7] | 12.5 [11.0, 13.0] | baseline |
| aws-unpinned | glommio-base | timer1ms | ok | 45.5 [42.4, 64.6] | 223.0 [162.9, 251.0] | n/a (<100000 samples) | baseline |
| aws-unpinned | glommio-base | echo64 | ok | 11.3 [10.0, 11.4] | 12.2 [11.1, 12.3] | 19.8 [17.9, 21.1] | baseline |
| aws-unpinned | monoio-timer-fix | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | wake | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | monoio-timer-fix | echo64 | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | spawn | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | wake | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | timer1ms | NOT RUN | - | - | - | - |
| aws-unpinned | nic-busypoll | echo64 | NOT RUN | - | - | - | - |

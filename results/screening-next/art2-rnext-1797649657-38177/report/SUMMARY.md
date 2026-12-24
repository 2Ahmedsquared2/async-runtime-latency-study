# Round-1 percentiles (aws-monoio-r4, aws-smol-r3, aws-tokio-r3, 2 hosts, n=10 per cell)

Input: 1280 runs, commit df5a5ee4c5e48861ceb5a15fd4a513cfea60d008.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (32 of 32 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-base | echo64 | 10 | 3.9 [3.9, 4.0] | 4.1 [4.0, 4.1] | 8.4 [8.3, 8.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-base | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-base | timer1ms | 10 | 1026.3 [1026.0, 1027.1] | 1143.3 [1121.3, 1153.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-base | wake | 10 | 4.3 [4.1, 4.3] | 4.9 [4.4, 5.8] | 7.8 [7.6, 8.1] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd | echo64 | 10 | 3.9 [3.9, 3.9] | 4.1 [4.0, 4.1] | 8.4 [8.3, 8.5] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd | timer1ms | 10 | 25.6 [25.2, 26.3] | 129.0 [118.1, 149.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd | wake | 10 | 4.3 [4.1, 4.4] | 4.6 [4.4, 5.1] | 8.0 [7.8, 8.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3 | echo64 | 10 | 4.0 [3.9, 4.0] | 4.1 [4.1, 4.2] | 8.5 [8.4, 8.6] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3 | timer1ms | 10 | 25.2 [25.1, 25.4] | 148.3 [132.4, 156.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3 | wake | 10 | 4.1 [4.0, 4.1] | 4.5 [4.2, 5.7] | 7.4 [7.1, 7.5] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-coop | echo64 | 10 | 3.9 [3.9, 3.9] | 4.1 [4.0, 4.1] | 8.4 [8.3, 8.5] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-coop | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-coop | timer1ms | 10 | 25.0 [25.0, 25.1] | 136.2 [119.8, 154.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-coop | wake | 10 | 3.9 [3.0, 4.0] | 4.2 [4.0, 5.0] | 7.3 [6.6, 7.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | echo64 | 10 | 3.9 [3.9, 3.9] | 4.1 [4.0, 4.1] | 8.4 [8.3, 8.5] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | timer1ms | 10 | 25.1 [24.9, 25.2] | 136.4 [119.1, 140.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | wake | 10 | 4.1 [3.9, 4.1] | 4.2 [4.2, 4.3] | 7.5 [7.3, 7.6] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | echo64 | 10 | 3.9 [3.9, 3.9] | 4.1 [4.0, 4.1] | 8.4 [8.3, 8.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | timer1ms | 10 | 25.1 [25.0, 25.3] | 136.6 [119.5, 143.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host0.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | wake | 10 | 4.0 [3.9, 4.1] | 4.2 [4.1, 4.3] | 7.3 [7.2, 7.6] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-base | echo64 | 10 | 4.0 [4.0, 4.0] | 4.8 [4.7, 4.8] | 9.4 [9.3, 9.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-base | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-base | timer1ms | 10 | 1027.1 [1027.1, 1027.6] | 1194.5 [1191.9, 1200.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-base | wake | 10 | 4.4 [4.1, 4.4] | 4.9 [4.7, 5.9] | 8.7 [8.3, 9.2] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd | echo64 | 10 | 4.0 [4.0, 4.0] | 4.8 [4.7, 4.8] | 9.4 [9.4, 9.5] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd | timer1ms | 10 | 26.9 [26.6, 27.3] | 187.5 [186.6, 191.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd | wake | 10 | 4.4 [4.2, 4.5] | 4.9 [4.8, 5.8] | 9.1 [8.6, 9.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3 | echo64 | 10 | 4.0 [4.0, 4.0] | 4.8 [4.7, 4.8] | 9.3 [9.3, 9.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3 | timer1ms | 10 | 26.9 [26.8, 27.1] | 188.0 [186.9, 192.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3 | wake | 10 | 4.1 [4.0, 4.3] | 4.6 [4.5, 4.8] | 8.5 [8.3, 8.7] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-coop | echo64 | 10 | 4.0 [3.9, 4.0] | 4.7 [4.7, 4.8] | 9.3 [9.3, 9.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-coop | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-coop | timer1ms | 10 | 27.0 [26.8, 27.1] | 187.3 [186.9, 189.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-coop | wake | 10 | 4.2 [4.1, 4.3] | 4.6 [4.5, 4.7] | 8.5 [8.4, 8.8] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | echo64 | 10 | 4.0 [4.0, 4.0] | 4.8 [4.8, 4.8] | 9.3 [9.3, 9.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | timer1ms | 10 | 26.9 [26.8, 27.1] | 187.7 [187.3, 188.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-cq4096 | wake | 10 | 4.2 [4.1, 4.2] | 4.7 [4.6, 5.6] | 8.5 [7.8, 8.7] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | echo64 | 10 | 4.0 [4.0, 4.0] | 4.8 [4.7, 4.8] | 9.3 [9.3, 9.4] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | timer1ms | 10 | 26.8 [26.8, 27.0] | 188.5 [186.8, 190.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-r4 | index-host1.csv | monoio-knob | monoio-timerfd-pin3-entries4096 | wake | 10 | 4.1 [4.0, 4.2] | 4.6 [4.5, 4.7] | 8.5 [8.2, 8.7] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-base | echo64 | 10 | 23.0 [22.9, 23.2] | 27.9 [27.3, 30.7] | 34.0 [32.2, 41.0] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-base | spawn | 10 | 6.5 [6.3, 6.6] | 7.0 [6.8, 7.6] | 12.4 [11.1, 14.5] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-base | timer1ms | 10 | 26.8 [26.5, 28.2] | 129.3 [120.6, 170.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-base | wake | 10 | 4.0 [3.9, 4.1] | 4.3 [4.1, 4.4] | 7.4 [7.1, 7.6] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3 | echo64 | 10 | 23.0 [15.8, 23.4] | 27.8 [26.2, 30.7] | 33.3 [31.0, 38.5] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3 | spawn | 10 | 5.1 [3.6, 5.3] | 5.8 [5.6, 7.2] | 9.5 [8.9, 15.1] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3 | timer1ms | 10 | 26.1 [26.0, 26.3] | 128.7 [120.5, 143.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3 | wake | 10 | 2.7 [2.6, 2.8] | 2.8 [2.7, 2.9] | 5.0 [4.2, 5.4] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-nodelayoff | echo64 | 10 | 23.0 [22.8, 23.1] | 27.7 [27.2, 28.8] | 32.8 [31.6, 35.5] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-nodelayoff | spawn | 10 | 5.1 [3.4, 5.2] | 5.8 [5.5, 7.1] | 9.2 [8.9, 11.1] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-nodelayoff | timer1ms | 10 | 26.2 [26.0, 26.4] | 122.0 [120.6, 142.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-nodelayoff | wake | 10 | 2.5 [2.0, 2.7] | 2.8 [2.7, 3.9] | 5.0 [3.7, 5.7] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-rcvbuf16k | echo64 | 10 | 23.0 [22.7, 23.4] | 27.8 [27.1, 29.9] | 33.7 [32.3, 38.1] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-rcvbuf16k | spawn | 10 | 5.1 [5.0, 5.2] | 6.1 [5.5, 7.1] | 9.1 [8.9, 11.2] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-rcvbuf16k | timer1ms | 10 | 26.2 [26.1, 26.5] | 145.2 [120.9, 152.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-rcvbuf16k | wake | 10 | 2.6 [2.5, 2.7] | 2.8 [2.7, 2.8] | 4.1 [3.8, 5.3] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-sndbuf16k | echo64 | 10 | 23.1 [22.8, 23.3] | 28.5 [27.7, 30.3] | 35.2 [32.3, 39.3] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-sndbuf16k | spawn | 10 | 5.1 [4.2, 5.3] | 6.5 [5.6, 7.1] | 9.3 [8.9, 12.9] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-sndbuf16k | timer1ms | 10 | 26.2 [26.1, 26.4] | 128.4 [120.4, 140.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host0.csv | smol | smol-pin3-sndbuf16k | wake | 10 | 2.6 [2.6, 2.7] | 2.7 [2.7, 2.8] | 4.0 [3.7, 4.6] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-base | echo64 | 10 | 23.3 [23.1, 23.6] | 32.5 [31.2, 32.6] | 45.5 [44.3, 47.7] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-base | spawn | 10 | 6.7 [6.5, 6.9] | 7.7 [7.5, 7.8] | 13.3 [12.9, 16.1] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-base | timer1ms | 10 | 27.3 [27.1, 27.7] | 187.6 [184.3, 191.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-base | wake | 10 | 4.2 [4.0, 4.3] | 5.1 [4.7, 5.6] | 10.5 [8.9, 13.8] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3 | echo64 | 10 | 23.5 [16.4, 23.7] | 32.4 [31.0, 32.7] | 44.5 [42.4, 45.4] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3 | spawn | 10 | 5.2 [5.2, 5.5] | 5.9 [5.9, 6.3] | 10.3 [10.2, 10.8] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3 | timer1ms | 10 | 28.1 [27.7, 28.2] | 187.8 [183.3, 190.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3 | wake | 10 | 2.7 [2.6, 2.9] | 3.0 [3.0, 3.2] | 5.3 [4.5, 6.2] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-nodelayoff | echo64 | 10 | 23.2 [23.0, 23.4] | 32.2 [31.3, 32.5] | 43.0 [41.6, 45.7] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-nodelayoff | spawn | 10 | 5.4 [5.2, 5.5] | 6.2 [6.1, 7.1] | 10.8 [10.6, 17.2] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-nodelayoff | timer1ms | 10 | 28.1 [28.0, 28.3] | 189.7 [187.4, 192.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-nodelayoff | wake | 10 | 2.7 [2.6, 2.8] | 3.1 [3.0, 3.1] | 5.6 [5.1, 5.9] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-rcvbuf16k | echo64 | 10 | 23.5 [23.2, 23.7] | 32.5 [31.6, 32.6] | 43.6 [42.6, 46.1] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-rcvbuf16k | spawn | 10 | 5.4 [5.4, 5.6] | 6.2 [6.1, 6.4] | 10.7 [10.6, 11.0] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-rcvbuf16k | timer1ms | 10 | 28.1 [28.0, 28.3] | 187.5 [185.3, 190.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-rcvbuf16k | wake | 10 | 2.7 [2.6, 2.8] | 3.0 [2.9, 4.0] | 5.6 [4.6, 5.9] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-sndbuf16k | echo64 | 10 | 23.3 [16.5, 23.4] | 32.4 [30.8, 32.5] | 44.7 [41.7, 45.6] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-sndbuf16k | spawn | 10 | 5.4 [5.1, 5.6] | 6.6 [6.2, 7.1] | 11.4 [10.7, 19.4] | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-sndbuf16k | timer1ms | 10 | 28.0 [27.9, 28.2] | 188.1 [187.3, 192.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r3 | index-host1.csv | smol | smol-pin3-sndbuf16k | wake | 10 | 2.7 [2.3, 2.8] | 3.2 [3.0, 4.9] | 5.9 [5.5, 6.2] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-aa | echo64 | 10 | 21.1 [20.9, 21.2] | 29.5 [28.5, 30.1] | 41.0 [37.2, 41.4] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-aa | spawn | 10 | 6.8 [6.7, 7.0] | 7.8 [7.6, 8.0] | 12.3 [11.9, 13.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1226.8 [1093.6, 1294.3] | 1499.1 [1459.2, 1539.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-aa | wake | 10 | 2.6 [2.6, 2.8] | 3.0 [2.9, 3.2] | 5.6 [5.3, 5.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-base | echo64 | 10 | 21.1 [20.8, 21.3] | 29.3 [28.2, 30.1] | 39.3 [34.9, 40.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-base | spawn | 10 | 6.7 [6.6, 6.9] | 7.7 [7.6, 8.0] | 12.0 [11.6, 13.1] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-base | timer1ms | 10 | 1242.6 [1095.7, 1303.6] | 1493.0 [1447.9, 1550.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-base | wake | 10 | 2.7 [2.6, 2.8] | 3.0 [2.9, 3.2] | 5.5 [5.4, 5.8] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-gqi127 | echo64 | 10 | 21.1 [20.9, 21.2] | 29.4 [28.2, 30.3] | 39.2 [36.6, 41.6] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-gqi127 | spawn | 10 | 6.6 [6.5, 6.8] | 7.6 [7.5, 7.7] | 12.2 [11.8, 12.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-gqi127 | timer1ms | 10 | 1288.7 [1223.2, 1308.2] | 1509.4 [1477.6, 1539.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-gqi127 | wake | 10 | 2.8 [2.7, 2.9] | 3.1 [2.9, 3.7] | 6.0 [5.6, 8.2] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-keepalive100 | echo64 | 10 | 21.0 [20.8, 21.2] | 29.4 [28.2, 30.1] | 39.9 [34.9, 41.5] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-keepalive100 | spawn | 10 | 6.7 [6.7, 6.9] | 7.7 [7.6, 7.8] | 12.7 [11.9, 13.6] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-keepalive100 | timer1ms | 10 | 1268.7 [1180.7, 1304.6] | 1513.5 [1488.9, 1534.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-keepalive100 | wake | 10 | 2.7 [2.6, 3.0] | 3.1 [2.9, 3.6] | 5.8 [5.3, 6.1] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-workers1 | echo64 | 10 | 20.8 [20.7, 21.0] | 29.6 [28.4, 30.2] | 40.0 [36.8, 40.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-workers1 | spawn | 10 | 6.2 [6.0, 6.4] | 7.4 [7.0, 7.7] | 11.5 [11.2, 14.2] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-workers1 | timer1ms | 10 | 1298.9 [1181.7, 1321.5] | 1514.0 [1477.6, 1554.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host0.csv | tokio-knob | tokio-workers1 | wake | 10 | 2.7 [2.7, 2.8] | 2.9 [2.9, 3.4] | 5.5 [5.4, 6.2] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-aa | echo64 | 10 | 21.4 [21.2, 21.6] | 31.1 [30.4, 31.8] | 44.8 [43.0, 47.4] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-aa | spawn | 10 | 7.0 [6.8, 7.1] | 8.2 [8.1, 8.4] | 14.4 [13.5, 14.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1304.6 [1273.9, 1304.6] | 1565.7 [1551.4, 1574.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-aa | wake | 10 | 2.8 [2.7, 2.9] | 3.2 [3.1, 3.4] | 6.6 [6.4, 6.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-base | echo64 | 10 | 21.2 [21.0, 21.3] | 31.2 [30.6, 32.0] | 45.2 [42.7, 48.4] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-base | spawn | 10 | 7.0 [7.0, 7.2] | 8.3 [8.3, 8.6] | 14.5 [14.0, 14.9] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-base | timer1ms | 10 | 1253.4 [1094.7, 1304.6] | 1551.9 [1487.9, 1569.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-base | wake | 10 | 2.8 [2.6, 2.9] | 3.3 [3.2, 4.1] | 6.3 [6.0, 6.7] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-gqi127 | echo64 | 10 | 21.4 [21.2, 21.6] | 31.9 [31.4, 32.1] | 46.2 [44.5, 48.4] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-gqi127 | spawn | 10 | 7.0 [6.8, 7.1] | 8.2 [8.1, 8.4] | 14.6 [13.3, 15.5] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-gqi127 | timer1ms | 10 | 1261.6 [1140.7, 1294.3] | 1544.7 [1452.5, 1559.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-gqi127 | wake | 10 | 2.9 [2.8, 3.0] | 3.2 [3.2, 3.4] | 6.5 [6.2, 7.0] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-keepalive100 | echo64 | 10 | 21.4 [21.3, 21.6] | 31.2 [30.9, 31.7] | 44.6 [41.8, 46.8] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-keepalive100 | spawn | 10 | 7.1 [7.1, 7.2] | 8.4 [8.2, 8.7] | 14.8 [14.5, 15.4] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-keepalive100 | timer1ms | 10 | 1273.9 [1156.1, 1294.3] | 1544.7 [1515.5, 1560.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-keepalive100 | wake | 10 | 2.9 [2.8, 3.0] | 3.3 [3.2, 3.9] | 6.5 [6.3, 8.5] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-workers1 | echo64 | 10 | 21.3 [21.2, 21.4] | 31.8 [30.3, 32.2] | 43.2 [41.8, 48.1] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-workers1 | spawn | 10 | 6.4 [6.2, 6.6] | 7.6 [7.3, 7.7] | 12.8 [12.5, 13.6] | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-workers1 | timer1ms | 10 | 1304.6 [1212.9, 1304.6] | 1567.7 [1549.8, 1570.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r3 | index-host1.csv | tokio-knob | tokio-workers1 | wake | 10 | 2.9 [2.8, 3.0] | 3.3 [3.1, 3.4] | 6.8 [6.3, 7.3] | n/a [n/a, n/a] |

# Round-1 percentiles (aws-smol-a10a, aws-smol-a10a-timer, aws-tokio-a10a, aws-tokio-a10a-timer, 2 hosts, n=10 per cell)

Input: 1840 runs, commit beb9bd2a5772f7eb3e0773ca8ddfb2ab2d9b3f84.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (64 of 64 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-smol-a10a | index-host0.csv | smol | smol-aa | echo64 | 10 | 22.8 [22.5, 23.0] | 30.7 [30.4, 30.9] | 40.1 [39.4, 41.7] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-aa | spawn | 10 | 6.8 [6.7, 7.0] | 7.7 [7.6, 7.9] | 13.0 [12.3, 15.0] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-aa | timer1ms | 10 | 29.3 [29.2, 29.6] | 146.2 [144.1, 146.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-aa | wake | 10 | 4.1 [3.4, 4.3] | 4.7 [4.5, 5.8] | 8.0 [7.6, 8.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-base | echo64 | 10 | 22.8 [22.6, 22.9] | 30.9 [30.3, 31.1] | 39.9 [39.0, 41.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-base | spawn | 10 | 6.8 [6.6, 6.9] | 7.7 [7.5, 7.9] | 14.2 [12.4, 16.9] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-base | timer1ms | 10 | 29.2 [29.1, 29.6] | 145.4 [143.4, 146.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-base | wake | 10 | 4.0 [3.5, 4.2] | 4.6 [4.1, 5.4] | 7.9 [7.0, 8.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final | echo64 | 10 | 23.0 [22.4, 23.3] | 30.9 [30.0, 31.1] | 39.1 [38.4, 40.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final | spawn | 10 | 5.4 [5.3, 5.5] | 6.1 [6.0, 7.2] | 9.9 [9.8, 12.0] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final | timer1ms | 10 | 28.8 [28.6, 29.1] | 141.2 [138.9, 144.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final | wake | 10 | 2.7 [2.6, 2.8] | 3.0 [2.9, 4.0] | 4.8 [4.3, 5.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-knobpath | echo64 | 10 | 22.8 [22.5, 22.9] | 31.0 [30.1, 31.3] | 39.8 [38.6, 40.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-knobpath | spawn | 10 | 5.3 [5.3, 5.4] | 6.0 [6.0, 6.7] | 10.0 [9.9, 10.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-knobpath | timer1ms | 10 | 29.0 [27.7, 29.2] | 144.5 [138.9, 145.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-knobpath | wake | 10 | 2.6 [2.6, 2.8] | 2.9 [2.8, 3.1] | 4.8 [3.9, 5.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-mimalloc | echo64 | 10 | 23.0 [22.8, 23.2] | 30.9 [30.7, 31.1] | 39.6 [39.4, 39.9] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-mimalloc | spawn | 10 | 5.6 [5.5, 6.1] | 6.3 [6.2, 7.5] | 10.4 [10.2, 12.9] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-mimalloc | timer1ms | 10 | 29.0 [28.9, 29.2] | 146.3 [143.6, 146.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-mimalloc | wake | 10 | 2.7 [2.6, 2.8] | 3.0 [2.9, 3.1] | 5.2 [4.8, 5.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-slack1 | echo64 | 10 | 23.0 [16.4, 23.2] | 30.9 [29.4, 31.4] | 39.8 [38.3, 40.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-slack1 | spawn | 10 | 5.4 [5.3, 5.5] | 6.1 [6.0, 6.7] | 10.0 [9.8, 11.5] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-slack1 | timer1ms | 10 | 28.8 [27.9, 28.9] | 143.0 [137.3, 146.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-slack1 | wake | 10 | 2.7 [2.2, 2.9] | 3.1 [3.0, 4.2] | 5.5 [4.6, 5.9] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spin1000 | echo64 | 10 | 42.2 [42.1, 42.4] | 50.2 [50.1, 50.9] | 52.3 [52.2, 53.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spin1000 | spawn | 10 | 38.0 [37.8, 38.3] | 45.6 [45.4, 46.0] | 47.8 [47.7, 48.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spin1000 | timer1ms | 10 | 1.2 [1.2, 1.2] | 1.5 [1.5, 1.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spin1000 | wake | 10 | 32.0 [31.2, 34.4] | 39.9 [39.0, 41.8] | 41.7 [40.8, 45.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spinforever | echo64 | 10 | 36.8 [36.3, 37.0] | 43.8 [43.4, 44.2] | 46.7 [46.0, 47.5] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spinforever | spawn | 10 | 32.4 [32.3, 32.5] | 39.1 [38.8, 39.5] | 41.4 [41.1, 41.5] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spinforever | timer1ms | 10 | 25.4 [24.2, 26.8] | 33.3 [33.1, 33.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host0.csv | smol | smol-final-spinforever | wake | 10 | 25.6 [25.6, 25.6] | 32.6 [32.6, 32.8] | 34.4 [34.2, 34.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-aa | echo64 | 10 | 23.1 [22.9, 23.2] | 30.1 [29.4, 30.6] | 44.8 [42.2, 48.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-aa | spawn | 10 | 7.3 [7.1, 7.4] | 7.9 [7.7, 8.2] | 13.9 [13.4, 20.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-aa | timer1ms | 10 | 33.3 [32.7, 33.4] | 167.2 [166.9, 173.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-aa | wake | 10 | 4.4 [3.1, 4.5] | 4.7 [4.4, 5.5] | 8.6 [7.7, 11.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-base | echo64 | 10 | 22.9 [22.7, 23.2] | 29.5 [28.9, 29.7] | 42.3 [40.5, 44.0] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-base | spawn | 10 | 7.1 [7.0, 7.3] | 7.7 [7.6, 8.0] | 13.5 [13.1, 17.5] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-base | timer1ms | 10 | 33.4 [33.2, 33.5] | 168.3 [167.0, 173.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-base | wake | 10 | 4.5 [4.3, 4.7] | 4.9 [4.7, 5.8] | 8.9 [8.5, 9.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final | echo64 | 10 | 23.0 [22.6, 23.3] | 29.3 [28.8, 29.8] | 39.9 [38.1, 40.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final | spawn | 10 | 5.8 [5.7, 5.9] | 6.4 [6.2, 8.1] | 11.2 [10.7, 15.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final | timer1ms | 10 | 33.4 [33.1, 33.5] | 167.8 [166.5, 169.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final | wake | 10 | 2.9 [2.8, 3.0] | 3.1 [3.1, 3.3] | 6.2 [6.0, 6.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-knobpath | echo64 | 10 | 22.9 [22.7, 23.1] | 29.6 [29.1, 30.3] | 41.2 [39.2, 42.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-knobpath | spawn | 10 | 5.8 [5.6, 5.9] | 6.3 [6.1, 7.5] | 11.1 [10.7, 12.7] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-knobpath | timer1ms | 10 | 33.6 [33.5, 33.7] | 168.1 [166.9, 173.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-knobpath | wake | 10 | 2.9 [2.7, 3.0] | 3.2 [3.1, 4.6] | 6.1 [5.9, 6.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-mimalloc | echo64 | 10 | 23.3 [23.1, 23.6] | 29.7 [29.4, 30.7] | 41.4 [40.2, 43.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-mimalloc | spawn | 10 | 5.7 [4.9, 5.9] | 6.4 [6.2, 7.9] | 11.1 [10.6, 16.4] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-mimalloc | timer1ms | 10 | 33.6 [32.6, 33.7] | 167.6 [167.2, 173.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-mimalloc | wake | 10 | 3.0 [3.0, 4.2] | 3.3 [3.2, 5.2] | 6.3 [6.2, 7.8] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-slack1 | echo64 | 10 | 22.9 [16.5, 23.3] | 29.6 [27.7, 30.4] | 41.4 [36.2, 45.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-slack1 | spawn | 10 | 5.7 [5.5, 5.8] | 6.4 [6.2, 8.2] | 11.1 [10.7, 17.7] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-slack1 | timer1ms | 10 | 33.3 [32.3, 33.5] | 167.4 [166.8, 169.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-slack1 | wake | 10 | 2.9 [2.8, 3.0] | 3.2 [3.0, 3.6] | 6.1 [5.9, 6.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spin1000 | echo64 | 10 | 47.9 [47.8, 48.1] | 52.3 [52.1, 52.5] | 60.1 [58.5, 61.6] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spin1000 | spawn | 10 | 43.7 [43.4, 44.1] | 47.7 [47.4, 48.2] | 55.0 [54.3, 56.3] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spin1000 | timer1ms | 10 | 1.3 [1.3, 1.3] | 1.6 [1.6, 1.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spin1000 | wake | 10 | 36.8 [36.7, 37.8] | 40.7 [40.4, 42.2] | 47.1 [46.6, 50.1] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spinforever | echo64 | 10 | 41.8 [41.6, 41.9] | 45.9 [45.3, 46.1] | 52.1 [51.6, 54.3] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spinforever | spawn | 10 | 36.9 [36.3, 37.0] | 40.8 [40.5, 41.0] | 48.2 [47.8, 49.2] | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spinforever | timer1ms | 10 | 16.3 [15.6, 18.0] | 34.2 [34.1, 34.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a | index-host1.csv | smol | smol-final-spinforever | wake | 10 | 30.4 [30.3, 30.4] | 33.9 [33.7, 34.0] | 40.1 [39.9, 40.4] | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-aa | timer1ms | 10 | 29.5 [29.2, 30.0] | 146.1 [143.6, 146.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-base | timer1ms | 10 | 29.2 [29.0, 29.6] | 146.4 [145.3, 146.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-final | timer1ms | 10 | 28.7 [27.6, 28.9] | 141.0 [138.9, 144.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-final-knobpath | timer1ms | 10 | 29.2 [29.1, 29.3] | 145.0 [143.3, 146.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-final-timerfd | timer1ms | 10 | 27.3 [26.5, 27.4] | 137.9 [136.8, 141.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host0.csv | smol | smol-final-timerfd-spin1000 | timer1ms | 10 | 3.9 [3.9, 3.9] | 5.0 [5.0, 5.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-aa | timer1ms | 10 | 33.5 [33.4, 33.6] | 167.2 [166.8, 168.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-base | timer1ms | 10 | 33.3 [33.1, 33.5] | 167.4 [166.0, 169.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-final | timer1ms | 10 | 33.3 [31.5, 33.4] | 167.2 [166.5, 167.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-final-knobpath | timer1ms | 10 | 33.7 [32.6, 33.8] | 167.0 [166.4, 169.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-final-timerfd | timer1ms | 10 | 32.5 [30.4, 32.8] | 166.6 [165.2, 167.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-a10a-timer | index-host1.csv | smol | smol-final-timerfd-spin1000 | timer1ms | 10 | 4.5 [4.5, 4.5] | 5.0 [5.0, 5.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-aa | echo64 | 10 | 20.8 [19.1, 21.0] | 29.4 [28.9, 31.1] | 39.5 [37.8, 40.5] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-aa | spawn | 10 | 7.0 [6.9, 7.1] | 8.3 [8.2, 8.4] | 13.0 [12.5, 13.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1263.6 [1099.8, 1304.6] | 1508.4 [1478.7, 1518.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-aa | wake | 10 | 2.7 [2.7, 2.8] | 3.3 [3.1, 3.7] | 5.9 [5.7, 6.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-base | echo64 | 10 | 20.9 [20.6, 21.0] | 30.6 [29.5, 31.1] | 40.0 [39.4, 40.3] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-base | spawn | 10 | 7.0 [6.9, 7.2] | 8.2 [8.1, 8.4] | 13.8 [13.0, 14.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-base | timer1ms | 10 | 1298.9 [1211.9, 1304.6] | 1517.6 [1479.7, 1523.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-base | wake | 10 | 2.7 [2.6, 2.9] | 3.3 [3.1, 3.6] | 6.0 [5.9, 6.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final | echo64 | 10 | 20.8 [20.3, 20.9] | 30.2 [29.7, 30.7] | 40.0 [39.7, 40.4] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final | spawn | 10 | 6.4 [6.2, 6.4] | 7.4 [7.3, 7.7] | 11.9 [11.9, 13.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final | timer1ms | 10 | 1304.6 [1299.5, 1304.6] | 1519.6 [1504.3, 1528.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final | wake | 10 | 2.9 [2.8, 2.9] | 3.3 [3.2, 3.4] | 6.0 [5.9, 6.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-currentthread | echo64 | 10 | 3.9 [3.9, 3.9] | 4.5 [4.5, 4.5] | 8.9 [8.8, 9.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-currentthread | spawn | 10 | 0.4 [0.4, 0.4] | 0.5 [0.5, 0.5] | 0.6 [0.5, 0.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-currentthread | timer1ms | 10 | 1080.8 [1080.3, 1081.3] | 1201.2 [1199.6, 1201.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-currentthread | wake | 10 | 3.2 [3.1, 3.3] | 3.7 [3.5, 3.9] | 6.9 [6.8, 9.4] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven | echo64 | 10 | 4.5 [4.4, 4.5] | 5.2 [5.2, 5.2] | 10.2 [10.1, 10.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.7 [0.7, 0.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven | timer1ms | 10 | 1087.5 [1087.5, 1088.0] | 1201.2 [1198.1, 1202.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven | wake | 10 | 4.0 [3.9, 4.1] | 4.6 [4.5, 4.6] | 8.1 [7.9, 8.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev1024 | echo64 | 10 | 4.4 [4.4, 4.5] | 5.2 [5.2, 5.2] | 10.1 [10.1, 10.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev1024 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.4 [0.4, 0.4] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev1024 | timer1ms | 10 | 1087.5 [1087.5, 1088.5] | 1201.7 [1198.1, 1203.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev1024 | wake | 10 | 4.0 [3.9, 4.1] | 4.5 [4.4, 4.6] | 8.3 [8.0, 11.3] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev255 | echo64 | 10 | 4.5 [4.5, 4.5] | 5.2 [5.2, 5.2] | 10.1 [10.1, 10.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev255 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.6 [0.6, 0.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev255 | timer1ms | 10 | 1087.5 [1087.5, 1088.0] | 1200.6 [1195.0, 1202.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-ev255 | wake | 10 | 4.0 [3.9, 4.1] | 4.5 [4.4, 4.6] | 8.1 [7.9, 8.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-gq127 | echo64 | 10 | 4.4 [4.4, 4.5] | 5.2 [5.1, 5.2] | 10.1 [10.1, 10.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-gq127 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.7 [0.7, 0.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-gq127 | timer1ms | 10 | 1087.5 [1087.5, 1088.0] | 1201.2 [1200.6, 1209.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-gq127 | wake | 10 | 3.9 [3.8, 4.0] | 4.5 [4.4, 4.6] | 7.9 [7.8, 8.3] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spin1000 | echo64 | 10 | 4.7 [4.6, 4.7] | 5.9 [5.9, 5.9] | 10.6 [10.6, 10.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spin1000 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.9 [0.9, 0.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spin1000 | timer1ms | 10 | 1074.2 [1073.7, 1074.7] | 1190.9 [1190.9, 1191.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spin1000 | wake | 10 | 1.0 [0.9, 1.0] | 1.4 [1.4, 1.4] | 2.0 [1.9, 2.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spinforever | echo64 | 10 | 4.6 [4.6, 4.6] | 5.8 [5.8, 5.8] | 10.5 [10.5, 10.5] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spinforever | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.9 [0.9, 0.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spinforever | timer1ms | 10 | 999.9 [999.9, 999.9] | 1001.0 [1001.0, 1001.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-driven-spinforever | wake | 10 | 1.0 [0.9, 1.0] | 1.4 [1.3, 1.4] | 2.0 [1.9, 2.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-mimalloc | echo64 | 10 | 20.9 [20.8, 21.1] | 30.7 [30.3, 31.3] | 40.2 [40.0, 41.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-mimalloc | spawn | 10 | 6.2 [6.2, 6.3] | 7.5 [7.0, 7.7] | 13.1 [11.7, 14.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-mimalloc | timer1ms | 10 | 1304.6 [1293.8, 1304.6] | 1523.2 [1512.4, 1534.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-mimalloc | wake | 10 | 2.8 [2.7, 2.9] | 3.1 [3.1, 3.2] | 5.9 [5.7, 6.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-slack1 | echo64 | 10 | 20.8 [20.7, 20.9] | 30.4 [30.1, 31.1] | 40.2 [38.9, 43.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-slack1 | spawn | 10 | 6.2 [6.2, 6.3] | 7.5 [7.2, 7.8] | 12.1 [11.7, 21.4] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-slack1 | timer1ms | 10 | 1252.9 [1176.1, 1253.4] | 1453.6 [1437.7, 1468.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host0.csv | tokio-knob | tokio-final-slack1 | wake | 10 | 2.9 [2.8, 2.9] | 3.2 [3.1, 3.9] | 6.1 [5.8, 6.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-aa | echo64 | 10 | 21.0 [20.6, 21.3] | 29.5 [27.7, 29.9] | 42.9 [39.0, 45.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-aa | spawn | 10 | 7.4 [7.2, 7.6] | 8.4 [8.2, 8.8] | 14.4 [13.8, 15.5] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1272.8 [1159.2, 1334.3] | 1568.8 [1528.8, 1581.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-aa | wake | 10 | 2.8 [2.8, 3.0] | 3.5 [3.2, 4.1] | 6.6 [6.2, 7.5] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-base | echo64 | 10 | 21.3 [21.1, 21.5] | 29.7 [28.9, 30.1] | 42.7 [40.4, 46.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-base | spawn | 10 | 7.4 [7.3, 7.5] | 8.5 [8.3, 8.6] | 14.3 [14.0, 14.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-base | timer1ms | 10 | 1263.1 [1126.4, 1344.5] | 1564.2 [1538.6, 1580.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-base | wake | 10 | 2.9 [2.8, 3.0] | 3.3 [3.1, 3.7] | 6.4 [6.2, 6.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final | echo64 | 10 | 21.0 [20.8, 21.1] | 29.8 [28.9, 30.1] | 42.6 [40.2, 45.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final | spawn | 10 | 6.8 [6.5, 6.9] | 8.7 [7.8, 8.8] | 17.1 [13.3, 22.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final | timer1ms | 10 | 1329.7 [1271.3, 1337.9] | 1569.8 [1564.7, 1580.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final | wake | 10 | 3.0 [2.8, 3.1] | 3.7 [3.3, 5.1] | 6.5 [6.3, 6.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-currentthread | echo64 | 10 | 4.5 [4.5, 4.5] | 4.6 [4.6, 4.7] | 9.8 [9.7, 9.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-currentthread | spawn | 10 | 0.5 [0.5, 0.5] | 0.5 [0.5, 0.5] | 0.7 [0.7, 0.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-currentthread | timer1ms | 10 | 1088.5 [1088.5, 1088.5] | 1228.3 [1222.7, 1230.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-currentthread | wake | 10 | 3.5 [3.4, 3.6] | 4.2 [3.8, 4.6] | 7.8 [7.5, 12.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven | echo64 | 10 | 5.2 [5.2, 5.2] | 5.4 [5.3, 5.4] | 10.7 [10.7, 10.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven | spawn | 10 | 0.3 [0.3, 0.3] | 0.4 [0.4, 0.4] | 0.8 [0.7, 0.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven | timer1ms | 10 | 1089.5 [1089.5, 1089.5] | 1227.8 [1225.7, 1230.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven | wake | 10 | 4.3 [4.1, 4.4] | 4.8 [4.6, 5.0] | 9.1 [8.4, 11.3] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev1024 | echo64 | 10 | 5.2 [5.2, 5.2] | 5.4 [5.4, 5.4] | 10.7 [10.7, 10.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev1024 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.5 [0.5, 0.5] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev1024 | timer1ms | 10 | 1089.5 [1089.5, 1089.5] | 1231.9 [1228.8, 1238.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev1024 | wake | 10 | 4.3 [4.1, 4.4] | 4.7 [4.6, 5.0] | 9.0 [8.7, 13.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev255 | echo64 | 10 | 5.2 [5.2, 5.2] | 5.4 [5.3, 5.4] | 10.8 [10.7, 10.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev255 | spawn | 10 | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | 0.7 [0.7, 0.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev255 | timer1ms | 10 | 1089.5 [1089.5, 1089.5] | 1232.4 [1227.8, 1233.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-ev255 | wake | 10 | 4.3 [4.3, 4.4] | 4.8 [4.6, 4.8] | 9.0 [8.7, 9.7] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-gq127 | echo64 | 10 | 5.2 [5.1, 5.2] | 5.3 [5.3, 5.4] | 10.7 [10.7, 10.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-gq127 | spawn | 10 | 0.3 [0.3, 0.3] | 0.4 [0.4, 0.4] | 0.7 [0.7, 0.8] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-gq127 | timer1ms | 10 | 1089.5 [1089.5, 1089.5] | 1231.9 [1228.3, 1238.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-gq127 | wake | 10 | 4.1 [4.0, 4.2] | 4.7 [4.6, 4.8] | 8.7 [8.3, 13.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spin1000 | echo64 | 10 | 5.4 [5.4, 5.4] | 6.0 [6.0, 6.1] | 11.2 [11.1, 11.3] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spin1000 | spawn | 10 | 0.3 [0.3, 0.3] | 0.4 [0.4, 0.4] | 0.9 [0.9, 0.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spin1000 | timer1ms | 10 | 1076.7 [1074.7, 1077.2] | 1222.7 [1220.6, 1226.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spin1000 | wake | 10 | 1.2 [1.1, 1.2] | 1.5 [1.4, 1.6] | 1.9 [1.8, 2.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spinforever | echo64 | 10 | 5.3 [5.3, 5.3] | 5.9 [5.9, 6.0] | 11.1 [11.0, 11.1] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spinforever | spawn | 10 | 0.3 [0.3, 0.3] | 0.4 [0.4, 0.4] | 0.9 [0.9, 0.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spinforever | timer1ms | 10 | 999.9 [999.9, 999.9] | 1001.0 [1001.0, 1001.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-driven-spinforever | wake | 10 | 1.1 [1.0, 1.2] | 1.5 [1.4, 1.5] | 1.8 [1.8, 1.9] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-mimalloc | echo64 | 10 | 21.1 [20.8, 21.4] | 29.5 [29.0, 30.0] | 43.2 [41.2, 45.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-mimalloc | spawn | 10 | 6.8 [6.6, 6.9] | 7.7 [7.4, 8.6] | 14.3 [12.8, 24.0] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-mimalloc | timer1ms | 10 | 1335.3 [1288.7, 1340.4] | 1569.8 [1564.7, 1575.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-mimalloc | wake | 10 | 3.0 [2.8, 3.1] | 3.4 [3.2, 4.2] | 6.4 [6.2, 6.6] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-slack1 | echo64 | 10 | 21.0 [20.9, 21.2] | 29.4 [29.0, 30.3] | 44.7 [42.6, 47.2] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-slack1 | spawn | 10 | 6.7 [6.6, 6.8] | 7.7 [7.6, 8.6] | 13.5 [12.8, 14.4] | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-slack1 | timer1ms | 10 | 1288.2 [1280.0, 1293.3] | 1528.8 [1523.7, 1539.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a | index-host1.csv | tokio-knob | tokio-final-slack1 | wake | 10 | 3.0 [3.0, 3.1] | 3.3 [3.2, 3.6] | 6.4 [6.3, 6.5] | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1304.1 [1228.3, 1304.6] | 1506.3 [1486.8, 1528.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-base | timer1ms | 10 | 1248.8 [1169.4, 1305.6] | 1502.2 [1482.8, 1528.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-final | timer1ms | 10 | 1304.6 [1300.5, 1304.6] | 1519.6 [1518.6, 1534.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-final-timerfd | timer1ms | 10 | 249.0 [223.2, 249.0] | 433.3 [428.0, 433.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-final-timerfd-driven | timer1ms | 10 | 28.6 [28.4, 28.9] | 142.1 [140.3, 144.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host0.csv | tokio-knob | tokio-final-timerfd-driven-spin1000 | timer1ms | 10 | 3.7 [3.7, 3.7] | 4.9 [4.9, 4.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1313.8 [1222.7, 1334.3] | 1569.8 [1565.2, 1579.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-base | timer1ms | 10 | 1294.3 [1243.1, 1335.3] | 1565.2 [1559.6, 1574.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-final | timer1ms | 10 | 1334.8 [1324.0, 1335.3] | 1569.8 [1560.6, 1578.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-final-timerfd | timer1ms | 10 | 300.0 [284.8, 305.0] | 484.4 [484.4, 494.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-final-timerfd-driven | timer1ms | 10 | 32.3 [31.1, 33.0] | 166.6 [166.1, 167.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-a10a-timer | index-host1.csv | tokio-knob | tokio-final-timerfd-driven-spin1000 | timer1ms | 10 | 4.3 [4.2, 4.3] | 4.9 [4.9, 4.9] | n/a (count<100000) | n/a [n/a, n/a] |

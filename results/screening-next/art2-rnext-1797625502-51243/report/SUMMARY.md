# Round-1 percentiles (aws-aa, aws-glommio-r2, 2 hosts, n=10 per cell)

Input: 1200 runs, commit 4deaa92e601e0111e2c98f9b347fb0e55bfb3610.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (30 of 30 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-aa | index-host0.csv | compio-knob | compio-aa | echo64 | 10 | 4.2 [4.2, 4.3] | 5.1 [5.1, 5.1] | 9.9 [9.6, 10.4] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 3.9 [3.9, 4.0] | 4.7 [4.6, 5.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-aa | timer1ms | 10 | 24.3 [23.2, 24.6] | 185.6 [155.9, 215.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-aa | wake | 10 | 3.9 [3.8, 4.1] | 4.5 [4.4, 4.7] | 9.2 [8.4, 11.8] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-base | echo64 | 10 | 4.3 [4.2, 4.4] | 5.1 [5.1, 5.1] | 10.4 [9.9, 10.5] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-base | spawn | 10 | 0.2 [0.2, 0.2] | 4.0 [3.9, 4.0] | 4.6 [4.6, 4.8] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-base | timer1ms | 10 | 23.7 [22.7, 24.3] | 190.1 [177.4, 238.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | compio-knob | compio-base | wake | 10 | 4.0 [3.8, 4.0] | 4.6 [4.5, 4.8] | 8.7 [8.6, 12.6] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-aa | echo64 | 10 | 9.9 [9.9, 10.1] | 11.9 [11.8, 11.9] | 18.2 [18.1, 19.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-aa | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-aa | timer1ms | 10 | 43.8 [42.0, 44.7] | 197.2 [177.0, 203.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-aa | wake | 10 | 6.1 [5.9, 6.2] | 7.7 [7.3, 7.9] | 12.7 [12.6, 13.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-base | echo64 | 10 | 9.9 [9.9, 10.2] | 11.9 [11.8, 11.9] | 18.2 [18.1, 19.1] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 43.8 [42.3, 44.3] | 208.3 [179.3, 244.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | glommio-knob | glommio-base | wake | 10 | 6.1 [6.0, 6.3] | 7.8 [7.5, 7.9] | 12.9 [12.7, 13.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-aa | echo64 | 10 | 4.0 [3.9, 4.1] | 4.8 [4.7, 4.8] | 9.2 [8.9, 9.4] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1028.6 [1027.6, 1032.4] | 1190.4 [1172.5, 1216.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-aa | wake | 10 | 4.2 [4.1, 4.5] | 5.9 [4.8, 6.0] | 8.7 [7.7, 9.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-base | echo64 | 10 | 4.0 [4.0, 4.1] | 4.8 [4.8, 4.8] | 9.2 [9.0, 9.3] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-base | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-base | timer1ms | 10 | 1029.6 [1027.1, 1031.2] | 1186.8 [1174.5, 1199.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | monoio-knob | monoio-base | wake | 10 | 4.3 [4.2, 4.4] | 5.4 [4.7, 5.7] | 8.6 [8.4, 8.9] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-aa | echo64 | 10 | 23.1 [22.9, 23.3] | 30.5 [29.9, 32.7] | 41.3 [39.1, 47.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-aa | spawn | 10 | 6.8 [6.6, 6.9] | 7.7 [7.5, 7.8] | 12.9 [12.6, 17.8] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-aa | timer1ms | 10 | 29.2 [28.4, 29.8] | 189.5 [171.3, 220.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-aa | wake | 10 | 4.0 [3.9, 4.2] | 4.7 [4.4, 5.1] | 8.7 [8.2, 9.1] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-base | echo64 | 10 | 23.1 [22.9, 23.5] | 30.4 [29.9, 32.8] | 39.9 [38.9, 50.3] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-base | spawn | 10 | 6.7 [6.2, 6.9] | 7.7 [7.5, 7.8] | 13.0 [12.6, 14.4] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-base | timer1ms | 10 | 28.8 [28.3, 29.4] | 176.7 [159.4, 199.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | smol | smol-base | wake | 10 | 3.9 [3.4, 4.1] | 4.5 [4.3, 5.7] | 8.3 [8.0, 9.0] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-aa | echo64 | 10 | 21.1 [21.0, 21.4] | 32.0 [29.2, 33.8] | 43.9 [38.5, 49.2] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-aa | spawn | 10 | 7.0 [7.0, 7.2] | 8.5 [8.4, 8.6] | 14.3 [13.9, 15.4] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1309.2 [1201.2, 1329.7] | 1595.4 [1524.7, 1627.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-aa | wake | 10 | 2.7 [1.9, 2.8] | 3.6 [3.1, 4.2] | 6.2 [5.9, 7.5] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-base | echo64 | 10 | 21.3 [21.1, 21.5] | 32.9 [29.4, 33.9] | 46.7 [40.4, 51.4] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-base | spawn | 10 | 7.2 [7.0, 7.4] | 8.6 [8.2, 9.0] | 14.8 [14.1, 15.6] | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-base | timer1ms | 10 | 1314.8 [1258.5, 1325.1] | 1575.4 [1530.4, 1611.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host0.csv | tokio-knob | tokio-base | wake | 10 | 2.9 [2.8, 3.1] | 3.3 [3.2, 3.5] | 6.4 [5.9, 6.8] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-aa | echo64 | 10 | 4.9 [4.9, 4.9] | 5.1 [5.1, 5.1] | 11.0 [10.6, 11.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 4.4 [4.4, 4.4] | 4.6 [4.6, 4.7] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-aa | timer1ms | 10 | 25.5 [25.1, 26.2] | 136.3 [135.0, 145.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-aa | wake | 10 | 4.1 [4.1, 4.2] | 4.7 [4.6, 5.1] | 11.3 [8.9, 17.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-base | echo64 | 10 | 4.9 [4.9, 4.9] | 5.1 [5.1, 5.1] | 10.9 [10.8, 11.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-base | spawn | 10 | 0.2 [0.2, 0.2] | 4.4 [4.4, 4.4] | 4.6 [4.6, 4.7] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-base | timer1ms | 10 | 25.9 [25.3, 27.2] | 140.6 [134.7, 152.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | compio-knob | compio-base | wake | 10 | 4.1 [4.0, 4.1] | 5.1 [4.7, 5.6] | 11.2 [8.3, 18.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-aa | echo64 | 10 | 11.4 [11.4, 11.5] | 12.3 [12.3, 12.4] | 20.3 [20.3, 20.5] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-aa | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-aa | timer1ms | 10 | 45.9 [44.9, 46.9] | 161.9 [156.1, 166.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-aa | wake | 10 | 6.8 [6.8, 6.9] | 7.9 [7.8, 8.1] | 13.6 [12.9, 14.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-base | echo64 | 10 | 11.5 [11.5, 11.6] | 12.4 [12.4, 12.5] | 20.5 [20.4, 20.6] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 45.9 [45.4, 46.4] | 157.2 [156.5, 166.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | glommio-knob | glommio-base | wake | 10 | 6.8 [6.8, 6.9] | 7.9 [7.8, 8.0] | 13.7 [13.4, 13.9] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-aa | echo64 | 10 | 4.6 [4.6, 4.6] | 4.8 [4.8, 4.8] | 10.2 [10.0, 10.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-aa | spawn | 10 | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1028.9 [1028.1, 1029.6] | 1149.4 [1144.8, 1153.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-aa | wake | 10 | 4.5 [4.5, 4.5] | 5.9 [4.8, 6.8] | 9.3 [9.1, 9.6] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-base | echo64 | 10 | 4.6 [4.6, 4.6] | 4.8 [4.8, 4.8] | 10.1 [10.0, 10.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-base | spawn | 10 | 0.3 [0.2, 0.3] | 0.3 [0.2, 0.3] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-base | timer1ms | 10 | 1029.1 [1028.6, 1029.9] | 1149.4 [1148.4, 1151.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | monoio-knob | monoio-base | wake | 10 | 4.6 [4.5, 4.6] | 5.0 [4.9, 5.9] | 9.5 [9.0, 9.6] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-aa | echo64 | 10 | 23.4 [23.2, 23.5] | 30.9 [30.0, 31.5] | 42.0 [40.0, 44.4] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-aa | spawn | 10 | 7.2 [7.1, 7.2] | 7.8 [7.7, 7.9] | 14.2 [13.0, 16.2] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-aa | timer1ms | 10 | 31.3 [30.7, 32.4] | 142.8 [137.3, 151.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-aa | wake | 10 | 4.3 [4.1, 4.3] | 4.8 [4.6, 6.2] | 9.3 [9.1, 13.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-base | echo64 | 10 | 23.3 [23.1, 23.4] | 31.0 [30.2, 31.7] | 43.0 [40.5, 44.9] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-base | spawn | 10 | 7.1 [7.1, 7.2] | 7.8 [7.7, 8.0] | 15.1 [13.5, 18.3] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-base | timer1ms | 10 | 31.6 [30.9, 32.5] | 145.0 [141.4, 150.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | smol | smol-base | wake | 10 | 4.3 [4.2, 4.3] | 4.6 [4.5, 5.7] | 9.0 [8.3, 11.6] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-aa | echo64 | 10 | 21.4 [21.2, 21.5] | 30.4 [29.7, 31.0] | 43.6 [40.7, 45.2] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-aa | spawn | 10 | 7.4 [7.3, 7.5] | 8.6 [8.4, 8.8] | 14.9 [14.7, 16.1] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-aa | timer1ms | 10 | 1319.9 [1252.4, 1325.1] | 1537.5 [1524.7, 1550.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-aa | wake | 10 | 3.0 [2.9, 3.0] | 3.3 [3.2, 3.4] | 6.4 [6.2, 6.7] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-base | echo64 | 10 | 21.3 [21.2, 21.4] | 30.6 [29.9, 31.0] | 42.6 [40.5, 44.9] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-base | spawn | 10 | 7.4 [7.3, 7.5] | 8.7 [8.4, 9.3] | 15.5 [14.5, 16.5] | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-base | timer1ms | 10 | 1315.3 [1212.4, 1325.1] | 1532.9 [1509.4, 1559.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-aa | index-host1.csv | tokio-knob | tokio-base | wake | 10 | 3.0 [2.9, 3.0] | 3.3 [3.2, 5.0] | 6.6 [6.4, 7.5] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-base | echo64 | 10 | 9.9 [9.8, 9.9] | 11.8 [11.8, 11.9] | 18.1 [18.0, 18.2] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 40.9 [40.7, 41.2] | 166.3 [159.8, 173.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-base | wake | 10 | 6.0 [5.9, 6.0] | 7.6 [7.4, 7.8] | 12.7 [12.4, 13.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3 | echo64 | 10 | 9.8 [9.8, 9.8] | 11.8 [11.8, 11.8] | 18.0 [17.9, 18.0] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3 | timer1ms | 10 | 40.7 [40.6, 41.0] | 165.1 [159.7, 173.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3 | wake | 10 | 6.0 [5.8, 6.1] | 7.9 [7.3, 8.2] | 12.9 [12.0, 13.2] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 9.8 [9.8, 9.9] | 11.8 [11.8, 11.8] | 18.0 [18.0, 18.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 40.7 [40.3, 40.8] | 165.5 [162.4, 182.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.4 [3.3, 3.5] | 4.1 [3.9, 4.1] | 7.8 [7.6, 7.9] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-preempt10s | echo64 | 10 | 9.9 [9.8, 9.9] | 11.8 [11.8, 11.9] | 18.1 [18.1, 18.2] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-preempt10s | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-preempt10s | timer1ms | 10 | 41.1 [40.3, 41.6] | 166.8 [160.5, 172.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-preempt10s | wake | 10 | 6.1 [5.9, 6.2] | 7.4 [7.2, 7.6] | 12.6 [12.5, 12.7] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-spin10 | echo64 | 10 | 9.9 [9.8, 9.9] | 11.8 [11.8, 11.9] | 18.1 [18.1, 18.2] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-spin10 | timer1ms | 10 | 40.7 [40.5, 40.8] | 159.0 [156.4, 167.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host0.csv | glommio-knob | glommio-spin10 | wake | 10 | 6.2 [6.0, 6.4] | 7.4 [7.3, 7.7] | 12.8 [12.6, 13.0] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-base | echo64 | 10 | 11.5 [11.4, 11.5] | 12.3 [12.3, 12.4] | 20.3 [20.1, 20.4] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 45.3 [44.9, 45.7] | 156.6 [153.1, 159.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-base | wake | 10 | 6.8 [6.8, 6.8] | 7.8 [7.8, 7.9] | 13.6 [13.5, 13.8] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3 | echo64 | 10 | 11.5 [11.5, 11.5] | 12.4 [12.4, 12.4] | 20.4 [20.4, 20.5] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3 | timer1ms | 10 | 46.1 [46.0, 46.2] | 158.1 [157.0, 161.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3 | wake | 10 | 6.8 [6.7, 6.9] | 8.0 [7.9, 8.1] | 13.7 [13.6, 14.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 11.5 [11.5, 11.5] | 12.4 [12.4, 12.5] | 20.4 [20.3, 20.6] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 45.8 [45.6, 46.0] | 160.9 [156.9, 162.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.8 [3.8, 3.9] | 4.3 [4.2, 4.4] | 8.7 [8.3, 8.9] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-preempt10s | echo64 | 10 | 11.4 [11.4, 11.5] | 12.4 [12.3, 12.4] | 20.3 [20.2, 20.5] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-preempt10s | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-preempt10s | timer1ms | 10 | 46.2 [45.4, 46.4] | 157.3 [156.7, 161.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-preempt10s | wake | 10 | 6.8 [6.7, 6.8] | 7.8 [7.7, 8.0] | 13.5 [13.2, 13.6] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-spin10 | echo64 | 10 | 11.4 [11.3, 11.5] | 12.3 [12.2, 12.4] | 20.3 [20.2, 20.4] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-spin10 | timer1ms | 10 | 45.4 [44.8, 46.1] | 156.9 [156.3, 161.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r2 | index-host1.csv | glommio-knob | glommio-spin10 | wake | 10 | 6.8 [6.7, 6.8] | 7.8 [7.7, 7.9] | 13.5 [13.3, 14.1] | n/a [n/a, n/a] |

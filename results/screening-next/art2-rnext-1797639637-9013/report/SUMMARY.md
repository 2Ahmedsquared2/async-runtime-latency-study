# Round-1 percentiles (aws-glommio-r3, 2 hosts, n=10 per cell)

Input: 320 runs, commit 8dbbf87e89e2359430bc6e3040f66af3b63bbaf7.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (8 of 8 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-base | echo64 | 10 | 11.7 [11.7, 11.7] | 11.9 [11.9, 11.9] | 20.8 [20.8, 20.9] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 53.4 [53.0, 53.5] | 146.0 [143.7, 146.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-base | wake | 10 | 6.8 [6.7, 6.9] | 7.8 [7.7, 7.9] | 13.4 [13.1, 13.7] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 11.7 [11.7, 11.7] | 11.9 [11.9, 11.9] | 20.8 [20.7, 20.8] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 52.8 [52.4, 52.9] | 147.0 [146.6, 149.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.9 [3.8, 3.9] | 4.2 [4.2, 4.3] | 8.4 [8.2, 8.7] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin32 | echo64 | 10 | 11.7 [11.6, 11.7] | 11.9 [11.9, 11.9] | 20.7 [20.7, 20.8] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin32 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin32 | timer1ms | 10 | 52.0 [51.8, 52.2] | 146.9 [146.5, 150.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin32 | wake | 10 | 3.9 [3.8, 3.9] | 4.3 [4.2, 4.3] | 8.2 [8.1, 8.5] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin5 | echo64 | 10 | 11.7 [11.7, 11.7] | 11.9 [11.9, 11.9] | 20.7 [20.7, 20.8] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin5 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin5 | timer1ms | 10 | 52.9 [52.8, 53.2] | 146.5 [141.6, 146.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host0.csv | glommio-knob | glommio-pin3-spin5 | wake | 10 | 3.8 [3.8, 3.9] | 4.2 [4.2, 4.3] | 8.5 [8.3, 8.7] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-base | echo64 | 10 | 10.5 [10.3, 10.6] | 11.9 [11.7, 11.9] | 19.0 [18.7, 19.3] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 42.0 [41.3, 43.2] | 199.4 [193.9, 209.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-base | wake | 10 | 6.4 [6.2, 6.5] | 7.8 [7.5, 7.8] | 13.2 [13.1, 13.4] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 10.4 [10.2, 10.5] | 11.8 [11.6, 11.9] | 18.8 [18.4, 19.0] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 41.4 [41.0, 42.8] | 197.8 [193.2, 208.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.5 [3.5, 3.6] | 4.1 [4.0, 4.1] | 8.0 [7.9, 8.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin32 | echo64 | 10 | 10.3 [10.2, 10.4] | 11.7 [11.5, 11.9] | 18.5 [18.3, 18.7] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin32 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin32 | timer1ms | 10 | 40.8 [40.3, 41.2] | 197.8 [196.4, 201.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin32 | wake | 10 | 3.6 [3.5, 3.6] | 4.1 [4.0, 4.1] | 8.0 [7.8, 8.2] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin5 | echo64 | 10 | 10.4 [10.3, 10.5] | 11.9 [11.7, 11.9] | 18.6 [18.4, 19.2] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin5 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin5 | timer1ms | 10 | 42.3 [42.0, 43.3] | 206.7 [197.9, 207.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r3 | index-host1.csv | glommio-knob | glommio-pin3-spin5 | wake | 10 | 3.5 [3.4, 3.6] | 4.1 [4.0, 4.1] | 8.1 [7.9, 8.3] | n/a [n/a, n/a] |

# Round-1 percentiles (aws-glommio-r4, 2 hosts, n=10 per cell)

Input: 320 runs, commit 0cf483c6decb932a7c14fb476ba18538c4bf86bb.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (8 of 8 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-base | echo64 | 10 | 11.4 [11.3, 11.5] | 12.3 [12.2, 12.4] | 20.3 [20.2, 20.4] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 45.5 [44.9, 45.8] | 185.2 [180.8, 187.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-base | wake | 10 | 6.7 [6.7, 6.7] | 7.7 [7.6, 7.8] | 13.2 [13.1, 13.6] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 11.4 [11.4, 11.5] | 12.4 [12.4, 12.5] | 20.3 [20.3, 20.3] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 45.1 [45.0, 45.2] | 187.8 [186.4, 188.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.7 [3.7, 3.8] | 4.2 [4.2, 4.3] | 8.6 [8.4, 8.7] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin18 | echo64 | 10 | 11.4 [11.4, 11.5] | 12.4 [12.3, 12.4] | 20.2 [20.2, 20.3] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin18 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin18 | timer1ms | 10 | 44.8 [44.7, 45.0] | 187.5 [186.4, 193.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin18 | wake | 10 | 3.8 [3.7, 3.8] | 4.2 [4.2, 4.3] | 8.6 [8.4, 8.8] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin7 | echo64 | 10 | 11.4 [11.4, 11.4] | 12.4 [12.3, 12.4] | 20.3 [20.3, 20.3] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin7 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin7 | timer1ms | 10 | 45.1 [45.0, 45.3] | 187.6 [185.9, 191.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host0.csv | glommio-knob | glommio-pin3-spin7 | wake | 10 | 3.7 [3.7, 3.8] | 4.3 [4.2, 4.3] | 8.6 [8.4, 8.6] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-base | echo64 | 10 | 10.4 [10.3, 10.5] | 11.9 [11.9, 12.0] | 18.6 [18.4, 19.0] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 43.6 [43.2, 44.2] | 198.4 [197.6, 201.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-base | wake | 10 | 6.3 [6.2, 6.5] | 7.6 [7.3, 7.7] | 12.7 [12.5, 12.9] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | echo64 | 10 | 10.4 [10.3, 10.5] | 11.9 [11.9, 12.0] | 18.4 [18.3, 18.9] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | timer1ms | 10 | 43.4 [43.1, 44.0] | 198.3 [197.2, 203.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin10 | wake | 10 | 3.4 [3.4, 3.5] | 4.1 [4.0, 4.2] | 7.8 [7.6, 7.9] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin18 | echo64 | 10 | 10.5 [10.4, 10.5] | 12.0 [11.9, 12.0] | 18.7 [18.4, 19.0] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin18 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin18 | timer1ms | 10 | 43.1 [42.4, 43.6] | 198.5 [197.6, 204.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin18 | wake | 10 | 3.5 [3.4, 3.6] | 4.1 [4.1, 4.2] | 7.8 [7.6, 7.9] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin7 | echo64 | 10 | 10.4 [10.3, 10.5] | 12.0 [11.8, 12.0] | 18.6 [18.3, 19.0] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin7 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin7 | timer1ms | 10 | 43.4 [43.1, 43.6] | 198.2 [197.0, 198.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-r4 | index-host1.csv | glommio-knob | glommio-pin3-spin7 | wake | 10 | 3.5 [3.5, 3.6] | 4.1 [4.1, 4.2] | 7.8 [7.7, 8.0] | n/a [n/a, n/a] |

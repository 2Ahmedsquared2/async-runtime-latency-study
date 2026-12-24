# Round-1 percentiles (aws-compio-a10a, aws-glommio-a10a, aws-glommio-a10a-spin, aws-monoio-a10a, aws-monoio-a10a-spin, aws-smol-r4, aws-tokio-r4, 2 hosts, n=10 per cell)

Input: 2320 runs, commit 2dbb9f0ca07cb397beffe1dc0d2acd4d1b2dd646.

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. CI shows n/a when a cell has fewer than 3 runs.
Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples: timer1ms (70 of 70 cells).

A trial with no rows is not listed.

| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |
|---|---|---|---|---|---|---|---|---|---|
| aws-compio-a10a | index-host0.csv | compio-knob | compio-aa | echo64 | 10 | 4.5 [4.4, 4.6] | 5.1 [5.1, 5.2] | 10.5 [10.4, 10.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.2] | 4.6 [4.6, 4.6] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-aa | timer1ms | 10 | 24.2 [23.6, 25.0] | 178.0 [164.5, 183.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-aa | wake | 10 | 3.9 [3.8, 4.2] | 4.6 [4.5, 4.8] | 9.2 [8.8, 22.0] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-base | echo64 | 10 | 4.6 [4.5, 4.7] | 5.1 [5.1, 5.1] | 10.6 [10.4, 10.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-base | spawn | 10 | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.2] | 4.6 [4.5, 4.6] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-base | timer1ms | 10 | 24.2 [23.6, 25.0] | 182.7 [171.0, 187.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-base | wake | 10 | 4.0 [3.9, 4.1] | 4.8 [4.5, 5.1] | 9.3 [8.8, 20.5] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final | echo64 | 10 | 4.6 [4.5, 4.7] | 5.1 [5.1, 5.2] | 10.7 [10.4, 10.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.2 [4.2, 4.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final | timer1ms | 10 | 23.2 [22.6, 24.0] | 177.7 [160.3, 182.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final | wake | 10 | 3.9 [3.8, 3.9] | 4.3 [4.2, 4.4] | 8.0 [7.9, 8.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-mimalloc | echo64 | 10 | 4.6 [4.5, 4.7] | 5.2 [5.2, 5.2] | 10.7 [10.5, 10.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-mimalloc | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.2 [4.1, 4.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-mimalloc | timer1ms | 10 | 23.1 [22.6, 24.1] | 177.9 [162.2, 182.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-mimalloc | wake | 10 | 3.9 [3.6, 4.0] | 4.5 [4.5, 4.7] | 8.5 [8.3, 14.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-slack1 | echo64 | 10 | 4.5 [4.4, 4.7] | 5.1 [5.1, 5.2] | 10.5 [10.4, 10.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-slack1 | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.2 [4.2, 4.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-slack1 | timer1ms | 10 | 23.5 [22.9, 24.3] | 179.6 [175.4, 184.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-slack1 | wake | 10 | 3.9 [3.8, 4.0] | 4.4 [4.3, 4.5] | 8.4 [8.1, 12.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spin1000 | echo64 | 10 | 65.1 [64.6, 67.7] | 76.6 [76.1, 78.6] | 83.1 [83.0, 84.6] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spin1000 | spawn | 10 | 0.4 [0.4, 0.5] | 4.2 [4.2, 4.4] | 4.7 [4.6, 4.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spin1000 | timer1ms | 10 | 4.0 [4.0, 4.1] | 5.3 [4.8, 6.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spin1000 | wake | 10 | 2.6 [2.2, 2.7] | 5.5 [5.2, 5.7] | 6.2 [6.1, 6.5] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spinforever | echo64 | 10 | 51.1 [50.7, 52.9] | 60.5 [59.8, 62.2] | 67.1 [66.8, 67.5] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spinforever | spawn | 10 | 0.4 [0.4, 0.4] | 4.2 [4.1, 4.3] | 4.7 [4.6, 4.7] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spinforever | timer1ms | 10 | 13.6 [12.0, 13.8] | 28.9 [28.4, 29.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host0.csv | compio-knob | compio-final-spinforever | wake | 10 | 2.6 [2.3, 2.6] | 4.8 [4.7, 4.9] | 5.7 [5.6, 5.8] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-aa | echo64 | 10 | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.3 [10.2, 10.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.2] | 4.6 [4.6, 4.6] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-aa | timer1ms | 10 | 49.2 [46.3, 49.7] | 279.9 [274.2, 280.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-aa | wake | 10 | 4.2 [4.0, 4.2] | 4.8 [4.6, 5.1] | 9.1 [8.8, 15.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-base | echo64 | 10 | 4.5 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.2 [10.1, 10.2] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-base | spawn | 10 | 0.2 [0.2, 0.2] | 4.1 [4.1, 4.1] | 4.6 [4.6, 4.6] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-base | timer1ms | 10 | 49.5 [44.8, 51.6] | 279.0 [271.9, 280.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-base | wake | 10 | 4.1 [4.0, 4.3] | 4.8 [4.6, 5.0] | 8.8 [8.7, 9.1] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final | echo64 | 10 | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.2 [10.2, 10.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.3 [4.3, 4.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final | timer1ms | 10 | 45.5 [44.4, 48.7] | 277.0 [270.3, 279.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final | wake | 10 | 4.0 [3.9, 4.0] | 4.5 [4.5, 4.8] | 8.3 [8.2, 15.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-mimalloc | echo64 | 10 | 4.6 [4.6, 4.6] | 5.2 [5.1, 5.2] | 10.3 [10.3, 10.4] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-mimalloc | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.3 [4.3, 4.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-mimalloc | timer1ms | 10 | 46.9 [45.2, 49.4] | 279.9 [276.2, 282.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-mimalloc | wake | 10 | 3.9 [3.9, 4.0] | 4.5 [4.4, 4.7] | 8.2 [8.0, 8.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-slack1 | echo64 | 10 | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.3 [10.2, 10.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-slack1 | spawn | 10 | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.3 [4.3, 4.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-slack1 | timer1ms | 10 | 48.1 [46.0, 49.3] | 279.3 [275.7, 280.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-slack1 | wake | 10 | 3.8 [3.7, 4.0] | 4.4 [4.3, 4.6] | 8.1 [7.9, 8.5] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spin1000 | echo64 | 10 | 67.0 [66.8, 67.1] | 76.3 [75.9, 76.5] | 80.9 [80.1, 81.7] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spin1000 | spawn | 10 | 0.5 [0.5, 0.5] | 4.3 [4.3, 4.3] | 4.7 [4.7, 4.7] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spin1000 | timer1ms | 10 | 4.0 [4.0, 4.1] | 5.1 [5.0, 5.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spin1000 | wake | 10 | 2.5 [2.1, 2.5] | 5.3 [5.2, 5.5] | 5.9 [5.9, 6.2] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spinforever | echo64 | 10 | 52.5 [51.5, 52.6] | 60.2 [60.0, 60.5] | 65.0 [64.2, 66.3] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spinforever | spawn | 10 | 0.4 [0.4, 0.4] | 4.2 [4.2, 4.3] | 4.7 [4.7, 4.7] | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spinforever | timer1ms | 10 | 13.2 [13.0, 14.0] | 29.1 [29.0, 29.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-compio-a10a | index-host1.csv | compio-knob | compio-final-spinforever | wake | 10 | 2.5 [2.4, 2.6] | 4.6 [4.5, 4.7] | 5.4 [5.3, 5.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-aa | echo64 | 10 | 10.5 [10.4, 10.5] | 11.9 [11.9, 12.0] | 18.8 [18.7, 18.9] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-aa | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-aa | timer1ms | 10 | 43.5 [42.4, 44.0] | 208.6 [207.9, 211.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-aa | wake | 10 | 6.2 [6.1, 6.3] | 7.6 [7.3, 7.8] | 13.1 [12.8, 13.3] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-base | echo64 | 10 | 10.5 [10.5, 10.6] | 12.0 [12.0, 12.1] | 18.9 [18.8, 19.0] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 43.7 [42.9, 44.2] | 212.5 [211.0, 214.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-base | wake | 10 | 6.2 [6.2, 6.3] | 7.6 [7.4, 7.8] | 13.1 [12.9, 13.2] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final | echo64 | 10 | 10.5 [10.4, 10.7] | 12.0 [11.9, 12.1] | 18.8 [18.7, 19.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final | timer1ms | 10 | 41.7 [41.2, 42.0] | 208.3 [207.6, 209.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final | wake | 10 | 3.6 [3.6, 3.7] | 4.3 [4.2, 4.4] | 8.2 [8.1, 8.4] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-mimalloc | echo64 | 10 | 10.6 [10.5, 10.7] | 12.0 [12.0, 12.2] | 18.9 [18.8, 19.0] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-mimalloc | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-mimalloc | timer1ms | 10 | 42.7 [42.3, 43.4] | 211.1 [209.2, 215.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-mimalloc | wake | 10 | 3.8 [3.7, 3.8] | 4.4 [4.4, 4.5] | 8.4 [8.2, 8.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-slack1 | echo64 | 10 | 10.5 [10.4, 10.6] | 12.0 [11.9, 12.0] | 18.8 [18.7, 19.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-slack1 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-slack1 | timer1ms | 10 | 41.8 [41.4, 42.2] | 208.8 [208.1, 209.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-slack1 | wake | 10 | 3.5 [3.5, 3.6] | 4.1 [4.1, 4.2] | 7.9 [7.8, 8.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp1000 | echo64 | 10 | 10.4 [10.4, 10.5] | 11.9 [11.9, 12.0] | 18.8 [18.7, 18.9] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp1000 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp1000 | timer1ms | 10 | 3.0 [2.9, 3.0] | 4.1 [4.1, 4.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp1000 | wake | 10 | 3.6 [3.5, 3.7] | 4.2 [4.2, 4.3] | 8.0 [7.8, 8.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp50 | echo64 | 10 | 10.5 [10.4, 10.6] | 11.9 [11.9, 12.0] | 18.8 [18.7, 19.0] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp50 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp50 | timer1ms | 10 | 39.8 [39.7, 40.4] | 208.1 [207.4, 208.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host0.csv | glommio-knob | glommio-final-spbp50 | wake | 10 | 3.5 [3.5, 3.6] | 4.1 [4.0, 4.2] | 7.9 [7.7, 8.0] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-aa | echo64 | 10 | 10.7 [10.7, 10.8] | 12.0 [12.0, 12.1] | 20.4 [20.2, 20.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-aa | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-aa | timer1ms | 10 | 70.5 [65.7, 72.5] | 295.8 [292.6, 303.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-aa | wake | 10 | 6.4 [6.3, 6.5] | 7.7 [7.6, 7.8] | 13.2 [12.9, 13.3] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-base | echo64 | 10 | 10.7 [10.7, 10.8] | 12.1 [12.0, 12.1] | 20.2 [20.0, 20.4] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-base | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 73.0 [69.7, 73.7] | 301.8 [300.5, 304.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-base | wake | 10 | 6.5 [6.4, 6.6] | 7.9 [7.7, 8.0] | 13.1 [13.0, 13.3] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final | echo64 | 10 | 10.7 [10.7, 10.7] | 12.0 [12.0, 12.1] | 20.3 [20.0, 20.6] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final | timer1ms | 10 | 66.7 [65.4, 68.7] | 298.5 [294.8, 300.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final | wake | 10 | 3.7 [3.7, 3.8] | 4.4 [4.3, 4.4] | 8.4 [8.0, 8.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-mimalloc | echo64 | 10 | 10.8 [10.8, 10.9] | 12.2 [12.1, 12.2] | 20.5 [20.4, 20.9] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-mimalloc | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-mimalloc | timer1ms | 10 | 66.1 [65.6, 67.6] | 299.8 [293.4, 301.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-mimalloc | wake | 10 | 3.9 [3.9, 3.9] | 4.6 [4.5, 4.6] | 8.6 [8.4, 8.7] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-slack1 | echo64 | 10 | 10.7 [10.7, 10.7] | 12.0 [11.9, 12.0] | 20.1 [20.1, 20.3] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-slack1 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-slack1 | timer1ms | 10 | 67.7 [66.1, 68.3] | 298.5 [294.3, 300.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-slack1 | wake | 10 | 3.6 [3.5, 3.7] | 4.3 [4.1, 4.3] | 8.0 [7.9, 8.4] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp1000 | echo64 | 10 | 10.7 [10.7, 10.8] | 12.0 [11.9, 12.1] | 20.2 [20.0, 20.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp1000 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp1000 | timer1ms | 10 | 3.2 [3.2, 3.3] | 4.4 [4.4, 4.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp1000 | wake | 10 | 3.6 [3.6, 3.7] | 4.3 [4.2, 4.3] | 8.0 [7.8, 8.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp50 | echo64 | 10 | 10.7 [10.7, 10.8] | 12.0 [12.0, 12.1] | 20.3 [20.1, 20.5] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp50 | spawn | 10 | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | 0.1 [0.1, 0.1] | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp50 | timer1ms | 10 | 62.2 [60.3, 63.7] | 294.3 [291.8, 298.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a | index-host1.csv | glommio-knob | glommio-final-spbp50 | wake | 10 | 3.6 [3.5, 3.7] | 4.2 [4.2, 4.3] | 7.9 [7.8, 8.2] | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host0.csv | glommio-knob | glommio-aa | timer1ms | 10 | 43.5 [42.5, 43.9] | 208.5 [207.6, 211.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host0.csv | glommio-knob | glommio-base | timer1ms | 10 | 43.6 [43.0, 43.9] | 210.1 [209.2, 213.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host0.csv | glommio-knob | glommio-final | timer1ms | 10 | 41.6 [41.4, 41.8] | 208.7 [208.1, 209.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host0.csv | glommio-knob | glommio-final-spin1000 | timer1ms | 10 | 3.1 [3.1, 3.1] | 4.5 [4.4, 4.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host1.csv | glommio-knob | glommio-aa | timer1ms | 10 | 69.6 [66.9, 71.7] | 297.3 [290.6, 303.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host1.csv | glommio-knob | glommio-base | timer1ms | 10 | 68.3 [65.8, 71.6] | 295.4 [292.1, 300.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host1.csv | glommio-knob | glommio-final | timer1ms | 10 | 66.9 [64.5, 70.7] | 299.6 [291.6, 301.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-glommio-a10a-spin | index-host1.csv | glommio-knob | glommio-final-spin1000 | timer1ms | 10 | 3.4 [3.3, 3.4] | 4.7 [4.7, 4.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-aa | echo64 | 10 | 4.1 [4.1, 4.2] | 4.8 [4.8, 4.8] | 9.6 [9.5, 9.7] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1028.4 [1028.1, 1031.7] | 1192.4 [1190.9, 1200.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-aa | wake | 10 | 4.3 [4.2, 4.4] | 5.5 [4.8, 6.2] | 9.0 [8.6, 9.2] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-base | echo64 | 10 | 4.2 [4.2, 4.2] | 4.8 [4.8, 4.8] | 9.6 [9.5, 9.8] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-base | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-base | timer1ms | 10 | 1028.6 [1028.1, 1029.1] | 1197.1 [1195.0, 1201.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-base | wake | 10 | 4.2 [4.1, 4.4] | 4.8 [4.6, 5.5] | 9.0 [8.4, 9.2] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final | echo64 | 10 | 4.2 [4.1, 4.2] | 4.8 [4.8, 4.8] | 9.5 [9.5, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final | timer1ms | 10 | 25.6 [25.4, 25.8] | 185.5 [183.2, 187.9] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final | wake | 10 | 4.3 [4.2, 4.4] | 4.7 [4.6, 4.8] | 8.8 [8.3, 8.9] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-mimalloc | echo64 | 10 | 4.2 [4.1, 4.2] | 4.8 [4.8, 4.8] | 9.5 [9.4, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-mimalloc | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-mimalloc | timer1ms | 10 | 25.7 [25.5, 26.9] | 186.2 [185.1, 196.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-mimalloc | wake | 10 | 4.2 [4.2, 4.3] | 4.7 [4.7, 4.8] | 8.7 [8.5, 8.9] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-slack1 | echo64 | 10 | 4.2 [4.1, 4.2] | 4.8 [4.8, 4.8] | 9.5 [9.5, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-slack1 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-slack1 | timer1ms | 10 | 25.7 [25.6, 26.7] | 186.6 [185.9, 194.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host0.csv | monoio-knob | monoio-final-slack1 | wake | 10 | 4.1 [4.0, 4.2] | 4.6 [4.5, 5.4] | 8.4 [8.1, 8.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-aa | echo64 | 10 | 4.3 [4.3, 4.3] | 4.8 [4.8, 4.8] | 9.5 [9.5, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-aa | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1076.7 [1072.1, 1077.2] | 1298.9 [1295.4, 1303.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-aa | wake | 10 | 4.4 [4.3, 4.5] | 5.0 [4.8, 5.9] | 9.0 [8.8, 9.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-base | echo64 | 10 | 4.3 [4.3, 4.3] | 4.8 [4.8, 4.8] | 9.5 [9.4, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-base | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-base | timer1ms | 10 | 1077.2 [1075.2, 1077.8] | 1301.5 [1294.3, 1304.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-base | wake | 10 | 4.4 [4.3, 4.6] | 5.8 [5.1, 6.4] | 9.0 [8.3, 9.2] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final | echo64 | 10 | 4.3 [4.3, 4.3] | 4.8 [4.8, 4.8] | 9.5 [9.5, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final | timer1ms | 10 | 51.9 [49.2, 52.8] | 280.4 [275.5, 282.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final | wake | 10 | 4.2 [3.2, 4.4] | 4.9 [4.7, 6.3] | 8.6 [7.3, 8.9] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-mimalloc | echo64 | 10 | 4.3 [4.3, 4.3] | 4.8 [4.8, 4.8] | 9.5 [9.4, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-mimalloc | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-mimalloc | timer1ms | 10 | 52.7 [48.0, 53.6] | 281.7 [276.2, 289.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-mimalloc | wake | 10 | 4.4 [4.3, 4.5] | 4.9 [4.8, 5.0] | 8.8 [8.6, 9.0] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-slack1 | echo64 | 10 | 4.3 [4.3, 4.3] | 4.8 [4.8, 4.8] | 9.5 [9.4, 9.6] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-slack1 | spawn | 10 | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-slack1 | timer1ms | 10 | 53.2 [49.3, 54.0] | 280.1 [278.1, 285.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a | index-host1.csv | monoio-knob | monoio-final-slack1 | wake | 10 | 4.2 [4.0, 4.2] | 4.7 [4.5, 6.1] | 8.4 [8.0, 8.6] | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host0.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1028.6 [1028.1, 1029.6] | 1193.0 [1191.9, 1199.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host0.csv | monoio-knob | monoio-base | timer1ms | 10 | 1028.4 [1028.1, 1029.1] | 1194.0 [1191.9, 1198.6] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host0.csv | monoio-knob | monoio-final | timer1ms | 10 | 25.6 [25.5, 25.7] | 187.2 [184.2, 188.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host0.csv | monoio-knob | monoio-final-spin1000 | timer1ms | 10 | 3.2 [3.2, 3.2] | 4.1 [4.1, 4.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host1.csv | monoio-knob | monoio-aa | timer1ms | 10 | 1076.2 [1071.1, 1078.3] | 1295.4 [1293.3, 1299.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host1.csv | monoio-knob | monoio-base | timer1ms | 10 | 1076.2 [1070.1, 1078.3] | 1294.8 [1292.3, 1297.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host1.csv | monoio-knob | monoio-final | timer1ms | 10 | 52.4 [49.7, 54.0] | 281.3 [278.8, 287.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-monoio-a10a-spin | index-host1.csv | monoio-knob | monoio-final-spin1000 | timer1ms | 10 | 3.4 [3.4, 3.4] | 4.4 [4.4, 4.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-base | echo64 | 10 | 22.9 [22.7, 23.1] | 32.2 [32.0, 32.3] | 45.5 [45.1, 49.0] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-base | spawn | 10 | 6.9 [5.9, 6.9] | 7.7 [7.5, 7.8] | 13.1 [12.8, 21.8] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-base | timer1ms | 10 | 30.2 [29.8, 31.1] | 185.0 [182.5, 187.1] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-base | wake | 10 | 4.2 [4.2, 4.3] | 4.6 [4.6, 5.4] | 9.0 [8.8, 12.9] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff | echo64 | 10 | 23.1 [20.9, 23.2] | 32.2 [30.8, 32.6] | 43.5 [41.0, 45.6] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff | spawn | 10 | 5.2 [4.4, 5.5] | 6.5 [6.0, 8.0] | 10.5 [10.4, 22.9] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff | timer1ms | 10 | 29.1 [28.1, 29.2] | 182.3 [178.2, 186.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff | wake | 10 | 2.8 [2.7, 2.8] | 3.0 [2.9, 3.1] | 5.8 [5.7, 5.9] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | echo64 | 10 | 22.6 [16.2, 22.8] | 31.7 [29.5, 32.1] | 42.0 [39.5, 44.0] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | spawn | 10 | 5.4 [3.9, 5.6] | 6.2 [6.1, 7.9] | 11.0 [10.5, 15.0] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | timer1ms | 10 | 29.0 [29.0, 29.3] | 181.9 [179.1, 182.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | wake | 10 | 2.8 [2.7, 2.8] | 3.0 [2.9, 3.0] | 5.2 [4.4, 5.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-sndbuf16k | echo64 | 10 | 23.1 [23.0, 23.4] | 32.1 [32.0, 32.4] | 44.7 [43.6, 45.2] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-sndbuf16k | spawn | 10 | 5.3 [5.1, 5.4] | 6.0 [5.9, 6.9] | 10.4 [10.2, 11.2] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-sndbuf16k | timer1ms | 10 | 29.0 [28.2, 29.3] | 178.6 [177.8, 181.0] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host0.csv | smol | smol-pin3-nodelayoff-sndbuf16k | wake | 10 | 2.8 [2.6, 2.8] | 3.0 [3.0, 5.3] | 5.7 [5.2, 6.1] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-base | echo64 | 10 | 22.8 [22.3, 23.1] | 34.5 [32.2, 34.7] | 51.6 [45.9, 53.0] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-base | spawn | 10 | 6.9 [6.6, 7.0] | 7.8 [7.5, 8.0] | 13.1 [12.7, 14.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-base | timer1ms | 10 | 54.4 [50.7, 55.6] | 282.5 [279.9, 291.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-base | wake | 10 | 4.2 [3.5, 4.3] | 4.9 [4.6, 5.9] | 8.6 [8.4, 9.0] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff | echo64 | 10 | 22.9 [22.8, 23.2] | 34.4 [34.0, 34.7] | 48.8 [47.8, 50.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff | spawn | 10 | 5.5 [5.3, 5.5] | 6.2 [6.1, 6.8] | 10.5 [10.3, 10.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff | timer1ms | 10 | 54.1 [51.9, 54.2] | 281.0 [280.2, 284.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff | wake | 10 | 2.8 [2.7, 2.8] | 3.1 [3.0, 3.1] | 5.6 [5.4, 5.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | echo64 | 10 | 22.7 [22.6, 22.9] | 34.7 [34.5, 34.8] | 50.0 [48.6, 50.8] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | spawn | 10 | 5.6 [5.4, 5.7] | 6.4 [6.2, 7.6] | 11.0 [10.5, 15.1] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | timer1ms | 10 | 53.9 [52.3, 54.3] | 280.4 [277.8, 285.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-rcvbuf16k | wake | 10 | 2.8 [2.7, 2.8] | 3.0 [3.0, 3.1] | 5.5 [4.9, 5.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-sndbuf16k | echo64 | 10 | 23.1 [22.7, 23.2] | 34.6 [34.2, 34.7] | 49.5 [48.1, 50.8] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-sndbuf16k | spawn | 10 | 5.5 [5.4, 5.6] | 6.2 [6.1, 6.4] | 10.6 [10.5, 10.7] | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-sndbuf16k | timer1ms | 10 | 54.2 [49.3, 54.4] | 287.0 [283.4, 289.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-smol-r4 | index-host1.csv | smol | smol-pin3-nodelayoff-sndbuf16k | wake | 10 | 2.8 [2.7, 2.9] | 3.1 [3.0, 4.4] | 5.7 [5.3, 7.5] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-base | echo64 | 10 | 20.9 [20.6, 20.9] | 32.4 [31.6, 32.7] | 45.5 [42.2, 47.9] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-base | spawn | 10 | 7.2 [7.1, 7.3] | 8.5 [8.4, 8.6] | 15.2 [14.5, 15.8] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-base | timer1ms | 10 | 1335.3 [1298.9, 1345.5] | 1601.0 [1580.5, 1610.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-base | wake | 10 | 2.9 [2.7, 2.9] | 3.2 [3.1, 3.9] | 6.3 [6.0, 13.9] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1 | echo64 | 10 | 20.6 [20.4, 20.8] | 32.3 [31.0, 32.7] | 44.6 [42.8, 47.5] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1 | spawn | 10 | 6.5 [6.4, 6.6] | 8.1 [7.8, 8.3] | 15.3 [13.3, 18.7] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1 | timer1ms | 10 | 1329.7 [1242.1, 1344.5] | 1600.5 [1585.2, 1601.5] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1 | wake | 10 | 2.9 [2.8, 2.9] | 3.2 [3.1, 4.2] | 6.6 [6.0, 7.4] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-gqi127 | echo64 | 10 | 20.9 [20.6, 21.1] | 32.6 [32.4, 32.8] | 47.6 [45.4, 52.6] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-gqi127 | spawn | 10 | 6.5 [6.4, 6.6] | 7.9 [7.5, 8.2] | 14.6 [12.9, 18.0] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-gqi127 | timer1ms | 10 | 1340.4 [1293.8, 1354.8] | 1604.1 [1590.3, 1611.8] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-gqi127 | wake | 10 | 2.9 [2.8, 3.0] | 3.5 [3.3, 4.7] | 7.8 [6.3, 10.5] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-keepalive100 | echo64 | 10 | 20.8 [20.6, 20.9] | 32.6 [32.1, 32.8] | 46.0 [45.0, 49.3] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-keepalive100 | spawn | 10 | 6.5 [6.3, 6.6] | 8.0 [7.4, 8.3] | 14.4 [12.7, 15.6] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-keepalive100 | timer1ms | 10 | 1334.8 [1309.2, 1345.5] | 1605.1 [1595.4, 1611.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host0.csv | tokio-knob | tokio-workers1-keepalive100 | wake | 10 | 2.9 [2.9, 3.0] | 3.3 [3.2, 3.3] | 6.3 [6.1, 6.6] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-base | echo64 | 10 | 21.0 [20.7, 21.2] | 33.8 [33.3, 34.8] | 50.1 [47.1, 55.4] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-base | spawn | 10 | 7.3 [7.2, 7.5] | 8.7 [8.5, 8.9] | 15.0 [14.6, 15.8] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-base | timer1ms | 10 | 1384.4 [1361.4, 1395.7] | 1709.1 [1703.4, 1722.4] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-base | wake | 10 | 2.8 [2.8, 2.9] | 3.6 [3.2, 4.0] | 6.5 [5.9, 10.0] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1 | echo64 | 10 | 20.9 [18.4, 21.1] | 34.7 [33.0, 34.9] | 51.0 [46.1, 54.1] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1 | spawn | 10 | 6.4 [5.8, 6.6] | 7.7 [7.5, 8.1] | 13.2 [12.7, 22.3] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1 | timer1ms | 10 | 1366.0 [1265.7, 1396.7] | 1703.9 [1682.4, 1718.3] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1 | wake | 10 | 3.0 [3.0, 3.1] | 3.5 [3.3, 3.7] | 6.5 [6.1, 6.9] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-gqi127 | echo64 | 10 | 20.9 [20.6, 21.2] | 34.4 [32.9, 34.8] | 49.8 [46.6, 52.6] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-gqi127 | spawn | 10 | 6.6 [6.5, 6.7] | 7.8 [7.7, 8.0] | 14.6 [12.9, 19.8] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-gqi127 | timer1ms | 10 | 1380.9 [1287.2, 1395.7] | 1708.0 [1688.1, 1713.7] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-gqi127 | wake | 10 | 2.9 [2.8, 3.0] | 3.5 [3.3, 3.7] | 6.4 [6.3, 13.0] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-keepalive100 | echo64 | 10 | 20.7 [20.5, 20.9] | 34.3 [33.3, 35.0] | 50.0 [48.0, 53.5] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-keepalive100 | spawn | 10 | 6.6 [6.5, 6.6] | 7.7 [7.5, 8.0] | 15.4 [12.7, 22.6] | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-keepalive100 | timer1ms | 10 | 1307.6 [1215.5, 1386.5] | 1688.1 [1662.5, 1714.2] | n/a (count<100000) | n/a [n/a, n/a] |
| aws-tokio-r4 | index-host1.csv | tokio-knob | tokio-workers1-keepalive100 | wake | 10 | 3.0 [2.8, 3.1] | 3.9 [3.4, 4.5] | 7.7 [6.7, 8.4] | n/a [n/a, n/a] |

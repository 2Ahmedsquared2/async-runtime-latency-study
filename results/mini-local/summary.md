
### p50 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p50 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 8.2 | n/a | baseline |
| mini-s1 | echo4k | 5 | 5.8 | n/a | -2.4 [-2.5, -2.4] |
| mini-s2 | echo4k | 5 | 5.8 | -0.0 [-0.0, 0.0] | -2.5 [-2.5, -2.4] |
| mini-s3 | echo4k | 5 | 5.7 | -0.0 [-0.1, -0.0] | -2.5 [-2.5, -2.5] |
| mini-s4 | echo4k | 5 | 5.7 | -0.0 [-0.1, -0.0] | -2.5 [-2.6, -2.5] |
| busypoll-base | echo64 | 5 | 6.2 | n/a | baseline |
| mini-s1 | echo64 | 5 | 5.3 | n/a | -0.9 [-0.9, -0.9] |
| mini-s2 | echo64 | 5 | 5.3 | 0.0 [-0.0, 0.0] | -0.9 [-0.9, -0.9] |
| mini-s3 | echo64 | 5 | 5.2 | -0.0 [-0.1, 0.0] | -0.9 [-1.0, -0.9] |
| mini-s4 | echo64 | 5 | 5.2 | -0.0 [-0.1, 0.0] | -0.9 [-1.0, -0.9] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.5 | n/a | 0.5 [0.5, 0.5] |
| mini-s2 | spawn | 5 | 0.5 | -0.0 [-0.0, -0.0] | 0.5 [0.5, 0.5] |
| mini-s3 | spawn | 5 | 0.5 | -0.0 [-0.0, -0.0] | 0.5 [0.4, 0.5] |
| mini-s4 | spawn | 5 | 0.5 | -0.0 [-0.0, -0.0] | 0.4 [0.4, 0.4] |
| busypoll-base | timer100us | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer100us | 5 | 955.4 | n/a | 955.3 [954.8, 955.3] |
| mini-s2 | timer100us | 5 | 954.9 | -0.5 [-0.5, 0.0] | 954.8 [954.8, 955.3] |
| mini-s3 | timer100us | 5 | 0.4 | -954.5 [-955.0, -954.5] | 0.3 [0.3, 0.3] |
| mini-s4 | timer100us | 5 | 0.4 | -0.0 [-0.0, 0.0] | 0.3 [0.3, 0.3] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 54.9 | n/a | 54.8 [54.7, 54.9] |
| mini-s2 | timer1ms | 5 | 54.8 | -0.1 [-0.2, 0.1] | 54.8 [54.6, 54.9] |
| mini-s3 | timer1ms | 5 | 0.5 | -54.4 [-54.5, -54.2] | 0.4 [0.4, 0.4] |
| mini-s4 | timer1ms | 5 | 0.5 | -0.0 [-0.0, 0.0] | 0.4 [0.4, 0.4] |
| busypoll-base | wake | 5 | 4.1 | n/a | baseline |
| mini-s1 | wake | 5 | 5.7 | n/a | 1.6 [1.5, 1.7] |
| mini-s2 | wake | 5 | 5.8 | 0.1 [-0.0, 0.2] | 1.6 [1.5, 1.7] |
| mini-s3 | wake | 5 | 0.9 | -4.9 [-4.9, -4.8] | -3.2 [-3.3, -3.2] |
| mini-s4 | wake | 5 | 0.8 | -0.1 [-0.2, -0.1] | -3.3 [-3.4, -3.3] |

### p99 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p99 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 10.9 | n/a | baseline |
| mini-s1 | echo4k | 5 | 6.1 | n/a | -4.8 [-5.0, -3.1] |
| mini-s2 | echo4k | 5 | 6.2 | 0.0 [-0.1, 2.7] | -4.8 [-4.9, -2.1] |
| mini-s3 | echo4k | 5 | 6.1 | -0.1 [-2.8, -0.0] | -4.8 [-5.0, -3.1] |
| mini-s4 | echo4k | 5 | 7.3 | 1.3 [-0.1, 2.0] | -3.6 [-4.9, -1.9] |
| busypoll-base | echo64 | 5 | 6.9 | n/a | baseline |
| mini-s1 | echo64 | 5 | 5.6 | n/a | -1.3 [-1.4, -1.2] |
| mini-s2 | echo64 | 5 | 5.6 | -0.0 [-0.1, 0.0] | -1.3 [-1.4, -1.3] |
| mini-s3 | echo64 | 5 | 5.6 | 0.0 [-0.1, 2.7] | -1.3 [-1.4, 1.3] |
| mini-s4 | echo64 | 5 | 5.5 | -0.1 [-2.7, 0.0] | -1.4 [-1.5, -1.3] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.5 | n/a | 0.5 [0.5, 0.5] |
| mini-s2 | spawn | 5 | 0.5 | -0.0 [-0.0, -0.0] | 0.5 [0.5, 0.5] |
| mini-s3 | spawn | 5 | 0.5 | -0.0 [-0.0, -0.0] | 0.5 [0.5, 0.5] |
| mini-s4 | spawn | 5 | 0.5 | -0.0 [-0.0, 0.1] | 0.4 [0.4, 0.6] |
| busypoll-base | timer100us | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer100us | 5 | 958.0 | n/a | 957.9 [957.4, 958.4] |
| mini-s2 | timer100us | 5 | 957.4 | -0.5 [-1.0, 0.5] | 957.4 [956.8, 958.4] |
| mini-s3 | timer100us | 5 | 0.5 | -956.9 [-957.9, -956.0] | 0.5 [0.4, 1.4] |
| mini-s4 | timer100us | 5 | 0.5 | 0.0 [-0.9, 0.0] | 0.5 [0.5, 0.5] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 57.0 | n/a | 56.9 [56.8, 57.1] |
| mini-s2 | timer1ms | 5 | 57.7 | 0.7 [-0.1, 3.0] | 57.6 [56.9, 59.9] |
| mini-s3 | timer1ms | 5 | 0.6 | -57.2 [-59.4, -56.4] | 0.5 [0.5, 0.5] |
| mini-s4 | timer1ms | 5 | 0.6 | 0.0 [-0.1, 0.1] | 0.5 [0.5, 0.5] |
| busypoll-base | wake | 5 | 4.2 | n/a | baseline |
| mini-s1 | wake | 5 | 6.0 | n/a | 1.8 [1.7, 2.1] |
| mini-s2 | wake | 5 | 6.1 | 0.0 [-0.2, 0.2] | 1.9 [1.7, 2.0] |
| mini-s3 | wake | 5 | 1.1 | -5.0 [-5.0, -4.8] | -3.1 [-3.1, -3.0] |
| mini-s4 | wake | 5 | 0.9 | -0.2 [-0.3, -0.1] | -3.3 [-3.3, -3.2] |

### p99.9 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p99.9 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 13.0 | n/a | baseline |
| mini-s1 | echo4k | 5 | 10.5 | n/a | -2.5 [-4.9, -2.2] |
| mini-s2 | echo4k | 5 | 10.7 | 0.1 [-0.1, 0.7] | -2.3 [-4.7, -1.9] |
| mini-s3 | echo4k | 5 | 10.6 | -0.1 [-0.6, 0.2] | -2.4 [-4.8, -2.1] |
| mini-s4 | echo4k | 5 | 10.4 | -0.2 [-0.3, 0.5] | -2.6 [-5.0, -2.0] |
| busypoll-base | echo64 | 5 | 11.0 | n/a | baseline |
| mini-s1 | echo64 | 5 | 9.8 | n/a | -1.2 [-3.5, -0.8] |
| mini-s2 | echo64 | 5 | 9.7 | -0.1 [-0.3, 0.4] | -1.3 [-3.6, -0.8] |
| mini-s3 | echo64 | 5 | 9.6 | -0.1 [-0.4, 4.0] | -1.4 [-3.7, 2.7] |
| mini-s4 | echo64 | 5 | 9.6 | -0.0 [-4.1, 0.2] | -1.4 [-4.0, -1.1] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.6 | n/a | 0.6 [0.6, 0.7] |
| mini-s2 | spawn | 5 | 0.6 | 0.0 [-0.1, 0.0] | 0.6 [0.6, 0.6] |
| mini-s3 | spawn | 5 | 0.6 | -0.1 [-0.1, -0.0] | 0.5 [0.5, 0.6] |
| mini-s4 | spawn | 5 | 0.6 | 0.0 [-0.1, 2.4] | 0.5 [0.5, 2.9] |
| busypoll-base | timer100us | 5 | 3.8 | n/a | baseline |
| mini-s1 | timer100us | 5 | 970.2 | n/a | 966.5 [956.2, 986.9] |
| mini-s2 | timer100us | 5 | 974.3 | 4.1 [-16.4, 1616.9] | 970.6 [956.2, 2576.7] |
| mini-s3 | timer100us | 5 | 5.0 | -969.4 [-2575.5, -954.5] | 1.2 [-0.7, 10.2] |
| mini-s4 | timer100us | 5 | 3.8 | -1.2 [-10.2, 4.7] | -0.0 [-1.1, 5.8] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 69.1 | n/a | 69.0 [45.6, 76.2] |
| mini-s2 | timer1ms | 5 | 107.7 | 38.6 [-11.1, 1849.9] | 107.6 [54.4, 1918.9] |
| mini-s3 | timer1ms | 5 | 3.6 | -104.1 [-1915.4, -6.0] | 3.5 [-19.9, 71.8] |
| mini-s4 | timer1ms | 5 | 9.2 | 5.5 [-62.8, 314.9] | 9.1 [-14.4, 318.4] |
| busypoll-base | wake | 5 | 7.8 | n/a | baseline |
| mini-s1 | wake | 5 | 10.3 | n/a | 2.5 [2.1, 2.7] |
| mini-s2 | wake | 5 | 10.3 | 0.0 [-0.4, 0.4] | 2.5 [2.1, 2.7] |
| mini-s3 | wake | 5 | 3.8 | -6.5 [-6.6, -6.0] | -3.9 [-4.1, -3.8] |
| mini-s4 | wake | 5 | 3.6 | -0.2 [-0.3, 0.1] | -4.2 [-4.3, -3.8] |

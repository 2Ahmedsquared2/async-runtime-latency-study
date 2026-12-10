
### p50 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p50 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 8.4 | n/a | baseline |
| mini-s1 | echo4k | 5 | 5.8 | n/a | -2.6 [-2.9, -2.3] |
| mini-s2 | echo4k | 5 | 5.8 | 0.0 [-0.0, 0.1] | -2.6 [-2.8, -2.3] |
| mini-s3 | echo4k | 5 | 5.8 | -0.0 [-0.1, -0.0] | -2.6 [-2.9, -2.4] |
| mini-s4 | echo4k | 5 | 5.8 | -0.0 [-0.1, 0.0] | -2.6 [-2.9, -2.4] |
| busypoll-base | echo64 | 5 | 6.2 | n/a | baseline |
| mini-s1 | echo64 | 5 | 5.3 | n/a | -0.9 [-1.1, -0.8] |
| mini-s2 | echo64 | 5 | 5.3 | 0.0 [-0.0, 0.1] | -0.9 [-1.1, -0.7] |
| mini-s3 | echo64 | 5 | 5.3 | -0.0 [-0.1, 0.0] | -0.9 [-1.1, -0.8] |
| mini-s4 | echo64 | 5 | 5.2 | -0.0 [-0.1, 0.0] | -1.0 [-1.2, -0.8] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.5 | n/a | 0.5 [0.5, 0.5] |
| mini-s2 | spawn | 5 | 0.5 | 0.0 [-0.0, 0.0] | 0.5 [0.5, 0.5] |
| mini-s3 | spawn | 5 | 0.5 | -0.0 [-0.1, 0.0] | 0.5 [0.5, 0.5] |
| mini-s4 | spawn | 5 | 0.5 | -0.0 [-0.1, -0.0] | 0.5 [0.4, 0.5] |
| busypoll-base | timer100us | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer100us | 5 | 955.4 | n/a | 955.3 [954.8, 955.3] |
| mini-s2 | timer100us | 5 | 955.4 | 0.0 [-0.5, 0.5] | 955.3 [954.8, 955.3] |
| mini-s3 | timer100us | 5 | 0.4 | -955.0 [-955.0, -954.5] | 0.3 [0.3, 0.4] |
| mini-s4 | timer100us | 5 | 0.4 | -0.0 [-0.0, -0.0] | 0.3 [0.3, 0.3] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 54.9 | n/a | 54.9 [54.7, 55.0] |
| mini-s2 | timer1ms | 5 | 54.9 | 0.0 [-0.2, 0.2] | 54.9 [54.8, 54.9] |
| mini-s3 | timer1ms | 5 | 0.5 | -54.4 [-54.5, -54.4] | 0.4 [0.4, 0.4] |
| mini-s4 | timer1ms | 5 | 0.5 | -0.0 [-0.0, 0.0] | 0.4 [0.4, 0.4] |
| busypoll-base | wake | 5 | 4.1 | n/a | baseline |
| mini-s1 | wake | 5 | 5.8 | n/a | 1.7 [1.6, 1.7] |
| mini-s2 | wake | 5 | 2.3 | -3.5 [-3.6, -3.5] | -1.9 [-1.9, -1.8] |
| mini-s3 | wake | 5 | 4.2 | 2.0 [1.9, 2.0] | 0.1 [0.1, 0.2] |
| mini-s4 | wake | 5 | 4.2 | -0.0 [-0.1, 0.0] | 0.1 [0.1, 0.1] |

### p99 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p99 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 11.3 | n/a | baseline |
| mini-s1 | echo4k | 5 | 7.6 | n/a | -3.8 [-5.1, -1.9] |
| mini-s2 | echo4k | 5 | 6.1 | -1.5 [-3.0, -0.1] | -5.2 [-5.4, -4.1] |
| mini-s3 | echo4k | 5 | 6.3 | 0.2 [-0.9, 2.1] | -5.0 [-5.3, -3.1] |
| mini-s4 | echo4k | 5 | 7.0 | 0.7 [-1.2, 1.0] | -4.3 [-5.3, -3.6] |
| busypoll-base | echo64 | 5 | 7.1 | n/a | baseline |
| mini-s1 | echo64 | 5 | 5.6 | n/a | -1.5 [-1.8, -1.4] |
| mini-s2 | echo64 | 5 | 5.6 | 0.0 [-0.1, 1.8] | -1.5 [-1.7, 0.3] |
| mini-s3 | echo64 | 5 | 5.6 | -0.0 [-1.8, -0.0] | -1.5 [-1.8, -1.4] |
| mini-s4 | echo64 | 5 | 5.9 | 0.3 [-0.1, 2.2] | -1.2 [-1.7, 0.7] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.6 | n/a | 0.5 [0.5, 2.4] |
| mini-s2 | spawn | 5 | 0.6 | 0.0 [-1.8, 0.1] | 0.6 [0.5, 0.6] |
| mini-s3 | spawn | 5 | 0.6 | -0.0 [-0.1, 0.0] | 0.5 [0.5, 0.5] |
| mini-s4 | spawn | 5 | 0.5 | -0.0 [-0.1, -0.0] | 0.5 [0.5, 0.5] |
| busypoll-base | timer100us | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer100us | 5 | 958.5 | n/a | 958.4 [957.4, 958.9] |
| mini-s2 | timer100us | 5 | 958.0 | -0.5 [-1.5, 15.9] | 957.9 [956.8, 974.3] |
| mini-s3 | timer100us | 5 | 0.6 | -957.4 [-973.8, -956.4] | 0.5 [0.5, 0.5] |
| mini-s4 | timer100us | 5 | 0.6 | -0.0 [-0.0, 0.0] | 0.5 [0.5, 0.5] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 57.5 | n/a | 57.4 [56.8, 59.4] |
| mini-s2 | timer1ms | 5 | 57.2 | -0.2 [-2.2, 22.5] | 57.2 [57.1, 79.8] |
| mini-s3 | timer1ms | 5 | 0.6 | -56.6 [-79.3, -56.5] | 0.5 [0.5, 0.5] |
| mini-s4 | timer1ms | 5 | 0.6 | -0.0 [-0.0, 0.0] | 0.5 [0.5, 0.5] |
| busypoll-base | wake | 5 | 4.2 | n/a | baseline |
| mini-s1 | wake | 5 | 6.9 | n/a | 2.7 [1.0, 3.1] |
| mini-s2 | wake | 5 | 3.0 | -4.0 [-4.3, -3.2] | -1.3 [-2.9, -1.2] |
| mini-s3 | wake | 5 | 4.3 | 1.4 [1.3, 2.3] | 0.1 [-1.6, 1.0] |
| mini-s4 | wake | 5 | 4.3 | 0.0 [-0.9, 0.0] | 0.1 [-1.6, 0.1] |

### p99.9 (LOCAL; us; delta = median difference [95% bootstrap CI])

| Trial | Workload | n | p99.9 us | Δ vs previous step | Δ vs busypoll-base |
|---|---|---|---|---|---|
| busypoll-base | echo4k | 5 | 12.8 | n/a | baseline |
| mini-s1 | echo4k | 5 | 10.4 | n/a | -2.4 [-6.8, -0.3] |
| mini-s2 | echo4k | 5 | 10.2 | -0.2 [-2.3, 0.1] | -2.6 [-7.0, -2.3] |
| mini-s3 | echo4k | 5 | 10.3 | 0.1 [-0.3, 1.0] | -2.5 [-6.8, -1.6] |
| mini-s4 | echo4k | 5 | 10.5 | 0.2 [-0.7, 0.6] | -2.3 [-6.7, -2.0] |
| busypoll-base | echo64 | 5 | 10.6 | n/a | baseline |
| mini-s1 | echo64 | 5 | 9.6 | n/a | -1.0 [-1.3, -0.8] |
| mini-s2 | echo64 | 5 | 9.7 | 0.1 [-0.2, 0.3] | -0.9 [-1.3, -0.7] |
| mini-s3 | echo64 | 5 | 9.3 | -0.4 [-0.4, -0.1] | -1.3 [-1.6, -1.0] |
| mini-s4 | echo64 | 5 | 9.6 | 0.3 [0.1, 1.5] | -1.0 [-1.3, 0.2] |
| busypoll-base | spawn | 5 | 0.0 | n/a | baseline |
| mini-s1 | spawn | 5 | 0.8 | n/a | 0.7 [0.6, 2.7] |
| mini-s2 | spawn | 5 | 0.7 | -0.1 [-2.1, 1.4] | 0.6 [0.6, 2.1] |
| mini-s3 | spawn | 5 | 0.7 | 0.0 [-1.4, 0.5] | 0.6 [0.6, 1.1] |
| mini-s4 | spawn | 5 | 0.6 | -0.1 [-0.6, -0.0] | 0.6 [0.5, 0.6] |
| busypoll-base | timer100us | 5 | 3.9 | n/a | baseline |
| mini-s1 | timer100us | 5 | 974.8 | n/a | 970.9 [958.5, 1047.7] |
| mini-s2 | timer100us | 5 | 981.0 | 6.1 [-70.7, 18.4] | 977.0 [962.6, 987.5] |
| mini-s3 | timer100us | 5 | 3.6 | -977.3 [-987.1, -964.0] | -0.3 [-12.7, 1.0] |
| mini-s4 | timer100us | 5 | 3.6 | -0.1 [-1.0, 3.9] | -0.4 [-12.8, 3.6] |
| busypoll-base | timer1ms | 5 | 0.1 | n/a | baseline |
| mini-s1 | timer1ms | 5 | 68.2 | n/a | 68.1 [58.4, 85.6] |
| mini-s2 | timer1ms | 5 | 91.1 | 22.9 [-15.3, 339.3] | 91.0 [66.0, 407.4] |
| mini-s3 | timer1ms | 5 | 3.9 | -87.2 [-403.6, 677.4] | 3.8 [-0.7, 768.4] |
| mini-s4 | timer1ms | 5 | 3.1 | -0.8 [-765.4, 0.7] | 3.0 [-1.4, 3.8] |
| busypoll-base | wake | 5 | 7.8 | n/a | baseline |
| mini-s1 | wake | 5 | 10.0 | n/a | 2.2 [1.9, 3.2] |
| mini-s2 | wake | 5 | 6.0 | -4.0 [-5.0, -3.7] | -1.8 [-2.0, -1.5] |
| mini-s3 | wake | 5 | 8.0 | 2.0 [1.7, 2.2] | 0.2 [-0.1, 0.5] |
| mini-s4 | wake | 5 | 7.8 | -0.1 [-0.4, 0.2] | 0.1 [-0.2, 0.4] |

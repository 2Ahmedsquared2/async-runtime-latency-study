| Trial | Workload | n | p50 us | Δp50 us [95% CI] | p99 us | Δp99 us [95% CI] | p99.9 us | Δp99.9 us [95% CI] |
|---|---|---|---|---|---|---|---|---|
| busypoll-base | echo64 | 3 | 6.1 | baseline | 6.8 | baseline | 10.8 | baseline |
| busypoll-base | spawn | 3 | 0.0 | baseline | 0.0 | baseline | 0.0 | baseline |
| busypoll-base | timer1ms | 3 | 0.1 | baseline | 0.1 | baseline | 0.1 | baseline |
| busypoll-base | wake | 3 | 0.2 | baseline | 0.2 | baseline | 0.3 | baseline |
| compio-base | echo64 | 3 | 6.1 | baseline | 6.5 | baseline | 13.8 | baseline |
| compio-base | spawn | 3 | 0.2 | baseline | 4.1 | baseline | 4.2 | baseline |
| compio-base | timer1ms | 3 | 4.2 | baseline | 7.8 | baseline | 36.0 | baseline |
| compio-base | wake | 3 | 5.9 | baseline | 6.6 | baseline | 10.2 | baseline |
| glommio-base | echo64 | 3 | 13.6 | baseline | 17.6 | baseline | 20.3 | baseline |
| glommio-base | spawn | 3 | 0.1 | baseline | 0.1 | baseline | 0.1 | baseline |
| glommio-base | timer1ms | 3 | 11.2 | baseline | 16.6 | baseline | 65.1 | baseline |
| glommio-base | wake | 3 | 6.7 | baseline | 12.6 | baseline | 16.5 | baseline |
| monoio-base | echo64 | 3 | 5.8 | baseline | 6.6 | baseline | 10.2 | baseline |
| monoio-base | spawn | 3 | 0.2 | baseline | 0.2 | baseline | 0.3 | baseline |
| monoio-base | timer1ms | 3 | 1005.6 | baseline | 1010.2 | baseline | 1017.3 | baseline |
| monoio-base | wake | 3 | 6.6 | baseline | 7.0 | baseline | 11.2 | baseline |
| monoio-legacy | echo64 | 3 | 5.4 | -0.4 [-0.5, -0.4] | 5.7 | -0.9 [-3.7, -0.4] | 9.5 | -0.7 [-6.5, -0.4] |
| monoio-legacy | spawn | 3 | 0.3 | 0.0 [0.0, 0.0] | 0.3 | 0.0 [0.0, 0.0] | 0.3 | 0.0 [0.0, 0.1] |
| monoio-legacy | timer1ms | 3 | 1055.7 | 50.2 [50.2, 50.2] | 1110.0 | 99.8 [96.3, 100.4] | 1111.0 | 93.7 [69.6, 100.4] |
| monoio-legacy | wake | 3 | 6.1 | -0.5 [-0.6, -0.3] | 6.7 | -0.3 [-1.9, 1.1] | 10.5 | -0.7 [-1.5, -0.2] |
| smol-base | echo64 | 3 | 28.5 | baseline | 34.8 | baseline | 1371.1 | baseline |
| smol-base | spawn | 3 | 11.0 | baseline | 13.6 | baseline | 16.3 | baseline |
| smol-base | timer1ms | 3 | 6.1 | baseline | 10.2 | baseline | 33.4 | baseline |
| smol-base | wake | 3 | 6.1 | baseline | 6.7 | baseline | 10.5 | baseline |
| tokio-base | echo64 | 3 | 1131.5 | baseline | 1955.8 | baseline | 2064.4 | baseline |
| tokio-base | spawn | 3 | 14.4 | baseline | 17.5 | baseline | 23.0 | baseline |
| tokio-base | timer1ms | 3 | 1073.2 | baseline | 1128.4 | baseline | 1163.3 | baseline |
| tokio-base | wake | 3 | 5.1 | baseline | 6.1 | baseline | 9.9 | baseline |
| tokio-nodelayoff | echo64 | 3 | 1154.0 | 22.5 [-21.5, 66.6] | 1958.9 | 3.1 [-23.6, 31.7] | 2038.8 | -25.6 [-4771.8, 30.7] |
| tokio-nodelayoff | spawn | 3 | 14.5 | 0.1 [-0.3, 11.2] | 17.6 | 0.1 [-0.8, 4.3] | 22.9 | -0.2 [-7.2, 6.6] |
| tokio-nodelayoff | timer1ms | 3 | 1073.2 | 0.0 [-1.0, 3.1] | 1126.4 | -2.0 [-49.2, 3.1] | 1131.5 | -31.7 [-3115.0, 3.1] |
| tokio-nodelayoff | wake | 3 | 4.8 | -0.3 [-0.5, 0.5] | 5.1 | -1.0 [-1.8, 0.8] | 8.9 | -0.9 [-2.0, 1.1] |

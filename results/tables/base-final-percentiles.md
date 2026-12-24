# Base and final of each runtime: p50, p75, p99 in us

Made by `scripts/latency_tables.py percentiles` from the search runs in `configs/tables/base-final`. Each cell is the median over the runs of one host.
Descriptive: no test and no interval. The comparison run, and not this table, is the source of latency claims. The hosts of two run ids are
different machines, so a number here is read beside its own base only.

Some finals were chosen on these same runs, which can make their speed-ups look larger than they are. A final is a setup and not only a runtime:
`smol-pin3-nodelayoff` has TCP_NODELAY off, and `glommio-pin3-spin7` keeps its core busy for up to 7 us before it sleeps. CPU time is not in this table.

| runtime | workload | host | n | base p50 / p75 / p99 (us) | final p50 / p75 / p99 (us) | speed-up p50 / p75 / p99 |
|---|---|---|---|---|---|---|
| tokio | wake | h0 | 10/10 | 2.69 / 2.75 / 2.96 | 2.71 / 2.76 / 2.93 | 1.0x / 1.0x / 1.0x |
| tokio | wake | h1 | 10/10 | 2.81 / 2.88 / 3.28 | 2.85 / 2.95 / 3.27 | 1.0x / 1.0x / 1.0x |
| tokio | spawn | h0 | 10/10 | 6.72 / 6.97 / 7.74 | 6.20 / 6.29 / 7.44 | 1.1x / 1.1x / 1.0x |
| tokio | spawn | h1 | 10/10 | 7.00 / 7.23 / 8.34 | 6.39 / 6.50 / 7.56 | 1.1x / 1.1x / 1.1x |
| tokio | timer1ms | h0 | 10/10 | 1243 / 1335 / 1493 | 1299 / 1351 / 1514 | 1.0x / 1.0x / 1.0x |
| tokio | timer1ms | h1 | 10/10 | 1253 / 1350 / 1552 | 1305 / 1365 / 1568 | 1.0x / 1.0x / 1.0x |
| tokio | echo64 | h0 | 10/10 | 21.1 / 21.3 / 29.3 | 20.8 / 21.0 / 29.6 | 1.0x / 1.0x / 1.0x |
| tokio | echo64 | h1 | 10/10 | 21.2 / 21.5 / 31.2 | 21.3 / 21.6 / 31.8 | 1.0x / 1.0x / 1.0x |
| smol | wake | h0 | 10/10 | 4.04 / 4.08 / 4.27 | 2.53 / 2.59 / 2.83 | 1.6x / 1.6x / 1.5x |
| smol | wake | h1 | 10/10 | 4.18 / 4.26 / 5.10 | 2.71 / 2.77 / 3.05 | 1.5x / 1.5x / 1.7x |
| smol | spawn | h0 | 10/10 | 6.46 / 6.56 / 7.01 | 5.10 / 5.18 / 5.77 | 1.3x / 1.3x / 1.2x |
| smol | spawn | h1 | 10/10 | 6.68 / 6.81 / 7.68 | 5.38 / 5.50 / 6.24 | 1.2x / 1.2x / 1.2x |
| smol | timer1ms | h0 | 10/10 | 26.8 / 30.4 / 129.3 | 26.2 / 29.6 / 122.0 | 1.0x / 1.0x / 1.1x |
| smol | timer1ms | h1 | 10/10 | 27.3 / 32.8 / 187.6 | 28.1 / 33.3 / 189.7 | 1.0x / 1.0x / 1.0x |
| smol | echo64 | h0 | 10/10 | 23.0 / 23.2 / 27.9 | 23.0 / 23.2 / 27.7 | 1.0x / 1.0x / 1.0x |
| smol | echo64 | h1 | 10/10 | 23.3 / 23.6 / 32.5 | 23.2 / 23.5 / 32.2 | 1.0x / 1.0x / 1.0x |
| monoio | wake | h0 | 10/10 | 4.26 / 4.32 / 4.86 | 3.90 / 4.03 / 4.16 | 1.1x / 1.1x / 1.2x |
| monoio | wake | h1 | 10/10 | 4.37 / 4.43 / 4.93 | 4.16 / 4.21 / 4.59 | 1.1x / 1.1x / 1.1x |
| monoio | spawn | h0 | 10/10 | 0.20 / 0.21 / 0.22 | 0.21 / 0.21 / 0.22 | 1.0x / 1.0x / 1.0x |
| monoio | spawn | h1 | 10/10 | 0.20 / 0.20 / 0.23 | 0.20 / 0.20 / 0.23 | 1.0x / 1.0x / 1.0x |
| monoio | timer1ms | h0 | 10/10 | 1026 / 1043 / 1143 | 25.0 / 28.7 / 136.2 | 41.0x / 36.4x / 8.4x |
| monoio | timer1ms | h1 | 10/10 | 1027 / 1047 / 1194 | 27.0 / 32.2 / 187.3 | 38.1x / 32.5x / 6.4x |
| monoio | echo64 | h0 | 10/10 | 3.95 / 3.98 / 4.11 | 3.94 / 3.97 / 4.11 | 1.0x / 1.0x / 1.0x |
| monoio | echo64 | h1 | 10/10 | 3.96 / 4.03 / 4.75 | 3.96 / 4.03 / 4.74 | 1.0x / 1.0x / 1.0x |
| glommio | wake | h0 | 10/10 | 6.71 / 6.80 / 7.70 | 3.71 / 3.85 / 4.27 | 1.8x / 1.8x / 1.8x |
| glommio | wake | h1 | 10/10 | 6.31 / 6.46 / 7.61 | 3.52 / 3.61 / 4.12 | 1.8x / 1.8x / 1.8x |
| glommio | spawn | h0 | 10/10 | 0.09 / 0.09 / 0.09 | 0.09 / 0.09 / 0.09 | 1.0x / 1.0x / 1.0x |
| glommio | spawn | h1 | 10/10 | 0.08 / 0.08 / 0.09 | 0.08 / 0.08 / 0.09 | 1.0x / 1.0x / 1.0x |
| glommio | timer1ms | h0 | 10/10 | 45.5 / 61.6 / 185.2 | 45.1 / 60.5 / 187.6 | 1.0x / 1.0x / 1.0x |
| glommio | timer1ms | h1 | 10/10 | 43.6 / 68.6 / 198.4 | 43.4 / 72.1 / 198.2 | 1.0x / 1.0x / 1.0x |
| glommio | echo64 | h0 | 10/10 | 11.4 / 11.6 / 12.3 | 11.4 / 11.7 / 12.4 | 1.0x / 1.0x / 1.0x |
| glommio | echo64 | h1 | 10/10 | 10.4 / 10.5 / 11.9 | 10.4 / 10.5 / 12.0 | 1.0x / 1.0x / 1.0x |
| compio | wake | h0 | 10/10 | 4.04 / 4.12 / 4.94 | 3.80 / 3.87 / 4.37 | 1.1x / 1.1x / 1.1x |
| compio | wake | h1 | 10/10 | 4.02 / 4.15 / 5.07 | 3.87 / 3.94 / 4.33 | 1.0x / 1.1x / 1.2x |
| compio | spawn | h0 | 10/10 | 0.21 / 0.21 / 4.03 | 0.21 / 0.21 / 0.25 | 1.0x / 1.0x / 16.4x |
| compio | spawn | h1 | 10/10 | 0.22 / 0.23 / 4.23 | 0.22 / 0.22 / 0.25 | 1.0x / 1.0x / 16.7x |
| compio | timer1ms | h0 | 10/10 | 24.1 / 59.0 / 198.0 | 23.8 / 62.7 / 198.2 | 1.0x / 0.9x / 1.0x |
| compio | timer1ms | h1 | 10/10 | 26.5 / 73.2 / 206.8 | 24.8 / 69.1 / 201.8 | 1.1x / 1.1x / 1.0x |
| compio | echo64 | h0 | 10/10 | 4.43 / 4.47 / 5.07 | 4.43 / 4.47 / 5.07 | 1.0x / 1.0x / 1.0x |
| compio | echo64 | h1 | 10/10 | 4.58 / 4.82 / 5.07 | 4.58 / 4.80 / 5.07 | 1.0x / 1.0x / 1.0x |
| compio (pinned pass) | wake | h0 | 10/10 | 3.74 / 3.83 / 4.18 | 3.58 / 3.64 / 4.01 | 1.0x / 1.1x / 1.0x |
| compio (pinned pass) | wake | h1 | 10/10 | 3.75 / 3.81 / 4.15 | 3.71 / 3.76 / 4.05 | 1.0x / 1.0x / 1.0x |
| compio (pinned pass) | spawn | h0 | 10/10 | 0.22 / 0.22 / 4.07 | 0.21 / 0.21 / 0.24 | 1.0x / 1.0x / 16.6x |
| compio (pinned pass) | spawn | h1 | 10/10 | 0.23 / 0.23 / 4.30 | 0.23 / 0.23 / 0.26 | 1.0x / 1.0x / 16.6x |
| compio (pinned pass) | timer1ms | h0 | 10/10 | 3.87 / 4.15 / 5.30 | 3.91 / 4.20 / 5.18 | 1.0x / 1.0x / 1.0x |
| compio (pinned pass) | timer1ms | h1 | 10/10 | 4.41 / 4.75 / 6.04 | 4.30 / 4.58 / 5.74 | 1.0x / 1.0x / 1.1x |
| compio (pinned pass) | echo64 | h0 | 10/10 | 4.53 / 4.58 / 5.06 | 4.50 / 4.56 / 5.06 | 1.0x / 1.0x / 1.0x |
| compio (pinned pass) | echo64 | h1 | 10/10 | 5.54 / 5.58 / 5.83 | 4.84 / 4.88 / 5.08 | 1.1x / 1.1x / 1.1x |

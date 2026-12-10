# Round-1 percentiles (AWS, 2 hosts x 5 reps = n=10 per cell)

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. Both hosts are pooled and runs
are treated as interchangeable, so the intervals ignore host-to-host differences and may be
too narrow if the hosts differ. CI shows n/a when a cell has fewer than 3 runs.

NOT RUN: smol-mimalloc failed (binary missing, 0 rows); tokio-mimalloc was not in the run
order. There are no numbers for either.

LOW-SAMPLE WARNING: every timer1ms run has fewer than 10,000 samples (about 1,300 to 2,900),
so its p99.9 rests on 1 to 3 tail samples and is not reliable. Do not quote timer1ms p99.9.
echo64 p99.9 rests on about 30 tail samples (30,000 requests per run): usable but wide.
Round 1 is index-only: no raw JSON is committed.

| runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] |
|---|---|---|---|---|---|---|
| smol | smol-base | echo64 | 10 | 34.4 [22.3, 299.7] | 4788.2 [4446.2, 5673.0] | 5390.3 [5177.3, 8386.6] |
| smol | smol-base | spawn | 10 | 6.0 [5.2, 6.8] | 8.3 [8.0, 8.6] | 27.7 [21.0, 29.8] |
| smol | smol-base | timer1ms | 10 | 36.1 [31.0, 49.3] | 212.0 [150.3, 280.6] | 277.4 [201.3, 364.2] |
| smol | smol-base | wake | 10 | 3.5 [2.9, 4.3] | 5.4 [5.0, 5.8] | 18.7 [16.7, 25.7] |
| smol | smol-threads2 | echo64 | 10 | 274.9 [43.9, 398.3] | 5040.1 [4681.7, 5210.1] | 5984.3 [5726.2, 6299.6] |
| smol | smol-threads2 | spawn | 10 | 7.7 [6.7, 8.0] | 9.4 [9.2, 9.6] | 15.7 [14.4, 17.6] |
| smol | smol-threads2 | timer1ms | 10 | 40.8 [32.0, 55.8] | 217.9 [148.9, 299.0] | 296.0 [203.6, 374.3] |
| smol | smol-threads2 | wake | 10 | 3.9 [3.0, 4.2] | 5.3 [4.6, 6.1] | 19.9 [9.4, 22.3] |
| tokio-knob | tokio-base | echo64 | 10 | 1122.3 [1088.5, 1150.5] | 2155.5 [1915.9, 5308.4] | 5094.4 [2002.9, 7045.1] |
| tokio-knob | tokio-base | spawn | 10 | 6.9 [6.8, 7.0] | 8.5 [8.1, 8.8] | 12.9 [12.6, 13.1] |
| tokio-knob | tokio-base | timer1ms | 10 | 1309.7 [1160.2, 1376.3] | 1621.5 [1372.7, 1718.3] | 1703.9 [1447.9, 1806.3] |
| tokio-knob | tokio-base | wake | 10 | 2.8 [2.4, 2.9] | 4.8 [3.7, 5.2] | 16.8 [9.7, 20.1] |
| tokio-knob | tokio-ct | echo64 | 10 | 1089.5 [1065.0, 1113.1] | 1990.1 [1960.4, 2020.4] | 2104.3 [2058.2, 2157.6] |
| tokio-knob | tokio-ct | spawn | 10 | 0.5 [0.5, 0.5] | 0.7 [0.6, 0.7] | 0.8 [0.7, 0.8] |
| tokio-knob | tokio-ct | timer1ms | 10 | 1109.5 [1088.5, 1131.5] | 1277.4 [1201.2, 1347.6] | 1339.9 [1243.1, 1424.4] |
| tokio-knob | tokio-ct | wake | 10 | 3.4 [2.8, 3.6] | 4.7 [4.1, 5.3] | 12.3 [7.7, 22.8] |
| tokio-knob | tokio-ei1 | echo64 | 10 | 1163.8 [1128.4, 1201.2] | 5138.4 [3986.4, 6025.2] | 6770.7 [6250.5, 7233.5] |
| tokio-knob | tokio-ei1 | spawn | 10 | 7.1 [7.0, 7.2] | 9.2 [8.9, 9.5] | 13.2 [13.0, 13.6] |
| tokio-knob | tokio-ei1 | timer1ms | 10 | 1185.8 [1098.8, 1283.1] | 1565.2 [1344.5, 1672.2] | 1682.4 [1396.7, 1764.4] |
| tokio-knob | tokio-ei1 | wake | 10 | 2.8 [2.3, 3.0] | 4.7 [4.4, 5.3] | 21.0 [13.9, 26.5] |
| tokio-knob | tokio-ei255 | echo64 | 10 | 1148.4 [1122.3, 1174.5] | 4462.6 [2000.9, 5742.6] | 6770.7 [6230.0, 7335.9] |
| tokio-knob | tokio-ei255 | spawn | 10 | 7.1 [6.9, 7.3] | 8.9 [8.3, 9.4] | 13.1 [12.8, 13.6] |
| tokio-knob | tokio-ei255 | timer1ms | 10 | 1319.9 [1124.4, 1407.0] | 1601.0 [1498.1, 1723.4] | 1698.3 [1565.2, 1825.8] |
| tokio-knob | tokio-ei255 | wake | 10 | 3.0 [2.3, 3.0] | 3.8 [3.5, 4.8] | 7.7 [7.1, 23.2] |
| tokio-knob | tokio-ei7 | echo64 | 10 | 1138.2 [1100.8, 1143.8] | 4862.0 [1966.6, 5787.6] | 6692.9 [4255.7, 7219.2] |
| tokio-knob | tokio-ei7 | spawn | 10 | 7.0 [7.0, 7.2] | 9.0 [8.6, 9.2] | 13.0 [12.7, 13.2] |
| tokio-knob | tokio-ei7 | timer1ms | 10 | 1149.4 [1117.2, 1365.5] | 1503.7 [1352.2, 1626.1] | 1585.7 [1417.2, 1748.5] |
| tokio-knob | tokio-ei7 | wake | 10 | 2.9 [2.9, 3.0] | 5.0 [3.9, 5.2] | 13.0 [7.8, 26.2] |
| tokio-knob | tokio-gqi1 | echo64 | 10 | 1163.8 [1123.8, 1200.1] | 4982.8 [3715.1, 6119.4] | 6993.9 [6316.0, 7405.6] |
| tokio-knob | tokio-gqi1 | spawn | 10 | 7.1 [7.0, 7.4] | 8.7 [8.3, 8.9] | 13.1 [12.8, 13.6] |
| tokio-knob | tokio-gqi1 | timer1ms | 10 | 1169.4 [1133.6, 1340.4] | 1524.2 [1431.6, 1647.6] | 1590.3 [1509.9, 1754.1] |
| tokio-knob | tokio-gqi1 | wake | 10 | 2.7 [2.5, 2.8] | 3.5 [3.5, 5.0] | 14.1 [6.7, 20.9] |
| tokio-knob | tokio-gqi127 | echo64 | 10 | 1117.7 [1104.9, 1168.4] | 4712.4 [2854.9, 5306.4] | 6985.7 [6158.3, 7741.4] |
| tokio-knob | tokio-gqi127 | spawn | 10 | 7.1 [6.9, 7.3] | 8.7 [8.1, 9.3] | 13.2 [12.7, 13.9] |
| tokio-knob | tokio-gqi127 | timer1ms | 10 | 1252.9 [1132.0, 1325.1] | 1518.6 [1372.2, 1683.5] | 1585.7 [1451.0, 1754.1] |
| tokio-knob | tokio-gqi127 | wake | 10 | 2.7 [2.6, 2.8] | 3.5 [3.3, 4.9] | 6.9 [6.1, 17.2] |
| tokio-knob | tokio-gqi7 | echo64 | 10 | 1164.3 [1145.9, 1179.6] | 5736.4 [4755.5, 6127.6] | 7104.5 [6410.2, 7897.1] |
| tokio-knob | tokio-gqi7 | spawn | 10 | 7.0 [6.9, 7.2] | 8.5 [8.1, 8.7] | 13.0 [12.8, 13.1] |
| tokio-knob | tokio-gqi7 | timer1ms | 10 | 1235.5 [1131.5, 1335.3] | 1522.7 [1432.1, 1573.4] | 1595.9 [1509.4, 1751.0] |
| tokio-knob | tokio-gqi7 | wake | 10 | 2.7 [2.3, 2.8] | 3.7 [3.4, 4.5] | 14.2 [7.1, 23.2] |
| tokio-knob | tokio-pinned | echo64 | 10 | 1147.9 [1090.6, 1178.1] | 3984.4 [1968.1, 5632.0] | 6473.7 [4190.7, 7327.7] |
| tokio-knob | tokio-pinned | spawn | 10 | 6.9 [6.8, 7.2] | 8.1 [7.9, 8.4] | 12.7 [12.4, 12.8] |
| tokio-knob | tokio-pinned | timer1ms | 10 | 1330.2 [1102.8, 1395.7] | 1611.3 [1396.2, 1724.9] | 1696.8 [1540.6, 1809.4] |
| tokio-knob | tokio-pinned | wake | 10 | 2.7 [2.4, 2.8] | 3.9 [3.6, 5.0] | 17.4 [7.7, 22.8] |
| tokio-knob | tokio-workers1 | echo64 | 10 | 1148.9 [1120.8, 1200.1] | 5097.5 [4657.2, 6221.8] | 6914.0 [6461.4, 7659.5] |
| tokio-knob | tokio-workers1 | spawn | 10 | 6.2 [5.6, 6.3] | 8.4 [8.3, 8.8] | 16.5 [15.2, 19.6] |
| tokio-knob | tokio-workers1 | timer1ms | 10 | 1335.3 [1298.9, 1395.7] | 1553.9 [1524.2, 1734.7] | 1642.5 [1622.0, 1850.4] |
| tokio-knob | tokio-workers1 | wake | 10 | 2.9 [2.5, 3.0] | 4.8 [3.5, 5.2] | 13.3 [6.5, 22.5] |

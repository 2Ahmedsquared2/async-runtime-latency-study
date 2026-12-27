# Throughput, host file h.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

Not checked, whether a run stands twice with other figures: 60 of the 60 records do not name their round (rep).

## echo64r

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 10 | 0 | 9,977 | 9,834 to 10,068 | 2,400 | 1,500 | 12,408 |
| tokio-aa | 10 | 0 | 9,974 | 9,915 to 10,135 | 2,400 | 1,500 | 12,405 |
| tokio-final | 10 | 0 | 22,992 | 22,018 to 23,815 | 2,400 | 1,500 | 28,596 |
| smol-base | 10 | 0 | 11,033 | 10,892 to 11,148 | 2,400 | 1,500 | 13,722 |
| smol-aa | 10 | 0 | 10,984 | 10,876 to 11,152 | 2,400 | 1,500 | 13,662 |
| null | 10 | 0 | 49,991 | 49,658 to 50,210 | 2,400 | 1,500 | 62,176 |

Dropped runs (generator lag over its limit): 0
Missing runs (10 expected a trial): smol-final 0

Twin floor, tokio-aa over tokio-base: ratio 1.000, interval 0.989 to 1.024
Twin floor, smol-aa over smol-base: ratio 0.996, interval 0.982 to 1.017
Floor used: 1.024
Null server: 49,991 ops/s, 2.17 times the fastest runtime (tokio-final, 22,992 ops/s); information only

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-base | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-base | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-base | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-base | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-base | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-base | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-base | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-base | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-base | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-aa | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-aa | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-aa | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-aa | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-aa | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-aa | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-aa | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-aa | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-aa | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-aa | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-final | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-final | c25 | 5,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 69,000 |
| tokio-final | c50 | 11,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 138,000 |
| tokio-final | c75 | 17,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 207,000 |
| tokio-final | c90 | 20,700 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 248,400 |
| tokio-final | burst | 11,500 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 138,000 |
| tokio-final | ladder1 | 5,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 69,000 |
| tokio-final | ladder2 | 11,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 138,000 |
| tokio-final | ladder3 | 17,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 207,000 |
| tokio-final | ladder4 | 20,700 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 248,400 |
| smol-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-base | c25 | 2,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 33,000 |
| smol-base | c50 | 5,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 66,000 |
| smol-base | c75 | 8,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 99,000 |
| smol-base | c90 | 9,900 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 118,800 |
| smol-base | burst | 5,500 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 66,000 |
| smol-base | ladder1 | 2,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 33,000 |
| smol-base | ladder2 | 5,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 66,000 |
| smol-base | ladder3 | 8,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 99,000 |
| smol-base | ladder4 | 9,900 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 118,800 |
| smol-aa | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-aa | c25 | 2,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 33,000 |
| smol-aa | c50 | 5,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 66,000 |
| smol-aa | c75 | 8,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 99,000 |
| smol-aa | c90 | 9,900 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 118,800 |
| smol-aa | burst | 5,500 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 66,000 |
| smol-aa | ladder1 | 2,750 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 33,000 |
| smol-aa | ladder2 | 5,500 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 66,000 |
| smol-aa | ladder3 | 8,250 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 99,000 |
| smol-aa | ladder4 | 9,900 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 118,800 |
| null | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| null | c25 | 12,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 150,000 |
| null | c50 | 25,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 300,000 |
| null | c75 | 37,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 450,000 |
| null | c90 | 45,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 540,000 |
| null | burst | 25,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 300,000 |
| null | ladder1 | 12,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 150,000 |
| null | ladder2 | 25,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 300,000 |
| null | ladder3 | 37,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 450,000 |
| null | ladder4 | 45,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 540,000 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-aa: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-final: 11,500 ops/s (server CPU 80 ms, generator CPU 50 ms, 138,000 ops per server CPU s)
- smol-base: 5,500 ops/s (server CPU 80 ms, generator CPU 50 ms, 66,000 ops per server CPU s)
- smol-aa: 5,500 ops/s (server CPU 80 ms, generator CPU 50 ms, 66,000 ops per server CPU s)
- null: 25,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 300,000 ops per server CPU s)

Pairs, Holm over 2 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 2.30x | 2.206 to 2.397 | 2.2e-05 | 80 / 80 | 50 / 50 | 248,400 / 108,000 | tokio-final ahead |
| tokio-base over smol-base | 0.90x | 0.887 to 0.918 | 2.2e-05 | 80 / 80 | 50 / 50 | 108,000 / 118,800 | smol-base ahead |


# Throughput, host file h0.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

## echo64r

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| tokio-twin | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| tokio-nagle | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-base | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-twin | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-final | 20 | 0 | 240,000 | 239,400 to 240,600 | 2,400 | 1,500 | 12,256 |
| smol-nagle | 20 | 0 | 240,000 | 239,400 to 240,600 | 2,400 | 1,500 | 12,256 |
| smol-pin | 20 | 0 | 100,050 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| glommio-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-nagle | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, smol-twin over smol-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, glommio-twin over glommio-base: ratio 1.000, interval 0.997 to 1.004
Floor used: 1.004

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
| tokio-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| tokio-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-base | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-base | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-base | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-base | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-base | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-base | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-base | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-base | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-base | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-final | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-final | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-final | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-final | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-final | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-final | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-final | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-final | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-final | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-final | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-final | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-pin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-pin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-pin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-pin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-pin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-pin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-pin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-pin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-pin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-pin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-pin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-base | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-base | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-base | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-base | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-base | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-base | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-base | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-base | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-base | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-final: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-pin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 2,500 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | ladder2 | 20 | 5,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | ladder3 | 20 | 7,500 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | ladder4 | 20 | 9,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | c90 | 20 | 9,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | burst | 20 | 5,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-base | burst-common | 20 | 500,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | ladder1 | 20 | 2,500 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | ladder2 | 20 | 5,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | ladder3 | 20 | 7,500 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | ladder4 | 20 | 9,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | c90 | 20 | 9,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | burst | 20 | 5,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-twin | burst-common | 20 | 500,000 | 2.000 | 1.995 to 2.005 | 2.500 |
| tokio-nagle | ladder1 | 20 | 2,500 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | ladder2 | 20 | 5,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | ladder3 | 20 | 7,500 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | ladder4 | 20 | 9,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | c90 | 20 | 9,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | burst | 20 | 5,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | burst-common | 20 | 500,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-base | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | burst | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | burst | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-twin | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-final | ladder1 | 20 | 2,500 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder2 | 20 | 5,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder3 | 20 | 7,500 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder4 | 20 | 9,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | c90 | 20 | 9,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | burst | 20 | 5,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-final | burst-common | 20 | 500,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder1 | 20 | 2,500 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder2 | 20 | 5,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder3 | 20 | 7,500 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder4 | 20 | 9,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | c90 | 20 | 9,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | burst | 20 | 5,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-nagle | burst-common | 20 | 500,000 | 1.400 | 1.397 to 1.403 | 2.500 |
| smol-pin | ladder1 | 20 | 2,500 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | ladder2 | 20 | 5,000 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | ladder3 | 20 | 7,500 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | ladder4 | 20 | 9,000 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | c90 | 20 | 9,000 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | burst | 20 | 5,000 | 2.001 | 1.996 to 2.005 | 2.500 |
| smol-pin | burst-common | 20 | 500,000 | 2.001 | 1.996 to 2.005 | 2.500 |
| glommio-base | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-base | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-twin | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| glommio-nagle | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.40x | 2.392 to 2.407 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| tokio-nagle over tokio-base | 1.00x | 0.997 to 1.003 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell; TCP_NODELAY is off in tokio-nagle only, see its latency curve |
| glommio-nagle over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell; TCP_NODELAY is off in glommio-nagle only, see its latency curve |
| smol-pin over smol-base | 1.00x | 0.997 to 1.004 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |
| smol-final over smol-base | 2.40x | 2.392 to 2.407 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| smol-final over smol-nagle | 1.00x | 0.997 to 1.004 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |
| smol-final over smol-pin | 2.40x | 2.392 to 2.407 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 50.0 us, smol-pin 50.0 us: not higher |
| smol-nagle over tokio-nagle | 2.40x | 2.393 to 2.408 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; p99 at burst-common 50.0 us, tokio-nagle 50.0 us: not higher |
| smol-nagle over glommio-nagle | 2.40x | 2.393 to 2.408 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; p99 at burst-common 50.0 us, glommio-nagle 50.0 us: not higher |
| tokio-nagle over glommio-nagle | 1.00x | 0.997 to 1.004 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |

# Throughput, host file h1.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

## echo64r

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-nagle | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-final | 20 | 0 | 239,880 | 239,400 to 240,480 | 2,400 | 1,500 | 12,256 |
| smol-nagle | 20 | 0 | 239,880 | 239,400 to 240,480 | 2,400 | 1,500 | 12,256 |
| smol-pin | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-base | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-twin | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-nagle | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.000, interval 0.997 to 1.003
Twin floor, smol-twin over smol-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, glommio-twin over glommio-base: ratio 1.000, interval 0.997 to 1.003
Floor used: 1.004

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
| tokio-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| tokio-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| tokio-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| tokio-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| tokio-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| tokio-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| tokio-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-base | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-base | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-base | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-base | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-base | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-base | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-base | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-base | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-base | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-final | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-final | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-final | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-final | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-final | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-final | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-final | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-final | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-final | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-final | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-final | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| smol-pin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| smol-pin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-pin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-pin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-pin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-pin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| smol-pin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| smol-pin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| smol-pin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| smol-pin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| smol-pin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-base | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-base | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-base | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-base | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-base | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-base | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-base | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-base | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-base | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-base | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-base | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-twin | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-twin | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-twin | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-twin | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-twin | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-twin | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-twin | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-twin | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-twin | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-twin | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-twin | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | idle | 1,000 | 0 | 6.7 | 10.0 | 20.0 | - | 80 | 50 | 12,000 |
| glommio-nagle | c25 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-nagle | c50 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | c75 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-nagle | c90 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | burst | 5,000 | 0 | 30.0 | 45.0 | 90.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | ladder1 | 2,500 | 0 | 13.3 | 20.0 | 40.0 | - | 80 | 50 | 30,000 |
| glommio-nagle | ladder2 | 5,000 | 0 | 23.3 | 35.0 | 70.0 | - | 80 | 50 | 60,000 |
| glommio-nagle | ladder3 | 7,500 | 0 | 40.0 | 60.0 | 120.0 | - | 80 | 50 | 90,000 |
| glommio-nagle | ladder4 | 9,000 | 0 | 133.3 | 200.0 | 400.0 | - | 80 | 50 | 108,000 |
| glommio-nagle | burst-common | 500,000 | 0 | 133.3 | 200.0 | 50.0 | - | 80 | 50 | 108,000 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- tokio-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-final: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- smol-pin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-base: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-twin: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)
- glommio-nagle: 5,000 ops/s (server CPU 80 ms, generator CPU 50 ms, 60,000 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-base | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-twin | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| tokio-nagle | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | burst | 20 | 5,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| tokio-nagle | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.005 | 2.500 |
| smol-base | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-base | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | ladder1 | 20 | 2,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | ladder2 | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | ladder3 | 20 | 7,500 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | ladder4 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | c90 | 20 | 9,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | burst | 20 | 5,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-twin | burst-common | 20 | 500,000 | 1.999 | 1.995 to 2.004 | 2.500 |
| smol-final | ladder1 | 20 | 2,500 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder2 | 20 | 5,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder3 | 20 | 7,500 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | ladder4 | 20 | 9,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | c90 | 20 | 9,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | burst | 20 | 5,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-final | burst-common | 20 | 500,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder1 | 20 | 2,500 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder2 | 20 | 5,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder3 | 20 | 7,500 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | ladder4 | 20 | 9,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | c90 | 20 | 9,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | burst | 20 | 5,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-nagle | burst-common | 20 | 500,000 | 1.399 | 1.397 to 1.403 | 2.500 |
| smol-pin | ladder1 | 20 | 2,500 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | ladder2 | 20 | 5,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | ladder3 | 20 | 7,500 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | ladder4 | 20 | 9,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | c90 | 20 | 9,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | burst | 20 | 5,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| smol-pin | burst-common | 20 | 500,000 | 2.000 | 1.995 to 2.004 | 2.500 |
| glommio-base | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | burst | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-base | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | burst | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-twin | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | ladder1 | 20 | 2,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | ladder2 | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | ladder3 | 20 | 7,500 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | ladder4 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | c90 | 20 | 9,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | burst | 20 | 5,000 | 2.000 | 1.996 to 2.004 | 2.500 |
| glommio-nagle | burst-common | 20 | 500,000 | 2.000 | 1.996 to 2.004 | 2.500 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.40x | 2.392 to 2.408 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| tokio-nagle over tokio-base | 1.00x | 0.997 to 1.004 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell; TCP_NODELAY is off in tokio-nagle only, see its latency curve |
| glommio-nagle over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell; TCP_NODELAY is off in glommio-nagle only, see its latency curve |
| smol-pin over smol-base | 1.00x | 0.997 to 1.004 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |
| smol-final over smol-base | 2.40x | 2.392 to 2.408 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| smol-final over smol-nagle | 1.00x | 0.997 to 1.003 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |
| smol-final over smol-pin | 2.40x | 2.392 to 2.408 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 50.0 us, smol-pin 50.0 us: not higher |
| smol-nagle over tokio-nagle | 2.40x | 2.392 to 2.407 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; p99 at burst-common 50.0 us, tokio-nagle 50.0 us: not higher |
| smol-nagle over glommio-nagle | 2.40x | 2.392 to 2.406 | 0.0005 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | smol-nagle ahead; p99 at burst-common 50.0 us, glommio-nagle 50.0 us: not higher |
| tokio-nagle over glommio-nagle | 1.00x | 0.997 to 1.003 | 1 | 80 / 80 | 50 / 50 | 108,000 / 108,000 | could not tell |

# Both hosts

## echo64r

CPU figures at c90: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.400 (2.392 to 2.407) | 2.400 (2.392 to 2.408) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | smol-nagle: win, 2.40x ("2x"); TCP_NODELAY is off in smol-nagle only, see its latency curve; host 0: p99 at burst-common 50.0 us, smol-base 50.0 us: not higher; host 1: p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| tokio-nagle over tokio-base | 1.000 (0.997 to 1.003) | 1.001 (0.997 to 1.004) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | could not tell; TCP_NODELAY is off in tokio-nagle only, see its latency curve |
| glommio-nagle over glommio-base | 1.000 (0.997 to 1.003) | 1.000 (0.997 to 1.003) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | could not tell; TCP_NODELAY is off in glommio-nagle only, see its latency curve |
| smol-pin over smol-base | 1.001 (0.997 to 1.004) | 1.001 (0.997 to 1.004) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | could not tell |
| smol-final over smol-base | 2.400 (2.392 to 2.407) | 2.400 (2.392 to 2.408) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | smol-final: win, 2.40x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 50.0 us, smol-base 50.0 us: not higher; host 1: p99 at burst-common 50.0 us, smol-base 50.0 us: not higher |
| smol-final over smol-nagle | 1.000 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | could not tell |
| smol-final over smol-pin | 2.399 (2.392 to 2.407) | 2.399 (2.392 to 2.408) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | smol-final: win, 2.40x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 50.0 us, smol-pin 50.0 us: not higher; host 1: p99 at burst-common 50.0 us, smol-pin 50.0 us: not higher |
| smol-nagle over tokio-nagle | 2.400 (2.393 to 2.408) | 2.399 (2.392 to 2.407) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | smol-nagle: win, 2.40x ("2x"); host 0: p99 at burst-common 50.0 us, tokio-nagle 50.0 us: not higher; host 1: p99 at burst-common 50.0 us, tokio-nagle 50.0 us: not higher |
| smol-nagle over glommio-nagle | 2.401 (2.393 to 2.408) | 2.399 (2.392 to 2.406) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | smol-nagle: win, 2.40x ("2x"); host 0: p99 at burst-common 50.0 us, glommio-nagle 50.0 us: not higher; host 1: p99 at burst-common 50.0 us, glommio-nagle 50.0 us: not higher |
| tokio-nagle over glommio-nagle | 1.001 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 80 / 80; 80 / 80 | 50 / 50; 50 / 50 | 108,000 / 108,000; 108,000 / 108,000 | could not tell |

Are echoes merged? Data segments per echo at the ladder rates, with TCP_NODELAY off / its base.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | ladder1 | 1.400 (1.397 to 1.403) / 2.000 (1.996 to 2.005) | 1.399 (1.397 to 1.403) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown: fewer segments on both hosts |
| smol-nagle over smol-base | ladder2 | 1.400 (1.397 to 1.403) / 2.000 (1.996 to 2.005) | 1.399 (1.397 to 1.403) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown: fewer segments on both hosts |
| smol-nagle over smol-base | ladder3 | 1.400 (1.397 to 1.403) / 2.000 (1.996 to 2.005) | 1.399 (1.397 to 1.403) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown: fewer segments on both hosts |
| smol-nagle over smol-base | ladder4 | 1.400 (1.397 to 1.403) / 2.000 (1.996 to 2.005) | 1.399 (1.397 to 1.403) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown: fewer segments on both hosts |
| tokio-nagle over tokio-base | ladder1 | 2.000 (1.995 to 2.004) / 2.000 (1.995 to 2.005) | 2.000 (1.996 to 2.005) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder2 | 2.000 (1.995 to 2.004) / 2.000 (1.995 to 2.005) | 2.000 (1.996 to 2.005) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder3 | 2.000 (1.995 to 2.004) / 2.000 (1.995 to 2.005) | 2.000 (1.996 to 2.005) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder4 | 2.000 (1.995 to 2.004) / 2.000 (1.995 to 2.005) | 2.000 (1.996 to 2.005) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder1 | 1.999 (1.995 to 2.004) / 1.999 (1.995 to 2.004) | 2.000 (1.996 to 2.004) / 2.000 (1.996 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder2 | 1.999 (1.995 to 2.004) / 1.999 (1.995 to 2.004) | 2.000 (1.996 to 2.004) / 2.000 (1.996 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder3 | 1.999 (1.995 to 2.004) / 1.999 (1.995 to 2.004) | 2.000 (1.996 to 2.004) / 2.000 (1.996 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder4 | 1.999 (1.995 to 2.004) / 1.999 (1.995 to 2.004) | 2.000 (1.996 to 2.004) / 2.000 (1.996 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |

Are echoes merged in bursts? A second reading (A21), at the burst that is the same for every trial. It does not replace the one above and says nothing about steady load.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | burst-common | 1.400 (1.397 to 1.403) / 2.000 (1.996 to 2.005) | 1.399 (1.397 to 1.403) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |
| tokio-nagle over tokio-base | burst-common | 2.000 (1.995 to 2.004) / 2.000 (1.995 to 2.005) | 2.000 (1.996 to 2.005) / 1.999 (1.995 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown in bursts |
| glommio-nagle over glommio-base | burst-common | 1.999 (1.995 to 2.004) / 1.999 (1.995 to 2.004) | 2.000 (1.996 to 2.004) / 2.000 (1.996 to 2.004) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown in bursts |


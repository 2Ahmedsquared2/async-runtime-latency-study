# Throughput, host file h0.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

Not recorded by the binary, so not checked against the trials file: smol-threads4 (SMOL_THREADS=4)

## echo64r

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| tokio-twin | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| tokio-ct | 20 | 0 | 130,065 | 129,740 to 130,325 | 2,400 | 1,500 | 12,256 |
| tokio-ei255 | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-gqi127 | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-workers4 | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-base | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-twin | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| smol-threads4 | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-base | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-twin | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-defer | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-entries4096 | 20 | 0 | 100,050 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| monoio-legacy | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-sqpoll | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-preempt1ms | 20 | 0 | 100,050 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| glommio-spin10 | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| glommio-spin32 | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| compio-base | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| compio-twin | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| compio-ei1 | 20 | 0 | 50,000 | 49,875 to 50,125 | 2,400 | 1,500 | 12,256 |
| compio-ei153 | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| compio-ei512 | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |

Dropped runs (generator lag over its limit): 0

Twin floor, tokio-twin over tokio-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, smol-twin over smol-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, monoio-twin over monoio-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, glommio-twin over glommio-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, compio-twin over compio-base: ratio 1.000, interval 0.997 to 1.003
Floor used: 1.004

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.30x | 1.296 to 1.305 | 0.00075 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | tokio-ct ahead |
| tokio-workers4 over tokio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| tokio-ei255 over tokio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| smol-threads4 over smol-base | 1.00x | 0.996 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-legacy over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-sqpoll over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-defer over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-entries4096 over monoio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-preempt1ms over glommio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-spin32 over glommio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| compio-ei1 over compio-base | 0.50x | 0.499 to 0.502 | 0.00075 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | compio-base ahead |
| compio-ei512 over compio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| compio-ei153 over compio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |

# Throughput, host file h1.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

Not recorded by the binary, so not checked against the trials file: smol-threads4 (SMOL_THREADS=4)

## echo64r

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-ct | 20 | 0 | 130,000 | 129,675 to 130,260 | 2,400 | 1,500 | 12,256 |
| tokio-ei255 | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| tokio-gqi127 | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| tokio-workers4 | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-base | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-twin | 20 | 0 | 99,950 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| smol-threads4 | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-base | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| monoio-twin | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| monoio-defer | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-entries4096 | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| monoio-legacy | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| monoio-sqpoll | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-base | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-twin | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-preempt1ms | 20 | 0 | 100,000 | 99,750 to 100,250 | 2,400 | 1,500 | 12,256 |
| glommio-spin10 | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| glommio-spin32 | 20 | 0 | 100,000 | 99,750 to 100,200 | 2,400 | 1,500 | 12,256 |
| compio-base | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| compio-twin | 20 | 0 | 100,000 | 99,800 to 100,250 | 2,400 | 1,500 | 12,256 |
| compio-ei1 | 20 | 0 | 49,975 | 49,875 to 50,100 | 2,400 | 1,500 | 12,256 |
| compio-ei153 | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |
| compio-ei512 | 20 | 0 | 100,000 | 99,800 to 100,200 | 2,400 | 1,500 | 12,256 |

Dropped runs (generator lag over its limit): 0

Twin floor, tokio-twin over tokio-base: ratio 1.000, interval 0.997 to 1.003
Twin floor, smol-twin over smol-base: ratio 1.000, interval 0.997 to 1.004
Twin floor, monoio-twin over monoio-base: ratio 1.000, interval 0.997 to 1.003
Twin floor, glommio-twin over glommio-base: ratio 1.000, interval 0.997 to 1.003
Twin floor, compio-twin over compio-base: ratio 1.000, interval 0.997 to 1.003
Floor used: 1.004

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.30x | 1.296 to 1.305 | 0.00075 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | tokio-ct ahead |
| tokio-workers4 over tokio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| tokio-ei255 over tokio-base | 1.00x | 0.998 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| smol-threads4 over smol-base | 1.00x | 0.997 to 1.004 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-legacy over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-sqpoll over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-defer over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| monoio-entries4096 over monoio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-preempt1ms over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| glommio-spin32 over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| compio-ei1 over compio-base | 0.50x | 0.498 to 0.501 | 0.00075 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | compio-base ahead |
| compio-ei512 over compio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |
| compio-ei153 over compio-base | 1.00x | 0.997 to 1.003 | 1 | 2,400 / 2,400 | 1,500 / 1,500 | 12,256 / 12,256 | could not tell |

# Both hosts

## echo64r

CPU figures at the highest step passed: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.301 (1.296 to 1.305) | 1.301 (1.296 to 1.305) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | tokio-ct: win, 1.30x |
| tokio-workers4 over tokio-base | 1.000 (0.997 to 1.004) | 1.001 (0.997 to 1.004) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| tokio-ei255 over tokio-base | 1.000 (0.997 to 1.003) | 1.001 (0.998 to 1.004) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| tokio-gqi127 over tokio-base | 1.000 (0.997 to 1.003) | 1.001 (0.997 to 1.004) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| smol-threads4 over smol-base | 1.000 (0.996 to 1.003) | 1.001 (0.997 to 1.004) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| monoio-legacy over monoio-base | 0.999 (0.997 to 1.003) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| monoio-sqpoll over monoio-base | 0.999 (0.997 to 1.003) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| monoio-defer over monoio-base | 0.999 (0.997 to 1.003) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| monoio-entries4096 over monoio-base | 1.000 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| glommio-preempt1ms over glommio-base | 1.001 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| glommio-spin10 over glommio-base | 1.001 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| glommio-spin32 over glommio-base | 1.001 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| compio-ei1 over compio-base | 0.500 (0.499 to 0.502) | 0.500 (0.498 to 0.501) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | compio-base: win, 2.00x |
| compio-ei512 over compio-base | 0.999 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |
| compio-ei153 over compio-base | 0.999 (0.997 to 1.004) | 1.000 (0.997 to 1.003) | 2,400 / 2,400; 2,400 / 2,400 | 1,500 / 1,500; 1,500 / 1,500 | 12,256 / 12,256; 12,256 / 12,256 | could not tell |


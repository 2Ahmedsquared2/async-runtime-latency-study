# Throughput, host file art2-rtput-1798086019-73881/host-0/host-0.jsonl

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
| tokio-base | 20 | 0 | 310,778 | 310,483 to 311,487 | 3,501 | 14,060 | 310,819 |
| tokio-twin | 20 | 0 | 311,512 | 310,655 to 312,571 | 3,502 | 14,000 | 311,423 |
| tokio-ct | 20 | 0 | 313,296 | 312,784 to 314,096 | 3,502 | 14,015 | 313,117 |
| tokio-ei255 | 20 | 0 | 313,771 | 313,243 to 315,303 | 3,501 | 13,913 | 313,665 |
| tokio-gqi127 | 20 | 0 | 311,312 | 310,649 to 311,613 | 3,502 | 14,016 | 311,045 |
| tokio-workers4 | 20 | 0 | 211,639 | 210,658 to 212,693 | 3,501 | 14,985 | 211,659 |
| smol-base | 20 | 0 | 288,604 | 288,078 to 291,081 | 3,501 | 14,010 | 288,935 |
| smol-twin | 20 | 0 | 288,354 | 287,119 to 291,088 | 3,501 | 14,068 | 288,264 |
| smol-threads4 | 20 | 0 | 180,096 | 171,145 to 189,034 | 3,501 | 15,110 | 180,044 |
| monoio-base | 20 | 0 | 283,466 | 280,447 to 284,229 | 3,501 | 16,339 | 283,668 |
| monoio-twin | 20 | 0 | 282,814 | 281,297 to 285,325 | 3,501 | 16,347 | 282,693 |
| monoio-defer | 20 | 0 | 282,153 | 281,445 to 284,284 | 3,501 | 16,277 | 282,032 |
| monoio-entries4096 | 20 | 0 | 281,263 | 279,689 to 282,519 | 3,501 | 16,356 | 281,183 |
| monoio-legacy | 20 | 0 | 305,595 | 304,771 to 305,929 | 3,502 | 13,956 | 305,472 |
| monoio-sqpoll | 20 | 0 | 14,047 | 12,238 to 15,030 | 3,521 | 10,940 | 13,966 |
| glommio-base | 20 | 0 | 318,422 | 317,584 to 318,737 | 3,502 | 13,512 | 318,286 |
| glommio-twin | 20 | 0 | 318,417 | 318,205 to 318,970 | 3,502 | 13,494 | 318,472 |
| glommio-preempt1ms | 20 | 0 | 316,537 | 315,936 to 317,021 | 3,502 | 13,483 | 316,356 |
| glommio-spin10 | 20 | 0 | 318,681 | 317,742 to 319,272 | 3,502 | 13,496 | 318,545 |
| glommio-spin32 | 20 | 0 | 318,331 | 317,769 to 319,180 | 3,502 | 13,490 | 318,314 |
| compio-base | 20 | 0 | 267,424 | 265,652 to 269,538 | 3,501 | 16,156 | 267,347 |
| compio-twin | 20 | 0 | 267,141 | 265,767 to 269,537 | 3,501 | 16,220 | 267,065 |
| compio-ei1 | 20 | 0 | 231,681 | 229,237 to 233,426 | 3,501 | 15,532 | 231,614 |
| compio-ei153 | 20 | 0 | 270,255 | 268,921 to 270,932 | 3,501 | 16,229 | 270,330 |
| compio-ei512 | 20 | 0 | 271,603 | 270,535 to 273,606 | 3,501 | 16,172 | 271,525 |

Dropped runs (generator lag over its limit): 0

Twin floor, tokio-twin over tokio-base: ratio 1.002, interval 0.999 to 1.006
Twin floor, smol-twin over smol-base: ratio 0.999, interval 0.990 to 1.010
Twin floor, monoio-twin over monoio-base: ratio 0.998, interval 0.992 to 1.013
Twin floor, glommio-twin over glommio-base: ratio 1.000, interval 0.999 to 1.003
Twin floor, compio-twin over compio-base: ratio 0.999, interval 0.989 to 1.010
Floor used: 1.013

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.01x | 1.005 to 1.011 | 0.00075 | 3,502 / 3,501 | 14,015 / 14,060 | 313,117 / 310,819 | could not tell |
| tokio-workers4 over tokio-base | 0.68x | 0.677 to 0.684 | 0.00075 | 3,501 / 3,501 | 14,985 / 14,060 | 211,659 / 310,819 | tokio-base ahead |
| tokio-ei255 over tokio-base | 1.01x | 1.007 to 1.015 | 0.00075 | 3,501 / 3,501 | 13,913 / 14,060 | 313,665 / 310,819 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.998 to 1.003 | 1 | 3,502 / 3,501 | 14,016 / 14,060 | 311,045 / 310,819 | could not tell |
| smol-threads4 over smol-base | 0.62x | 0.592 to 0.655 | 0.00075 | 3,501 / 3,501 | 15,110 / 14,010 | 180,044 / 288,935 | smol-base ahead |
| monoio-legacy over monoio-base | 1.08x | 1.073 to 1.090 | 0.00075 | 3,502 / 3,501 | 13,956 / 16,339 | 305,472 / 283,668 | monoio-legacy ahead |
| monoio-sqpoll over monoio-base | 0.05x | 0.043 to 0.053 | 0.00075 | 3,521 / 3,501 | 10,940 / 16,339 | 13,966 / 283,668 | monoio-base ahead |
| monoio-defer over monoio-base | 1.00x | 0.991 to 1.010 | 1 | 3,501 / 3,501 | 16,277 / 16,339 | 282,032 / 283,668 | could not tell |
| monoio-entries4096 over monoio-base | 0.99x | 0.985 to 1.005 | 1 | 3,501 / 3,501 | 16,356 / 16,339 | 281,183 / 283,668 | could not tell |
| glommio-preempt1ms over glommio-base | 0.99x | 0.992 to 0.998 | 0.0056 | 3,502 / 3,502 | 13,483 / 13,512 | 316,356 / 318,286 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.998 to 1.004 | 0.74 | 3,502 / 3,502 | 13,496 / 13,512 | 318,545 / 318,286 | could not tell |
| glommio-spin32 over glommio-base | 1.00x | 0.998 to 1.003 | 1 | 3,502 / 3,502 | 13,490 / 13,512 | 318,314 / 318,286 | could not tell |
| compio-ei1 over compio-base | 0.87x | 0.855 to 0.875 | 0.00075 | 3,501 / 3,501 | 15,532 / 16,156 | 231,614 / 267,347 | compio-base ahead |
| compio-ei512 over compio-base | 1.02x | 1.005 to 1.026 | 0.035 | 3,501 / 3,501 | 16,172 / 16,156 | 271,525 / 267,347 | could not tell |
| compio-ei153 over compio-base | 1.01x | 1.001 to 1.019 | 0.45 | 3,501 / 3,501 | 16,229 / 16,156 | 270,330 / 267,347 | could not tell |

# Throughput, host file art2-rtput-1798086019-73881/host-1/host-1.jsonl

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
| tokio-base | 20 | 0 | 305,894 | 305,368 to 306,336 | 3,502 | 13,973 | 305,719 |
| tokio-twin | 20 | 0 | 306,452 | 305,821 to 306,804 | 3,502 | 13,958 | 306,450 |
| tokio-ct | 20 | 0 | 308,335 | 307,528 to 308,976 | 3,502 | 13,963 | 308,158 |
| tokio-ei255 | 20 | 0 | 309,157 | 308,325 to 309,683 | 3,502 | 13,857 | 308,980 |
| tokio-gqi127 | 20 | 0 | 306,043 | 305,268 to 306,459 | 3,502 | 13,982 | 306,065 |
| tokio-workers4 | 20 | 0 | 206,183 | 205,931 to 207,186 | 3,502 | 14,615 | 206,174 |
| smol-base | 20 | 0 | 283,786 | 281,134 to 288,224 | 3,502 | 13,943 | 283,624 |
| smol-twin | 20 | 0 | 280,833 | 279,925 to 283,201 | 3,502 | 13,896 | 280,673 |
| smol-threads4 | 20 | 0 | 157,802 | 150,678 to 176,663 | 3,501 | 14,443 | 157,756 |
| monoio-base | 20 | 0 | 280,571 | 279,108 to 282,281 | 3,502 | 16,398 | 280,535 |
| monoio-twin | 20 | 0 | 281,455 | 279,779 to 283,791 | 3,502 | 16,372 | 281,816 |
| monoio-defer | 20 | 0 | 281,334 | 277,231 to 282,991 | 3,502 | 16,324 | 281,177 |
| monoio-entries4096 | 20 | 0 | 281,753 | 280,355 to 282,977 | 3,502 | 16,344 | 281,767 |
| monoio-legacy | 20 | 0 | 299,931 | 298,990 to 300,540 | 3,502 | 13,942 | 299,760 |
| monoio-sqpoll | 20 | 0 | 12,175 | 11,858 to 13,838 | 3,521 | 10,886 | 12,103 |
| glommio-base | 20 | 0 | 309,177 | 308,728 to 310,017 | 3,502 | 13,512 | 309,001 |
| glommio-twin | 20 | 0 | 309,019 | 308,291 to 310,258 | 3,502 | 13,516 | 308,842 |
| glommio-preempt1ms | 20 | 0 | 307,474 | 306,558 to 307,753 | 3,502 | 13,496 | 307,298 |
| glommio-spin10 | 20 | 0 | 309,480 | 308,941 to 310,323 | 3,502 | 13,511 | 309,304 |
| glommio-spin32 | 20 | 0 | 309,333 | 309,053 to 310,344 | 3,502 | 13,516 | 309,157 |
| compio-base | 20 | 0 | 265,307 | 264,553 to 266,910 | 3,501 | 16,194 | 265,477 |
| compio-twin | 20 | 0 | 264,107 | 261,179 to 265,634 | 3,501 | 16,146 | 264,280 |
| compio-ei1 | 20 | 0 | 224,043 | 222,022 to 226,502 | 3,502 | 15,420 | 223,940 |
| compio-ei153 | 20 | 0 | 267,973 | 265,997 to 269,365 | 3,502 | 16,006 | 267,819 |
| compio-ei512 | 20 | 0 | 268,830 | 266,728 to 271,130 | 3,502 | 16,224 | 268,676 |

Dropped runs (generator lag over its limit): 0

Twin floor, tokio-twin over tokio-base: ratio 1.002, interval 0.999 to 1.004
Twin floor, smol-twin over smol-base: ratio 0.990, interval 0.973 to 1.003
Twin floor, monoio-twin over monoio-base: ratio 1.003, interval 0.994 to 1.014
Twin floor, glommio-twin over glommio-base: ratio 0.999, interval 0.995 to 1.004
Twin floor, compio-twin over compio-base: ratio 0.995, interval 0.983 to 1.002
Floor used: 1.028

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.01x | 1.005 to 1.011 | 0.00075 | 3,502 / 3,502 | 13,963 / 13,973 | 308,158 / 305,719 | could not tell |
| tokio-workers4 over tokio-base | 0.67x | 0.673 to 0.678 | 0.00075 | 3,502 / 3,502 | 14,615 / 13,973 | 206,174 / 305,719 | tokio-base ahead |
| tokio-ei255 over tokio-base | 1.01x | 1.007 to 1.014 | 0.00075 | 3,502 / 3,502 | 13,857 / 13,973 | 308,980 / 305,719 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.997 to 1.003 | 1 | 3,502 / 3,502 | 13,982 / 13,973 | 306,065 / 305,719 | could not tell |
| smol-threads4 over smol-base | 0.56x | 0.529 to 0.624 | 0.00075 | 3,501 / 3,502 | 14,443 / 13,943 | 157,756 / 283,624 | smol-base ahead |
| monoio-legacy over monoio-base | 1.07x | 1.061 to 1.075 | 0.00075 | 3,502 / 3,502 | 13,942 / 16,398 | 299,760 / 280,535 | monoio-legacy ahead |
| monoio-sqpoll over monoio-base | 0.04x | 0.042 to 0.049 | 0.00075 | 3,521 / 3,502 | 10,886 / 16,398 | 12,103 / 280,535 | monoio-base ahead |
| monoio-defer over monoio-base | 1.00x | 0.988 to 1.011 | 1 | 3,502 / 3,502 | 16,324 / 16,398 | 281,177 / 280,535 | could not tell |
| monoio-entries4096 over monoio-base | 1.00x | 0.996 to 1.012 | 1 | 3,502 / 3,502 | 16,344 / 16,398 | 281,767 / 280,535 | could not tell |
| glommio-preempt1ms over glommio-base | 0.99x | 0.990 to 0.996 | 0.0024 | 3,502 / 3,502 | 13,496 / 13,512 | 307,298 / 309,001 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.997 to 1.004 | 1 | 3,502 / 3,502 | 13,511 / 13,512 | 309,304 / 309,001 | could not tell |
| glommio-spin32 over glommio-base | 1.00x | 0.997 to 1.004 | 1 | 3,502 / 3,502 | 13,516 / 13,512 | 309,157 / 309,001 | could not tell |
| compio-ei1 over compio-base | 0.84x | 0.836 to 0.854 | 0.00075 | 3,502 / 3,501 | 15,420 / 16,194 | 223,940 / 265,477 | compio-base ahead |
| compio-ei512 over compio-base | 1.01x | 1.004 to 1.023 | 0.062 | 3,502 / 3,501 | 16,224 / 16,194 | 268,676 / 265,477 | could not tell |
| compio-ei153 over compio-base | 1.01x | 1.000 to 1.017 | 0.49 | 3,502 / 3,501 | 16,006 / 16,194 | 267,819 / 265,477 | could not tell |

# Both hosts

## echo64r

CPU figures at the highest step passed: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 1.008 (1.005 to 1.011) | 1.008 (1.005 to 1.011) | 3,502 / 3,501; 3,502 / 3,502 | 14,015 / 14,060; 13,963 / 13,973 | 313,117 / 310,819; 308,158 / 305,719 | could not tell |
| tokio-workers4 over tokio-base | 0.681 (0.677 to 0.684) | 0.674 (0.673 to 0.678) | 3,501 / 3,501; 3,502 / 3,502 | 14,985 / 14,060; 14,615 / 13,973 | 211,659 / 310,819; 206,174 / 305,719 | tokio-base: win, 1.47x |
| tokio-ei255 over tokio-base | 1.010 (1.007 to 1.015) | 1.011 (1.007 to 1.014) | 3,501 / 3,501; 3,502 / 3,502 | 13,913 / 14,060; 13,857 / 13,973 | 313,665 / 310,819; 308,980 / 305,719 | could not tell |
| tokio-gqi127 over tokio-base | 1.002 (0.998 to 1.003) | 1.000 (0.997 to 1.003) | 3,502 / 3,501; 3,502 / 3,502 | 14,016 / 14,060; 13,982 / 13,973 | 311,045 / 310,819; 306,065 / 305,719 | could not tell |
| smol-threads4 over smol-base | 0.624 (0.592 to 0.655) | 0.556 (0.529 to 0.624) | 3,501 / 3,501; 3,501 / 3,502 | 15,110 / 14,010; 14,443 / 13,943 | 180,044 / 288,935; 157,756 / 283,624 | smol-base: win, 1.60x |
| monoio-legacy over monoio-base | 1.078 (1.073 to 1.090) | 1.069 (1.061 to 1.075) | 3,502 / 3,501; 3,502 / 3,502 | 13,956 / 16,339; 13,942 / 16,398 | 305,472 / 283,668; 299,760 / 280,535 | monoio-legacy: small win, 1.07x |
| monoio-sqpoll over monoio-base | 0.050 (0.043 to 0.053) | 0.043 (0.042 to 0.049) | 3,521 / 3,501; 3,521 / 3,502 | 10,940 / 16,339; 10,886 / 16,398 | 13,966 / 283,668; 12,103 / 280,535 | monoio-base: win, 20.18x ("2x") |
| monoio-defer over monoio-base | 0.995 (0.991 to 1.010) | 1.003 (0.988 to 1.011) | 3,501 / 3,501; 3,502 / 3,502 | 16,277 / 16,339; 16,324 / 16,398 | 282,032 / 283,668; 281,177 / 280,535 | could not tell |
| monoio-entries4096 over monoio-base | 0.992 (0.985 to 1.005) | 1.004 (0.996 to 1.012) | 3,501 / 3,501; 3,502 / 3,502 | 16,356 / 16,339; 16,344 / 16,398 | 281,183 / 283,668; 281,767 / 280,535 | could not tell |
| glommio-preempt1ms over glommio-base | 0.994 (0.992 to 0.998) | 0.994 (0.990 to 0.996) | 3,502 / 3,502; 3,502 / 3,502 | 13,483 / 13,512; 13,496 / 13,512 | 316,356 / 318,286; 307,298 / 309,001 | could not tell |
| glommio-spin10 over glommio-base | 1.001 (0.998 to 1.004) | 1.001 (0.997 to 1.004) | 3,502 / 3,502; 3,502 / 3,502 | 13,496 / 13,512; 13,511 / 13,512 | 318,545 / 318,286; 309,304 / 309,001 | could not tell |
| glommio-spin32 over glommio-base | 1.000 (0.998 to 1.003) | 1.001 (0.997 to 1.004) | 3,502 / 3,502; 3,502 / 3,502 | 13,490 / 13,512; 13,516 / 13,512 | 318,314 / 318,286; 309,157 / 309,001 | could not tell |
| compio-ei1 over compio-base | 0.866 (0.855 to 0.875) | 0.844 (0.836 to 0.854) | 3,501 / 3,501; 3,502 / 3,501 | 15,532 / 16,156; 15,420 / 16,194 | 231,614 / 267,347; 223,940 / 265,477 | compio-base: small win, 1.15x |
| compio-ei512 over compio-base | 1.016 (1.005 to 1.026) | 1.013 (1.004 to 1.023) | 3,501 / 3,501; 3,502 / 3,501 | 16,172 / 16,156; 16,224 / 16,194 | 271,525 / 267,347; 268,676 / 265,477 | could not tell |
| compio-ei153 over compio-base | 1.011 (1.001 to 1.019) | 1.010 (1.000 to 1.017) | 3,501 / 3,501; 3,502 / 3,501 | 16,229 / 16,156; 16,006 / 16,194 | 270,330 / 267,347; 267,819 / 265,477 | could not tell |


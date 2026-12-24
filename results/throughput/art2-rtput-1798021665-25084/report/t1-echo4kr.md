# Throughput, host file art2-rtput-1798021665-25084/host-0/host-0.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

## echo4kr

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 214,250 | 212,426 to 216,072 | 3,502 | 13,730 | 214,127 |
| tokio-twin | 20 | 0 | 214,857 | 212,875 to 216,202 | 3,502 | 13,736 | 214,819 |
| tokio-final | 20 | 0 | 213,485 | 212,309 to 214,974 | 3,502 | 13,724 | 213,333 |
| smol-base | 20 | 0 | 192,739 | 191,538 to 199,339 | 3,501 | 13,731 | 192,656 |
| smol-twin | 20 | 0 | 195,145 | 191,666 to 205,780 | 3,502 | 13,682 | 195,062 |
| smol-final | 20 | 0 | 309,763 | 303,957 to 313,222 | 3,500 | 14,240 | 309,635 |
| monoio-base | 20 | 0 | 214,196 | 212,078 to 215,383 | 3,501 | 15,872 | 214,101 |
| monoio-twin | 20 | 0 | 211,815 | 209,906 to 212,748 | 3,501 | 15,722 | 211,754 |
| monoio-final | 20 | 0 | 214,839 | 211,772 to 215,842 | 3,501 | 15,822 | 214,778 |
| glommio-base | 20 | 0 | 214,005 | 212,809 to 214,386 | 3,502 | 13,514 | 213,883 |
| glommio-twin | 20 | 0 | 213,462 | 212,990 to 214,592 | 3,502 | 13,520 | 213,279 |
| glommio-final | 20 | 0 | 214,690 | 213,579 to 215,989 | 3,502 | 13,538 | 214,567 |
| compio-base | 20 | 0 | 201,117 | 200,110 to 202,089 | 3,501 | 15,630 | 201,031 |
| compio-twin | 20 | 0 | 200,517 | 198,450 to 201,824 | 3,501 | 15,471 | 200,431 |
| compio-final | 20 | 0 | 205,019 | 203,203 to 206,278 | 3,501 | 15,610 | 204,960 |
| mini-knob | 20 | 0 | 212,907 | 212,343 to 213,603 | 3,502 | 13,824 | 212,785 |
| null | 20 | 0 | 202,784 | 199,690 to 204,433 | 3,501 | 16,025 | 202,697 |

Dropped runs (generator lag over its limit): 0
Runs where the server and not the generator was the limit (A18, so MST1ms is measured and not a lower bound): monoio-base 5 (lines 1, 129, 140, 205, 337), monoio-twin 5 (lines 30, 51, 219, 243, 303), monoio-final 5 (lines 134, 142, 183, 208, 233), compio-base 7 (lines 37, 55, 107, 175, 192, 288, 307), compio-twin 3 (lines 2, 29, 174), compio-final 6 (lines 6, 21, 43, 141, 213, 318). Lines of the host file.
TCP_NODELAY is off in smol-final: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.003, interval 0.989 to 1.014
Twin floor, smol-twin over smol-base: ratio 1.012, interval 0.976 to 1.064
Twin floor, monoio-twin over monoio-base: ratio 0.989, interval 0.978 to 0.999
Twin floor, glommio-twin over glommio-base: ratio 0.997, interval 0.995 to 1.005
Twin floor, compio-twin over compio-base: ratio 0.997, interval 0.985 to 1.005
Floor used: 1.064
Null server: 202,784 ops/s, 0.65 times the fastest runtime (smol-final, 309,763 ops/s); information only

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 274.9 | 287.5 | 365.2 | - | 150 | 13,717 | 30,000 |
| tokio-base | c25 | 53,562 | 0 | 25.6 | 26.5 | 28.8 | 34.8 | 2,601 | 15,662 | 92,615 |
| tokio-base | c50 | 107,125 | 0 | 18.7 | 19.5 | 22.3 | 42.5 | 3,931 | 16,752 | 122,733 |
| tokio-base | c75 | 160,687 | 0 | 23.0 | 29.7 | 42.2 | 48.2 | 4,502 | 18,063 | 160,616 |
| tokio-base | c90 | 192,825 | 0 | 243.7 | 262.5 | 325.8 | 576.5 | 4,502 | 20,224 | 193,082 |
| tokio-base | burst | 107,125 | 0 | 2160.6 | 3115.0 | 4274.2 | 4499.5 | 1,836 | 15,053 | 260,441 |
| tokio-base | ladder1 | 48,875 | 0 | 26.4 | 27.7 | 29.7 | 35.6 | 2,301 | 15,524 | 95,583 |
| tokio-base | ladder2 | 97,750 | 0 | 18.9 | 19.5 | 21.8 | 30.7 | 3,836 | 16,470 | 114,670 |
| tokio-base | ladder3 | 146,625 | 0 | 18.4 | 19.5 | 28.7 | 37.5 | 4,472 | 17,911 | 147,543 |
| tokio-base | ladder4 | 175,950 | 0 | 44.1 | 49.9 | 68.3 | 81.8 | 4,502 | 19,194 | 175,872 |
| tokio-twin | idle | 1,000 | 0 | 275.3 | 288.4 | 365.1 | - | 150 | 13,716 | 30,000 |
| tokio-twin | c25 | 53,714 | 0 | 25.6 | 26.4 | 28.8 | 34.8 | 2,611 | 15,666 | 92,571 |
| tokio-twin | c50 | 107,428 | 0 | 18.7 | 19.5 | 22.3 | 43.1 | 3,931 | 16,738 | 123,083 |
| tokio-twin | c75 | 161,142 | 0 | 22.8 | 29.6 | 41.8 | 47.6 | 4,502 | 18,062 | 161,071 |
| tokio-twin | c90 | 193,371 | 0 | 247.9 | 264.6 | 508.3 | 629.0 | 4,504 | 20,236 | 193,242 |
| tokio-twin | burst | 107,428 | 0 | 2190.3 | 3149.8 | 4288.5 | 4487.2 | 1,856 | 15,060 | 260,860 |
| tokio-twin | ladder1 | 48,875 | 0 | 26.4 | 27.7 | 29.7 | 35.7 | 2,296 | 15,522 | 95,792 |
| tokio-twin | ladder2 | 97,750 | 0 | 18.8 | 19.4 | 21.7 | 30.6 | 3,821 | 16,462 | 115,120 |
| tokio-twin | ladder3 | 146,625 | 0 | 18.4 | 19.5 | 28.8 | 37.4 | 4,471 | 17,910 | 147,576 |
| tokio-twin | ladder4 | 175,950 | 0 | 45.0 | 50.7 | 69.4 | 80.6 | 4,502 | 19,193 | 175,872 |
| tokio-final | idle | 1,000 | 0 | 274.4 | 285.6 | 354.9 | - | 150 | 13,716 | 30,000 |
| tokio-final | c25 | 53,371 | 0 | 25.6 | 26.5 | 28.8 | 34.6 | 2,586 | 15,640 | 93,098 |
| tokio-final | c50 | 106,743 | 0 | 18.6 | 19.4 | 22.2 | 46.1 | 3,936 | 16,716 | 122,288 |
| tokio-final | c75 | 160,114 | 0 | 22.7 | 29.3 | 41.5 | 46.3 | 4,501 | 18,062 | 160,061 |
| tokio-final | c90 | 192,137 | 0 | 187.2 | 244.7 | 301.4 | 413.7 | 4,502 | 20,290 | 192,008 |
| tokio-final | burst | 106,743 | 0 | 2167.8 | 3092.5 | 4251.6 | 4454.4 | 1,831 | 15,036 | 262,222 |
| tokio-final | ladder1 | 48,875 | 0 | 26.4 | 27.7 | 29.8 | 35.6 | 2,296 | 15,520 | 95,792 |
| tokio-final | ladder2 | 97,750 | 0 | 18.8 | 19.5 | 21.8 | 30.4 | 3,831 | 16,450 | 114,820 |
| tokio-final | ladder3 | 146,625 | 0 | 18.4 | 19.4 | 28.9 | 37.3 | 4,471 | 17,904 | 147,576 |
| tokio-final | ladder4 | 175,950 | 0 | 42.7 | 48.1 | 66.1 | 77.2 | 4,501 | 19,158 | 175,911 |
| smol-base | idle | 1,000 | 0 | 279.9 | 296.2 | 379.6 | - | 160 | 13,718 | 28,125 |
| smol-base | c25 | 48,185 | 0 | 25.5 | 27.0 | 29.6 | 35.8 | 2,486 | 15,345 | 86,907 |
| smol-base | c50 | 96,369 | 0 | 19.5 | 20.3 | 23.2 | 30.5 | 3,981 | 16,477 | 109,305 |
| smol-base | c75 | 144,554 | 0 | 35.1 | 37.3 | 47.9 | 57.9 | 4,502 | 17,917 | 144,631 |
| smol-base | c90 | 173,465 | 0 | 411.6 | 582.4 | 795.9 | 825.1 | 4,502 | 17,430 | 173,311 |
| smol-base | burst | 96,369 | 0 | 1991.2 | 2797.6 | 3806.2 | 4048.9 | 1,645 | 14,854 | 263,465 |
| smol-base | ladder1 | 48,875 | 0 | 25.6 | 27.1 | 29.6 | 36.0 | 2,571 | 15,352 | 85,545 |
| smol-base | ladder2 | 97,750 | 0 | 19.5 | 20.3 | 23.2 | 30.5 | 4,002 | 16,470 | 109,928 |
| smol-base | ladder3 | 146,625 | 0 | 39.9 | 44.3 | 57.5 | 65.4 | 4,502 | 17,988 | 146,576 |
| smol-base | ladder4 | 175,950 | 0 | 428.7 | 603.1 | 831.7 | 868.4 | 4,502 | 17,422 | 175,872 |
| smol-twin | idle | 1,000 | 0 | 279.7 | 291.7 | 370.3 | - | 160 | 13,718 | 28,125 |
| smol-twin | c25 | 48,786 | 0 | 25.3 | 26.7 | 29.6 | 35.7 | 2,521 | 15,374 | 86,132 |
| smol-twin | c50 | 97,573 | 0 | 19.4 | 20.2 | 23.1 | 30.2 | 3,981 | 16,473 | 110,432 |
| smol-twin | c75 | 146,359 | 0 | 37.4 | 39.5 | 52.0 | 60.6 | 4,501 | 17,998 | 146,386 |
| smol-twin | c90 | 175,631 | 0 | 425.1 | 597.8 | 825.3 | 861.7 | 4,502 | 17,408 | 175,710 |
| smol-twin | burst | 97,573 | 0 | 2069.0 | 2903.0 | 3967.0 | 4119.6 | 1,696 | 14,900 | 262,498 |
| smol-twin | ladder1 | 48,875 | 0 | 25.9 | 27.3 | 29.7 | 36.1 | 2,571 | 15,370 | 85,545 |
| smol-twin | ladder2 | 97,750 | 0 | 19.6 | 20.4 | 23.2 | 30.4 | 4,006 | 16,496 | 109,790 |
| smol-twin | ladder3 | 146,625 | 0 | 40.6 | 46.1 | 58.6 | 66.5 | 4,501 | 18,022 | 146,592 |
| smol-twin | ladder4 | 175,950 | 0 | 422.3 | 594.4 | 818.2 | 859.4 | 4,502 | 17,451 | 175,852 |
| smol-final | idle | 1,000 | 0 | 280.4 | 291.7 | 390.5 | - | 160 | 13,717 | 28,125 |
| smol-final | c25 | 77,441 | 0 | 20.0 | 20.4 | 22.7 | 30.3 | 3,426 | 15,921 | 101,509 |
| smol-final | c50 | 154,881 | 0 | 72.4 | 77.3 | 98.0 | 114.9 | 4,501 | 18,344 | 155,125 |
| smol-final | c75 | 232,322 | 0 | 286.1 | 286.8 | 291.8 | 302.0 | 4,445 | 20,557 | 235,355 |
| smol-final | c90 | 278,787 | 0 | 473.2 | 649.2 | 793.6 | 840.2 | 4,500 | 18,632 | 278,693 |
| smol-final | burst | 154,881 | 0 | 1859.1 | 2594.8 | 10268.7 | 10371.1 | 1,479 | 14,528 | 473,459 |
| smol-final | ladder1 | 48,875 | 0 | 25.7 | 27.1 | 29.6 | 36.0 | 2,571 | 15,360 | 85,545 |
| smol-final | ladder2 | 97,750 | 0 | 19.5 | 20.4 | 23.2 | 30.4 | 4,011 | 16,484 | 109,667 |
| smol-final | ladder3 | 146,625 | 0 | 40.1 | 45.0 | 58.2 | 65.3 | 4,501 | 18,009 | 146,592 |
| smol-final | ladder4 | 175,950 | 0 | 377.9 | 378.6 | 382.5 | 388.1 | 4,164 | 19,144 | 190,148 |
| monoio-base | idle | 1,000 | 0 | 279.9 | 292.2 | 370.3 | - | 155 | 13,716 | 29,062 |
| monoio-base | c25 | 53,549 | 0 | 25.4 | 26.4 | 29.0 | 35.3 | 2,681 | 15,629 | 89,638 |
| monoio-base | c50 | 107,098 | 0 | 19.0 | 20.0 | 25.1 | 47.0 | 4,231 | 16,753 | 113,637 |
| monoio-base | c75 | 160,647 | 0 | 46.2 | 50.5 | 60.9 | 68.1 | 4,502 | 19,025 | 160,742 |
| monoio-base | c90 | 192,776 | 0 | 201.9 | 209.9 | 251.2 | 276.6 | 4,502 | 19,356 | 192,691 |
| monoio-base | burst | 107,098 | 0 | 2952.2 | 4089.9 | 5199.9 | 5292.0 | 2,316 | 16,582 | 208,480 |
| monoio-base | ladder1 | 48,875 | 0 | 26.2 | 27.6 | 29.9 | 36.4 | 2,381 | 15,494 | 92,372 |
| monoio-base | ladder2 | 97,750 | 0 | 19.3 | 20.0 | 23.6 | 34.8 | 4,036 | 16,514 | 108,988 |
| monoio-base | ladder3 | 146,625 | 0 | 34.8 | 37.4 | 44.7 | 54.0 | 4,501 | 18,048 | 146,592 |
| monoio-base | ladder4 | 175,950 | 0 | 71.9 | 78.9 | 92.9 | 102.7 | 4,501 | 19,366 | 175,911 |
| monoio-twin | idle | 1,000 | 0 | 280.1 | 290.8 | 368.4 | - | 155 | 13,716 | 29,062 |
| monoio-twin | c25 | 52,954 | 0 | 25.6 | 26.6 | 29.1 | 35.6 | 2,661 | 15,608 | 89,781 |
| monoio-twin | c50 | 105,907 | 0 | 19.1 | 20.0 | 25.1 | 47.2 | 4,216 | 16,750 | 112,532 |
| monoio-twin | c75 | 158,861 | 0 | 43.6 | 47.2 | 58.0 | 65.6 | 4,502 | 18,952 | 158,790 |
| monoio-twin | c90 | 190,633 | 0 | 201.3 | 208.1 | 237.4 | 268.7 | 4,502 | 19,343 | 190,506 |
| monoio-twin | burst | 105,907 | 0 | 2904.1 | 4037.6 | 5126.1 | 5212.2 | 2,286 | 16,518 | 208,768 |
| monoio-twin | ladder1 | 48,875 | 0 | 26.4 | 27.7 | 29.9 | 36.3 | 2,391 | 15,518 | 91,985 |
| monoio-twin | ladder2 | 97,750 | 0 | 19.3 | 20.0 | 23.5 | 35.1 | 4,026 | 16,532 | 109,259 |
| monoio-twin | ladder3 | 146,625 | 0 | 34.6 | 37.2 | 44.6 | 53.7 | 4,501 | 18,016 | 146,592 |
| monoio-twin | ladder4 | 175,950 | 0 | 71.5 | 78.7 | 92.1 | 103.2 | 4,501 | 19,367 | 175,911 |
| monoio-final | idle | 1,000 | 0 | 281.0 | 294.8 | 372.4 | - | 160 | 13,716 | 28,125 |
| monoio-final | c25 | 53,710 | 0 | 25.2 | 26.3 | 29.0 | 35.1 | 2,691 | 15,594 | 89,347 |
| monoio-final | c50 | 107,420 | 0 | 18.9 | 20.0 | 22.7 | 31.2 | 4,031 | 16,808 | 119,401 |
| monoio-final | c75 | 161,129 | 0 | 33.7 | 36.2 | 43.1 | 52.3 | 4,502 | 18,649 | 161,022 |
| monoio-final | c90 | 193,355 | 0 | 93.7 | 102.4 | 124.7 | 139.9 | 4,502 | 19,739 | 193,263 |
| monoio-final | burst | 107,420 | 0 | 2935.8 | 4082.7 | 5187.6 | 5269.5 | 2,316 | 16,564 | 208,267 |
| monoio-final | ladder1 | 48,875 | 0 | 26.4 | 27.7 | 30.0 | 36.0 | 2,376 | 15,534 | 92,566 |
| monoio-final | ladder2 | 97,750 | 0 | 19.3 | 20.1 | 22.9 | 41.0 | 3,956 | 16,540 | 111,192 |
| monoio-final | ladder3 | 146,625 | 0 | 18.8 | 20.4 | 29.4 | 36.8 | 4,491 | 17,940 | 146,919 |
| monoio-final | ladder4 | 175,950 | 0 | 53.1 | 58.1 | 69.4 | 77.4 | 4,501 | 19,350 | 175,911 |
| glommio-base | idle | 1,000 | 0 | 292.6 | 303.4 | 380.5 | - | 260 | 13,714 | 17,308 |
| glommio-base | c25 | 53,501 | 0 | 24.2 | 25.1 | 27.5 | 37.1 | 4,471 | 15,467 | 53,838 |
| glommio-base | c50 | 107,003 | 0 | 35.5 | 37.2 | 44.6 | 51.0 | 4,501 | 16,827 | 106,979 |
| glommio-base | c75 | 160,504 | 0 | 304.1 | 312.4 | 332.9 | 345.9 | 4,501 | 19,234 | 160,447 |
| glommio-base | c90 | 192,605 | 0 | 392.7 | 582.9 | 815.6 | 865.5 | 4,502 | 17,596 | 192,511 |
| glommio-base | burst | 107,003 | 0 | 2125.8 | 2995.2 | 4192.3 | 4442.1 | 1,816 | 14,987 | 265,056 |
| glommio-base | ladder1 | 48,875 | 0 | 24.8 | 25.6 | 28.1 | 37.3 | 4,371 | 15,324 | 50,317 |
| glommio-base | ladder2 | 97,750 | 0 | 27.6 | 28.7 | 35.4 | 41.8 | 4,501 | 16,516 | 97,728 |
| glommio-base | ladder3 | 146,625 | 0 | 296.3 | 303.2 | 321.8 | 332.0 | 4,501 | 18,625 | 146,592 |
| glommio-base | ladder4 | 175,950 | 0 | 326.0 | 336.3 | 362.1 | 583.9 | 4,502 | 19,657 | 175,872 |
| glommio-twin | idle | 1,000 | 0 | 292.2 | 301.7 | 372.4 | - | 265 | 13,715 | 16,987 |
| glommio-twin | c25 | 53,365 | 0 | 24.3 | 25.2 | 27.6 | 36.9 | 4,471 | 15,474 | 53,794 |
| glommio-twin | c50 | 106,731 | 0 | 35.4 | 37.1 | 44.4 | 51.0 | 4,501 | 16,834 | 106,707 |
| glommio-twin | c75 | 160,096 | 0 | 304.0 | 312.3 | 333.2 | 345.2 | 4,501 | 19,234 | 160,037 |
| glommio-twin | c90 | 192,115 | 0 | 394.2 | 586.5 | 811.8 | 859.6 | 4,502 | 17,606 | 192,030 |
| glommio-twin | burst | 106,731 | 0 | 2140.2 | 3052.5 | 4231.2 | 4431.9 | 1,836 | 15,020 | 262,599 |
| glommio-twin | ladder1 | 48,875 | 0 | 24.8 | 25.6 | 28.2 | 36.9 | 4,361 | 15,327 | 50,433 |
| glommio-twin | ladder2 | 97,750 | 0 | 27.6 | 28.6 | 35.3 | 41.6 | 4,501 | 16,518 | 97,728 |
| glommio-twin | ladder3 | 146,625 | 0 | 295.2 | 302.5 | 320.3 | 330.9 | 4,501 | 18,586 | 146,592 |
| glommio-twin | ladder4 | 175,950 | 0 | 322.9 | 333.1 | 357.8 | 551.2 | 4,502 | 19,654 | 175,872 |
| glommio-final | idle | 1,000 | 0 | 291.5 | 301.2 | 373.2 | - | 290 | 13,714 | 15,517 |
| glommio-final | c25 | 53,673 | 0 | 22.9 | 23.6 | 26.1 | 34.3 | 4,501 | 15,258 | 53,661 |
| glommio-final | c50 | 107,345 | 0 | 35.8 | 37.4 | 44.8 | 51.9 | 4,501 | 16,860 | 107,321 |
| glommio-final | c75 | 161,018 | 0 | 302.8 | 311.3 | 333.1 | 345.5 | 4,502 | 19,248 | 160,946 |
| glommio-final | c90 | 193,221 | 0 | 406.9 | 601.6 | 829.7 | 869.9 | 4,502 | 17,540 | 193,134 |
| glommio-final | burst | 107,345 | 0 | 2149.4 | 3118.1 | 4243.5 | 4446.2 | 1,830 | 15,026 | 264,379 |
| glommio-final | ladder1 | 48,875 | 0 | 22.9 | 24.3 | 27.2 | 41.0 | 4,501 | 15,114 | 48,864 |
| glommio-final | ladder2 | 97,750 | 0 | 27.6 | 28.7 | 35.3 | 41.8 | 4,501 | 16,514 | 97,728 |
| glommio-final | ladder3 | 146,625 | 0 | 297.0 | 304.0 | 323.1 | 332.9 | 4,501 | 18,598 | 146,592 |
| glommio-final | ladder4 | 175,950 | 0 | 323.5 | 333.6 | 358.1 | 548.9 | 4,502 | 19,669 | 175,872 |
| compio-base | idle | 1,000 | 0 | 281.9 | 297.1 | 379.5 | - | 165 | 13,716 | 27,298 |
| compio-base | c25 | 50,279 | 0 | 25.9 | 27.1 | 29.4 | 35.8 | 2,521 | 15,478 | 90,428 |
| compio-base | c50 | 100,558 | 0 | 19.3 | 20.1 | 24.5 | 46.4 | 4,131 | 16,592 | 109,431 |
| compio-base | c75 | 150,838 | 0 | 42.9 | 46.6 | 58.2 | 65.7 | 4,501 | 18,765 | 150,804 |
| compio-base | c90 | 181,005 | 0 | 189.2 | 218.3 | 327.7 | 356.6 | 4,502 | 19,206 | 180,905 |
| compio-base | burst | 100,558 | 0 | 2907.1 | 4060.2 | 5185.5 | 5261.3 | 2,301 | 16,492 | 197,011 |
| compio-base | ladder1 | 48,875 | 0 | 26.2 | 27.5 | 29.7 | 36.3 | 2,411 | 15,474 | 91,222 |
| compio-base | ladder2 | 97,750 | 0 | 19.3 | 20.1 | 23.8 | 35.8 | 4,056 | 16,528 | 108,451 |
| compio-base | ladder3 | 146,625 | 0 | 38.3 | 41.5 | 50.1 | 58.2 | 4,501 | 18,300 | 146,592 |
| compio-base | ladder4 | 175,950 | 0 | 112.6 | 124.5 | 154.2 | 169.5 | 4,501 | 19,326 | 175,911 |
| compio-twin | idle | 1,000 | 0 | 280.8 | 290.7 | 361.3 | - | 160 | 13,716 | 28,125 |
| compio-twin | c25 | 50,129 | 0 | 26.2 | 27.3 | 29.5 | 36.3 | 2,511 | 15,518 | 89,847 |
| compio-twin | c50 | 100,258 | 0 | 19.3 | 20.2 | 24.8 | 44.7 | 4,141 | 16,592 | 108,958 |
| compio-twin | c75 | 150,388 | 0 | 41.2 | 44.7 | 56.6 | 63.6 | 4,501 | 18,602 | 150,354 |
| compio-twin | c90 | 180,465 | 0 | 144.0 | 158.5 | 184.8 | 201.4 | 4,502 | 19,322 | 180,382 |
| compio-twin | burst | 100,258 | 0 | 2890.8 | 4026.4 | 5154.8 | 5242.9 | 2,286 | 16,516 | 196,799 |
| compio-twin | ladder1 | 48,875 | 0 | 26.3 | 27.5 | 29.7 | 36.3 | 2,421 | 15,490 | 90,846 |
| compio-twin | ladder2 | 97,750 | 0 | 19.4 | 20.2 | 24.2 | 40.3 | 4,076 | 16,543 | 107,918 |
| compio-twin | ladder3 | 146,625 | 0 | 38.6 | 41.8 | 50.3 | 58.4 | 4,501 | 18,365 | 146,592 |
| compio-twin | ladder4 | 175,950 | 0 | 113.8 | 126.4 | 159.2 | 174.8 | 4,501 | 19,328 | 175,911 |
| compio-final | idle | 1,000 | 0 | 280.6 | 291.1 | 366.6 | - | 150 | 13,716 | 30,000 |
| compio-final | c25 | 51,255 | 0 | 25.8 | 26.9 | 29.3 | 35.8 | 2,561 | 15,540 | 89,614 |
| compio-final | c50 | 102,510 | 0 | 19.2 | 20.1 | 25.1 | 48.3 | 4,181 | 16,638 | 110,130 |
| compio-final | c75 | 153,764 | 0 | 48.6 | 53.4 | 64.4 | 72.0 | 4,502 | 18,858 | 153,696 |
| compio-final | c90 | 184,517 | 0 | 209.3 | 218.7 | 256.5 | 289.2 | 4,502 | 19,224 | 184,493 |
| compio-final | burst | 102,510 | 0 | 2920.4 | 4061.2 | 5161.0 | 5224.4 | 2,296 | 16,366 | 200,609 |
| compio-final | ladder1 | 48,875 | 0 | 26.1 | 27.4 | 29.7 | 36.3 | 2,431 | 15,458 | 90,472 |
| compio-final | ladder2 | 97,750 | 0 | 19.4 | 20.2 | 24.4 | 41.2 | 4,081 | 16,549 | 107,786 |
| compio-final | ladder3 | 146,625 | 0 | 38.3 | 41.5 | 49.8 | 58.1 | 4,501 | 18,309 | 146,592 |
| compio-final | ladder4 | 175,950 | 0 | 114.0 | 126.4 | 158.0 | 174.1 | 4,502 | 19,338 | 175,872 |
| mini-knob | idle | 1,000 | 0 | 274.8 | 288.3 | 370.9 | - | 140 | 13,717 | 32,143 |
| mini-knob | c25 | 53,227 | 0 | 26.1 | 26.9 | 29.2 | 34.7 | 2,541 | 15,736 | 94,047 |
| mini-knob | c50 | 106,453 | 0 | 18.6 | 19.4 | 22.8 | 47.6 | 3,901 | 16,734 | 122,689 |
| mini-knob | c75 | 159,680 | 0 | 32.0 | 34.4 | 41.4 | 49.2 | 4,502 | 18,484 | 159,724 |
| mini-knob | c90 | 191,616 | 0 | 65.0 | 75.6 | 109.7 | 144.7 | 4,502 | 20,316 | 191,569 |
| mini-knob | burst | 106,453 | 0 | 2167.8 | 3133.4 | 4302.8 | 4505.6 | 1,850 | 15,064 | 258,591 |
| mini-knob | ladder1 | 48,875 | 0 | 26.8 | 28.0 | 29.9 | 35.6 | 2,236 | 15,578 | 98,362 |
| mini-knob | ladder2 | 97,750 | 0 | 18.7 | 19.4 | 21.8 | 29.3 | 3,751 | 16,478 | 117,269 |
| mini-knob | ladder3 | 146,625 | 0 | 18.1 | 19.1 | 26.1 | 33.2 | 4,436 | 17,908 | 148,740 |
| mini-knob | ladder4 | 175,950 | 0 | 39.9 | 46.8 | 60.5 | 68.8 | 4,501 | 19,513 | 175,911 |
| null | idle | 1,000 | 0 | 273.5 | 283.0 | 357.9 | - | 140 | 13,716 | 32,143 |
| null | c25 | 50,696 | 0 | 26.9 | 28.0 | 29.7 | 35.4 | 2,226 | 15,740 | 102,821 |
| null | c50 | 101,392 | 0 | 18.5 | 19.1 | 21.4 | 29.0 | 3,696 | 16,560 | 123,156 |
| null | c75 | 152,088 | 0 | 18.1 | 19.1 | 25.3 | 32.8 | 4,416 | 18,118 | 154,963 |
| null | c90 | 182,506 | 0 | 28.5 | 32.8 | 46.5 | 53.5 | 4,502 | 19,772 | 182,364 |
| null | burst | 101,392 | 0 | 3153.9 | 4380.7 | 5562.4 | 5646.3 | 2,462 | 16,734 | 185,059 |
| null | ladder1 | 48,875 | 0 | 27.4 | 28.4 | 30.1 | 36.1 | 2,141 | 15,668 | 102,726 |
| null | ladder2 | 97,750 | 0 | 18.6 | 19.2 | 21.3 | 28.8 | 3,611 | 16,478 | 121,815 |
| null | ladder3 | 146,625 | 0 | 17.9 | 18.9 | 24.6 | 33.2 | 4,381 | 17,896 | 150,608 |
| null | ladder4 | 175,950 | 0 | 25.9 | 31.2 | 42.0 | 49.9 | 4,492 | 19,404 | 176,263 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 175,950 ops/s (server CPU 4,502 ms, generator CPU 19,194 ms, 175,872 ops per server CPU s)
- tokio-twin: 175,950 ops/s (server CPU 4,502 ms, generator CPU 19,193 ms, 175,872 ops per server CPU s)
- tokio-final: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,158 ms, 175,911 ops per server CPU s)
- smol-base: 146,625 ops/s (server CPU 4,501 ms, generator CPU 17,996 ms, 146,592 ops per server CPU s)
- smol-twin: 146,625 ops/s (server CPU 4,501 ms, generator CPU 18,042 ms, 146,592 ops per server CPU s)
- smol-final: 149,941 ops/s (server CPU 4,501 ms, generator CPU 18,107 ms, 149,908 ops per server CPU s)
- monoio-base: 175,950 ops/s (server CPU 4,502 ms, generator CPU 19,366 ms, 175,872 ops per server CPU s)
- monoio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,367 ms, 175,911 ops per server CPU s)
- monoio-final: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,369 ms, 175,911 ops per server CPU s)
- glommio-base: 107,003 ops/s (server CPU 4,501 ms, generator CPU 16,827 ms, 106,979 ops per server CPU s)
- glommio-twin: 106,731 ops/s (server CPU 4,501 ms, generator CPU 16,834 ms, 106,707 ops per server CPU s)
- glommio-final: 107,345 ops/s (server CPU 4,501 ms, generator CPU 16,860 ms, 107,321 ops per server CPU s)
- compio-base: 150,838 ops/s (server CPU 4,501 ms, generator CPU 18,765 ms, 150,804 ops per server CPU s)
- compio-twin: 150,388 ops/s (server CPU 4,501 ms, generator CPU 18,602 ms, 150,354 ops per server CPU s)
- compio-final: 153,764 ops/s (server CPU 4,502 ms, generator CPU 18,858 ms, 153,696 ops per server CPU s)
- mini-knob: 175,950 ops/s (server CPU 4,502 ms, generator CPU 19,543 ms, 175,911 ops per server CPU s)
- null: 182,506 ops/s (server CPU 4,502 ms, generator CPU 19,772 ms, 182,364 ops per server CPU s)

Pairs, Holm over 30 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 1.00x | 0.986 to 1.009 | 1 | 4,502 / 4,502 | 20,290 / 20,224 | 192,008 / 193,082 | could not tell |
| smol-final over smol-base | 1.61x | 1.549 to 1.626 | 0.0015 | 4,500 / 4,502 | 18,632 / 17,430 | 278,693 / 173,311 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 1.00x | 0.986 to 1.014 | 1 | 4,502 / 4,502 | 19,739 / 19,356 | 193,263 / 192,691 | could not tell |
| glommio-final over glommio-base | 1.00x | 0.998 to 1.012 | 0.74 | 4,502 / 4,502 | 17,540 / 17,596 | 193,134 / 192,511 | could not tell |
| compio-final over compio-base | 1.02x | 1.009 to 1.028 | 0.024 | 4,502 / 4,502 | 19,224 / 19,206 | 184,493 / 180,905 | could not tell |
| tokio-base over smol-base | 1.11x | 1.073 to 1.124 | 0.0015 | 4,502 / 4,502 | 20,224 / 17,430 | 193,082 / 173,311 | tokio-base ahead |
| tokio-base over monoio-base | 1.00x | 0.989 to 1.013 | 1 | 4,502 / 4,502 | 20,224 / 19,356 | 193,082 / 192,691 | could not tell |
| tokio-base over glommio-base | 1.00x | 0.992 to 1.012 | 1 | 4,502 / 4,502 | 20,224 / 17,596 | 193,082 / 192,511 | could not tell |
| tokio-base over compio-base | 1.07x | 1.055 to 1.075 | 0.0015 | 4,502 / 4,502 | 20,224 / 19,206 | 193,082 / 180,905 | could not tell |
| smol-base over monoio-base | 0.90x | 0.891 to 0.930 | 0.0015 | 4,502 / 4,502 | 17,430 / 19,356 | 173,311 / 192,691 | monoio-base ahead |
| smol-base over glommio-base | 0.90x | 0.895 to 0.931 | 0.0015 | 4,502 / 4,502 | 17,430 / 17,596 | 173,311 / 192,511 | glommio-base ahead |
| smol-base over compio-base | 0.96x | 0.950 to 0.991 | 0.54 | 4,502 / 4,502 | 17,430 / 19,206 | 173,311 / 180,905 | could not tell |
| monoio-base over glommio-base | 1.00x | 0.991 to 1.009 | 1 | 4,502 / 4,502 | 19,356 / 17,596 | 192,691 / 192,511 | could not tell |
| monoio-base over compio-base | 1.07x | 1.054 to 1.073 | 0.0015 | 4,502 / 4,502 | 19,356 / 19,206 | 192,691 / 180,905 | could not tell |
| glommio-base over compio-base | 1.06x | 1.056 to 1.070 | 0.0015 | 4,502 / 4,502 | 17,596 / 19,206 | 192,511 / 180,905 | could not tell |
| tokio-final over smol-final | 0.69x | 0.681 to 0.703 | 0.0015 | 4,502 / 4,500 | 20,290 / 18,632 | 192,008 / 278,693 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 0.99x | 0.986 to 1.011 | 1 | 4,502 / 4,502 | 20,290 / 19,739 | 192,008 / 193,263 | could not tell |
| tokio-final over glommio-final | 0.99x | 0.986 to 1.004 | 1 | 4,502 / 4,502 | 20,290 / 17,540 | 192,008 / 193,134 | could not tell |
| tokio-final over compio-final | 1.04x | 1.032 to 1.054 | 0.0015 | 4,502 / 4,502 | 20,290 / 19,224 | 192,008 / 184,493 | could not tell |
| tokio-final over mini-knob | 1.00x | 0.996 to 1.011 | 1 | 4,502 / 4,502 | 20,290 / 20,316 | 192,008 / 191,569 | could not tell |
| smol-final over monoio-final | 1.44x | 1.414 to 1.467 | 0.0015 | 4,500 / 4,502 | 18,632 / 19,739 | 278,693 / 193,263 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 1.44x | 1.414 to 1.459 | 0.0015 | 4,500 / 4,502 | 18,632 / 17,540 | 278,693 / 193,134 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 1.51x | 1.482 to 1.532 | 0.0015 | 4,500 / 4,502 | 18,632 / 19,224 | 278,693 / 184,493 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 1.45x | 1.428 to 1.471 | 0.0015 | 4,500 / 4,502 | 18,632 / 20,316 | 278,693 / 191,569 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 1.00x | 0.984 to 1.008 | 0.67 | 4,502 / 4,502 | 19,739 / 17,540 | 193,263 / 193,134 | could not tell |
| monoio-final over compio-final | 1.05x | 1.032 to 1.058 | 0.0015 | 4,502 / 4,502 | 19,739 / 19,224 | 193,263 / 184,493 | could not tell |
| monoio-final over mini-knob | 1.01x | 0.994 to 1.015 | 1 | 4,502 / 4,502 | 19,739 / 20,316 | 193,263 / 191,569 | could not tell |
| glommio-final over compio-final | 1.05x | 1.038 to 1.059 | 0.0015 | 4,502 / 4,502 | 17,540 / 19,224 | 193,134 / 184,493 | could not tell |
| glommio-final over mini-knob | 1.01x | 1.002 to 1.016 | 0.36 | 4,502 / 4,502 | 17,540 / 20,316 | 193,134 / 191,569 | could not tell |
| compio-final over mini-knob | 0.96x | 0.954 to 0.971 | 0.0015 | 4,502 / 4,502 | 19,224 / 20,316 | 184,493 / 191,569 | could not tell |

# Throughput, host file art2-rtput-1798021665-25084/host-1/host-1.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

## echo4kr

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 229,166 | 225,774 to 236,509 | 3,501 | 13,910 | 229,068 |
| tokio-twin | 20 | 0 | 230,106 | 226,534 to 235,438 | 3,501 | 13,921 | 229,974 |
| tokio-final | 20 | 0 | 228,340 | 224,783 to 233,835 | 3,502 | 13,904 | 228,177 |
| smol-base | 20 | 0 | 217,575 | 210,086 to 220,079 | 3,501 | 13,802 | 217,513 |
| smol-twin | 20 | 0 | 219,340 | 207,329 to 224,983 | 3,501 | 13,719 | 219,277 |
| smol-final | 20 | 0 | 345,314 | 342,351 to 365,996 | 3,499 | 13,870 | 345,413 |
| monoio-base | 20 | 0 | 225,215 | 219,511 to 226,412 | 3,501 | 15,763 | 225,200 |
| monoio-twin | 20 | 0 | 224,071 | 218,345 to 226,113 | 3,501 | 15,856 | 224,007 |
| monoio-final | 20 | 0 | 224,532 | 220,639 to 227,657 | 3,501 | 16,003 | 224,468 |
| glommio-base | 20 | 0 | 228,630 | 227,078 to 229,413 | 3,502 | 13,632 | 228,466 |
| glommio-twin | 20 | 0 | 229,188 | 225,035 to 231,639 | 3,502 | 13,630 | 229,090 |
| glommio-final | 19 | 1 | 230,003 | 226,878 to 241,348 | 3,502 | 13,626 | 229,872 |
| compio-base | 20 | 0 | 214,562 | 211,780 to 216,461 | 3,501 | 15,855 | 214,540 |
| compio-twin | 20 | 0 | 209,794 | 207,600 to 213,872 | 3,501 | 15,568 | 209,765 |
| compio-final | 20 | 0 | 216,142 | 213,220 to 218,056 | 3,501 | 15,708 | 216,389 |
| mini-knob | 20 | 0 | 227,998 | 225,358 to 234,642 | 3,501 | 13,974 | 227,933 |
| null | 20 | 0 | 212,145 | 204,361 to 216,964 | 3,501 | 16,185 | 212,055 |

Dropped runs (generator lag over its limit): 1
Runs where the server and not the generator was the limit (A18, so MST1ms is measured and not a lower bound): monoio-base 8 (lines 9, 70, 101, 136, 175, 204, 215, 237), monoio-twin 12 (lines 2, 18, 40, 53, 107, 160, 200, 214, 236, 246, 272, 340), monoio-final 8 (lines 5, 34, 37, 100, 114, 122, 207, 326), compio-base 12 (lines 13, 24, 51, 72, 94, 131, 154, 187, 188, 220, 225, 290), compio-twin 8 (lines 39, 126, 138, 156, 180, 193, 229, 313), compio-final 9 (lines 61, 95, 146, 161, 177, 203, 211, 250, 320), null 3 (lines 104, 219, 296). Lines of the host file.
TCP_NODELAY is off in smol-final: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.004, interval 0.971 to 1.031
Twin floor, smol-twin over smol-base: ratio 1.008, interval 0.948 to 1.054
Twin floor, monoio-twin over monoio-base: ratio 0.995, interval 0.969 to 1.022
Twin floor, glommio-twin over glommio-base: ratio 1.002, interval 0.980 to 1.017
Twin floor, compio-twin over compio-base: ratio 0.978, interval 0.965 to 1.005
Floor used: 1.055
Null server: 212,145 ops/s, 0.61 times the fastest runtime (smol-final, 345,314 ops/s); information only

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 245.2 | 261.6 | 341.1 | - | 140 | 13,710 | 32,143 |
| tokio-base | c25 | 57,291 | 0 | 24.1 | 26.1 | 30.3 | 42.9 | 2,801 | 15,674 | 91,715 |
| tokio-base | c50 | 114,583 | 0 | 18.4 | 19.3 | 22.1 | 31.2 | 3,876 | 17,208 | 132,878 |
| tokio-base | c75 | 171,874 | 0 | 21.6 | 28.4 | 37.7 | 43.3 | 4,501 | 18,306 | 171,836 |
| tokio-base | c90 | 206,249 | 0 | 255.0 | 290.8 | 637.7 | 685.3 | 4,503 | 19,862 | 206,135 |
| tokio-base | burst | 114,583 | 0 | 2226.2 | 3231.7 | 4341.8 | 4542.5 | 1,886 | 15,124 | 273,792 |
| tokio-base | ladder1 | 48,875 | 0 | 27.9 | 28.5 | 30.7 | 36.7 | 2,366 | 15,745 | 92,958 |
| tokio-base | ladder2 | 97,750 | 0 | 18.6 | 19.2 | 21.8 | 29.1 | 3,646 | 16,644 | 120,646 |
| tokio-base | ladder3 | 146,625 | 0 | 18.1 | 19.1 | 26.3 | 39.2 | 4,422 | 18,214 | 149,228 |
| tokio-base | ladder4 | 175,950 | 0 | 21.8 | 28.7 | 38.9 | 46.5 | 4,501 | 18,358 | 175,911 |
| tokio-twin | idle | 1,000 | 0 | 250.8 | 263.2 | 371.1 | - | 150 | 13,708 | 30,000 |
| tokio-twin | c25 | 57,526 | 0 | 24.0 | 26.1 | 30.6 | 43.3 | 2,806 | 15,680 | 92,256 |
| tokio-twin | c50 | 115,053 | 0 | 18.3 | 19.2 | 22.0 | 30.6 | 3,891 | 17,198 | 133,533 |
| tokio-twin | c75 | 172,579 | 0 | 21.6 | 28.5 | 38.2 | 45.4 | 4,501 | 18,258 | 172,521 |
| tokio-twin | c90 | 207,095 | 0 | 203.1 | 237.1 | 580.6 | 680.4 | 4,503 | 20,394 | 207,141 |
| tokio-twin | burst | 115,053 | 0 | 2210.8 | 3207.2 | 4335.6 | 4532.2 | 1,876 | 15,107 | 277,506 |
| tokio-twin | ladder1 | 48,875 | 0 | 27.9 | 28.6 | 30.8 | 37.2 | 2,361 | 15,760 | 93,154 |
| tokio-twin | ladder2 | 97,750 | 0 | 18.6 | 19.2 | 21.8 | 29.1 | 3,621 | 16,646 | 121,480 |
| tokio-twin | ladder3 | 146,625 | 0 | 18.1 | 19.1 | 26.4 | 38.2 | 4,422 | 18,227 | 149,211 |
| tokio-twin | ladder4 | 175,950 | 0 | 21.7 | 28.8 | 39.2 | 45.8 | 4,501 | 18,331 | 175,911 |
| tokio-final | idle | 1,000 | 0 | 250.5 | 259.7 | 343.9 | - | 140 | 13,709 | 32,143 |
| tokio-final | c25 | 57,085 | 0 | 24.2 | 26.2 | 30.5 | 43.2 | 2,801 | 15,686 | 91,859 |
| tokio-final | c50 | 114,170 | 0 | 18.4 | 19.2 | 22.0 | 31.5 | 3,871 | 17,154 | 132,463 |
| tokio-final | c75 | 171,255 | 0 | 21.6 | 28.3 | 38.7 | 45.1 | 4,501 | 18,386 | 171,216 |
| tokio-final | c90 | 205,506 | 0 | 92.4 | 123.0 | 264.6 | 378.9 | 4,501 | 20,438 | 205,460 |
| tokio-final | burst | 114,170 | 0 | 2234.4 | 3250.2 | 4306.9 | 4499.5 | 1,861 | 15,112 | 274,649 |
| tokio-final | ladder1 | 48,875 | 0 | 27.8 | 28.5 | 30.8 | 37.0 | 2,361 | 15,730 | 93,154 |
| tokio-final | ladder2 | 97,750 | 0 | 18.7 | 19.3 | 21.9 | 29.6 | 3,641 | 16,638 | 120,813 |
| tokio-final | ladder3 | 146,625 | 0 | 18.1 | 19.1 | 26.7 | 39.2 | 4,431 | 18,190 | 148,908 |
| tokio-final | ladder4 | 175,950 | 0 | 21.8 | 28.9 | 39.4 | 46.5 | 4,501 | 18,212 | 175,911 |
| smol-base | idle | 1,000 | 0 | 250.1 | 265.6 | 391.8 | - | 155 | 13,708 | 29,062 |
| smol-base | c25 | 54,394 | 0 | 24.7 | 26.5 | 31.0 | 38.0 | 2,871 | 15,526 | 85,359 |
| smol-base | c50 | 108,787 | 0 | 18.9 | 19.9 | 23.3 | 30.1 | 3,951 | 17,004 | 123,325 |
| smol-base | c75 | 163,181 | 0 | 39.9 | 46.4 | 59.5 | 80.9 | 4,501 | 19,067 | 163,145 |
| smol-base | c90 | 195,817 | 0 | 413.4 | 579.8 | 803.6 | 832.8 | 4,502 | 17,659 | 195,687 |
| smol-base | burst | 108,787 | 0 | 2030.1 | 2939.9 | 4032.5 | 4223.0 | 1,746 | 14,964 | 278,029 |
| smol-base | ladder1 | 48,875 | 0 | 27.9 | 28.5 | 31.5 | 38.1 | 2,646 | 15,678 | 83,121 |
| smol-base | ladder2 | 97,750 | 0 | 19.4 | 20.0 | 23.4 | 30.0 | 3,891 | 16,653 | 113,049 |
| smol-base | ladder3 | 146,625 | 0 | 25.1 | 27.0 | 37.0 | 46.2 | 4,501 | 18,292 | 146,592 |
| smol-base | ladder4 | 175,950 | 0 | 54.2 | 64.5 | 89.3 | 115.3 | 4,501 | 19,802 | 175,911 |
| smol-twin | idle | 1,000 | 0 | 253.6 | 262.5 | 362.1 | - | 150 | 13,710 | 30,000 |
| smol-twin | c25 | 54,835 | 0 | 24.5 | 26.3 | 30.9 | 38.0 | 2,871 | 15,559 | 85,987 |
| smol-twin | c50 | 109,670 | 0 | 18.9 | 19.9 | 23.1 | 29.9 | 3,956 | 16,988 | 123,116 |
| smol-twin | c75 | 164,505 | 0 | 40.4 | 47.8 | 60.5 | 69.4 | 4,502 | 19,114 | 164,450 |
| smol-twin | c90 | 197,406 | 0 | 414.8 | 584.2 | 798.2 | 826.6 | 4,502 | 17,702 | 197,538 |
| smol-twin | burst | 109,670 | 0 | 2038.8 | 2914.3 | 3984.4 | 4257.8 | 1,740 | 14,948 | 282,805 |
| smol-twin | ladder1 | 48,875 | 0 | 27.9 | 28.5 | 31.3 | 37.8 | 2,636 | 15,688 | 83,436 |
| smol-twin | ladder2 | 97,750 | 0 | 19.3 | 19.9 | 22.9 | 29.9 | 3,891 | 16,650 | 113,049 |
| smol-twin | ladder3 | 146,625 | 0 | 24.6 | 26.3 | 35.3 | 41.1 | 4,501 | 18,253 | 146,592 |
| smol-twin | ladder4 | 175,950 | 0 | 53.9 | 64.5 | 91.1 | 108.3 | 4,501 | 19,826 | 175,911 |
| smol-final | idle | 1,000 | 0 | 252.9 | 262.0 | 333.1 | - | 150 | 13,708 | 30,000 |
| smol-final | c25 | 86,329 | 0 | 19.4 | 19.9 | 22.7 | 29.5 | 3,551 | 16,336 | 109,994 |
| smol-final | c50 | 172,657 | 0 | 61.5 | 72.2 | 105.0 | 128.9 | 4,501 | 19,669 | 172,600 |
| smol-final | c75 | 258,986 | 0 | 261.2 | 274.3 | 334.1 | 421.8 | 4,463 | 20,250 | 261,616 |
| smol-final | c90 | 310,783 | 0 | 542.0 | 652.5 | 846.3 | 897.0 | 4,500 | 18,368 | 310,852 |
| smol-final | burst | 172,657 | 0 | 1954.3 | 2757.6 | 10244.1 | 10305.5 | 1,540 | 14,607 | 506,573 |
| smol-final | ladder1 | 48,875 | 0 | 27.8 | 28.5 | 31.2 | 37.5 | 2,621 | 15,660 | 83,913 |
| smol-final | ladder2 | 97,750 | 0 | 19.3 | 20.0 | 22.9 | 29.8 | 3,891 | 16,638 | 113,049 |
| smol-final | ladder3 | 146,625 | 0 | 25.1 | 26.6 | 36.4 | 43.8 | 4,501 | 18,256 | 146,592 |
| smol-final | ladder4 | 175,950 | 0 | 62.8 | 74.4 | 112.1 | 138.0 | 4,501 | 19,802 | 175,911 |
| monoio-base | idle | 1,000 | 0 | 254.3 | 265.0 | 344.6 | - | 150 | 13,708 | 30,000 |
| monoio-base | c25 | 56,304 | 0 | 24.5 | 26.5 | 31.0 | 38.9 | 2,826 | 15,670 | 89,095 |
| monoio-base | c50 | 112,608 | 0 | 18.8 | 19.8 | 24.2 | 39.9 | 4,181 | 17,131 | 120,542 |
| monoio-base | c75 | 168,911 | 0 | 38.8 | 42.4 | 52.8 | 62.2 | 4,502 | 19,402 | 168,836 |
| monoio-base | c90 | 202,694 | 0 | 184.3 | 190.8 | 213.2 | 237.6 | 4,502 | 19,902 | 202,581 |
| monoio-base | burst | 112,608 | 0 | 2928.6 | 4096.0 | 5189.6 | 5273.6 | 2,301 | 16,633 | 219,080 |
| monoio-base | ladder1 | 48,875 | 0 | 27.8 | 28.5 | 31.0 | 38.6 | 2,446 | 15,739 | 89,917 |
| monoio-base | ladder2 | 97,750 | 0 | 19.0 | 19.6 | 22.1 | 30.0 | 3,801 | 16,682 | 115,726 |
| monoio-base | ladder3 | 146,625 | 0 | 26.3 | 27.8 | 36.0 | 44.4 | 4,501 | 18,290 | 146,592 |
| monoio-base | ladder4 | 175,950 | 0 | 47.3 | 52.1 | 63.8 | 71.6 | 4,501 | 19,456 | 175,911 |
| monoio-twin | idle | 1,000 | 0 | 251.1 | 263.9 | 360.6 | - | 150 | 13,708 | 30,000 |
| monoio-twin | c25 | 56,018 | 0 | 24.6 | 26.5 | 30.8 | 39.2 | 2,821 | 15,680 | 88,787 |
| monoio-twin | c50 | 112,036 | 0 | 18.8 | 19.6 | 23.7 | 36.9 | 4,156 | 17,122 | 121,122 |
| monoio-twin | c75 | 168,053 | 0 | 39.2 | 42.6 | 53.1 | 62.6 | 4,501 | 19,352 | 167,979 |
| monoio-twin | c90 | 201,664 | 0 | 185.1 | 191.4 | 212.4 | 236.5 | 4,502 | 19,796 | 201,507 |
| monoio-twin | burst | 112,036 | 0 | 2887.7 | 4025.3 | 5120.0 | 5220.4 | 2,271 | 16,554 | 220,528 |
| monoio-twin | ladder1 | 48,875 | 0 | 27.8 | 28.5 | 30.8 | 37.6 | 2,461 | 15,727 | 89,369 |
| monoio-twin | ladder2 | 97,750 | 0 | 19.0 | 19.7 | 22.3 | 30.1 | 3,791 | 16,712 | 116,031 |
| monoio-twin | ladder3 | 146,625 | 0 | 26.2 | 27.7 | 36.1 | 45.7 | 4,501 | 18,301 | 146,592 |
| monoio-twin | ladder4 | 175,950 | 0 | 48.1 | 53.3 | 64.5 | 72.7 | 4,501 | 19,457 | 175,911 |
| monoio-final | idle | 1,000 | 0 | 254.4 | 264.6 | 357.8 | - | 150 | 13,708 | 30,000 |
| monoio-final | c25 | 56,133 | 0 | 24.4 | 26.3 | 30.7 | 39.0 | 2,831 | 15,644 | 88,861 |
| monoio-final | c50 | 112,266 | 0 | 18.7 | 19.7 | 22.7 | 30.5 | 3,971 | 17,161 | 126,701 |
| monoio-final | c75 | 168,399 | 0 | 26.7 | 30.9 | 40.4 | 49.8 | 4,501 | 19,434 | 168,605 |
| monoio-final | c90 | 202,079 | 0 | 77.7 | 85.2 | 105.4 | 129.7 | 4,502 | 20,010 | 201,967 |
| monoio-final | burst | 112,266 | 0 | 2920.4 | 4055.0 | 5158.9 | 5265.4 | 2,286 | 16,600 | 219,337 |
| monoio-final | ladder1 | 48,875 | 0 | 27.7 | 28.5 | 31.0 | 37.8 | 2,456 | 15,724 | 89,551 |
| monoio-final | ladder2 | 97,750 | 0 | 19.0 | 19.7 | 22.3 | 29.7 | 3,786 | 16,710 | 116,185 |
| monoio-final | ladder3 | 146,625 | 0 | 18.2 | 19.4 | 26.5 | 37.0 | 4,461 | 18,192 | 147,907 |
| monoio-final | ladder4 | 175,950 | 0 | 29.6 | 34.8 | 46.7 | 55.6 | 4,501 | 19,692 | 175,911 |
| glommio-base | idle | 1,000 | 0 | 263.7 | 273.2 | 357.2 | - | 260 | 13,706 | 17,308 |
| glommio-base | c25 | 57,157 | 0 | 22.8 | 23.6 | 28.9 | 44.3 | 4,401 | 15,539 | 58,448 |
| glommio-base | c50 | 114,315 | 0 | 34.0 | 35.9 | 43.2 | 49.9 | 4,501 | 17,302 | 114,296 |
| glommio-base | c75 | 171,472 | 0 | 288.6 | 297.0 | 314.5 | 324.2 | 4,501 | 19,666 | 171,428 |
| glommio-base | c90 | 205,767 | 0 | 397.7 | 588.8 | 796.2 | 828.4 | 4,502 | 17,735 | 205,687 |
| glommio-base | burst | 114,315 | 0 | 2116.6 | 3093.5 | 4259.8 | 4528.1 | 1,841 | 15,052 | 279,312 |
| glommio-base | ladder1 | 48,875 | 0 | 23.1 | 23.7 | 26.3 | 33.8 | 3,971 | 15,227 | 55,386 |
| glommio-base | ladder2 | 97,750 | 0 | 25.8 | 27.0 | 30.6 | 38.8 | 4,501 | 16,684 | 97,728 |
| glommio-base | ladder3 | 146,625 | 0 | 267.1 | 273.0 | 288.0 | 297.3 | 4,501 | 18,650 | 146,592 |
| glommio-base | ladder4 | 175,950 | 0 | 288.3 | 296.6 | 313.5 | 324.0 | 4,501 | 19,764 | 175,911 |
| glommio-twin | idle | 1,000 | 0 | 264.6 | 273.4 | 378.6 | - | 260 | 13,707 | 17,308 |
| glommio-twin | c25 | 57,297 | 0 | 22.8 | 23.6 | 29.1 | 46.9 | 4,416 | 15,542 | 58,537 |
| glommio-twin | c50 | 114,594 | 0 | 33.6 | 35.4 | 42.5 | 49.5 | 4,501 | 17,274 | 114,568 |
| glommio-twin | c75 | 171,891 | 0 | 287.0 | 295.4 | 311.4 | 319.5 | 4,501 | 19,720 | 171,853 |
| glommio-twin | c90 | 206,269 | 0 | 395.8 | 581.4 | 787.2 | 820.2 | 4,502 | 17,766 | 206,177 |
| glommio-twin | burst | 114,594 | 0 | 2121.7 | 3121.2 | 4231.2 | 4444.2 | 1,840 | 15,042 | 280,063 |
| glommio-twin | ladder1 | 48,875 | 0 | 23.0 | 23.6 | 26.2 | 33.8 | 3,961 | 15,224 | 55,526 |
| glommio-twin | ladder2 | 97,750 | 0 | 25.7 | 27.0 | 30.9 | 39.5 | 4,501 | 16,686 | 97,728 |
| glommio-twin | ladder3 | 146,625 | 0 | 262.3 | 267.6 | 282.8 | 293.1 | 4,501 | 18,632 | 146,592 |
| glommio-twin | ladder4 | 175,950 | 0 | 286.6 | 295.2 | 313.0 | 323.1 | 4,501 | 19,774 | 175,911 |
| glommio-final | idle | 1,000 | 0 | 265.5 | 276.2 | 381.7 | - | 270 | 13,705 | 16,667 |
| glommio-final | c25 | 57,501 | 0 | 21.9 | 22.6 | 25.3 | 33.0 | 4,501 | 15,482 | 57,488 |
| glommio-final | c50 | 115,001 | 0 | 34.1 | 36.1 | 43.4 | 50.8 | 4,501 | 17,278 | 114,975 |
| glommio-final | c75 | 172,502 | 0 | 290.0 | 298.8 | 315.1 | 324.1 | 4,501 | 19,687 | 172,535 |
| glommio-final | c90 | 207,003 | 0 | 398.8 | 588.8 | 797.2 | 826.9 | 4,503 | 17,735 | 206,865 |
| glommio-final | burst | 115,001 | 0 | 2089.0 | 3049.5 | 4255.7 | 4472.8 | 1,846 | 15,048 | 284,457 |
| glommio-final | ladder1 | 48,875 | 0 | 22.3 | 23.6 | 77.0 | 214.7 | 4,501 | 15,212 | 48,864 |
| glommio-final | ladder2 | 97,750 | 0 | 25.8 | 27.0 | 30.6 | 39.0 | 4,501 | 16,683 | 97,728 |
| glommio-final | ladder3 | 146,625 | 0 | 266.8 | 272.4 | 286.0 | 295.2 | 4,501 | 18,638 | 146,592 |
| glommio-final | ladder4 | 175,950 | 0 | 287.7 | 296.4 | 314.6 | 323.8 | 4,502 | 19,754 | 175,872 |
| compio-base | idle | 1,000 | 0 | 249.0 | 263.4 | 362.2 | - | 150 | 13,708 | 30,000 |
| compio-base | c25 | 53,640 | 0 | 26.2 | 27.2 | 30.7 | 39.1 | 2,801 | 15,686 | 86,146 |
| compio-base | c50 | 107,281 | 0 | 19.0 | 19.9 | 23.7 | 34.8 | 4,106 | 16,998 | 116,974 |
| compio-base | c75 | 160,921 | 0 | 38.8 | 42.2 | 52.8 | 61.6 | 4,501 | 19,136 | 160,885 |
| compio-base | c90 | 193,105 | 0 | 126.6 | 139.6 | 168.7 | 186.1 | 4,501 | 19,628 | 193,062 |
| compio-base | burst | 107,281 | 0 | 2956.3 | 4085.8 | 5208.1 | 5302.3 | 2,306 | 16,568 | 208,376 |
| compio-base | ladder1 | 48,875 | 0 | 27.7 | 28.4 | 30.7 | 37.8 | 2,501 | 15,711 | 87,940 |
| compio-base | ladder2 | 97,750 | 0 | 19.1 | 19.8 | 22.5 | 30.6 | 3,831 | 16,702 | 114,821 |
| compio-base | ladder3 | 146,625 | 0 | 28.5 | 31.3 | 39.2 | 48.6 | 4,501 | 18,306 | 146,592 |
| compio-base | ladder4 | 175,950 | 0 | 60.9 | 67.6 | 80.5 | 88.4 | 4,501 | 19,372 | 175,911 |
| compio-twin | idle | 1,000 | 0 | 255.8 | 266.5 | 354.4 | - | 160 | 13,705 | 28,125 |
| compio-twin | c25 | 52,448 | 0 | 26.5 | 27.4 | 30.8 | 39.4 | 2,786 | 15,684 | 85,362 |
| compio-twin | c50 | 104,897 | 0 | 19.1 | 19.9 | 23.8 | 34.8 | 4,106 | 16,915 | 115,249 |
| compio-twin | c75 | 157,345 | 0 | 37.1 | 40.5 | 50.1 | 59.8 | 4,501 | 18,878 | 157,293 |
| compio-twin | c90 | 188,814 | 0 | 104.2 | 115.3 | 143.4 | 157.2 | 4,501 | 19,566 | 188,751 |
| compio-twin | burst | 104,897 | 0 | 2902.0 | 4021.2 | 5126.1 | 5212.2 | 2,276 | 16,511 | 208,017 |
| compio-twin | ladder1 | 48,875 | 0 | 27.7 | 28.4 | 31.0 | 38.5 | 2,491 | 15,703 | 88,294 |
| compio-twin | ladder2 | 97,750 | 0 | 19.1 | 19.8 | 22.6 | 30.5 | 3,856 | 16,700 | 114,076 |
| compio-twin | ladder3 | 146,625 | 0 | 28.7 | 31.6 | 39.4 | 48.3 | 4,501 | 18,298 | 146,592 |
| compio-twin | ladder4 | 175,950 | 0 | 62.0 | 68.6 | 81.7 | 90.1 | 4,501 | 19,387 | 175,911 |
| compio-final | idle | 1,000 | 0 | 255.4 | 267.3 | 376.8 | - | 150 | 13,708 | 30,000 |
| compio-final | c25 | 54,036 | 0 | 25.7 | 27.0 | 31.0 | 39.6 | 2,821 | 15,648 | 86,306 |
| compio-final | c50 | 108,071 | 0 | 18.9 | 19.9 | 24.3 | 38.4 | 4,146 | 16,993 | 117,297 |
| compio-final | c75 | 162,107 | 0 | 41.1 | 44.8 | 56.3 | 64.7 | 4,501 | 19,304 | 162,070 |
| compio-final | c90 | 194,528 | 0 | 193.3 | 200.7 | 226.4 | 251.8 | 4,502 | 19,538 | 194,593 |
| compio-final | burst | 108,071 | 0 | 2907.1 | 4025.3 | 5118.0 | 5228.5 | 2,276 | 16,396 | 212,946 |
| compio-final | ladder1 | 48,875 | 0 | 27.8 | 28.4 | 31.1 | 38.9 | 2,501 | 15,706 | 87,940 |
| compio-final | ladder2 | 97,750 | 0 | 19.2 | 19.8 | 22.5 | 30.7 | 3,876 | 16,696 | 113,487 |
| compio-final | ladder3 | 146,625 | 0 | 30.5 | 33.6 | 41.5 | 50.8 | 4,501 | 18,304 | 146,592 |
| compio-final | ladder4 | 175,950 | 0 | 61.0 | 67.7 | 81.0 | 88.9 | 4,501 | 19,380 | 175,911 |
| mini-knob | idle | 1,000 | 0 | 247.7 | 257.9 | 341.5 | - | 140 | 13,708 | 32,143 |
| mini-knob | c25 | 57,000 | 0 | 24.8 | 26.6 | 31.6 | 44.6 | 2,761 | 15,747 | 93,021 |
| mini-knob | c50 | 113,999 | 0 | 18.4 | 19.1 | 22.3 | 32.9 | 3,841 | 17,150 | 133,749 |
| mini-knob | c75 | 170,999 | 0 | 24.0 | 29.6 | 39.0 | 47.7 | 4,492 | 19,466 | 171,494 |
| mini-knob | c90 | 205,198 | 0 | 42.6 | 49.4 | 77.4 | 97.5 | 4,502 | 20,674 | 205,084 |
| mini-knob | burst | 113,999 | 0 | 2193.4 | 3206.1 | 4347.9 | 4526.1 | 1,880 | 15,116 | 275,462 |
| mini-knob | ladder1 | 48,875 | 0 | 28.0 | 28.7 | 30.9 | 37.8 | 2,316 | 15,760 | 94,965 |
| mini-knob | ladder2 | 97,750 | 0 | 18.5 | 19.1 | 21.6 | 28.6 | 3,551 | 16,632 | 123,874 |
| mini-knob | ladder3 | 146,625 | 0 | 18.0 | 19.0 | 25.5 | 40.1 | 4,382 | 18,204 | 150,590 |
| mini-knob | ladder4 | 175,950 | 0 | 23.4 | 29.3 | 41.5 | 50.3 | 4,491 | 19,689 | 176,303 |
| null | idle | 1,000 | 0 | 246.8 | 260.4 | 352.6 | - | 130 | 13,707 | 34,615 |
| null | c25 | 53,036 | 0 | 27.2 | 27.8 | 30.6 | 37.3 | 2,501 | 15,934 | 95,242 |
| null | c50 | 106,073 | 0 | 18.4 | 19.0 | 21.6 | 28.3 | 3,676 | 16,910 | 129,975 |
| null | c75 | 159,109 | 0 | 18.2 | 19.1 | 26.0 | 40.6 | 4,396 | 18,785 | 161,751 |
| null | c90 | 190,931 | 0 | 19.5 | 23.7 | 37.1 | 47.2 | 4,482 | 20,392 | 191,719 |
| null | burst | 106,073 | 0 | 3065.9 | 4233.2 | 5392.4 | 5503.0 | 2,402 | 16,898 | 198,846 |
| null | ladder1 | 48,875 | 0 | 28.2 | 29.0 | 31.2 | 36.9 | 2,226 | 15,805 | 98,804 |
| null | ladder2 | 97,750 | 0 | 18.6 | 19.1 | 21.6 | 28.3 | 3,456 | 16,644 | 127,279 |
| null | ladder3 | 146,625 | 0 | 17.9 | 18.8 | 24.7 | 42.1 | 4,316 | 18,198 | 152,876 |
| null | ladder4 | 175,950 | 0 | 19.8 | 23.3 | 34.6 | 44.8 | 4,457 | 19,836 | 177,648 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 175,950 ops/s (server CPU 4,502 ms, generator CPU 18,306 ms, 176,244 ops per server CPU s)
- tokio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,248 ms, 175,911 ops per server CPU s)
- tokio-final: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,178 ms, 175,911 ops per server CPU s)
- smol-base: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,780 ms, 175,852 ops per server CPU s)
- smol-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,780 ms, 175,872 ops per server CPU s)
- smol-final: 171,257 ops/s (server CPU 4,501 ms, generator CPU 19,597 ms, 171,218 ops per server CPU s)
- monoio-base: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,456 ms, 175,911 ops per server CPU s)
- monoio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,457 ms, 175,911 ops per server CPU s)
- monoio-final: 175,950 ops/s (server CPU 4,502 ms, generator CPU 19,781 ms, 175,911 ops per server CPU s)
- glommio-base: 114,315 ops/s (server CPU 4,501 ms, generator CPU 17,302 ms, 114,296 ops per server CPU s)
- glommio-twin: 114,594 ops/s (server CPU 4,501 ms, generator CPU 17,274 ms, 114,568 ops per server CPU s)
- glommio-final: 115,001 ops/s (server CPU 4,501 ms, generator CPU 17,278 ms, 114,975 ops per server CPU s)
- compio-base: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,352 ms, 175,911 ops per server CPU s)
- compio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,387 ms, 175,911 ops per server CPU s)
- compio-final: 175,950 ops/s (server CPU 4,501 ms, generator CPU 19,376 ms, 175,891 ops per server CPU s)
- mini-knob: 198,565 ops/s (server CPU 4,498 ms, generator CPU 20,624 ms, 198,653 ops per server CPU s)
- null: 190,931 ops/s (server CPU 4,482 ms, generator CPU 20,392 ms, 191,719 ops per server CPU s)

Pairs, Holm over 30 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 1.00x | 0.965 to 1.023 | 1 | 4,501 / 4,503 | 20,438 / 19,862 | 205,460 / 206,135 | could not tell |
| smol-final over smol-base | 1.59x | 1.561 to 1.697 | 0.0015 | 4,500 / 4,502 | 18,368 / 17,659 | 310,852 / 195,687 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 1.00x | 0.979 to 1.025 | 1 | 4,502 / 4,502 | 20,010 / 19,902 | 201,967 / 202,581 | could not tell |
| glommio-final over glommio-base | 1.01x | 0.990 to 1.056 | 1 | 4,503 / 4,502 | 17,735 / 17,735 | 206,865 / 205,687 | could not tell |
| compio-final over compio-base | 1.01x | 0.992 to 1.027 | 1 | 4,502 / 4,501 | 19,538 / 19,628 | 194,593 / 193,062 | could not tell |
| tokio-base over smol-base | 1.05x | 1.033 to 1.096 | 0.0015 | 4,503 / 4,502 | 19,862 / 17,659 | 206,135 / 195,687 | could not tell |
| tokio-base over monoio-base | 1.02x | 1.002 to 1.057 | 0.031 | 4,503 / 4,502 | 19,862 / 19,902 | 206,135 / 202,581 | could not tell |
| tokio-base over glommio-base | 1.00x | 0.982 to 1.035 | 1 | 4,503 / 4,502 | 19,862 / 17,735 | 206,135 / 205,687 | could not tell |
| tokio-base over compio-base | 1.07x | 1.051 to 1.104 | 0.0015 | 4,503 / 4,501 | 19,862 / 19,628 | 206,135 / 193,062 | could not tell |
| smol-base over monoio-base | 0.97x | 0.934 to 0.995 | 0.17 | 4,502 / 4,502 | 17,659 / 19,902 | 195,687 / 202,581 | could not tell |
| smol-base over glommio-base | 0.95x | 0.919 to 0.966 | 0.0018 | 4,502 / 4,502 | 17,659 / 17,735 | 195,687 / 205,687 | could not tell |
| smol-base over compio-base | 1.01x | 0.979 to 1.035 | 1 | 4,502 / 4,501 | 17,659 / 19,628 | 195,687 / 193,062 | could not tell |
| monoio-base over glommio-base | 0.99x | 0.960 to 0.994 | 0.1 | 4,502 / 4,502 | 19,902 / 17,735 | 202,581 / 205,687 | could not tell |
| monoio-base over compio-base | 1.05x | 1.023 to 1.064 | 0.004 | 4,502 / 4,501 | 19,902 / 19,628 | 202,581 / 193,062 | could not tell |
| glommio-base over compio-base | 1.07x | 1.053 to 1.082 | 0.0015 | 4,502 / 4,501 | 17,735 / 19,628 | 205,687 / 193,062 | could not tell |
| tokio-final over smol-final | 0.66x | 0.622 to 0.678 | 0.0015 | 4,501 / 4,500 | 20,438 / 18,368 | 205,460 / 310,852 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 1.02x | 0.996 to 1.049 | 1 | 4,501 / 4,502 | 20,438 / 20,010 | 205,460 / 201,967 | could not tell |
| tokio-final over glommio-final | 0.99x | 0.946 to 1.022 | 1 | 4,501 / 4,503 | 20,438 / 17,735 | 205,460 / 206,865 | could not tell |
| tokio-final over compio-final | 1.06x | 1.037 to 1.086 | 0.0015 | 4,501 / 4,502 | 20,438 / 19,538 | 205,460 / 194,593 | could not tell |
| tokio-final over mini-knob | 1.00x | 0.971 to 1.027 | 1 | 4,501 / 4,502 | 20,438 / 20,674 | 205,460 / 205,084 | could not tell |
| smol-final over monoio-final | 1.54x | 1.513 to 1.632 | 0.0015 | 4,500 / 4,502 | 18,368 / 20,010 | 310,852 / 201,967 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 1.50x | 1.431 to 1.596 | 0.0015 | 4,500 / 4,503 | 18,368 / 17,735 | 310,852 / 206,865 | could not tell; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 1.60x | 1.573 to 1.700 | 0.0015 | 4,500 / 4,502 | 18,368 / 19,538 | 310,852 / 194,593 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 1.51x | 1.469 to 1.605 | 0.0015 | 4,500 / 4,502 | 18,368 / 20,674 | 310,852 / 205,084 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 0.98x | 0.930 to 0.995 | 0.055 | 4,502 / 4,503 | 20,010 / 17,735 | 201,967 / 206,865 | could not tell |
| monoio-final over compio-final | 1.04x | 1.019 to 1.058 | 0.0018 | 4,502 / 4,502 | 20,010 / 19,538 | 201,967 / 194,593 | could not tell |
| monoio-final over mini-knob | 0.98x | 0.949 to 1.003 | 0.32 | 4,502 / 4,502 | 20,010 / 20,674 | 201,967 / 205,084 | could not tell |
| glommio-final over compio-final | 1.06x | 1.044 to 1.119 | 0.0015 | 4,503 / 4,502 | 17,735 / 19,538 | 206,865 / 194,593 | could not tell |
| glommio-final over mini-knob | 1.01x | 0.980 to 1.060 | 1 | 4,503 / 4,502 | 17,735 / 20,674 | 206,865 / 205,084 | could not tell |
| compio-final over mini-knob | 0.95x | 0.913 to 0.963 | 0.0015 | 4,502 / 4,502 | 19,538 / 20,674 | 194,593 / 205,084 | could not tell |

# Both hosts

## echo4kr

CPU figures at c90: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 0.996 (0.986 to 1.009) | 0.996 (0.965 to 1.023) | 4,502 / 4,502; 4,501 / 4,503 | 20,290 / 20,224; 20,438 / 19,862 | 192,008 / 193,082; 205,460 / 206,135 | could not tell |
| smol-final over smol-base | 1.607 (1.549 to 1.626) | 1.587 (1.561 to 1.697) | 4,500 / 4,502; 4,500 / 4,502 | 18,632 / 17,430; 18,368 / 17,659 | 278,693 / 173,311; 310,852 / 195,687 | smol-final: win, 1.59x; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 1.003 (0.986 to 1.014) | 0.997 (0.979 to 1.025) | 4,502 / 4,502; 4,502 / 4,502 | 19,739 / 19,356; 20,010 / 19,902 | 193,263 / 192,691; 201,967 / 202,581 | could not tell |
| glommio-final over glommio-base | 1.003 (0.998 to 1.012) | 1.006 (0.990 to 1.056) | 4,502 / 4,502; 4,503 / 4,502 | 17,540 / 17,596; 17,735 / 17,735 | 193,134 / 192,511; 206,865 / 205,687 | could not tell |
| compio-final over compio-base | 1.019 (1.009 to 1.028) | 1.007 (0.992 to 1.027) | 4,502 / 4,502; 4,502 / 4,501 | 19,224 / 19,206; 19,538 / 19,628 | 184,493 / 180,905; 194,593 / 193,062 | could not tell |
| tokio-base over smol-base | 1.112 (1.073 to 1.124) | 1.053 (1.033 to 1.096) | 4,502 / 4,502; 4,503 / 4,502 | 20,224 / 17,430; 19,862 / 17,659 | 193,082 / 173,311; 206,135 / 195,687 | could not tell |
| tokio-base over monoio-base | 1.000 (0.989 to 1.013) | 1.018 (1.002 to 1.057) | 4,502 / 4,502; 4,503 / 4,502 | 20,224 / 19,356; 19,862 / 19,902 | 193,082 / 192,691; 206,135 / 202,581 | could not tell |
| tokio-base over glommio-base | 1.001 (0.992 to 1.012) | 1.002 (0.982 to 1.035) | 4,502 / 4,502; 4,503 / 4,502 | 20,224 / 17,596; 19,862 / 17,735 | 193,082 / 192,511; 206,135 / 205,687 | could not tell |
| tokio-base over compio-base | 1.065 (1.055 to 1.075) | 1.068 (1.051 to 1.104) | 4,502 / 4,502; 4,503 / 4,501 | 20,224 / 19,206; 19,862 / 19,628 | 193,082 / 180,905; 206,135 / 193,062 | could not tell |
| smol-base over monoio-base | 0.900 (0.891 to 0.930) | 0.966 (0.934 to 0.995) | 4,502 / 4,502; 4,502 / 4,502 | 17,430 / 19,356; 17,659 / 19,902 | 173,311 / 192,691; 195,687 / 202,581 | could not tell |
| smol-base over glommio-base | 0.901 (0.895 to 0.931) | 0.952 (0.919 to 0.966) | 4,502 / 4,502; 4,502 / 4,502 | 17,430 / 17,596; 17,659 / 17,735 | 173,311 / 192,511; 195,687 / 205,687 | could not tell |
| smol-base over compio-base | 0.958 (0.950 to 0.991) | 1.014 (0.979 to 1.035) | 4,502 / 4,502; 4,502 / 4,501 | 17,430 / 19,206; 17,659 / 19,628 | 173,311 / 180,905; 195,687 / 193,062 | could not tell |
| monoio-base over glommio-base | 1.001 (0.991 to 1.009) | 0.985 (0.960 to 0.994) | 4,502 / 4,502; 4,502 / 4,502 | 19,356 / 17,596; 19,902 / 17,735 | 192,691 / 192,511; 202,581 / 205,687 | could not tell |
| monoio-base over compio-base | 1.065 (1.054 to 1.073) | 1.050 (1.023 to 1.064) | 4,502 / 4,502; 4,502 / 4,501 | 19,356 / 19,206; 19,902 / 19,628 | 192,691 / 180,905; 202,581 / 193,062 | could not tell |
| glommio-base over compio-base | 1.064 (1.056 to 1.070) | 1.066 (1.053 to 1.082) | 4,502 / 4,502; 4,502 / 4,501 | 17,596 / 19,206; 17,735 / 19,628 | 192,511 / 180,905; 205,687 / 193,062 | could not tell |
| tokio-final over smol-final | 0.689 (0.681 to 0.703) | 0.661 (0.622 to 0.678) | 4,502 / 4,500; 4,501 / 4,500 | 20,290 / 18,632; 20,438 / 18,368 | 192,008 / 278,693; 205,460 / 310,852 | smol-final: win, 1.45x; TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 0.994 (0.986 to 1.011) | 1.017 (0.996 to 1.049) | 4,502 / 4,502; 4,501 / 4,502 | 20,290 / 19,739; 20,438 / 20,010 | 192,008 / 193,263; 205,460 / 201,967 | could not tell |
| tokio-final over glommio-final | 0.994 (0.986 to 1.004) | 0.993 (0.946 to 1.022) | 4,502 / 4,502; 4,501 / 4,503 | 20,290 / 17,540; 20,438 / 17,735 | 192,008 / 193,134; 205,460 / 206,865 | could not tell |
| tokio-final over compio-final | 1.041 (1.032 to 1.054) | 1.056 (1.037 to 1.086) | 4,502 / 4,502; 4,501 / 4,502 | 20,290 / 19,224; 20,438 / 19,538 | 192,008 / 184,493; 205,460 / 194,593 | could not tell |
| tokio-final over mini-knob | 1.003 (0.996 to 1.011) | 1.001 (0.971 to 1.027) | 4,502 / 4,502; 4,501 / 4,502 | 20,290 / 20,316; 20,438 / 20,674 | 192,008 / 191,569; 205,460 / 205,084 | could not tell |
| smol-final over monoio-final | 1.442 (1.414 to 1.467) | 1.538 (1.513 to 1.632) | 4,500 / 4,502; 4,500 / 4,502 | 18,632 / 19,739; 18,368 / 20,010 | 278,693 / 193,263; 310,852 / 201,967 | smol-final: win, 1.44x; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 1.443 (1.414 to 1.459) | 1.501 (1.431 to 1.596) | 4,500 / 4,502; 4,500 / 4,503 | 18,632 / 17,540; 18,368 / 17,735 | 278,693 / 193,134; 310,852 / 206,865 | could not tell; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 1.511 (1.482 to 1.532) | 1.598 (1.573 to 1.700) | 4,500 / 4,502; 4,500 / 4,502 | 18,632 / 19,224; 18,368 / 19,538 | 278,693 / 184,493; 310,852 / 194,593 | smol-final: win, 1.51x; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 1.455 (1.428 to 1.471) | 1.515 (1.469 to 1.605) | 4,500 / 4,502; 4,500 / 4,502 | 18,632 / 20,316; 18,368 / 20,674 | 278,693 / 191,569; 310,852 / 205,084 | smol-final: win, 1.45x; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 1.001 (0.984 to 1.008) | 0.976 (0.930 to 0.995) | 4,502 / 4,502; 4,502 / 4,503 | 19,739 / 17,540; 20,010 / 17,735 | 193,263 / 193,134; 201,967 / 206,865 | could not tell |
| monoio-final over compio-final | 1.048 (1.032 to 1.058) | 1.039 (1.019 to 1.058) | 4,502 / 4,502; 4,502 / 4,502 | 19,739 / 19,224; 20,010 / 19,538 | 193,263 / 184,493; 201,967 / 194,593 | could not tell |
| monoio-final over mini-knob | 1.009 (0.994 to 1.015) | 0.985 (0.949 to 1.003) | 4,502 / 4,502; 4,502 / 4,502 | 19,739 / 20,316; 20,010 / 20,674 | 193,263 / 191,569; 201,967 / 205,084 | could not tell |
| glommio-final over compio-final | 1.047 (1.038 to 1.059) | 1.064 (1.044 to 1.119) | 4,502 / 4,502; 4,503 / 4,502 | 17,540 / 19,224; 17,735 / 19,538 | 193,134 / 184,493; 206,865 / 194,593 | could not tell |
| glommio-final over mini-knob | 1.008 (1.002 to 1.016) | 1.009 (0.980 to 1.060) | 4,502 / 4,502; 4,503 / 4,502 | 17,540 / 20,316; 17,735 / 20,674 | 193,134 / 191,569; 206,865 / 205,084 | could not tell |
| compio-final over mini-knob | 0.963 (0.954 to 0.971) | 0.948 (0.913 to 0.963) | 4,502 / 4,502; 4,502 / 4,502 | 19,224 / 20,316; 19,538 / 20,674 | 184,493 / 191,569; 194,593 / 205,084 | could not tell |


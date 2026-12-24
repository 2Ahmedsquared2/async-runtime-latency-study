# Throughput, host file art2-rtput-1798061130-29820/host-0/host-0.jsonl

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
| tokio-base | 20 | 0 | 221,431 | 220,632 to 223,136 | 3,502 | 13,923 | 221,336 |
| tokio-twin | 20 | 0 | 222,190 | 220,621 to 223,005 | 3,502 | 13,900 | 222,063 |
| tokio-nagle | 20 | 0 | 338,043 | 336,875 to 339,378 | 3,499 | 14,670 | 338,091 |
| smol-base | 20 | 0 | 207,483 | 201,389 to 213,057 | 3,501 | 13,743 | 207,719 |
| smol-twin | 20 | 0 | 205,601 | 201,419 to 209,574 | 3,501 | 13,864 | 205,543 |
| smol-final | 20 | 0 | 318,159 | 316,160 to 319,777 | 3,499 | 14,456 | 318,204 |
| smol-nagle | 20 | 0 | 321,150 | 317,688 to 325,560 | 3,500 | 14,348 | 320,907 |
| smol-pin | 20 | 0 | 204,244 | 200,227 to 211,293 | 3,501 | 13,830 | 204,157 |
| glommio-base | 20 | 0 | 220,589 | 219,779 to 221,571 | 3,502 | 13,688 | 220,563 |
| glommio-twin | 20 | 0 | 221,255 | 219,886 to 221,478 | 3,502 | 13,680 | 221,129 |
| glommio-nagle | 20 | 0 | 382,225 | 379,464 to 384,725 | 3,499 | 13,834 | 381,843 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.003, interval 0.993 to 1.009
Twin floor, smol-twin over smol-base: ratio 0.991, interval 0.953 to 1.026
Twin floor, glommio-twin over glommio-base: ratio 1.003, interval 0.996 to 1.007
Floor used: 1.049

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 268.5 | 326.0 | 451.5 | - | 150 | 13,707 | 30,000 |
| tokio-base | c25 | 55,358 | 0 | 25.1 | 26.5 | 34.2 | 48.2 | 2,771 | 15,666 | 90,187 |
| tokio-base | c50 | 110,716 | 0 | 18.6 | 19.5 | 24.7 | 34.7 | 3,891 | 17,080 | 128,429 |
| tokio-base | c75 | 166,073 | 0 | 21.4 | 28.2 | 40.4 | 47.9 | 4,497 | 18,510 | 166,324 |
| tokio-base | c90 | 199,288 | 0 | 62.5 | 79.3 | 208.4 | 261.1 | 4,504 | 20,494 | 199,174 |
| tokio-base | burst | 110,716 | 0 | 2171.9 | 3119.1 | 4296.7 | 4493.3 | 1,836 | 15,045 | 272,420 |
| tokio-base | ladder1 | 48,875 | 0 | 27.6 | 28.4 | 33.3 | 48.3 | 2,381 | 15,666 | 92,372 |
| tokio-base | ladder2 | 97,750 | 0 | 18.9 | 19.6 | 24.7 | 30.8 | 3,711 | 16,680 | 118,533 |
| tokio-base | ladder3 | 146,625 | 0 | 18.3 | 19.5 | 30.2 | 41.8 | 4,431 | 18,220 | 148,908 |
| tokio-base | ladder4 | 175,950 | 0 | 25.5 | 30.6 | 48.5 | 59.4 | 4,501 | 18,342 | 175,911 |
| tokio-base | burst-common | 97,750 | 0 | 1941.5 | 2759.7 | 3766.3 | 3977.2 | 1,595 | 14,838 | 275,784 |
| tokio-twin | idle | 1,000 | 0 | 269.8 | 322.9 | 446.7 | - | 150 | 13,706 | 30,000 |
| tokio-twin | c25 | 55,547 | 0 | 25.0 | 26.5 | 34.3 | 48.5 | 2,771 | 15,664 | 90,169 |
| tokio-twin | c50 | 111,095 | 0 | 18.6 | 19.5 | 24.7 | 36.1 | 3,891 | 17,084 | 128,361 |
| tokio-twin | c75 | 166,642 | 0 | 21.5 | 28.4 | 40.7 | 48.8 | 4,501 | 18,512 | 166,586 |
| tokio-twin | c90 | 199,971 | 0 | 66.9 | 84.4 | 201.2 | 258.2 | 4,502 | 20,502 | 199,860 |
| tokio-twin | burst | 111,095 | 0 | 2193.4 | 3162.1 | 4304.9 | 4505.6 | 1,835 | 15,048 | 271,047 |
| tokio-twin | ladder1 | 48,875 | 0 | 27.6 | 28.3 | 33.3 | 47.6 | 2,381 | 15,654 | 92,372 |
| tokio-twin | ladder2 | 97,750 | 0 | 18.8 | 19.5 | 24.6 | 31.0 | 3,716 | 16,676 | 118,373 |
| tokio-twin | ladder3 | 146,625 | 0 | 18.3 | 19.5 | 30.2 | 41.7 | 4,431 | 18,210 | 148,908 |
| tokio-twin | ladder4 | 175,950 | 0 | 24.2 | 30.3 | 46.9 | 57.1 | 4,501 | 18,351 | 175,911 |
| tokio-twin | burst-common | 97,750 | 0 | 1941.5 | 2730.0 | 3723.3 | 3943.4 | 1,575 | 14,820 | 279,286 |
| tokio-nagle | idle | 1,000 | 0 | 270.2 | 324.1 | 472.8 | - | 155 | 13,707 | 29,062 |
| tokio-nagle | c25 | 84,511 | 0 | 19.2 | 19.7 | 24.5 | 30.0 | 3,251 | 16,308 | 117,058 |
| tokio-nagle | c50 | 169,021 | 0 | 22.4 | 29.4 | 43.0 | 52.1 | 4,501 | 18,294 | 169,136 |
| tokio-nagle | c75 | 253,532 | 0 | 262.5 | 263.6 | 268.9 | 281.2 | 4,285 | 20,414 | 265,784 |
| tokio-nagle | c90 | 304,238 | 0 | 220.7 | 221.2 | 224.3 | 229.2 | 4,449 | 21,426 | 307,826 |
| tokio-nagle | burst | 169,021 | 0 | 1929.2 | 2760.7 | 10260.5 | 10342.4 | 1,519 | 14,556 | 501,466 |
| tokio-nagle | ladder1 | 48,875 | 0 | 27.6 | 28.3 | 33.2 | 48.0 | 2,376 | 15,654 | 92,566 |
| tokio-nagle | ladder2 | 97,750 | 0 | 18.9 | 19.6 | 24.7 | 31.3 | 3,721 | 16,673 | 118,214 |
| tokio-nagle | ladder3 | 146,625 | 0 | 18.5 | 19.7 | 31.0 | 42.0 | 4,441 | 18,252 | 148,573 |
| tokio-nagle | ladder4 | 175,950 | 0 | 27.8 | 33.0 | 51.3 | 63.9 | 4,501 | 18,536 | 175,911 |
| tokio-nagle | burst-common | 97,750 | 0 | 10092.5 | 10174.5 | 10330.1 | 50708.5 | 866 | 14,093 | 507,950 |
| smol-base | idle | 1,000 | 0 | 264.3 | 317.7 | 420.4 | - | 160 | 13,708 | 28,125 |
| smol-base | c25 | 51,871 | 0 | 25.7 | 27.1 | 33.1 | 42.0 | 2,851 | 15,514 | 82,011 |
| smol-base | c50 | 103,741 | 0 | 19.3 | 20.3 | 25.5 | 31.3 | 4,001 | 16,876 | 116,949 |
| smol-base | c75 | 155,612 | 0 | 39.9 | 46.6 | 67.4 | 80.9 | 4,502 | 18,711 | 155,560 |
| smol-base | c90 | 186,734 | 0 | 424.6 | 601.6 | 842.8 | 879.1 | 4,502 | 17,634 | 186,798 |
| smol-base | burst | 103,741 | 0 | 2058.8 | 2885.6 | 3916.8 | 4187.1 | 1,695 | 14,882 | 276,551 |
| smol-base | ladder1 | 48,875 | 0 | 27.5 | 28.3 | 33.8 | 42.8 | 2,681 | 15,572 | 82,035 |
| smol-base | ladder2 | 97,750 | 0 | 19.6 | 20.4 | 25.7 | 31.5 | 3,921 | 16,703 | 112,184 |
| smol-base | ladder3 | 146,625 | 0 | 28.0 | 32.0 | 45.1 | 55.5 | 4,501 | 18,311 | 146,592 |
| smol-base | ladder4 | 175,950 | 0 | 363.4 | 519.7 | 722.7 | 771.8 | 4,502 | 18,018 | 175,891 |
| smol-base | burst-common | 97,750 | 0 | 1976.8 | 2760.7 | 3746.8 | 3970.0 | 1,606 | 14,815 | 273,980 |
| smol-twin | idle | 1,000 | 0 | 266.0 | 322.2 | 442.4 | - | 160 | 13,708 | 28,125 |
| smol-twin | c25 | 51,400 | 0 | 26.1 | 27.4 | 33.2 | 42.3 | 2,841 | 15,516 | 81,817 |
| smol-twin | c50 | 102,801 | 0 | 19.3 | 20.3 | 25.5 | 30.9 | 3,951 | 16,850 | 117,168 |
| smol-twin | c75 | 154,201 | 0 | 34.8 | 39.4 | 60.3 | 71.8 | 4,502 | 18,572 | 154,150 |
| smol-twin | c90 | 185,041 | 0 | 408.2 | 578.8 | 804.1 | 854.0 | 4,502 | 17,708 | 184,877 |
| smol-twin | burst | 102,801 | 0 | 2077.2 | 2916.4 | 3940.4 | 4140.0 | 1,675 | 14,880 | 273,989 |
| smol-twin | ladder1 | 48,875 | 0 | 27.6 | 28.3 | 33.8 | 42.9 | 2,681 | 15,590 | 82,035 |
| smol-twin | ladder2 | 97,750 | 0 | 19.6 | 20.5 | 25.6 | 30.8 | 3,921 | 16,695 | 112,184 |
| smol-twin | ladder3 | 146,625 | 0 | 27.6 | 31.7 | 44.4 | 54.2 | 4,501 | 18,276 | 146,592 |
| smol-twin | ladder4 | 175,950 | 0 | 104.1 | 254.3 | 695.3 | 748.0 | 4,502 | 19,112 | 175,872 |
| smol-twin | burst-common | 97,750 | 0 | 1991.7 | 2750.5 | 3765.2 | 3974.1 | 1,605 | 14,804 | 274,065 |
| smol-final | idle | 1,000 | 0 | 263.7 | 320.8 | 440.7 | - | 160 | 13,708 | 28,125 |
| smol-final | c25 | 79,540 | 0 | 19.9 | 20.4 | 25.5 | 30.4 | 3,381 | 16,164 | 105,663 |
| smol-final | c50 | 159,079 | 0 | 49.7 | 57.3 | 84.6 | 102.8 | 4,501 | 18,913 | 159,321 |
| smol-final | c75 | 238,619 | 0 | 278.5 | 280.3 | 287.7 | 302.8 | 4,395 | 20,592 | 244,517 |
| smol-final | c90 | 286,343 | 0 | 463.4 | 678.7 | 833.0 | 886.0 | 4,499 | 18,521 | 286,403 |
| smol-final | burst | 159,079 | 0 | 1821.2 | 2576.4 | 10272.8 | 10346.5 | 1,439 | 14,488 | 498,076 |
| smol-final | ladder1 | 48,875 | 0 | 27.4 | 28.2 | 33.8 | 42.9 | 2,681 | 15,560 | 82,035 |
| smol-final | ladder2 | 97,750 | 0 | 19.6 | 20.4 | 25.6 | 30.9 | 3,931 | 16,690 | 111,899 |
| smol-final | ladder3 | 146,625 | 0 | 28.7 | 32.4 | 44.8 | 54.0 | 4,501 | 18,290 | 146,592 |
| smol-final | ladder4 | 175,950 | 0 | 378.4 | 378.9 | 388.9 | 397.7 | 4,084 | 19,650 | 193,872 |
| smol-final | burst-common | 97,750 | 0 | 10219.5 | 10281.0 | 10383.4 | 48562.2 | 869 | 14,066 | 506,185 |
| smol-nagle | idle | 1,000 | 0 | 255.8 | 320.6 | 431.6 | - | 155 | 13,709 | 29,062 |
| smol-nagle | c25 | 80,287 | 0 | 19.8 | 20.3 | 25.5 | 30.3 | 3,406 | 16,184 | 106,240 |
| smol-nagle | c50 | 160,575 | 0 | 52.3 | 59.4 | 87.7 | 106.4 | 4,501 | 18,946 | 160,521 |
| smol-nagle | c75 | 240,862 | 0 | 276.0 | 277.0 | 286.2 | 301.3 | 4,400 | 20,534 | 245,969 |
| smol-nagle | c90 | 289,035 | 0 | 461.1 | 675.3 | 829.7 | 894.2 | 4,500 | 18,548 | 289,067 |
| smol-nagle | burst | 160,575 | 0 | 1850.9 | 2597.9 | 10264.6 | 10330.1 | 1,450 | 14,498 | 498,944 |
| smol-nagle | ladder1 | 48,875 | 0 | 27.5 | 28.2 | 33.7 | 42.4 | 2,661 | 15,572 | 82,652 |
| smol-nagle | ladder2 | 97,750 | 0 | 19.6 | 20.4 | 25.5 | 30.8 | 3,921 | 16,692 | 112,184 |
| smol-nagle | ladder3 | 146,625 | 0 | 28.6 | 32.3 | 44.9 | 53.7 | 4,501 | 18,283 | 146,592 |
| smol-nagle | ladder4 | 175,950 | 0 | 378.4 | 378.9 | 388.5 | 397.4 | 4,074 | 19,652 | 194,348 |
| smol-nagle | burst-common | 97,750 | 0 | 10219.5 | 10264.6 | 10346.5 | 48594.9 | 850 | 14,046 | 517,500 |
| smol-pin | idle | 1,000 | 0 | 262.1 | 315.3 | 428.5 | - | 160 | 13,709 | 28,125 |
| smol-pin | c25 | 51,061 | 0 | 26.4 | 27.4 | 33.3 | 42.3 | 2,811 | 15,534 | 81,803 |
| smol-pin | c50 | 102,122 | 0 | 19.3 | 20.2 | 25.5 | 31.3 | 3,961 | 16,808 | 115,824 |
| smol-pin | c75 | 153,183 | 0 | 37.1 | 42.0 | 60.9 | 72.7 | 4,501 | 18,535 | 153,149 |
| smol-pin | c90 | 183,820 | 0 | 409.0 | 581.6 | 814.1 | 869.1 | 4,502 | 17,678 | 183,766 |
| smol-pin | burst | 102,122 | 0 | 2045.4 | 2885.6 | 3951.6 | 4159.5 | 1,695 | 14,898 | 271,925 |
| smol-pin | ladder1 | 48,875 | 0 | 27.5 | 28.2 | 33.8 | 42.5 | 2,691 | 15,576 | 81,731 |
| smol-pin | ladder2 | 97,750 | 0 | 19.6 | 20.4 | 25.5 | 30.8 | 3,921 | 16,680 | 112,184 |
| smol-pin | ladder3 | 146,625 | 0 | 29.1 | 32.6 | 45.1 | 54.7 | 4,501 | 18,296 | 146,592 |
| smol-pin | ladder4 | 175,950 | 0 | 307.7 | 464.3 | 715.5 | 768.5 | 4,501 | 18,390 | 175,911 |
| smol-pin | burst-common | 97,750 | 0 | 1974.8 | 2758.7 | 3740.7 | 3937.3 | 1,590 | 14,810 | 276,654 |
| glommio-base | idle | 1,000 | 0 | 276.0 | 322.9 | 427.8 | - | 270 | 13,704 | 16,667 |
| glommio-base | c25 | 55,147 | 0 | 23.7 | 24.7 | 30.5 | 49.6 | 4,411 | 15,548 | 56,304 |
| glommio-base | c50 | 110,294 | 0 | 30.1 | 34.1 | 45.7 | 51.0 | 4,501 | 17,194 | 110,270 |
| glommio-base | c75 | 165,441 | 0 | 289.5 | 298.6 | 325.0 | 338.7 | 4,503 | 19,508 | 165,451 |
| glommio-base | c90 | 198,530 | 0 | 356.1 | 535.3 | 769.8 | 838.7 | 4,504 | 17,994 | 198,690 |
| glommio-base | burst | 110,294 | 0 | 2128.9 | 3067.9 | 4198.4 | 4419.6 | 1,806 | 14,990 | 275,992 |
| glommio-base | ladder1 | 48,875 | 0 | 24.2 | 24.9 | 29.7 | 35.7 | 4,151 | 15,345 | 52,984 |
| glommio-base | ladder2 | 97,750 | 0 | 26.7 | 27.9 | 35.2 | 40.6 | 4,501 | 16,734 | 97,728 |
| glommio-base | ladder3 | 146,625 | 0 | 277.0 | 284.4 | 308.7 | 322.3 | 4,501 | 18,724 | 146,592 |
| glommio-base | ladder4 | 175,950 | 0 | 297.0 | 307.6 | 335.6 | 349.6 | 4,501 | 19,694 | 175,911 |
| glommio-base | burst-common | 97,750 | 0 | 1895.9 | 2640.9 | 3621.9 | 3871.7 | 1,550 | 14,758 | 283,793 |
| glommio-twin | idle | 1,000 | 0 | 280.6 | 326.4 | 453.1 | - | 270 | 13,704 | 16,667 |
| glommio-twin | c25 | 55,314 | 0 | 23.7 | 24.7 | 30.5 | 48.7 | 4,411 | 15,542 | 56,460 |
| glommio-twin | c50 | 110,628 | 0 | 29.8 | 34.0 | 45.2 | 50.1 | 4,501 | 17,184 | 110,603 |
| glommio-twin | c75 | 165,941 | 0 | 290.4 | 299.8 | 327.2 | 341.6 | 4,501 | 19,494 | 165,897 |
| glommio-twin | c90 | 199,130 | 0 | 347.4 | 522.8 | 747.5 | 822.5 | 4,504 | 18,012 | 198,997 |
| glommio-twin | burst | 110,628 | 0 | 2106.9 | 2998.3 | 4171.8 | 4409.3 | 1,796 | 14,984 | 277,717 |
| glommio-twin | ladder1 | 48,875 | 0 | 24.1 | 24.8 | 29.4 | 35.1 | 4,131 | 15,342 | 53,241 |
| glommio-twin | ladder2 | 97,750 | 0 | 26.7 | 27.9 | 35.3 | 40.7 | 4,501 | 16,736 | 97,728 |
| glommio-twin | ladder3 | 146,625 | 0 | 277.1 | 284.3 | 308.9 | 320.9 | 4,501 | 18,718 | 146,592 |
| glommio-twin | ladder4 | 175,950 | 0 | 296.3 | 307.1 | 336.3 | 350.8 | 4,501 | 19,708 | 175,911 |
| glommio-twin | burst-common | 97,750 | 0 | 1916.4 | 2701.3 | 3725.3 | 3949.6 | 1,590 | 14,812 | 276,654 |
| glommio-nagle | idle | 1,000 | 0 | 282.0 | 331.0 | 484.1 | - | 280 | 13,705 | 16,071 |
| glommio-nagle | c25 | 95,556 | 0 | 25.9 | 27.5 | 33.9 | 39.6 | 4,501 | 16,678 | 95,641 |
| glommio-nagle | c50 | 191,112 | 0 | 349.2 | 350.3 | 360.3 | 370.8 | 4,498 | 20,456 | 191,049 |
| glommio-nagle | c75 | 286,669 | 0 | 417.3 | 460.8 | 605.2 | 646.7 | 4,499 | 19,636 | 286,669 |
| glommio-nagle | c90 | 344,002 | 0 | 567.6 | 692.0 | 855.3 | 897.5 | 4,500 | 18,464 | 344,040 |
| glommio-nagle | burst | 191,112 | 0 | 2088.4 | 3023.9 | 10248.2 | 10334.2 | 1,718 | 14,626 | 505,223 |
| glommio-nagle | ladder1 | 48,875 | 0 | 24.1 | 24.8 | 29.4 | 35.1 | 4,146 | 15,340 | 53,048 |
| glommio-nagle | ladder2 | 97,750 | 0 | 26.6 | 27.8 | 35.1 | 40.4 | 4,501 | 16,723 | 97,728 |
| glommio-nagle | ladder3 | 146,625 | 0 | 277.1 | 284.7 | 308.6 | 321.5 | 4,501 | 18,718 | 146,592 |
| glommio-nagle | ladder4 | 175,950 | 0 | 376.4 | 378.9 | 386.8 | 396.2 | 4,501 | 19,702 | 175,911 |
| glommio-nagle | burst-common | 97,750 | 0 | 10215.4 | 10264.6 | 10354.7 | 48365.6 | 840 | 14,050 | 523,661 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,342 ms, 175,911 ops per server CPU s)
- tokio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,351 ms, 175,911 ops per server CPU s)
- tokio-nagle: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,508 ms, 175,911 ops per server CPU s)
- smol-base: 154,783 ops/s (server CPU 4,501 ms, generator CPU 18,672 ms, 154,715 ops per server CPU s)
- smol-twin: 151,064 ops/s (server CPU 4,501 ms, generator CPU 18,484 ms, 150,981 ops per server CPU s)
- smol-final: 158,080 ops/s (server CPU 4,501 ms, generator CPU 18,816 ms, 158,044 ops per server CPU s)
- smol-nagle: 157,601 ops/s (server CPU 4,501 ms, generator CPU 18,829 ms, 157,531 ops per server CPU s)
- smol-pin: 152,733 ops/s (server CPU 4,501 ms, generator CPU 18,532 ms, 152,699 ops per server CPU s)
- glommio-base: 110,294 ops/s (server CPU 4,501 ms, generator CPU 17,194 ms, 110,270 ops per server CPU s)
- glommio-twin: 110,628 ops/s (server CPU 4,501 ms, generator CPU 17,184 ms, 110,603 ops per server CPU s)
- glommio-nagle: 97,750 ops/s (server CPU 4,501 ms, generator CPU 16,724 ms, 97,728 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | c90 | 20 | 199,288 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | burst | 20 | 110,716 | 2.000 | 2.000 to 2.000 | 2.347 |
| tokio-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.330 |
| tokio-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | c90 | 20 | 199,971 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | burst | 20 | 111,095 | 2.000 | 2.000 to 2.000 | 2.349 |
| tokio-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.316 |
| tokio-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | c90 | 20 | 304,238 | 1.997 | 1.993 to 1.999 | 2.000 |
| tokio-nagle | burst | 20 | 169,021 | 1.166 | 1.166 to 1.167 | 1.256 |
| tokio-nagle | burst-common | 20 | 97,750 | 1.195 | 1.192 to 1.200 | 1.289 |
| smol-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.860 |
| smol-base | c90 | 20 | 186,734 | 2.000 | 2.000 to 2.000 | 2.807 |
| smol-base | burst | 20 | 103,741 | 2.000 | 2.000 to 2.000 | 2.292 |
| smol-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.302 |
| smol-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.342 |
| smol-twin | c90 | 20 | 185,041 | 2.000 | 2.000 to 2.000 | 2.883 |
| smol-twin | burst | 20 | 102,801 | 2.000 | 2.000 to 2.000 | 2.305 |
| smol-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.300 |
| smol-final | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-final | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | c90 | 20 | 286,343 | 1.568 | 1.562 to 1.579 | 1.851 |
| smol-final | burst | 20 | 159,079 | 1.167 | 1.166 to 1.168 | 1.257 |
| smol-final | burst-common | 20 | 97,750 | 1.190 | 1.184 to 1.193 | 1.282 |
| smol-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | c90 | 20 | 289,035 | 1.569 | 1.549 to 1.582 | 1.852 |
| smol-nagle | burst | 20 | 160,575 | 1.165 | 1.163 to 1.168 | 1.255 |
| smol-nagle | burst-common | 20 | 97,750 | 1.189 | 1.177 to 1.194 | 1.280 |
| smol-pin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-pin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.687 |
| smol-pin | c90 | 20 | 183,820 | 2.000 | 2.000 to 2.000 | 2.864 |
| smol-pin | burst | 20 | 102,122 | 2.000 | 2.000 to 2.000 | 2.307 |
| smol-pin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.310 |
| glommio-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | c90 | 20 | 198,530 | 2.000 | 2.000 to 2.000 | 2.890 |
| glommio-base | burst | 20 | 110,294 | 2.000 | 2.000 to 2.000 | 2.316 |
| glommio-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.278 |
| glommio-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | c90 | 20 | 199,130 | 2.000 | 2.000 to 2.000 | 2.892 |
| glommio-twin | burst | 20 | 110,628 | 2.000 | 2.000 to 2.000 | 2.311 |
| glommio-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.301 |
| glommio-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | c90 | 20 | 344,002 | 1.466 | 1.450 to 1.475 | 1.697 |
| glommio-nagle | burst | 20 | 191,112 | 1.153 | 1.152 to 1.153 | 1.234 |
| glommio-nagle | burst-common | 20 | 97,750 | 1.183 | 1.181 to 1.185 | 1.272 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 1.55x | 1.499 to 1.597 | 0.0005 | 4,500 / 4,502 | 18,548 / 17,634 | 289,067 / 186,798 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 10346.5 us, smol-base 3746.8 us: HIGHER |
| tokio-nagle over tokio-base | 1.53x | 1.513 to 1.535 | 0.0005 | 4,449 / 4,504 | 21,426 / 20,494 | 307,826 / 199,174 | tokio-nagle ahead; TCP_NODELAY is off in tokio-nagle only, see its latency curve; p99 at burst-common 10330.1 us, tokio-base 3766.3 us: HIGHER |
| glommio-nagle over glommio-base | 1.73x | 1.719 to 1.745 | 0.0005 | 4,500 / 4,504 | 18,464 / 17,994 | 344,040 / 198,690 | glommio-nagle ahead; TCP_NODELAY is off in glommio-nagle only, see its latency curve; p99 at burst-common 10354.7 us, glommio-base 3621.9 us: HIGHER |
| smol-pin over smol-base | 0.98x | 0.950 to 1.024 | 0.6 | 4,502 / 4,502 | 17,678 / 17,634 | 183,766 / 186,798 | could not tell |
| smol-final over smol-base | 1.53x | 1.490 to 1.581 | 0.0005 | 4,499 / 4,502 | 18,521 / 17,634 | 286,403 / 186,798 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10383.4 us, smol-base 3746.8 us: HIGHER |
| smol-final over smol-nagle | 0.99x | 0.974 to 1.003 | 0.37 | 4,499 / 4,500 | 18,521 / 18,548 | 286,403 / 289,067 | could not tell |
| smol-final over smol-pin | 1.56x | 1.501 to 1.590 | 0.0005 | 4,499 / 4,502 | 18,521 / 17,678 | 286,403 / 183,766 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10383.4 us, smol-pin 3740.7 us: HIGHER |
| smol-nagle over tokio-nagle | 0.95x | 0.939 to 0.964 | 0.0019 | 4,500 / 4,449 | 18,548 / 21,426 | 289,067 / 307,826 | could not tell |
| smol-nagle over glommio-nagle | 0.84x | 0.829 to 0.854 | 0.0005 | 4,500 / 4,500 | 18,548 / 18,464 | 289,067 / 344,040 | glommio-nagle ahead; p99 at burst-common 10354.7 us, smol-nagle 10346.5 us: HIGHER |
| tokio-nagle over glommio-nagle | 0.88x | 0.877 to 0.891 | 0.0005 | 4,449 / 4,500 | 21,426 / 18,464 | 307,826 / 344,040 | glommio-nagle ahead; p99 at burst-common 10354.7 us, tokio-nagle 10330.1 us: HIGHER |

# Throughput, host file art2-rtput-1798061130-29820/host-1/host-1.jsonl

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
| tokio-base | 20 | 0 | 223,535 | 222,567 to 224,841 | 3,502 | 13,894 | 223,431 |
| tokio-twin | 20 | 0 | 223,724 | 222,084 to 225,085 | 3,502 | 13,884 | 223,628 |
| tokio-nagle | 20 | 0 | 342,014 | 338,727 to 342,886 | 3,499 | 14,574 | 342,112 |
| smol-base | 20 | 0 | 204,940 | 202,748 to 212,209 | 3,501 | 13,769 | 204,881 |
| smol-twin | 20 | 0 | 204,196 | 201,679 to 212,446 | 3,501 | 13,852 | 204,301 |
| smol-final | 20 | 0 | 341,338 | 325,904 to 343,859 | 3,500 | 14,258 | 341,338 |
| smol-nagle | 20 | 0 | 324,095 | 321,310 to 333,179 | 3,500 | 14,372 | 323,264 |
| smol-pin | 20 | 0 | 205,174 | 201,883 to 212,768 | 3,501 | 13,847 | 205,409 |
| glommio-base | 20 | 0 | 222,329 | 219,787 to 223,392 | 3,502 | 13,638 | 222,233 |
| glommio-twin | 20 | 0 | 222,593 | 220,450 to 223,762 | 3,502 | 13,645 | 222,466 |
| glommio-nagle | 20 | 0 | 388,900 | 384,385 to 397,176 | 3,500 | 13,796 | 388,900 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 1.001, interval 0.991 to 1.008
Twin floor, smol-twin over smol-base: ratio 0.996, interval 0.958 to 1.036
Twin floor, glommio-twin over glommio-base: ratio 1.001, interval 0.990 to 1.015
Floor used: 1.043

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 305.5 | 340.6 | 418.9 | - | 150 | 13,706 | 30,000 |
| tokio-base | c25 | 55,884 | 0 | 24.9 | 26.0 | 31.9 | 46.0 | 2,711 | 15,694 | 93,469 |
| tokio-base | c50 | 111,767 | 0 | 18.2 | 19.0 | 23.9 | 36.2 | 3,871 | 17,035 | 129,944 |
| tokio-base | c75 | 167,651 | 0 | 21.2 | 27.6 | 40.0 | 48.4 | 4,501 | 18,523 | 167,893 |
| tokio-base | c90 | 201,181 | 0 | 60.4 | 73.3 | 132.6 | 201.1 | 4,502 | 20,409 | 201,288 |
| tokio-base | burst | 111,767 | 0 | 2197.5 | 3151.9 | 4257.8 | 4458.5 | 1,820 | 15,007 | 277,567 |
| tokio-base | ladder1 | 48,875 | 0 | 27.1 | 28.1 | 32.4 | 96.1 | 2,281 | 15,614 | 96,421 |
| tokio-base | ladder2 | 97,750 | 0 | 18.5 | 19.1 | 23.9 | 29.8 | 3,621 | 16,594 | 121,479 |
| tokio-base | ladder3 | 146,625 | 0 | 17.9 | 18.9 | 28.0 | 40.1 | 4,402 | 18,102 | 149,889 |
| tokio-base | ladder4 | 175,950 | 0 | 22.9 | 29.6 | 46.0 | 56.1 | 4,502 | 18,226 | 175,891 |
| tokio-base | burst-common | 97,750 | 0 | 1927.2 | 2679.8 | 3656.7 | 3879.9 | 1,535 | 14,769 | 286,564 |
| tokio-twin | idle | 1,000 | 0 | 297.0 | 335.7 | 418.3 | - | 150 | 13,707 | 30,000 |
| tokio-twin | c25 | 55,931 | 0 | 24.9 | 26.0 | 31.8 | 46.3 | 2,711 | 15,688 | 93,238 |
| tokio-twin | c50 | 111,862 | 0 | 18.2 | 19.0 | 24.0 | 36.8 | 3,881 | 17,004 | 129,816 |
| tokio-twin | c75 | 167,793 | 0 | 21.1 | 27.5 | 39.8 | 47.7 | 4,497 | 18,540 | 167,825 |
| tokio-twin | c90 | 201,351 | 0 | 60.6 | 72.7 | 119.1 | 177.2 | 4,504 | 20,419 | 201,268 |
| tokio-twin | burst | 111,862 | 0 | 2189.3 | 3130.4 | 4212.7 | 4440.1 | 1,800 | 14,998 | 276,764 |
| tokio-twin | ladder1 | 48,875 | 0 | 27.1 | 28.0 | 32.3 | 88.4 | 2,286 | 15,607 | 96,211 |
| tokio-twin | ladder2 | 97,750 | 0 | 18.5 | 19.1 | 23.8 | 29.7 | 3,621 | 16,596 | 121,480 |
| tokio-twin | ladder3 | 146,625 | 0 | 17.8 | 18.8 | 27.7 | 40.6 | 4,402 | 18,112 | 149,906 |
| tokio-twin | ladder4 | 175,950 | 0 | 22.3 | 29.3 | 45.0 | 55.6 | 4,501 | 18,292 | 175,911 |
| tokio-twin | burst-common | 97,750 | 0 | 1946.1 | 2730.0 | 3722.2 | 3955.7 | 1,565 | 14,786 | 281,070 |
| tokio-nagle | idle | 1,000 | 0 | 310.5 | 351.1 | 438.8 | - | 150 | 13,706 | 30,000 |
| tokio-nagle | c25 | 85,504 | 0 | 18.8 | 19.3 | 23.7 | 29.4 | 3,191 | 16,255 | 120,407 |
| tokio-nagle | c50 | 171,007 | 0 | 21.5 | 28.4 | 41.0 | 49.6 | 4,501 | 18,377 | 170,969 |
| tokio-nagle | c75 | 256,511 | 0 | 259.4 | 260.2 | 265.3 | 277.6 | 4,266 | 20,380 | 269,614 |
| tokio-nagle | c90 | 307,813 | 0 | 217.8 | 218.4 | 221.2 | 226.0 | 4,430 | 21,414 | 312,216 |
| tokio-nagle | burst | 171,007 | 0 | 1933.3 | 2772.0 | 10264.6 | 10375.2 | 1,509 | 14,525 | 508,722 |
| tokio-nagle | ladder1 | 48,875 | 0 | 27.1 | 28.1 | 32.8 | 95.8 | 2,281 | 15,618 | 96,421 |
| tokio-nagle | ladder2 | 97,750 | 0 | 18.6 | 19.2 | 24.2 | 30.2 | 3,631 | 16,608 | 121,144 |
| tokio-nagle | ladder3 | 146,625 | 0 | 17.8 | 18.9 | 28.8 | 41.2 | 4,411 | 18,084 | 149,583 |
| tokio-nagle | ladder4 | 175,950 | 0 | 22.3 | 29.2 | 45.3 | 55.2 | 4,501 | 18,242 | 175,911 |
| tokio-nagle | burst-common | 97,750 | 0 | 10076.2 | 10137.6 | 10309.6 | 51085.3 | 998 | 14,148 | 440,986 |
| smol-base | idle | 1,000 | 0 | 293.0 | 336.8 | 418.7 | - | 150 | 13,708 | 30,000 |
| smol-base | c25 | 51,235 | 0 | 26.2 | 27.1 | 32.7 | 46.3 | 2,736 | 15,519 | 85,720 |
| smol-base | c50 | 102,470 | 0 | 18.9 | 19.8 | 24.7 | 30.4 | 3,931 | 16,752 | 117,342 |
| smol-base | c75 | 153,705 | 0 | 32.8 | 35.9 | 52.3 | 62.1 | 4,501 | 18,419 | 153,654 |
| smol-base | c90 | 184,446 | 0 | 400.4 | 568.3 | 790.0 | 860.7 | 4,503 | 17,634 | 184,506 |
| smol-base | burst | 102,470 | 0 | 2058.8 | 2922.5 | 3955.7 | 4167.7 | 1,680 | 14,860 | 279,645 |
| smol-base | ladder1 | 48,875 | 0 | 26.8 | 27.9 | 33.2 | 94.2 | 2,551 | 15,514 | 86,216 |
| smol-base | ladder2 | 97,750 | 0 | 19.2 | 20.0 | 24.6 | 30.1 | 3,901 | 16,596 | 112,760 |
| smol-base | ladder3 | 146,625 | 0 | 23.3 | 25.6 | 38.5 | 46.2 | 4,501 | 18,164 | 146,592 |
| smol-base | ladder4 | 175,950 | 0 | 82.0 | 99.7 | 236.0 | 312.3 | 4,501 | 19,626 | 175,911 |
| smol-base | burst-common | 97,750 | 0 | 1956.4 | 2694.1 | 3641.3 | 3895.3 | 1,535 | 14,730 | 286,564 |
| smol-twin | idle | 1,000 | 0 | 299.3 | 339.1 | 445.4 | - | 150 | 13,708 | 30,000 |
| smol-twin | c25 | 51,049 | 0 | 26.1 | 27.0 | 33.0 | 43.8 | 2,701 | 15,543 | 85,402 |
| smol-twin | c50 | 102,098 | 0 | 18.9 | 19.8 | 24.6 | 30.4 | 3,931 | 16,741 | 116,753 |
| smol-twin | c75 | 153,147 | 0 | 31.6 | 34.6 | 52.0 | 62.3 | 4,501 | 18,366 | 153,062 |
| smol-twin | c90 | 183,776 | 0 | 392.6 | 560.6 | 787.5 | 835.8 | 4,502 | 17,642 | 183,613 |
| smol-twin | burst | 102,098 | 0 | 2092.0 | 2935.8 | 3896.3 | 4104.2 | 1,655 | 14,862 | 278,681 |
| smol-twin | ladder1 | 48,875 | 0 | 26.9 | 27.9 | 33.2 | 94.4 | 2,556 | 15,522 | 86,048 |
| smol-twin | ladder2 | 97,750 | 0 | 19.2 | 19.9 | 24.8 | 30.4 | 3,901 | 16,628 | 112,760 |
| smol-twin | ladder3 | 146,625 | 0 | 22.9 | 25.3 | 38.0 | 46.5 | 4,501 | 18,176 | 146,592 |
| smol-twin | ladder4 | 175,950 | 0 | 181.8 | 281.2 | 697.6 | 745.5 | 4,502 | 18,872 | 175,891 |
| smol-twin | burst-common | 97,750 | 0 | 1919.5 | 2664.4 | 3630.1 | 3867.6 | 1,530 | 14,744 | 287,503 |
| smol-final | idle | 1,000 | 0 | 307.1 | 349.6 | 460.0 | - | 155 | 13,706 | 29,062 |
| smol-final | c25 | 85,334 | 0 | 19.3 | 19.8 | 24.6 | 29.8 | 3,491 | 16,241 | 109,523 |
| smol-final | c50 | 170,669 | 0 | 55.1 | 66.9 | 101.4 | 121.5 | 4,501 | 19,216 | 170,715 |
| smol-final | c75 | 256,003 | 0 | 267.4 | 268.3 | 283.1 | 302.5 | 4,431 | 20,287 | 258,440 |
| smol-final | c90 | 307,204 | 0 | 454.8 | 643.8 | 858.1 | 920.1 | 4,499 | 18,396 | 307,273 |
| smol-final | burst | 170,669 | 0 | 1893.4 | 2682.9 | 10276.9 | 10407.9 | 1,514 | 14,507 | 508,489 |
| smol-final | ladder1 | 48,875 | 0 | 26.8 | 27.8 | 33.1 | 97.3 | 2,541 | 15,504 | 86,555 |
| smol-final | ladder2 | 97,750 | 0 | 19.1 | 19.9 | 24.9 | 30.3 | 3,906 | 16,608 | 112,615 |
| smol-final | ladder3 | 146,625 | 0 | 25.1 | 28.0 | 41.0 | 49.7 | 4,501 | 18,185 | 146,592 |
| smol-final | ladder4 | 175,950 | 0 | 377.9 | 378.6 | 386.4 | 395.1 | 4,054 | 19,337 | 195,332 |
| smol-final | burst-common | 97,750 | 0 | 10199.0 | 10240.0 | 10326.0 | 50741.2 | 840 | 14,034 | 523,661 |
| smol-nagle | idle | 1,000 | 0 | 306.9 | 347.6 | 465.0 | - | 155 | 13,708 | 29,062 |
| smol-nagle | c25 | 81,024 | 0 | 19.5 | 19.9 | 25.7 | 30.2 | 3,381 | 16,172 | 108,484 |
| smol-nagle | c50 | 162,048 | 0 | 49.8 | 55.8 | 81.0 | 101.8 | 4,501 | 18,860 | 161,993 |
| smol-nagle | c75 | 243,071 | 0 | 273.4 | 274.4 | 282.9 | 297.5 | 4,395 | 20,492 | 248,319 |
| smol-nagle | c90 | 291,686 | 0 | 456.7 | 650.8 | 806.4 | 855.0 | 4,499 | 18,633 | 291,750 |
| smol-nagle | burst | 162,048 | 0 | 1876.0 | 2615.3 | 10276.9 | 10407.9 | 1,469 | 14,477 | 506,758 |
| smol-nagle | ladder1 | 48,875 | 0 | 26.9 | 27.9 | 33.9 | 76.6 | 2,546 | 15,504 | 86,386 |
| smol-nagle | ladder2 | 97,750 | 0 | 19.2 | 20.0 | 25.5 | 30.5 | 3,901 | 16,624 | 112,760 |
| smol-nagle | ladder3 | 146,625 | 0 | 25.3 | 28.7 | 41.3 | 50.7 | 4,501 | 18,194 | 146,592 |
| smol-nagle | ladder4 | 175,950 | 0 | 377.9 | 378.5 | 386.4 | 395.0 | 4,084 | 19,371 | 193,896 |
| smol-nagle | burst-common | 97,750 | 0 | 10211.3 | 10252.3 | 10330.1 | 48431.1 | 850 | 14,044 | 517,196 |
| smol-pin | idle | 1,000 | 0 | 300.2 | 339.6 | 425.2 | - | 150 | 13,708 | 30,000 |
| smol-pin | c25 | 51,293 | 0 | 26.4 | 27.1 | 32.8 | 42.8 | 2,711 | 15,547 | 85,145 |
| smol-pin | c50 | 102,587 | 0 | 18.9 | 19.7 | 24.6 | 30.3 | 3,926 | 16,739 | 117,739 |
| smol-pin | c75 | 153,880 | 0 | 31.8 | 34.1 | 49.1 | 64.6 | 4,501 | 18,394 | 153,829 |
| smol-pin | c90 | 184,656 | 0 | 398.6 | 567.3 | 786.2 | 831.2 | 4,502 | 17,626 | 184,574 |
| smol-pin | burst | 102,587 | 0 | 2067.5 | 2869.2 | 3876.9 | 4103.2 | 1,645 | 14,843 | 280,383 |
| smol-pin | ladder1 | 48,875 | 0 | 26.9 | 27.9 | 33.3 | 116.4 | 2,556 | 15,508 | 86,048 |
| smol-pin | ladder2 | 97,750 | 0 | 19.2 | 20.0 | 24.8 | 30.4 | 3,901 | 16,624 | 112,760 |
| smol-pin | ladder3 | 146,625 | 0 | 23.0 | 25.4 | 38.3 | 46.5 | 4,501 | 18,168 | 146,592 |
| smol-pin | ladder4 | 175,950 | 0 | 87.7 | 105.1 | 415.0 | 489.3 | 4,501 | 19,444 | 175,911 |
| smol-pin | burst-common | 97,750 | 0 | 1961.0 | 2704.4 | 3689.5 | 3918.8 | 1,560 | 14,762 | 281,974 |
| glommio-base | idle | 1,000 | 0 | 313.6 | 346.5 | 436.6 | - | 260 | 13,704 | 17,308 |
| glommio-base | c25 | 55,582 | 0 | 23.3 | 24.2 | 29.4 | 41.7 | 4,401 | 15,519 | 56,724 |
| glommio-base | c50 | 111,164 | 0 | 27.0 | 30.0 | 43.7 | 49.2 | 4,501 | 17,074 | 111,139 |
| glommio-base | c75 | 166,746 | 0 | 282.8 | 291.7 | 318.3 | 332.3 | 4,501 | 19,464 | 166,820 |
| glommio-base | c90 | 200,096 | 0 | 355.7 | 532.7 | 764.4 | 824.8 | 4,504 | 17,954 | 199,918 |
| glommio-base | burst | 111,164 | 0 | 2120.7 | 2999.3 | 4171.8 | 4417.5 | 1,796 | 14,954 | 279,499 |
| glommio-base | ladder1 | 48,875 | 0 | 23.7 | 24.4 | 29.3 | 70.3 | 4,081 | 15,307 | 53,893 |
| glommio-base | ladder2 | 97,750 | 0 | 26.0 | 27.2 | 34.5 | 40.5 | 4,501 | 16,642 | 97,728 |
| glommio-base | ladder3 | 146,625 | 0 | 267.6 | 274.9 | 299.3 | 311.2 | 4,501 | 18,526 | 146,592 |
| glommio-base | ladder4 | 175,950 | 0 | 288.5 | 298.2 | 326.5 | 341.9 | 4,501 | 19,590 | 175,911 |
| glommio-base | burst-common | 97,750 | 0 | 1931.8 | 2701.3 | 3676.2 | 3911.7 | 1,560 | 14,766 | 281,974 |
| glommio-twin | idle | 1,000 | 0 | 307.3 | 340.4 | 420.9 | - | 260 | 13,704 | 17,308 |
| glommio-twin | c25 | 55,648 | 0 | 23.2 | 24.1 | 29.3 | 40.0 | 4,401 | 15,519 | 57,017 |
| glommio-twin | c50 | 111,297 | 0 | 26.5 | 28.8 | 42.8 | 48.3 | 4,501 | 17,080 | 111,272 |
| glommio-twin | c75 | 166,945 | 0 | 282.5 | 291.5 | 316.9 | 331.5 | 4,503 | 19,474 | 166,834 |
| glommio-twin | c90 | 200,334 | 0 | 377.7 | 561.2 | 783.9 | 836.4 | 4,503 | 17,812 | 200,379 |
| glommio-twin | burst | 111,297 | 0 | 2141.2 | 3067.9 | 4204.5 | 4438.0 | 1,806 | 14,984 | 276,475 |
| glommio-twin | ladder1 | 48,875 | 0 | 23.5 | 24.2 | 28.7 | 70.1 | 4,081 | 15,294 | 53,893 |
| glommio-twin | ladder2 | 97,750 | 0 | 26.0 | 27.2 | 34.1 | 40.2 | 4,501 | 16,642 | 97,728 |
| glommio-twin | ladder3 | 146,625 | 0 | 267.3 | 274.3 | 298.2 | 310.1 | 4,501 | 18,508 | 146,592 |
| glommio-twin | ladder4 | 175,950 | 0 | 288.8 | 298.4 | 325.6 | 339.7 | 4,501 | 19,617 | 175,911 |
| glommio-twin | burst-common | 97,750 | 0 | 1908.7 | 2661.4 | 3662.8 | 3896.3 | 1,540 | 14,756 | 285,636 |
| glommio-nagle | idle | 1,000 | 0 | 310.5 | 348.0 | 468.4 | - | 260 | 13,704 | 17,308 |
| glommio-nagle | c25 | 97,225 | 0 | 25.8 | 26.9 | 33.8 | 40.1 | 4,501 | 16,656 | 97,312 |
| glommio-nagle | c50 | 194,450 | 0 | 343.0 | 344.1 | 351.4 | 362.1 | 4,497 | 20,412 | 194,385 |
| glommio-nagle | c75 | 291,675 | 0 | 414.6 | 452.0 | 600.8 | 643.8 | 4,499 | 19,630 | 291,707 |
| glommio-nagle | c90 | 350,010 | 0 | 546.8 | 673.5 | 844.8 | 894.0 | 4,500 | 18,480 | 349,734 |
| glommio-nagle | burst | 194,450 | 0 | 2124.8 | 3093.5 | 10248.2 | 10313.7 | 1,718 | 14,615 | 515,551 |
| glommio-nagle | ladder1 | 48,875 | 0 | 23.5 | 24.2 | 28.7 | 103.4 | 4,056 | 15,291 | 54,225 |
| glommio-nagle | ladder2 | 97,750 | 0 | 25.0 | 26.5 | 33.2 | 39.3 | 4,501 | 16,632 | 97,728 |
| glommio-nagle | ladder3 | 146,625 | 0 | 265.3 | 272.4 | 296.2 | 309.1 | 4,501 | 18,485 | 146,592 |
| glommio-nagle | ladder4 | 175,950 | 0 | 373.2 | 378.1 | 384.9 | 394.2 | 4,502 | 19,500 | 175,872 |
| glommio-nagle | burst-common | 97,750 | 0 | 10190.8 | 10244.1 | 10326.0 | 50331.6 | 820 | 14,030 | 536,434 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 175,950 ops/s (server CPU 4,502 ms, generator CPU 18,244 ms, 175,911 ops per server CPU s)
- tokio-twin: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,295 ms, 175,911 ops per server CPU s)
- tokio-nagle: 175,950 ops/s (server CPU 4,501 ms, generator CPU 18,242 ms, 175,911 ops per server CPU s)
- smol-base: 153,705 ops/s (server CPU 4,501 ms, generator CPU 18,419 ms, 153,654 ops per server CPU s)
- smol-twin: 152,499 ops/s (server CPU 4,501 ms, generator CPU 18,356 ms, 152,583 ops per server CPU s)
- smol-final: 151,787 ops/s (server CPU 4,501 ms, generator CPU 18,444 ms, 151,917 ops per server CPU s)
- smol-nagle: 160,579 ops/s (server CPU 4,501 ms, generator CPU 18,796 ms, 160,544 ops per server CPU s)
- smol-pin: 153,880 ops/s (server CPU 4,501 ms, generator CPU 18,394 ms, 153,829 ops per server CPU s)
- glommio-base: 111,164 ops/s (server CPU 4,501 ms, generator CPU 17,074 ms, 111,139 ops per server CPU s)
- glommio-twin: 111,297 ops/s (server CPU 4,501 ms, generator CPU 17,080 ms, 111,272 ops per server CPU s)
- glommio-nagle: 97,750 ops/s (server CPU 4,501 ms, generator CPU 16,677 ms, 97,837 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | c90 | 20 | 201,181 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | burst | 20 | 111,767 | 2.000 | 2.000 to 2.000 | 2.332 |
| tokio-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.301 |
| tokio-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | c90 | 20 | 201,351 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | burst | 20 | 111,862 | 2.000 | 2.000 to 2.000 | 2.328 |
| tokio-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.316 |
| tokio-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| tokio-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | c90 | 20 | 307,813 | 1.999 | 1.999 to 2.000 | 2.000 |
| tokio-nagle | burst | 20 | 171,007 | 1.165 | 1.164 to 1.166 | 1.253 |
| tokio-nagle | burst-common | 20 | 97,750 | 1.194 | 1.192 to 1.196 | 1.287 |
| smol-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.004 |
| smol-base | c90 | 20 | 184,446 | 2.000 | 2.000 to 2.000 | 2.854 |
| smol-base | burst | 20 | 102,470 | 2.000 | 2.000 to 2.000 | 2.299 |
| smol-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.267 |
| smol-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.458 |
| smol-twin | c90 | 20 | 183,776 | 2.000 | 2.000 to 2.000 | 2.895 |
| smol-twin | burst | 20 | 102,098 | 2.000 | 2.000 to 2.000 | 2.305 |
| smol-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.285 |
| smol-final | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-final | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | c90 | 20 | 307,204 | 1.529 | 1.502 to 1.580 | 1.792 |
| smol-final | burst | 20 | 170,669 | 1.164 | 1.163 to 1.166 | 1.253 |
| smol-final | burst-common | 20 | 97,750 | 1.192 | 1.187 to 1.193 | 1.285 |
| smol-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | c90 | 20 | 291,686 | 1.595 | 1.535 to 1.604 | 1.890 |
| smol-nagle | burst | 20 | 162,048 | 1.166 | 1.164 to 1.167 | 1.256 |
| smol-nagle | burst-common | 20 | 97,750 | 1.188 | 1.179 to 1.191 | 1.278 |
| smol-pin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| smol-pin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.114 |
| smol-pin | c90 | 20 | 184,656 | 2.000 | 2.000 to 2.000 | 2.778 |
| smol-pin | burst | 20 | 102,587 | 2.000 | 2.000 to 2.000 | 2.297 |
| smol-pin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.295 |
| glommio-base | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-base | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | c90 | 20 | 200,096 | 2.000 | 2.000 to 2.000 | 2.870 |
| glommio-base | burst | 20 | 111,164 | 2.000 | 2.000 to 2.000 | 2.309 |
| glommio-base | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.296 |
| glommio-twin | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-twin | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | c90 | 20 | 200,334 | 2.000 | 2.000 to 2.000 | 2.868 |
| glommio-twin | burst | 20 | 111,297 | 2.000 | 2.000 to 2.000 | 2.323 |
| glommio-twin | burst-common | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.295 |
| glommio-nagle | ladder1 | 20 | 48,875 | 2.001 | 2.001 to 2.001 | 2.002 |
| glommio-nagle | ladder2 | 20 | 97,750 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder3 | 20 | 146,625 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder4 | 20 | 175,950 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | c90 | 20 | 350,010 | 1.470 | 1.461 to 1.480 | 1.704 |
| glommio-nagle | burst | 20 | 194,450 | 1.151 | 1.150 to 1.153 | 1.231 |
| glommio-nagle | burst-common | 20 | 97,750 | 1.183 | 1.182 to 1.185 | 1.272 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 1.58x | 1.523 to 1.628 | 0.0005 | 4,499 / 4,503 | 18,633 / 17,634 | 291,750 / 184,506 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 10330.1 us, smol-base 3641.3 us: HIGHER |
| tokio-nagle over tokio-base | 1.53x | 1.513 to 1.539 | 0.0005 | 4,430 / 4,502 | 21,414 / 20,409 | 312,216 / 201,288 | tokio-nagle ahead; TCP_NODELAY is off in tokio-nagle only, see its latency curve; p99 at burst-common 10309.6 us, tokio-base 3656.7 us: HIGHER |
| glommio-nagle over glommio-base | 1.75x | 1.728 to 1.793 | 0.0005 | 4,500 / 4,504 | 18,480 / 17,954 | 349,734 / 199,918 | glommio-nagle ahead; TCP_NODELAY is off in glommio-nagle only, see its latency curve; p99 at burst-common 10326.0 us, glommio-base 3676.2 us: HIGHER |
| smol-pin over smol-base | 1.00x | 0.965 to 1.041 | 0.86 | 4,502 / 4,503 | 17,626 / 17,634 | 184,574 / 184,506 | could not tell |
| smol-final over smol-base | 1.67x | 1.578 to 1.690 | 0.0005 | 4,499 / 4,503 | 18,396 / 17,634 | 307,273 / 184,506 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10326.0 us, smol-base 3641.3 us: HIGHER |
| smol-final over smol-nagle | 1.05x | 1.003 to 1.066 | 0.035 | 4,499 / 4,499 | 18,396 / 18,633 | 307,273 / 291,750 | could not tell |
| smol-final over smol-pin | 1.66x | 1.572 to 1.693 | 0.0005 | 4,499 / 4,502 | 18,396 / 17,626 | 307,273 / 184,574 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10326.0 us, smol-pin 3689.5 us: HIGHER |
| smol-nagle over tokio-nagle | 0.95x | 0.939 to 0.975 | 0.0079 | 4,499 / 4,430 | 18,633 / 21,414 | 291,750 / 312,216 | could not tell |
| smol-nagle over glommio-nagle | 0.83x | 0.813 to 0.857 | 0.0005 | 4,499 / 4,500 | 18,633 / 18,480 | 291,750 / 349,734 | glommio-nagle ahead; p99 at burst-common 10326.0 us, smol-nagle 10330.1 us: not higher |
| tokio-nagle over glommio-nagle | 0.88x | 0.859 to 0.890 | 0.0005 | 4,430 / 4,500 | 21,414 / 18,480 | 312,216 / 349,734 | glommio-nagle ahead; p99 at burst-common 10326.0 us, tokio-nagle 10309.6 us: HIGHER |

# Both hosts

## echo4kr

CPU figures at c90: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 1.548 (1.499 to 1.597) | 1.581 (1.523 to 1.628) | 4,500 / 4,502; 4,499 / 4,503 | 18,548 / 17,634; 18,633 / 17,634 | 289,067 / 186,798; 291,750 / 184,506 | smol-nagle: win, 1.55x; TCP_NODELAY is off in smol-nagle only, see its latency curve; host 0: p99 at burst-common 10346.5 us, smol-base 3746.8 us: HIGHER; host 1: p99 at burst-common 10330.1 us, smol-base 3641.3 us: HIGHER |
| tokio-nagle over tokio-base | 1.527 (1.513 to 1.535) | 1.530 (1.513 to 1.539) | 4,449 / 4,504; 4,430 / 4,502 | 21,426 / 20,494; 21,414 / 20,409 | 307,826 / 199,174; 312,216 / 201,288 | tokio-nagle: win, 1.53x; TCP_NODELAY is off in tokio-nagle only, see its latency curve; host 0: p99 at burst-common 10330.1 us, tokio-base 3766.3 us: HIGHER; host 1: p99 at burst-common 10309.6 us, tokio-base 3656.7 us: HIGHER |
| glommio-nagle over glommio-base | 1.733 (1.719 to 1.745) | 1.749 (1.728 to 1.793) | 4,500 / 4,504; 4,500 / 4,504 | 18,464 / 17,994; 18,480 / 17,954 | 344,040 / 198,690; 349,734 / 199,918 | glommio-nagle: win, 1.73x; TCP_NODELAY is off in glommio-nagle only, see its latency curve; host 0: p99 at burst-common 10354.7 us, glommio-base 3621.9 us: HIGHER; host 1: p99 at burst-common 10326.0 us, glommio-base 3676.2 us: HIGHER |
| smol-pin over smol-base | 0.984 (0.950 to 1.024) | 1.001 (0.965 to 1.041) | 4,502 / 4,502; 4,502 / 4,503 | 17,678 / 17,634; 17,626 / 17,634 | 183,766 / 186,798; 184,574 / 184,506 | could not tell |
| smol-final over smol-base | 1.533 (1.490 to 1.581) | 1.666 (1.578 to 1.690) | 4,499 / 4,502; 4,499 / 4,503 | 18,521 / 17,634; 18,396 / 17,634 | 286,403 / 186,798; 307,273 / 184,506 | smol-final: win, 1.53x; TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 10383.4 us, smol-base 3746.8 us: HIGHER; host 1: p99 at burst-common 10326.0 us, smol-base 3641.3 us: HIGHER |
| smol-final over smol-nagle | 0.991 (0.974 to 1.003) | 1.053 (1.003 to 1.066) | 4,499 / 4,500; 4,499 / 4,499 | 18,521 / 18,548; 18,396 / 18,633 | 286,403 / 289,067; 307,273 / 291,750 | could not tell |
| smol-final over smol-pin | 1.558 (1.501 to 1.590) | 1.664 (1.572 to 1.693) | 4,499 / 4,502; 4,499 / 4,502 | 18,521 / 17,678; 18,396 / 17,626 | 286,403 / 183,766; 307,273 / 184,574 | smol-final: win, 1.56x; TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 10383.4 us, smol-pin 3740.7 us: HIGHER; host 1: p99 at burst-common 10326.0 us, smol-pin 3689.5 us: HIGHER |
| smol-nagle over tokio-nagle | 0.950 (0.939 to 0.964) | 0.948 (0.939 to 0.975) | 4,500 / 4,449; 4,499 / 4,430 | 18,548 / 21,426; 18,633 / 21,414 | 289,067 / 307,826; 291,750 / 312,216 | could not tell |
| smol-nagle over glommio-nagle | 0.840 (0.829 to 0.854) | 0.833 (0.813 to 0.857) | 4,500 / 4,500; 4,499 / 4,500 | 18,548 / 18,464; 18,633 / 18,480 | 289,067 / 344,040; 291,750 / 349,734 | glommio-nagle: small win, 1.19x; host 0: p99 at burst-common 10354.7 us, smol-nagle 10346.5 us: HIGHER; host 1: p99 at burst-common 10326.0 us, smol-nagle 10330.1 us: not higher |
| tokio-nagle over glommio-nagle | 0.884 (0.877 to 0.891) | 0.879 (0.859 to 0.890) | 4,449 / 4,500; 4,430 / 4,500 | 21,426 / 18,464; 21,414 / 18,480 | 307,826 / 344,040; 312,216 / 349,734 | glommio-nagle: small win, 1.13x; host 0: p99 at burst-common 10354.7 us, tokio-nagle 10330.1 us: HIGHER; host 1: p99 at burst-common 10326.0 us, tokio-nagle 10309.6 us: HIGHER |

Are echoes merged? Data segments per echo at the ladder rates, with TCP_NODELAY off / its base.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | ladder1 | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder1 | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder1 | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 2.001 (2.001 to 2.001) / 2.001 (2.001 to 2.001) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |

Are echoes merged in bursts? A second reading (A21), at the burst that is the same for every trial. It does not replace the one above and says nothing about steady load.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | burst-common | 1.189 (1.177 to 1.194) / 2.000 (2.000 to 2.000) | 1.188 (1.179 to 1.191) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |
| tokio-nagle over tokio-base | burst-common | 1.195 (1.192 to 1.200) / 2.000 (2.000 to 2.000) | 1.194 (1.192 to 1.196) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |
| glommio-nagle over glommio-base | burst-common | 1.183 (1.181 to 1.185) / 2.000 (2.000 to 2.000) | 1.183 (1.182 to 1.185) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |


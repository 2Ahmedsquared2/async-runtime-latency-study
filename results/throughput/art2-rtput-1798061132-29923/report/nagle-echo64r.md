# Throughput, host file art2-rtput-1798061132-29923/host-0/host-0.jsonl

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
| tokio-base | 20 | 0 | 302,497 | 301,871 to 302,710 | 3,502 | 14,122 | 302,324 |
| tokio-twin | 20 | 0 | 302,237 | 301,541 to 303,021 | 3,502 | 14,094 | 302,064 |
| tokio-nagle | 20 | 0 | 610,832 | 608,707 to 612,167 | 3,499 | 14,292 | 610,418 |
| smol-base | 20 | 0 | 278,092 | 276,767 to 283,816 | 3,502 | 14,096 | 277,933 |
| smol-twin | 20 | 0 | 279,744 | 277,251 to 282,416 | 3,502 | 14,032 | 279,584 |
| smol-final | 20 | 0 | 702,997 | 668,301 to 715,366 | 3,499 | 13,435 | 703,197 |
| smol-nagle | 20 | 0 | 694,254 | 663,220 to 707,538 | 3,499 | 13,490 | 692,588 |
| smol-pin | 20 | 0 | 277,726 | 277,072 to 278,518 | 3,502 | 14,098 | 277,687 |
| glommio-base | 20 | 0 | 305,803 | 305,570 to 306,447 | 3,502 | 13,618 | 305,628 |
| glommio-twin | 20 | 0 | 306,452 | 305,453 to 306,904 | 3,502 | 13,628 | 306,454 |
| glommio-nagle | 20 | 0 | 773,183 | 769,044 to 775,146 | 3,499 | 13,469 | 772,814 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 0.999, interval 0.997 to 1.003
Twin floor, smol-twin over smol-base: ratio 1.006, interval 0.983 to 1.017
Twin floor, glommio-twin over glommio-base: ratio 1.002, interval 0.998 to 1.004
Floor used: 1.018

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 261.9 | 296.4 | 400.3 | - | 140 | 13,702 | 32,143 |
| tokio-base | c25 | 75,624 | 0 | 17.3 | 17.9 | 23.5 | 31.0 | 2,721 | 15,808 | 125,111 |
| tokio-base | c50 | 151,248 | 0 | 16.1 | 17.1 | 23.5 | 34.3 | 4,261 | 17,921 | 159,547 |
| tokio-base | c75 | 226,872 | 0 | 38.4 | 43.3 | 63.0 | 75.3 | 4,502 | 20,438 | 226,856 |
| tokio-base | c90 | 272,247 | 0 | 265.7 | 398.3 | 688.6 | 740.4 | 4,502 | 18,888 | 272,035 |
| tokio-base | burst | 151,248 | 0 | 2237.4 | 3184.6 | 4315.1 | 4546.6 | 1,866 | 14,923 | 365,297 |
| tokio-base | ladder1 | 68,537 | 0 | 17.8 | 21.0 | 28.3 | 44.0 | 2,741 | 15,590 | 112,520 |
| tokio-base | ladder2 | 137,073 | 0 | 16.1 | 17.2 | 22.1 | 30.1 | 4,011 | 17,526 | 153,784 |
| tokio-base | ladder3 | 205,610 | 0 | 18.2 | 25.4 | 33.7 | 43.5 | 4,492 | 18,396 | 205,976 |
| tokio-base | ladder4 | 246,732 | 0 | 243.7 | 257.2 | 459.0 | 490.9 | 4,502 | 20,254 | 246,622 |
| tokio-base | burst-common | 137,073 | 0 | 2103.3 | 2937.9 | 3998.7 | 4191.2 | 1,715 | 14,809 | 359,666 |
| tokio-twin | idle | 1,000 | 0 | 261.7 | 300.2 | 391.0 | - | 150 | 13,703 | 30,000 |
| tokio-twin | c25 | 75,559 | 0 | 17.3 | 17.8 | 23.5 | 31.0 | 2,721 | 15,794 | 125,088 |
| tokio-twin | c50 | 151,118 | 0 | 16.1 | 17.1 | 23.7 | 34.4 | 4,261 | 17,942 | 159,755 |
| tokio-twin | c75 | 226,678 | 0 | 38.8 | 43.6 | 63.3 | 76.0 | 4,502 | 20,458 | 226,595 |
| tokio-twin | c90 | 272,013 | 0 | 265.7 | 398.6 | 689.2 | 741.6 | 4,502 | 18,884 | 271,856 |
| tokio-twin | burst | 151,118 | 0 | 2261.0 | 3230.7 | 4311.0 | 4517.9 | 1,865 | 14,944 | 365,053 |
| tokio-twin | ladder1 | 68,537 | 0 | 17.8 | 21.0 | 28.4 | 44.4 | 2,741 | 15,580 | 112,520 |
| tokio-twin | ladder2 | 137,073 | 0 | 16.1 | 17.1 | 21.9 | 29.9 | 4,016 | 17,509 | 153,593 |
| tokio-twin | ladder3 | 205,610 | 0 | 18.2 | 25.3 | 33.6 | 43.2 | 4,492 | 18,352 | 205,976 |
| tokio-twin | ladder4 | 246,732 | 0 | 243.6 | 257.5 | 460.3 | 490.4 | 4,502 | 20,209 | 246,622 |
| tokio-twin | burst-common | 137,073 | 0 | 2093.6 | 2953.2 | 3971.1 | 4140.0 | 1,710 | 14,796 | 360,721 |
| tokio-nagle | idle | 1,000 | 0 | 262.3 | 304.5 | 414.7 | - | 140 | 13,702 | 32,143 |
| tokio-nagle | c25 | 152,708 | 0 | 16.1 | 17.2 | 23.8 | 34.0 | 4,281 | 17,990 | 160,529 |
| tokio-nagle | c50 | 305,416 | 0 | 218.5 | 219.5 | 224.2 | 235.1 | 4,296 | 21,170 | 317,457 |
| tokio-nagle | c75 | 458,124 | 0 | 290.2 | 425.9 | 711.2 | 748.3 | 4,499 | 19,894 | 458,169 |
| tokio-nagle | c90 | 549,749 | 0 | 359.4 | 497.7 | 831.5 | 1008.6 | 4,499 | 18,784 | 549,707 |
| tokio-nagle | burst | 305,416 | 0 | 2073.6 | 10100.7 | 10248.2 | 10309.6 | 1,539 | 14,415 | 891,233 |
| tokio-nagle | ladder1 | 68,537 | 0 | 17.9 | 21.0 | 28.3 | 44.3 | 2,751 | 15,590 | 112,111 |
| tokio-nagle | ladder2 | 137,073 | 0 | 16.2 | 17.2 | 22.1 | 30.1 | 4,016 | 17,540 | 153,593 |
| tokio-nagle | ladder3 | 205,610 | 0 | 18.4 | 25.3 | 33.6 | 42.9 | 4,502 | 18,416 | 205,519 |
| tokio-nagle | ladder4 | 246,732 | 0 | 269.1 | 269.8 | 276.7 | 291.7 | 3,998 | 20,442 | 277,716 |
| tokio-nagle | burst-common | 137,073 | 0 | 1720.3 | 10223.6 | 10264.6 | 47890.4 | 739 | 13,946 | 834,679 |
| smol-base | idle | 1,000 | 0 | 258.7 | 286.3 | 386.3 | - | 150 | 13,703 | 30,000 |
| smol-base | c25 | 69,523 | 0 | 18.0 | 18.8 | 25.2 | 32.9 | 2,856 | 15,628 | 109,735 |
| smol-base | c50 | 139,046 | 0 | 16.7 | 17.9 | 24.0 | 31.0 | 4,331 | 17,604 | 144,974 |
| smol-base | c75 | 208,569 | 0 | 64.5 | 77.2 | 124.1 | 207.6 | 4,502 | 20,404 | 208,708 |
| smol-base | c90 | 250,283 | 0 | 343.0 | 488.1 | 672.3 | 707.1 | 4,502 | 17,994 | 250,116 |
| smol-base | burst | 139,046 | 0 | 2158.6 | 3048.4 | 4066.3 | 4251.6 | 1,756 | 14,818 | 360,685 |
| smol-base | ladder1 | 68,537 | 0 | 18.1 | 19.0 | 26.1 | 34.9 | 2,871 | 15,583 | 107,425 |
| smol-base | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 23.9 | 30.9 | 4,311 | 17,528 | 143,082 |
| smol-base | ladder3 | 205,610 | 0 | 44.2 | 54.8 | 80.5 | 101.8 | 4,501 | 20,389 | 205,564 |
| smol-base | ladder4 | 246,732 | 0 | 337.4 | 475.8 | 660.5 | 684.5 | 4,502 | 18,076 | 246,622 |
| smol-base | burst-common | 137,073 | 0 | 2153.5 | 2948.1 | 3955.7 | 4153.3 | 1,720 | 14,744 | 358,624 |
| smol-twin | idle | 1,000 | 0 | 259.1 | 296.2 | 429.6 | - | 150 | 13,702 | 30,000 |
| smol-twin | c25 | 69,936 | 0 | 18.0 | 18.7 | 25.2 | 32.5 | 2,856 | 15,640 | 110,387 |
| smol-twin | c50 | 139,872 | 0 | 16.8 | 17.9 | 24.1 | 31.1 | 4,336 | 17,620 | 144,955 |
| smol-twin | c75 | 209,808 | 0 | 61.3 | 73.3 | 106.6 | 128.3 | 4,503 | 20,418 | 209,715 |
| smol-twin | c90 | 251,770 | 0 | 346.5 | 500.4 | 679.4 | 713.5 | 4,502 | 17,964 | 251,821 |
| smol-twin | burst | 139,872 | 0 | 2113.5 | 2939.9 | 3989.5 | 4200.4 | 1,735 | 14,786 | 360,845 |
| smol-twin | ladder1 | 68,537 | 0 | 18.2 | 19.1 | 25.9 | 34.6 | 2,871 | 15,598 | 107,425 |
| smol-twin | ladder2 | 137,073 | 0 | 16.8 | 18.0 | 23.7 | 30.3 | 4,311 | 17,534 | 143,082 |
| smol-twin | ladder3 | 205,610 | 0 | 44.7 | 54.8 | 81.7 | 101.7 | 4,502 | 20,371 | 205,541 |
| smol-twin | ladder4 | 246,732 | 0 | 336.4 | 473.9 | 658.9 | 682.5 | 4,502 | 18,080 | 246,622 |
| smol-twin | burst-common | 137,073 | 0 | 2126.8 | 2947.1 | 3926.0 | 4155.4 | 1,716 | 14,744 | 359,562 |
| smol-final | idle | 1,000 | 0 | 259.5 | 303.6 | 451.7 | - | 150 | 13,703 | 30,000 |
| smol-final | c25 | 175,749 | 0 | 24.1 | 28.7 | 38.6 | 50.0 | 4,501 | 18,976 | 176,539 |
| smol-final | c50 | 351,498 | 0 | 359.0 | 398.6 | 527.1 | 549.6 | 4,497 | 19,677 | 351,733 |
| smol-final | c75 | 527,248 | 0 | 438.1 | 635.9 | 778.8 | 807.9 | 4,499 | 17,894 | 526,665 |
| smol-final | c90 | 632,697 | 0 | 518.9 | 772.9 | 949.2 | 991.7 | 4,501 | 17,196 | 631,927 |
| smol-final | burst | 351,498 | 0 | 2364.4 | 10170.4 | 10248.2 | 10473.5 | 1,768 | 14,359 | 887,795 |
| smol-final | ladder1 | 68,537 | 0 | 18.1 | 19.1 | 26.3 | 35.6 | 2,866 | 15,590 | 107,612 |
| smol-final | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 23.7 | 30.4 | 4,311 | 17,547 | 143,082 |
| smol-final | ladder3 | 205,610 | 0 | 51.6 | 63.0 | 324.7 | 332.3 | 4,478 | 20,340 | 206,626 |
| smol-final | ladder4 | 246,732 | 0 | 268.8 | 269.8 | 276.6 | 291.7 | 4,266 | 20,408 | 260,266 |
| smol-final | burst-common | 137,073 | 0 | 10166.3 | 10215.4 | 10256.4 | 48005.1 | 779 | 13,929 | 791,820 |
| smol-nagle | idle | 1,000 | 0 | 257.7 | 296.7 | 447.1 | - | 140 | 13,703 | 32,143 |
| smol-nagle | c25 | 173,563 | 0 | 24.7 | 29.6 | 38.7 | 48.9 | 4,501 | 18,884 | 173,525 |
| smol-nagle | c50 | 347,127 | 0 | 351.7 | 391.4 | 515.1 | 547.1 | 4,497 | 19,871 | 346,974 |
| smol-nagle | c75 | 520,690 | 0 | 477.4 | 624.4 | 782.6 | 825.6 | 4,499 | 17,910 | 520,314 |
| smol-nagle | c90 | 624,829 | 0 | 533.0 | 768.3 | 955.1 | 992.3 | 4,501 | 17,178 | 624,828 |
| smol-nagle | burst | 347,127 | 0 | 2364.4 | 10174.5 | 10248.2 | 46006.3 | 1,744 | 14,330 | 887,597 |
| smol-nagle | ladder1 | 68,537 | 0 | 18.1 | 19.0 | 25.8 | 34.3 | 2,871 | 15,596 | 107,425 |
| smol-nagle | ladder2 | 137,073 | 0 | 16.8 | 17.9 | 23.8 | 30.4 | 4,311 | 17,532 | 143,082 |
| smol-nagle | ladder3 | 205,610 | 0 | 46.0 | 55.9 | 83.0 | 99.8 | 4,501 | 20,366 | 205,564 |
| smol-nagle | ladder4 | 246,732 | 0 | 268.8 | 269.6 | 275.5 | 290.3 | 4,260 | 20,380 | 260,602 |
| smol-nagle | burst-common | 137,073 | 0 | 10178.6 | 10219.5 | 10264.6 | 47988.7 | 780 | 13,938 | 791,313 |
| smol-pin | idle | 1,000 | 0 | 258.4 | 298.2 | 412.7 | - | 150 | 13,703 | 30,000 |
| smol-pin | c25 | 69,432 | 0 | 18.0 | 18.8 | 25.1 | 32.7 | 2,861 | 15,614 | 109,255 |
| smol-pin | c50 | 138,863 | 0 | 16.7 | 17.9 | 23.9 | 30.9 | 4,326 | 17,590 | 144,532 |
| smol-pin | c75 | 208,295 | 0 | 57.4 | 71.4 | 108.2 | 131.7 | 4,501 | 20,414 | 208,209 |
| smol-pin | c90 | 249,954 | 0 | 343.2 | 489.5 | 673.3 | 710.7 | 4,502 | 17,990 | 249,843 |
| smol-pin | burst | 138,863 | 0 | 2117.6 | 2923.5 | 3909.6 | 4120.6 | 1,705 | 14,744 | 364,676 |
| smol-pin | ladder1 | 68,537 | 0 | 18.1 | 19.1 | 26.1 | 35.7 | 2,861 | 15,600 | 107,800 |
| smol-pin | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 23.8 | 30.8 | 4,311 | 17,537 | 143,082 |
| smol-pin | ladder3 | 205,610 | 0 | 44.4 | 53.5 | 79.4 | 96.0 | 4,501 | 20,384 | 205,564 |
| smol-pin | ladder4 | 246,732 | 0 | 336.8 | 474.6 | 660.5 | 684.5 | 4,502 | 18,060 | 246,622 |
| smol-pin | burst-common | 137,073 | 0 | 2111.5 | 2969.6 | 3988.5 | 4173.8 | 1,720 | 14,756 | 358,624 |
| glommio-base | idle | 1,000 | 0 | 272.3 | 311.6 | 410.1 | - | 260 | 13,702 | 17,308 |
| glommio-base | c25 | 76,451 | 0 | 20.6 | 21.9 | 26.6 | 33.2 | 4,501 | 15,973 | 76,433 |
| glommio-base | c50 | 152,901 | 0 | 227.1 | 236.6 | 249.8 | 257.5 | 4,501 | 18,296 | 152,867 |
| glommio-base | c75 | 229,352 | 0 | 263.4 | 286.0 | 472.4 | 517.0 | 4,502 | 19,551 | 229,354 |
| glommio-base | c90 | 275,223 | 0 | 312.3 | 461.6 | 622.6 | 645.6 | 4,502 | 18,173 | 275,346 |
| glommio-base | burst | 152,901 | 0 | 2264.1 | 3237.9 | 4380.7 | 4569.1 | 1,901 | 14,928 | 362,446 |
| glommio-base | ladder1 | 68,537 | 0 | 21.3 | 22.1 | 26.5 | 33.2 | 4,481 | 15,778 | 68,827 |
| glommio-base | ladder2 | 137,073 | 0 | 47.5 | 52.8 | 64.6 | 73.2 | 4,501 | 17,708 | 137,042 |
| glommio-base | ladder3 | 205,610 | 0 | 265.5 | 275.2 | 292.4 | 303.5 | 4,502 | 19,862 | 205,519 |
| glommio-base | ladder4 | 246,732 | 0 | 262.1 | 368.5 | 519.0 | 551.4 | 4,502 | 18,946 | 246,622 |
| glommio-base | burst-common | 137,073 | 0 | 2054.1 | 2817.0 | 3798.0 | 4021.2 | 1,670 | 14,680 | 369,361 |
| glommio-twin | idle | 1,000 | 0 | 273.7 | 314.0 | 409.7 | - | 265 | 13,703 | 16,987 |
| glommio-twin | c25 | 76,613 | 0 | 20.5 | 21.8 | 26.7 | 33.2 | 4,501 | 15,970 | 76,640 |
| glommio-twin | c50 | 153,226 | 0 | 227.7 | 237.2 | 250.2 | 259.4 | 4,501 | 18,298 | 153,280 |
| glommio-twin | c75 | 229,839 | 0 | 262.9 | 286.5 | 472.7 | 518.5 | 4,502 | 19,515 | 229,737 |
| glommio-twin | c90 | 275,806 | 0 | 313.0 | 462.3 | 622.6 | 645.4 | 4,502 | 18,192 | 275,684 |
| glommio-twin | burst | 153,226 | 0 | 2244.6 | 3162.1 | 4315.1 | 4526.1 | 1,896 | 14,894 | 363,352 |
| glommio-twin | ladder1 | 68,537 | 0 | 21.3 | 22.2 | 26.6 | 33.3 | 4,486 | 15,771 | 68,751 |
| glommio-twin | ladder2 | 137,073 | 0 | 48.4 | 53.2 | 65.1 | 75.0 | 4,501 | 17,685 | 137,042 |
| glommio-twin | ladder3 | 205,610 | 0 | 266.2 | 276.0 | 292.9 | 304.0 | 4,502 | 19,880 | 205,519 |
| glommio-twin | ladder4 | 246,732 | 0 | 263.4 | 371.8 | 522.5 | 553.0 | 4,502 | 18,924 | 246,622 |
| glommio-twin | burst-common | 137,073 | 0 | 2074.1 | 2870.3 | 3911.7 | 4151.3 | 1,700 | 14,749 | 362,843 |
| glommio-nagle | idle | 1,000 | 0 | 273.4 | 319.2 | 452.7 | - | 260 | 13,703 | 17,308 |
| glommio-nagle | c25 | 193,296 | 0 | 259.2 | 268.0 | 285.2 | 298.1 | 4,501 | 19,652 | 193,225 |
| glommio-nagle | c50 | 386,591 | 0 | 338.3 | 348.0 | 460.7 | 481.5 | 4,506 | 20,246 | 386,106 |
| glommio-nagle | c75 | 579,887 | 0 | 350.1 | 561.2 | 673.8 | 700.7 | 4,499 | 18,373 | 580,016 |
| glommio-nagle | c90 | 695,864 | 0 | 472.2 | 661.2 | 853.0 | 869.9 | 4,499 | 17,576 | 695,864 |
| glommio-nagle | burst | 386,591 | 0 | 2373.6 | 10068.0 | 10244.1 | 10330.1 | 1,829 | 14,420 | 951,411 |
| glommio-nagle | ladder1 | 68,537 | 0 | 21.3 | 22.1 | 26.5 | 33.2 | 4,481 | 15,774 | 68,827 |
| glommio-nagle | ladder2 | 137,073 | 0 | 49.4 | 54.8 | 66.4 | 76.5 | 4,501 | 17,682 | 137,042 |
| glommio-nagle | ladder3 | 205,610 | 0 | 323.5 | 325.1 | 333.8 | 344.3 | 4,495 | 20,328 | 205,839 |
| glommio-nagle | ladder4 | 246,732 | 0 | 269.3 | 269.8 | 275.2 | 289.7 | 4,499 | 20,392 | 246,787 |
| glommio-nagle | burst-common | 137,073 | 0 | 10158.1 | 10215.4 | 10256.4 | 47988.7 | 769 | 13,980 | 802,117 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 226,670 ops/s (server CPU 4,502 ms, generator CPU 20,428 ms, 226,800 ops per server CPU s)
- tokio-twin: 226,678 ops/s (server CPU 4,502 ms, generator CPU 20,458 ms, 226,595 ops per server CPU s)
- tokio-nagle: 205,610 ops/s (server CPU 4,502 ms, generator CPU 18,416 ms, 205,519 ops per server CPU s)
- smol-base: 205,610 ops/s (server CPU 4,502 ms, generator CPU 20,400 ms, 205,564 ops per server CPU s)
- smol-twin: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,382 ms, 205,793 ops per server CPU s)
- smol-final: 183,182 ops/s (server CPU 4,501 ms, generator CPU 19,442 ms, 183,122 ops per server CPU s)
- smol-nagle: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,358 ms, 205,519 ops per server CPU s)
- smol-pin: 205,610 ops/s (server CPU 4,502 ms, generator CPU 20,410 ms, 205,564 ops per server CPU s)
- glommio-base: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,708 ms, 137,042 ops per server CPU s)
- glommio-twin: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,685 ms, 137,042 ops per server CPU s)
- glommio-nagle: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,682 ms, 137,042 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.141 |
| tokio-base | c90 | 20 | 272,247 | 2.000 | 2.000 to 2.000 | 2.426 |
| tokio-base | burst | 20 | 151,248 | 1.999 | 1.999 to 1.999 | 2.296 |
| tokio-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.277 |
| tokio-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.152 |
| tokio-twin | c90 | 20 | 272,013 | 2.000 | 2.000 to 2.000 | 2.429 |
| tokio-twin | burst | 20 | 151,118 | 1.999 | 1.999 to 1.999 | 2.298 |
| tokio-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.274 |
| tokio-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | c90 | 20 | 549,749 | 1.401 | 1.399 to 1.405 | 1.402 |
| tokio-nagle | burst | 20 | 305,416 | 1.127 | 1.126 to 1.127 | 1.172 |
| tokio-nagle | burst-common | 20 | 137,073 | 1.185 | 1.184 to 1.187 | 1.249 |
| smol-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.404 |
| smol-base | c90 | 20 | 250,283 | 2.000 | 2.000 to 2.000 | 2.386 |
| smol-base | burst | 20 | 139,046 | 1.999 | 1.999 to 1.999 | 2.273 |
| smol-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.256 |
| smol-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.405 |
| smol-twin | c90 | 20 | 251,770 | 2.000 | 2.000 to 2.000 | 2.380 |
| smol-twin | burst | 20 | 139,872 | 1.999 | 1.999 to 1.999 | 2.267 |
| smol-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.259 |
| smol-final | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-final | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | c90 | 20 | 632,697 | 1.224 | 1.221 to 1.231 | 1.252 |
| smol-final | burst | 20 | 351,498 | 1.100 | 1.098 to 1.106 | 1.148 |
| smol-final | burst-common | 20 | 137,073 | 1.171 | 1.163 to 1.180 | 1.239 |
| smol-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | c90 | 20 | 624,829 | 1.225 | 1.223 to 1.233 | 1.249 |
| smol-nagle | burst | 20 | 347,127 | 1.099 | 1.097 to 1.103 | 1.145 |
| smol-nagle | burst-common | 20 | 137,073 | 1.164 | 1.162 to 1.180 | 1.236 |
| smol-pin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-pin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.405 |
| smol-pin | c90 | 20 | 249,954 | 2.000 | 2.000 to 2.000 | 2.384 |
| smol-pin | burst | 20 | 138,863 | 1.999 | 1.999 to 1.999 | 2.262 |
| smol-pin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.264 |
| glommio-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.424 |
| glommio-base | c90 | 20 | 275,223 | 2.000 | 2.000 to 2.000 | 2.376 |
| glommio-base | burst | 20 | 152,901 | 1.999 | 1.999 to 1.999 | 2.274 |
| glommio-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.237 |
| glommio-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.433 |
| glommio-twin | c90 | 20 | 275,806 | 2.000 | 2.000 to 2.000 | 2.374 |
| glommio-twin | burst | 20 | 153,226 | 1.999 | 1.999 to 1.999 | 2.268 |
| glommio-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.259 |
| glommio-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | c90 | 20 | 695,864 | 1.227 | 1.225 to 1.227 | 1.242 |
| glommio-nagle | burst | 20 | 386,591 | 1.098 | 1.095 to 1.099 | 1.140 |
| glommio-nagle | burst-common | 20 | 137,073 | 1.172 | 1.171 to 1.173 | 1.242 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.50x | 2.371 to 2.544 | 0.0005 | 4,501 / 4,502 | 17,178 / 17,994 | 624,828 / 250,116 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 10264.6 us, smol-base 3955.7 us: HIGHER |
| tokio-nagle over tokio-base | 2.02x | 2.012 to 2.026 | 0.0005 | 4,499 / 4,502 | 18,784 / 18,888 | 549,707 / 272,035 | tokio-nagle ahead; TCP_NODELAY is off in tokio-nagle only, see its latency curve; p99 at burst-common 10264.6 us, tokio-base 3998.7 us: HIGHER |
| glommio-nagle over glommio-base | 2.53x | 2.514 to 2.536 | 0.0005 | 4,499 / 4,502 | 17,576 / 18,173 | 695,864 / 275,346 | glommio-nagle ahead; TCP_NODELAY is off in glommio-nagle only, see its latency curve; p99 at burst-common 10256.4 us, glommio-base 3798.0 us: HIGHER |
| smol-pin over smol-base | 1.00x | 0.978 to 1.004 | 0.19 | 4,502 / 4,502 | 17,990 / 17,994 | 249,843 / 250,116 | could not tell |
| smol-final over smol-base | 2.53x | 2.385 to 2.576 | 0.0005 | 4,501 / 4,502 | 17,196 / 17,994 | 631,927 / 250,116 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10256.4 us, smol-base 3955.7 us: HIGHER |
| smol-final over smol-nagle | 1.01x | 0.957 to 1.069 | 0.44 | 4,501 / 4,501 | 17,196 / 17,178 | 631,927 / 624,828 | could not tell |
| smol-final over smol-pin | 2.53x | 2.405 to 2.579 | 0.0005 | 4,501 / 4,502 | 17,196 / 17,990 | 631,927 / 249,843 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10256.4 us, smol-pin 3988.5 us: HIGHER |
| smol-nagle over tokio-nagle | 1.14x | 1.086 to 1.159 | 0.0005 | 4,501 / 4,499 | 17,178 / 18,784 | 624,828 / 549,707 | smol-nagle ahead; p99 at burst-common 10264.6 us, tokio-nagle 10264.6 us: not higher |
| smol-nagle over glommio-nagle | 0.90x | 0.858 to 0.916 | 0.0005 | 4,501 / 4,499 | 17,178 / 17,576 | 624,828 / 695,864 | glommio-nagle ahead; p99 at burst-common 10256.4 us, smol-nagle 10264.6 us: not higher |
| tokio-nagle over glommio-nagle | 0.79x | 0.787 to 0.795 | 0.0005 | 4,499 / 4,499 | 18,784 / 17,576 | 549,707 / 695,864 | glommio-nagle ahead; p99 at burst-common 10256.4 us, tokio-nagle 10264.6 us: not higher |

# Throughput, host file art2-rtput-1798061132-29923/host-1/host-1.jsonl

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
| tokio-base | 20 | 0 | 302,659 | 301,794 to 303,392 | 3,502 | 14,074 | 302,486 |
| tokio-twin | 20 | 0 | 302,432 | 301,893 to 303,146 | 3,502 | 14,083 | 302,433 |
| tokio-nagle | 20 | 0 | 604,994 | 600,802 to 605,972 | 3,499 | 14,266 | 603,442 |
| smol-base | 20 | 0 | 280,958 | 277,011 to 283,173 | 3,502 | 14,050 | 280,797 |
| smol-twin | 20 | 0 | 277,788 | 276,452 to 279,948 | 3,502 | 14,105 | 278,027 |
| smol-final | 20 | 0 | 714,967 | 682,581 to 724,954 | 3,499 | 13,470 | 715,171 |
| smol-nagle | 20 | 0 | 694,443 | 665,110 to 724,234 | 3,500 | 13,462 | 694,641 |
| smol-pin | 20 | 0 | 277,448 | 276,192 to 278,310 | 3,502 | 14,129 | 277,289 |
| glommio-base | 20 | 0 | 306,733 | 306,188 to 306,885 | 3,502 | 13,580 | 306,426 |
| glommio-twin | 20 | 0 | 306,563 | 305,341 to 307,093 | 3,502 | 13,576 | 306,256 |
| glommio-nagle | 20 | 0 | 772,397 | 763,493 to 792,202 | 3,500 | 13,539 | 772,430 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in tokio-nagle, smol-final, smol-nagle, glommio-nagle: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 0.999, interval 0.996 to 1.003
Twin floor, smol-twin over smol-base: ratio 0.989, interval 0.979 to 1.005
Twin floor, glommio-twin over glommio-base: ratio 0.999, interval 0.996 to 1.002
Floor used: 1.022

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 260.4 | 297.0 | 400.6 | - | 140 | 13,703 | 32,143 |
| tokio-base | c25 | 75,665 | 0 | 17.2 | 17.7 | 22.4 | 28.1 | 2,711 | 15,792 | 125,691 |
| tokio-base | c50 | 151,329 | 0 | 16.2 | 17.2 | 22.0 | 30.8 | 4,281 | 17,944 | 158,835 |
| tokio-base | c75 | 226,994 | 0 | 39.5 | 43.8 | 61.0 | 71.6 | 4,502 | 20,544 | 227,023 |
| tokio-base | c90 | 272,393 | 0 | 272.8 | 407.4 | 695.8 | 744.7 | 4,502 | 18,834 | 272,181 |
| tokio-base | burst | 151,329 | 0 | 2279.4 | 3269.6 | 4407.3 | 4595.7 | 1,925 | 15,002 | 354,396 |
| tokio-base | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 26.2 | 41.8 | 2,731 | 15,576 | 112,932 |
| tokio-base | ladder2 | 137,073 | 0 | 16.2 | 17.2 | 20.3 | 28.0 | 4,031 | 17,520 | 153,021 |
| tokio-base | ladder3 | 205,610 | 0 | 19.5 | 25.7 | 32.4 | 39.7 | 4,502 | 18,080 | 205,519 |
| tokio-base | ladder4 | 246,732 | 0 | 247.0 | 258.0 | 460.7 | 490.4 | 4,502 | 20,274 | 246,622 |
| tokio-base | burst-common | 137,073 | 0 | 2106.4 | 2975.7 | 4048.9 | 4233.2 | 1,735 | 14,833 | 355,520 |
| tokio-twin | idle | 1,000 | 0 | 261.4 | 298.5 | 426.4 | - | 140 | 13,703 | 32,143 |
| tokio-twin | c25 | 75,608 | 0 | 17.2 | 17.8 | 22.5 | 28.4 | 2,711 | 15,793 | 125,502 |
| tokio-twin | c50 | 151,216 | 0 | 16.2 | 17.2 | 22.0 | 30.5 | 4,281 | 17,952 | 159,012 |
| tokio-twin | c75 | 226,824 | 0 | 39.7 | 44.8 | 61.4 | 72.2 | 4,502 | 20,583 | 226,798 |
| tokio-twin | c90 | 272,189 | 0 | 272.5 | 405.6 | 696.1 | 744.7 | 4,502 | 18,832 | 272,075 |
| tokio-twin | burst | 151,216 | 0 | 2264.1 | 3319.8 | 4350.0 | 4519.9 | 1,886 | 14,975 | 361,158 |
| tokio-twin | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 26.4 | 42.0 | 2,731 | 15,589 | 112,932 |
| tokio-twin | ladder2 | 137,073 | 0 | 16.2 | 17.2 | 20.4 | 27.9 | 4,031 | 17,541 | 153,021 |
| tokio-twin | ladder3 | 205,610 | 0 | 19.6 | 25.8 | 32.6 | 40.1 | 4,501 | 18,075 | 205,564 |
| tokio-twin | ladder4 | 246,732 | 0 | 246.7 | 258.6 | 462.3 | 491.0 | 4,502 | 20,270 | 246,622 |
| tokio-twin | burst-common | 137,073 | 0 | 2091.0 | 2937.9 | 4004.9 | 4208.6 | 1,730 | 14,814 | 356,447 |
| tokio-nagle | idle | 1,000 | 0 | 263.7 | 304.1 | 407.2 | - | 150 | 13,702 | 30,000 |
| tokio-nagle | c25 | 151,248 | 0 | 16.1 | 17.1 | 22.0 | 30.8 | 4,266 | 17,918 | 159,405 |
| tokio-nagle | c50 | 302,497 | 0 | 220.0 | 221.4 | 227.5 | 242.2 | 4,427 | 21,216 | 304,835 |
| tokio-nagle | c75 | 453,745 | 0 | 292.5 | 418.9 | 716.3 | 751.1 | 4,499 | 19,956 | 453,313 |
| tokio-nagle | c90 | 544,494 | 0 | 362.5 | 508.8 | 833.0 | 951.8 | 4,499 | 18,808 | 544,494 |
| tokio-nagle | burst | 302,497 | 0 | 2045.4 | 10203.1 | 10256.4 | 10407.9 | 1,510 | 14,307 | 893,579 |
| tokio-nagle | ladder1 | 68,537 | 0 | 17.7 | 20.8 | 26.2 | 42.0 | 2,721 | 15,578 | 113,347 |
| tokio-nagle | ladder2 | 137,073 | 0 | 16.1 | 17.1 | 20.3 | 27.9 | 4,016 | 17,516 | 153,593 |
| tokio-nagle | ladder3 | 205,610 | 0 | 19.3 | 25.6 | 32.3 | 39.4 | 4,501 | 18,139 | 205,564 |
| tokio-nagle | ladder4 | 246,732 | 0 | 269.1 | 269.8 | 274.6 | 287.9 | 3,988 | 20,482 | 278,409 |
| tokio-nagle | burst-common | 137,073 | 0 | 10141.7 | 10215.4 | 10309.6 | 47808.5 | 739 | 13,922 | 834,679 |
| smol-base | idle | 1,000 | 0 | 258.9 | 293.8 | 393.1 | - | 145 | 13,704 | 31,071 |
| smol-base | c25 | 70,239 | 0 | 17.9 | 18.5 | 23.3 | 29.7 | 2,841 | 15,638 | 111,448 |
| smol-base | c50 | 140,479 | 0 | 16.8 | 17.9 | 22.9 | 28.7 | 4,351 | 17,610 | 144,964 |
| smol-base | c75 | 210,718 | 0 | 70.7 | 80.2 | 125.1 | 192.6 | 4,502 | 20,506 | 210,601 |
| smol-base | c90 | 252,862 | 0 | 351.1 | 512.1 | 690.4 | 716.8 | 4,502 | 17,920 | 253,031 |
| smol-base | burst | 140,479 | 0 | 2149.4 | 3025.9 | 4079.6 | 4282.4 | 1,780 | 14,824 | 360,184 |
| smol-base | ladder1 | 68,537 | 0 | 18.0 | 18.9 | 24.2 | 33.4 | 2,856 | 15,579 | 107,989 |
| smol-base | ladder2 | 137,073 | 0 | 16.8 | 17.8 | 22.8 | 28.5 | 4,321 | 17,528 | 142,751 |
| smol-base | ladder3 | 205,610 | 0 | 44.8 | 53.3 | 76.7 | 93.1 | 4,501 | 20,441 | 205,564 |
| smol-base | ladder4 | 246,732 | 0 | 344.4 | 485.9 | 669.7 | 689.7 | 4,502 | 17,992 | 246,622 |
| smol-base | burst-common | 137,073 | 0 | 2099.7 | 2928.6 | 3937.3 | 4194.3 | 1,716 | 14,751 | 359,562 |
| smol-twin | idle | 1,000 | 0 | 261.2 | 300.8 | 428.9 | - | 150 | 13,704 | 30,000 |
| smol-twin | c25 | 69,447 | 0 | 18.0 | 18.6 | 23.6 | 30.5 | 2,851 | 15,612 | 109,393 |
| smol-twin | c50 | 138,894 | 0 | 16.8 | 17.9 | 23.1 | 28.9 | 4,341 | 17,584 | 144,098 |
| smol-twin | c75 | 208,341 | 0 | 60.0 | 71.6 | 96.4 | 122.0 | 4,502 | 20,512 | 208,248 |
| smol-twin | c90 | 250,009 | 0 | 348.4 | 506.5 | 679.2 | 708.4 | 4,502 | 17,926 | 250,176 |
| smol-twin | burst | 138,894 | 0 | 2114.6 | 2978.8 | 4053.0 | 4276.2 | 1,775 | 14,824 | 353,519 |
| smol-twin | ladder1 | 68,537 | 0 | 18.1 | 18.9 | 24.1 | 32.8 | 2,861 | 15,580 | 107,800 |
| smol-twin | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 22.8 | 28.6 | 4,321 | 17,524 | 142,751 |
| smol-twin | ladder3 | 205,610 | 0 | 45.8 | 54.7 | 79.7 | 99.3 | 4,501 | 20,442 | 205,564 |
| smol-twin | ladder4 | 246,732 | 0 | 343.3 | 484.1 | 668.2 | 687.9 | 4,502 | 17,986 | 246,622 |
| smol-twin | burst-common | 137,073 | 0 | 2179.1 | 3067.9 | 4007.9 | 4181.0 | 1,746 | 14,813 | 353,382 |
| smol-final | idle | 1,000 | 0 | 259.3 | 297.3 | 412.0 | - | 150 | 13,703 | 30,000 |
| smol-final | c25 | 178,742 | 0 | 26.9 | 30.8 | 38.1 | 45.5 | 4,501 | 19,198 | 178,702 |
| smol-final | c50 | 357,483 | 0 | 359.7 | 410.8 | 535.0 | 555.5 | 4,497 | 19,616 | 357,325 |
| smol-final | c75 | 536,225 | 0 | 479.6 | 695.6 | 827.6 | 868.4 | 4,500 | 17,598 | 535,547 |
| smol-final | c90 | 643,470 | 0 | 510.3 | 787.5 | 942.1 | 958.0 | 4,500 | 17,196 | 643,399 |
| smol-final | burst | 357,483 | 0 | 2417.7 | 10166.3 | 10248.2 | 46055.4 | 1,798 | 14,330 | 882,171 |
| smol-final | ladder1 | 68,537 | 0 | 18.0 | 19.0 | 24.2 | 32.7 | 2,856 | 15,580 | 107,989 |
| smol-final | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 22.8 | 28.4 | 4,311 | 17,514 | 143,082 |
| smol-final | ladder3 | 205,610 | 0 | 44.3 | 52.1 | 73.9 | 85.6 | 4,501 | 20,443 | 205,564 |
| smol-final | ladder4 | 246,732 | 0 | 268.8 | 269.6 | 274.4 | 286.5 | 4,278 | 20,408 | 259,506 |
| smol-final | burst-common | 137,073 | 0 | 10166.3 | 10223.6 | 10334.2 | 48087.0 | 769 | 13,903 | 802,117 |
| smol-nagle | idle | 1,000 | 0 | 257.5 | 287.6 | 415.4 | - | 140 | 13,704 | 32,143 |
| smol-nagle | c25 | 173,611 | 0 | 26.6 | 30.6 | 36.8 | 43.9 | 4,501 | 19,050 | 173,572 |
| smol-nagle | c50 | 347,221 | 0 | 358.3 | 399.9 | 524.5 | 551.4 | 4,497 | 19,760 | 347,491 |
| smol-nagle | c75 | 520,832 | 0 | 474.9 | 643.1 | 797.2 | 826.4 | 4,499 | 17,798 | 520,313 |
| smol-nagle | c90 | 624,998 | 0 | 525.3 | 777.7 | 958.5 | 976.1 | 4,500 | 17,145 | 624,305 |
| smol-nagle | burst | 347,221 | 0 | 2373.6 | 10166.3 | 10248.2 | 45940.7 | 1,778 | 14,324 | 882,257 |
| smol-nagle | ladder1 | 68,537 | 0 | 18.0 | 19.0 | 24.1 | 33.2 | 2,856 | 15,572 | 107,989 |
| smol-nagle | ladder2 | 137,073 | 0 | 16.7 | 17.9 | 22.8 | 28.4 | 4,321 | 17,532 | 142,751 |
| smol-nagle | ladder3 | 205,610 | 0 | 41.8 | 46.5 | 67.8 | 85.1 | 4,501 | 20,426 | 205,564 |
| smol-nagle | ladder4 | 246,732 | 0 | 268.8 | 269.6 | 274.4 | 286.5 | 4,273 | 20,409 | 259,839 |
| smol-nagle | burst-common | 137,073 | 0 | 10158.1 | 10215.4 | 10264.6 | 47874.0 | 780 | 13,918 | 791,313 |
| smol-pin | idle | 1,000 | 0 | 259.0 | 300.2 | 435.6 | - | 150 | 13,704 | 30,000 |
| smol-pin | c25 | 69,362 | 0 | 18.0 | 18.6 | 23.7 | 31.4 | 2,851 | 15,596 | 109,321 |
| smol-pin | c50 | 138,724 | 0 | 16.8 | 17.9 | 22.8 | 28.5 | 4,332 | 17,558 | 144,285 |
| smol-pin | c75 | 208,086 | 0 | 51.7 | 58.3 | 83.4 | 105.1 | 4,501 | 20,493 | 208,017 |
| smol-pin | c90 | 249,703 | 0 | 348.9 | 506.5 | 679.2 | 704.3 | 4,502 | 17,942 | 249,737 |
| smol-pin | burst | 138,724 | 0 | 2179.1 | 3047.4 | 4056.1 | 4278.3 | 1,760 | 14,828 | 352,937 |
| smol-pin | ladder1 | 68,537 | 0 | 18.0 | 18.9 | 24.1 | 32.6 | 2,861 | 15,576 | 107,800 |
| smol-pin | ladder2 | 137,073 | 0 | 16.8 | 17.9 | 22.8 | 28.4 | 4,321 | 17,532 | 142,751 |
| smol-pin | ladder3 | 205,610 | 0 | 45.5 | 53.6 | 78.9 | 92.4 | 4,501 | 20,439 | 205,564 |
| smol-pin | ladder4 | 246,732 | 0 | 343.7 | 484.5 | 669.7 | 690.4 | 4,502 | 18,028 | 246,622 |
| smol-pin | burst-common | 137,073 | 0 | 2134.0 | 2961.4 | 3974.1 | 4185.1 | 1,735 | 14,773 | 355,520 |
| glommio-base | idle | 1,000 | 0 | 273.8 | 313.2 | 421.6 | - | 260 | 13,703 | 17,308 |
| glommio-base | c25 | 76,683 | 0 | 20.6 | 21.9 | 25.7 | 32.2 | 4,501 | 15,962 | 76,666 |
| glommio-base | c50 | 153,367 | 0 | 236.5 | 240.6 | 251.3 | 258.4 | 4,501 | 18,300 | 153,334 |
| glommio-base | c75 | 230,050 | 0 | 262.9 | 289.8 | 474.8 | 518.0 | 4,502 | 19,536 | 229,972 |
| glommio-base | c90 | 276,060 | 0 | 317.1 | 468.4 | 628.5 | 649.7 | 4,502 | 18,147 | 275,919 |
| glommio-base | burst | 153,367 | 0 | 2236.4 | 3177.5 | 4339.7 | 4544.5 | 1,921 | 14,909 | 359,979 |
| glommio-base | ladder1 | 68,537 | 0 | 21.3 | 22.1 | 25.1 | 32.1 | 4,491 | 15,778 | 68,674 |
| glommio-base | ladder2 | 137,073 | 0 | 51.2 | 55.7 | 65.2 | 72.3 | 4,501 | 17,692 | 137,042 |
| glommio-base | ladder3 | 205,610 | 0 | 268.4 | 277.5 | 292.1 | 300.7 | 4,502 | 19,948 | 205,519 |
| glommio-base | ladder4 | 246,732 | 0 | 265.6 | 380.4 | 525.8 | 557.6 | 4,502 | 18,808 | 246,622 |
| glommio-base | burst-common | 137,073 | 0 | 2053.6 | 2894.8 | 3933.2 | 4132.9 | 1,710 | 14,748 | 360,721 |
| glommio-twin | idle | 1,000 | 0 | 274.0 | 316.3 | 444.7 | - | 270 | 13,702 | 16,667 |
| glommio-twin | c25 | 76,641 | 0 | 20.6 | 21.9 | 25.8 | 32.1 | 4,501 | 15,954 | 76,623 |
| glommio-twin | c50 | 153,281 | 0 | 237.9 | 241.5 | 251.8 | 258.4 | 4,501 | 18,292 | 153,247 |
| glommio-twin | c75 | 229,922 | 0 | 262.9 | 288.1 | 473.0 | 518.4 | 4,502 | 19,526 | 229,820 |
| glommio-twin | c90 | 275,906 | 0 | 318.0 | 468.5 | 629.2 | 650.5 | 4,502 | 18,138 | 275,854 |
| glommio-twin | burst | 153,281 | 0 | 2236.4 | 3186.7 | 4335.6 | 4522.0 | 1,906 | 14,922 | 360,285 |
| glommio-twin | ladder1 | 68,537 | 0 | 21.2 | 22.1 | 25.2 | 32.3 | 4,491 | 15,764 | 68,674 |
| glommio-twin | ladder2 | 137,073 | 0 | 51.3 | 55.8 | 64.8 | 71.5 | 4,501 | 17,696 | 137,042 |
| glommio-twin | ladder3 | 205,610 | 0 | 267.6 | 276.6 | 291.1 | 300.2 | 4,502 | 19,950 | 205,519 |
| glommio-twin | ladder4 | 246,732 | 0 | 265.7 | 381.2 | 526.3 | 558.8 | 4,502 | 18,815 | 246,622 |
| glommio-twin | burst-common | 137,073 | 0 | 2063.9 | 2916.4 | 3961.9 | 4139.0 | 1,705 | 14,771 | 361,776 |
| glommio-nagle | idle | 1,000 | 0 | 275.1 | 320.0 | 432.9 | - | 260 | 13,702 | 17,308 |
| glommio-nagle | c25 | 193,099 | 0 | 263.7 | 272.4 | 286.5 | 294.3 | 4,501 | 19,746 | 193,100 |
| glommio-nagle | c50 | 386,199 | 0 | 337.0 | 350.7 | 463.4 | 483.6 | 4,500 | 20,258 | 385,942 |
| glommio-nagle | c75 | 579,298 | 0 | 387.1 | 566.0 | 675.1 | 701.2 | 4,499 | 18,303 | 579,368 |
| glommio-nagle | c90 | 695,158 | 0 | 474.0 | 676.4 | 855.3 | 871.4 | 4,499 | 17,561 | 695,312 |
| glommio-nagle | burst | 386,199 | 0 | 2383.9 | 10084.4 | 10248.2 | 10305.5 | 1,830 | 14,356 | 957,875 |
| glommio-nagle | ladder1 | 68,537 | 0 | 21.3 | 22.2 | 25.1 | 32.1 | 4,491 | 15,788 | 68,674 |
| glommio-nagle | ladder2 | 137,073 | 0 | 49.2 | 53.2 | 63.0 | 69.9 | 4,501 | 17,677 | 137,042 |
| glommio-nagle | ladder3 | 205,610 | 0 | 323.6 | 325.4 | 330.5 | 341.5 | 4,496 | 20,398 | 205,793 |
| glommio-nagle | ladder4 | 246,732 | 0 | 268.7 | 269.3 | 273.5 | 280.2 | 4,499 | 18,810 | 246,787 |
| glommio-nagle | burst-common | 137,073 | 0 | 10158.1 | 10215.4 | 10256.4 | 47956.0 | 739 | 13,904 | 834,679 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 226,994 ops/s (server CPU 4,502 ms, generator CPU 20,544 ms, 227,023 ops per server CPU s)
- tokio-twin: 226,824 ops/s (server CPU 4,502 ms, generator CPU 20,583 ms, 226,798 ops per server CPU s)
- tokio-nagle: 205,610 ops/s (server CPU 4,501 ms, generator CPU 18,139 ms, 205,564 ops per server CPU s)
- smol-base: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,452 ms, 205,564 ops per server CPU s)
- smol-twin: 206,044 ops/s (server CPU 4,502 ms, generator CPU 20,472 ms, 206,158 ops per server CPU s)
- smol-final: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,434 ms, 205,564 ops per server CPU s)
- smol-nagle: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,424 ms, 205,564 ops per server CPU s)
- smol-pin: 206,717 ops/s (server CPU 4,501 ms, generator CPU 20,480 ms, 206,671 ops per server CPU s)
- glommio-base: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,692 ms, 137,042 ops per server CPU s)
- glommio-twin: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,696 ms, 137,042 ops per server CPU s)
- glommio-nagle: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,677 ms, 137,042 ops per server CPU s)

TCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment
each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.

| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |
|---|---|---|---|---|---|---|
| tokio-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.143 |
| tokio-base | c90 | 20 | 272,393 | 2.000 | 2.000 to 2.000 | 2.417 |
| tokio-base | burst | 20 | 151,329 | 1.999 | 1.999 to 1.999 | 2.300 |
| tokio-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.279 |
| tokio-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.150 |
| tokio-twin | c90 | 20 | 272,189 | 2.000 | 2.000 to 2.000 | 2.420 |
| tokio-twin | burst | 20 | 151,216 | 1.999 | 1.999 to 1.999 | 2.296 |
| tokio-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.275 |
| tokio-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| tokio-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| tokio-nagle | c90 | 20 | 544,494 | 1.405 | 1.403 to 1.409 | 1.406 |
| tokio-nagle | burst | 20 | 302,497 | 1.121 | 1.117 to 1.122 | 1.167 |
| tokio-nagle | burst-common | 20 | 137,073 | 1.180 | 1.177 to 1.182 | 1.247 |
| smol-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.391 |
| smol-base | c90 | 20 | 252,862 | 2.000 | 2.000 to 2.000 | 2.371 |
| smol-base | burst | 20 | 140,479 | 1.999 | 1.999 to 1.999 | 2.273 |
| smol-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.255 |
| smol-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.393 |
| smol-twin | c90 | 20 | 250,009 | 2.000 | 2.000 to 2.000 | 2.375 |
| smol-twin | burst | 20 | 138,894 | 1.999 | 1.999 to 1.999 | 2.277 |
| smol-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.269 |
| smol-final | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-final | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-final | c90 | 20 | 643,470 | 1.221 | 1.219 to 1.226 | 1.262 |
| smol-final | burst | 20 | 357,483 | 1.096 | 1.094 to 1.101 | 1.146 |
| smol-final | burst-common | 20 | 137,073 | 1.163 | 1.160 to 1.174 | 1.235 |
| smol-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-nagle | c90 | 20 | 624,998 | 1.223 | 1.220 to 1.229 | 1.255 |
| smol-nagle | burst | 20 | 347,221 | 1.097 | 1.096 to 1.101 | 1.145 |
| smol-nagle | burst-common | 20 | 137,073 | 1.170 | 1.163 to 1.174 | 1.237 |
| smol-pin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| smol-pin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| smol-pin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.392 |
| smol-pin | c90 | 20 | 249,703 | 2.000 | 2.000 to 2.000 | 2.378 |
| smol-pin | burst | 20 | 138,724 | 1.999 | 1.999 to 1.999 | 2.274 |
| smol-pin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.258 |
| glommio-base | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-base | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-base | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.453 |
| glommio-base | c90 | 20 | 276,060 | 2.000 | 2.000 to 2.000 | 2.369 |
| glommio-base | burst | 20 | 153,367 | 1.999 | 1.999 to 1.999 | 2.268 |
| glommio-base | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.249 |
| glommio-twin | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-twin | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-twin | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.453 |
| glommio-twin | c90 | 20 | 275,906 | 2.000 | 2.000 to 2.000 | 2.369 |
| glommio-twin | burst | 20 | 153,281 | 1.999 | 1.999 to 1.999 | 2.273 |
| glommio-twin | burst-common | 20 | 137,073 | 1.999 | 1.999 to 1.999 | 2.258 |
| glommio-nagle | ladder1 | 20 | 68,537 | 2.000 | 2.000 to 2.000 | 2.002 |
| glommio-nagle | ladder2 | 20 | 137,073 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder3 | 20 | 205,610 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | ladder4 | 20 | 246,732 | 2.000 | 2.000 to 2.000 | 2.001 |
| glommio-nagle | c90 | 20 | 695,158 | 1.225 | 1.223 to 1.227 | 1.243 |
| glommio-nagle | burst | 20 | 386,199 | 1.093 | 1.092 to 1.094 | 1.138 |
| glommio-nagle | burst-common | 20 | 137,073 | 1.170 | 1.167 to 1.171 | 1.240 |

Pairs, Holm over 10 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.47x | 2.369 to 2.583 | 0.0005 | 4,500 / 4,502 | 17,145 / 17,920 | 624,305 / 253,031 | smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; p99 at burst-common 10264.6 us, smol-base 3937.3 us: HIGHER |
| tokio-nagle over tokio-base | 2.00x | 1.984 to 2.006 | 0.0005 | 4,499 / 4,502 | 18,808 / 18,834 | 544,494 / 272,181 | tokio-nagle ahead; TCP_NODELAY is off in tokio-nagle only, see its latency curve; p99 at burst-common 10309.6 us, tokio-base 4048.9 us: HIGHER |
| glommio-nagle over glommio-base | 2.52x | 2.489 to 2.585 | 0.0005 | 4,499 / 4,502 | 17,561 / 18,147 | 695,312 / 275,919 | glommio-nagle ahead; TCP_NODELAY is off in glommio-nagle only, see its latency curve; p99 at burst-common 10256.4 us, glommio-base 3933.2 us: HIGHER |
| smol-pin over smol-base | 0.99x | 0.978 to 1.002 | 0.019 | 4,502 / 4,502 | 17,942 / 17,920 | 249,737 / 253,031 | could not tell |
| smol-final over smol-base | 2.54x | 2.425 to 2.602 | 0.0005 | 4,500 / 4,502 | 17,196 / 17,920 | 643,399 / 253,031 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10334.2 us, smol-base 3937.3 us: HIGHER |
| smol-final over smol-nagle | 1.03x | 0.970 to 1.077 | 0.55 | 4,500 / 4,500 | 17,196 / 17,145 | 643,399 / 624,305 | could not tell |
| smol-final over smol-pin | 2.58x | 2.457 to 2.619 | 0.0005 | 4,500 / 4,502 | 17,196 / 17,942 | 643,399 / 249,737 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve; p99 at burst-common 10334.2 us, smol-pin 3974.1 us: HIGHER |
| smol-nagle over tokio-nagle | 1.15x | 1.100 to 1.198 | 0.0005 | 4,500 / 4,499 | 17,145 / 18,808 | 624,305 / 544,494 | smol-nagle ahead; p99 at burst-common 10264.6 us, tokio-nagle 10309.6 us: not higher |
| smol-nagle over glommio-nagle | 0.90x | 0.851 to 0.935 | 0.0005 | 4,500 / 4,499 | 17,145 / 17,561 | 624,305 / 695,312 | glommio-nagle ahead; p99 at burst-common 10256.4 us, smol-nagle 10264.6 us: not higher |
| tokio-nagle over glommio-nagle | 0.78x | 0.762 to 0.792 | 0.0005 | 4,499 / 4,499 | 18,808 / 17,561 | 544,494 / 695,312 | glommio-nagle ahead; p99 at burst-common 10256.4 us, tokio-nagle 10309.6 us: not higher |

# Both hosts

## echo64r

CPU figures at c90: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| smol-nagle over smol-base | 2.496 (2.371 to 2.544) | 2.472 (2.369 to 2.583) | 4,501 / 4,502; 4,500 / 4,502 | 17,178 / 17,994; 17,145 / 17,920 | 624,828 / 250,116; 624,305 / 253,031 | smol-nagle: win, 2.47x ("2x"); TCP_NODELAY is off in smol-nagle only, see its latency curve; host 0: p99 at burst-common 10264.6 us, smol-base 3955.7 us: HIGHER; host 1: p99 at burst-common 10264.6 us, smol-base 3937.3 us: HIGHER |
| tokio-nagle over tokio-base | 2.019 (2.012 to 2.026) | 1.999 (1.984 to 2.006) | 4,499 / 4,502; 4,499 / 4,502 | 18,784 / 18,888; 18,808 / 18,834 | 549,707 / 272,035; 544,494 / 272,181 | tokio-nagle: win, 2.00x; TCP_NODELAY is off in tokio-nagle only, see its latency curve; host 0: p99 at burst-common 10264.6 us, tokio-base 3998.7 us: HIGHER; host 1: p99 at burst-common 10309.6 us, tokio-base 4048.9 us: HIGHER |
| glommio-nagle over glommio-base | 2.528 (2.514 to 2.536) | 2.518 (2.489 to 2.585) | 4,499 / 4,502; 4,499 / 4,502 | 17,576 / 18,173; 17,561 / 18,147 | 695,864 / 275,346; 695,312 / 275,919 | glommio-nagle: win, 2.52x ("2x"); TCP_NODELAY is off in glommio-nagle only, see its latency curve; host 0: p99 at burst-common 10256.4 us, glommio-base 3798.0 us: HIGHER; host 1: p99 at burst-common 10256.4 us, glommio-base 3933.2 us: HIGHER |
| smol-pin over smol-base | 0.999 (0.978 to 1.004) | 0.988 (0.978 to 1.002) | 4,502 / 4,502; 4,502 / 4,502 | 17,990 / 17,994; 17,942 / 17,920 | 249,843 / 250,116; 249,737 / 253,031 | could not tell |
| smol-final over smol-base | 2.528 (2.385 to 2.576) | 2.545 (2.425 to 2.602) | 4,501 / 4,502; 4,500 / 4,502 | 17,196 / 17,994; 17,196 / 17,920 | 631,927 / 250,116; 643,399 / 253,031 | smol-final: win, 2.53x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 10256.4 us, smol-base 3955.7 us: HIGHER; host 1: p99 at burst-common 10334.2 us, smol-base 3937.3 us: HIGHER |
| smol-final over smol-nagle | 1.013 (0.957 to 1.069) | 1.030 (0.970 to 1.077) | 4,501 / 4,501; 4,500 / 4,500 | 17,196 / 17,178; 17,196 / 17,145 | 631,927 / 624,828; 643,399 / 624,305 | could not tell |
| smol-final over smol-pin | 2.531 (2.405 to 2.579) | 2.577 (2.457 to 2.619) | 4,501 / 4,502; 4,500 / 4,502 | 17,196 / 17,990; 17,196 / 17,942 | 631,927 / 249,843; 643,399 / 249,737 | smol-final: win, 2.53x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve; host 0: p99 at burst-common 10256.4 us, smol-pin 3988.5 us: HIGHER; host 1: p99 at burst-common 10334.2 us, smol-pin 3974.1 us: HIGHER |
| smol-nagle over tokio-nagle | 1.137 (1.086 to 1.159) | 1.148 (1.100 to 1.198) | 4,501 / 4,499; 4,500 / 4,499 | 17,178 / 18,784; 17,145 / 18,808 | 624,828 / 549,707; 624,305 / 544,494 | smol-nagle: small win, 1.14x; host 0: p99 at burst-common 10264.6 us, tokio-nagle 10264.6 us: not higher; host 1: p99 at burst-common 10264.6 us, tokio-nagle 10309.6 us: not higher |
| smol-nagle over glommio-nagle | 0.898 (0.858 to 0.916) | 0.899 (0.851 to 0.935) | 4,501 / 4,499; 4,500 / 4,499 | 17,178 / 17,576; 17,145 / 17,561 | 624,828 / 695,864; 624,305 / 695,312 | glommio-nagle: small win, 1.11x; host 0: p99 at burst-common 10256.4 us, smol-nagle 10264.6 us: not higher; host 1: p99 at burst-common 10256.4 us, smol-nagle 10264.6 us: not higher |
| tokio-nagle over glommio-nagle | 0.790 (0.787 to 0.795) | 0.783 (0.762 to 0.792) | 4,499 / 4,499; 4,499 / 4,499 | 18,784 / 17,576; 18,808 / 17,561 | 549,707 / 695,864; 544,494 / 695,312 | glommio-nagle: win, 1.27x; host 0: p99 at burst-common 10256.4 us, tokio-nagle 10264.6 us: not higher; host 1: p99 at burst-common 10256.4 us, tokio-nagle 10309.6 us: not higher |

Are echoes merged? Data segments per echo at the ladder rates, with TCP_NODELAY off / its base.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | ladder1 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| smol-nagle over smol-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder1 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| tokio-nagle over tokio-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder1 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder2 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder3 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |
| glommio-nagle over glommio-base | ladder4 | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 2.000 (2.000 to 2.000) / 2.000 (2.000 to 2.000) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | not shown |

Are echoes merged in bursts? A second reading (A21), at the burst that is the same for every trial. It does not replace the one above and says nothing about steady load.

| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |
|---|---|---|---|---|---|
| smol-nagle over smol-base | burst-common | 1.164 (1.162 to 1.180) / 1.999 (1.999 to 1.999) | 1.170 (1.163 to 1.174) / 1.999 (1.999 to 1.999) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |
| tokio-nagle over tokio-base | burst-common | 1.185 (1.184 to 1.187) / 1.999 (1.999 to 1.999) | 1.180 (1.177 to 1.182) / 1.999 (1.999 to 1.999) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |
| glommio-nagle over glommio-base | burst-common | 1.172 (1.171 to 1.173) / 1.999 (1.999 to 1.999) | 1.170 (1.167 to 1.171) / 1.999 (1.999 to 1.999) | 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 | shown in bursts: fewer segments on both hosts |


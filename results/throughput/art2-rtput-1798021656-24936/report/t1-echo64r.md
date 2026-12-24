# Throughput, host file art2-rtput-1798021656-24936/host-0/host-0.jsonl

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
| tokio-base | 20 | 0 | 302,012 | 301,271 to 302,302 | 3,502 | 14,024 | 301,839 |
| tokio-twin | 20 | 0 | 301,706 | 300,706 to 302,477 | 3,502 | 14,033 | 301,534 |
| tokio-final | 20 | 0 | 301,901 | 301,658 to 302,556 | 3,502 | 14,004 | 301,834 |
| smol-base | 20 | 0 | 276,062 | 275,434 to 277,249 | 3,502 | 14,007 | 276,070 |
| smol-twin | 20 | 0 | 276,329 | 275,637 to 278,466 | 3,502 | 14,006 | 276,589 |
| smol-final | 20 | 0 | 670,851 | 652,197 to 694,736 | 3,500 | 13,385 | 669,894 |
| monoio-base | 20 | 0 | 273,097 | 270,911 to 277,314 | 3,502 | 16,331 | 272,941 |
| monoio-twin | 20 | 0 | 272,361 | 269,779 to 275,840 | 3,502 | 16,315 | 272,497 |
| monoio-final | 20 | 0 | 269,600 | 268,139 to 271,009 | 3,502 | 16,207 | 269,446 |
| glommio-base | 20 | 0 | 304,123 | 303,645 to 304,692 | 3,502 | 13,568 | 304,130 |
| glommio-twin | 20 | 0 | 303,955 | 303,550 to 304,634 | 3,502 | 13,561 | 303,781 |
| glommio-final | 20 | 0 | 304,048 | 303,677 to 304,707 | 3,502 | 13,562 | 304,100 |
| compio-base | 20 | 0 | 249,808 | 247,390 to 252,776 | 3,502 | 15,913 | 249,805 |
| compio-twin | 20 | 0 | 251,538 | 247,587 to 255,107 | 3,502 | 15,964 | 251,431 |
| compio-final | 20 | 0 | 259,698 | 255,733 to 262,126 | 3,502 | 16,000 | 259,549 |
| mini-knob | 20 | 0 | 304,891 | 304,527 to 305,360 | 3,502 | 13,973 | 304,768 |
| null | 20 | 0 | 252,129 | 250,583 to 252,640 | 3,501 | 15,918 | 252,021 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in smol-final: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 0.999, interval 0.995 to 1.003
Twin floor, smol-twin over smol-base: ratio 1.001, interval 0.995 to 1.009
Twin floor, monoio-twin over monoio-base: ratio 0.997, interval 0.981 to 1.013
Twin floor, glommio-twin over glommio-base: ratio 0.999, interval 0.997 to 1.003
Twin floor, compio-twin over compio-base: ratio 1.007, interval 0.987 to 1.021
Floor used: 1.021
Null server: 252,129 ops/s, 0.38 times the fastest runtime (smol-final, 670,851 ops/s); information only

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 265.7 | 310.7 | 408.7 | - | 150 | 13,705 | 30,000 |
| tokio-base | c25 | 75,503 | 0 | 17.2 | 17.8 | 23.2 | 31.6 | 2,721 | 15,718 | 124,943 |
| tokio-base | c50 | 151,006 | 0 | 16.0 | 17.1 | 23.0 | 34.0 | 4,271 | 17,782 | 158,952 |
| tokio-base | c75 | 226,509 | 0 | 46.7 | 53.1 | 75.8 | 141.0 | 4,502 | 20,557 | 226,402 |
| tokio-base | c90 | 271,811 | 0 | 269.1 | 397.7 | 698.9 | 746.5 | 4,503 | 18,752 | 271,528 |
| tokio-base | burst | 151,006 | 0 | 2309.1 | 3308.5 | 4409.3 | 4585.5 | 1,926 | 15,030 | 353,792 |
| tokio-base | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 27.8 | 43.6 | 2,741 | 15,522 | 112,520 |
| tokio-base | ladder2 | 137,073 | 0 | 16.0 | 17.1 | 21.6 | 30.8 | 4,036 | 17,414 | 152,832 |
| tokio-base | ladder3 | 205,610 | 0 | 22.7 | 26.8 | 36.0 | 50.2 | 4,502 | 18,210 | 205,519 |
| tokio-base | ladder4 | 246,732 | 0 | 245.1 | 265.2 | 464.1 | 491.3 | 4,502 | 20,073 | 246,622 |
| tokio-twin | idle | 1,000 | 0 | 265.0 | 313.1 | 400.0 | - | 150 | 13,705 | 30,000 |
| tokio-twin | c25 | 75,427 | 0 | 17.2 | 17.7 | 23.3 | 33.2 | 2,716 | 15,713 | 124,944 |
| tokio-twin | c50 | 150,853 | 0 | 16.0 | 17.0 | 23.1 | 34.3 | 4,261 | 17,775 | 158,920 |
| tokio-twin | c75 | 226,280 | 0 | 45.2 | 52.4 | 74.0 | 140.2 | 4,502 | 20,542 | 226,359 |
| tokio-twin | c90 | 271,535 | 0 | 268.8 | 396.4 | 696.3 | 746.8 | 4,504 | 18,752 | 271,566 |
| tokio-twin | burst | 150,853 | 0 | 2300.9 | 3339.3 | 4423.7 | 4603.9 | 1,921 | 15,003 | 353,884 |
| tokio-twin | ladder1 | 68,537 | 0 | 17.7 | 20.7 | 27.7 | 43.7 | 2,731 | 15,516 | 112,932 |
| tokio-twin | ladder2 | 137,073 | 0 | 16.0 | 17.1 | 21.5 | 30.5 | 4,021 | 17,390 | 153,402 |
| tokio-twin | ladder3 | 205,610 | 0 | 21.3 | 26.3 | 34.9 | 49.7 | 4,501 | 18,084 | 205,564 |
| tokio-twin | ladder4 | 246,732 | 0 | 245.2 | 262.1 | 461.8 | 489.6 | 4,502 | 20,109 | 246,622 |
| tokio-final | idle | 1,000 | 0 | 264.4 | 311.3 | 401.9 | - | 150 | 13,706 | 30,000 |
| tokio-final | c25 | 75,475 | 0 | 17.2 | 17.8 | 23.1 | 31.1 | 2,716 | 15,722 | 125,005 |
| tokio-final | c50 | 150,951 | 0 | 16.0 | 17.1 | 23.1 | 34.3 | 4,271 | 17,786 | 158,999 |
| tokio-final | c75 | 226,426 | 0 | 47.7 | 53.2 | 76.5 | 132.1 | 4,502 | 20,557 | 226,404 |
| tokio-final | c90 | 271,711 | 0 | 270.7 | 400.1 | 699.6 | 748.0 | 4,502 | 18,734 | 271,687 |
| tokio-final | burst | 150,951 | 0 | 2303.0 | 3320.8 | 4448.3 | 4640.8 | 1,930 | 15,018 | 352,461 |
| tokio-final | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 27.6 | 43.7 | 2,731 | 15,527 | 112,932 |
| tokio-final | ladder2 | 137,073 | 0 | 16.0 | 17.1 | 21.6 | 30.3 | 4,031 | 17,404 | 153,021 |
| tokio-final | ladder3 | 205,610 | 0 | 22.1 | 26.6 | 36.0 | 51.0 | 4,501 | 18,152 | 205,564 |
| tokio-final | ladder4 | 246,732 | 0 | 245.2 | 264.6 | 464.1 | 490.9 | 4,502 | 20,083 | 246,622 |
| smol-base | idle | 1,000 | 0 | 265.2 | 309.6 | 418.6 | - | 150 | 13,706 | 30,000 |
| smol-base | c25 | 69,016 | 0 | 18.0 | 18.8 | 24.8 | 33.0 | 2,861 | 15,546 | 108,640 |
| smol-base | c50 | 138,031 | 0 | 16.5 | 17.7 | 23.5 | 31.7 | 4,331 | 17,430 | 143,318 |
| smol-base | c75 | 207,047 | 0 | 84.3 | 99.1 | 139.0 | 214.3 | 4,502 | 20,390 | 207,231 |
| smol-base | c90 | 248,456 | 0 | 345.1 | 487.9 | 674.8 | 709.6 | 4,502 | 17,885 | 248,463 |
| smol-base | burst | 138,031 | 0 | 2188.3 | 3135.5 | 4133.9 | 4339.7 | 1,806 | 14,840 | 347,662 |
| smol-base | ladder1 | 68,537 | 0 | 18.0 | 19.0 | 25.5 | 35.7 | 2,861 | 15,532 | 107,800 |
| smol-base | ladder2 | 137,073 | 0 | 16.6 | 17.7 | 23.3 | 31.2 | 4,321 | 17,388 | 142,751 |
| smol-base | ladder3 | 205,610 | 0 | 72.4 | 81.9 | 117.1 | 196.3 | 4,501 | 20,326 | 205,564 |
| smol-base | ladder4 | 246,732 | 0 | 341.6 | 481.5 | 667.1 | 690.9 | 4,502 | 17,961 | 246,622 |
| smol-twin | idle | 1,000 | 0 | 262.7 | 292.4 | 391.2 | - | 150 | 13,706 | 30,000 |
| smol-twin | c25 | 69,082 | 0 | 17.9 | 18.7 | 24.9 | 33.5 | 2,851 | 15,536 | 109,072 |
| smol-twin | c50 | 138,164 | 0 | 16.5 | 17.7 | 23.3 | 31.8 | 4,331 | 17,433 | 143,644 |
| smol-twin | c75 | 207,246 | 0 | 75.3 | 86.0 | 124.4 | 185.5 | 4,502 | 20,400 | 207,275 |
| smol-twin | c90 | 248,696 | 0 | 345.5 | 490.5 | 675.1 | 708.1 | 4,502 | 17,884 | 248,646 |
| smol-twin | burst | 138,164 | 0 | 2215.9 | 3128.3 | 4142.1 | 4401.2 | 1,806 | 14,849 | 346,601 |
| smol-twin | ladder1 | 68,537 | 0 | 17.9 | 19.0 | 25.6 | 35.5 | 2,861 | 15,526 | 107,800 |
| smol-twin | ladder2 | 137,073 | 0 | 16.5 | 17.7 | 23.3 | 31.1 | 4,321 | 17,406 | 142,751 |
| smol-twin | ladder3 | 205,610 | 0 | 68.2 | 75.1 | 103.6 | 163.8 | 4,501 | 20,352 | 205,564 |
| smol-twin | ladder4 | 246,732 | 0 | 342.1 | 481.5 | 667.1 | 690.2 | 4,502 | 17,935 | 246,622 |
| smol-final | idle | 1,000 | 0 | 265.6 | 306.7 | 422.4 | - | 150 | 13,707 | 30,000 |
| smol-final | c25 | 167,713 | 0 | 23.8 | 26.4 | 34.2 | 45.2 | 4,501 | 18,444 | 167,675 |
| smol-final | c50 | 335,426 | 0 | 349.4 | 394.5 | 507.4 | 539.1 | 4,497 | 19,871 | 335,687 |
| smol-final | c75 | 503,138 | 0 | 453.4 | 645.6 | 777.0 | 808.2 | 4,500 | 17,854 | 503,194 |
| smol-final | c90 | 603,766 | 0 | 537.1 | 778.2 | 960.3 | 990.0 | 4,501 | 17,106 | 603,229 |
| smol-final | burst | 335,426 | 0 | 2382.8 | 10182.7 | 10256.4 | 46710.8 | 1,744 | 14,286 | 865,791 |
| smol-final | ladder1 | 68,537 | 0 | 18.0 | 18.9 | 25.5 | 35.2 | 2,871 | 15,524 | 107,425 |
| smol-final | ladder2 | 137,073 | 0 | 16.6 | 17.7 | 23.3 | 31.3 | 4,321 | 17,398 | 142,751 |
| smol-final | ladder3 | 205,610 | 0 | 66.4 | 76.1 | 115.2 | 182.7 | 4,501 | 20,319 | 205,564 |
| smol-final | ladder4 | 246,732 | 0 | 268.8 | 269.6 | 274.8 | 291.1 | 4,368 | 20,382 | 254,159 |
| monoio-base | idle | 1,000 | 0 | 264.7 | 290.0 | 386.7 | - | 155 | 13,706 | 29,062 |
| monoio-base | c25 | 68,274 | 0 | 17.8 | 20.8 | 28.0 | 39.6 | 2,776 | 15,518 | 110,562 |
| monoio-base | c50 | 136,548 | 0 | 16.5 | 17.6 | 23.5 | 32.9 | 4,386 | 17,399 | 140,139 |
| monoio-base | c75 | 204,822 | 0 | 55.1 | 60.9 | 75.4 | 96.8 | 4,502 | 19,590 | 204,731 |
| monoio-base | c90 | 245,787 | 0 | 196.2 | 212.2 | 267.1 | 301.6 | 4,502 | 19,826 | 245,678 |
| monoio-base | burst | 136,548 | 0 | 2875.4 | 3983.4 | 5054.5 | 5148.7 | 2,241 | 17,272 | 275,305 |
| monoio-base | ladder1 | 68,537 | 0 | 17.7 | 20.7 | 28.1 | 39.7 | 2,781 | 15,526 | 110,901 |
| monoio-base | ladder2 | 137,073 | 0 | 16.5 | 17.6 | 23.4 | 32.8 | 4,391 | 17,402 | 140,476 |
| monoio-base | ladder3 | 205,610 | 0 | 57.0 | 63.1 | 78.8 | 99.1 | 4,502 | 19,632 | 205,541 |
| monoio-base | ladder4 | 246,732 | 0 | 193.7 | 209.5 | 264.3 | 304.1 | 4,502 | 19,839 | 246,622 |
| monoio-twin | idle | 1,000 | 0 | 270.0 | 315.8 | 406.5 | - | 160 | 13,705 | 28,125 |
| monoio-twin | c25 | 68,090 | 0 | 17.8 | 20.8 | 28.4 | 40.0 | 2,781 | 15,522 | 110,274 |
| monoio-twin | c50 | 136,180 | 0 | 16.4 | 17.5 | 23.4 | 32.9 | 4,386 | 17,376 | 139,716 |
| monoio-twin | c75 | 204,271 | 0 | 56.4 | 62.4 | 76.9 | 97.0 | 4,502 | 19,570 | 204,180 |
| monoio-twin | c90 | 245,125 | 0 | 183.2 | 196.4 | 251.6 | 284.9 | 4,502 | 19,804 | 245,030 |
| monoio-twin | burst | 136,180 | 0 | 2871.3 | 3948.5 | 5023.7 | 5136.4 | 2,241 | 17,274 | 273,741 |
| monoio-twin | ladder1 | 68,537 | 0 | 17.8 | 20.7 | 27.8 | 39.6 | 2,782 | 15,541 | 110,881 |
| monoio-twin | ladder2 | 137,073 | 0 | 16.4 | 17.5 | 23.4 | 33.4 | 4,391 | 17,407 | 140,476 |
| monoio-twin | ladder3 | 205,610 | 0 | 57.0 | 63.1 | 77.7 | 95.0 | 4,502 | 19,616 | 205,519 |
| monoio-twin | ladder4 | 246,732 | 0 | 196.4 | 210.6 | 269.6 | 296.3 | 4,502 | 19,806 | 246,622 |
| monoio-final | idle | 1,000 | 0 | 264.3 | 288.4 | 386.8 | - | 160 | 13,706 | 28,125 |
| monoio-final | c25 | 67,400 | 0 | 17.8 | 20.8 | 27.9 | 39.9 | 2,771 | 15,492 | 109,534 |
| monoio-final | c50 | 134,800 | 0 | 16.2 | 17.4 | 22.0 | 30.5 | 4,121 | 17,360 | 146,917 |
| monoio-final | c75 | 202,200 | 0 | 18.9 | 21.9 | 37.6 | 51.7 | 4,494 | 20,100 | 202,296 |
| monoio-final | c90 | 242,640 | 0 | 187.8 | 199.1 | 239.0 | 269.4 | 4,502 | 19,690 | 242,532 |
| monoio-final | burst | 134,800 | 0 | 2850.8 | 3924.0 | 4984.8 | 5066.8 | 2,216 | 17,238 | 274,450 |
| monoio-final | ladder1 | 68,537 | 0 | 17.7 | 20.7 | 27.5 | 39.6 | 2,781 | 15,518 | 110,901 |
| monoio-final | ladder2 | 137,073 | 0 | 16.1 | 17.3 | 22.3 | 32.2 | 4,176 | 17,410 | 147,690 |
| monoio-final | ladder3 | 205,610 | 0 | 20.7 | 25.0 | 44.9 | 60.3 | 4,502 | 20,120 | 205,519 |
| monoio-final | ladder4 | 246,732 | 0 | 193.5 | 207.2 | 260.7 | 290.3 | 4,502 | 19,813 | 246,622 |
| glommio-base | idle | 1,000 | 0 | 281.3 | 324.7 | 411.0 | - | 270 | 13,706 | 16,667 |
| glommio-base | c25 | 76,031 | 0 | 20.5 | 21.7 | 26.3 | 33.0 | 4,501 | 15,878 | 76,014 |
| glommio-base | c50 | 152,061 | 0 | 237.7 | 242.3 | 254.0 | 264.6 | 4,501 | 18,128 | 152,028 |
| glommio-base | c75 | 228,092 | 0 | 264.1 | 290.0 | 470.3 | 513.9 | 4,502 | 19,464 | 227,991 |
| glommio-base | c90 | 273,711 | 0 | 314.0 | 463.7 | 623.6 | 648.2 | 4,496 | 18,061 | 273,668 |
| glommio-base | burst | 152,061 | 0 | 2266.1 | 3251.2 | 4421.6 | 4581.4 | 1,936 | 14,988 | 353,422 |
| glommio-base | ladder1 | 68,537 | 0 | 21.1 | 22.0 | 26.1 | 33.3 | 4,491 | 15,700 | 68,674 |
| glommio-base | ladder2 | 137,073 | 0 | 50.4 | 55.9 | 66.5 | 80.5 | 4,501 | 17,560 | 137,042 |
| glommio-base | ladder3 | 205,610 | 0 | 270.2 | 279.4 | 296.3 | 309.1 | 4,502 | 19,934 | 205,519 |
| glommio-base | ladder4 | 246,732 | 0 | 264.7 | 370.4 | 518.1 | 547.1 | 4,502 | 18,784 | 246,622 |
| glommio-twin | idle | 1,000 | 0 | 278.9 | 302.1 | 392.7 | - | 270 | 13,705 | 16,667 |
| glommio-twin | c25 | 75,989 | 0 | 20.5 | 21.8 | 26.3 | 33.2 | 4,501 | 15,878 | 75,972 |
| glommio-twin | c50 | 151,977 | 0 | 238.1 | 242.4 | 254.0 | 264.7 | 4,501 | 18,120 | 152,039 |
| glommio-twin | c75 | 227,966 | 0 | 264.4 | 289.4 | 469.6 | 514.2 | 4,502 | 19,466 | 227,988 |
| glommio-twin | c90 | 273,559 | 0 | 314.1 | 463.6 | 623.9 | 647.7 | 4,502 | 18,041 | 273,747 |
| glommio-twin | burst | 151,977 | 0 | 2287.6 | 3245.1 | 4370.4 | 4556.8 | 1,926 | 14,966 | 356,213 |
| glommio-twin | ladder1 | 68,537 | 0 | 21.1 | 22.0 | 26.1 | 33.4 | 4,491 | 15,692 | 68,674 |
| glommio-twin | ladder2 | 137,073 | 0 | 54.0 | 58.1 | 68.7 | 83.2 | 4,501 | 17,544 | 137,042 |
| glommio-twin | ladder3 | 205,610 | 0 | 271.4 | 280.4 | 297.7 | 310.3 | 4,502 | 19,950 | 205,519 |
| glommio-twin | ladder4 | 246,732 | 0 | 265.0 | 374.7 | 522.5 | 552.4 | 4,502 | 18,790 | 246,622 |
| glommio-final | idle | 1,000 | 0 | 280.2 | 313.5 | 426.9 | - | 290 | 13,706 | 15,517 |
| glommio-final | c25 | 76,012 | 0 | 19.7 | 20.2 | 24.9 | 31.7 | 4,501 | 15,752 | 76,039 |
| glommio-final | c50 | 152,024 | 0 | 237.5 | 242.2 | 253.2 | 263.6 | 4,501 | 18,107 | 152,042 |
| glommio-final | c75 | 228,036 | 0 | 264.2 | 290.9 | 470.9 | 516.5 | 4,502 | 19,452 | 228,071 |
| glommio-final | c90 | 273,643 | 0 | 314.2 | 464.1 | 624.4 | 647.9 | 4,506 | 18,070 | 273,413 |
| glommio-final | burst | 152,024 | 0 | 2284.5 | 3319.8 | 4423.7 | 4585.5 | 1,931 | 14,982 | 354,328 |
| glommio-final | ladder1 | 68,537 | 0 | 19.8 | 20.3 | 24.8 | 31.6 | 4,501 | 15,550 | 68,522 |
| glommio-final | ladder2 | 137,073 | 0 | 52.0 | 56.7 | 67.3 | 88.3 | 4,501 | 17,546 | 137,042 |
| glommio-final | ladder3 | 205,610 | 0 | 271.2 | 280.2 | 297.1 | 310.8 | 4,503 | 19,934 | 205,473 |
| glommio-final | ladder4 | 246,732 | 0 | 264.8 | 372.0 | 521.1 | 549.6 | 4,502 | 18,805 | 246,622 |
| compio-base | idle | 1,000 | 0 | 267.6 | 307.1 | 394.9 | - | 160 | 13,706 | 28,125 |
| compio-base | c25 | 62,452 | 0 | 20.0 | 21.5 | 29.0 | 39.5 | 2,761 | 15,376 | 101,954 |
| compio-base | c50 | 124,904 | 0 | 16.8 | 17.8 | 23.6 | 34.2 | 4,271 | 17,086 | 131,712 |
| compio-base | c75 | 187,356 | 0 | 46.0 | 51.6 | 66.0 | 82.4 | 4,501 | 19,094 | 187,294 |
| compio-base | c90 | 224,827 | 0 | 183.9 | 203.9 | 285.7 | 302.5 | 4,502 | 19,314 | 224,688 |
| compio-base | burst | 124,904 | 0 | 2767.9 | 3827.7 | 4868.1 | 4941.8 | 2,161 | 17,086 | 260,044 |
| compio-base | ladder1 | 68,537 | 0 | 17.8 | 20.7 | 27.7 | 39.2 | 2,811 | 15,539 | 109,718 |
| compio-base | ladder2 | 137,073 | 0 | 16.6 | 17.8 | 23.8 | 34.3 | 4,421 | 17,403 | 139,522 |
| compio-base | ladder3 | 205,610 | 0 | 86.8 | 96.2 | 120.7 | 148.7 | 4,502 | 19,508 | 205,519 |
| compio-base | ladder4 | 246,732 | 0 | 267.1 | 280.6 | 510.8 | 576.1 | 4,503 | 20,415 | 246,568 |
| compio-twin | idle | 1,000 | 0 | 267.0 | 311.0 | 403.7 | - | 160 | 13,705 | 28,125 |
| compio-twin | c25 | 62,885 | 0 | 19.7 | 21.5 | 29.1 | 39.2 | 2,761 | 15,366 | 102,247 |
| compio-twin | c50 | 125,769 | 0 | 16.7 | 17.7 | 23.5 | 33.8 | 4,276 | 17,106 | 132,058 |
| compio-twin | c75 | 188,654 | 0 | 50.4 | 55.9 | 70.5 | 85.5 | 4,501 | 19,113 | 188,591 |
| compio-twin | c90 | 226,385 | 0 | 184.3 | 205.8 | 284.4 | 305.2 | 4,502 | 19,316 | 226,380 |
| compio-twin | burst | 125,769 | 0 | 2782.2 | 3851.3 | 4886.5 | 4943.9 | 2,171 | 17,104 | 259,365 |
| compio-twin | ladder1 | 68,537 | 0 | 17.8 | 20.6 | 27.4 | 39.0 | 2,806 | 15,531 | 109,913 |
| compio-twin | ladder2 | 137,073 | 0 | 16.6 | 17.7 | 23.8 | 33.9 | 4,416 | 17,390 | 139,680 |
| compio-twin | ladder3 | 205,610 | 0 | 85.6 | 94.8 | 118.7 | 148.1 | 4,502 | 19,520 | 205,541 |
| compio-twin | ladder4 | 246,732 | 0 | 274.0 | 481.5 | 626.7 | 1163.3 | 4,502 | 20,168 | 246,622 |
| compio-final | idle | 1,000 | 0 | 267.0 | 294.0 | 387.3 | - | 160 | 13,706 | 28,125 |
| compio-final | c25 | 64,924 | 0 | 18.5 | 21.3 | 28.6 | 39.3 | 2,791 | 15,410 | 104,320 |
| compio-final | c50 | 129,849 | 0 | 16.7 | 17.8 | 23.5 | 33.8 | 4,346 | 17,219 | 134,494 |
| compio-final | c75 | 194,773 | 0 | 61.1 | 67.9 | 83.8 | 100.3 | 4,502 | 19,334 | 195,120 |
| compio-final | c90 | 233,728 | 0 | 193.2 | 205.4 | 257.8 | 282.5 | 4,502 | 19,726 | 233,520 |
| compio-final | burst | 129,849 | 0 | 2832.4 | 3936.3 | 5001.2 | 5093.4 | 2,226 | 17,140 | 262,262 |
| compio-final | ladder1 | 68,537 | 0 | 17.8 | 20.6 | 27.4 | 38.7 | 2,801 | 15,537 | 110,109 |
| compio-final | ladder2 | 137,073 | 0 | 16.6 | 17.7 | 23.8 | 34.0 | 4,421 | 17,374 | 139,522 |
| compio-final | ladder3 | 205,610 | 0 | 85.7 | 95.2 | 119.3 | 142.4 | 4,502 | 19,519 | 205,519 |
| compio-final | ladder4 | 246,732 | 0 | 212.9 | 234.8 | 288.1 | 330.8 | 4,502 | 19,956 | 246,622 |
| mini-knob | idle | 1,000 | 0 | 265.9 | 308.0 | 407.3 | - | 145 | 13,705 | 31,071 |
| mini-knob | c25 | 76,223 | 0 | 17.1 | 17.7 | 23.8 | 34.4 | 2,701 | 15,738 | 127,023 |
| mini-knob | c50 | 152,446 | 0 | 15.9 | 16.9 | 22.8 | 34.0 | 4,211 | 17,804 | 163,041 |
| mini-knob | c75 | 228,668 | 0 | 34.1 | 38.0 | 60.7 | 138.4 | 4,503 | 20,536 | 228,550 |
| mini-knob | c90 | 274,402 | 0 | 257.0 | 428.0 | 549.9 | 570.4 | 4,502 | 18,854 | 274,221 |
| mini-knob | burst | 152,446 | 0 | 2307.1 | 3326.0 | 4470.8 | 4646.9 | 1,946 | 15,038 | 352,370 |
| mini-knob | ladder1 | 68,537 | 0 | 17.9 | 20.8 | 29.3 | 40.7 | 2,701 | 15,522 | 114,186 |
| mini-knob | ladder2 | 137,073 | 0 | 16.0 | 17.1 | 21.7 | 29.9 | 3,911 | 17,400 | 157,716 |
| mini-knob | ladder3 | 205,610 | 0 | 15.8 | 18.0 | 29.3 | 44.9 | 4,472 | 20,318 | 206,897 |
| mini-knob | ladder4 | 246,732 | 0 | 245.6 | 258.3 | 468.2 | 494.6 | 4,502 | 20,258 | 246,622 |
| null | idle | 1,000 | 0 | 263.9 | 295.3 | 391.4 | - | 130 | 13,706 | 34,615 |
| null | c25 | 63,032 | 0 | 20.8 | 21.6 | 28.8 | 37.8 | 2,581 | 15,416 | 109,469 |
| null | c50 | 126,065 | 0 | 16.3 | 16.9 | 21.5 | 29.7 | 3,731 | 17,074 | 151,797 |
| null | c75 | 189,097 | 0 | 16.2 | 17.2 | 25.6 | 36.3 | 4,326 | 19,808 | 196,319 |
| null | c90 | 226,916 | 0 | 13.6 | 16.1 | 26.2 | 41.2 | 4,472 | 20,556 | 228,306 |
| null | burst | 126,065 | 0 | 2797.6 | 3811.3 | 4802.6 | 4886.5 | 2,131 | 17,120 | 266,397 |
| null | ladder1 | 68,537 | 0 | 18.2 | 20.7 | 28.8 | 39.7 | 2,621 | 15,532 | 117,671 |
| null | ladder2 | 137,073 | 0 | 16.1 | 17.0 | 21.5 | 29.9 | 3,776 | 17,396 | 163,333 |
| null | ladder3 | 205,610 | 0 | 14.7 | 17.0 | 25.7 | 37.7 | 4,392 | 20,314 | 210,666 |
| null | ladder4 | 246,732 | 0 | 31.0 | 35.5 | 53.5 | 127.5 | 4,502 | 20,431 | 246,622 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 226,509 ops/s (server CPU 4,502 ms, generator CPU 20,557 ms, 226,402 ops per server CPU s)
- tokio-twin: 226,280 ops/s (server CPU 4,502 ms, generator CPU 20,542 ms, 226,359 ops per server CPU s)
- tokio-final: 226,426 ops/s (server CPU 4,502 ms, generator CPU 20,557 ms, 226,404 ops per server CPU s)
- smol-base: 138,600 ops/s (server CPU 4,346 ms, generator CPU 17,478 ms, 143,990 ops per server CPU s)
- smol-twin: 140,734 ops/s (server CPU 4,356 ms, generator CPU 17,566 ms, 145,428 ops per server CPU s)
- smol-final: 174,761 ops/s (server CPU 4,501 ms, generator CPU 18,780 ms, 174,722 ops per server CPU s)
- monoio-base: 205,610 ops/s (server CPU 4,502 ms, generator CPU 19,653 ms, 205,976 ops per server CPU s)
- monoio-twin: 205,610 ops/s (server CPU 4,502 ms, generator CPU 19,640 ms, 205,930 ops per server CPU s)
- monoio-final: 205,610 ops/s (server CPU 4,502 ms, generator CPU 20,120 ms, 205,519 ops per server CPU s)
- glommio-base: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,560 ms, 137,042 ops per server CPU s)
- glommio-twin: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,544 ms, 137,042 ops per server CPU s)
- glommio-final: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,546 ms, 137,042 ops per server CPU s)
- compio-base: 187,356 ops/s (server CPU 4,501 ms, generator CPU 19,094 ms, 187,294 ops per server CPU s)
- compio-twin: 188,654 ops/s (server CPU 4,501 ms, generator CPU 19,113 ms, 188,591 ops per server CPU s)
- compio-final: 194,168 ops/s (server CPU 4,502 ms, generator CPU 19,330 ms, 194,318 ops per server CPU s)
- mini-knob: 228,668 ops/s (server CPU 4,503 ms, generator CPU 20,536 ms, 228,550 ops per server CPU s)
- null: 246,732 ops/s (server CPU 4,502 ms, generator CPU 20,431 ms, 246,622 ops per server CPU s)

Pairs, Holm over 30 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 1.00x | 0.998 to 1.003 | 0.39 | 4,502 / 4,503 | 18,734 / 18,752 | 271,687 / 271,528 | could not tell |
| smol-final over smol-base | 2.43x | 2.361 to 2.518 | 0.0015 | 4,501 / 4,502 | 17,106 / 17,885 | 603,229 / 248,463 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 0.99x | 0.972 to 0.997 | 0.3 | 4,502 / 4,502 | 19,690 / 19,826 | 242,532 / 245,678 | could not tell |
| glommio-final over glommio-base | 1.00x | 0.997 to 1.002 | 0.88 | 4,506 / 4,496 | 18,070 / 18,061 | 273,413 / 273,668 | could not tell |
| compio-final over compio-base | 1.04x | 1.021 to 1.052 | 0.031 | 4,502 / 4,502 | 19,726 / 19,314 | 233,520 / 224,688 | could not tell |
| tokio-base over smol-base | 1.09x | 1.088 to 1.097 | 0.0015 | 4,503 / 4,502 | 18,752 / 17,885 | 271,528 / 248,463 | tokio-base ahead |
| tokio-base over monoio-base | 1.11x | 1.089 to 1.115 | 0.0015 | 4,503 / 4,502 | 18,752 / 19,826 | 271,528 / 245,678 | tokio-base ahead |
| tokio-base over glommio-base | 0.99x | 0.990 to 0.995 | 0.0015 | 4,503 / 4,496 | 18,752 / 18,061 | 271,528 / 273,668 | could not tell |
| tokio-base over compio-base | 1.21x | 1.195 to 1.221 | 0.0015 | 4,503 / 4,502 | 18,752 / 19,314 | 271,528 / 224,688 | tokio-base ahead |
| smol-base over monoio-base | 1.01x | 0.996 to 1.021 | 0.031 | 4,502 / 4,502 | 17,885 / 19,826 | 248,463 / 245,678 | could not tell |
| smol-base over glommio-base | 0.91x | 0.905 to 0.912 | 0.0015 | 4,502 / 4,496 | 17,885 / 18,061 | 248,463 / 273,668 | glommio-base ahead |
| smol-base over compio-base | 1.11x | 1.093 to 1.117 | 0.0015 | 4,502 / 4,502 | 17,885 / 19,314 | 248,463 / 224,688 | smol-base ahead |
| monoio-base over glommio-base | 0.90x | 0.890 to 0.912 | 0.0015 | 4,502 / 4,496 | 19,826 / 18,061 | 245,678 / 273,668 | glommio-base ahead |
| monoio-base over compio-base | 1.09x | 1.077 to 1.111 | 0.0015 | 4,502 / 4,502 | 19,826 / 19,314 | 245,678 / 224,688 | monoio-base ahead |
| glommio-base over compio-base | 1.22x | 1.203 to 1.230 | 0.0015 | 4,496 / 4,502 | 18,061 / 19,314 | 273,668 / 224,688 | glommio-base ahead |
| tokio-final over smol-final | 0.45x | 0.435 to 0.463 | 0.0015 | 4,502 / 4,501 | 18,734 / 17,106 | 271,687 / 603,229 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 1.12x | 1.114 to 1.127 | 0.0015 | 4,502 / 4,502 | 18,734 / 19,690 | 271,687 / 242,532 | tokio-final ahead |
| tokio-final over glommio-final | 0.99x | 0.991 to 0.996 | 0.0015 | 4,502 / 4,506 | 18,734 / 18,070 | 271,687 / 273,413 | could not tell |
| tokio-final over compio-final | 1.16x | 1.152 to 1.181 | 0.0015 | 4,502 / 4,502 | 18,734 / 19,726 | 271,687 / 233,520 | tokio-final ahead |
| tokio-final over mini-knob | 0.99x | 0.988 to 0.993 | 0.0015 | 4,502 / 4,502 | 18,734 / 18,854 | 271,687 / 274,221 | could not tell |
| smol-final over monoio-final | 2.49x | 2.417 to 2.581 | 0.0015 | 4,501 / 4,502 | 17,106 / 19,690 | 603,229 / 242,532 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 2.21x | 2.145 to 2.286 | 0.0015 | 4,501 / 4,506 | 17,106 / 18,070 | 603,229 / 273,413 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 2.58x | 2.509 to 2.686 | 0.0015 | 4,501 / 4,502 | 17,106 / 19,726 | 603,229 / 233,520 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 2.20x | 2.139 to 2.279 | 0.0015 | 4,501 / 4,502 | 17,106 / 18,854 | 603,229 / 274,221 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 0.89x | 0.881 to 0.892 | 0.0015 | 4,502 / 4,506 | 19,690 / 18,070 | 242,532 / 273,413 | glommio-final ahead |
| monoio-final over compio-final | 1.04x | 1.027 to 1.055 | 0.0015 | 4,502 / 4,502 | 19,690 / 19,726 | 242,532 / 233,520 | could not tell |
| monoio-final over mini-knob | 0.88x | 0.879 to 0.889 | 0.0015 | 4,502 / 4,502 | 19,690 / 18,854 | 242,532 / 274,221 | mini-knob ahead |
| glommio-final over compio-final | 1.17x | 1.160 to 1.190 | 0.0015 | 4,506 / 4,502 | 18,070 / 19,726 | 273,413 / 233,520 | glommio-final ahead |
| glommio-final over mini-knob | 1.00x | 0.995 to 1.000 | 0.085 | 4,506 / 4,502 | 18,070 / 18,854 | 273,413 / 274,221 | could not tell |
| compio-final over mini-knob | 0.85x | 0.839 to 0.860 | 0.0015 | 4,502 / 4,502 | 19,726 / 18,854 | 233,520 / 274,221 | mini-knob ahead |

# Throughput, host file art2-rtput-1798021656-24936/host-1/host-1.jsonl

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
| tokio-base | 20 | 0 | 319,696 | 318,990 to 320,902 | 3,502 | 14,042 | 319,775 |
| tokio-twin | 20 | 0 | 319,478 | 318,877 to 319,888 | 3,502 | 14,076 | 319,370 |
| tokio-final | 20 | 0 | 320,140 | 319,647 to 320,645 | 3,502 | 14,077 | 320,044 |
| smol-base | 20 | 0 | 294,911 | 294,061 to 296,329 | 3,502 | 14,170 | 294,918 |
| smol-twin | 20 | 0 | 294,942 | 293,764 to 296,966 | 3,502 | 14,172 | 295,271 |
| smol-final | 20 | 0 | 759,876 | 735,607 to 782,888 | 3,499 | 13,673 | 758,903 |
| monoio-base | 20 | 0 | 283,387 | 282,349 to 283,813 | 3,501 | 16,143 | 283,441 |
| monoio-twin | 20 | 0 | 282,465 | 280,082 to 284,474 | 3,501 | 16,229 | 282,343 |
| monoio-final | 20 | 0 | 284,125 | 282,545 to 285,570 | 3,502 | 16,168 | 284,003 |
| glommio-base | 20 | 0 | 327,197 | 326,198 to 327,769 | 3,502 | 13,559 | 326,927 |
| glommio-twin | 20 | 0 | 327,380 | 326,412 to 328,572 | 3,502 | 13,564 | 327,193 |
| glommio-final | 20 | 0 | 327,371 | 326,374 to 327,921 | 3,502 | 13,559 | 327,183 |
| compio-base | 20 | 0 | 263,290 | 260,255 to 266,215 | 3,501 | 15,986 | 263,356 |
| compio-twin | 20 | 0 | 266,488 | 263,151 to 269,065 | 3,501 | 16,037 | 266,336 |
| compio-final | 20 | 0 | 272,118 | 271,165 to 273,915 | 3,501 | 15,918 | 272,040 |
| mini-knob | 20 | 0 | 323,279 | 322,471 to 323,786 | 3,502 | 14,044 | 323,330 |
| null | 20 | 0 | 258,020 | 257,446 to 258,883 | 3,501 | 15,888 | 257,947 |

Dropped runs (generator lag over its limit): 0
TCP_NODELAY is off in smol-final: with an open loop several echoes can be under way on one connection, and the kernel may merge or
delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.

Twin floor, tokio-twin over tokio-base: ratio 0.999, interval 0.995 to 1.002
Twin floor, smol-twin over smol-base: ratio 1.000, interval 0.994 to 1.008
Twin floor, monoio-twin over monoio-base: ratio 0.997, interval 0.988 to 1.005
Twin floor, glommio-twin over glommio-base: ratio 1.001, interval 0.997 to 1.006
Twin floor, compio-twin over compio-base: ratio 1.012, interval 0.995 to 1.026
Floor used: 1.026
Null server: 258,020 ops/s, 0.34 times the fastest runtime (smol-final, 759,876 ops/s); information only

Curve and ladder, medians over valid runs (latency from the intended send time, us).
Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).
p99.9: over the runs that recorded it, which takes more than 100,000 samples.

| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|---|---|---|
| tokio-base | idle | 1,000 | 0 | 257.4 | 301.6 | 395.9 | - | 140 | 13,694 | 32,143 |
| tokio-base | c25 | 79,924 | 0 | 17.0 | 17.4 | 22.3 | 27.1 | 2,671 | 15,934 | 134,399 |
| tokio-base | c50 | 159,848 | 0 | 16.0 | 17.0 | 24.6 | 36.4 | 4,311 | 18,234 | 167,254 |
| tokio-base | c75 | 239,772 | 0 | 161.0 | 187.1 | 232.7 | 259.2 | 4,502 | 20,615 | 239,719 |
| tokio-base | c90 | 287,727 | 0 | 260.2 | 392.6 | 643.8 | 707.6 | 4,502 | 19,014 | 287,803 |
| tokio-base | burst | 159,848 | 0 | 2331.6 | 3365.9 | 4519.9 | 4696.1 | 1,946 | 15,074 | 368,838 |
| tokio-base | ladder1 | 68,537 | 0 | 17.7 | 21.1 | 29.9 | 46.4 | 2,751 | 15,596 | 112,111 |
| tokio-base | ladder2 | 137,073 | 0 | 16.0 | 17.0 | 21.9 | 29.2 | 3,931 | 17,531 | 156,914 |
| tokio-base | ladder3 | 205,610 | 0 | 15.8 | 19.5 | 32.2 | 41.7 | 4,481 | 19,674 | 206,482 |
| tokio-base | ladder4 | 246,732 | 0 | 229.9 | 246.7 | 416.1 | 467.5 | 4,502 | 20,507 | 246,622 |
| tokio-twin | idle | 1,000 | 0 | 257.6 | 304.3 | 415.7 | - | 140 | 13,694 | 32,143 |
| tokio-twin | c25 | 79,869 | 0 | 17.0 | 17.4 | 22.4 | 27.1 | 2,671 | 15,932 | 134,366 |
| tokio-twin | c50 | 159,739 | 0 | 16.0 | 17.0 | 24.5 | 35.6 | 4,306 | 18,236 | 166,878 |
| tokio-twin | c75 | 239,608 | 0 | 150.3 | 183.7 | 229.0 | 254.2 | 4,502 | 20,626 | 239,660 |
| tokio-twin | c90 | 287,530 | 0 | 261.1 | 393.6 | 642.6 | 707.6 | 4,502 | 19,040 | 287,517 |
| tokio-twin | burst | 159,739 | 0 | 2323.5 | 3358.7 | 4507.6 | 4694.0 | 1,951 | 15,080 | 367,473 |
| tokio-twin | ladder1 | 68,537 | 0 | 17.7 | 21.1 | 30.0 | 46.4 | 2,751 | 15,596 | 112,111 |
| tokio-twin | ladder2 | 137,073 | 0 | 16.0 | 17.0 | 21.8 | 29.1 | 3,926 | 17,526 | 157,114 |
| tokio-twin | ladder3 | 205,610 | 0 | 15.9 | 19.8 | 32.4 | 42.5 | 4,482 | 19,620 | 206,459 |
| tokio-twin | ladder4 | 246,732 | 0 | 230.5 | 246.8 | 418.0 | 470.9 | 4,502 | 20,482 | 246,622 |
| tokio-final | idle | 1,000 | 0 | 261.3 | 307.1 | 432.0 | - | 140 | 13,694 | 32,143 |
| tokio-final | c25 | 80,035 | 0 | 16.9 | 17.4 | 22.2 | 27.1 | 2,676 | 15,921 | 134,527 |
| tokio-final | c50 | 160,070 | 0 | 16.0 | 17.0 | 24.7 | 35.9 | 4,301 | 18,243 | 167,116 |
| tokio-final | c75 | 240,105 | 0 | 182.2 | 198.1 | 244.7 | 271.6 | 4,502 | 20,617 | 240,085 |
| tokio-final | c90 | 288,126 | 0 | 261.7 | 394.4 | 642.3 | 705.5 | 4,502 | 19,014 | 288,001 |
| tokio-final | burst | 160,070 | 0 | 2345.0 | 3420.2 | 4515.8 | 4696.1 | 1,951 | 15,060 | 368,546 |
| tokio-final | ladder1 | 68,537 | 0 | 17.7 | 21.2 | 29.8 | 46.4 | 2,751 | 15,606 | 112,111 |
| tokio-final | ladder2 | 137,073 | 0 | 16.0 | 17.0 | 21.7 | 29.0 | 3,931 | 17,530 | 156,914 |
| tokio-final | ladder3 | 205,610 | 0 | 15.5 | 19.0 | 32.0 | 41.6 | 4,481 | 19,748 | 206,482 |
| tokio-final | ladder4 | 246,732 | 0 | 229.7 | 246.3 | 415.2 | 468.0 | 4,502 | 20,504 | 246,622 |
| smol-base | idle | 1,000 | 0 | 254.9 | 302.0 | 424.8 | - | 140 | 13,695 | 32,143 |
| smol-base | c25 | 73,728 | 0 | 17.7 | 18.2 | 23.8 | 29.1 | 2,811 | 15,749 | 118,327 |
| smol-base | c50 | 147,456 | 0 | 16.6 | 17.7 | 24.1 | 31.5 | 4,366 | 17,838 | 151,896 |
| smol-base | c75 | 221,183 | 0 | 219.5 | 241.9 | 299.5 | 480.6 | 4,502 | 20,496 | 221,193 |
| smol-base | c90 | 265,420 | 0 | 331.6 | 481.7 | 663.0 | 706.0 | 4,502 | 18,034 | 265,509 |
| smol-base | burst | 147,456 | 0 | 2113.5 | 3009.5 | 4111.4 | 4335.6 | 1,780 | 14,860 | 373,178 |
| smol-base | ladder1 | 68,537 | 0 | 18.0 | 19.9 | 27.4 | 38.6 | 2,861 | 15,596 | 107,800 |
| smol-base | ladder2 | 137,073 | 0 | 16.5 | 17.6 | 23.3 | 30.0 | 4,251 | 17,558 | 145,102 |
| smol-base | ladder3 | 205,610 | 0 | 29.4 | 37.4 | 66.6 | 80.9 | 4,501 | 20,314 | 205,564 |
| smol-base | ladder4 | 246,732 | 0 | 299.0 | 427.4 | 583.9 | 628.7 | 4,502 | 18,439 | 246,622 |
| smol-twin | idle | 1,000 | 0 | 256.5 | 304.4 | 425.0 | - | 140 | 13,695 | 32,143 |
| smol-twin | c25 | 73,736 | 0 | 17.7 | 18.2 | 23.7 | 28.8 | 2,811 | 15,757 | 118,281 |
| smol-twin | c50 | 147,471 | 0 | 16.6 | 17.7 | 24.2 | 31.7 | 4,371 | 17,844 | 151,823 |
| smol-twin | c75 | 221,207 | 0 | 225.4 | 246.3 | 354.4 | 491.9 | 4,502 | 20,461 | 221,108 |
| smol-twin | c90 | 265,448 | 0 | 332.9 | 485.1 | 666.4 | 704.5 | 4,502 | 18,038 | 265,507 |
| smol-twin | burst | 147,471 | 0 | 2136.1 | 2992.1 | 4084.7 | 4300.8 | 1,770 | 14,829 | 375,947 |
| smol-twin | ladder1 | 68,537 | 0 | 18.0 | 19.8 | 27.2 | 38.5 | 2,861 | 15,594 | 107,800 |
| smol-twin | ladder2 | 137,073 | 0 | 16.6 | 17.7 | 23.4 | 30.1 | 4,261 | 17,566 | 144,761 |
| smol-twin | ladder3 | 205,610 | 0 | 28.8 | 36.4 | 66.3 | 80.6 | 4,501 | 20,324 | 205,564 |
| smol-twin | ladder4 | 246,732 | 0 | 297.1 | 425.7 | 582.4 | 623.1 | 4,502 | 18,421 | 246,622 |
| smol-final | idle | 1,000 | 0 | 254.7 | 300.8 | 393.2 | - | 140 | 13,695 | 32,143 |
| smol-final | c25 | 189,969 | 0 | 23.8 | 29.2 | 46.3 | 57.5 | 4,501 | 19,766 | 191,390 |
| smol-final | c50 | 379,938 | 0 | 343.0 | 412.2 | 530.4 | 579.1 | 4,497 | 19,582 | 379,348 |
| smol-final | c75 | 569,907 | 0 | 460.4 | 647.4 | 795.4 | 850.7 | 4,499 | 17,796 | 570,034 |
| smol-final | c90 | 683,888 | 0 | 481.5 | 719.6 | 887.3 | 917.5 | 4,501 | 17,463 | 683,812 |
| smol-final | burst | 379,938 | 0 | 2351.1 | 10092.5 | 10240.0 | 10313.7 | 1,788 | 14,368 | 964,622 |
| smol-final | ladder1 | 68,537 | 0 | 18.0 | 19.9 | 27.3 | 38.6 | 2,861 | 15,597 | 107,800 |
| smol-final | ladder2 | 137,073 | 0 | 16.5 | 17.6 | 23.3 | 29.9 | 4,251 | 17,541 | 145,102 |
| smol-final | ladder3 | 205,610 | 0 | 28.4 | 35.1 | 63.4 | 79.0 | 4,501 | 20,330 | 205,564 |
| smol-final | ladder4 | 246,732 | 0 | 268.8 | 269.6 | 277.5 | 293.2 | 4,249 | 20,412 | 261,307 |
| monoio-base | idle | 1,000 | 0 | 261.8 | 306.2 | 407.0 | - | 150 | 13,694 | 30,000 |
| monoio-base | c25 | 70,847 | 0 | 17.5 | 19.1 | 29.6 | 42.7 | 2,781 | 15,666 | 114,464 |
| monoio-base | c50 | 141,694 | 0 | 16.4 | 17.5 | 24.1 | 33.0 | 4,401 | 17,646 | 144,790 |
| monoio-base | c75 | 212,541 | 0 | 52.2 | 59.1 | 81.1 | 92.6 | 4,502 | 19,706 | 212,526 |
| monoio-base | c90 | 255,049 | 0 | 188.7 | 210.2 | 268.7 | 302.8 | 4,502 | 19,562 | 255,015 |
| monoio-base | burst | 141,694 | 0 | 2902.0 | 4011.0 | 5083.1 | 5185.5 | 2,256 | 17,354 | 282,575 |
| monoio-base | ladder1 | 68,537 | 0 | 17.6 | 20.9 | 31.0 | 43.0 | 2,781 | 15,612 | 110,901 |
| monoio-base | ladder2 | 137,073 | 0 | 16.4 | 17.4 | 24.0 | 33.9 | 4,351 | 17,544 | 141,767 |
| monoio-base | ladder3 | 205,610 | 0 | 42.3 | 48.6 | 69.7 | 80.0 | 4,501 | 19,420 | 205,564 |
| monoio-base | ladder4 | 246,732 | 0 | 164.9 | 178.4 | 224.1 | 253.1 | 4,502 | 19,800 | 246,622 |
| monoio-twin | idle | 1,000 | 0 | 262.5 | 310.1 | 427.4 | - | 150 | 13,694 | 30,000 |
| monoio-twin | c25 | 70,616 | 0 | 17.5 | 19.2 | 29.0 | 42.7 | 2,781 | 15,661 | 114,183 |
| monoio-twin | c50 | 141,232 | 0 | 16.4 | 17.4 | 24.0 | 32.7 | 4,391 | 17,626 | 144,537 |
| monoio-twin | c75 | 211,848 | 0 | 53.2 | 60.0 | 81.1 | 95.4 | 4,502 | 19,716 | 211,778 |
| monoio-twin | c90 | 254,218 | 0 | 190.0 | 211.3 | 265.9 | 299.1 | 4,502 | 19,780 | 254,089 |
| monoio-twin | burst | 141,232 | 0 | 2892.8 | 4013.1 | 5079.0 | 5181.4 | 2,251 | 17,326 | 282,502 |
| monoio-twin | ladder1 | 68,537 | 0 | 17.7 | 20.9 | 31.0 | 43.1 | 2,781 | 15,604 | 110,901 |
| monoio-twin | ladder2 | 137,073 | 0 | 16.4 | 17.4 | 24.0 | 34.1 | 4,346 | 17,521 | 141,930 |
| monoio-twin | ladder3 | 205,610 | 0 | 41.7 | 47.9 | 69.2 | 79.1 | 4,501 | 19,404 | 205,564 |
| monoio-twin | ladder4 | 246,732 | 0 | 168.4 | 181.6 | 225.2 | 251.4 | 4,502 | 19,818 | 246,622 |
| monoio-final | idle | 1,000 | 0 | 260.7 | 305.5 | 399.1 | - | 150 | 13,694 | 30,000 |
| monoio-final | c25 | 71,031 | 0 | 17.4 | 18.9 | 27.8 | 41.5 | 2,781 | 15,662 | 115,114 |
| monoio-final | c50 | 142,062 | 0 | 16.0 | 17.1 | 23.0 | 34.0 | 4,201 | 17,687 | 152,293 |
| monoio-final | c75 | 213,094 | 0 | 18.1 | 22.3 | 50.3 | 62.5 | 4,503 | 20,327 | 213,229 |
| monoio-final | c90 | 255,712 | 0 | 198.5 | 219.6 | 286.7 | 320.4 | 4,502 | 19,609 | 255,766 |
| monoio-final | burst | 142,062 | 0 | 2891.8 | 4007.9 | 5095.4 | 5195.8 | 2,266 | 17,360 | 282,713 |
| monoio-final | ladder1 | 68,537 | 0 | 17.6 | 20.9 | 30.2 | 42.1 | 2,781 | 15,606 | 110,901 |
| monoio-final | ladder2 | 137,073 | 0 | 16.1 | 17.2 | 22.2 | 30.1 | 4,096 | 17,550 | 150,593 |
| monoio-final | ladder3 | 205,610 | 0 | 16.1 | 18.9 | 36.2 | 49.4 | 4,492 | 20,330 | 205,976 |
| monoio-final | ladder4 | 246,732 | 0 | 169.5 | 183.1 | 231.1 | 263.9 | 4,502 | 19,740 | 246,622 |
| glommio-base | idle | 1,000 | 0 | 271.9 | 316.4 | 426.2 | - | 260 | 13,694 | 17,308 |
| glommio-base | c25 | 81,799 | 0 | 19.9 | 21.1 | 26.5 | 31.6 | 4,501 | 16,058 | 81,781 |
| glommio-base | c50 | 163,598 | 0 | 232.9 | 239.1 | 260.0 | 268.4 | 4,501 | 18,732 | 163,562 |
| glommio-base | c75 | 245,398 | 0 | 249.5 | 321.0 | 471.3 | 512.4 | 4,502 | 19,426 | 245,288 |
| glommio-base | c90 | 294,477 | 0 | 305.4 | 450.8 | 609.3 | 648.7 | 4,502 | 18,263 | 294,304 |
| glommio-base | burst | 163,598 | 0 | 2300.9 | 3372.0 | 4522.0 | 4714.5 | 1,966 | 15,028 | 374,262 |
| glommio-base | ladder1 | 68,537 | 0 | 21.1 | 21.8 | 25.9 | 32.0 | 4,451 | 15,710 | 69,291 |
| glommio-base | ladder2 | 137,073 | 0 | 37.7 | 40.9 | 59.4 | 66.1 | 4,501 | 17,640 | 137,042 |
| glommio-base | ladder3 | 205,610 | 0 | 259.7 | 268.4 | 291.1 | 302.6 | 4,502 | 19,812 | 205,541 |
| glommio-base | ladder4 | 246,732 | 0 | 248.9 | 324.7 | 474.9 | 515.1 | 4,502 | 19,434 | 246,622 |
| glommio-twin | idle | 1,000 | 0 | 270.3 | 312.6 | 412.9 | - | 250 | 13,694 | 18,000 |
| glommio-twin | c25 | 81,845 | 0 | 19.8 | 21.0 | 26.4 | 31.8 | 4,501 | 16,044 | 81,827 |
| glommio-twin | c50 | 163,690 | 0 | 231.7 | 237.9 | 259.2 | 268.0 | 4,501 | 18,760 | 163,654 |
| glommio-twin | c75 | 245,535 | 0 | 249.7 | 321.7 | 474.2 | 515.6 | 4,501 | 19,434 | 245,426 |
| glommio-twin | c90 | 294,642 | 0 | 305.3 | 451.2 | 608.0 | 648.2 | 4,502 | 18,289 | 294,692 |
| glommio-twin | burst | 163,690 | 0 | 2291.7 | 3312.6 | 4497.4 | 4714.5 | 1,976 | 14,990 | 372,781 |
| glommio-twin | ladder1 | 68,537 | 0 | 21.0 | 21.8 | 25.9 | 31.7 | 4,451 | 15,709 | 69,291 |
| glommio-twin | ladder2 | 137,073 | 0 | 37.3 | 40.1 | 58.2 | 66.0 | 4,501 | 17,661 | 137,042 |
| glommio-twin | ladder3 | 205,610 | 0 | 257.9 | 266.8 | 289.4 | 300.8 | 4,501 | 19,813 | 205,564 |
| glommio-twin | ladder4 | 246,732 | 0 | 248.4 | 322.3 | 473.1 | 513.9 | 4,502 | 19,448 | 246,622 |
| glommio-final | idle | 1,000 | 0 | 272.8 | 317.4 | 411.6 | - | 280 | 13,694 | 16,071 |
| glommio-final | c25 | 81,843 | 0 | 19.2 | 19.7 | 24.4 | 29.8 | 4,501 | 16,010 | 81,825 |
| glommio-final | c50 | 163,685 | 0 | 233.7 | 239.4 | 260.5 | 268.3 | 4,501 | 18,740 | 163,649 |
| glommio-final | c75 | 245,528 | 0 | 249.6 | 319.5 | 473.3 | 513.7 | 4,502 | 19,438 | 245,665 |
| glommio-final | c90 | 294,633 | 0 | 304.8 | 449.7 | 608.0 | 647.4 | 4,505 | 18,280 | 294,396 |
| glommio-final | burst | 163,685 | 0 | 2270.2 | 3317.8 | 4515.8 | 4720.6 | 1,976 | 15,012 | 372,625 |
| glommio-final | ladder1 | 68,537 | 0 | 19.4 | 20.1 | 24.6 | 30.1 | 4,501 | 15,624 | 68,522 |
| glommio-final | ladder2 | 137,073 | 0 | 38.0 | 41.5 | 60.2 | 66.6 | 4,501 | 17,647 | 137,042 |
| glommio-final | ladder3 | 205,610 | 0 | 258.2 | 267.1 | 289.7 | 300.8 | 4,502 | 19,801 | 205,519 |
| glommio-final | ladder4 | 246,732 | 0 | 248.8 | 324.0 | 474.1 | 514.4 | 4,502 | 19,429 | 246,622 |
| compio-base | idle | 1,000 | 0 | 259.9 | 310.8 | 447.6 | - | 155 | 13,694 | 29,062 |
| compio-base | c25 | 65,823 | 0 | 18.2 | 21.7 | 31.1 | 42.6 | 2,811 | 15,519 | 105,373 |
| compio-base | c50 | 131,645 | 0 | 16.5 | 17.5 | 24.0 | 34.8 | 4,306 | 17,382 | 137,708 |
| compio-base | c75 | 197,468 | 0 | 52.0 | 59.0 | 80.7 | 93.8 | 4,501 | 19,387 | 197,636 |
| compio-base | c90 | 236,961 | 0 | 191.7 | 211.3 | 282.6 | 319.1 | 4,502 | 19,493 | 236,856 |
| compio-base | burst | 131,645 | 0 | 2829.3 | 3910.7 | 4962.3 | 5040.1 | 2,191 | 17,186 | 268,688 |
| compio-base | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 30.2 | 43.0 | 2,811 | 15,618 | 109,718 |
| compio-base | ladder2 | 137,073 | 0 | 16.5 | 17.5 | 24.1 | 33.7 | 4,372 | 17,521 | 141,102 |
| compio-base | ladder3 | 205,610 | 0 | 64.0 | 71.4 | 98.3 | 112.7 | 4,501 | 19,572 | 205,564 |
| compio-base | ladder4 | 246,732 | 0 | 222.7 | 247.9 | 325.4 | 363.9 | 4,502 | 19,659 | 246,622 |
| compio-twin | idle | 1,000 | 0 | 263.6 | 314.0 | 442.0 | - | 150 | 13,694 | 30,000 |
| compio-twin | c25 | 66,622 | 0 | 18.1 | 21.5 | 30.9 | 43.0 | 2,811 | 15,574 | 106,900 |
| compio-twin | c50 | 133,244 | 0 | 16.6 | 17.6 | 24.2 | 34.4 | 4,326 | 17,481 | 138,568 |
| compio-twin | c75 | 199,866 | 0 | 52.6 | 59.8 | 81.9 | 92.9 | 4,501 | 19,424 | 200,044 |
| compio-twin | c90 | 239,839 | 0 | 206.8 | 228.5 | 298.0 | 340.5 | 4,502 | 19,460 | 239,832 |
| compio-twin | burst | 133,244 | 0 | 2842.6 | 3932.2 | 5005.3 | 5113.9 | 2,206 | 17,180 | 269,769 |
| compio-twin | ladder1 | 68,537 | 0 | 17.8 | 20.7 | 30.2 | 42.9 | 2,821 | 15,607 | 109,329 |
| compio-twin | ladder2 | 137,073 | 0 | 16.5 | 17.6 | 24.1 | 33.5 | 4,381 | 17,545 | 140,796 |
| compio-twin | ladder3 | 205,610 | 0 | 64.2 | 71.6 | 98.9 | 112.0 | 4,501 | 19,584 | 205,564 |
| compio-twin | ladder4 | 246,732 | 0 | 232.4 | 256.5 | 343.2 | 375.2 | 4,502 | 19,572 | 246,622 |
| compio-final | idle | 1,000 | 0 | 263.4 | 320.9 | 424.1 | - | 150 | 13,694 | 30,000 |
| compio-final | c25 | 68,029 | 0 | 17.8 | 21.0 | 30.9 | 43.1 | 2,811 | 15,596 | 108,867 |
| compio-final | c50 | 136,059 | 0 | 16.5 | 17.5 | 24.1 | 34.0 | 4,371 | 17,518 | 140,416 |
| compio-final | c75 | 204,088 | 0 | 61.6 | 69.3 | 95.5 | 110.3 | 4,501 | 19,572 | 204,399 |
| compio-final | c90 | 244,906 | 0 | 192.6 | 212.0 | 284.7 | 320.8 | 4,502 | 19,437 | 244,743 |
| compio-final | burst | 136,059 | 0 | 2888.7 | 4015.1 | 5107.7 | 5226.5 | 2,266 | 17,232 | 269,926 |
| compio-final | ladder1 | 68,537 | 0 | 17.8 | 20.8 | 30.2 | 43.0 | 2,811 | 15,611 | 109,718 |
| compio-final | ladder2 | 137,073 | 0 | 16.5 | 17.6 | 24.3 | 33.7 | 4,371 | 17,539 | 141,118 |
| compio-final | ladder3 | 205,610 | 0 | 63.2 | 70.8 | 97.2 | 109.1 | 4,501 | 19,583 | 205,564 |
| compio-final | ladder4 | 246,732 | 0 | 195.6 | 216.3 | 293.5 | 324.5 | 4,502 | 19,598 | 246,622 |
| mini-knob | idle | 1,000 | 0 | 261.5 | 304.8 | 465.8 | - | 140 | 13,694 | 32,143 |
| mini-knob | c25 | 80,820 | 0 | 16.9 | 17.3 | 22.4 | 27.2 | 2,646 | 15,947 | 137,448 |
| mini-knob | c50 | 161,639 | 0 | 16.0 | 16.9 | 24.4 | 36.6 | 4,256 | 18,283 | 170,972 |
| mini-knob | c75 | 242,459 | 0 | 167.7 | 187.9 | 239.6 | 260.7 | 4,502 | 20,646 | 242,474 |
| mini-knob | c90 | 290,951 | 0 | 249.5 | 406.3 | 548.1 | 631.6 | 4,502 | 19,197 | 290,980 |
| mini-knob | burst | 161,639 | 0 | 2316.3 | 3381.2 | 4534.3 | 4712.4 | 1,985 | 15,120 | 366,810 |
| mini-knob | ladder1 | 68,537 | 0 | 17.8 | 21.2 | 31.0 | 46.4 | 2,711 | 15,600 | 113,765 |
| mini-knob | ladder2 | 137,073 | 0 | 16.0 | 17.0 | 21.7 | 28.5 | 3,841 | 17,547 | 160,590 |
| mini-knob | ladder3 | 205,610 | 0 | 14.2 | 17.3 | 27.7 | 38.9 | 4,432 | 20,368 | 208,788 |
| mini-knob | ladder4 | 246,732 | 0 | 218.6 | 235.7 | 362.8 | 458.6 | 4,502 | 20,704 | 246,622 |
| null | idle | 1,000 | 0 | 259.5 | 314.4 | 447.2 | - | 130 | 13,694 | 34,615 |
| null | c25 | 64,505 | 0 | 20.8 | 21.7 | 30.7 | 40.7 | 2,631 | 15,507 | 110,374 |
| null | c50 | 129,010 | 0 | 16.1 | 16.7 | 21.6 | 29.0 | 3,756 | 17,294 | 154,656 |
| null | c75 | 193,515 | 0 | 15.8 | 17.4 | 27.4 | 37.4 | 4,272 | 20,132 | 203,971 |
| null | c90 | 232,218 | 0 | 13.4 | 16.4 | 26.8 | 40.4 | 4,468 | 20,506 | 233,937 |
| null | burst | 129,010 | 0 | 2800.6 | 3828.7 | 4812.8 | 4911.1 | 2,126 | 17,058 | 273,206 |
| null | ladder1 | 68,537 | 0 | 18.0 | 21.4 | 31.5 | 41.8 | 2,661 | 15,626 | 115,902 |
| null | ladder2 | 137,073 | 0 | 16.1 | 16.9 | 21.8 | 30.3 | 3,771 | 17,546 | 163,571 |
| null | ladder3 | 205,610 | 0 | 14.1 | 17.1 | 26.9 | 38.3 | 4,334 | 20,388 | 213,485 |
| null | ladder4 | 246,732 | 0 | 20.7 | 24.9 | 44.9 | 57.4 | 4,494 | 20,426 | 247,034 |

MST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:
- tokio-base: 205,610 ops/s (server CPU 4,481 ms, generator CPU 19,674 ms, 206,482 ops per server CPU s)
- tokio-twin: 205,610 ops/s (server CPU 4,482 ms, generator CPU 19,620 ms, 206,459 ops per server CPU s)
- tokio-final: 205,610 ops/s (server CPU 4,481 ms, generator CPU 19,748 ms, 206,482 ops per server CPU s)
- smol-base: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,314 ms, 205,564 ops per server CPU s)
- smol-twin: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,324 ms, 205,564 ops per server CPU s)
- smol-final: 205,610 ops/s (server CPU 4,501 ms, generator CPU 20,330 ms, 205,564 ops per server CPU s)
- monoio-base: 212,504 ops/s (server CPU 4,502 ms, generator CPU 19,700 ms, 212,433 ops per server CPU s)
- monoio-twin: 211,554 ops/s (server CPU 4,502 ms, generator CPU 19,695 ms, 211,460 ops per server CPU s)
- monoio-final: 213,094 ops/s (server CPU 4,503 ms, generator CPU 20,327 ms, 213,229 ops per server CPU s)
- glommio-base: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,640 ms, 137,042 ops per server CPU s)
- glommio-twin: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,661 ms, 137,042 ops per server CPU s)
- glommio-final: 137,073 ops/s (server CPU 4,501 ms, generator CPU 17,647 ms, 137,042 ops per server CPU s)
- compio-base: 205,610 ops/s (server CPU 4,501 ms, generator CPU 19,538 ms, 205,519 ops per server CPU s)
- compio-twin: 205,610 ops/s (server CPU 4,501 ms, generator CPU 19,551 ms, 205,519 ops per server CPU s)
- compio-final: 205,610 ops/s (server CPU 4,501 ms, generator CPU 19,592 ms, 205,564 ops per server CPU s)
- mini-knob: 205,610 ops/s (server CPU 4,432 ms, generator CPU 20,368 ms, 208,788 ops per server CPU s)
- null: 246,732 ops/s (server CPU 4,494 ms, generator CPU 20,426 ms, 247,034 ops per server CPU s)

Pairs, Holm over 30 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at c90 | generator CPU ms at c90 | ops per server CPU s at c90 | this host |
|---|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 1.00x | 0.998 to 1.004 | 0.82 | 4,502 / 4,502 | 19,014 / 19,014 | 288,001 / 287,803 | could not tell |
| smol-final over smol-base | 2.58x | 2.494 to 2.657 | 0.0015 | 4,501 / 4,502 | 17,463 / 18,034 | 683,812 / 265,509 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 1.00x | 0.997 to 1.009 | 0.47 | 4,502 / 4,502 | 19,609 / 19,562 | 255,766 / 255,015 | could not tell |
| glommio-final over glommio-base | 1.00x | 0.997 to 1.004 | 0.78 | 4,505 / 4,502 | 18,280 / 18,263 | 294,396 / 294,304 | could not tell |
| compio-final over compio-base | 1.03x | 1.021 to 1.047 | 0.013 | 4,502 / 4,502 | 19,437 / 19,493 | 244,743 / 236,856 | could not tell |
| tokio-base over smol-base | 1.08x | 1.078 to 1.089 | 0.0015 | 4,502 / 4,502 | 19,014 / 18,034 | 287,803 / 265,509 | tokio-base ahead |
| tokio-base over monoio-base | 1.13x | 1.125 to 1.134 | 0.0015 | 4,502 / 4,502 | 19,014 / 19,562 | 287,803 / 255,015 | tokio-base ahead |
| tokio-base over glommio-base | 0.98x | 0.974 to 0.981 | 0.0015 | 4,502 / 4,502 | 19,014 / 18,263 | 287,803 / 294,304 | could not tell |
| tokio-base over compio-base | 1.21x | 1.201 to 1.229 | 0.0015 | 4,502 / 4,502 | 19,014 / 19,493 | 287,803 / 236,856 | tokio-base ahead |
| smol-base over monoio-base | 1.04x | 1.037 to 1.047 | 0.0015 | 4,502 / 4,502 | 18,034 / 19,562 | 265,509 / 255,015 | could not tell |
| smol-base over glommio-base | 0.90x | 0.898 to 0.907 | 0.0015 | 4,502 / 4,502 | 18,034 / 18,263 | 265,509 / 294,304 | glommio-base ahead |
| smol-base over compio-base | 1.12x | 1.107 to 1.134 | 0.0015 | 4,502 / 4,502 | 18,034 / 19,493 | 265,509 / 236,856 | smol-base ahead |
| monoio-base over glommio-base | 0.87x | 0.863 to 0.869 | 0.0015 | 4,502 / 4,502 | 19,562 / 18,263 | 255,015 / 294,304 | glommio-base ahead |
| monoio-base over compio-base | 1.08x | 1.063 to 1.090 | 0.0015 | 4,502 / 4,502 | 19,562 / 19,493 | 255,015 / 236,856 | monoio-base ahead |
| glommio-base over compio-base | 1.24x | 1.228 to 1.258 | 0.0015 | 4,502 / 4,502 | 18,263 / 19,493 | 294,304 / 236,856 | glommio-base ahead |
| tokio-final over smol-final | 0.42x | 0.409 to 0.435 | 0.0015 | 4,502 / 4,501 | 19,014 / 17,463 | 288,001 / 683,812 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 1.13x | 1.121 to 1.133 | 0.0015 | 4,502 / 4,502 | 19,014 / 19,609 | 288,001 / 255,766 | tokio-final ahead |
| tokio-final over glommio-final | 0.98x | 0.976 to 0.981 | 0.0015 | 4,502 / 4,505 | 19,014 / 18,280 | 288,001 / 294,396 | could not tell |
| tokio-final over compio-final | 1.18x | 1.169 to 1.182 | 0.0015 | 4,502 / 4,502 | 19,014 / 19,437 | 288,001 / 244,743 | tokio-final ahead |
| tokio-final over mini-knob | 0.99x | 0.988 to 0.993 | 0.0015 | 4,502 / 4,502 | 19,014 / 19,197 | 288,001 / 290,980 | could not tell |
| smol-final over monoio-final | 2.67x | 2.588 to 2.762 | 0.0015 | 4,501 / 4,502 | 17,463 / 19,609 | 683,812 / 255,766 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 2.32x | 2.247 to 2.394 | 0.0015 | 4,501 / 4,505 | 17,463 / 18,280 | 683,812 / 294,396 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 2.79x | 2.701 to 2.880 | 0.0015 | 4,501 / 4,502 | 17,463 / 19,437 | 683,812 / 244,743 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 2.35x | 2.275 to 2.424 | 0.0015 | 4,501 / 4,502 | 17,463 / 19,197 | 683,812 / 290,980 | smol-final ahead; TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 0.87x | 0.863 to 0.873 | 0.0015 | 4,502 / 4,505 | 19,609 / 18,280 | 255,766 / 294,396 | glommio-final ahead |
| monoio-final over compio-final | 1.04x | 1.035 to 1.051 | 0.0015 | 4,502 / 4,502 | 19,609 / 19,437 | 255,766 / 244,743 | could not tell |
| monoio-final over mini-knob | 0.88x | 0.874 to 0.884 | 0.0015 | 4,502 / 4,502 | 19,609 / 19,197 | 255,766 / 290,980 | mini-knob ahead |
| glommio-final over compio-final | 1.20x | 1.194 to 1.209 | 0.0015 | 4,505 / 4,502 | 18,280 / 19,437 | 294,396 / 244,743 | glommio-final ahead |
| glommio-final over mini-knob | 1.01x | 1.009 to 1.016 | 0.024 | 4,505 / 4,502 | 18,280 / 19,197 | 294,396 / 290,980 | could not tell |
| compio-final over mini-knob | 0.84x | 0.838 to 0.848 | 0.0015 | 4,502 / 4,502 | 19,437 / 19,197 | 244,743 / 290,980 | mini-knob ahead |

# Both hosts

## echo64r

CPU figures at c90: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| tokio-final over tokio-base | 1.000 (0.998 to 1.003) | 1.001 (0.998 to 1.004) | 4,502 / 4,503; 4,502 / 4,502 | 18,734 / 18,752; 19,014 / 19,014 | 271,687 / 271,528; 288,001 / 287,803 | could not tell |
| smol-final over smol-base | 2.430 (2.361 to 2.518) | 2.577 (2.494 to 2.657) | 4,501 / 4,502; 4,501 / 4,502 | 17,106 / 17,885; 17,463 / 18,034 | 603,229 / 248,463; 683,812 / 265,509 | smol-final: win, 2.43x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over monoio-base | 0.987 (0.972 to 0.997) | 1.003 (0.997 to 1.009) | 4,502 / 4,502; 4,502 / 4,502 | 19,690 / 19,826; 19,609 / 19,562 | 242,532 / 245,678; 255,766 / 255,015 | could not tell |
| glommio-final over glommio-base | 1.000 (0.997 to 1.002) | 1.001 (0.997 to 1.004) | 4,506 / 4,496; 4,505 / 4,502 | 18,070 / 18,061; 18,280 / 18,263 | 273,413 / 273,668; 294,396 / 294,304 | could not tell |
| compio-final over compio-base | 1.040 (1.021 to 1.052) | 1.034 (1.021 to 1.047) | 4,502 / 4,502; 4,502 / 4,502 | 19,726 / 19,314; 19,437 / 19,493 | 233,520 / 224,688; 244,743 / 236,856 | could not tell |
| tokio-base over smol-base | 1.094 (1.088 to 1.097) | 1.084 (1.078 to 1.089) | 4,503 / 4,502; 4,502 / 4,502 | 18,752 / 17,885; 19,014 / 18,034 | 271,528 / 248,463; 287,803 / 265,509 | tokio-base: small win, 1.08x |
| tokio-base over monoio-base | 1.106 (1.089 to 1.115) | 1.128 (1.125 to 1.134) | 4,503 / 4,502; 4,502 / 4,502 | 18,752 / 19,826; 19,014 / 19,562 | 271,528 / 245,678; 287,803 / 255,015 | tokio-base: small win, 1.11x |
| tokio-base over glommio-base | 0.993 (0.990 to 0.995) | 0.977 (0.974 to 0.981) | 4,503 / 4,496; 4,502 / 4,502 | 18,752 / 18,061; 19,014 / 18,263 | 271,528 / 273,668; 287,803 / 294,304 | could not tell |
| tokio-base over compio-base | 1.209 (1.195 to 1.221) | 1.214 (1.201 to 1.229) | 4,503 / 4,502; 4,502 / 4,502 | 18,752 / 19,314; 19,014 / 19,493 | 271,528 / 224,688; 287,803 / 236,856 | tokio-base: small win, 1.21x |
| smol-base over monoio-base | 1.011 (0.996 to 1.021) | 1.041 (1.037 to 1.047) | 4,502 / 4,502; 4,502 / 4,502 | 17,885 / 19,826; 18,034 / 19,562 | 248,463 / 245,678; 265,509 / 255,015 | could not tell |
| smol-base over glommio-base | 0.908 (0.905 to 0.912) | 0.901 (0.898 to 0.907) | 4,502 / 4,496; 4,502 / 4,502 | 17,885 / 18,061; 18,034 / 18,263 | 248,463 / 273,668; 265,509 / 294,304 | glommio-base: small win, 1.10x |
| smol-base over compio-base | 1.105 (1.093 to 1.117) | 1.120 (1.107 to 1.134) | 4,502 / 4,502; 4,502 / 4,502 | 17,885 / 19,314; 18,034 / 19,493 | 248,463 / 224,688; 265,509 / 236,856 | smol-base: small win, 1.11x |
| monoio-base over glommio-base | 0.898 (0.890 to 0.912) | 0.866 (0.863 to 0.869) | 4,502 / 4,496; 4,502 / 4,502 | 19,826 / 18,061; 19,562 / 18,263 | 245,678 / 273,668; 255,015 / 294,304 | glommio-base: small win, 1.11x |
| monoio-base over compio-base | 1.093 (1.077 to 1.111) | 1.076 (1.063 to 1.090) | 4,502 / 4,502; 4,502 / 4,502 | 19,826 / 19,314; 19,562 / 19,493 | 245,678 / 224,688; 255,015 / 236,856 | monoio-base: small win, 1.08x |
| glommio-base over compio-base | 1.217 (1.203 to 1.230) | 1.243 (1.228 to 1.258) | 4,496 / 4,502; 4,502 / 4,502 | 18,061 / 19,314; 18,263 / 19,493 | 273,668 / 224,688; 294,304 / 236,856 | glommio-base: win, 1.22x |
| tokio-final over smol-final | 0.450 (0.435 to 0.463) | 0.421 (0.409 to 0.435) | 4,502 / 4,501; 4,502 / 4,501 | 18,734 / 17,106; 19,014 / 17,463 | 271,687 / 603,229; 288,001 / 683,812 | smol-final: win, 2.22x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| tokio-final over monoio-final | 1.120 (1.114 to 1.127) | 1.127 (1.121 to 1.133) | 4,502 / 4,502; 4,502 / 4,502 | 18,734 / 19,690; 19,014 / 19,609 | 271,687 / 242,532; 288,001 / 255,766 | tokio-final: small win, 1.12x |
| tokio-final over glommio-final | 0.993 (0.991 to 0.996) | 0.978 (0.976 to 0.981) | 4,502 / 4,506; 4,502 / 4,505 | 18,734 / 18,070; 19,014 / 18,280 | 271,687 / 273,413; 288,001 / 294,396 | could not tell |
| tokio-final over compio-final | 1.163 (1.152 to 1.181) | 1.176 (1.169 to 1.182) | 4,502 / 4,502; 4,502 / 4,502 | 18,734 / 19,726; 19,014 / 19,437 | 271,687 / 233,520; 288,001 / 244,743 | tokio-final: small win, 1.16x |
| tokio-final over mini-knob | 0.990 (0.988 to 0.993) | 0.990 (0.988 to 0.993) | 4,502 / 4,502; 4,502 / 4,502 | 18,734 / 18,854; 19,014 / 19,197 | 271,687 / 274,221; 288,001 / 290,980 | could not tell |
| smol-final over monoio-final | 2.488 (2.417 to 2.581) | 2.674 (2.588 to 2.762) | 4,501 / 4,502; 4,501 / 4,502 | 17,106 / 19,690; 17,463 / 19,609 | 603,229 / 242,532; 683,812 / 255,766 | smol-final: win, 2.49x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over glommio-final | 2.206 (2.145 to 2.286) | 2.321 (2.247 to 2.394) | 4,501 / 4,506; 4,501 / 4,505 | 17,106 / 18,070; 17,463 / 18,280 | 603,229 / 273,413; 683,812 / 294,396 | smol-final: win, 2.21x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over compio-final | 2.583 (2.509 to 2.686) | 2.792 (2.701 to 2.880) | 4,501 / 4,502; 4,501 / 4,502 | 17,106 / 19,726; 17,463 / 19,437 | 603,229 / 233,520; 683,812 / 244,743 | smol-final: win, 2.58x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| smol-final over mini-knob | 2.200 (2.139 to 2.279) | 2.351 (2.275 to 2.424) | 4,501 / 4,502; 4,501 / 4,502 | 17,106 / 18,854; 17,463 / 19,197 | 603,229 / 274,221; 683,812 / 290,980 | smol-final: win, 2.20x ("2x"); TCP_NODELAY is off in smol-final only, see its latency curve |
| monoio-final over glommio-final | 0.887 (0.881 to 0.892) | 0.868 (0.863 to 0.873) | 4,502 / 4,506; 4,502 / 4,505 | 19,690 / 18,070; 19,609 / 18,280 | 242,532 / 273,413; 255,766 / 294,396 | glommio-final: small win, 1.13x |
| monoio-final over compio-final | 1.038 (1.027 to 1.055) | 1.044 (1.035 to 1.051) | 4,502 / 4,502; 4,502 / 4,502 | 19,690 / 19,726; 19,609 / 19,437 | 242,532 / 233,520; 255,766 / 244,743 | could not tell |
| monoio-final over mini-knob | 0.884 (0.879 to 0.889) | 0.879 (0.874 to 0.884) | 4,502 / 4,502; 4,502 / 4,502 | 19,690 / 18,854; 19,609 / 19,197 | 242,532 / 274,221; 255,766 / 290,980 | mini-knob: small win, 1.13x |
| glommio-final over compio-final | 1.171 (1.160 to 1.190) | 1.203 (1.194 to 1.209) | 4,506 / 4,502; 4,505 / 4,502 | 18,070 / 19,726; 18,280 / 19,437 | 273,413 / 233,520; 294,396 / 244,743 | glommio-final: small win, 1.17x |
| glommio-final over mini-knob | 0.997 (0.995 to 1.000) | 1.013 (1.009 to 1.016) | 4,506 / 4,502; 4,505 / 4,502 | 18,070 / 18,854; 18,280 / 19,197 | 273,413 / 274,221; 294,396 / 290,980 | could not tell |
| compio-final over mini-knob | 0.852 (0.839 to 0.860) | 0.842 (0.838 to 0.848) | 4,502 / 4,502; 4,502 / 4,502 | 19,726 / 18,854; 19,437 / 19,197 | 233,520 / 274,221; 244,743 / 290,980 | mini-knob: small win, 1.17x |


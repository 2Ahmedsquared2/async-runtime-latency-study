# Throughput, host file art2-rtput-1798086029-74038/host-0/host-0.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

Not recorded by the binary, so not checked against the trials file: smol-threads4 (SMOL_THREADS=4)

## echo4kr

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 210,586 | 209,129 to 213,091 | 3,502 | 13,782 | 210,766 |
| tokio-twin | 20 | 0 | 210,762 | 209,569 to 213,764 | 3,502 | 13,786 | 210,875 |
| tokio-ct | 20 | 0 | 208,784 | 208,061 to 209,614 | 3,502 | 13,836 | 208,665 |
| tokio-ei255 | 20 | 0 | 209,300 | 208,736 to 210,952 | 3,502 | 13,828 | 209,420 |
| tokio-gqi127 | 20 | 0 | 209,798 | 209,050 to 211,667 | 3,502 | 13,774 | 209,678 |
| tokio-workers4 | 20 | 0 | 159,281 | 158,841 to 160,120 | 3,501 | 14,290 | 159,235 |
| smol-base | 20 | 0 | 192,806 | 189,621 to 202,306 | 3,502 | 13,748 | 192,723 |
| smol-twin | 20 | 0 | 197,565 | 189,385 to 200,617 | 3,502 | 13,734 | 197,455 |
| smol-threads4 | 20 | 0 | 139,634 | 121,174 to 143,055 | 3,501 | 14,156 | 139,574 |
| monoio-base | 20 | 0 | 208,694 | 206,920 to 210,587 | 3,501 | 15,686 | 208,605 |
| monoio-twin | 20 | 0 | 207,163 | 205,480 to 209,039 | 3,501 | 15,704 | 207,104 |
| monoio-defer | 20 | 0 | 208,782 | 207,658 to 211,373 | 3,501 | 15,638 | 208,723 |
| monoio-entries4096 | 20 | 0 | 206,501 | 205,720 to 209,265 | 3,501 | 15,670 | 206,383 |
| monoio-legacy | 20 | 0 | 204,696 | 204,314 to 205,616 | 3,502 | 13,787 | 204,579 |
| monoio-sqpoll | 20 | 0 | 12,893 | 11,613 to 13,892 | 3,521 | 10,942 | 12,804 |
| glommio-base | 20 | 0 | 209,551 | 209,093 to 209,880 | 3,502 | 13,550 | 209,432 |
| glommio-twin | 20 | 0 | 209,687 | 208,929 to 210,401 | 3,502 | 13,546 | 209,567 |
| glommio-preempt1ms | 20 | 0 | 208,749 | 208,205 to 209,407 | 3,502 | 13,512 | 208,630 |
| glommio-spin10 | 20 | 0 | 209,366 | 209,147 to 210,184 | 3,502 | 13,548 | 209,247 |
| glommio-spin32 | 20 | 0 | 209,273 | 208,689 to 209,918 | 3,502 | 13,522 | 209,153 |
| compio-base | 20 | 0 | 196,477 | 195,798 to 198,613 | 3,501 | 15,400 | 196,568 |
| compio-twin | 20 | 0 | 197,574 | 195,712 to 199,386 | 3,501 | 15,604 | 197,517 |
| compio-ei1 | 20 | 0 | 178,366 | 176,420 to 180,269 | 3,502 | 15,094 | 178,289 |
| compio-ei153 | 20 | 0 | 200,323 | 198,320 to 201,718 | 3,501 | 15,450 | 200,266 |
| compio-ei512 | 20 | 0 | 199,074 | 197,762 to 203,819 | 3,501 | 15,560 | 199,017 |

Dropped runs (generator lag over its limit): 0
Runs where the server and not the generator was the limit (A18, so MST1ms is measured and not a lower bound): monoio-base 3 (lines 110, 197, 380), monoio-twin 7 (lines 37, 88, 211, 327, 420, 429, 479), monoio-defer 6 (lines 167, 181, 248, 254, 341, 447), monoio-entries4096 4 (lines 103, 233, 329, 471), compio-base 2 (lines 367, 440), compio-ei1 2 (lines 202, 373), compio-ei153 4 (lines 213, 265, 307, 410), compio-ei512 2 (lines 177, 223). Lines of the host file.

Twin floor, tokio-twin over tokio-base: ratio 1.001, interval 0.988 to 1.015
Twin floor, smol-twin over smol-base: ratio 1.025, interval 0.955 to 1.051
Twin floor, monoio-twin over monoio-base: ratio 0.993, interval 0.978 to 1.005
Twin floor, glommio-twin over glommio-base: ratio 1.001, interval 0.996 to 1.005
Twin floor, compio-twin over compio-base: ratio 1.006, interval 0.990 to 1.015
Floor used: 1.051

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 0.99x | 0.978 to 1.000 | 1 | 3,502 / 3,502 | 13,836 / 13,782 | 208,665 / 210,766 | could not tell |
| tokio-workers4 over tokio-base | 0.76x | 0.747 to 0.763 | 0.00075 | 3,501 / 3,502 | 14,290 / 13,782 | 159,235 / 210,766 | tokio-base ahead |
| tokio-ei255 over tokio-base | 0.99x | 0.982 to 1.005 | 1 | 3,502 / 3,502 | 13,828 / 13,782 | 209,420 / 210,766 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.984 to 1.009 | 1 | 3,502 / 3,502 | 13,774 / 13,782 | 209,678 / 210,766 | could not tell |
| smol-threads4 over smol-base | 0.72x | 0.618 to 0.751 | 0.00075 | 3,501 / 3,502 | 14,156 / 13,748 | 139,574 / 192,723 | smol-base ahead |
| monoio-legacy over monoio-base | 0.98x | 0.971 to 0.993 | 0.5 | 3,502 / 3,501 | 13,787 / 15,686 | 204,579 / 208,605 | could not tell |
| monoio-sqpoll over monoio-base | 0.06x | 0.056 to 0.067 | 0.00075 | 3,521 / 3,501 | 10,942 / 15,686 | 12,804 / 208,605 | monoio-base ahead |
| monoio-defer over monoio-base | 1.00x | 0.988 to 1.016 | 1 | 3,501 / 3,501 | 15,638 / 15,686 | 208,723 / 208,605 | could not tell |
| monoio-entries4096 over monoio-base | 0.99x | 0.979 to 1.007 | 1 | 3,501 / 3,501 | 15,670 / 15,686 | 206,383 / 208,605 | could not tell |
| glommio-preempt1ms over glommio-base | 1.00x | 0.993 to 1.000 | 1 | 3,502 / 3,502 | 13,512 / 13,550 | 208,630 / 209,432 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.997 to 1.003 | 1 | 3,502 / 3,502 | 13,548 / 13,550 | 209,247 / 209,432 | could not tell |
| glommio-spin32 over glommio-base | 1.00x | 0.995 to 1.003 | 1 | 3,502 / 3,502 | 13,522 / 13,550 | 209,153 / 209,432 | could not tell |
| compio-ei1 over compio-base | 0.91x | 0.892 to 0.919 | 0.00075 | 3,502 / 3,501 | 15,094 / 15,400 | 178,289 / 196,568 | compio-base ahead |
| compio-ei512 over compio-base | 1.01x | 0.998 to 1.037 | 1 | 3,501 / 3,501 | 15,560 / 15,400 | 199,017 / 196,568 | could not tell |
| compio-ei153 over compio-base | 1.02x | 1.001 to 1.028 | 1 | 3,501 / 3,501 | 15,450 / 15,400 | 200,266 / 196,568 | could not tell |

# Throughput, host file art2-rtput-1798086029-74038/host-1/host-1.jsonl

Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks.
Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s.
Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit.

Not recorded by the binary, so not checked against the trials file: smol-threads4 (SMOL_THREADS=4)

## echo4kr

CPU figures: the highest step each run passed, medians over the runs.

| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |
|---|---|---|---|---|---|---|---|
| tokio-base | 20 | 0 | 216,269 | 215,239 to 217,357 | 3,502 | 13,936 | 216,146 |
| tokio-twin | 20 | 0 | 216,767 | 215,261 to 217,711 | 3,502 | 13,942 | 216,643 |
| tokio-ct | 20 | 0 | 214,952 | 214,380 to 215,485 | 3,502 | 14,027 | 214,915 |
| tokio-ei255 | 20 | 0 | 216,334 | 213,941 to 217,281 | 3,502 | 13,995 | 216,210 |
| tokio-gqi127 | 20 | 0 | 215,879 | 214,396 to 216,908 | 3,502 | 13,953 | 215,755 |
| tokio-workers4 | 20 | 0 | 168,585 | 166,768 to 169,151 | 3,501 | 14,583 | 168,721 |
| smol-base | 20 | 0 | 197,147 | 195,764 to 198,549 | 3,501 | 13,942 | 197,063 |
| smol-twin | 20 | 0 | 199,609 | 197,805 to 203,311 | 3,502 | 13,818 | 199,837 |
| smol-threads4 | 20 | 0 | 135,626 | 128,902 to 144,198 | 3,501 | 14,266 | 135,587 |
| monoio-base | 20 | 0 | 205,870 | 204,980 to 206,818 | 3,501 | 15,446 | 205,752 |
| monoio-twin | 20 | 0 | 205,890 | 204,837 to 206,611 | 3,501 | 15,472 | 205,831 |
| monoio-defer | 20 | 0 | 205,784 | 204,497 to 206,786 | 3,501 | 15,360 | 205,726 |
| monoio-entries4096 | 20 | 0 | 205,812 | 204,696 to 206,269 | 3,501 | 15,420 | 205,724 |
| monoio-legacy | 20 | 0 | 210,411 | 209,572 to 210,857 | 3,502 | 13,982 | 210,413 |
| monoio-sqpoll | 20 | 0 | 13,144 | 10,902 to 15,196 | 3,521 | 10,966 | 13,066 |
| glommio-base | 20 | 0 | 214,797 | 212,943 to 215,922 | 3,502 | 13,709 | 214,705 |
| glommio-twin | 20 | 0 | 216,843 | 215,977 to 217,300 | 3,502 | 13,720 | 216,719 |
| glommio-preempt1ms | 20 | 0 | 215,128 | 213,938 to 215,878 | 3,502 | 13,706 | 215,177 |
| glommio-spin10 | 20 | 0 | 215,796 | 215,359 to 216,696 | 3,502 | 13,723 | 215,673 |
| glommio-spin32 | 20 | 0 | 216,063 | 215,507 to 217,185 | 3,502 | 13,710 | 215,939 |
| compio-base | 20 | 0 | 195,628 | 194,180 to 196,200 | 3,501 | 14,983 | 195,572 |
| compio-twin | 20 | 0 | 195,573 | 193,957 to 197,275 | 3,501 | 15,046 | 195,796 |
| compio-ei1 | 20 | 0 | 177,123 | 175,363 to 178,427 | 3,501 | 15,270 | 177,022 |
| compio-ei153 | 20 | 0 | 198,127 | 197,412 to 199,502 | 3,501 | 15,261 | 198,070 |
| compio-ei512 | 20 | 0 | 198,245 | 197,737 to 199,207 | 3,501 | 15,441 | 198,188 |

Dropped runs (generator lag over its limit): 0
Runs where the server and not the generator was the limit (A18, so MST1ms is measured and not a lower bound): monoio-base 4 (lines 57, 95, 164, 217), monoio-twin 2 (lines 278, 444), monoio-defer 3 (lines 88, 360, 477), monoio-entries4096 2 (lines 172, 493), compio-base 3 (lines 225, 295, 417), compio-twin 3 (lines 70, 191, 326), compio-ei153 1 (line 473), compio-ei512 2 (lines 119, 154). Lines of the host file.

Twin floor, tokio-twin over tokio-base: ratio 1.002, interval 0.993 to 1.009
Twin floor, smol-twin over smol-base: ratio 1.012, interval 0.999 to 1.034
Twin floor, monoio-twin over monoio-base: ratio 1.000, interval 0.993 to 1.006
Twin floor, glommio-twin over glommio-base: ratio 1.010, interval 1.002 to 1.018
Twin floor, compio-twin over compio-base: ratio 1.000, interval 0.991 to 1.012
Floor used: 1.034

Pairs, Holm over 15 tests on this host and workload. This is one host; a win needs two.

| pair | factor | 95% interval | Holm p | server CPU ms at the highest step passed | generator CPU ms at the highest step passed | ops per server CPU s at the highest step passed | this host |
|---|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 0.99x | 0.988 to 0.999 | 0.22 | 3,502 / 3,502 | 14,027 / 13,936 | 214,915 / 216,146 | could not tell |
| tokio-workers4 over tokio-base | 0.78x | 0.770 to 0.784 | 0.00075 | 3,501 / 3,502 | 14,583 / 13,936 | 168,721 / 216,146 | tokio-base ahead |
| tokio-ei255 over tokio-base | 1.00x | 0.987 to 1.006 | 1 | 3,502 / 3,502 | 13,995 / 13,936 | 216,210 / 216,146 | could not tell |
| tokio-gqi127 over tokio-base | 1.00x | 0.988 to 1.006 | 1 | 3,502 / 3,502 | 13,953 / 13,936 | 215,755 / 216,146 | could not tell |
| smol-threads4 over smol-base | 0.69x | 0.652 to 0.733 | 0.00075 | 3,501 / 3,501 | 14,266 / 13,942 | 135,587 / 197,063 | smol-base ahead |
| monoio-legacy over monoio-base | 1.02x | 1.016 to 1.028 | 0.00075 | 3,502 / 3,501 | 13,982 / 15,446 | 210,413 / 205,752 | could not tell |
| monoio-sqpoll over monoio-base | 0.06x | 0.053 to 0.074 | 0.00075 | 3,521 / 3,501 | 10,966 / 15,446 | 13,066 / 205,752 | monoio-base ahead |
| monoio-defer over monoio-base | 1.00x | 0.992 to 1.007 | 1 | 3,501 / 3,501 | 15,360 / 15,446 | 205,726 / 205,752 | could not tell |
| monoio-entries4096 over monoio-base | 1.00x | 0.993 to 1.005 | 1 | 3,501 / 3,501 | 15,420 / 15,446 | 205,724 / 205,752 | could not tell |
| glommio-preempt1ms over glommio-base | 1.00x | 0.994 to 1.011 | 1 | 3,502 / 3,502 | 13,706 / 13,709 | 215,177 / 214,705 | could not tell |
| glommio-spin10 over glommio-base | 1.00x | 0.999 to 1.014 | 1 | 3,502 / 3,502 | 13,723 / 13,709 | 215,673 / 214,705 | could not tell |
| glommio-spin32 over glommio-base | 1.01x | 1.000 to 1.015 | 1 | 3,502 / 3,502 | 13,710 / 13,709 | 215,939 / 214,705 | could not tell |
| compio-ei1 over compio-base | 0.91x | 0.896 to 0.915 | 0.00075 | 3,501 / 3,501 | 15,270 / 14,983 | 177,022 / 195,572 | compio-base ahead |
| compio-ei512 over compio-base | 1.01x | 1.009 to 1.023 | 0.00075 | 3,501 / 3,501 | 15,441 / 14,983 | 198,188 / 195,572 | could not tell |
| compio-ei153 over compio-base | 1.01x | 1.008 to 1.024 | 0.0072 | 3,501 / 3,501 | 15,261 / 14,983 | 198,070 / 195,572 | could not tell |

# Both hosts

## echo4kr

CPU figures at the highest step passed: the first trial / the second on host 0; then on host 1.

| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s | reading |
|---|---|---|---|---|---|---|
| tokio-ct over tokio-base | 0.991 (0.978 to 1.000) | 0.994 (0.988 to 0.999) | 3,502 / 3,502; 3,502 / 3,502 | 13,836 / 13,782; 14,027 / 13,936 | 208,665 / 210,766; 214,915 / 216,146 | could not tell |
| tokio-workers4 over tokio-base | 0.756 (0.747 to 0.763) | 0.780 (0.770 to 0.784) | 3,501 / 3,502; 3,501 / 3,502 | 14,290 / 13,782; 14,583 / 13,936 | 159,235 / 210,766; 168,721 / 216,146 | tokio-base: win, 1.28x |
| tokio-ei255 over tokio-base | 0.994 (0.982 to 1.005) | 1.000 (0.987 to 1.006) | 3,502 / 3,502; 3,502 / 3,502 | 13,828 / 13,782; 13,995 / 13,936 | 209,420 / 210,766; 216,210 / 216,146 | could not tell |
| tokio-gqi127 over tokio-base | 0.996 (0.984 to 1.009) | 0.998 (0.988 to 1.006) | 3,502 / 3,502; 3,502 / 3,502 | 13,774 / 13,782; 13,953 / 13,936 | 209,678 / 210,766; 215,755 / 216,146 | could not tell |
| smol-threads4 over smol-base | 0.724 (0.618 to 0.751) | 0.688 (0.652 to 0.733) | 3,501 / 3,502; 3,501 / 3,501 | 14,156 / 13,748; 14,266 / 13,942 | 139,574 / 192,723; 135,587 / 197,063 | smol-base: win, 1.38x |
| monoio-legacy over monoio-base | 0.981 (0.971 to 0.993) | 1.022 (1.016 to 1.028) | 3,502 / 3,501; 3,502 / 3,501 | 13,787 / 15,686; 13,982 / 15,446 | 204,579 / 208,605; 210,413 / 205,752 | could not tell |
| monoio-sqpoll over monoio-base | 0.062 (0.056 to 0.067) | 0.064 (0.053 to 0.074) | 3,521 / 3,501; 3,521 / 3,501 | 10,942 / 15,686; 10,966 / 15,446 | 12,804 / 208,605; 13,066 / 205,752 | monoio-base: win, 15.66x ("2x") |
| monoio-defer over monoio-base | 1.000 (0.988 to 1.016) | 1.000 (0.992 to 1.007) | 3,501 / 3,501; 3,501 / 3,501 | 15,638 / 15,686; 15,360 / 15,446 | 208,723 / 208,605; 205,726 / 205,752 | could not tell |
| monoio-entries4096 over monoio-base | 0.989 (0.979 to 1.007) | 1.000 (0.993 to 1.005) | 3,501 / 3,501; 3,501 / 3,501 | 15,670 / 15,686; 15,420 / 15,446 | 206,383 / 208,605; 205,724 / 205,752 | could not tell |
| glommio-preempt1ms over glommio-base | 0.996 (0.993 to 1.000) | 1.002 (0.994 to 1.011) | 3,502 / 3,502; 3,502 / 3,502 | 13,512 / 13,550; 13,706 / 13,709 | 208,630 / 209,432; 215,177 / 214,705 | could not tell |
| glommio-spin10 over glommio-base | 0.999 (0.997 to 1.003) | 1.005 (0.999 to 1.014) | 3,502 / 3,502; 3,502 / 3,502 | 13,548 / 13,550; 13,723 / 13,709 | 209,247 / 209,432; 215,673 / 214,705 | could not tell |
| glommio-spin32 over glommio-base | 0.999 (0.995 to 1.003) | 1.006 (1.000 to 1.015) | 3,502 / 3,502; 3,502 / 3,502 | 13,522 / 13,550; 13,710 / 13,709 | 209,153 / 209,432; 215,939 / 214,705 | could not tell |
| compio-ei1 over compio-base | 0.908 (0.892 to 0.919) | 0.905 (0.896 to 0.915) | 3,502 / 3,501; 3,501 / 3,501 | 15,094 / 15,400; 15,270 / 14,983 | 178,289 / 196,568; 177,022 / 195,572 | compio-base: small win, 1.10x |
| compio-ei512 over compio-base | 1.013 (0.998 to 1.037) | 1.013 (1.009 to 1.023) | 3,501 / 3,501; 3,501 / 3,501 | 15,560 / 15,400; 15,441 / 14,983 | 199,017 / 196,568; 198,188 / 195,572 | could not tell |
| compio-ei153 over compio-base | 1.020 (1.001 to 1.028) | 1.013 (1.008 to 1.024) | 3,501 / 3,501; 3,501 / 3,501 | 15,450 / 15,400; 15,261 / 14,983 | 200,266 / 196,568; 198,070 / 195,572 | could not tell |


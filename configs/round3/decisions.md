# Which settings went on to round 3

- Made by scripts/round3_trials.py at commit d3f0d12e80e9fc6837d4303a0edd560b86c7fa75, 2026-12-16T13:00:28Z.
- round 1 report: sha256 891bda3a54c66787108f8dccccafda3d477c8ed9a5ce8d3310df0f508209a255
- round 1 trials: sha256 704e4a856716ffa799e745a1bc65fc0c83eed8f1f0db33a65fd838ca87a850fe
- round 2 report: sha256 f3d2e5ee3e8b136bfe95016e238bd69c126c7bfc9f18f05dc490db1a6e55fdb0
- round 2 trials: sha256 88169736663ea0745bc55d7885ad5b02064728288c2d86e241a7fc8dc26847aa
- The rule is "Which settings go on to round 3" in docs/round2-second-run.md. It picks what is tried next; it is not a result.
- Of two values of one setting, and of two settings that cannot be combined, one stays: the one BETTER on both hosts in the most cells; on a tie the one whose highest p99 ratio over those cells and both hosts is lower; on an exact tie the name that comes first in the alphabet.
- Fixed in docs/round3-registration.md before any result was read: the same change under two trial names is one knob, judged on round 2, also when it has no run there; settings judged on different rounds are compared on the cells of the unpinned pass only, also in a tie.
- glommio: no setting passed, no round 3
- uring: no setting passed, no round 3

Ratios are p99 against the base of the same host, host-0 and host-1.

| knob | judged on | fate | why |
|---|---|---|---|
| tokio-ct | round 1 | on | BETTER on both hosts in echo64 aws-unpinned (0.134 and 0.132), spawn aws-unpinned (0.058 and 0.057), timer1ms aws-unpinned (0.798 and 0.812), WORSE in no cell |
| tokio-workers1 | round 1 | one host only | BETTER on one host in spawn aws-unpinned (0.909 and 0.886), on both in none |
| tokio-workers2 | round 1 | default | BETTER in no cell |
| tokio-workers4 | round 1 | default | BETTER in no cell |
| tokio-ei1 | round 1 | default | BETTER in no cell |
| tokio-ei7 | round 1 | default | BETTER in no cell |
| tokio-ei255 | round 1 | default | BETTER in no cell |
| tokio-gqi1 | round 1 | default | BETTER in no cell |
| tokio-gqi127 | round 1 | default | BETTER in no cell |
| tokio-pinned | round 1 | default | BETTER in no cell |
| tokio-nodelayoff | round 1 | default | BETTER in no cell |
| tokio-maxblocking8 | round 1 | default | BETTER in no cell |
| tokio-mimalloc | round 2 | default | BETTER in no cell |
| tokio-keepalive | round 1 | default | BETTER in no cell |
| compio-pin1 | round 1 | default | BETTER in no cell |
| compio-ei1 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (3.021 and 2.968), spawn aws-unpinned (2.615 and 2.650) |
| compio-ei8 | round 1 | default | BETTER in no cell; WORSE in spawn aws-unpinned (1.166 and 1.150) |
| compio-ei256 | round 1 | on | BETTER on both hosts in spawn aws-unpinned (0.062 and 0.062), WORSE in no cell |
| compio-sqpoll1 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (2.112 and 2.189), spawn aws-unpinned (1.123 and 1.138) |
| compio-sqpoll100 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (2.091 and 2.145), spawn aws-unpinned (1.126 and 1.129), wake aws-unpinned (1.189 and 1.156) |
| compio-nodelayoff | round 1 | default | BETTER in no cell |
| compio-mimalloc | round 1 | default | BETTER in no cell |
| compio-entries1024 | round 1 | default | BETTER in no cell |
| compio-entries256 | round 1 | default | BETTER in no cell |
| compio-entries4096 | round 1 | default | BETTER in no cell |
| compio-pool1 | round 1 | default | BETTER in no cell |
| compio-ei32 | round 1 | default | BETTER in no cell |
| compio-pin3 | round 1 | default | BETTER in no cell |
| smol-threads1 | round 1 | default | BETTER in no cell |
| smol-threads2 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.720 and 1.544), spawn aws-unpinned (1.191 and 1.181) |
| smol-threads4 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.738 and 1.727), spawn aws-unpinned (1.163 and 1.115) |
| smol-threads8 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.756 and 1.653) |
| smol-mimalloc | round 2 | default | BETTER in no cell |
| smol-pin | round 1 | lost the tie to smol-pin3 | BETTER on both hosts in spawn aws-unpinned (0.829 and 0.782), WORSE in no cell. Compared with smol-pin3: 1 such cell(s), worst ratio 0.829 |
| smol-nodelayoff | round 1 | default | BETTER in no cell |
| smol-threads16 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.746 and 1.659), spawn aws-unpinned (1.123 and 1.099) |
| smol-pin3 | round 1 | on | BETTER on both hosts in wake aws-unpinned (0.681 and 0.659), WORSE in no cell. Compared with smol-pin: 1 such cell(s), worst ratio 0.681 |
| smol-threads3 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.711 and 1.651), spawn aws-unpinned (1.173 and 1.135) |
| smol-threads6 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.737 and 1.670) |
| smol-rcvbuf16k | round 1 | default | BETTER in no cell |
| smol-sndbuf16k | round 1 | default | BETTER in no cell |
| smol-busypoll50 | round 1 | default | BETTER in no cell |
| smol-quickack | round 1 | default | BETTER in no cell |
| glommio-pin1 | round 1 | default | BETTER in no cell |
| glommio-pin3 | round 1 | default | BETTER in no cell |
| glommio-spin10 | round 1 | default | BETTER in no cell |
| glommio-spin100 | round 1 | default | BETTER in no cell |
| glommio-spin1000 | round 1 | default | BETTER in no cell |
| glommio-ring32 | round 1 | default | BETTER in no cell |
| glommio-ring512 | round 1 | default | BETTER in no cell |
| glommio-ring2048 | round 1 | default | BETTER in no cell |
| glommio-iomem2m | round 1 | default | BETTER in no cell |
| glommio-iomem64m | round 1 | default | BETTER in no cell |
| glommio-preempt10us | round 1 | default | BETTER in no cell |
| glommio-preempt1ms | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (1.802 and 1.804), wake aws-unpinned (1.979 and 2.000) |
| glommio-preempt1s | round 1 | default | BETTER in no cell |
| glommio-nodelayoff | round 1 | default | BETTER in no cell |
| glommio-mimalloc | round 1 | default | BETTER in no cell |
| monoio-pin1 | round 1 | default | BETTER in no cell |
| monoio-pin3 | round 1 | default | BETTER in no cell |
| monoio-legacy | round 2 | one host only | BETTER on one host in echo64 aws-pinned (0.883 and 0.920), on both in none; WORSE in spawn aws-pinned (1.117 and 1.104), spawn aws-unpinned (1.111 and 1.115) |
| monoio-entries256 | round 1 | default | BETTER in no cell |
| monoio-entries4096 | round 1 | default | BETTER in no cell |
| monoio-entries64 | round 1 | default | BETTER in no cell |
| monoio-sqpoll1 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (2.164 and 2.110), spawn aws-unpinned (1.220 and 1.337) |
| monoio-sqpoll100 | round 1 | default | BETTER in no cell; WORSE in echo64 aws-unpinned (2.108 and 2.125), spawn aws-unpinned (1.237 and 1.358) |
| monoio-coop | round 2 | same knob as monoio-coop-taskrun | one change under two names, measured in both rounds; judged once, on round 2, as monoio-coop-taskrun |
| monoio-defer | round 2 | same knob as monoio-defer-taskrun | one change under two names, measured in both rounds; judged once, on round 2, as monoio-defer-taskrun |
| monoio-timerfd | round 1 | on | BETTER on both hosts in timer1ms aws-unpinned (0.186 and 0.192), WORSE in no cell |
| monoio-nodelayoff | round 1 | default | BETTER in no cell |
| monoio-singleissuer | round 1 | default | BETTER in no cell |
| monoio-cq4096 | round 1 | default | BETTER in no cell |
| monoio-mimalloc | round 1 | default | BETTER in no cell |
| monoio-sqpoll | round 2 | default | BETTER in no cell; WORSE in echo64 aws-pinned (1.831 and 1.927), spawn aws-pinned (1.223 and 1.105), echo64 aws-unpinned (2.181 and 2.140) |
| monoio-coop-taskrun | round 2 | default | BETTER in no cell. The same change as monoio-coop of round 1, which is not judged by itself |
| monoio-defer-taskrun | round 2 | default | BETTER in no cell. The same change as monoio-defer of round 1, which is not judged by itself |
| compio-sqpoll | round 2 | default | BETTER in no cell; WORSE in echo64 aws-pinned (1.806 and 1.997), spawn aws-pinned (1.123 and 1.112), wake aws-pinned (1.093 and 1.117), echo64 aws-unpinned (2.164 and 2.087), spawn aws-unpinned (1.131 and 1.145) |
| uring-regbuf | round 2 | default | BETTER in no cell |
| tokio-nolifo | round 1 | default | not run |
| monoio-timer-fix | round 2 | default | not run |
| nic-busypoll | round 2 | default | not run |

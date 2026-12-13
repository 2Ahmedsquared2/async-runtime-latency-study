# Round-2 percentiles (host unknown)

Inputs: commit=none index_sha256=e3b0c44298fc seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| (none) | tokio-base | spawn | NOT RUN | - | - | - | - |
| (none) | tokio-base | wake | NOT RUN | - | - | - | - |
| (none) | tokio-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | tokio-base | echo64 | NOT RUN | - | - | - | - |
| (none) | tokio-mimalloc | spawn | NOT RUN | - | - | - | - |
| (none) | tokio-mimalloc | wake | NOT RUN | - | - | - | - |
| (none) | tokio-mimalloc | timer1ms | NOT RUN | - | - | - | - |
| (none) | tokio-mimalloc | echo64 | NOT RUN | - | - | - | - |
| (none) | smol-base | spawn | NOT RUN | - | - | - | - |
| (none) | smol-base | wake | NOT RUN | - | - | - | - |
| (none) | smol-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | smol-base | echo64 | NOT RUN | - | - | - | - |
| (none) | smol-mimalloc | spawn | NOT RUN | - | - | - | - |
| (none) | smol-mimalloc | wake | NOT RUN | - | - | - | - |
| (none) | smol-mimalloc | timer1ms | NOT RUN | - | - | - | - |
| (none) | smol-mimalloc | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-base | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-base | wake | NOT RUN | - | - | - | - |
| (none) | monoio-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-base | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-legacy | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-legacy | wake | NOT RUN | - | - | - | - |
| (none) | monoio-legacy | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-legacy | echo64 | NOT RUN | - | - | - | - |
| (none) | compio-base | spawn | NOT RUN | - | - | - | - |
| (none) | compio-base | wake | NOT RUN | - | - | - | - |
| (none) | compio-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | compio-base | echo64 | NOT RUN | - | - | - | - |
| (none) | uring-base | spawn | NOT RUN | - | - | - | - |
| (none) | uring-base | wake | NOT RUN | - | - | - | - |
| (none) | uring-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | uring-base | echo64 | NOT RUN | - | - | - | - |
| (none) | uring-regbuf | spawn | NOT RUN | - | - | - | - |
| (none) | uring-regbuf | wake | NOT RUN | - | - | - | - |
| (none) | uring-regbuf | timer1ms | NOT RUN | - | - | - | - |
| (none) | uring-regbuf | echo64 | NOT RUN | - | - | - | - |
| (none) | glommio-base | spawn | NOT RUN | - | - | - | - |
| (none) | glommio-base | wake | NOT RUN | - | - | - | - |
| (none) | glommio-base | timer1ms | NOT RUN | - | - | - | - |
| (none) | glommio-base | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-timer-fix | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-timer-fix | wake | NOT RUN | - | - | - | - |
| (none) | monoio-timer-fix | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-timer-fix | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-sqpoll | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-sqpoll | wake | NOT RUN | - | - | - | - |
| (none) | monoio-sqpoll | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-sqpoll | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-coop-taskrun | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-coop-taskrun | wake | NOT RUN | - | - | - | - |
| (none) | monoio-coop-taskrun | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-coop-taskrun | echo64 | NOT RUN | - | - | - | - |
| (none) | monoio-defer-taskrun | spawn | NOT RUN | - | - | - | - |
| (none) | monoio-defer-taskrun | wake | NOT RUN | - | - | - | - |
| (none) | monoio-defer-taskrun | timer1ms | NOT RUN | - | - | - | - |
| (none) | monoio-defer-taskrun | echo64 | NOT RUN | - | - | - | - |
| (none) | compio-sqpoll | spawn | NOT RUN | - | - | - | - |
| (none) | compio-sqpoll | wake | NOT RUN | - | - | - | - |
| (none) | compio-sqpoll | timer1ms | NOT RUN | - | - | - | - |
| (none) | compio-sqpoll | echo64 | NOT RUN | - | - | - | - |
| (none) | nic-busypoll | spawn | NOT RUN | - | - | - | - |
| (none) | nic-busypoll | wake | NOT RUN | - | - | - | - |
| (none) | nic-busypoll | timer1ms | NOT RUN | - | - | - | - |
| (none) | nic-busypoll | echo64 | NOT RUN | - | - | - | - |

No measured rows: every number is a placeholder.

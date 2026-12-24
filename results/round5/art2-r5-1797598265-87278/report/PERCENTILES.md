# Round-5 percentiles per host: 2 hosts

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.

## host-0: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=1f2e14acb218e01eb8825bf2cdbfb1c544696a59 index_sha256=916e2b3ea594 seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | 4.6 [4.6, 4.6] | baseline |
| aws-pinned | compio-base | wake | ok | 3.7 [3.6, 3.8] | 4.2 [4.0, 4.3] | 7.3 [7.1, 7.4] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 3.9 [3.8, 4.0] | 5.3 [5.1, 5.5] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 4.5 [4.4, 5.0] | 5.1 [5.1, 5.8] | 10.1 [9.8, 11.0] | baseline |
| aws-pinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.2 [4.1, 4.2] | -94.0% |
| aws-pinned | compio-best | wake | ok | 3.6 [3.5, 3.7] | 4.0 [3.9, 4.1] | 7.1 [7.0, 7.2] | -4.0% |
| aws-pinned | compio-best | timer1ms | ok | 3.9 [3.7, 4.1] | 5.2 [5.0, 5.7] | n/a (<100000 samples) | -2.3% |
| aws-pinned | compio-best | echo64 | ok | 4.5 [4.4, 4.6] | 5.1 [5.0, 5.1] | 10.0 [9.6, 10.2] | -0.1% |
| aws-pinned | compio-best-event-interval-153 | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [3.9, 4.0] | 4.4 [4.4, 4.4] | -2.1% |
| aws-pinned | compio-best-event-interval-153 | wake | ok | 3.5 [3.5, 3.6] | 4.0 [3.9, 4.0] | 7.1 [7.0, 7.2] | -4.6% |
| aws-pinned | compio-best-event-interval-153 | timer1ms | ok | 3.9 [3.8, 4.1] | 5.3 [5.1, 5.8] | n/a (<100000 samples) | -1.0% |
| aws-pinned | compio-best-event-interval-153 | echo64 | ok | 4.5 [4.4, 4.6] | 5.1 [5.1, 5.1] | 10.1 [9.8, 10.1] | +0.2% |
| aws-pinned | compio-best-event-interval-362 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.2] | 4.2 [4.1, 4.2] | -94.1% |
| aws-pinned | compio-best-event-interval-362 | wake | ok | 3.6 [3.5, 3.8] | 4.0 [4.0, 4.3] | 7.1 [7.0, 7.3] | -3.2% |
| aws-pinned | compio-best-event-interval-362 | timer1ms | ok | 4.0 [3.9, 4.1] | 5.5 [5.2, 5.7] | n/a (<100000 samples) | +2.9% |
| aws-pinned | compio-best-event-interval-362 | echo64 | ok | 4.5 [4.4, 4.6] | 5.1 [5.1, 5.1] | 10.0 [9.7, 10.1] | +0.2% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [4.0, 4.1] | 4.6 [4.6, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.0 [3.9, 4.1] | 4.9 [4.7, 5.1] | 12.4 [8.3, 18.2] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 24.1 [23.7, 24.6] | 198.0 [192.6, 199.4] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.4 [4.3, 4.4] | 5.1 [5.1, 5.1] | 10.2 [10.0, 10.3] | baseline |
| aws-unpinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 4.2 [4.2, 4.3] | -93.9% |
| aws-unpinned | compio-best | wake | ok | 3.8 [3.5, 3.9] | 4.4 [4.3, 4.6] | 7.6 [7.5, 12.1] | -11.5% |
| aws-unpinned | compio-best | timer1ms | ok | 23.8 [23.4, 23.9] | 198.2 [193.0, 202.4] | n/a (<100000 samples) | +0.1% |
| aws-unpinned | compio-best | echo64 | ok | 4.4 [4.4, 4.4] | 5.1 [5.1, 5.1] | 10.0 [9.8, 10.1] | -0.2% |
| aws-unpinned | compio-best-event-interval-153 | spawn | ok | 0.2 [0.2, 0.2] | 4.0 [3.9, 4.0] | 4.4 [4.4, 4.4] | -1.4% |
| aws-unpinned | compio-best-event-interval-153 | wake | ok | 3.8 [3.6, 3.9] | 4.4 [4.3, 4.7] | 7.6 [7.5, 11.0] | -10.5% |
| aws-unpinned | compio-best-event-interval-153 | timer1ms | ok | 23.7 [23.5, 23.9] | 197.2 [195.5, 199.0] | n/a (<100000 samples) | -0.4% |
| aws-unpinned | compio-best-event-interval-153 | echo64 | ok | 4.4 [4.4, 4.4] | 5.1 [5.0, 5.1] | 10.0 [9.8, 10.2] | -0.4% |
| aws-unpinned | compio-best-event-interval-362 | spawn | ok | 0.2 [0.2, 0.2] | 0.2 [0.2, 0.3] | 4.1 [4.1, 4.1] | -93.8% |
| aws-unpinned | compio-best-event-interval-362 | wake | ok | 3.8 [3.7, 3.8] | 4.3 [4.2, 4.5] | 7.6 [7.4, 7.7] | -12.8% |
| aws-unpinned | compio-best-event-interval-362 | timer1ms | ok | 23.7 [23.2, 23.8] | 197.8 [188.2, 198.9] | n/a (<100000 samples) | -0.1% |
| aws-unpinned | compio-best-event-interval-362 | echo64 | ok | 4.4 [4.4, 4.4] | 5.1 [5.0, 5.1] | 10.0 [9.9, 10.0] | -0.2% |

## host-1: (2 host(s): x86_64-6cpu-Intel(R) Xeon(R) Platinum 8488C; x86_64-8cpu-Intel(R) Xeon(R) Platinum 8488C)

WARNING: host mismatch: vCPU seen [6, 8] vs planned 8, hosts=2; results are not comparable with the plan.

Inputs: commit=1f2e14acb218e01eb8825bf2cdbfb1c544696a59 index_sha256=916e2b3ea594 seed=20261211 reps_expected=10 baseline=tokio-base
CI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.

| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |
|---|---|---|---|---|---|---|---|
| aws-pinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.3 [4.2, 4.3] | 4.7 [4.6, 4.7] | baseline |
| aws-pinned | compio-base | wake | ok | 3.8 [3.7, 3.9] | 4.1 [4.0, 4.3] | 7.4 [7.2, 7.5] | baseline |
| aws-pinned | compio-base | timer1ms | ok | 4.4 [4.3, 4.5] | 6.0 [5.9, 6.2] | n/a (<100000 samples) | baseline |
| aws-pinned | compio-base | echo64 | ok | 5.5 [5.1, 5.6] | 5.8 [5.5, 5.9] | 11.2 [10.8, 11.3] | baseline |
| aws-pinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.5 [4.4, 4.5] | -94.0% |
| aws-pinned | compio-best | wake | ok | 3.7 [3.7, 3.8] | 4.1 [4.0, 4.1] | 7.2 [7.1, 7.3] | -2.3% |
| aws-pinned | compio-best | timer1ms | ok | 4.3 [4.2, 4.4] | 5.7 [5.6, 6.0] | n/a (<100000 samples) | -5.0% |
| aws-pinned | compio-best | echo64 | ok | 4.8 [4.7, 4.9] | 5.1 [5.1, 5.1] | 10.4 [10.3, 10.6] | -12.8% |
| aws-pinned | compio-best-event-interval-153 | spawn | ok | 0.2 [0.2, 0.2] | 4.2 [4.1, 4.2] | 4.5 [4.4, 4.5] | -2.9% |
| aws-pinned | compio-best-event-interval-153 | wake | ok | 3.6 [3.6, 3.7] | 4.0 [3.9, 4.1] | 7.1 [7.0, 7.2] | -3.6% |
| aws-pinned | compio-best-event-interval-153 | timer1ms | ok | 4.3 [4.2, 4.4] | 5.7 [5.5, 6.0] | n/a (<100000 samples) | -6.2% |
| aws-pinned | compio-best-event-interval-153 | echo64 | ok | 4.7 [4.6, 4.8] | 5.1 [5.1, 5.1] | 10.2 [10.1, 10.4] | -12.9% |
| aws-pinned | compio-best-event-interval-362 | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 4.4 [4.4, 4.4] | -94.1% |
| aws-pinned | compio-best-event-interval-362 | wake | ok | 3.7 [3.6, 3.8] | 4.1 [4.0, 4.2] | 7.3 [7.1, 7.4] | -1.1% |
| aws-pinned | compio-best-event-interval-362 | timer1ms | ok | 4.4 [4.2, 4.6] | 5.8 [5.6, 6.6] | n/a (<100000 samples) | -3.7% |
| aws-pinned | compio-best-event-interval-362 | echo64 | ok | 4.8 [4.6, 4.8] | 5.1 [5.1, 5.1] | 10.3 [10.2, 10.4] | -12.8% |
| aws-unpinned | compio-base | spawn | ok | 0.2 [0.2, 0.2] | 4.2 [4.1, 4.3] | 4.6 [4.6, 4.6] | baseline |
| aws-unpinned | compio-base | wake | ok | 4.0 [4.0, 4.1] | 5.1 [4.8, 5.2] | 17.5 [13.1, 19.9] | baseline |
| aws-unpinned | compio-base | timer1ms | ok | 26.5 [25.4, 26.8] | 206.8 [198.8, 208.6] | n/a (<100000 samples) | baseline |
| aws-unpinned | compio-base | echo64 | ok | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.2 [10.0, 10.4] | baseline |
| aws-unpinned | compio-best | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.2, 0.3] | 4.3 [4.3, 4.4] | -94.0% |
| aws-unpinned | compio-best | wake | ok | 3.9 [3.8, 3.9] | 4.3 [4.2, 4.5] | 7.6 [7.6, 7.9] | -14.6% |
| aws-unpinned | compio-best | timer1ms | ok | 24.8 [24.3, 25.8] | 201.8 [198.7, 207.5] | n/a (<100000 samples) | -2.4% |
| aws-unpinned | compio-best | echo64 | ok | 4.6 [4.6, 4.6] | 5.1 [5.1, 5.1] | 10.1 [9.9, 10.3] | -0.1% |
| aws-unpinned | compio-best-event-interval-153 | spawn | ok | 0.2 [0.2, 0.2] | 4.1 [4.0, 4.1] | 4.5 [4.4, 4.5] | -3.5% |
| aws-unpinned | compio-best-event-interval-153 | wake | ok | 3.9 [3.8, 4.0] | 4.4 [4.3, 4.6] | 7.8 [7.7, 8.0] | -13.5% |
| aws-unpinned | compio-best-event-interval-153 | timer1ms | ok | 25.0 [24.3, 25.4] | 204.9 [202.6, 207.5] | n/a (<100000 samples) | -0.9% |
| aws-unpinned | compio-best-event-interval-153 | echo64 | ok | 4.6 [4.6, 4.6] | 5.1 [5.1, 5.1] | 10.2 [9.9, 10.2] | -0.1% |
| aws-unpinned | compio-best-event-interval-362 | spawn | ok | 0.2 [0.2, 0.2] | 0.3 [0.3, 0.3] | 4.3 [4.3, 4.4] | -93.9% |
| aws-unpinned | compio-best-event-interval-362 | wake | ok | 3.9 [3.8, 4.0] | 4.4 [4.3, 4.7] | 7.8 [7.6, 16.5] | -12.6% |
| aws-unpinned | compio-best-event-interval-362 | timer1ms | ok | 25.0 [24.4, 25.7] | 207.0 [200.7, 208.6] | n/a (<100000 samples) | +0.1% |
| aws-unpinned | compio-best-event-interval-362 | echo64 | ok | 4.6 [4.5, 4.6] | 5.1 [5.1, 5.1] | 10.2 [9.9, 10.2] | +0.0% |

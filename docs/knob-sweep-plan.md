# Knob-by-knob experiment plan (one change per test)

Status: plan + LOCAL pilot. **No AWS spend** until Ahmed approves. The final dataset waits for
PR #18 (merged as c791529) and the Data Science PR. Pilot numbers below are LOCAL
(2-vCPU Reason cloud VM, noisy, shared host) and are not results for the article.

## Method (applies to every phase)
- Fixed baseline per runtime = stock builder, system allocator, release profile (`lto = "fat"`, `codegen-units = 1`).
- One change per trial vs that baseline; same binary, workload code and host. Order shuffled (seeded) across trials, workloads and reps (P1, P5 of the Latency knowledge base).
- Report p50, p99, p99.9 per run from HdrHistogram; compare medians of per-run percentiles, never averaged percentiles (P2).
- Keep a value when its p99 improves by >= 5% with a 95% CI that excludes 0 and p50/p99.9 do not regress by > 5%; then move to the next knob with the kept value folded into the baseline only in phase 2 (phase 1 always uses the stock baseline so effects are attributable).
- Tooling: runtime `tokio-knob` (`ARL_KNOBS` JSON, same keys as `configs/tuned`), `scripts/knob_sweep.sh` (runs a trials file, stores raw data + index), `scripts/knob_summary.py` (findings table with bootstrap CIs; paper tests stay in `src/analysis.rs`).

## Phase 1 - top 17 settings, one change per test, per runtime
Source: team Latency knowledge base (`team:/latency-best-practices*`, principles P1-P10) mapped to concrete runtime/OS knobs. "n/a" = runtime has no such knob (reported, not tested).

| # | Knob | Values | tokio | smol | compio (io_uring) | glommio (io_uring, tpc) | monoio (io_uring/epoll, tpc) | Mechanism hypothesis |
|---|---|---|---|---|---|---|---|---|
| K1 | Worker count | 1, N/2, N | `worker_threads` | `SMOL_THREADS` | runtimes per core | executors per core | threads per core | Fewer workers = fewer cross-core wakes; more = less queueing under load (P8). |
| K2 | Flavor: per-core single-thread vs work-stealing | ct, mt | `current_thread` | `LocalExecutor` | default | LocalExecutor (default) | default (tpc) | Removes stealing/synchronisation on the hot path (P8 single writer). |
| K3 | Pin threads to cores | off, on | `on_thread_start` + affinity | affinity | affinity | `pin_to_cpu` placement | affinity | Avoids migration, keeps caches warm (P9, P10). |
| K4 | Avoid core 0 / IRQ core | core 0, core >= 1 | same | same | same | same | same | Core 0 takes interrupts; moving off it trims the tail (P10). |
| K5 | event_interval (I/O poll cadence) | 1, 7, 61*, 255 | `event_interval` | n/a | n/a | n/a | n/a | Lower = I/O seen sooner, more polling overhead. |
| K6 | global_queue_interval | 1, 7, 31*, 127 | `global_queue_interval` | n/a | n/a | n/a | n/a | Fairness of injected tasks vs local-queue locality. |
| K7 | LIFO slot | on*, off | `disable_lifo_slot` (tokio_unstable) | n/a | n/a | n/a | n/a | LIFO helps wake->run chains but blocks stealing. |
| K8 | Allocator | system*, mimalloc, jemalloc | feature | feature | feature | feature | feature | Thread-local caches cut allocation latency and lock contention (P7). |
| K9 | TCP_NODELAY | off*, on | `set_nodelay` | `set_nodelay` | option | option | option | Nagle + delayed ACK add up to ~40 ms/ms-scale stalls on small writes. |
| K10 | Busy-poll vs park | park*, spin N us | n/a (custom park) | n/a | `SQPOLL` | `spin_before_park` | n/a (custom park) | Spinning removes wake-up latency at the cost of a core (P9). |
| K11 | io_uring vs epoll | epoll*, io_uring | tokio-uring (separate) | n/a | io_uring vs polling driver | n/a (io_uring only) | `IoUringDriver` vs `LegacyDriver` | Fewer syscalls per op, batched submission. |
| K12 | Ring size / batch size | 64, 256*, 1024 | n/a | n/a | `capacity` | `ring_depth` | `entries` | Bigger batches amortise syscalls but add queueing delay. |
| K13 | LTO / codegen units | thin+16, fat+1* | profile | profile | profile | profile | profile | Cross-crate inlining of the poll path (P9 compile-time dispatch). |
| K14 | target-cpu=native | off*, on | RUSTFLAGS | RUSTFLAGS | RUSTFLAGS | RUSTFLAGS | RUSTFLAGS | Wider instructions; small effect expected - control knob. |
| K15 | PGO (+BOLT) | off*, on | profile | profile | profile | profile | profile | Better code layout for the hot path (P5 layout bias, P9). |
| K16 | Timer driver granularity | 1 ms*, finer | n/a (1 ms wheel) | `Timer` | timer | timer | `enable_timer` | Explains the 100 us timer cell. |
| K17 | Host: CPU governor/C-states, isolcpus, IRQ affinity | default*, tuned | host | host | host | host | host | Removes frequency and interrupt jitter (P5, P10); AWS only (needs root). |

`*` = default. K17 runs once per runtime at the end since it changes the host, not the runtime.

## Phase 2 - combinations per runtime (Tokio first)
1. Take every kept knob from phase 1. Build combos greedily: best single knob, then add the next-best, keep if it still improves (the rule above), else drop.
2. Then try pairwise interactions that the mechanisms suggest (e.g. K2 ct + K3 pinned + K9 nodelay; K1 workers=1 + K5 ei=1).
3. Stop when 3 consecutive combos fail the keep rule. Every combo is a trial line in the trials file and is stored like any other.
Order: tokio, smol, compio, glommio, monoio, then the no-runtime control.

### Control: no-runtime busy-poll loop
A plain loop on one pinned core, non-blocking sockets, spinning on recv/epoll with SO_BUSY_POLL where the NIC/kernel allow it; no executor, no wakers. This is what real HFT setups compare against, so every runtime's numbers are reported as a delta from it. Knobs that apply: K3, K4, K8, K9, K13-K15, K17, plus SO_BUSY_POLL off/50 us. Needs a `busypoll` adapter (TDD) in the stacked PR. Hypothesis: lowest p50/p99 of all at the cost of a full core; the gap to each runtime is that runtime's scheduling overhead.

Runtime order: `ours` is NOT swept in phases 1-2: our runtime is designed only in phase 4, from these findings. glommio/monoio need knob-runner adapters (`glommio-knob`, `monoio-knob`, same `ARL_KNOBS` keys, TDD) in a stacked PR before their AWS rows run; they have no LOCAL pilot rows yet.

## Phase 3 - every trial's raw data is saved
- `results/<version>/<label>/<trial>/<workload>/rep<k>.json` raw output (HdrHistogram base64 inside) plus `.err`. Every run writes to `results/<version>/run.out`, so that all get the same arguments; the file goes to its place after a good run. A failed run leaves only its `.err`, and the record of `remote_wake` that says why it failed (`docs/remote-wake.md`).
- `results/<version>/index.csv`: version, label (`local` or `aws`), trial, runtime, workload, rep, settings, p50/p99/p99.9 ns, count, host, commit, file.
- `results/<version>/order-<label>-seed<seed>.txt` run order. Raw data is never edited; a rerun is a new version.

## Phase 4 - design our HFT runtime from the findings
Map each kept knob to a design rule (e.g. K2+K3 -> thread-per-core, pinned, no stealing on the trading path; K9 -> nodelay by default; K10 -> spin on the hot core). Write the design doc, then build our runtime with TDD and run the same workloads on it against the best config of each of the five runtimes. The existing `ours` (tpc) prototype is only a starting point, not part of phases 1-2.

## Phase 5 - test against Hyperliquid
Run `hl_record` / `hl_replay` (U1 trading path) with the best config of every runtime and our phase-4 runtime, replayed from a recorded HL feed on AWS Tokyo; live read-only HL comparison last. No orders or funds.

## LOCAL pilot (label `local`, not AWS)
Host: Reason cloud VM, 2 vCPU x86_64, shared. 15 trials x 3 workloads x 4 reps, 0.5 s warm-up, 1.5 s measure, seed 20261210.
Raw data: `results/v1-pilot/`. Table regenerated by `python3 scripts/knob_summary.py results/v1-pilot/index.csv`.
Units are microseconds (the plan template asked ms; these deltas are sub-millisecond). n = 4 runs per cell, so most CIs cross 0: read them as direction, not proof.

| Trial | Workload | n | p50 us | Δp50 us [95% CI] | p99 us | Δp99 us [95% CI] | p99.9 us | Δp99.9 us [95% CI] |
|---|---|---|---|---|---|---|---|---|
| ours-base | spawn | 4 | 0.2 | baseline | 0.2 | baseline | 0.3 | baseline |
| ours-base | wake | 4 | 4.2 | baseline | 4.4 | baseline | 8.0 | baseline |
| smol-base | echo64 | 4 | 28.3 | baseline | 90.4 | baseline | 1230.8 | baseline |
| smol-base | spawn | 4 | 7.6 | baseline | 12.4 | baseline | 16.3 | baseline |
| smol-base | wake | 4 | 6.2 | baseline | 7.5 | baseline | 42.6 | baseline |
| smol-mimalloc | echo64 | 4 | 25.3 | -3.0 [-11.6, 1.9] | 38.2 | -52.2 [-189.6, 42.3] | 1071.6 | -159.2 [-4601.3, 2852.9] |
| smol-mimalloc | spawn | 4 | 7.8 | 0.2 [-6.5, 7.8] | 11.0 | -1.4 [-6.0, 5.8] | 14.8 | -1.6 [-6.2, 5.9] |
| smol-mimalloc | wake | 4 | 2.4 | -3.8 [-4.8, -0.7] | 4.8 | -2.8 [-62.9, -0.3] | 8.5 | -34.1 [-118.0, -1.2] |
| smol-threads2 | echo64 | 4 | 27.0 | -1.3 [-9.1, 5.3] | 39.8 | -50.6 [-188.0, 53.7] | 338.0 | -892.9 [-5335.0, -281.1] |
| smol-threads2 | spawn | 4 | 6.4 | -1.2 [-5.0, 8.8] | 16.5 | 4.1 [-3.2, 9.5] | 20.2 | 3.8 [-5.6, 10.0] |
| smol-threads2 | wake | 4 | 6.1 | -0.1 [-3.8, 0.1] | 7.1 | -0.4 [-60.6, 1.0] | 10.7 | -31.9 [-115.8, 0.6] |
| tokio-base | echo64 | 4 | 1085.4 | baseline | 1924.1 | baseline | 2030.6 | baseline |
| tokio-base | spawn | 4 | 14.5 | baseline | 18.1 | baseline | 22.4 | baseline |
| tokio-base | wake | 4 | 3.2 | baseline | 4.6 | baseline | 7.5 | baseline |
| tokio-ct | echo64 | 4 | 1081.3 | -4.1 [-50.2, 35.3] | 1932.8 | 8.7 [-42.0, 31.2] | 2017.3 | -13.3 [-948.2, 13.3] |
| tokio-ct | spawn | 4 | 0.6 | -14.0 [-14.3, -5.3] | 0.6 | -17.5 [-18.7, -10.1] | 0.7 | -21.7 [-23.7, -12.1] |
| tokio-ct | wake | 4 | 2.1 | -1.1 [-2.8, 2.8] | 3.0 | -1.6 [-2.1, 2.7] | 6.3 | -1.2 [-3.5, 66.7] |
| tokio-ei1 | echo64 | 4 | 1139.7 | 54.3 [0.0, 116.5] | 1959.4 | 35.3 [-3.1, 76.8] | 2062.8 | 32.3 [-902.7, 803.8] |
| tokio-ei1 | spawn | 4 | 5.4 | -9.2 [-10.8, -0.5] | 9.7 | -8.3 [-10.4, -1.0] | 14.2 | -8.2 [-11.5, 54.4] |
| tokio-ei1 | wake | 4 | 4.8 | 1.7 [-1.7, 3.3] | 5.5 | 0.9 [0.1, 2.5] | 9.0 | 1.5 [-0.9, 3.8] |
| tokio-ei255 | echo64 | 4 | 1101.8 | 16.4 [-49.2, 74.8] | 1927.7 | 3.6 [-38.9, 43.0] | 2031.6 | 1.0 [-933.9, 789.5] |
| tokio-ei255 | spawn | 4 | 9.4 | -5.1 [-10.7, 4.2] | 13.0 | -5.1 [-10.7, 3.7] | 17.2 | -5.2 [-12.3, 5.2] |
| tokio-ei255 | wake | 4 | 4.8 | 1.7 [-1.7, 3.4] | 5.6 | 0.9 [-0.4, 3.8] | 9.0 | 1.5 [-1.6, 64.6] |
| tokio-ei7 | echo64 | 4 | 1107.5 | 22.0 [-12.8, 87.0] | 1937.4 | 13.3 [-49.2, 76.8] | 2027.5 | -3.1 [-938.0, 844.8] |
| tokio-ei7 | spawn | 4 | 14.4 | -0.2 [-0.5, 8.5] | 17.5 | -0.6 [-1.9, 11.6] | 21.5 | -1.0 [-3.8, 110.4] |
| tokio-ei7 | wake | 4 | 3.9 | 0.7 [-2.6, 3.4] | 5.5 | 0.8 [-1.7, 2.5] | 9.4 | 1.9 [-2.6, 64.0] |
| tokio-gqi1 | echo64 | 4 | 1122.3 | 36.9 [-15.4, 89.9] | 1943.0 | 18.9 [-32.3, 195.6] | 2026.5 | -4.1 [-905.2, 5883.4] |
| tokio-gqi1 | spawn | 4 | 10.1 | -4.5 [-10.8, 4.6] | 12.3 | -5.8 [-12.2, 3.8] | 15.9 | -6.5 [-13.9, 4.6] |
| tokio-gqi1 | wake | 4 | 4.8 | 1.6 [-1.7, 3.3] | 5.4 | 0.8 [-1.7, 2.3] | 9.1 | 1.5 [-2.4, 63.7] |
| tokio-gqi127 | echo64 | 4 | 1099.8 | 14.3 [-13.3, 63.0] | 1943.6 | 19.5 [-16.4, 47.6] | 2590.7 | 560.1 [-449.5, 2208.8] |
| tokio-gqi127 | spawn | 4 | 14.8 | 0.2 [-0.3, 8.9] | 19.8 | 1.8 [-1.0, 55.2] | 24.8 | 2.3 [-2.2, 113.1] |
| tokio-gqi127 | wake | 4 | 1.5 | -1.6 [-3.3, 1.6] | 3.0 | -1.7 [-2.1, 0.8] | 5.4 | -2.1 [-4.0, 2.0] |
| tokio-gqi7 | echo64 | 4 | 1102.8 | 17.4 [-32.8, 63.2] | 1970.2 | 46.1 [6.7, 455.7] | 2909.2 | 878.6 [-475.1, 6579.2] |
| tokio-gqi7 | spawn | 4 | 14.7 | 0.1 [-0.3, 8.8] | 18.2 | 0.2 [-1.4, 7.5] | 23.6 | 1.1 [-1.2, 10.7] |
| tokio-gqi7 | wake | 4 | 4.9 | 1.8 [-1.6, 3.8] | 7.5 | 2.9 [-1.7, 5.6] | 65.1 | 57.6 [-2.7, 115.4] |
| tokio-mimalloc | echo64 | 4 | 1122.3 | 36.9 [-32.8, 93.2] | 1938.4 | 14.3 [-34.8, 66.6] | 2055.7 | 25.1 [-888.8, 1532.9] |
| tokio-mimalloc | spawn | 4 | 14.5 | -0.0 [-0.4, 8.6] | 17.6 | -0.5 [-1.6, 45.7] | 21.4 | -1.1 [-4.0, 110.6] |
| tokio-mimalloc | wake | 4 | 4.8 | 1.6 [-1.7, 3.3] | 5.0 | 0.4 [-1.7, 2.0] | 8.8 | 1.2 [-2.7, 3.5] |
| tokio-pinned | echo64 | 4 | 1102.8 | 17.4 [-10.2, 138.2] | 1924.6 | 0.5 [-35.3, 100.4] | 2303.5 | 272.9 [-519.2, 2036.7] |
| tokio-pinned | spawn | 4 | 6.9 | -7.7 [-8.0, 1.0] | 11.3 | -6.7 [-9.5, 1.1] | 18.0 | -4.5 [-6.7, 63.6] |
| tokio-pinned | wake | 4 | 4.8 | 1.7 [-0.0, 3.4] | 5.1 | 0.5 [0.1, 2.2] | 9.1 | 1.6 [-0.3, 3.9] |
| tokio-workers1 | echo64 | 4 | 1114.6 | 29.2 [-11.3, 80.6] | 1925.6 | 1.5 [-42.5, 42.0] | 2008.6 | -22.0 [-956.9, 32.3] |
| tokio-workers1 | spawn | 4 | 10.5 | -4.1 [-10.5, 4.6] | 13.4 | -4.6 [-13.4, 48.6] | 17.1 | -5.3 [-12.2, 105.1] |
| tokio-workers1 | wake | 4 | 4.8 | 1.6 [-1.7, 3.3] | 5.4 | 0.8 [-1.7, 3.5] | 9.1 | 1.6 [-2.5, 67.0] |

### What the pilot already says (LOCAL, to be confirmed on AWS)
- tokio `current_thread` (K2) cut spawn p50 from 14.5 to 0.6 us with a CI excluding 0: removing cross-thread hand-off is the largest single effect seen.
- tokio echo64 sits at ~1.1 ms p50 vs smol 28 us. Hypothesis: Nagle + delayed ACK on the tokio echo path (K9 TCP_NODELAY); this must be checked before any echo comparison is published.
- `event_interval=1` and pinning (K3) helped tokio spawn; no knob moved tokio wake reliably at n=4.
- smol: mimalloc helped wake (p50 6.2 -> 2.4 us, CI excludes 0); SMOL_THREADS=2 cut echo64 p99.9.
- The pilot also ran the old `ours` prototype (rows kept as raw data, marked out of scope for phases 1-2); it has no echo64 workload (4 runs recorded as failed).

## AWS cost and time estimate (full sweep, 2 x c7i.xlarge Tokyo, ~$0.2247/h each)
Assumptions: 5 runtimes (tokio, smol, compio, glommio, monoio) + busy-poll control (~10 trials x 6 x 10 x 13 s = 2.2 inst-h, included below) x ~26 trials (17 single + ~9 combos) x 6 workloads x 10 reps x 13 s (2 s warm-up + 10 s measure + 1 s overhead) = 101,400 s = 28.2 instance-hours of runs. Phase 4 adds our runtime: 1 x ~26 trials x 6 x 10 x 13 s = 5.6 instance-hours.
| Item | Hours | Cost |
|---|---|---|
| Phase 1+2 sweep split across both instances in parallel | 15.2 h wall, 30.4 inst-h | $6.83 |
| Or: both instances as client/server pair for every cell | 30.4 h wall, 60.8 inst-h | $13.66 |
| Phase 4 runs of our runtime (split / paired) | 2.8 / 5.6 h wall | $1.27 / $2.53 |
| Setup, build, K17 host tuning, reruns (+20%) | +3.5-7 h wall | +$1.5-3.0 |
| Phase 5 HL replay, 2 instances | ~2 h | $0.90 |
| EBS gp3 + data transfer | - | ~$0.50 |
| **Total** | **~23-46 h wall** | **~$11.0-20.6** |
The paired setup exceeds the approved $15 cap; recommended: split mode (~$11.0), or paired only for echo64 (~$13). Placeholders: per-cell time and trial count are estimates, not AWS measurements. All AWS work goes through the AWS Reason, after Ahmed's approval.

## Adapters and v2 LOCAL pilot (all five runtimes + no-runtime control)
New runners: `glommio-knob` (pin_core, spin_before_park_us, nodelay), `monoio-knob` (pin_core, driver=uring|legacy, entries, nodelay), `compio-knob` (pin_core, event_interval, nodelay), `busypoll` (pin_core, busy_poll_us = SO_BUSY_POLL, nodelay); `tokio-knob` gains `nodelay`. Unknown keys are refused. Trials: `configs/knob-sweep/pilot2-local.trials`; data: `results/v2-pilot/` (LOCAL, 2-vCPU cloud VM, 3 runs/cell, direction only); table: `results/v2-pilot/summary.md`.
TCP_NODELAY check: tokio echo64 p50 is 1131 µs with nodelay on and 1154 µs with it off, so nodelay is not the cause. The likely cause is `echo_tokio`'s paced `sleep_until` hitting tokio's 1 ms timer wheel (tokio timer1ms also overshoots by about 73 µs). The tokio echo comparison should use an unpaced loop before it is published.

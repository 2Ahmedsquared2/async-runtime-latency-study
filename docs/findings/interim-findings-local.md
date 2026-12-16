# Findings so far: what is measured, what each change did, and design rules for our runtime

**Status: interim. Every number here is LOCAL (2-vCPU cloud dev VM, Intel Xeon, kernel 6.1, 2026-12-10/11), not AWS.** The AWS run has not happened (needs the IAM role and approval of the ~$10-15 estimate). Effects are in **microseconds (µs)**; nothing in this study is at the millisecond scale except tokio's timer overshoot.

## 1. What is real and what is a placeholder

| Data | Status |
|---|---|
| `data/local/unpinned`, `data/local/pinned`: tokio-mt, tokio-ct, smol × echo64, echo4k, spawn, wake, timer100us, timer1ms; 10 runs × 30 s each, shuffled order | **Real, local** (harness commit d07c5f7) |
| `data/local/ablation-allocator`: system vs mimalloc, pinned, tokio-ct spawn/echo64 and smol spawn; 6 interleaved runs × 10 s | **Real, local** (this PR) |
| AWS (c7i/bare-metal) numbers, every article headline number | **PLACEHOLDER**: not measured |
| Tuned tier (`configs/tuned/*`: LIFO slot, event_interval, global queue interval, per-core runtimes) | **PLACEHOLDER**: not measured |
| Compio / io_uring, fanout64, uneven, hl-replay, "ours" (tpc) cells | **PLACEHOLDER**: not measured |
| SMT, CPU governor, isolcpus/nohz_full, IRQ affinity | **PLACEHOLDER**: not tested (can't be controlled on this VM) |

Method (`scripts/ablation/attribute.py`): effect = median over runs of B minus median over runs of A, per percentile; 95% bootstrap CI (10k resamples, seed 42); two-sided permutation p on the difference of medians. With 10 runs the smallest possible p is about 0.001. These are per-run percentiles, so p99.9 is noisier than p50.

## 2. Did the changes make a real difference? (local)

Yes, for two of them. **Pinning** and **choosing the single-threaded scheduler** are big, significant effects. **mimalloc** is tiny or not measurable. **Timer resolution** is the largest effect of all, but it's a design property of the runtime, not something we tuned.

## 3. Per-change attribution (local)

| Change | Cell | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] | Mechanism hypothesis | Confidence |
|---|---|---|---|---|---|---|
| Pin to one core (unpinned → `taskset -c 1`) | tokio-mt spawn | −10.6 [−10.7, −10.5] (−73%) | −13.1 [−13.7, −12.2] | −13.8 [−16.5, −13.0] | With 2 cores, wakes cross cores: one IPI/futex wake plus cache-line migration ≈ 10 µs on this VM. Pinning keeps them on one core | High that this is the effect; medium on the mechanism (no perf counters yet) |
| Pin | tokio-mt / smol echo64 | −9.5 / −10.0 (−52 to −54%) | −10.0 / −10.4 | −14.3 / −14.3 | Same thing: smol's reactor helper thread and tokio-mt workers wake each other across cores | High / medium |
| Pin | all runtimes, wake | −0.4 to −1.0 | −3.1 to −3.6 | **−216 to −226 (−95%)** | The unpinned p99.9 of ~230 µs looks like scheduler preemption/migration (a time slice from another thread or the VM). On one core it disappears | High on the effect, medium on the cause |
| Pin | tokio-ct (any I/O / spawn) | ≈0 (−0.03 spawn) | ≈0 to −0.1 | ≈0 | Already a single thread, so there are no cross-core wakes to remove | High |
| Scheduler: multi-thread → current-thread (tokio, pinned) | spawn | −3.5 [−3.5, −3.5] (−88%) | −4.2 | −7.5 | MT spawn goes through the inject queue and unpark/notify machinery even on one core; CT pushes to a local queue | High |
| Scheduler MT → CT (pinned) | echo64 / echo4k | −2.4 / −2.5 (−30%) | −5.2 / −5.7 (−47%) | −2.9 / −3.3 | Worker park/unpark plus the I/O driver handoff between threads | High / medium |
| Scheduler MT → CT (pinned) | wake | **+0.64 (+14%)** | +0.95 | +2.4 | CT is slower here; the likely cause is that it polls the driver/timer on every tick, while MT's wake fast path skips that. Unconfirmed | Effect high, cause low |
| Scheduler MT → CT (unpinned, 2 cores) | spawn / echo64 | −14.0 (−96%) / −12.0 (−68%) | −17.2 / −14.4 | −21.2 / −17.2 | The pinning effect plus the CT saving combined | High |
| Runtime: tokio-ct → smol (pinned) | echo64 / spawn | +3.7 / +3.8 | +7.1 / +7.1 | +5.1 / +10.3 | smol's `block_on` + async-executor uses a shared reactor and atomic task state; a spawn costs ~4 µs vs 0.5 µs | High on effect, medium on cause |
| Timer resolution: tokio → smol | timer100us / timer1ms | −950 / −1051 | −1950 / −1098 | −1976 / −1074 | tokio's timer wheel rounds up to 1 ms ticks (overshoot 0.95-1.95 ms); smol uses exact deadlines via the reactor (overshoot ~6 µs) | High (documented behavior) |
| Allocator: system → mimalloc (pinned) | tokio-ct spawn | −0.03 [−0.03, −0.02] (−6%), p=0.014 | −0.03 (−6%), p=0.010 | −4.0 [−5.2, −0.6] (−69%), p=0.04 | Spawn allocates one task per iteration; mimalloc's thread-local free lists are slightly faster, and its tail is shorter because it avoids glibc arena trimming. Weak evidence, 6 runs | Low-medium |
| Allocator | smol spawn | ≈0 | ≈0 | −4.0 [−7.8, +2.1], n.s. | No measurable effect | Low |
| Allocator | tokio-ct echo64 | inconclusive (very wide CI) | inconclusive | inconclusive | Under `taskset -c 1` the echo client and server share one core, and these 10 s runs were dominated by run-to-run noise. Needs a re-run | None |
| Tuned tier knobs (LIFO slot, event_interval=1, global_queue_interval, per-core SO_REUSEPORT) | — | PLACEHOLDER | PLACEHOLDER | PLACEHOLDER | Designed in `docs/preregistered-tuning.md` | — |

Caveats: this is one 2-vCPU VM with up to 0.2% CPU steal, so the absolute numbers will change on AWS. The cross-core cost (~10 µs) is especially VM-dependent; on bare metal we expect 1-3 µs (PLACEHOLDER). The pinned runs pin the client and the server to the same core, so "pinned echo" measures single-core round trips, not a realistic NIC path.

## 4. Design rules for our own runtime (from local data; to be confirmed on AWS)

1. **Thread-per-core, no cross-core wakeups on the hot path.** Cross-core wakes cost ~10 µs at p50 and ~14 µs at p99.9 here, which is the largest effect we control. Keep each task, its I/O and its wakers on one core.
2. **Spawn into a core-local, non-atomic queue.** tokio-ct spawns in 0.5 µs; tokio-mt pinned takes 4 µs and smol 4.3 µs. Budget: spawn ≤ 0.5 µs p99 (local).
3. **The timer needs sub-millisecond resolution.** A 1 ms wheel adds 0.95-1.95 ms of overshoot, more than every other effect combined. Use a hierarchical wheel with ≤ 10 µs ticks, or deadline-driven `epoll_pwait2`/io_uring timeouts (smol's approach gives ~6 µs).
4. **Pin threads and own the core.** Pinning removed ~95% of the wake p99.9 (230 → 12 µs). The runtime should set its own affinity at startup, not rely on the operator.
5. **Don't poll the driver on every tick when there is ready work.** This is a hypothesis to explain tokio-ct's +0.6 µs on wake; test it with an event_interval ablation (PLACEHOLDER).
6. **The allocator is second order.** Use mimalloc or a per-core slab (as `src/tpc.rs` does) for task storage; expect ≤ 0.03 µs at p50, with a possible tail gain. Don't prioritize it over 1-3.

## 5. Ablations still to run (one change at a time, fixed seed, interleaved, ≥ 10 runs)

| Ablation | Toggle | Where | Cost |
|---|---|---|---|
| Tuned tier per knob | tokio `event_interval` 61→1, `disable_lifo_slot`, `global_queue_interval`; smol local executor vs global | local first, then AWS | local: free, ~1 h machine time |
| Allocator re-run | system vs mimalloc on echo with client and server on separate pinned cores | local 4+ vCPU or AWS | small |
| Bare-metal cross-core cost | pinned same-core vs cross-core wake | AWS | inside the ~$10-15 estimate (PLACEHOLDER) |
| Compio io_uring, SQPOLL on/off | `configs/tuned/compio/*` | AWS (needs io_uring) | inside estimate |
| "ours" (tpc) vs tokio-ct | runtime | local + AWS | small |

Reproduce: `scripts/ablation/allocator_ablation.sh data/local/ablation-allocator 6 10` then `python3 scripts/ablation/attribute.py` (full tables below).

## Appendix: full attribution tables (local)

### Pinning (unpinned -> taskset -c 1)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| smol echo4k | -10.98 [-11.13, -10.87] p=0.001 (-53%) | -11.22 [-11.48, -10.84] p=0.000 (-45%) | -16.34 [-22.58, -12.86] p=0.001 (-51%) |
| smol echo64 | -9.98 [-10.06, -9.90] p=0.002 (-52%) | -10.35 [-10.67, -10.09] p=0.001 (-44%) | -14.31 [-16.83, -13.01] p=0.001 (-49%) |
| smol spawn | -6.72 [-6.76, -6.64] p=0.001 (-61%) | -6.39 [-6.53, -6.19] p=0.001 (-46%) | -6.74 [-7.42, -6.01] p=0.002 (-38%) |
| smol timer100us | -0.05 [-0.08, -0.02] p=0.001 (-1%) | -0.12 [-0.90, +0.72] p=0.501 (-1%) | +0.02 [-7.07, +6.68] p=1.000 (+0%) |
| smol timer1ms | -0.19 [-0.24, -0.12] p=0.001 (-3%) | -8.78 [-13.90, +12.38] p=0.547 (-40%) | +1.63 [-11.78, +9.95] p=0.945 (+4%) |
| smol wake | -0.98 [-1.06, -0.94] p=0.001 (-15%) | -3.58 [-4.02, -2.29] p=0.001 (-36%) | -225.06 [-230.70, -218.88] p=0.001 (-95%) |
| tokio-ct echo4k | +0.04 [+0.00, +0.06] p=0.004 (+1%) | +0.01 [-2.22, +1.20] p=1.000 (+0%) | +0.06 [-0.13, +0.44] p=0.187 (+1%) |
| tokio-ct echo64 | +0.02 [-0.02, +0.05] p=0.210 (+0%) | -0.88 [-2.21, +0.22] p=0.355 (-13%) | -0.02 [-0.16, +0.10] p=0.831 (-0%) |
| tokio-ct spawn | -0.03 [-0.04, -0.03] p=0.001 (-7%) | -0.11 [-0.12, -0.11] p=0.002 (-18%) | -0.10 [-0.19, -0.02] p=0.004 (-13%) |
| tokio-ct timer100us | +0.00 [+0.00, +0.00] p=1.000 (+0%) | +1.02 [-3.07, +1.02] p=0.660 (+0%) | +4.61 [-15.87, +22.53] p=0.501 (+0%) |
| tokio-ct timer1ms | +0.00 [+0.00, +0.00] p=1.000 (+0%) | -0.51 [-1.54, +1.02] p=0.998 (-0%) | -1.02 [-14.34, +28.16] p=0.952 (-0%) |
| tokio-ct wake | -0.56 [-0.58, -0.52] p=0.009 (-10%) | -3.30 [-3.52, -2.84] p=0.000 (-36%) | -216.33 [-225.39, -212.61] p=0.001 (-94%) |
| tokio-mt echo4k | -10.48 [-10.58, -10.41] p=0.004 (-55%) | -10.76 [-11.10, -10.34] p=0.001 (-47%) | -15.59 [-18.32, -14.47] p=0.001 (-53%) |
| tokio-mt echo64 | -9.52 [-9.65, -9.44] p=0.001 (-54%) | -10.01 [-10.45, -9.51] p=0.001 (-47%) | -14.30 [-25.64, -13.13] p=0.001 (-53%) |
| tokio-mt spawn | -10.56 [-10.70, -10.49] p=0.001 (-73%) | -13.09 [-13.71, -12.15] p=0.001 (-74%) | -13.84 [-16.53, -12.99] p=0.001 (-63%) |
| tokio-mt timer100us | -14.08 [-14.85, -13.31] p=0.010 (-1%) | -15.87 [-26.62, -12.29] p=0.002 (-1%) | -18.43 [-28.67, -2.05] p=0.001 (-1%) |
| tokio-mt timer1ms | -15.36 [-15.36, -14.85] p=0.078 (-1%) | -14.34 [-15.87, -13.31] p=0.008 (-1%) | -51.71 [-116.22, +16.38] p=0.112 (-4%) |
| tokio-mt wake | -0.36 [-0.41, -0.32] p=0.002 (-7%) | -3.11 [-3.27, -2.82] p=0.001 (-39%) | -226.23 [-234.92, -220.12] p=0.001 (-96%) |

### Scheduler flavor, unpinned (tokio-mt -> tokio-ct)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| echo4k | -13.03 [-13.13, -12.94] p=0.002 (-68%) | -16.43 [-16.64, -14.18] p=0.001 (-72%) | -18.90 [-21.69, -17.99] p=0.002 (-64%) |
| echo64 | -11.96 [-12.10, -11.89] p=0.001 (-68%) | -14.36 [-15.46, -13.00] p=0.001 (-68%) | -17.19 [-28.56, -16.06] p=0.002 (-63%) |
| spawn | -14.00 [-14.12, -13.91] p=0.001 (-96%) | -17.17 [-17.58, -17.05] p=0.001 (-97%) | -21.23 [-23.97, -20.40] p=0.001 (-97%) |
| timer100us | -16.64 [-16.90, -15.87] p=0.011 (-2%) | -20.48 [-30.72, -16.90] p=0.001 (-1%) | -25.60 [-37.38, -14.85] p=0.001 (-1%) |
| timer1ms | -17.41 [-17.41, -16.90] p=0.132 (-2%) | -16.38 [-18.43, -14.85] p=0.002 (-1%) | -68.10 [-132.10, -25.09] p=0.001 (-6%) |
| wake | +0.84 [+0.78, +0.88] p=0.001 (+17%) | +1.15 [+0.90, +1.40] p=0.001 (+14%) | -7.49 [-16.13, +2.62] p=0.106 (-3%) |

### Runtime, unpinned (tokio-ct -> smol)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| echo4k | +14.73 [+14.69, +14.86] p=0.001 (+246%) | +18.55 [+16.32, +18.78] p=0.001 (+286%) | +21.62 [+19.41, +27.60] p=0.001 (+203%) |
| echo64 | +13.71 [+13.63, +13.78] p=0.001 (+248%) | +16.56 [+15.22, +17.75] p=0.000 (+244%) | +19.34 [+18.38, +21.82] p=0.001 (+194%) |
| spawn | +10.45 [+10.38, +10.47] p=0.002 (+2015%) | +13.38 [+13.19, +13.51] p=0.001 (+2152%) | +16.92 [+16.18, +17.56] p=0.001 (+2225%) |
| timer100us | -950.36 [-950.38, -950.33] p=0.010 (-99%) | -1949.46 [-1953.04, -1948.70] p=0.011 (-100%) | -1971.86 [-1982.47, -1961.34] p=0.002 (-99%) |
| timer1ms | -1050.48 [-1050.54, -1050.44] p=0.012 (-99%) | -1089.33 [-1099.62, -1085.42] p=0.001 (-98%) | -1076.83 [-1085.44, -1063.01] p=0.001 (-96%) |
| wake | +0.68 [+0.64, +0.76] p=0.001 (+12%) | +0.86 [+0.60, +1.11] p=0.001 (+10%) | +8.51 [-2.11, +16.32] p=0.076 (+4%) |

### Scheduler flavor, pinned (tokio-mt -> tokio-ct)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| echo4k | -2.51 [-2.54, -2.45] p=0.001 (-29%) | -5.66 [-6.06, -4.35] p=0.001 (-47%) | -3.25 [-4.18, -2.78] p=0.001 (-23%) |
| echo64 | -2.42 [-2.47, -2.38] p=0.001 (-30%) | -5.24 [-5.66, -4.34] p=0.001 (-47%) | -2.91 [-3.14, -2.76] p=0.001 (-23%) |
| spawn | -3.47 [-3.49, -3.45] p=0.002 (-88%) | -4.19 [-5.14, -3.82] p=0.001 (-89%) | -7.49 [-7.64, -7.41] p=0.001 (-92%) |
| timer100us | -2.56 [-2.56, -2.05] p=0.013 (-0%) | -3.58 [-7.17, -2.05] p=0.011 (-0%) | -2.56 [-25.60, +15.36] p=0.719 (-0%) |
| timer1ms | -2.05 [-2.56, -2.05] p=0.370 (-0%) | -2.56 [-3.07, -1.02] p=0.004 (-0%) | -17.41 [-68.10, +14.34] p=0.364 (-2%) |
| wake | +0.64 [+0.61, +0.68] p=0.001 (+14%) | +0.95 [+0.67, +1.37] p=0.001 (+20%) | +2.41 [+1.27, +3.52] p=0.001 (+24%) |

### Runtime, pinned (tokio-ct -> smol)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| echo4k | +3.71 [+3.65, +3.82] p=0.001 (+62%) | +7.33 [+6.02, +7.54] p=0.000 (+113%) | +5.23 [+4.57, +8.70] p=0.001 (+49%) |
| echo64 | +3.71 [+3.66, +3.76] p=0.001 (+67%) | +7.10 [+6.10, +7.24] p=0.001 (+120%) | +5.06 [+4.69, +5.82] p=0.001 (+51%) |
| spawn | +3.76 [+3.74, +3.79] p=0.001 (+777%) | +7.11 [+7.08, +7.14] p=0.001 (+1391%) | +10.27 [+9.94, +10.37] p=0.001 (+1551%) |
| timer100us | -950.41 [-950.43, -950.39] p=0.012 (-99%) | -1950.61 [-1950.70, -1949.50] p=0.001 (-100%) | -1976.45 [-1994.34, -1957.69] p=0.000 (-99%) |
| timer1ms | -1050.67 [-1050.71, -1050.64] p=0.011 (-99%) | -1097.60 [-1101.46, -1084.00] p=0.001 (-99%) | -1074.18 [-1104.10, -1061.26] p=0.001 (-96%) |
| wake | +0.26 [+0.24, +0.28] p=0.007 (+5%) | +0.58 [-0.03, +1.91] p=0.026 (+10%) | -0.22 [-1.36, +1.10] p=0.607 (-2%) |

### Allocator, pinned (system -> mimalloc)
| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |
|---|---|---|---|
| smol spawn | +0.01 [-0.02, +0.05] p=1.000 (+0%) | -0.04 [-3.87, +0.27] p=0.353 (-1%) | -3.98 [-7.83, +2.06] p=0.253 (-27%) |
| tokio-ct echo64 | +12.29 [-17.92, +68.10] p=0.456 (+1%) | +13.31 [-343.55, +86.02] p=0.502 (+1%) | +131.58 [-2353.66, +2917.89] p=0.674 (+6%) |
| tokio-ct spawn | -0.03 [-0.03, -0.02] p=0.014 (-6%) | -0.03 [-0.04, -0.03] p=0.010 (-6%) | -3.99 [-5.21, -0.57] p=0.040 (-69%) |

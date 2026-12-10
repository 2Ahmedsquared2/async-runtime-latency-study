# Pre-registered tuned configurations (tier 2)

Committed before any measured run, following the Article 2 runtime spec (B2).
These presets are frozen: a change after the first measured run means a new
named tier, never an edit. Every run record stores the git SHA and config SHA.
Tuning against pilot data uses a separate pilot capture never used in final results.

Use cases: U1 trading bot on replay, U2 balanced echo (64 B, 4 KB), U3 uneven
load, U4 fan-out, U5 timers (100 us, 1 ms), U6 wake and spawn. N = pinned worker
cores. Workload code is identical across tiers; tuning is config only.
Allocator: stock tier uses the system allocator; tuned tier uses mimalloc.

No numbers in this document are measurements; no data has been collected.

| Runtime | Use case | Config file | Rationale |
|---|---|---|---|
| tokio | u1 | `configs/tuned/tokio/u1.json` | Single pinned thread minimises hand-offs on the trading path; I/O checked after every task poll. |
| tokio | u2 | `configs/tuned/tokio/u2.json` | One runtime per core with its own SO_REUSEPORT listener avoids cross-core wakes; defaults otherwise. |
| tokio | u3 | `configs/tuned/tokio/u3.json` | Uneven load needs stealing; LIFO slot disabled because a task in it cannot be stolen. |
| tokio | u4 | `configs/tuned/tokio/u4.json` | Fan-out: as U3 with a shorter global queue interval for fairness of injected tasks. |
| tokio | u5 | `configs/tuned/tokio/u5.json` | Timers on one pinned thread. Tokio timer granularity is 1 ms, so the 100 us cell cannot be tuned. |
| tokio | u6 | `configs/tuned/tokio/u6.json` | Wake/spawn benefits from the LIFO slot (default on). |
| compio | u1 | `configs/tuned/compio/u1.json` | Lowest-latency submit path; SQPOLL thread on its own core. Cell recorded 'not run' if io_uring/SQPOLL refused. |
| compio | u2 | `configs/tuned/compio/u2.json` | Large ring with batching; SQPOLL off because an extra core per ring is unfair at matched cores. |
| compio | u3 | `configs/tuned/compio/u3.json` | As U2; Compio has no work stealing, so nothing more to tune (reported). |
| compio | u4 | `configs/tuned/compio/u4.json` | As U2; Compio has no work stealing, so nothing more to tune (reported). |
| compio | u5 | `configs/tuned/compio/u5.json` | Small ring; timers do not need batching. |
| compio | u6 | `configs/tuned/compio/u6.json` | Small ring; wake/spawn is executor-bound. |
| smol | u1 | `configs/tuned/smol/u1.json` | One LocalExecutor per pinned core with the reactor driven on the same thread, not the shared helper thread. |
| smol | u2 | `configs/tuned/smol/u2.json` | One LocalExecutor per pinned core with the reactor driven on the same thread, not the shared helper thread. |
| smol | u3 | `configs/tuned/smol/u3.json` | Uneven/fan-out loads use the global executor with SMOL_THREADS=N, pinned, so work can spread. |
| smol | u4 | `configs/tuned/smol/u4.json` | Uneven/fan-out loads use the global executor with SMOL_THREADS=N, pinned, so work can spread. |
| smol | u5 | `configs/tuned/smol/u5.json` | One LocalExecutor per pinned core with the reactor driven on the same thread, not the shared helper thread. |
| smol | u6 | `configs/tuned/smol/u6.json` | One LocalExecutor per pinned core with the reactor driven on the same thread, not the shared helper thread. |

Notes:
- Tokio `disable_lifo_slot` needs `--cfg tokio_unstable`.
- Compio cells run a capability probe; if io_uring or SQPOLL is refused the
  cell is recorded as "not run" / "not io_uring", never as Compio's io_uring result.
- Settings must be checked against the pinned crate versions before the harness applies them.

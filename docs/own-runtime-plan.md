# Our own runtime: plan only

Nothing is built until rounds 1 to 4 and the comparison are in. This page says what the runtime must prove, what has to be
measured first, and when we stop. It holds no target numbers: those come from the rounds.

## What it must prove
One claim, for one use: a single-threaded, latency-first runtime has a lower p99 than the best tuned existing runtime on
the same host, by at least 10%, without being worse by 10% or more anywhere in the same list of workloads.

- "Best tuned" means the winner of the comparison, per workload, not a stock base. Beating a stock runtime proves only
  that its defaults can be improved.
- If it wins only because it spins on a core, that is a result about spinning. The tuned runtimes get the same
  cores and may spin where they have a setting for it.
- If the best existing runtime is already within 10% of the floor (below), there is nothing to win, and the article says so.

## What we start from
`src/mini.rs` (`docs/mini-runtime.md`): one thread, epoll, binary-heap timers. Measured on a small shared machine, 5 runs per
cell, so these are directions, not results:
- busy-polling instead of parking took about 5 us off a cross-thread wake and removed the millisecond rounding of timers;
- pinning alone and cached wakers made no clear difference;
- its win over the no-runtime floor on echo is a harness difference (one thread against two), not a win.

There is also an older prototype, `ours` (`src/tpc.rs`: thread per core, busy-poll, no echo). It has been out of scope since
`docs/knob-sweep-plan.md`. One of the two is deleted before building starts, so that only one is measured.

## What each round decides
| Question | Decided by | If yes | If no |
|---|---|---|---|
| Is there room above the floor? | comparison: best tuned runtime against the floor, per workload | go on with those workloads only | stop |
| io_uring or epoll? | rounds 1 and 2: monoio on io_uring against `monoio-legacy`, echo64; raw `uring-base` as the floor | io_uring driver | keep epoll |
| Submission polling, cooperative or deferred task running? | round 2: `monoio-sqpoll`, `monoio-coop-taskrun`, `monoio-defer-taskrun`, `compio-sqpoll` | use the one that is BETTER in round 2 and again in round 3 | leave it out |
| Registered buffers? | round 2: `uring-regbuf` against `uring-base` | in the design from the start, since it shapes the buffer API | plain buffers |
| Allocator? | round 2: the two mimalloc trials, spawn | choose the allocator first, then look at task slabs | system allocator |
| Pinned or not? | pinned against unpinned pass, described only: the frozen rules never pool or test across them | the runtime sets its own affinity | leave it to the user |
| Timer design? | timer1ms, with its limits: p99 only, 10 runs | exact deadlines, no 1 ms wheel | same: a 1 ms tick cannot serve a latency-first use |

A setting that is INCONCLUSIVE is not a reason to build anything.

## What must be fixed in the method first
1. **The same thread layout for all.** In the multi-threaded tokio and smol cells the measured loop runs outside the workers, so
   spawn and wake include a hop that single-threaded runtimes do not pay. Our runtime is compared with
   single-threaded ones (tokio current-thread, monoio, compio, glommio) for the claim; the multi-threaded rows are shown apart.
2. **A floor with the same layout:** one thread running client and server with no runtime, for epoll and for io_uring.
3. **An open-loop echo run** at fixed rates, because closed loops hide queueing. The claim is made on both or not at all.
4. **At least two hosts,** with the rule for combining them written first. Two hosts of one type have already differed by up
   to 30% on a timer p99.

## Build order, once the gates above are passed
One change per step, each with its test first and its own trial line, as `mini` did: floor with the same layout, driver, run queue
without a lock for local wakes, timers, then buffers. A step stays only if it is BETTER by the frozen rule, or if it
makes the code simpler with NO PRACTICAL DIFFERENCE. It stays small: no work stealing, no file I/O, Linux only.

## Final test
The same rules as `docs/round2-preregistration.md` (p99 per run, 10% margin, Holm), 30 runs per cell, the runtime against the
comparison's winner, registered before the run. The result is published whichever way it goes.

Cost, worked out and not approved: the comparison takes 5 configs, 30 runs and both passes in about 6.1 hours, so two
configs take about 2.6 hours per host, about $2 on two hosts at $0.357 per hour. The open-loop runs are extra and not priced yet.

## When to stop
- No workload has 10% of room above the floor.
- After the driver and run-queue steps nothing is BETTER than the best tuned runtime.
- The total spend would pass the limit Ahmed set.

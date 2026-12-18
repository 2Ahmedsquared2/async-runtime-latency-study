# Research log

What each round found and what it changed in the plan, newest last. The rules are in `docs/round3-registration.md` and
`docs/feedback-rounds.md`; this page only records what happened. Decisions are marked with who made them.

## 2026-12-18: glommio round 2 (A6) and the A/A pass

Run `art2-rnext-1797625502-51243` at 4deaa92, two hosts, 10 runs per cell, passes `aws-glommio-r2` (5 trials) and `aws-aa`
(each runtime's base twice). All glommio numbers here come from a search round and are exploratory (A6).

- **Result.** `glommio-pin3-spin10` against `glommio-base`: wake p99 ratio 0.532 [0.510, 0.548] on host 0 and
  0.546 [0.538, 0.559] on host 1, BETTER on both. Wake p99 went from 7.6 to 4.1 us and from 7.8 to 4.3 us. spawn, timer1ms and
  echo64 did not move (timer1ms host 0 INCONCLUSIVE, the rest NO PRACTICAL DIFFERENCE). `glommio-pin3`, `glommio-spin10` and
  `glommio-preempt10s` were NO PRACTICAL DIFFERENCE in every cell. Score of the best trial by the `docs/feedback-rounds.md` rule: 0.868.
- **A/A floor.** 0 of 40 A/A cells came out BETTER or WORSE (32 NO PRACTICAL DIFFERENCE, 8 INCONCLUSIVE). The largest A/A
  move on wake was 16.4% (monoio, host 1). The glommio wake move is about three times further from 1 than that.
- **Why spin only helps when pinned.** In glommio 0.9.0 the executor drops `spin_before_park` when it has no CPU binding:
  `src/executor/mod.rs:1155-1158` (`None => config.spin_before_park = None`), and `Placement::Unbound` always gives no binding
  (`src/executor/placement/mod.rs:461-466`). Our adapter uses `Placement::Unbound` when `pin_core` is not set (`src/adapters.rs`).
  The docs of `spin_before_park` and `Placement` do not mention this
  (https://docs.rs/glommio/0.9.0/glommio/struct.LocalExecutorBuilder.html, https://docs.rs/glommio/0.9.0/glommio/enum.Placement.html).
  Spinning before sleep is the Seastar design that glommio's park path points to: "Seastar ensures that sleeping is rare by
  polling for work for a short while before sleeping" (https://www.scylladb.com/2018/02/15/memory-barriers-seastar-linux/).
  Why echo64 did not move was not traced.
- **Method finding: round 1's spin trials never spun.** `glommio-spin10`, `glommio-spin100` and `glommio-spin1000` in
  `configs/round1/screening.trials` set no `pin_core`, so by the lines above the spin was dropped in both passes (the pinned
  pass pins the process from outside, which does not give the executor a binding). Round 1's spin results measure nothing about
  spinning; they are base-against-base pairs. The round 1 "spin10 wake 0.950" that A6 picked `glommio-spin10` on was noise.
  For round 3, the spin values 100 and 1000 count as "already tested" by name only; the rule as written still counts them.
- **Decisions.** None new. Round 3 follows A6 and `docs/feedback-rounds.md`; its trials file is written and registered before
  its run.
- **Not measured.** CPU time of the spinning core (no column for it), the cost of each step the spin skips (membarrier, eventfd
  write, thread wake-up), and the idle states of the host cores.

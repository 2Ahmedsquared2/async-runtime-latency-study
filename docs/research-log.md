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

## 2026-12-18: glommio round 3 (A6)

Run `art2-rnext-1797639637-9013` at 8dbbf87, two hosts, 10 runs per cell, pass `aws-glommio-r3` (4 trials, 320 runs scored).
Exploratory, like every glommio search number (A6).

- **Result.** All three pinned spin values beat `glommio-base` on wake, on both hosts. p99 ratio, host 0 / host 1:
  `pin3-spin5` 0.542 [0.533, 0.554] / 0.523 [0.509, 0.544], `pin3-spin10` 0.540 [0.534, 0.556] / 0.524 [0.518, 0.546],
  `pin3-spin32` 0.543 [0.533, 0.555] / 0.527 [0.516, 0.549], all BETTER. Wake p99 went from 7.8 us to 4.2-4.3 us (host 0) and
  from 7.8 us to 4.1 us (host 1). spawn, timer1ms and echo64 were NO PRACTICAL DIFFERENCE in every cell (ratios 0.982 to 1.037).
- **The spin length does not matter here.** The three wake ratios lie within 0.003 of each other on host 0 and 0.004 on host 1,
  and each CI holds the other two values. The largest wake move in the A/A pass was 16.4%. The scorer contrasts each trial with
  the base only, so no spin-against-spin test was run; the overlap is the evidence. At this display step (0.1 us) the absolute p99s
  are 4.2, 4.2, 4.3 us and 4.1, 4.1, 4.1 us.
- **What that says about the mechanism.** If a wake often came later than 5 us after the executor went idle, spin 5 would park on
  those and its tail would be worse than spin 32's. It is not, so the gain comes from skipping the park at all, not from how long
  the spin lasts. Inference from the p99 only: the gap between going idle and the notify was not recorded.
- **Repeat of round 2.** `pin3-spin10` wake was 0.532 [0.510, 0.548] / 0.546 [0.538, 0.559] in round 2 and
  0.540 [0.534, 0.556] / 0.524 [0.518, 0.546] here: within 0.022, with overlapping CIs on both hosts. The hosts of the two runs
  are different machines, so this is a repeat on new hosts, not on the same ones.
- **Scores** (`docs/feedback-rounds.md`, the worse host of the geometric mean of the four ratios): `pin3-spin10` 0.861,
  `pin3-spin5` 0.861, `pin3-spin32` 0.861 (worse host: 0.861, 0.861, 0.861; computed as `scripts/finetune_trials.py` does it,
  from the unrounded ratios; the three-digit ratios in VERDICTS.md give 0.862 for spin32, which is not the score). The gaps
  between them come from cells other than wake, each within 4% of 1.
- **Decision for round 4 (by the rule, not new).** No neighbour scored better than `pin3-spin10` at three digits, so nothing is
  combined. spin5 and spin32 tie at 0.861 and each changes as many settings; the name order (spin10, spin32, spin5) puts
  spin10 first, a tie-break and not a measured win. New values are left (7 and 18, log-halfway towards 5 and 32), so by "Round 3 to 4" glommio is not stopped: round 4 is
  `glommio-base`, `glommio-pin3-spin10`, `glommio-pin3-spin7`, `glommio-pin3-spin18`. Round 3 predicts it will separate
  nothing. glommio's setup for the comparison is the best score of round 4; until then the best so far is `glommio-pin3-spin10`.
- **Correction to the entry above.** The A/A count is 27 NO PRACTICAL DIFFERENCE and 13 INCONCLUSIVE out of 40, not 32 and 8
  (recount of `aws-aa/VERDICTS.md` of run `art2-rnext-1797625502-51243`). Still none BETTER or WORSE.
- **Not measured.** CPU time of the spinning core, so the cost of a longer spin is unknown (a shorter spin can only burn less, but
  that is not shown here); the time between going idle and the notify; the cost of each step a spin skips; core idle states.
  p99.9 for timer1ms is n/a (fewer than 100,000 samples per cell).

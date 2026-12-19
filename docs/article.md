# Five Runtimes, Four Rounds, One Honest Table: How Much Does Tuning a Rust Async Runtime Buy You?

Draft v1, 2026-12-19. Not reviewed by Ahmed. Every number names its run and the file it comes from. The final comparison is
still running, so the ranking below is not the result yet. It is marked `CMP`.

<!-- CMP: headline sentence. Replace with the registered comparison's result once it is scored: which runtime, which workload,
what the tuned setup costs. Until then the paragraph below is about the search only. -->

We tuned five Rust async runtimes, one setting at a time, across four registered rounds on AWS. The search gave each runtime a
score, the geometric mean of its p99 ratios against its own defaults on the host where it did worst (lower is better). compio
finished at 0.487, monoio at 0.618, smol at 0.846, glommio at 0.867 and tokio at 0.994
(`configs/screening-next/finals.md`, `configs/comparison/decisions.md`). That last number means four rounds of tuning tokio
moved it by less than our own noise floor. Most of the big wins came from a single workload per runtime, and two of them come
from going around the runtime rather than tuning it. The numbers are from the search rounds, so they are exploratory and
overstate. The registered comparison on fresh hosts decides the ranking.

## The question

If you take a Rust async runtime and turn its knobs, how much tail latency do you actually get back, on which kind of work, and
what does it cost you? We also wanted to know whether the runtimes end up ranked the same way after tuning as they are on
their defaults.

Runtimes: tokio, smol, compio, monoio and glommio. A raw io_uring loop runs as a reference floor on echo64 only. Ahmed's own
runtime, `mini`, is described further down but has no AWS numbers yet.

Workloads (one run is 30 s of one of these):
- **spawn**: `spawn(async {}).await`, about 0.2 to 8 us per sample.
- **wake**: one thread wakes a task parked on another.
- **timer1ms**: sleep 1 ms and measure how late you come back.
- **echo64**: a 64-byte loopback TCP echo, closed loop.

## How the measurement works

- **Hosts.** Two c7i.2xlarge per run in us-east-1, Intel Xeon Platinum 8488C, 8 vCPUs, kernel 6.18.65 (Amazon Linux 2023),
  rustc 1.88.0 (`projects/article-2/knowledge/screening-next-findings-2026-12-18.md`, run `art2-rnext-1797581222-25507`).
  Each host is its own family and the two are never pooled. A result counts only when it shows on both.
- **Two passes per host.** Unpinned (a plain host) and pinned (CPUs 1-3 isolated, CPUs 0 and 4 kept for housekeeping, idle
  states off on the pinned CPUs, from `tune.txt` of run `art2-r4-1797583467-52654`, read in
  `round3-findings-2026-12-18.md`). The pinned pass always runs second, after a reboot, so the two passes are described side
  by side and never tested against each other.
- **The unit.** One run's p99. A cell is 10 runs (30 in the comparison). The ratio is the median p99 of a setting over the median
  p99 of that runtime's defaults, on the same host and pass.
- **Verdict.** BETTER needs a ratio at or below 0.90 (a 10% margin), a Holm-corrected p below 0.05 and a 95% CI whose upper end
  is under 1. WORSE is the mirror. Smaller significant moves are printed as SIGNIFICANT, BELOW MARGIN and do not count. Holm
  runs per pass label and per host (Holm 1979, https://www.jstor.org/stable/4615733).
- **A/A twins.** Each runtime's defaults run twice under two names, so we can see how far "no change" moves. In run
  `art2-rnext-1797625502-51243`, 0 of 40 A/A cells came out BETTER or WORSE (27 NO PRACTICAL DIFFERENCE, 13 INCONCLUSIVE), and
  the largest A/A move on wake was 16.4% (monoio, host 1) (`docs/research-log.md`, entry "glommio round 3", correction). In run
  `art2-rnext-1797649657-38177` tokio's twin landed between 0.983 and 1.023 in every cell
  (`projects/article-2/knowledge/a9-rounds-run-2026-12-19.md`).
- **Score.** Per host and pass, the geometric mean of the four workload ratios. The score is the worst of the four host-pass
  values, rounded to three digits. A setup that is WORSE than the defaults on both hosts in any cell cannot be picked
  (`docs/feedback-rounds.md`).
- **Registered before running.** Each round's trial list and decisions file is written by a script from the previous round's
  report and committed, with sha256 of its inputs, before the run is launched (`configs/round3/decisions.md` to
  `configs/round5/decisions.md`). The search rounds pick what to try next. Only the comparison (new hosts, 30 runs per cell) may
  be quoted as a result (`docs/feedback-rounds.md`, "What the article may claim").

Why the worse host and not the average: a tuning that helps on one machine and does nothing on the next one is not something
you can ship. Two hosts is still a small sample of "the next machine", and that is a limit (see the end).

## The tuning story, runtime by runtime

All ratios here are p99, host 0 / host 1, and come from search rounds. They were picked for looking good, so they overstate.

### compio: one counter, and a 16x number that is really a percentile crossing a line

- **Screening** (run `art2-r1-1797225983-64029`, `configs/round3/decisions.md`): `event_interval 256` took spawn to
  0.062 / 0.062. `event_interval 1` went the other way, spawn 2.615 / 2.650 and echo64 3.021 / 2.968 WORSE, and 8 was WORSE on
  spawn (1.166 / 1.150).
- **Round 2** (run `art2-r3-1797570437-75586`, `round2-findings-2026-12-18.md`): spawn 0.060 / 0.062 unpinned and 0.059 / 0.059
  pinned. On host 0 the defaults sat at p50 0.2, p99 4.4, p99.9 4.6 us. With 256 they sat at p50 0.2, **p99 0.3, p99.9 4.5 us**.
  The slow mode is still there. It just moved below the 1% line.
- **Where the step is** (run `art2-rnext-1797581222-25507`, screening, not registered): p99 stays at 3.9-4.3 us at 128 and drops to
  0.2-0.3 us from 256 up. Round 4 placed it more finely: 153 was still slow (spawn 0.986 / 0.965), 362 was fast (0.062 / 0.061)
  (run `art2-r5-1797598265-87278`, `round4-findings-and-final-plan-2026-12-18.md`).
- **Final:** `event_interval 256, pin_core 3`, score **0.487**, against 0.493 for 362 (same run). The same setup scored 0.492 in the
  round before, so 256 and 362 are a tie in all but name.
- **Why.** compio-runtime 0.6.3 polls the driver with a zero timeout every `event_interval` task polls, which is an
  `io_uring_enter` call (https://docs.rs/crate/compio-runtime/0.6.3/source/src/runtime/mod.rs). With about two task polls per
  spawn sample, the default interval puts that syscall in more than 1% of samples, and 256 puts it in fewer. So the p99 ratio of
  0.06 measures a threshold crossing. Per spawn, the mean saving is about 0.1-0.2 us (screening-next findings, section 2).
- **Cost.** Nothing measurable on echo64 or wake at 256 in round 2 (0.98 to 1.02). Polling the ring less often should delay I/O
  completions when the queue is busy. Our workloads do not load the queue enough to show that, and we did not measure it.

### monoio: the win is a different timer

- **Screening:** `timer timerfd` took timer1ms to 0.186 / 0.192 (`configs/round3/decisions.md`).
- **Round 2** (run `art2-r3-1797570437-75586`): timer1ms 0.135 / 0.131 unpinned and **0.006 / 0.007 pinned**. Pinned, p99 went from
  1,008.6 to 5.6 us. spawn, wake and echo64 did not move.
- **Final:** `timerfd + pin_core 3 + coop_taskrun` (`monoio-timerfd-pin3-coop`), score **0.618**, run `art2-rnext-1797649657-38177`
  (`configs/screening-next/finals.md`). In that run timer1ms was 0.119 / 0.157. The base p99 was 1,143 / 1,195 us, against 129 to
  188 us with timerfd, unpinned. Wake was 0.858 on host 0 but INCONCLUSIVE, so the extra settings are not shown to add anything.
- **Why.** monoio's default time driver rounds sleeps up to whole milliseconds (`time/driver/mod.rs:108-125` at the locked
  version, read in `round1-explanations-2026-12-18.md`; repo https://github.com/bytedance/monoio, line link not re-checked for
  this draft). The `timerfd` setting arms a one-shot timerfd and reads it through the ring
  (https://man7.org/linux/man-pages/man2/timerfd_create.2.html), so it steps around the 1 ms tick. That makes it an API swap,
  not a tuned monoio, and we report it that way.
- **The floor underneath.** Unpinned, timerfd gets to about 157 us, about where compio (154 us) and smol (157 us) also end up
  (round 2 findings, item 2). That floor belongs to the host. In the screening run, turning idle states off alone took compio's
  unpinned timer1ms p99 from 233.9 to 7.6 us (host 0). That is a bigger move than any runtime setting made on a timer. Why
  deep idle costs that much (C-state exit, halt-polling or timer slack) was not traced
  (https://docs.kernel.org/admin-guide/pm/cpuidle.html, https://man7.org/linux/man-pages/man2/pr_set_timerslack.2const.html).
- **What hurt:** SQPOLL. echo64 2.181 / 2.140 unpinned and 1.831 / 1.927 pinned, about 4.7 to 10.3 us (round 1, run
  `art2-r2-1797226410-60311`, `round1-findings-2026-12-16.md`). Our guess is that with idle 0 the SQ polling thread takes a core
  away from a closed-loop echo on an 8-vCPU host (https://man7.org/linux/man-pages/man2/io_uring_setup.2.html). We did not test
  that guess, and we did not try SQPOLL with a dedicated CPU, which is the fair way to run it.

### smol: pin the thread and wake gets a third faster

- **Screening:** `ARL_SMOL_PIN_CORE=3` cut wake to 0.681 / 0.659 (`configs/round3/decisions.md`). Setting an explicit thread count
  (2 to 16) was WORSE on echo64 every time, 1.54 to 1.76.
- **Round 2:** wake 0.664 / 0.621 unpinned and 0.654 / 0.691 pinned, plus spawn 0.806 / 0.794 pinned. Pinned, wake p99 went from
  4.2 to 2.7 us on host 0.
- **Final:** `smol-pin3-nodelayoff`, score **0.846**, run `art2-rnext-1797649657-38177`. Wake 0.662 / 0.598 BETTER, spawn 0.823
  INCONCLUSIVE / 0.813 BETTER. Pin 3 alone was 0.665 / 0.590 on wake in the same run. The `nodelay off` half of the name is not
  shown to do anything here: the rule picked it from four pin-3 variants whose wake ratios overlap.
- **Why.** The pin setting fixes only the `block_on` thread to CPU 3, after smol's own threads start (`src/main.rs:277-285`;
  https://man7.org/linux/man-pages/man2/sched_setaffinity.2.html). Our best guess is that the woken thread stops migrating, so the
  wake lands on a warm CPU that does not change. That is a hypothesis: we did not record which CPUs take interrupts or count
  migrations.

### glommio: a knob that did nothing for a round because it was silently switched off

- **Round 1's spin trials never spun.** In glommio 0.9.0 the executor drops `spin_before_park` when it has no CPU binding
  (`src/executor/mod.rs:1155-1158`, https://docs.rs/crate/glommio/0.9.0/source/src/executor/mod.rs). Our adapter used
  `Placement::Unbound` unless `pin_core` was set, so round 1's spin results were base against base. The docs for
  `spin_before_park` and `Placement` do not mention this
  (https://docs.rs/glommio/0.9.0/glommio/struct.LocalExecutorBuilder.html) (`docs/research-log.md`, glommio round 2 entry).
- **Pinned plus spin** (run `art2-rnext-1797625502-51243`, research log): `pin3-spin10` wake 0.532 / 0.546, p99 7.6 to 4.1 us
  and 7.8 to 4.3 us. Spin without pin and pin without spin were NO PRACTICAL DIFFERENCE everywhere.
- **The spin length does not matter** (run `art2-rnext-1797639637-9013`, research log): 5, 10 and 32 us all give wake 0.52 to 0.54,
  within 0.004 of each other, and all three score 0.861. So the gain comes from skipping the park at all, not from how long the
  spin lasts. We infer that from p99 alone: the gap between going idle and the notify was not recorded.
- **Final:** `glommio-pin3-spin7`, score **0.867**, run `art2-rnext-1797644667-51565` (`configs/screening-next/finals.md`). spin10
  and spin18 scored 0.869 (`projects/article-2/progress.md`, PR 122 line), so this is another tie in all but name.
- **Why.** The park path goes to sleep in the ring and pays a `membarrier` and an eventfd wake to come back
  (https://docs.rs/crate/glommio/0.9.0/source/src/sys/uring.rs, https://man7.org/linux/man-pages/man2/membarrier.2.html).
  Spinning first is the Seastar design glommio comes from: "Seastar ensures that sleeping is rare by polling for work for a short
  while before sleeping" (https://www.scylladb.com/2018/02/15/memory-barriers-seastar-linux/).
- **Cost.** A spinning core burns CPU while it waits. We did not record CPU time, so the cost of the win is unknown.
- **What hurt:** a short preempt timer. `preempt1ms` echo64 1.802 / 1.804 and wake 1.979 / 2.000 (screening run). 100 us and 1 ms
  cost the same at p99 (1.84 / 1.82 against 1.83 / 1.82, run `art2-rnext-1797581222-25507`). So the cost is not per timer expiry,
  and we have not explained it.

### tokio: the biggest effect was thrown out, and the defaults won

- **current_thread** looked like the jackpot in screening: spawn 0.058 / 0.057, echo64 0.134 / 0.132 (`configs/round3/decisions.md`).
  In round 2 it scored 0.409, the best of any runtime, but pinned wake was **WORSE on both hosts, 1.161 / 1.118** (about 2.9 to 3.4 us
  on host 0). The rule excludes a setup that is WORSE on both hosts, so tokio kept its defaults
  (`configs/round4/decisions.md`, round 2 findings section 5).
- **Most of that "17x" was our harness.** We drive tokio through `block_on`, and in multi-thread tokio a spawn from a thread that
  holds no worker goes to the inject queue and unparks a worker
  (https://docs.rs/crate/tokio/1.54.1/source/src/runtime/scheduler/multi_thread/worker.rs). Moving the measuring loop onto a
  worker took multi-thread spawn p99 from 8.5 to 2.0-2.1 us and echo64 from 31-33 to 5.1-5.2 us (screening run
  `art2-rnext-1797581222-25507`, not registered). That closes about 80% of the spawn gap and 97% of the echo64 gap to
  current_thread. What is left is a 4x spawn p99 gap (2.0 against 0.5 us) with no gap at p50. Wake was worse on the worker
  (6.1 / 5.5 against 3.4 / 3.6 us), and we have not explained why.
- **Final:** `tokio-workers1`, score **0.994**, run `art2-rnext-1797649657-38177`. Its one non-null cell is spawn on host 1, 0.906,
  SIGNIFICANT, BELOW MARGIN. The same cell on host 0 was 0.962 INCONCLUSIVE. Every other cell is NO PRACTICAL DIFFERENCE or
  INCONCLUSIVE, and the A/A twin in the same run moved between 0.983 and 1.023. So the plain reading is that nothing we tried
  moved tokio past its own noise. 0.994 is the number the rule produced, not a win.
- **timer1ms** can't show a knob effect for tokio, because its p99 sits on the 1 ms wheel (about 1,114 us pinned, round 1
  findings; https://github.com/tokio-rs/tokio/issues/4474).

### Raw io_uring

The raw io_uring loop gets no feedback rounds and stays at its defaults as an untuned reference on echo64.
`configs/screening-next/finals.md` records this as A7, Ahmed, 2026-12-18. `configs/comparison/decisions.md` still says "decision
of the root manager, raised to Ahmed and not yet confirmed by him". Those two files disagree, and the draft does not settle which
is right.

## Search finals (exploratory)

| runtime | final setup | score | run | where the score comes from |
|---|---|---|---|---|
| compio | event_interval 256, pin_core 3 | 0.487 | `art2-r5-1797598265-87278` | spawn (one cell, a percentile crossing) |
| monoio | timerfd, pin_core 3, coop_taskrun | 0.618 | `art2-rnext-1797649657-38177` | timer1ms (an API swap) |
| smol | pin_core 3, nodelay off | 0.846 | `art2-rnext-1797649657-38177` | wake, some spawn |
| glommio | pin_core 3, spin 7 us | 0.867 | `art2-rnext-1797644667-51565` | wake (CPU cost not measured) |
| tokio | 1 worker | 0.994 | `art2-rnext-1797649657-38177` | nothing past the noise floor |
| raw io_uring | defaults | n/a | n/a | reference floor |

Sources: `configs/screening-next/finals.md`, `configs/comparison/decisions.md`. A score is one number made from four workloads,
and in every row one workload carries most of it. Read each workload on its own.

## The comparison

<!-- CMP: the registered comparison (new hosts, 30 runs per cell, every runtime's -base and -final, both passes, four workloads,
raw io_uring on echo64). Fill: (1) p50 / p75 / p99 tables per workload, base and final, per host, from
projects/article-2/knowledge/results-table-2026-12-19.md (did not exist when this draft was written); (2) verdict per runtime
and workload, final against base; (3) the ranking of finals per workload, single-threaded and multi-threaded runtimes never
ranked against each other; (4) the headline sentence at the top; (5) run id, cost (registration forecast $8.6-8.8 for both
hosts, a forecast, not billed) and teardown. Run live, expected done about 19:50Z. -->

## Bigger factors than any knob

<!-- A10: the big-factor timer rounds (idle states, spinner, timer slack, driven tokio) are registered but not run. Fill from
their scored report. -->

Exploratory only, and not part of any registered round. One diagnostic run (`art2-r2-1797660779-96856`, about $0.03, one run per
cell, `projects/article-2/progress.md` 2026-12-19 W2 line, raw data not in the repo) kept one core busy with a spinner thread
(`spinner_us=1000`). timer1ms p99 went from 194.7 to 1.5 us for smol, 197.9 to 4.9 for glommio, 191.5 to 5.3 for
monoio-timerfd and 185.9 to 7.4 for compio. tokio timer1ms stayed at about 1 ms (the wheel). smol wake got worse with the spinner
(4.5 to about 35 us). This is one run, it costs a whole busy core, and it is the reason the A10 rounds exist.

## The code-layout finding: 3% from moving code you did not touch

While benchmarking a change to `mini` (PR 123), plain `mini` came out about 3% slower on spawn (p50 ratio 1.030 to 1.035, at
idle, expected, peak and burst load). Its source file `src/mini.rs` was byte-identical to main. The A/A twin in the same bench sat
between 0.994 and 1.001, and our band for "no change" is plus or minus 2%. wake, echo64 and timer1ms stayed within noise. Run
`art2-r2-1797656648-3452`, about $0.86 (`projects/article-2/progress.md`, PR 123 lines).

The best explanation is code layout. The release build uses fat LTO and one codegen unit, so adding a module elsewhere in the
crate changes where `mini`'s hot loop ends up in the binary and how it lines up. Mytkowicz, Diwan, Hauswirth and Sweeney showed
in 2009 that changes this innocent (link order, the size of the environment) move measured performance by more than many
published speed-ups ("Producing Wrong Data Without Doing Anything Obviously Wrong!", ASPLOS 2009,
https://doi.org/10.1145/1508244.1508275). The root manager concluded this on Ahmed's behalf, and the fix puts `mini-knob` behind
a cargo feature so the default binary compiles main's code exactly. We have not shown it with a profile: no `perf` annotate ran.

Why it matters for the rest of the article: any spawn difference under about 3% between two builds can be layout, not design.
The runtime comparisons above use one binary for all settings, so they are not exposed to this in the same way. The `mini`
rounds will compare `mini-knob` against `mini-knob {}` inside one feature build for the same reason.

An earlier `mini` regression of +4.3 to 5.6% spawn p50 (bench `art2-r2-1797628431-95082`, `mini-spawn-regression-2026-12-18.md`)
was put down to extra per-loop code. Its fix was never measured, and in hindsight part of it may have been layout too.

## Ahmed's runtime: `mini`

<!-- MINI: the design section was not written in this pass (context limit). Source to write it from: docs/mini-runtime.md
(design steps, MINI_STEP=n, LOCAL findings) and src/mini.rs. -->

Status: `mini` has **no AWS numbers yet**. What exists is a local findings table (`docs/mini-runtime.md`, marked LOCAL), the two
same-host benches above, and a knob version (`mini-knob`) that is being moved behind a cargo feature. Its rounds are meant to run
"by the same rules" as the other runtimes (`docs/feedback-rounds.md`). From the bench work we know the shape of a spawn sample in
`mini`: about 3 task polls, 2 batches and 2 zero-timeout `epoll_wait` calls, with no I/O, no timer and no parking
(`mini-spawn-regression-2026-12-18.md`). That is why spawn is the workload where loop code shows first.

## Decisions and who made them

From `docs/research-log.md`, the decisions files and the project progress log:
- Ahmed, 2026-12-18 (A7, per `configs/screening-next/finals.md`): raw io_uring stays the untuned floor. The comparison decisions
  file still says it is unconfirmed (see above).
- Rounds 3 to 5 and the glommio rounds (A6) followed the written rule. The research log records "Decisions. None new." for the
  glommio rounds. The tie-break that put glommio's spin10 first in round 3 was name order, not a measured win.
- Root manager, on Ahmed's behalf, 2026-12-19: the 3% `mini` spawn gap is code layout, and `mini-knob` goes behind a feature.
  It still has to be raised with Ahmed.
- tokio current_thread was excluded by the WORSE rule as written. Round 2 findings raised to Ahmed whether the article should
  report it as a described alternative. This draft does that and does not rank it.

<!-- DECISIONS: check the rest of Ahmed's approvals (A2-A10) against docs/research-log.md and the registration amendments; only
the two log entries above were read for this draft. -->

## Limits

- **The search numbers overstate.** Every ratio in the tuning section was picked because it looked good in an earlier round. Only
  the comparison counts as a result.
- **Two hosts, one instance type, one region.** The worse host of two is still only two machines. c7i only, us-east-1 only.
- **Synthetic workloads.** spawn, wake, timer1ms and a 64-byte loopback echo. No real network, no mixed load, no throughput curve.
- **p99 of a run as the unit.** We say nothing about p99.9 or worse for timer1ms: a 30 s run has fewer than 100,000 samples.
- **Not measured:** CPU time (so the cost of spinning and pinning), I/O completion delay with `event_interval 256` under load,
  interrupt placement, migrations, the idle-state exit latencies of the host.
- **Harness effects.** tokio's numbers depend on driving it through `block_on`, as shown above.
- **Layout.** Differences under about 3% between two different builds may be layout and not design.
- **Not explained:** glommio's flat preempt cost, tokio's worse wake on a worker, the leftover 4x tokio spawn tail, and smol's pin
  mechanism.
- **Cost of the search.** The A9 run cost about $2.31 (worked out, not billed). The cost of all rounds together has not been added up
  for this draft.

## Reproduce it

`cargo build --release --locked`, then the round scripts named in each decisions file. Each round's trials and decisions are in
`configs/<round>/`, with the sha256 of their inputs.

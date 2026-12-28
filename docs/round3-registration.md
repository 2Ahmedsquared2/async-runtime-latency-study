# Round 3, round 4 and the comparison between runtimes: registration

Written 2026-12-14 at about 05:38Z and first pushed at 05:38Z (the commit times in git are the record). Round 1 of the second
run was launched at about 05:26Z and round 2 was being launched while this was written, both from
commit `18e55e4` and both are still measuring. No result file, index row or report of either round has been opened by the author of
this page, and none existed in full when it was written. What was known: the pilot read of the first round-2 run (base trials
only, in `docs/round2-second-run.md`), and that two hosts of the same type can differ by up to 30% on the same program.

`docs/round2-preregistration.md` and `docs/round2-second-run.md` stay as they are. This page adds what they do not have: what
round 3 measures, when round 4 is run, and how the runtimes are compared at the end. Nothing here may change after the first
report of rounds 1 or 2 is read. A change after that is written down as a deviation, with its time and reason, and the result it
touches is then titled exploratory.

## What is the same in every round here
- Test, effect, interval, margin and verdict words: those of `docs/round2-preregistration.md`. One process run's p99 is the unit;
  the effect is the ratio of median p99; a two-sided permutation test on mean log p99; Holm within one label of one host at 0.05;
  a seeded bootstrap interval; BETTER needs a ratio of 0.90 or less, WORSE 1.10 or more. Seed 20261211.
- A **cell** is one workload in one pass, so a report has eight per contrast and host (two for the raw io_uring pair). BETTER and
  WORSE are the words the report prints, nothing else. "On both hosts" means in the same cell on host-0 and on host-1. A cell
  that is NOT RUN, INSUFFICIENT DATA or INSUFFICIENT POWER on a host is neither BETTER nor WORSE there.
- "Runtime" in the rules below means the third column of the trials files, so the raw io_uring pair goes through rounds 3 and 4
  like a runtime. Only the comparison treats it differently.
- The run order has seed 1 on both hosts in rounds 3 and 4, and seed 1 plus the host's number in the comparison.
- Two hosts, c7i.2xlarge, each with the full set of trials. Hosts are never pooled, and one host is never tested against the other.
- Both passes on each host: `aws-unpinned`, a reboot, then `aws-pinned`. The pinned pass always runs second, so pinned against
  unpinned is described, never tested.
- Workloads `spawn wake timer1ms echo64`. Measured time 10 s, timer1ms 30 s, warm-up 1 s. The raw io_uring pair (`uring-fixed`)
  runs echo64 only. p99.9 of timer1ms is printed as n/a (about 2,900 samples per run).
- No run is left out because of its result. A failed run (a `FAILED` line in `status.txt`) is counted and reported, and its cell
  is tested with the runs it has; a cell with fewer than 5 runs on one side is not tested and is printed as INSUFFICIENT DATA, as the frozen script does.
- **Which run counts:** the first run of a round that finished on both hosts. A run that did not is launched again, once, whole and
  on two new hosts, and nobody opens a p99, an index row or a report of it before that; states, failure lines and logs may be read.
  The new run replaces it, and the article names both. No choice is left in this: when the new run does not finish on both hosts
  either, or a result of the first one was opened, the round counts as failed for every runtime (validity condition 1) and no trials
  file is made from it. Amendment A7 (below) replaced what used to follow here: a failed round is refused and rerun until it
  completes, and the comparison never falls back to defaults.
- Because every round has two hosts, `scripts/round2_verdict.py` titles each report "2 hosts, exploratory". The article uses the
  same words. "Both hosts agree" is the strongest thing any of these rounds can say.
- Absolute latencies are not compared between rounds or between hosts. Only ratios within one host, one pass and one round.

## Round 3: the settings together, then each left out once
**Which settings:** the rule "Which settings go on to round 3" in `docs/round2-second-run.md`, applied by
`scripts/round3_trials.py` to the reports of rounds 1 and 2. The script's list of every knob and its fate is committed with the
trials file before round 3 is launched. Nobody edits the trials file by hand, and nobody drops a setting by hand. Before the launch
the script is run again on the same reports, and every line but the "Made by" line has to be the same.

**The reports it takes:** complete ones only. Round 1: both hosts, the unpinned pass. Round 2: both hosts, both passes. Each with
the four workloads and every trial of its trials file. From any other report the script makes nothing, and without both reports
there is no round 3.

**Several values of one setting:** one goes on, by the rule in `docs/round2-second-run.md`, whose words mean this: each value has
its number of cells that are BETTER on both hosts, and its worst ratio, the highest p99 ratio to its base over those cells and
both hosts, as printed in the report (three digits). The most cells wins; on a tie, the lowest worst ratio; on an exact tie, the
trial name that comes first in the alphabet (byte order).

**Two settings that go on but cannot be combined:** the same three steps decide which one stays: the most cells that are BETTER on
both hosts, then the lowest worst ratio, then the name that comes first in the alphabet. In full, for one runtime: the one value
per setting is chosen first; what is left is put in the order of those three steps; from the top down, a setting stays when it can
be combined with every setting that already stays, and is dropped when it cannot. A setting that was dropped drops no other. A
value that lost to another value of its setting does not come back when the winner is dropped.
Two settings cannot be combined when they need different values of one option or different builds, or when the pair is in
`configs/round3/incompatible`. Each dropped setting is named in the trials file, in the decisions list and in the article, with
the one it lost to and the reason they cannot be combined.

**The table of pairs:** if the Linux combination check (`scripts/round3_combo_check.sh`) shows a pair that cannot run and that the
table does not have, the table gets that pair, in a commit that names the check, and the rule above decides. No other reason adds a
pair, no pair is taken out, and the table does not change after round 3 is launched.

**Two readings of the rule, fixed here at 05:46Z on 2026-12-14, still before any result of rounds 1 and 2 was read.**
They came up while the script was written, from the trials files alone.
- The same change under two trial names (round 1 `monoio-coop` and round 2 `monoio-coop-taskrun`; `monoio-defer` and
  `monoio-defer-taskrun`; any other pair whose settings against the base are identical) is one knob measured in both rounds. It is
  judged on round 2, as the rule says for a knob with the same name in both. "Measured in both rounds" means an active line in both
  trials files, under one name or two. If every run of it failed in round 2, it is "not run" there and stays at its default,
  whatever round 1 shows.
- When several values of one setting pass and they come from different rounds, round 2 has two passes and round 1 one. "Most
  cells" then counts cells of the unpinned pass only, which both rounds have. The tie rule uses the same cells. The same holds for
  settings that cannot be combined: when the settings of one runtime that are linked by such pairs were judged on different
  rounds, all of them are put in order on the unpinned pass only. A setting with no such cell comes after every one that has one.

**Trials, per runtime that has at least one setting going on:**
- `<runtime>-base`: the defaults, measured again on these hosts.
- `<runtime>-all`: every setting that goes on, together.
- `<runtime>-all-no-<setting>`: the combination with that one setting left out. Only when two or more settings go on.

A runtime with no setting going on has no round 3 and keeps its defaults. If no runtime has one, there is no round 3 and no
round 4, and the comparison is between defaults only.

**What is compared with what** (each on the same host, pass and workload):
1. `all` against `base`. Question: is the combination at least 10% better than the defaults?
2. Each `all-no-X` against `all`. Question: what does X add inside the combination? WORSE means X helps there (leaving it out
   costs 10% or more). BETTER means X hurts inside the combination.

Holm's family is every such contrast times every workload, within one label of one host.

**Runs:** 10 per cell, as in rounds 1 and 2. `docs/article2-multiround-plan.md` had 30 as a placeholder. 10 keeps one rule and
one power for every tuning round. With 10 against 10 the test is exact and its smallest p is about 0.00001, so Holm does not
make a verdict impossible at the family sizes expected here (under 200 tests per label and host).

**What round 3 decides** (a rule for what is measured next, like the round-3 rule itself; not a result):
- A setting X is **dropped** from a runtime's final configuration when `all-no-X` is BETTER than `all` on both hosts in at least
  one cell (same workload, same pass) and WORSE than `all` on both hosts in none. Each setting is judged by its own contrast
  alone, and all that meet this are dropped together. WORSE on one host only does not keep a setting in; the article prints it.
- A setting whose removal is BETTER in one cell on both hosts and WORSE in another on both hosts is a trade-off: it stays in,
  and the article prints both cells.
- Everything else stays in: also a setting that shows no effect inside the combination. Round 3 cannot show that it does nothing,
  only that we could not see what it does.
- The final configuration of a runtime is `all` minus the dropped settings, also when `all` is BETTER than `base` in no cell. If no
  setting stays, it is the defaults. If `all` is WORSE than `base` on both hosts in any cell and no setting is dropped by the rule
  above, that runtime's final configuration is its defaults, and the article says that the settings did not combine.

**What round 3 may claim:** "On both machines we measured, the combination changed p99 by this much against the defaults", per
cell, with both ratios and both intervals; and for a setting, what leaving it out did. **What it may not claim:** that the
combination is the best one (only one combination and its leave-one-outs are measured, not every subset); that a setting has no
effect; anything about another machine type; anything from a cell where the hosts disagree, beyond printing both rows.
A setting was chosen because it looked good in rounds 1 or 2, so those rounds overstate it. Round 3 is measured on new hosts
with new runs, so its `all` against `base` numbers do not carry that bias, and the article quotes the size of an effect from
round 3 or later, never from the round that picked it.

## Round 4: only if rounds 2 and 3 are valid, and only if something was dropped
Round 4 measures a final configuration that came out of dropping a setting. It is decided for each runtime by itself.

**Round 4 is run for a runtime when** round 3 dropped at least one of its settings and at least one stays. Then
`<runtime>-final` equals no round-3 trial unless exactly one setting was dropped (then it is that `all-no-X`, and round 4 still
runs, because that trial was picked for looking good and needs new runs). Trials: `<runtime>-base`, `<runtime>-final`, and
`<runtime>-all` again. Contrasts: `final` against `base`, and `final` against `all`. 10 runs, two hosts, both passes.
A runtime with nothing dropped has no round 4: its final configuration is `all`, already measured in round 3. A runtime with every
setting dropped has none either: its final configuration is its defaults.
After round 4 the final configuration is `final`, with one exception: when `final` is WORSE than `base` on both hosts in any cell,
it is the defaults. A runtime that fails condition 1 below in round 4 is not put at its defaults: under A7 the round is refused and
rerun until it completes. `final` against `all` is printed and changes nothing.

**Rounds 2 and 3 are valid for a runtime when all of these hold; otherwise (amendment A7 replaced "that runtime's work stops at round 3
and the comparison uses its defaults") the round is refused and rerun until it completes**, and the article says which condition failed
and names every run:
1. No errors, in round 2 and in round 3: `collect` took both hosts as complete (a host that did not finish both passes fails this
   for every runtime); on each host, the index rows of that runtime plus its `FAILED` lines are the planned number (trials times
   workloads times 10 runs times 2 passes); and no trial of that runtime, whether its setting went on or not, has more than one
   failed run in any cell of any host.
2. Stable variance: for that runtime's `base` trial, the spread of p99 between runs (the interquartile range of the natural log of
   p99, third minus first quartile, as Python's `statistics.quantiles(x, n=4, method="inclusive")` gives them, not rounded) in
   round 3 is at most twice that of the same trial, pass, workload and host index in round 2. This has to hold on each host and in
   each pass, in at least three of the four workloads (for the raw io_uring pair: in echo64). A cell with fewer than 5 runs in
   either round does not hold. Hosts are new in each round, so this is a coarse check for a broken host, not a test.
3. No regressions, in round 3: `all` is not WORSE than `base` on both hosts in any cell. This is asked only when round 3 dropped
   nothing. When it dropped a setting, round 4 judges `final` against `base` in its place, as said above.

## The comparison between runtimes
**Configurations:** for each of tokio, smol, monoio, compio and glommio: its defaults (`<runtime>-base`) and its final
configuration (`<runtime>-final`, left out when it is the defaults). The raw io_uring pair is not a runtime: it is printed for
echo64 as a reference line and is in no test. It has the same one or two trials (`uring-base`, `uring-final`), and the line is the
median p99 of each, per host and pass. Our own runtime is not in this comparison; it is measured later by the same rules.
The comparison changes no configuration: a `final` that is WORSE than its `base` here is printed and stays.

**Runs and hosts:** 30 runs per cell, two hosts, both passes, the four workloads, the times above. Each host has its own run
order (seed plus the host's number). At 30 against 30 the permutation test is no longer exact; it uses 20,000 seeded draws,
whose smallest p is about 0.00005.

**Price, corrected:** `docs/round2-second-run.md` forecast 6.1 h per host and $4.4, for 5 configurations. There can be 10, two per
runtime. One configuration is 60 runs of each workload per host: 64 s of warm-up and measuring plus four steps of 1.78 s, so 1.19 h.
Ten are 11.9 h, and the raw pair adds 0.2 h per trial. That makes 12.1 to 12.3 h per host and **$8.6 to $8.8 for both hosts** at
$0.357 per hour, plus a few minutes of setup. It fits the launcher's limit of 18.9 h per host at $15. This is a forecast, not a rule.

**What is compared with what** (same host, same pass, same workload):
1. Every pair of runtimes at their final configurations. 2. Every pair at their defaults. 3. Each runtime's final configuration
against its own defaults. Holm's family is all of these times the workloads, within one label of one host.
In a pair of runtimes, A (the one above the line) is the runtime whose name comes first in the alphabet: compio, glommio, monoio,
smol, tokio. In 3, A is the final configuration. A pair of two trials that is in both 1 and 2, because both runtimes ended at their
defaults, is tested and counted once. A runtime whose final configuration is its defaults has no contrast in 3.

**A fair comparison means all of this:**
- One commit, one lock file, one compiler, the same build profile and allocator for every runtime, unless the allocator is itself
  a setting in that runtime's final configuration, which is then said in the table.
- Every runtime is measured on the same two hosts, in the same pass, in one randomised order that mixes the runtimes, so no
  runtime has the machine at a better hour.
- Every runtime got nearly the same tuning effort: 14 candidate settings in round 1 for tokio and compio, 15 for smol, monoio and
  glommio; round 2 ran again or added 1 for tokio, smol and compio, 4 for monoio and none for glommio; the same rule to go on.
  The article prints these numbers. Tuned is compared with tuned and default with default. A tuned runtime is never ranked against another one's
  defaults.
- The same workload code, load and measured time, and the same pinning rule in the pinned pass.
- Runtimes that run the measured task on one thread (monoio, compio, glommio, tokio `current_thread`) and those that hand it
  between threads (multi-threaded tokio, smol) are printed in two groups. Pairs inside a group are ranked. A pair across the
  groups is printed with its ratio and the note that the two differ in design, not only in speed; it is not ranked. The group of a
  tokio trial follows its own `flavor`, so tokio's defaults and its final configuration can be in different groups; smol is in the
  second group with any number of threads.
- All latencies are closed-loop service times: the next request waits for the last answer. The article uses those words and
  does not call them response times under load.

**What the comparison may claim:** "A's p99 was at least 10% lower than B's on this workload, on both machines we measured, in
this pass", for a ranked pair that is BETTER on both hosts, and "A's p99 was at least 10% higher than B's", in the same words, for
one that is WORSE on both. A comes before B in the order in the first case and after it in the second. **What it may not claim:** a
single winner over all workloads, unless one runtime of a group comes before every other one of that group in every workload and
both passes, and then the claim names the group; a winner across the groups; an order between two runtimes whose pair is not
BETTER or WORSE on both hosts; anything where the hosts disagree, beyond both rows; anything about other machine types, real
networks (every echo is over loopback) or open-loop load.

## Four points made exact at 05:55Z on 2026-12-14, still before any result of rounds 1 and 2 was read
They came up while the scripts were written. None was changed by a result.
1. Validity condition 3, when round 3 dropped a setting: round 3 has no contrast of the final configuration against `base`, so
   round 3 cannot judge it. Round 4 does (`final` against `base`). In round 3 the condition is only: `all` is not WORSE than
   `base` on both hosts in any cell while nothing is dropped.
2. Validity conditions 1 and 2 are not in a verdict report. A person checks them from the index and status files of both
   rounds and writes every number they compare, not only the ones that fail, in the decisions list, before round 4 or the
   comparison is launched. A runtime that fails one is no longer put at its defaults (replaced by A7): the round is refused and rerun
   until it completes, with the reason in that list. The person has no choice in this: the numbers decide.
3. The comparison's trials file is made from the reports of round 3 and of round 4 (when there was one): a `final` that round 4
   shows WORSE than `base` on both hosts in any cell is replaced by the defaults.
4. A runtime whose final configuration is its defaults (no setting passed, or the points above) enters the pairs of final
   configurations with its defaults, and the table marks it "defaults: tuning found nothing". "Never ranked against another
   one's defaults" means: a runtime that has a tuned configuration is never represented by its defaults in those pairs.
   The `wake` cells of the pinned pass for a pair of tokio with glommio or compio are tested like every other cell, but the
   article does not rank those pairs there, for the reason in "The wake notifier and a pinned tokio" of
   `docs/round2-second-run.md`.

## Settled at 05:57Z on 2026-12-14, still before any result of rounds 1 and 2 was read
Three choices above were open until the project's owner confirmed them. They are confirmed as written, with no change:
1. Runs per cell: 10 in round 3 and in round 4, 30 in the comparison between runtimes.
2. Round 4 runs only for a runtime where round 3 dropped a setting. With nothing dropped there is no round 4.
3. A setting that shows no visible effect inside the combination stays in.

Also settled: the raw files of rounds 1 and 2 of the second run are published on a public branch, like the first run's, after
a check that they hold no private value (bucket name, account or instance id, address, email).

One number the launcher carries that is not a workload of these rounds: `timer100us` would be measured for 150 s, the value of
rounds 1 and 2. It is not in the workload list above, so nothing here runs it.

## Made exact at 06:49Z on 2026-12-14, before any report of rounds 1 and 2 was read
A review of this page looked for anything that could still be chosen after the data. The author of these changes opened no result,
index row or report of either round. The sentences above were changed in place; git has the old text. What changed:
- **Settings that cannot be combined:** a person chose which one to drop. Now a rule does, with the steps already used for two values
  of one setting. Nothing is dropped by hand.
- **Last step of a tie:** was open. Now the name that comes first in the alphabet. "The worse ratio" is now the highest over the
  counted cells and both hosts, as the script already had it.
- **Table of pairs:** when it may change was not said.
- **Reports:** "complete" is now spelled out, and which run of a round counts.
- **Same setting in both rounds, no run in round 2:** it stays at its default, under one name or two.
- **Round 3:** "cell", "both hosts" and untested cells are defined; several settings are dropped together; what happens when none stays.
- **Round 4:** it is decided per runtime; what its result changes. Validity condition 1 counted failed runs and also asked for every
  row, which cannot both hold: rows plus failed runs are now the planned number. Condition 2 names the quartile method, and that each
  host and each pass has to hold. Condition 3 had two readings; the one in "Four points" is now the only one.
- **Comparison:** which runtime is above the line (0.90 and 1.10 are not mirror images, so it matters); pairs that would be tested
  twice; the group of a tokio trial; the words for WORSE; no winner across the two groups, which are not ranked; what the raw
  io_uring line is; the real numbers of candidate settings in place of "about 15"; the price.
- **Launcher:** a DEVIATION line was printed and did not stop a launch.

## Made exact at 07:38Z on 2026-12-14, before any report of rounds 1 and 2 was read
One sentence still left a choice: a run that did not finish on both hosts "may" be launched again, while validity condition 1 sends
every runtime to its defaults for the same run. Now it is launched again, once; what followed when that failed too (the defaults) was
replaced by amendment A7: a failed round is refused and rerun until it completes.
Validity conditions 1 and 2 are now worked out by `scripts/round4_trials.py`, not by a person; the numbers and the rule are the same.

## Noticed after round 1, on 2026-12-17, before any result of round 2 was opened
The script's table gave compio's `event_interval` no upper edge, so a winner at the top of its tested values (256 won round 1) got no
larger neighbour: round 3 would have tried 91 only. The rule above already says "half or double, but only where this repo shows that
the runtime accepts it", and `src/adapters.rs` passes the number straight to compio's builder, the evidence tokio's `event_interval`
has. The table now says so for compio too. The rule is unchanged; the table was incomplete. With 256 as the winner, round 3 tries 91
and 512. This was seen after the round 1 data, so it is written down here with the date and the reason.

## Amendments A2 to A5: approved 2026-12-17, written after round 1, before any result of round 2 was opened
The rounds above would have searched one knob of one runtime: tokio and smol have no number in their round 2 winner, monoio has a
name, and glommio and raw io_uring have no round 2 at all. These widen the search for every runtime by the same kinds of rules.
Each rule is in `scripts/finetune_trials.py` with tests, and `check` refuses a file that holds a candidate the rule does not give.
They add trials to round 3 (`ROUND=4`) only. The candidates are tried on top of the runtime's best setup and read like any other
trial: a score against the defaults, and none can enter a final setup unless it is BETTER by the rules above. The one exception is A4,
which never enters a final setup at all.
- **A2, class change.** When the best setup changes tokio's scheduler class to `current_thread`, the numbers that apply to that class
  are swept from their defaults by the halfway rule: `event_interval` (default 61) gets 21 and 125, `global_queue_interval`
  (default 31) gets 6 and 63. The defaults are tokio's documented ones and are not re-checked for the locked version.
- **A3, transfers.** A setting that was BETTER on both hosts in one runtime is tried once on top of the best setup of every other
  runtime that accepts it. Today that is smol's pin core 3. smol also had pin core 1 BETTER on both hosts; the two values are one setting,
  and the value that won under the tie rule is the one transferred (pin core 3 over pin core 1, `configs/round3/trials`), so pin core 1
  is left out by that rule. `pin_core 3` is tried on compio and monoio now. The glommio and raw io_uring transfers wait for their round 2
  (A5, pending): neither runtime is in `configs/round3/trials`, so nothing generates a round 3 line for them yet. Round 1 found pin core 3
  had no effect for compio and monoio, as for glommio, so little is expected (tokio's pinning is its own `pinned` setting, measured in round 1).
- **A4, near-winners.** A setting that was SIGNIFICANT on both hosts in some cell, below the margin, and WORSE in no cell, is run as a
  side trial in round 3: measured and shown in the decisions, and never entering a final setup. `make-round5` leaves it out of the pick
  and of the combined setup, and `check` refuses it as a round 5 setup. Today that is monoio's `defer_taskrun`. It was chosen after
  seeing that it qualifies, which makes it the weakest of the four. Another near-winner, tokio `workers1` on one host, fails the "both
  hosts" test and stays out.
- **A5, round 2 for glommio and raw io_uring.** Neither has one. A round 2 for them is `<runtime>-base` with the A3 transfers, which
  round 1 measured alone as no effect for glommio, so little is expected. What could teach something is new settings, which need Rust
  first and are not in any trials file yet: pending wiring are io_uring `defer_taskrun`, `coop_taskrun` and `single_issuer` in
  `src/uring_fixed.rs`, and glommio `preempt_timer_us` 100 (10 us never finished in round 1).
A candidate that cannot be combined with its middle setup (`configs/round3/incompatible`) is left out, not changed.
The article prints this section and the number of extra candidates per runtime.

## Amendment A6: glommio gets feedback rounds 2 to 4, decided by Ahmed on 2026-12-18, written before any glommio round 2 number was opened
Ahmed decided on 2026-12-18 that glommio gets its feedback rounds before the final comparison. This is a deviation from what this
page and `docs/feedback-rounds.md` ("The end") registered: a runtime with no winner in round 1 stops early and keeps its defaults,
and glommio had no winner in round 1 (BETTER in no cell), so the registration stopped it at its defaults. The study reason: glommio
never had rounds 2 to 4, so the final comparison would measure the other runtimes after a search and glommio without one, which is
unfair to glommio. It replaces A5 for glommio. For raw io_uring see the last point below: A5 is not carried out for it, a decision of
the root manager that is pending Ahmed.
- **Label.** Every glommio number that comes from a search round (round 2, 3 or 4 of glommio) is titled exploratory in the article.
  The registered rule would have stopped glommio at round 1; the article says so next to the numbers.
- **Round 2 trials**, `configs/screening-next/glommio-r2.trials`, written by hand before any result: `glommio-base`, `glommio-pin3` (the
  A3 transfer, round 1 measured it as no effect), `glommio-spin10` (the best round 1 score, wake 0.950 and 0.969, NO PRACTICAL
  DIFFERENCE), `glommio-pin3-spin10` and `glommio-preempt10s` (`preempt_timer_us` 10000000: the timer cannot be switched off, so a long
  one stands for off; 1 s had no effect in round 1). Left out: `preempt_timer_us` below 100 ms (1.8x worse at 1 ms and 100 us, and it hangs
  at 100 us and 10 us), ring depth and io memory (no effect at 4x and 16x).
- **No latency-queue trial.** A `glommio-lq100ms` trial needs a `latency_queue_ms` knob in `src/adapters.rs`. It was not wired:
  the Rust could not be built or tested where this amendment was written (glommio does not build on macOS), and a knob that is not
  run through `cargo test --locked` is not added. Read in the source, a `Latency::Matters` queue sets the preempt timer to its value, so
  at 100 ms it would be the default timer; it is dropped and not replaced.
- **One pass per round, not two.** The registered rounds run an unpinned and a pinned pass on two hosts. These rounds run through
  `ROUND=next`, which has one phase, so each glommio round is one pass on two hosts (the label `aws-glommio-r2`, `TRIAL_GRACE_S=15`, 10
  runs, spawn wake timer1ms echo64). glommio pins itself through `pin_core`, so the host pass split is not reproduced. Each round is a
  separate run, and its verdicts compare each trial with `glommio-base` of the same run and host.
- **Raw io_uring, a decision of the root manager of 2026-12-18; Ahmed confirmed the defaults reference at ~22:15Z (see A7).** Raw io_uring gets no
  feedback rounds: it stops and keeps its defaults as a reference floor, so A5 is not carried out for it. The line in
  `configs/round2/decisions.md` is a record kept by hand: no script reads that file. How the finals of glommio and of raw io_uring reach
  `make-comparison` is decided in a later PR, after glommio's rounds. If Ahmed decides otherwise, the line is removed and the rounds are
  registered here.
- Rounds 3 and 4 of glommio follow `docs/feedback-rounds.md` (the best round 2 setup by its score rule, then the halfway neighbours of
  its numbers, then the combination), with trials written by hand by that rule and registered here before their run.
- **Round 3 trials**, `configs/screening-next/glommio-r3.trials`, registered 2026-12-18 after round 2's results were read and before
  round 3 was launched. The best round 2 setup by the score rule is `glommio-pin3-spin10` (score 0.868: the geometric mean of the p99
  ratios over the four workloads is 0.857 on host 0 and 0.868 on host 1, and the worse host counts; wake alone is 0.532 and 0.546).
  Four trials: `glommio-base` (the defaults, no knob set) and three with `pin_core` 3: `glommio-pin3-spin10` (run again, so it is compared with
  base in the same run), `glommio-pin3-spin5` and `glommio-pin3-spin32`. The two neighbours come from the halfway rule applied to
  `spin_before_park_us`. The values tried so far are 10, 100 and 1000, and 10 is the lowest, so the neighbour below is half of it: 5.
  The neighbour above is halfway between 10 and 100 on a log scale: 31.6, rounded up to 32. Three contrasts, each trial against
  `glommio-base`, over the four workloads, with Holm over the 12 tests on each host. One pass (`aws-glommio-r3`, `TRIAL_GRACE_S=15`,
  10 runs, spawn wake timer1ms echo64). Round 1's `glommio-spin100` and `glommio-spin1000` never spun: glommio drops the spin unless
  the executor is bound to a CPU, and round 1 pinned the process from outside with `taskset` (`docs/research-log.md`). So 100 and
  1000 count as tested by name only; they are not measured spin values.
- **Round 4 trials**, `configs/screening-next/glommio-r4.trials`, registered 2026-12-18 after round 3's results (run
  `art2-rnext-1797639637-9013`) were read and before round 4 was launched. Round 3's scores, the worse host of the geometric mean of
  the four p99 ratios: `glommio-pin3-spin10` 0.861 (0.861 on host 0, 0.849 on host 1), `glommio-pin3-spin5` 0.861 (0.861, 0.857),
  `glommio-pin3-spin32` 0.861 (0.861, 0.846), computed as `scripts/finetune_trials.py` does, from the unrounded ratios (host 0:
  0.860849, 0.860895, 0.861451; host 1: 0.848729, 0.857498, 0.846395). The three-digit ratios printed in VERDICTS.md would give 0.862
  for spin32, which is not the score the rule uses. It is a three-way tie at 0.861, and no neighbour has a better score than the
  middle setup, so by "Round 3 to 4" nothing is combined and `glommio-pin3-spin10` stays the middle (all three change two settings;
  the name order, spin10 then spin32 then spin5, puts spin10 first, a tie-break and not a win). The same step is taken again with the closer neighbours of 10: log-halfway of 5 and 10 is 7.07,
  rounded to 7; of 10 and 32 it is 17.9, rounded to 18. Four trials: `glommio-base`, `glommio-pin3-spin10` (measured a third time),
  `glommio-pin3-spin7` and `glommio-pin3-spin18`, `pin_core` 3 throughout, each against `glommio-base`, Holm over the 12 tests per
  host. One pass (`aws-glommio-r4`, `TRIAL_GRACE_S=15`, 10 runs, spawn wake timer1ms echo64). Said before the run: in round 3 the
  spin values 5, 10 and 32 had wake ratios of 0.542, 0.540, 0.543 on host 0 and 0.523, 0.524, 0.527 on host 1, a spread far inside the A/A
  floor, so round 4 is expected to separate nothing; it is run because the rule has new values left. Its best score is glommio's
  final setup for the comparison ("The end").
The article prints this amendment next to every glommio number of the search.

## Amendment A7: noise floor, a third host, ties, and no fall back to defaults in the comparison. Approved by Ahmed 2026-12-18 (~21:30Z, three hosts)
Written after the four search rounds and the screening run were read, and before any trial of the comparison exists. What was
known: an audit of the search data (`audit-noise-and-wins`, outside this repo) estimated how far two measurements of the same
setup differ, and found that two hosts give no measure of host-to-host spread. A7 adds trials and a host and only narrows what the
comparison may claim. It changes no test, margin, seed rule, run count, workload, pass or contrast above, and it loosens no claim:
every claim allowed with A7 was allowed without it.

- **A/A twins.** The comparison's trials file holds, for one runtime of each group, a second copy of its defaults named
  `<runtime>-aa`, with exactly the settings of `<runtime>-base`. The runtime is the one first in the alphabet in its group, a rule
  and not a pick: **compio** (one-thread group) and **smol** (thread-handing group). `check` refuses a trials file whose `-aa`
  line differs from its `-base` line in anything but the name, and one with a twin for any other runtime. The twins run in the same
  randomised order as every other trial, 30 runs per cell, both passes, all four workloads, on every host.
- **The A/A contrast.** `<runtime>-aa` against `<runtime>-base` (A is the twin) is scored by the unchanged verdict script in its own
  label, so its contrasts are not in the Holm family of the comparison and do not change any registered test.
- **The floor.** For each host, pass and workload, the floor of a group is `max(r, 1/r, hi, 1/lo)` of its A/A contrast, where `r`
  is the ratio of median p99 and `(lo, hi)` its 95% bootstrap interval. A pair inside a group uses that group's floor; a pair across
  groups and a final against its base use the larger of the floors that apply. The article prints the floor beside every ratio.
- **The tie rule.** A pair whose gap is within the floor (`max(r, 1/r) <= floor`) on a host is printed **tie** for that host, even
  when the verdict script says BETTER or WORSE. A pair is printed **tie** in the article when it is a tie or NO PRACTICAL
  DIFFERENCE on every host, and **not separated** when it is neither a tie everywhere nor BETTER (or WORSE) on every host. Tied and
  not-separated pairs are never put in an order by their numbers, in a table, a sentence or a chart.
- **A failed A/A.** An A/A contrast that is BETTER or WORSE on a host means the setup is not stable enough in that cell. That cell
  (host, pass, workload) ranks no pair on that host, and every claim that needs it falls; the article prints the A/A result.
- **A third host.** The comparison runs on three hosts, `host-0`, `host-1` and `host-2`, all c7i.2xlarge, launched together,
  run order seed 1 plus the host's number. Hosts are still never pooled and never tested against each other. "On both hosts"
  in the claims above becomes **"on all three hosts"**: a pair is ranked only when it is BETTER (or WORSE) and beyond the floor on
  all three. Two of three is printed as "the hosts disagree", with every row. The absolute spread of each base over the three
  hosts is printed as a description of host-to-host spread, not tested.
- **Wording the article must follow** (from the same audit; none changes a test):
  1. Every headline ratio prints p50, p99 and p99.9 (timer1ms p99.9 is n/a, as above) and both passes. Only p99 is tested; p50
     and p99.9 are described.
  2. A setting that the search kept but no comparison contrast isolates is "kept by the search", never "faster". Today that is
     `pin_core 3` on compio and monoio: contrast 3 tests the whole final against the defaults, and nothing tests the final against
     the final without pin core 3.
  3. compio `event_interval`: "256 and up", not "256 is best"; its spawn p99 ratio is printed with p50, p99.9 and the mean.
  4. monoio's timerfd timer: the samples per second (or sleep duration) of timer1ms are printed next to the delay ratio, because
     the default wheel rounds a 1 ms sleep up to about 2 ms.
  5. A tie or not-separated pair is called that. "A is faster than B" is written only for a ranked pair, in the registered words.
- **Deviation line.** The host count and the trials file differ from the launcher's defaults for `ROUND=cmp`. The launcher's
  DEVIATION line for them is copied here, on a line of its own, with the time and this reason, in the commit that is launched.
- **Price.** Forecast, not a rule: 12 configurations at about 1.19 h each plus the raw pair, about 14.5-14.7 h per host, about
  $5.2 per host at $0.357 per hour, **about $15.5-15.8 for three hosts**, inside the $20 Ahmed set for the comparison.
- **Registered numbers for `ROUND=cmp`: `HOSTS` 3 and `BUDGET_USD` 20.** These are the registered values of this round, written as
  numbers here, not a deviation from it, so the "Deviation line" point above no longer applies to them; it still applies to
  any other value that differs from what this page registers.
- **Registered budget for rounds 3, 4 and 5: `BUDGET_USD` 15; the launcher also refuses any budget above 50 in every round, and no deviation line lifts that ceiling.**
- **How the A/A contrasts are scored (a decision the root manager made on Ahmed's behalf on 2026-12-18, under his standing order).**
  The two A/A contrasts (`compio-aa` against `compio-base`, `smol-aa` against `smol-base`) are in a second trials-format file,
  `configs/comparison/aa.trials`, which holds the two bases, the two twins and the 2 contrasts. It is scored by its own run of
  `scripts/round2_verdict.py --trials`, so they are never in the main Holm family. Reason: "The A/A contrast" above forbids them in
  the Holm family, and `round2_verdict.py`, which is frozen, puts every contrast of one trials file in one family. Raised to Ahmed at
  his next chat.
- **A failed round is refused and rerun; the comparison never falls back to defaults. Ahmed's decision of 2026-12-18 (~22:00Z).**
  Every sentence above that sent a runtime or the comparison to its defaults after a failed run or a failed validity condition (the
  "Which run counts" point, validity conditions 1 and 2, and the 07:38Z paragraph) is replaced by this. A round that did not finish
  on every host, or that fails a validity condition, is refused and run again, from the start, until it completes. Ahmed's reason:
  everything must be recorded in the final round, because the study becomes an arXiv paper and a Twitter article. The article
  names every attempt. The rules that put a runtime at its defaults because a result was WORSE or nothing was BETTER are not about
  failure and stay.
- **Raw io_uring stays at untuned defaults as the reference floor (Ahmed, 2026-12-18 ~22:15Z).** This settles the pending point in
  A6. Next to it, one exploratory pass of known ring flags (SQPOLL, DEFER_TASKRUN, COOP_TASKRUN, ring size, registered buffers) runs
  alongside the comparison. It is labelled exploratory and is never ranked, never in a Holm family and never in a claim. Its trials
  file comes in a later PR.

## Amendment A9: tokio, smol and monoio get feedback rounds to round 4, decided by Ahmed on 2026-12-19, written before any A9 run
This follows A7 directly; this file has no A8.

Ahmed's decision, relayed by the root manager on 2026-12-19: "tokio, smol and monoio do not stop early: each goes to round 4,
like glommio under A6." This is a deviation from docs/feedback-rounds.md, which stopped them (tokio at its defaults, smol after
round 2, monoio after round 3) because nothing was left to try. Every number of these rounds is exploratory: a search, never a
result. Only the comparison makes a result. The article says that these rounds were added after the earlier rounds were read.

The registered rule gives these three no trial: tokio's best is its defaults, and the best setups of smol (ARL_SMOL_PIN_CORE=3) and
monoio (timer timerfd, pin_core 3) hold no amount to take neighbours of, because pin_core names a CPU. A9 registers where the
candidates come from:
- S1. Every round file holds the runtime's base and its best setup. tokio's best is the base, so its second line is tokio-aa, the
  base under another name.
- S2. Round-1 settings not yet combined with the best. Of each setting round 1 tested and the best does not hold, the value with
  the lowest round-1 score (the score of docs/feedback-rounds.md, from the aws-unpinned rows of
  results/reports/art2-r1-1797225983-64029/VERDICTS.md, compared rounded to three digits), added to the best setup, one change at a
  time. Left out: values WORSE than the defaults on both hosts in any cell; pin_core; flavor current_thread; defer_taskrun (A4);
  pairs in configs/round3/incompatible; settings not runnable on the hosts. The three with the lowest score go in; ties as in
  docs/feedback-rounds.md. The cap of three is a cost choice.
- S3. Settings named in the prior-art survey that an adapter takes and round 1 did not test. None qualifies: the tokio intervals
  were tested in round 1, and timer slack, kernel busy polling, NAPI, C-states and isolcpus are no setting of an adapter.
- S4. Round 4 of tokio and smol follows "Round 3 to 4" of docs/feedback-rounds.md unchanged, on the round-3 run. The round-4
  neighbours are exactly what `finetune_trials.neighbours` computes over the tested values of all trials files of the rounds
  (`configs/round1` through `configs/round5`, and `configs/screening-next`); a default that no trials file names does not count as
  tested. The file is written by script from the scored round-3 run.
- monoio gets one round, its round 4: S1, S2, and timer timerfd alone beside timerfd with pin_core 3.

Rounds: tokio round 3 and 4, smol round 3 and 4, monoio round 4. Each is one ROUND=next pass on 2 hosts, 10 runs, spawn wake
timer1ms echo64, TRIAL_GRACE_S=15, contrasts against the runtime's base in the same run, scored with the functions of
scripts/finetune_trials.py. Trials: configs/screening-next/tokio-r3.trials, smol-r3.trials, monoio-r4.trials (round 3), and the
round-4 files the script writes. The three round-3 passes (aws-tokio-r3, aws-smol-r3, aws-monoio-r4) are in configs/screening-next/passes
and run in one launch, back to back. A runtime's final setup is the best score of its last A9 round, or its defaults when those are
best, and it goes into the comparison under docs/feedback-rounds.md. Every S2 candidate was within the A/A floor of the defaults
in round 1; the expected outcome is the finals the registered rule already gave.

Checked when the files were built, still before any A9 run:
- The round-1 scores were recomputed with the repo's own reader and score (scripts/round3_trials.py read_report; the worst host of
  the geometric mean of the four p99 ratios, as scripts/finetune_trials.py evaluate computes it). The order of the S2 candidates is the
  same as the researcher's: tokio workers1 0.981, keepalive 0.998, gqi127 1.000; smol nodelayoff 1.001, rcvbuf16k 1.004, sndbuf16k
  1.004 (smol-threads1 also 1.004, behind them by name); monoio cq4096 1.027, coop 1.031, entries4096 1.034. tests/a9_trials_test.py repeats
  that computation.
- tokio 1.54.1 source (the locked version): thread_keep_alive defaults to 10 s (runtime/blocking/pool.rs, KEEP_ALIVE), so 100 ms is
  100 times shorter. global_queue_interval has no fixed default on the multi-thread scheduler: unset, the worker tunes it between 2 and
  127 from the task poll time (runtime/scheduler/multi_thread/stats.rs), so 127 is the tuner's top end, and 31 is the default of the
  current-thread scheduler only. worker_threads unset is std::thread::available_parallelism(), 8 on the registered c7i.2xlarge (the
  instance's published vCPU count, not read on a host). Round 1 tested global_queue_interval 1 (`configs/round1/screening.trials`,
  tokio-gqi1), so the lower side of gqi 127 is not an edge: below is halfway to that tested 1, which is 11; above is the edge,
  double, 254.
- The round-4 neighbours `finetune_trials.neighbours` computes from those tested values: tokio `global_queue_interval` 127 gives 11
  and 254; tokio `thread_keep_alive_ms` 100 gives 50 and 200; smol `ARL_SMOL_RCVBUF` 16384 and `ARL_SMOL_SNDBUF` 16384 each give
  8192 and 32768; tokio `worker_threads` 1 gives none.
- smol's RCVBUF and SNDBUF defaults are the kernel's: not read from a host, and Linux documents tcp_rmem at 131072 and tcp_wmem at
  16384 as defaults, which would make SNDBUF=16384 the default size with autotuning switched off. Not verified on the hosts; the round
  stays as registered. No trials file names another value, so the neighbours of 16384 are half and double, 8192 and 32768.

## Amendment A10: a second, tuned comparison (cmp2), decided by Ahmed on 2026-12-19, written before any cmp result was read
Written before any A10 run exists and before any result of cmp was opened. Everything under A10 is exploratory, with one exception:
cmp2, the only place where A10 makes a claim. Ahmed's direction: "push every runtime to be as fast as possible", and the aim is that
"someone needs to read this and be like, holy shit".

- **Who and when.** Decided by Ahmed on 2026-12-19: no runtime stops early; each is pushed for large factors with the levers listed
  in the plan (`projects/article-2/plan-big-factors-2026-12-19.md`, section 2, in the workspace repo, not this one). This includes compio (stopped by the rule after round 4) and raw io_uring.
- **Defaults decided on Ahmed's behalf on 2026-12-19**, to be raised with him at the next chance:
  - The $300 cap is not binding. Ahmed said "The budget is not an issue". Per-run guards stay.
  - No patching of third-party runtimes: only their own settings, flags and public interfaces are changed.
  - The network echo workload is left for its own later amendment.
  - The article waits for cmp2.
- **What stays.** cmp is unchanged: its trials, finals, hosts, tests and claims. `uring-base` stays the untuned reference in cmp (A7).
  A4 and A7's "never ranked, never in a claim" stay for cmp and are lifted only inside cmp2, where a tuned raw ring and monoio
  defer_taskrun may be finals.
- **The lever list is closed**: the table of section 2 of the plan, by id. A lever not on it needs a new amendment before it runs.
- **Rounds per runtime** (`ROUND=next`, 2 hosts, 10 runs, every file holds the base, the runtime's cmp final and an `-aa` twin of the base):
  A. each applicable lever alone on the cmp final; B. the levers that beat the twin's floor together, and each left out once;
  C. halfway neighbours of every numeric value (spin length, interval); D. the candidate final with its twin, plus arm H screening of that final.
- **Stopping, registered now**: a runtime stops when every lever listed for it has run and a round gives no trial that beats the best
  by more than that round's same-run twin floor (`max(r, 1/r, hi, 1/lo)`, as A7). Not before round D.
- **Status of every number**: exploratory. Only cmp2 makes an A10 claim. cmp2 is registered in its own section before launch: trials =
  per runtime the cmp final and the A10 final, two twins, `uring-base` and `uring-tuned`; 3 new hosts, 30 runs, same test, Holm family
  and A7 floor and tie rules as cmp; cross-group pairs never ranked.
- **Arm H** is never in a P or R ratio. Its claim is "the same final, tuned host against default host", measured as a crossover:
  4 hosts, half start tuned, half start default.
- **Costs printed with every win**: CPU use of the trial (spinners, SQ thread), the workloads it makes worse, and for arm H the echo64 price.
- **Said before the data**: echo64 is expected to give no large factor; P2, P6, H3 may give none at p99; A10 candidates were chosen
  after four rounds of data.

## Amendment A11: tokio lever P7, `flavor: current_thread`, decided by the root manager on 2026-12-19, written after round 1 measured the same configuration
Decided by the root manager on Ahmed's standing order (decide inside the cap, log it, tell him after), dated 2026-12-19, and recorded before
any trial of it has run in A10. Raise it with Ahmed at the next chance.

- **Provenance, stated plainly.** This lever was not chosen blind. Round 1 already measured the same configuration as `tokio-ct`
  (`configs/round1/screening.trials:2`, `ARL_KNOBS={"flavor":"current_thread"}`, byte for byte the A10 trial) against `tokio-base`. Its verdicts are in
  `results/reports/art2-r1-1797225983-64029/VERDICTS.md:248-251` and `:551-554`: BETTER on both hosts for spawn (0.058 and 0.057), echo64
  (0.134 and 0.132) and timer1ms (0.798 and 0.812); wake INCONCLUSIVE (1.23 and 1.11). The A10 number for it is therefore a second look at a
  result that is already known, not a number written before any data.
- **A9 left it out on purpose.** A9 S2 lists `flavor current_thread` under "Left out" (`docs/round3-registration.md:423`): a class change is not
  one more setting on the same runtime, and A2 handles it separately. A11 reverses that for A10 Round A only and does not hide the reversal.
- **Why it comes back.** Round 1 measured it against the default multi-thread base. It was never measured against the cmp final, which is
  `worker_threads 1`, and the Fable audit of 2026-12-19 (`knowledge/fable-10x-per-runtime-2026-12-19.md` in the workspace repo) found that tokio's
  measured future runs in `block_on` on a thread that is not a worker of the multi-thread runtime, so spawn and echo measure a two-thread hop and
  `worker_threads: 1` never reached the measured path. A current-thread runtime runs the future and its tasks on one thread, the placement the other
  runtimes already have. P4 (`driven`) is the other route to the same placement and stays.
- **The lever.** P7 (the id P6 is mimalloc in the plan and stays so): `flavor: current_thread`, with no other key. It is the trial
  `tokio-final-currentthread` in `configs/screening-next/tokio-a10a.trials`, contrasted with `tokio-base` and with `tokio-final`.
- **How the registered rules apply.**
  - Two-group rule (`:181-185`): tokio `current_thread` is in the one-thread group, while `tokio-base` is multi-thread and `tokio-final`
    follows its own `flavor` (multi-thread). `tokio-final-currentthread|tokio-base` and `|tokio-final` are therefore cross-group pairs: printed with
    their ratio and the note that the two differ in design, not only in speed, and not ranked.
  - A2, class change (`:266-268`): P7 enters an A10 final only together with the A2 sweep, `event_interval` (default 61) at 21 and 125 and
    `global_queue_interval` (default 31) at 6 and 63, run from the `current_thread` defaults. Without that sweep it is not a candidate for the final.
- **What stays.** The closed list of A10 is otherwise unchanged. No other lever is added by this amendment. The status of the number is exploratory,
  like every A10 number.

## Amendment A12: throughput (T0, T1, T2a, T2b), asked for by Ahmed on 2026-12-19, parameters set by the root manager, written before any throughput workload was run
No throughput workload exists in the harness at the time of writing (every workload so far is closed-loop, one operation at a time), and no
number of this kind has been seen. Everything below is fixed before the first one is produced.

- **Who and why.** Ahmed asked for this on 2026-12-19: a runtime is latency and throughput, so measure throughput on the defaults and on the
  latency finals, then try to raise it, on tokio, smol, monoio, glommio and compio, with `uring-fixed` as the baseline and `mini-knob` and
  `rt2` beside them. The reason it is registered: every round in this study is written down before its data, and a throughput claim such as
  "X gives 2x" can only be checked if the workload, the metric, the test and the levers were fixed first.
- **Parameters decided on Ahmed's behalf by the root manager on 2026-12-19**, inside his standing order (decide, log it, tell him after), to
  be raised with him at the next chance: the bounds below (MST1ms primary, MST100us secondary), 64 connections, up to 4 server cores,
  loopback; c7i.4xlarge for the scaling tier, with the 96 vCPU quota he approved earlier; a ceiling of $100 for all of A12 and $30 per
  launch; batching (K8) is its own column and is never called a runtime setting.
- **Workloads**, new names, never called echo64: `echo64r`, `echo4kr` (64 connections), `feed64` (4 producers, one stage, 4 subscribers),
  `spawnstorm` (fan-out 8). The server is the runtime, confined to S cores; the generator is the same plain-thread code for every runtime on
  other cores; loopback TCP; one binary per comparison. One hyperthread per physical core is used.
- **Load is open-loop.** Requests follow a fixed, evenly spaced schedule. Latency is counted from the intended send time. The uncorrected
  histogram is stored beside it and never used in a claim. A 2 s closed-loop probe seeds the search and is never a result. Poisson arrivals
  are not run.
- **Metrics.** MST1ms is the highest offered rate, found by a 7-step bisection (0.5 s warm-up and 3 s measured per step), where achieved is at
  least 99% of offered, corrected p99 is at most 1 ms and nothing is lost. MST100us is the same search at 100 us (secondary; the full search
  only in T2b, elsewhere read off the curve and marked coarse). Curve: idle (1,000 ops/s), 25, 50, 75 and 90% of the run's own MST1ms, and
  burst (the 50% schedule released in 10 ms groups); p50, p75 and p99 at each point, p99.9 only above 100,000 samples. Server CPU time,
  generator CPU time and ops per server CPU second are printed beside every number.
- **Valid step.** The generator's own lag (intended send to the moment its thread reaches the request, not counting time blocked on a full
  socket) has p99 at most 50 us, else the step is invalid and the run is dropped and counted. The null server's MST1ms must be at least twice
  the highest runtime's on that host and workload, else that workload's numbers on that host are not results.
- **Rounds.** T0: each runtime's base twice and the null server; sets the twin floor and the common ladder (25, 50, 75, 90% of the lowest base
  MST1ms among the five runtimes), which is written into this file with a date before T1; T0 numbers make no claim. T1: base, twin and
  latency final per runtime, plus `uring-base` with a twin, the null server, `mini-knob`, and `rt2` only if merged before the T1 commit;
  10 runs, full curve; one-core tier on all four workloads, scaling tier (S = 1, 2, 4) on `echo64r` and `feed64`. T2a: each lever of the closed
  list K1 to K15 alone, MST only, 5 runs, exploratory. T2b: per runtime base, twin, latency final and throughput final (the T2a levers that
  beat the twin floor, together), 10 runs, full curve, both bounds, and each lever left out once. The lever list is closed; a lever not on
  it needs a new amendment before it runs. Its ids and priors are in the plan (`projects/article-2/knowledge/throughput-plan-2026-12-19.md`,
  section 4, in the workspace repo, not this one).
- **Claims** come only from T1 and T2b. Unit: one MST per run. Effect: ratio of the medians of 10 runs, bootstrap 95% interval, permutation
  test, Holm within host and workload. A win needs the interval's low end above 1.05 and above that host's twin floor
  (`max(r, 1/r, hi, 1/lo)`, as A7), on both hosts. Hosts are never pooled. A factor is printed as measured: "2x" is written only when the low
  end of the interval is at least 2.0 on both hosts; a small win is called small. If the twin floor at 10 runs is above 5% on a workload,
  T1 runs 20 runs there and a note is added here before T1.
- **Equal cores.** A ratio is a speed-up only between trials with the same S. A ratio between different S, or where one side uses more
  server CPU time than 1.25 times the other, is called scaling and printed with both CPU figures.
- **Classes.** Batching (K8) changes the application code on the runtime's interface, not a runtime setting; it has its own column and is
  applied to every runtime in the same binary. A lever that burns a core (SQPOLL) prints that core.
- **Not in A12.** Kernel bypass, a second machine and a real NIC, Poisson arrivals, more than 4 server cores, connection counts other than
  64. Each needs its own amendment and its own workload name.
- **Said before the data.** Most latency finals are expected to be 1.0x on throughput at one core. tokio's final (`worker_threads 1`) is
  expected to lose to its default on the scaling tier; that would be a cost of the latency tuning, labelled scaling, not speed. K8 is the
  only lever expected to reach 2x at equal cores; K13 may on the raw ring. Loopback has no NIC and no interrupts, and the sender's CPU does
  part of the receiver's work; the results are for loopback. All factors and times in the plan are priors, not measurements. `feed64` on
  `uring-fixed` only if built.
- **Budget.** $100 for all of A12, $30 per launch. c7i.4xlarge for the scaling tier, c7i.2xlarge for the one-core tier, within the 96 vCPU
  quota. Every launch is run by a fresh `aws` agent with its own teardown.
- **Status of every number.** T0 makes no claim. T2a is exploratory. Claims come from T1 and T2b by the rule above.

## Amendment A13: the first throughput wave is narrower than A12 (2026-12-20, decided by the root manager on Ahmed's behalf, written before any throughput workload was run)
No throughput number exists at the time of writing: the load generator is merged, no server, search or launcher is. Every line below removes
scope from A12. None changes a metric, a bound, a test, a threshold, a step length or a run count. The reason is time: the article's headline
is latency, throughput is a secondary section, and the parts cut here are the ones no claim in that section needs.

1. **Wave 1.** T0 and T1 run per workload as each is built. Wave 1 is `echo64r` and `echo4kr` at S = 1. `feed64`, `spawnstorm` and the
   scaling tier (S = 2, 4) are "not run" until they are launched later, under A12 unchanged.
2. **Trials.** `uring-base` is not in wave 1. `mini-knob` runs only if the one T1 binary carries its feature. `rt2` is not in wave 1: what is merged has spawn and wake only, no socket I/O, so it cannot serve an echo.
3. **Levers.** T2a and T2b are not run for the article, and the article makes no lever claim. The lever list K1 to K15 stays closed and
   untouched.
4. **T0 is MST only**, 5 runs per trial, no curve (A12 asks no curve of T0). The rule "twin floor above 5%, so 20 runs in T1" is read on
   T0's twins at 5 runs each, which is the stricter reading.
5. **Said before the data.** At S = 1 every trial sits on the same one core, so the pin part of each latency final equals its base, and
   tokio's final (`worker_threads 1`) and its base both have one worker on that core. tokio final against base is expected to behave as a
   second twin. With these cuts the section cannot say anything about multi-core scaling, a feed pipeline, a raw ring baseline or any
   lever, and it will say so.

Kept as A12 wrote them: 10 runs in T1, the 7-step search, the step lengths, the 1 ms bound, the twins, both hosts, the generator lag rule
and the null-server headroom rule. The budget stays inside A12's ($30 per launch, $100 in all).

## Amendment A14: the throughput search and its generator, changed before T0 (2026-12-22, written before any throughput run on a benchmark host)
Why: the finished code was tried on a laptop (Docker, arm64), once per T0 trial and a few times with a wider range. Those numbers are not
results and are used nowhere. They showed that T0 as written would mostly measure the load generator:
- The search ended at 1.2 times the closed-loop probe (a number of the plan, never registered in A12). 11 of 12 usable runs passed all
  seven steps, so their MST1ms was only a lower bound.
- With a range of 4 times the probe, each of the 8 runs looked at had a step whose generator lag was over 50 us, and A12 drops such a run.
- The null server was not near twice the runtimes. It makes the same kernel calls per message as they do, so on one core it may never be.

What changes, for T0 and T1 of wave 1. Everything A12 and A13 say that is not named here stays: the workloads, 64 connections, the 7-step
bisection, the step lengths, the 1 ms bound, the 99% and nothing-lost rules, the 50 us lag limit, the twins, 5 and 10 runs, both hosts, the
tests, the 1.05 bar and the twin floor.

1. **Search range.** The first step offers 1.2 times the probe. While a step passes, the next offers 1.5 times more, at most four times.
   The first step that does not pass is the top of the range and the highest that passed (or 0) is the bottom; the seven steps then bisect
   between them. If all of these first steps pass, the run is marked capped, as before.
2. **A step beyond the generator's reach ends the range, it does not void the run.** In the search, a step with lag p99 over 50 us counts as
   not passed. If the lowest rate that did not pass is such a step, the run is marked `gen_limited`: its MST1ms is a lower bound. A capped or
   generator-limited run is printed and counted and can support no win, no twin floor and no ladder. On the curve and the ladder points of T1
   an invalid step still drops the run, as in A12.
3. **More generator threads.** The connections are split between several sender threads, each on its own core and each keeping the same fixed
   schedule for its own connections; the receivers get the remaining generator cores. The lag rule reads the lag of all senders together.
4. **Host.** c7i.4xlarge instead of c7i.2xlarge for T0 and T1: 8 physical cores, one for housekeeping, one for the server, six for the
   generator (three senders, three receivers), one hyperthread per core. The server still has one core.
5. **The null server no longer voids a workload.** A12 used "at least twice the fastest runtime" to show that the generator is not the limit.
   Each run now shows it directly, at the lowest rate that did not pass: the senders were on time (point 2), and no receiver thread was busy for more
   than 80% of the step. A run where a receiver was busier is marked `gen_limited` too. The null server still runs and its MST1ms is printed
   beside the others, as what a loop with no runtime reaches on that core. It reads and writes one message at a time, as the runtimes do.
6. **Calibration first, `TPUT_STAGE=cal`.** One c7i.4xlarge host, one run of each T0 trial on both workloads. It passes when, on both
   workloads, the null server's run and at least four of the five runtimes' base runs are neither capped nor generator-limited, and have an
   MST1ms above 0 (at 0 no rate passed, so nothing was measured). If it does not
   pass, T0 is not launched and this file is changed first. Its numbers are printed, make no claim and set nothing: not the ladder, not the floor.
7. **Two readings of A12.** (a) A step in which the sender was still blocked on a full socket when
   the drain time ended is a failed step, not an invalid one: the server was behind, and dropping the run would hide a server's worst runs.
   (b) A pair with a capped or generator-limited run on either side reads "could not tell"; the rest of the workload stands.

8. **Budget per launch**, checked by the launcher: $0.55 for the calibration, $1.50 for each T0 launch, $10 for T1 as before.

Ahmed approved the calibration and T0 on 2026-12-22. T1 is not approved. Points 5 and 7 were proposed by the project lead agent and accepted by the coordinating
agent on 2026-12-22, on Ahmed's instruction to go on without waiting while he was away. He has not read or reviewed them yet. The reasons:
- Point 5: A12's factor of two was a stand-in for "the generator is not the limit". The null server makes the same kernel calls per message as the
  runtimes, so on one core it can miss that factor with a perfect generator. Lag and receiver load look at the generator itself.
- Point 7 (a): the other reading would drop exactly the runs in which a server did worst.
- Point 7 (b): a lower bound says nothing false about the other pairs. For the twin floor the strict reading stays (see below), because a floor
  without the excluded pair could be too low, and that could create a win.
If Ahmed rules otherwise after T0, the ruling and its date are added here, and the T0 numbers are reported under both rules.

Printed beside the numbers and said before the data:
- Server CPU time is the time the server's core was not idle, in steps of 10 ms, because the
busy columns of /proc/stat are sampled at the clock tick and an evenly spaced load can fall between the ticks.
- The achieved rate is short by
about the median latency over the measured span (echoes of the last requests arrive after it): under 0.04% at 1 ms and 3 s.
- A sender that waited on a full socket has to catch up afterwards, and the catch-up counts as lag (A12). So a slow server can end a search as
  `gen_limited`. That can only lower a result, never raise it. Each step records how long the senders were blocked, and the calibration prints it at the
  lowest step that did not pass. If blocking decides runs there, the lag rule is amended before T0.
- One capped or generator-limited run of any base or twin leaves that workload without a twin floor on that host, and so without a claim there.
- smol's final sets TCP_NODELAY off. With an open loop several echoes can be under way on one connection, so the kernel may merge or delay them,
  which could not happen in the closed-loop echo64 it was chosen on. It is the registered final and stays.

## Amendment A15: a round 4 for tokio and smol, decided by Ahmed on 2026-12-22, written after the comparison was read
Ahmed wants the same number of search rounds for every runtime. monoio, compio and glommio had four. tokio and smol had three: A9 planned a
round 4 for both, and its rule S4 then gave no trial, because the best setup of each holds nothing that has a neighbour.

- **What was known.** The comparison (run art2-rcmp-1797662893-4931) and A10 launch 1, which tested tokio and smol, had both been read when
  this was written. So round 4 is exploratory. It makes no claim, changes no final of the comparison and is never merged with its data. A better setup
  found here could only enter a new comparison with its own registration.
- **Trials, by one rule for both.** The runtime's base; its best setup of round 3; and that best setup plus each of the other two settings
  that round 3 tested, one at a time. That is every pair of the best with a round-3 candidate, so nothing is picked by hand.
  - tokio: `tokio-base`, `tokio-workers1`, workers1 with `thread_keep_alive_ms` 100, workers1 with `global_queue_interval` 127.
  - smol: `smol-base`, `smol-pin3-nodelayoff`, that with `ARL_SMOL_RCVBUF` 16384, that with `ARL_SMOL_SNDBUF` 16384.
- **Run.** As the A9 rounds: one ROUND=next launch, 2 c7i.2xlarge hosts, 10 runs, spawn wake timer1ms echo64, TRIAL_GRACE_S=15, one unpinned
  phase, contrasts against the runtime's base in the same run, scored with the functions of scripts/finetune_trials.py. CPU time is printed
  beside every contrast.
- **What is still not equal, and is printed with the rounds.** The number of trials per round differs, because the runtimes have different
  settings. Some search rounds were unpinned only. The comparison measured every final both ways.
- **Said before the data.** None of the four added settings moved its runtime beyond the A/A floor in round 1, so no gain is expected.

## Amendment A16: A10 pauses after round A (2026-12-22, written after A10 launch 1 was read and before launch 2 runs)
Decided by the project lead agent on 2026-12-22, on Ahmed's instruction to go on without waiting while he was away. He has not read or reviewed it yet.
- **What changes.** A10 pauses when launch 2 (compio, monoio, glommio) is done. Every runtime has then had round A, and no runtime has had more. Rounds B
  to D and cmp2 are not run for now. They stay registered as written and start again only when Ahmed says so.
- **The article does not wait for cmp2.** That was a default set on Ahmed's behalf (A10), not his decision.
- **What A10 may say.** Nothing more than before: round A is exploratory, one lever at a time on two hosts. It makes no claim, changes no final, and no
  runtime is called tuned to its limit because of it. The latency claims come from cmp alone.
- **Why.** Rounds B to D and cmp2 are not approved and would cost several times the approved budget. Stopping at the same round for every
  runtime keeps the search equal. Launch 1 had been read when this was written. It cannot favour a runtime, because the rule is the same for all five.

## Amendment A17: small wins, TCP_NODELAY, the ladder and a 20-run budget (2026-12-23, written before any throughput run on a benchmark host)
Chosen by the project lead agent and the coordinating agent on 2026-12-23, while Ahmed was away. He has not read or reviewed it yet. The only
throughput numbers seen so far are from trials of the code on a laptop. They are not results and set nothing here.

1. **"A small win is called small" (A12) gets a number.** A win is printed as "small win" when the low end of its 95% interval, on the host
   where it is lower, is below 1.20 or below `1 + 2 x (twin floor - 1)`, with the larger twin floor of the two hosts. What counts as a win does
   not change. The word stands beside the measured factor, in the tables and wherever the win is named.
   - Why 1.20: with 20% more throughput per core, a service on six cores needs five. Below that, few readers would change their runtime or its
     settings for throughput alone. This is a judgement about use, not a statistical limit.
   - Why the floor: two identical twins can differ by up to the twin floor. A win that is not at least twice as far from 1 as that is close to
     the noise. This part decides only when a twin floor is above 1.10.
   - The low end is used and not the measured factor, because it is what the data supports on both hosts.
2. **TCP_NODELAY.** smol's final is the only trial with TCP_NODELAY off (A14). The kernel may then merge several echoes into one segment, which
   is less work per message and can raise throughput while messages wait. So every pair in which one side has it off says so in the
   scorer's tables, and a gain of smol's final is never shown without its latency curve (p50 and p99 at idle, 25, 50, 75 and 90% and burst) beside that
   of the trial it is compared with. It is called a gain of the setup, not of the runtime.
3. **One ladder from two hosts.** A12 takes the ladder from "the lowest base MST1ms among the five runtimes" and does not say how two hosts
   give one line. Per host: the median of the 5 T0 runs of each base, and the lowest of these five. The ladder uses the lower of the two hosts: 25, 50, 75
   and 90% of it, rounded to whole requests per second, as `scripts/tput_verdict.py --t0` prints it. If the scorer prints no ladder for one host, the other
   host's line is used and this is noted. If it prints none for both, T1 does not start on that workload before a new amendment.
4. **Budget of T1 with 20 runs.** A12 asks for 20 runs when the twin floor of a workload is above 5%, read on T0 (A13); it is enough that one host is above.
   20 runs take about 8.1 hours of measuring per host, about $11.60 for two, so the $10 of A14 point 8 does not cover them. For exactly 20 runs the launcher's limit
   is $20. This is inside A12's $30 per launch. With 10 runs it stays $10. The 20 runs still need their own line on this page before T1.
5. **T1 is approved.** A14 said it was not. On 2026-12-23 Ahmed said that AWS runs with an estimate under $50 need no question, within $300 for the
   whole article. The coordinating agent reads this as covering T1 of wave 1.
6. **Launches from a commit that is not merged yet.** On 2026-12-23 Ahmed allowed AWS runs of code that is not on `main` yet. No amendment on this page asks for a
   merged commit for the throughput rounds; it was a working rule of ours. The commit must be on a branch of this repository, as the
   launcher checks. It is written into the run list, and it must end up in the history of `main`. If the files that are merged differ from it in anything that can
   change a number, the run is repeated; if only the scorer differs, the same raw data are scored again and that is said.
   This page is on `main` before T0 is scored, and the ladder is fixed by point 3 before T1 starts.

## Amendment A18: late senders when the server is the limit (2026-12-23, written after the calibration was read, before any T0 data)
Chosen by the project lead agent and the coordinating agent on 2026-12-23, while Ahmed was away. He has not read or reviewed it yet. A14 announced
it: "If blocking decides runs there, the lag rule is amended before T0." It did, for two runs of the calibration (run art2-rtput-1798016387-19453).

**The rule.** A step with lag p99 over 50 us is the server's failure, and not beyond the generator's reach, when all four hold:
1. the achieved rate is under 99% of the offered rate;
2. the senders' blocked time in the step, added over the senders, is at least as long as the lag p99;
3. no receiver was busy for more than 80% of the step;
4. the server's core was busy for at least 95% of the wall time over which its CPU time was read.

If one of them fails, or a figure is missing or not known, A14 point 2 stays as it is.

**Why.** A socket is full only when the other side does not read. The sender then has to catch up, and that lateness is not the generator's own. It is the
thought of A14 point 7 (a). Condition 4 is there for the opposite case: a sender that stands still for its own reason and then sends everything
at once also fills the sockets, but then the server had nothing to do in the meantime.

**What changes.**
- In the search only the mark `gen_limited` changes, from a lower bound to a measured limit. Such a step did not pass before either, so the search takes the
  same way and no MST1ms changes. But a run without the mark can now support a twin floor, a ladder and a win, which it could not before.
- On the curve and ladder points of T1 the point is kept with its latency, and the run is not dropped for it. Dropping it would hide a server's worst
  runs. The latency is counted from the intended send time, so the time the sender waited is inside it.
- The scorer applies the rule from the stored figures and says for which runs it did. The records keep the raw marks.

**What the calibration showed.** 194 steps. 19 had a lag p99 over 50 us, all on `echo4kr`, and none of them passed. All 19 meet conditions 1 to 3:

| runtime | steps | achieved, % of offered | lag p99, ms | blocked, s | busiest receiver | server CPU, s |
|---|---|---|---|---|---|---|
| compio | 7 | 64.7 to 90.0 | 8.7 to 120.0 | 3.0 to 11.9 | 0.44 to 0.47 | 3.8 to 5.0 |
| glommio | 1 | 82.9 | 133.2 | 7.6 | 0.32 | 4.1 |
| monoio | 6 | 71.5 to 90.7 | 7.5 to 90.4 | 2.4 to 10.5 | 0.41 to 0.49 | 3.8 to 4.6 |
| null | 5 | 58.0 to 90.4 | 8.5 to 164.6 | 2.6 to 13.3 | 0.44 to 0.48 | 3.8 to 5.5 |

In the other 175 steps the lag p99 was at most 2.5 us. In only two runs, `monoio-base` and `monoio-twin` on `echo4kr`, was such a step the lowest that did not pass.

**What stays open, said before the data.**
- Condition 4 could not be checked exactly on these 19 steps, because the wall time was not stored then. A step sends for 3.5 s, and the server's core
  was busy for longer than that in all 19. The calibration has no wall time, so the rule does not apply to it: its two runs keep their
  mark. Its own PASS does not depend on them.
- A stall of the generator shorter than about 5% of a step can still pass as a slow server. It would make that run's MST1ms too low, for any runtime alike.
- The limits 99%, 80% and 50 us are those already registered. The 95% was chosen here, by judgement, after the calibration was read.

### T1 ladder and runs, written 2026-12-23 10:22Z, after T0 and before any T1 run
By the rules of A12, A13, A14, A17 and A18, nothing chosen by hand. T0 makes no claim. (A14 and A18 added by A19.)
- `echo64r` (run art2-rtput-1798018760-84543): 68,537, 137,073, 205,610, 246,732 requests per second, from host 1, the lower of the two hosts. Each base has its 5 usable runs on both hosts. Twin floors: 1.063 on host 0, 1.047 on host 1. At least one is above 1.05, so by A12 and A17 point 4 T1 has 20 runs.
  - A18 was applied to no run.
- `echo4kr` (run art2-rtput-1798018759-84373): 48,875, 97,750, 146,625, 175,950 requests per second, from host 1, the lower of the two hosts. Each base has its 5 usable runs on both hosts. Twin floors: 1.084 on host 0, 1.105 on host 1. At least one is above 1.05, so by A12 and A17 point 4 T1 has 20 runs.
  - A18 was applied to 12 runs. On host 0: `compio-base` repeat 2, `monoio-base` repeats 1, 2, 3, 5, `monoio-twin` repeat 3, `null` repeat 3; on host 1: `compio-twin` repeat 2, `monoio-base` repeats 1, 2, 3, `monoio-twin` repeat 5. Without A18 these would be generator-limited, and one such base or twin leaves a host without a twin floor.

The launcher asks for this line, because A12 wants 20 runs where a twin floor is above 5%:

DEVIATION from the registration, round tput: RUNS=20 (registered: 10), only for the launches art2-rtput-1798021656-24936 and art2-rtput-1798021665-25084 of 2026-12-23 (A19)

## Amendment A19: launched commits, the T1 ladder and the 20-run line (2026-12-23, written after T0 was read and after T1 was launched, before any T1 data was read)
Chosen by the project lead agent and the coordinating agent on 2026-12-23, while Ahmed was away. He has not read or reviewed it yet. No number and no rule
for a win, a floor or a ladder changes.

1. **A17 point 6 was wrong for how this repository merges.** It says that a launched commit must end up in the history of `main`. Pull requests are squashed here,
   so the files reach `main` and the launched commit does not. That is so for all three throughput commits. What holds instead:
   - The launched commit is kept under a tag in this repository: `launch/tput-cal` (9ae40fb), `launch/tput-t0` (f01d061) and `launch/tput-t1` (5442b72).
   - `main` is compared with that commit file by file, and the result is written here.
   - The rest of point 6 stays: if a file that can change a number differs, the run is repeated; if only the scorer differs, the same raw data are scored again and
     that is said.

2. **The comparison with `main` after pull request 148:**

| commit | files that differ | can one of them change a number? |
|---|---|---|
| T1, 5442b72 | the scorer and its test, one launcher test | only the scorer: T1 is scored with the one of `main` |
| T0, f01d061 | the same, and the T1 ladder and this page | only the scorer: T0 was scored again with the one of `main`, and floors, ladder and number of runs are the same. T0 does not read the ladder |
| calibration, 9ae40fb | the same as T0, and the measured code: `src/loadgen.rs`, four files in `src/tput/` (`search.rs`, `mod.rs`, `echo_std.rs`, `echo_tpc.rs`), `scripts/round2_tput_run.sh` and `scripts/round2_user_data.sh`; test files | files of this kind can, see point 3 |

3. **The calibration is not repeated.** This departs from the letter of A17 point 6, which would ask for a new one, because measured files differ. The coordinating
   agent decided it: the only job of the calibration was the go or no-go for T0, and T0 itself, with the later code, meets the same conditions (below). The
   project lead agent read each change. This is by reading the code, and the
   calibration was not run again on the later code:
   - A step that timed out now stores "not known" for lag and blocked time, and the real generator CPU time. The calibration had no such step in 194.
   - A time-out of another kind now ends the run. In the calibration all 22 runs ended with a record and no step had an achieved rate of 0.
   - New fields are stored: the wall time, and more figures for the curve points. The calibration has no curve.
   - A setting that cannot be exported and a wrong list of CPUs are now refused. The settings of the T0 trials, which the calibration used, can be exported, and the
     host script builds the list without the server's CPU and without a repeat.
   - The settings of glommio and compio moved into functions of their own, with the same calls.
   - Each record is sent to the bucket between two runs. The calibration sent them at the end.
   - A runtime thread that cannot be pinned now ends the run. The calibration would not have said so, and its records cannot show it. This is the one
     point that is open for it. T0 ran on the same type of host with the check, and none of its 220 runs failed.

   So its PASS stands: the scorer of `main` gives the same result. It sets no ladder, no floor and no claim. T0, with the later code, meets the same
   conditions in all 220 runs: none capped, none with MST1ms at 0, and none generator-limited after A18 (12 before it, all on `echo4kr`).

4. **What the `echo4kr` ladder owes to A18.** `monoio-base` had generator-limited runs by A14 on both hosts. Without A18 neither host would have had an `echo4kr`
   ladder or a twin floor, so T1 could not have started on that workload. A18 was written before T0 ran, but after the calibration had shown the same two marks.
   Every `echo4kr` result of T1 depends on A18 in this way. The note on the ladder now names A14 and A18 among its rules.

5. **The line for 20 runs belongs to two launches only:** art2-rtput-1798021656-24936 (`echo64r`) and art2-rtput-1798021665-25084 (`echo4kr`), both of 2026-12-23. The line above now
   says so. The launcher accepts only the bare line, so another launch with 20 runs from `main` is refused until this page has a line for it.

## Commands (after the yes for each; the aws agent sets region, profile and bucket)
The trials file and the decisions list of a round are written by a script, then committed and pushed, then launched:

| round | written by | committed files |
|---|---|---|
| 3 | `scripts/round3_trials.py make` | `configs/round3/trials`, `configs/round3/decisions.md`, and the reports of rounds 1 and 2 |
| 4 | `scripts/finetune_trials.py make-round4` | `configs/round4/trials`, `configs/round4/decisions.md` |
| 5 | `scripts/finetune_trials.py make-round5` | `configs/round5/trials`, `configs/round5/decisions.md` |
| comparison | `scripts/finetune_trials.py make-comparison` | `configs/comparison/trials`, `configs/comparison/decisions.md` |

```
CONFIRM_LAUNCH=yes ROUND=3 ROUND1_REPORT=<path> ROUND2_REPORT=<path> scripts/round2_launch.sh launch
CONFIRM_LAUNCH=yes ROUND=4 ROUND3_RUN=<folder> scripts/round2_launch.sh launch
CONFIRM_LAUNCH=yes ROUND=5 ROUND4_RUN=<folder> scripts/round2_launch.sh launch
CONFIRM_LAUNCH=yes ROUND=cmp ROUND5_RUN=<folder> scripts/round2_launch.sh launch
```
- `ROUND1_REPORT` and `ROUND2_REPORT` are the committed `VERDICTS.md` of each round, as paths in the repository.
- `ROUND3_RUN`, `ROUND4_RUN` and `ROUND5_RUN` are the folder of the run just before the round that is launched, after `collect` and the
  report. They need not be committed: the decisions list has the sha256 of every file that was read.
- The comparison reads the run of round 5 for the runtimes that had a round 5, and the `stops and keeps` line in the decisions of
  the earlier rounds for the others. It refuses, and writes nothing, for a runtime that has no such line yet (at the time of
  writing glommio and uring); no setup is assumed for it.

Before anything is started, the launcher runs the script's `check` on the trials file, compares the committed files with the commit
that is launched, and runs the script again on the same reports or runs. It refuses to launch when a line other than the "Made by" line
differs; only text added after the decisions list of round 3 is accepted.
The launcher carries the numbers above as each round's defaults and prints a DEVIATION line for any that is overridden. It refuses
to launch with such a line, unless this page, in the commit that is launched, has the same line on a line of its own, with the time
and the reason next to it. Each round ends with the closing list of `docs/round2-second-run.md`.

## Known limits, said before the data
- Leave-one-out sees a setting only inside this one combination. Two settings that each help alone and do nothing together
  both look useless here; both stay in, by the rule above.
- 10 runs per cell and a 10% margin: an effect under about 10%, or any effect in a cell whose runs spread widely, ends as
  INCONCLUSIVE. That means "could not tell".
- The error rate adds up: up to 0.05 per label and host, so up to 0.20 per round here, and the rounds add to each other.

A9 outcome, 2026-12-19, run art2-rnext-1797649657-38177 (written after the A9 numbers were read; the rule is the one registered above):
- tokio, round 3 to 4: the best is tokio-workers1 (score 0.994). worker_threads 1 has no neighbour and the setup was measured, so the
  maker's rule stops tokio at round 3 and it keeps tokio-workers1. There is no tokio round 4 file and no aws-tokio-r4 pass.
- smol, round 3 to 4: the best is smol-pin3-nodelayoff (score 0.846). pin_core names a CPU and the other setting is a switch, so there is
  no neighbour and the setup was measured: smol stops at round 3 and keeps smol-pin3-nodelayoff. No smol round 4 file and no aws-smol-r4 pass.
- monoio, round 4: the best is monoio-timerfd-pin3-coop (score 0.618).
- `finetune_trials.py make-round4` reads results/round3 of a two-phase round run, not the results/screening-next layout of this run, so
  the same scoring (`evaluate`, `neighbours`, `extras`) was run on the index.csv of the two hosts through a throwaway reader, with pass
  aws-tokio-r3 or aws-smol-r3 as the only pass. The finals scores come from the reports without index.csv, so they are rounded to three digits.
- The three finals are written by `write-final` into configs/screening-next/finals.md. The passes file is left as it was: the launcher
  refuses a file with no pass, and nothing in it is to be run again.

## Amendment A20: TCP_NODELAY off on three runtimes (2026-12-23, written after T1 was read, before the code for it and before any run of it)
Chosen by the project lead agent and the coordinating agent on 2026-12-23. Ahmed was told that such a test was planned, and has not read or reviewed this page yet.

**Why, and what it cannot do.** T1 found `smol-final` ahead of `smol-base` on both workloads (2.43 and 1.59 times, the lower host of each). It is the only T1 trial with
TCP_NODELAY off, and it also sets `pin_core`. T1 does not show which setting gives the gain, whether other runtimes gain from it too, or whether the kernel really merges the
echoes, as A17 point 2 supposes. This round is planned because of that result, so it is exploratory. It changes no verdict of T1, no final and no rule, whatever it shows. Its
numbers are compared only with each other, never with those of T1.

**Questions.** (1) Does TCP_NODELAY off alone raise the highest rate with p99 at most 1 ms, on smol, tokio and glommio? (2) Are there fewer TCP segments per echo when it is off?
(3) What does it cost when the load comes in bursts, at one rate for all?

1. **Trials**, eleven, stage `nagle`:

| trial | settings |
|---|---|
| `smol-base`, `smol-twin` | none, as in T1 |
| `smol-nagle` | `"nodelay":false` |
| `smol-pin` | `"pin_core":3` |
| `smol-final` | both, as in T1 |
| `tokio-base`, `tokio-twin` | `"flavor":"multi_thread"`, as in T1 |
| `tokio-nagle` | the same and `"nodelay":false` |
| `glommio-base`, `glommio-twin` | none, as in T1 |
| `glommio-nagle` | `"nodelay":false` |

   tokio and glommio were taken because their bases had the highest rates on `echo64r` in T1. monoio and compio are left out to keep the cost down, so nothing is said about them.
2. **Runs.** `echo64r` and `echo4kr`, one launch each, two hosts a launch, 20 runs a trial on both workloads. Host type, server core, generator, search, curve and ladder rates as in T1.
3. **Pairs**, ten, Holm within host and workload: each `-nagle` over its base (3); `smol-pin` and `smol-final` over `smol-base`; `smol-final` over `smol-nagle` and over
   `smol-pin`; and the three `-nagle` trials against each other.
4. **Rule for a win**, as in T1: 20 usable runs a side, Holm p under 0.05, and the low end above 1.05 and above the twin floor, on both hosts. The floor is this round's own, from its three
   twins. A14, A17 and A18 hold. Every trial with TCP_NODELAY off is shown with its latency curve and burst points.
5. **Burst at one rate.** T1's burst point is at 50% of each trial's own maximum, so faster trials got a harder burst. Each run gets one more point after the ladder, `burst-common`: the
   second ladder rate (137,073 and 97,750 requests per second), released in groups every 10 ms, for every trial. Medians are printed, no test is made. T1's burst point stays.
6. **Segments.** Before and after each step the kernel's counters are read: TCP segments sent that carry new data (`TCPOrigDataSent`), and all segments sent (`OutSegs`), each divided
   by the echoes of the step, warm-up included.
   - The counters are for the whole host, so requests and echoes are both in them. One segment for each request and one for each echo gives 2 data segments per echo. A few segments
     of other programs are in it too, for every trial alike.
   - Read at the four ladder rates, where a trial and its base have the same load. The figure is the median over the runs with its 95% bootstrap interval. **Merging counts as shown** at a rate when
     the interval of the `-nagle` trial lies wholly under that of its base on both hosts. At 90% of a trial's own maximum and at the bursts the figure is printed, but the loads can differ,
     so it shows nothing by itself.
   - Fewer segments beside a higher rate fit the explanation. They do not prove that merging is the only cause.
7. **What each outcome would mean**, said before the data. "Gains" is a win of the `-nagle` trial over its base by point 4, on that workload.

| outcome | what may be said |
|---|---|
| all three gain | The setting raises throughput for each of the three runtimes tested. T1's gain is then no sign that smol is the faster runtime |
| only smol gains | The setting helps smol's server in this study, and the test could not tell for the other two. Why it differs is not answered here |
| none gains | The setting alone does not explain T1's result. If `smol-final` still wins here, the two settings are needed together; if it does not, T1's result was not repeated, and both are shown |
| another mix | Each runtime is reported as it is, with no general sentence about the setting |

   - "Could not tell" is not "no effect".
   - If `smol-pin` wins over `smol-base`, the pin has a part in the gain, and that is said. It is not expected: the server already runs on core 3 in every trial.
   - A runtime is called faster than another with the setting off only if the pair of their `-nagle` trials is a win.
   - A higher p99 at `burst-common` is named beside every gain. If the workloads disagree, each is reported alone.
8. **Money.** The limit is $10 a launch, $20 for both. The estimate, at 92 s a run and $0.714 an hour for each host, is about $16 for both. It is inside the rule that Ahmed gave on 2026-12-23: no question for a run under $50, and
   $300 for the whole article.
9. **Commit.** The code comes after this page, in its own reviewed pull request: the stage, the trials file, the two counters, the extra burst point and the pairs. The send and receive loops of the generator and the
   steps of the search do not change. The launched commit is tagged `launch/tput-nagle` and compared with `main`, as in A19.

## Amendment A21: a second reading of the segments, in bursts (2026-12-23, written after the code of A20 was tried on a laptop, before any run of it on a benchmark host)
Chosen by the project lead agent and the coordinating agent on 2026-12-23. Ahmed has not reviewed it.

**What prompted it.** The code was tried on `echo64r` in a Linux container on a laptop, with ladder rates of 20,000 to 72,000 requests per second. Those figures were read before this note was written:

| data segments per echo, TCP_NODELAY off | four ladder rates | 90% of its own maximum | `burst-common` |
|---|---|---|---|
| smol | 2.00 | 1.48 | 1.69 |
| glommio | 2.00 | 2.00 | 1.57 |

With the setting on, both had 2.00 at every one of these points. One earlier run each of smol and tokio, without
`burst-common`, had 1.19 and 1.41 in the burst at half of their own maximum. These are single runs on a laptop that was doing other work, so this is no result. It shows that A20 point 6 could say "not shown" at every
ladder rate while the kernel does merge echoes near the limit and in bursts. In A20 the figure at `burst-common` was printed without a reading.

1. **The reading at the ladder rates (A20, point 6) stays exactly as it is.** It is printed first, also when it says "not shown".
2. **Second reading, "merging shown in bursts".** The same rule at `burst-common`, where every trial has the same load: the 95% interval of the `-nagle` trial lies wholly under that of its base, on both hosts. It has
   its own table and its own name. It never replaces the reading at the ladder rates, and it says nothing about steady load.
3. **No reading at 90%** of a trial's own maximum, or at T1's burst point. The figures there stay printed without a verdict, because the loads differ.
4. **What it means for the explanation**, said before the data. If merging shows only in bursts, and the printed figures fall near the limit, then the gain in the highest rate can come from merging, but equal
   steady loads below the limit do not show it. That sentence is then used, and not "merging was shown". If neither reading shows it, this round does not support merging as the explanation.

Trials, runs, pairs, the rule for a win, the outcomes of A20 point 7 and the money stay as they are.

## Result of A20 and A21 (2026-12-24, scored with the script of 51f38c35, which has both amendments)
Runs `art2-rtput-1798061132-29923` (`echo64r`) and `art2-rtput-1798061130-29820` (`echo4kr`), two hosts each, 220 of 220 runs a host, 20 a trial. No run was dropped. The reports and the data are on the branch
`results-article-data`, under `results/throughput/<run id>/`. As registered, the round is exploratory and changes no verdict of T1.

**1. Are echoes merged at steady load (A20, point 6)? Not shown**, for smol, tokio and glommio, on both workloads, at all four ladder rates. With the setting off and on alike there are 2.00 data segments per echo.

**2. Are they merged in bursts (A21)? Shown in bursts**, for all three, on both workloads and both hosts. Data segments per echo at `burst-common`, off / on:

| | `echo64r`, host 0 | host 1 | `echo4kr`, host 0 | host 1 |
|---|---|---|---|---|
| smol | 1.164 (1.162 to 1.180) / 1.999 | 1.170 (1.163 to 1.174) / 1.999 | 1.189 (1.177 to 1.194) / 2.000 | 1.188 (1.179 to 1.191) / 2.000 |
| tokio | 1.185 (1.184 to 1.187) / 1.999 | 1.180 (1.177 to 1.182) / 1.999 | 1.195 (1.192 to 1.200) / 2.000 | 1.194 (1.192 to 1.196) / 2.000 |
| glommio | 1.172 (1.171 to 1.173) / 1.999 | 1.170 (1.167 to 1.171) / 1.999 | 1.183 (1.181 to 1.185) / 2.000 | 1.183 (1.182 to 1.185) / 2.000 |

**3. The highest rate with p99 at most 1 ms: all three gain**, on both workloads. Ratios with their 95% intervals:

| pair | `echo64r`, host 0 | host 1 | `echo4kr`, host 0 | host 1 | reading |
|---|---|---|---|---|---|
| `smol-nagle` over `smol-base` | 2.496 (2.371 to 2.544) | 2.472 (2.369 to 2.583) | 1.548 (1.499 to 1.597) | 1.581 (1.523 to 1.628) | win on both |
| `tokio-nagle` over `tokio-base` | 2.019 (2.012 to 2.026) | 1.999 (1.984 to 2.006) | 1.527 (1.513 to 1.535) | 1.530 (1.513 to 1.539) | win on both |
| `glommio-nagle` over `glommio-base` | 2.528 (2.514 to 2.536) | 2.518 (2.489 to 2.585) | 1.733 (1.719 to 1.745) | 1.749 (1.728 to 1.793) | win on both |
| `smol-pin` over `smol-base` | 0.999 (0.978 to 1.004) | 0.988 (0.978 to 1.002) | 0.984 (0.950 to 1.024) | 1.001 (0.965 to 1.041) | could not tell on both |
| `smol-final` over `smol-base` | 2.528 (2.385 to 2.576) | 2.545 (2.425 to 2.602) | 1.533 (1.490 to 1.581) | 1.666 (1.578 to 1.690) | win on both |
| `smol-final` over `smol-nagle` | 1.013 (0.957 to 1.069) | 1.030 (0.970 to 1.077) | 0.991 (0.974 to 1.003) | 1.053 (1.003 to 1.066) | could not tell on both |
| `smol-final` over `smol-pin` | 2.531 (2.405 to 2.579) | 2.577 (2.457 to 2.619) | 1.558 (1.501 to 1.590) | 1.664 (1.572 to 1.693) | win on both |
| `smol-nagle` over `tokio-nagle` | 1.137 (1.086 to 1.159) | 1.148 (1.100 to 1.198) | 0.950 (0.939 to 0.964) | 0.948 (0.939 to 0.975) | small win on `echo64r`; could not tell on `echo4kr` |
| `smol-nagle` over `glommio-nagle` | 0.898 (0.858 to 0.916) | 0.899 (0.851 to 0.935) | 0.840 (0.829 to 0.854) | 0.833 (0.813 to 0.857) | small win for glommio on both |
| `tokio-nagle` over `glommio-nagle` | 0.790 (0.787 to 0.795) | 0.783 (0.762 to 0.792) | 0.884 (0.877 to 0.891) | 0.879 (0.859 to 0.890) | win for glommio on `echo64r`, small win on `echo4kr` |

Floor used, host 0 and host 1: 1.018 and 1.022 on `echo64r`, 1.049 and 1.043 on `echo4kr`.

**4. The cost.** At `burst-common` p99 is HIGHER for every trial with the setting off, against its base: 10.26 to 10.38 ms against 3.6 to 4.05 ms, over all three runtimes, both workloads and both hosts.

The 10 ms is the spacing of the groups (A20 point 5), not time the server works. With the setting off, part of the replies of a group is held until the next request on its connection,
which comes with the next group; the server works for 1.6 to about 4 ms on a group and is idle until the next one. After the last group of a step the held replies took 46 to 48 ms (p99.9 in the report).
So the figure follows the client's spacing and is not a fixed cost of the setting. Read from timing and segment counts; no packet capture was taken. (Added 2026-12-24, after the audit of Article 2.)

**What may be said, by A20 point 7 and A21 point 4:**
- The setting raises throughput for each of the three runtimes tested. T1's gain is then no sign that smol is the faster runtime: it comes with the setting, and tokio and glommio gain from it too.
  The pin has no part in it that this round could show. monoio and compio were not tested.
- Merging shows only in bursts, and the printed figures fall near the limit: at 90% of its own maximum, 1.22 to 1.60 for smol and 1.23 to 1.47 for glommio on the two workloads, and 1.40 for tokio on `echo64r`.
  So the gain in the highest rate can come from merging, but equal steady loads below the limit do not show it.
- One figure does not fit: `tokio-nagle` on `echo4kr` still has 2.00 at 90% of its maximum, although it gains 1.53 times. The figures at 90% have no registered reading, and this one is not explained here.

## Amendment A23: throughput of settings from the latency rounds (2026-12-23, written after T1 was read, while the runs of A20 were going on and unread, before any run of this round)
Chosen by the project lead agent and the coordinating agent on 2026-12-23. Ahmed asked for latency and throughput to be shown for every round, and has not reviewed this page. A22 is left free for another part of the study.

**Why, and what it cannot do.** Rounds 1 to 4 measured latency only. Throughput was measured afterwards, for the defaults and the finals (T1). This round measures the throughput of settings that were tried on the way. It is
exploratory. **It was run after the rounds and guided none of them**: every choice in them was made on latency, and any text that shows these figures beside a round says so. It changes no verdict of T1 or A20, no final and
no rule, whatever it shows. Its figures are compared only inside this round.

**The settings were chosen with the results of the rounds known**: from each round, what was carried forward or what failed most clearly. They are not a sample of all settings that were tried.

1. **What this server can show.** In every trial all threads of the server run on core 3, and the server only echoes. So some settings of the rounds are the base here, or would measure something else:

| setting of the rounds | here |
|---|---|
| `pin_core`, all runtimes | every server is pinned, so it is the base. No trial |
| glommio spinning without the pin (round 1), where glommio ignores it | cannot be made on a pinned server. `glommio-spin10` stands for round 2's pin and spin together |
| tokio with one worker (rounds 1, 3 and 4) | the default starts one worker for each core it may use, and that is one here. It is the base, and T1 has it as `tokio-final` |
| monoio's `timerfd` (rounds 1 to 4) | the echo server sets no timer. No trial |
| the kernel's submission thread, `sqpoll_idle_ms` (round 1) | the thread shares core 3 with the server, because Linux 6.2 and later keep it on the cores of the thread that made it; a test reads this. `monoio-sqpoll` stands for monoio and compio |
| smol's buffer sizes (rounds 1, 3 and 4), busy polling and quick acknowledgement | the rounds set them on the client's socket. The client here is the load generator. No trial |
| TCP_NODELAY off (round 1; smol also rounds 3 and 4) | A20 measures it for smol, tokio and glommio, T1 as part of `smol-final`. No trial |
| `event_interval` 256 on compio, `coop_taskrun` on monoio, 7 us of spinning on glommio | T1 has them as finals. No trial |
| the allocator, and settings that changed nothing in latency | left out for cost |

2. **Trials**, 25, stage `rounds`: base and twin of each runtime as in T1, and 15 settings, each alone:

| runtime | round 1 | round 2 | round 3 | round 4 |
|---|---|---|---|---|
| glommio | `glommio-preempt1ms` | `glommio-spin10` | `glommio-spin32` | in T1: 7 us |
| monoio | `monoio-legacy`, `monoio-sqpoll` | in T1: the base, as only the timer changed | `monoio-defer` | `monoio-entries4096`; in T1: `coop_taskrun` |
| compio | `compio-ei1`; in T1: 256 | in T1: 256 | `compio-ei512` | `compio-ei153` |
| smol | `smol-threads4` | the base, as only the pin changed | in T1 and A20: TCP_NODELAY off | no setting that this server has |
| tokio | `tokio-ct`, `tokio-workers4`, `tokio-ei255` | `tokio-ct` | `tokio-gqi127` | `tokio-gqi127`, as one worker is the base |

   The rounds are counted as in `feedback-rounds.md`. In the rounds a setting often stood on top of others (the pin, the timer). Those others are the base here, so "alone" is the same server.
   A number from T1 is shown as T1's own ratio to T1's base, never beside a rate of this round as if both came from one run.
3. **Pairs**, 15: each setting over the base of its runtime. Holm within host and workload. No setting is compared with another, and no runtime with another.
4. **Runs.** `echo64r` and `echo4kr`, one launch each, two hosts a launch, 20 runs a trial. Host type, server core, generator and the search for the highest rate with p99 at most 1 ms as in T0. As in T0 there is **no latency
   curve**, no ladder and no burst. So this round says nothing about latency under load, and no trial has TCP_NODELAY off, for which A17 asks a curve.
5. **Rule for a win**, that of T1 with 20 runs: 20 usable runs a side, Holm p under 0.05, and the low end above 1.05 and above the twin floor, on both hosts. The floor is this round's own, from its five twins. A14, A17 (small wins)
   and A18 hold. A setting is **slower** when the base wins over it by the same rule. CPU figures are read at the highest step each run passed, because there is no point at 90%.
6. **What each outcome would mean**, said before the data:

| outcome | what may be said |
|---|---|
| a setting wins | It raised this server's highest rate on one core. It was found after the search, so it is a lead for a new test and no new final |
| a setting is slower | It lowered this server's highest rate |
| neither | "Could not tell", with the ratio and interval. It is not "no effect". With the interval inside 0.95 to 1.05 on both hosts, "within 5%" may be said |
| nothing moves, in any round | "No setting tested here moved throughput by more than this test can see". This is what we expect for most of them, and it is reported in the same place as a win would be |
| the workloads disagree | each is reported alone |

   For `tokio-workers4`, `smol-threads4` and `monoio-sqpoll` the extra threads share one core. The result says what they cost there, and nothing about more cores.
7. **Money.** The limit is $10 a launch, $20 for both. The estimate, at 40 s a run and $0.714 an hour for each host, is about $16 for both. It is inside the rule that Ahmed gave on 2026-12-23: no question for a run under
   $50, and $300 for the whole article.
8. **Commit.** The code has its own reviewed pull request: the stage, the trials file, the pairs, and tests that the settings arrive. The servers, the generator and the search do not change. The launched commit is tagged
   `launch/tput-rounds` and compared with `main`, as in A19. It is launched after the hosts of A20 have ended.

## Amendment A22: rt2 beside the five runtimes, asleep and awake, and tick to order (2026-12-23, written before any run of it on a benchmark host)
Chosen by the agent that builds `rt2` and the coordinating agent on 2026-12-23. Ahmed asked for `rt2` to be shown beside the other five in latency and throughput, and has not reviewed this page.

**What `rt2` is, and why it needs its own round.** `rt2` is this study's own runtime: one thread, made for trading programs. By default it never sleeps: it asks the kernel for news again and again
and so uses its whole core, also when nothing happens. The five others sleep by default. A runtime that never sleeps saves the time of waking up, so `rt2` against the defaults alone would measure mostly that choice. This round therefore has two
comparisons, and any text that uses one shows the other: **awake against awake**, and **asleep against asleep** (`rt2-park`, which sleeps as the others do).
`rt2` was written after the results of the other five were known, by the people who run this study, and it does less than they do. Any text that uses the results says so.

**What was seen before this page.** Laptop figures of `rt2` and of the five in the same tests, from a machine that was doing other work. They are no result. They did decide which parts of `rt2` were worked on.

1. **Stages.** Four launches, each with its own floor and its own tests. No figure of one is compared with a figure of another, of the comparison (cmp) or of T1.

| launch | workloads | hosts | passes | trials | runs | limit |
|---|---|---|---|---|---|---|
| `ROUND=rt2 RT2_STAGE=latency` | `spawn`, `wake`, `timer1ms`, `echo64` as in cmp | 3 x c7i.2xlarge | ordinary and quiet, as in cmp | 22 (20 until the second addition of 2026-12-24) | 15 | $16.90 ($16 until then; point 8) |
| `ROUND=rt2 RT2_STAGE=t2o` | `t2o-steady`, `t2o-burst` (point 3) | 3 x c7i.2xlarge | the same two | 21 | 20 | $8 |
| `ROUND=tput TPUT_STAGE=rt2`, `echo64r` | as in T1, with its curve and ladder | 2 x c7i.4xlarge | one, as T1 | 15 | 20 | $12.50 |
| the same, `echo4kr` | as in T1 | 2 x c7i.4xlarge | one | 15 | 20 | $12.50 |

   A run measures 10 s after 1 s of warm-up, and `timer1ms` 30 s, as in cmp. cmp had 30 runs; 15 are taken here for cost, and that makes "could not tell" more likely for small gaps.
2. **Trials.** The defaults (`-base`) and tuned setups (`-final`) of the five are the lines of cmp, and in throughput those of T1, except smol's tuned setup (below). The others:

| trial | what it is | who keeps a core awake |
|---|---|---|
| `rt2-base` | `rt2` as it comes, on core 3 as the tuned setups (corrected on 2026-12-24, before any run: tokio's tuned setup is not pinned; point 5, "The pin") | the runtime, always |
| `rt2-park` | `rt2` with `idle: park` | nobody |
| `rt2-noahead`, `rt2-park-noahead` | (Added on 2026-12-24, before any run of A22: these two trials.) `rt2-base` and `rt2-park` with `read_ahead` off, so they read one message per call as the five others and the plain loop do. Both in tick to order, `rt2-noahead` alone in throughput. In the latency stage neither at first, and both since the second addition of 2026-12-24 (before any run), which corrects a wrong sentence about `echo64`. Point 5 says why | the runtime, always; nobody |
| `tokio-worker` | tokio's final, with the measured code on its worker thread and not on the main thread | nobody |
| `tokio-awake` | the same, and a task that never lets the worker sleep | a task of the harness, always |
| `smol-pin` | smol's tuned setup without the part that turns TCP_NODELAY off: pinned to core 3 | nobody |
| `smol-awake`, `compio-awake` | `smol-pin`, compio's tuned setup, each with such a task | a task of the harness, always |
| `glommio-awake` | pinned, `spin_before_park_us` 1,000,000 | the runtime, a setting of its own |
| monoio awake | **does not exist**: it has no setting for it, and the harness's task works on it for one timer workload only | |
| `busypoll` | a plain loop without a runtime, printed as the floor, in no pair | the loop, always |
| `tokio-aa`, `rt2-aa` (throughput: `-twin`) | a second copy of `tokio-base` and of `rt2-base`, for the noise floor | as their base |

   - **The harness's task is a poor way to keep two of them awake.** A10 measured it on smol: better on `timer1ms`, and worse than smol's own sleeping setup on `spawn`, `wake` and `echo64`. compio looks at its sockets once every 256 turns in its tuned
     setup when a task is always ready, as the harness's task is (wording made exact on 2026-12-24). On a laptop it could not keep up with the ticks of point 3 (point 5 says what may be the cause), so there is no `compio-awake` in tick to order. A win over one of these trials alone therefore says little, and point 5 does not count it.
   - `glommio-final` spins for 7 us before it sleeps. It is counted with the sleeping trials, and the tables say "at times".
   - In throughput the servers of tokio, smol, monoio and compio have no setting that keeps them awake, so `glommio-awake` is the only awake trial beside `rt2`. At its highest rate a server hardly sleeps anyway; the choice shows in the
     latency at low load, on the curve. `tokio-final` is left out there, because on one core it is `tokio-base` (A13 point 5). There is no null server, to keep the cost down.
     - Correction, 2026-12-28, after the results were read: this is wrong for compio. Its throughput server takes `spinner_us` (`src/tput/echo_tpc.rs`), and with `"forever"` it stays awake. No throughput trial used it, so compio had no awake trial there though one was possible. The text above is left as it was.
   - **TCP_NODELAY is on in every trial of all four launches**, for the defaults, the tuned setups, the awake trials and `rt2`, on both ends of the connection. A20 showed why this has to be the same for all: in its runs of 2026-12-23,
     turning the setting off alone gave tokio, smol and glommio 2.0 to 2.5 times the throughput in `echo64r` and 1.5 to 1.7 times in `echo4kr`, with a p99 of about 10 ms in bursts where the defaults had about 4 ms (the 10 ms is the spacing of the bursts: see the result of A20, point 4). Fewer TCP segments were shown in bursts only.
     A trial with it off beside one with it on would measure the setting and not the runtime.
     smol's tuned setup of cmp and T1 (`smol-final`) turns it off, so it is not in this round. `smol-pin` stands for it, and the figures of `smol-final` from cmp and T1 are not put beside `rt2`. The four other tuned setups never changed the setting.
     `scripts/rt2_trials.py` refuses to write a trial with the setting off.
   - **Not measured: all of them with the setting off.** It would take six more trials in each throughput launch and bring the four limits above $50. So this round says nothing about how `rt2` compares there.
   - `rt2` reads all that waits on a socket with one call (`read_ahead`, on by default) and answers each message with a write of its own. It does not group replies. The five others read one message per call here,
     so where messages wait this can be the whole of a lead: see the addition of 2026-12-24 in point 5.
3. **Tick to order.** A mock exchange inside the test sends 64-byte price ticks over TCP on the same machine; the program reads each tick, updates a small book, and answers about one tick in seven with a 64-byte order on a second connection. The
   time runs from just before the exchange hands the tick to the kernel until it has read the whole order. The exchange works out every order beforehand and compares every byte, so a lost, wrong or extra order fails the run.
   - `t2o-steady`: a tick every 100 us. `t2o-burst`: 32 ticks at once every 3.2 ms, the same number a second. The schedule never waits for the program, so a slow program waits in its own figures.
   - Every runtime gets the same ticks, the same decision code and the same socket options. (Added on 2026-12-24, before any run: the harness's task that keeps `tokio-awake` and `smol-awake` awake had its bookkeeping, a clock read, a store and a notify per tick, inside the
     timed path of these two trials alone. A task that never ends does not use it, so it is gone from the path: every trial pays one load of a flag per tick. The task's own turns are another matter: see the third fact under "Not given to the five" in point 5.)
   - The exchange thread never sleeps. It has CPU 2 for itself, and all threads of the program are kept off that CPU, as if the exchange were another machine. The program's pinned trials are on CPU 3. In the ordinary pass unpinned threads may still land on
     the second half of the exchange's core (CPU 6).
   - The exchange records how late it sent its ticks. If the median over the runs of its p99 is above 10 us for a trial in one pass on one host, that trial has no result there.
   - **What it is not:** no real exchange, no encryption, no WebSocket, one feed and one order connection, loopback without a network card. The figure is not what a program would see against an exchange.
4. **Pairs**, 43 in the latency stage (22 until the second addition of 2026-12-24) and 41 in tick to order: `rt2-base` over the awake trials, `tokio-worker`, the five tuned setups and the five defaults; `rt2-park` over `tokio-worker`, the five tuned setups and `rt2-base`. In throughput 26: `rt2-base` over
   `glommio-awake`, the four tuned setups, and the five bases; `rt2-park` over the four tuned setups, `tokio-base` and `rt2-base`. In the latency stage, in tick to order and in throughput
   `rt2-noahead` stands over every trial that `rt2-base` stands over (15, 14 and 10 of these pairs), and in the latency stage and in tick to order `rt2-park-noahead` over every trial that `rt2-park` stands over except `rt2-base` (6 each). The two are in no pair with each other, `rt2-base` or `rt2-park`. The five others are not compared with each other: cmp and T1 did that.
5. **Rule for a win.** Latency and tick to order: the test, the margin of 10% and the tie rule of cmp and A7 on p99, Holm over all pairs and workloads of one pass on one host, and "ranked" only when all three hosts agree and the gap is beyond the noise floor. The
   floor is the larger one of the two A/A pairs of that host, pass and workload. An A/A pair that is itself BETTER or WORSE ranks nothing there. Throughput: the rule of T1 with 20 runs, on both hosts, with the larger of the two twin floors; A14, A17 and A18 hold.
   **`rt2` is called ahead of a runtime in a test only when it is ranked over every trial of that runtime there that it is paired with**, asleep or awake: `rt2-base` over all of them, `rt2-park` over the tuned setup (for tokio `tokio-worker` too).
   Otherwise the text names the single pair. p50, p99.9 and CPU time are printed and not tested. In tick to order a run has about 14,000 orders, too few for a p99.9, so none is printed.

   (Added on 2026-12-24, before any run of A22: the trials `rt2-noahead` and `rt2-park-noahead`, their pairs, and this rule.) `rt2` reads everything that waits on a socket with one call (`read_ahead`, on by default). The five other runtimes read one message
   per call in this harness; each has a buffered reader, and the harness does not use it. Counted in `t2o-burst` with strace, 11,968 ticks in 374 bursts: `rt2-base` and `rt2-park` made 375 reads of ticks that brought data; `rt2` with `read_ahead` off, tokio, smol, glommio, monoio and
   compio made one per tick. The plain loop (`busypoll`) reads one message per call too, so in `t2o-burst` `rt2-base` can print under that floor. So in `t2o-burst` and in throughput a lead of `rt2` may be the read buffer and not the runtime, and no trial of this page separated the two. In `t2o-steady` it can show too, when a trial wakes late and finds two ticks waiting. ~~`spawn`, `wake`, `timer1ms` and
   `echo64` are not affected: no message waits behind another one there.~~

   **Correction of 2026-12-24, before any run of A22: the sentence struck out above was wrong for `echo64`.** No message waits behind another one there, but `read_ahead` saves a second kind of call. With it, a 64-byte read comes back short of the room
   that was offered, so `rt2` knows that the socket is empty and does not read again before the kernel reports data. A runtime that reads into a buffer of exactly 64 bytes cannot know that, and makes one more read, which fails, before it waits. In `echo64` that
   read is inside the timed round trip. Counted with strace on 2026-12-24, in two separate counts, in a Linux container, in short runs with both ends of the connection in the traced process; calls were counted, no time was measured:

   | `echo64` | socket reads per round trip | of these failed | the second count: round trips, reads, failed |
   |---|---|---|---|
   | `rt2-base` | 2 | 0 | 1,442; 2,886; 2 |
   | `rt2-park` | 2 | 0 | 1,021; 2,043; 1 |
   | `rt2-base` with `read_ahead` off | 4 | 2 | 962; 3,849; 1,925 |
   | `rt2-park` with `read_ahead` off | 4 | 2 | 719; 2,876; 1,438 |
   | `tokio-worker` | 4 | 2 | 722; 2,887; 1,443 |
   | `smol-pin` (the first count: smol without a pin) | 4 | 2 | 476; 1,906; 953 |
   | `glommio-final` | 4 | 2 | 407; 1,627; 813 |

   monoio and compio read through io_uring and make no read call at all, so this count says nothing about them. So a part of a lead of `rt2` over tokio, smol or glommio in `echo64` can be `read_ahead` and not the runtime; how much time the two calls take was not measured.
   `spawn`, `wake` and `timer1ms` are not affected, and this was counted too and not taken on trust: in 12 runs (`rt2-base` and `rt2-park`, each with `read_ahead` on and off, in each of the three) `rt2` opened no socket and read no socket, eventfd or timerfd.
   `rt2-park` is woken by writes to an eventfd and by a timerfd, which epoll reports and nothing reads, and `read_ahead` acts in the read of a TCP stream only.
   - **The rule in tick to order**, `t2o-steady` and `t2o-burst`. A pair of `rt2-base` over a trial of another runtime counts as ahead (ranked, a win) only if `rt2-noahead` over the same trial is ranked ahead there too, by the rule above (all hosts, beyond the floor). A pair of `rt2-park`
     needs `rt2-park-noahead` in the same way. Each setup has its own twin: a trial that never sleeps does not vouch for a sleeping one.
   - **The rule in throughput**, `echo64r` and `echo4kr`. `rt2-base` needs `rt2-noahead`, ahead on both hosts. `rt2-park` is never called ahead of a trial of another runtime: it reads ahead, and this stage has no parked `rt2` without it, to keep the cost down. Its pairs are printed with
     their ratios and count in no summary.
   - If the first pair is ahead and that of its twin is not, the lead cannot be told from the read buffer: the line of the first pair says so, and it is no win. If the pair of the twin has no result (a late exchange, too few runs) or no floor, the first pair is not ahead either, and its line, or for a
     floor the floor printed with it, says why. The scorers apply all this themselves. `rt2-park` over `rt2-base` is not touched, because both read ahead.
   - **The rule in the latency stage**, `echo64` only (added with the correction of 2026-12-24, before any run). `rt2-noahead` and `rt2-park-noahead` are in the latency stage too, with the pairs they have in tick to order and those with `compio-awake`, and `echo64` has the rule of tick
     to order: `rt2-base` needs `rt2-noahead`, `rt2-park` needs `rt2-park-noahead`, ranked on all three hosts and beyond the floor. It is asked against every other runtime, monoio and compio too, though the count above shows nothing for them. A host runs every trial in every
     workload, so the two trials run `spawn`, `wake` and `timer1ms` as well: their pairs there are printed and tested and are in the Holm family, and they decide nothing about `rt2-base` and `rt2-park`.
   - **The pin.** In the latency and tick-to-order stages the trials of `rt2` are pinned to core 3 and the five defaults are not, and the tables say so. In throughput the harness puts every server on core 3, the defaults too, and the tables say that.
     (Correction of 2026-12-24, before any run: tokio's tuned setup is not pinned either. `tokio-final`, `tokio-worker` and `tokio-awake` have no pin in their settings, while the four other tuned setups and the awake trials of smol, glommio and compio are on core 3, of smol only the measured thread. The table of point 2 said that `rt2-base` is
     "on core 3 as the tuned setups", which is wrong for tokio. The harness's setting that pins tokio puts its worker on the first CPU it may use and not on core 3, and no trial has it. The line over each table now names every trial without a pin that a trial of `rt2` is paired
     with, read from the trials file.)
   - **Not given to the five** (added on 2026-12-24, before any run of A22, after a review of the harness with one question: what does `rt2` have by default in these workloads that another runtime could have by a setting or a type of its own, and was not given?). Where that is so,
     a lead of `rt2` is a lead of the setting. This round has no room for the trials that would settle it, so such a lead **cannot be claimed**: the scorers print the figures and the test as for any pair, and where `rt2` would otherwise be ranked or called ahead, the row says "not ahead" with the reason, in the verdict column and in the
     last one. A loss or a tie of `rt2` stays what it is. `scripts/round2_verdict.py` holds the list (`NOT_GIVEN`), the throughput scorer uses the same one, and a test compares the list with this table.

     | workloads | trials | what the trial was not given |
     |---|---|---|
     | `timer1ms` | `tokio-` (every trial of tokio) | a timer that does not round (tokio rounds the deadline of a sleep up to the next whole millisecond of its driver's clock, and no trial of tokio has the harness's timerfd setting) |
     | `spawn`, `echo64`, `echo64r`, `echo4kr` | `smol-` (every trial of smol) | a LocalExecutor for the tasks it spawns (the child task in spawn, the echo server in echo64 and the connections in echo64r and echo4kr run on smol's own executor thread and not on the thread that spawns them) |
     | `wake`, `timer1ms`, `echo64`, `t2o-steady`, `t2o-burst` | `smol-awake` | a way to stay awake that takes an event on every turn (with the harness's task smol polls the measured code once per 200 turns, so a socket, a timer or a wake that is ready waits up to 200 turns) |
     | `spawn`, `timer1ms`, `echo64` | `compio-awake` | a way to stay awake other than the harness's task (with that task and event_interval 256 compio looks at sockets and timers once per 256 turns, and in spawn the p99 of its tuned setup was 4.17 and 4.23 us with the task against 0.26 us without it in the exploratory runs of A10; a wake from another thread it takes after every task) |

     In words. The statements about code here and in the rows were checked against the code of the harness and of the runtimes at the versions of `Cargo.lock`, and the figures against the runs named with them, after the second review and before any run (2026-12-24); the main errors
     of the first wording are named at the end.
     The timer: tokio rounds the deadline of a sleep up to the next whole millisecond of its driver's clock, so by that alone a sleep of 1 ms ends up to 1 ms late, and `rt2` does not round a deadline. The harness has a timerfd setting for tokio, used in an earlier screening and in no
     trial here. `monoio-base` rounds in the same way; monoio got the harness's timerfd in `monoio-final`, so it has no row, and a lead over `monoio-base` in `timer1ms` is to be read with that rounding in mind.
     The thread: smol's `spawn` puts the child task and the echo server on smol's own executor thread and not on the thread that spawns them, in every trial of smol; `smol-awake` has a LocalExecutor, but for the harness's task alone. In the latency stage that thread is not pinned, not
     in `smol-pin` or `smol-awake` either. In throughput it is on core 3 like the rest of the server, and the connections run on it and not on the thread that accepts them. `rt2`, glommio, monoio and compio run all of these on the thread that spawns them. tokio's default and its tuned
     setup have a split like smol's (the thread of `block_on` and a worker); in the latency and tick-to-order stages tokio got `tokio-worker`, which runs the measured code on the worker. Throughput has no such trial: `tokio-base` accepts on one thread and runs the connections on its one
     worker, as smol does. It has no row there, because tokio's one-thread setting was run on the same throughput server in A23, as `tokio-ct` (`current_thread`: accept and connections on one thread), and stayed within the 5% that this study asks for (the report says "could not
     tell"): its ratio over `tokio-base` was 1.008 (1.005 to 1.011) on both hosts in `echo64r`, and 0.991 (0.978 to 1.000) and 0.994 (0.988 to 0.999) in `echo4kr` (runs art2-rtput-1798086019-73881 and art2-rtput-1798086029-74038). For smol there is no such figure: the throughput server always runs smol's connections with `smol::spawn` and has no setting for a LocalExecutor.
     Awake: the task that keeps `smol-awake` and `compio-awake` awake is always ready to run. With it smol's executor runs 200 tasks between two polls of the measured code (the number is fixed in async-executor), so a socket, a timer or a wake that is ready waits up to 200 turns; that
     holds in `spawn` too, which the row of smol already covers. compio runs up to 256 turns of its task loop, its `event_interval` in the tuned setup, before it looks at its sockets and timers, and it takes a wake from another thread after every task, so `wake` is not in its row. `spawn` is in it for another reason:
     there the harness's task costs compio, whatever the cause: in the exploratory runs of A10 (art2-rnext-1798015336-53530, two hosts, medians of 10 runs) the p99 of its tuned setup in `spawn` was 4.17 and 4.23 us with the task and 0.26 us without it, and nothing else differs between the two trials (compio's default, without the task, had 4.04 and 4.12 us there).
     So an event can wait for the rest of a batch in `smol-awake` in the five workloads of its row and in `compio-awake` in `timer1ms` and `echo64`, by the harness's task together with the batch of the runtime. That is late against a runtime that looks on every turn, and not
     necessarily against the sleeping trial: point 2 has the result of A10 that the task made smol better in `timer1ms`. "It could not keep up with the ticks" in point 2 may come from that setting of compio: no trials file has the harness's task with a smaller one. Without the harness's
     task compio goes to its driver as soon as no task is ready, so this is a matter of `compio-awake` and not of `compio-final`. Their sleeping trials are not in these two rows. `tokio-awake` and `glommio-awake` look on every turn.
     The threads and the numbers of turns are from reading the code; no run of the harness counted them. The second review of this change counted turns with a small program on the locked versions: for a wake from another thread, compio 0 turns in 2,000 wakes and smol's LocalExecutor
     up to 198; for a 1 ms timer that is due, compio up to 256 and smol up to 199.
     Three more differences, stated as facts and in no rule. No trial of this round runs tokio with its `current_thread` flavor (`tokio-worker` has the placement of one thread and keeps the multi-thread scheduler; for throughput see A23 above). `rt2` reuses the slots of its tasks: in
     `spawn`, where one small task lives at a time, it allocates nothing after the first, and it does allocate when more tasks live than ever before or when a future or an output is over 256 bytes; the five allocate every task with the system allocator (this round builds without
     mimalloc). This round has no trial that would show a direction for these two. The exploratory runs of A10 (art2-rnext-1797715736-55138, two hosts, medians of 10 runs) had `current_thread` beside the setting of `tokio-worker`: its p99 was lower in `wake` (3.67 and 4.17 us against
     4.58 and 4.82) and in `echo64` (4.53 and 4.61 us against 5.17 and 5.39) and higher in `spawn` (490 and 504 ns against 342 and 355). In `wake` tokio's default and its tuned setup, which are trials of this round, had a lower p99 than both (3.30 and 3.28 us; 3.26 and 3.69), so in `wake` this round has trials of tokio that had a lower p99 than `current_thread`. In `echo64` `current_thread` had the lowest p99 of all trials of tokio in that run, so a lead over
     tokio in `echo64` is a lead over its multi-thread scheduler and not over the setting of tokio that had the lowest p99 there, and the text says so where it reports one; the line over the verdict tables of `echo64` and over `RT2.md` says it too, with these figures (`PERCENTILES.md`, the table of percentiles by trial, and the p99 charts beside it have no such line). For the pairs of the latency stage with the harness's task
     that have no bar, the two runs of A10 named in this point (art2-rnext-1798015336-53530 for compio, art2-rnext-1797715736-55138 for tokio) give its p99 against that of the same setting without the task: higher for compio in `wake` (4.81 and 4.62 us against 4.31 and 4.51) and for tokio in `echo64` (5.80 and 5.95 us against 5.17 and 5.39) and in `spawn` (348 and 364 ns against 342
     and 355), lower for tokio in `wake` (1.40 and 1.46 us against 4.58 and 4.82). In tick to order `tokio-awake` has the task and no bar too, and there is no such figure: the runs of A10 had no such workload. What `rt2` gains by not allocating was not measured. The third is older than this round: on each of its turns the harness's task makes and drops an event listener (`Spinner::run` in `src/w2.rs`), a heap allocation, which a task that
     never ends does not use. That is work of `tokio-awake`, `smol-awake` and `compio-awake` beside their measured code, which `rt2-base` does not have; its effect on their figures was not measured.
     The main things that the first wording of 2026-12-24 had wrong or too wide: the row of tokio said that its sleep "rounds up to a whole millisecond", where it is the deadline that is rounded; the row of compio named `wake` and "wakes" (compio-runtime 0.6.3 looks at the tasks that another thread has woken after every task it runs) and did not name `spawn`; the row of smol said "a LocalExecutor" without "for the tasks it spawns", and
     "another thread than the measured code", which does not fit throughput; smol's own thread was called "not pinned" without the stage; the two awake trials were called late "by the harness and not by the runtime"; "none of it was measured", although A10 had timed the harness's task on
     smol (point 2); and the first two facts were said to "lean towards `rt2`, in `spawn` most", which the figures of A10 above do not show.
     Four statements in the paragraph that begins "Three more differences" were made exact after the third review of 2026-12-24, before any run, and the sentence on tick to order was added: the line on `current_thread` was said to stand over "every table of `echo64`"; the figures of compio in `wake` were said to be in "the same runs" as those of tokio; the pairs with the harness's task that have no bar were named without the stage; and of tokio in `wake` it read "so nothing is missing there", which is more than the runs of A10 show. No row, rule, count or figure changed.
     **What a lead of `rt2` can still say, by runtime**, fixed here before any run so that the text follows it. Of the pairs of `rt2-base` and `rt2-park`, 69 of 88 can still count in the latency stage (`spawn` 17 of 22, `wake` 21, `timer1ms` 14, `echo64` 17), 40 of 42 in tick to order and 16 of the
     20 of `rt2-base` in throughput: 125 of 150. Six of the 150 are pairs of `rt2` with itself; against the five runtimes it is 119 of 144. (The first wording had `spawn` 18 and `wake` 20, with the same sums: the correction takes `wake` out of the row of compio and puts `spawn` in.) Where the read-ahead rule holds, a pair also needs its twin.

     | runtime | a lead of `rt2` can be claimed | and cannot |
     |---|---|---|
     | tokio | in `spawn`, `wake`, `echo64` and both tick-to-order workloads, against its awake trial, `tokio-worker`, its tuned setup and its default; in throughput against its default | in `timer1ms`, against any trial |
     | glommio | in every workload, awake and asleep, throughput too | |
     | monoio | in every workload, throughput too (in `timer1ms` over `monoio-base` with its rounding said beside it); it has no awake trial, so asleep only | |
     | compio | in `wake` awake and asleep; in tick to order and in throughput, where it has no awake trial; in `spawn`, `timer1ms` and `echo64` against its sleeping trials | awake against awake in `spawn`, `timer1ms` and `echo64` |
     | smol | in `wake`, `timer1ms` and both tick-to-order workloads against `smol-pin` and `smol-base` | in `spawn`, `echo64`, `echo64r` and `echo4kr` against any trial; awake against awake anywhere |

     By the rule above `rt2` is called ahead of a runtime in a test only when it is ranked over every trial of that runtime it is paired with there. Where one of these trials cannot be claimed, the text names the pairs that can and says which one is missing, and does not say "ahead of" the runtime.
     In throughput `rt2-park` is never called ahead, as before.
   - **The old numbers.** Tick to order had 19 trials and 21 pairs, now 21 and 41; each throughput launch had 14 trials and 16 pairs, now 15 and 26. The latency stage had 20 trials and 22 pairs, 88 tests in a pass on a host, and has 22 and 43, 172 tests, since the second addition. Holm goes over all of them, so the pairs that were there before have a slightly harder test. The estimates were $4.97 and twice $9.55,
     $35.49 for all four launches; point 8 has the new ones. The four limits were the same after the first addition; the second one raises the limit of the latency stage (point 8).
6. **CPU time is part of every result.** Each table names who keeps a core awake and how many cores the trial used. A win of an awake trial over a sleeping one is always written with both CPU figures, and never as "faster" alone.
7. **What each outcome would mean**, said before the data:

| outcome | what may be said |
|---|---|
| `rt2-base` ranked over every trial of a runtime, one of them awake | At the same price, a core that never rests, `rt2` had the lower p99 in that test |
| `rt2-base` ranked over sleeping trials only | It buys latency with a core. That is a choice any runtime could offer, and not a better runtime |
| `rt2-park` ranked over a sleeping trial | `rt2` had the lower p99 in that test without spending more on waiting; the CPU figures show whether it is so |
| `rt2` loses, or ties | It is printed in the same table and the same place as a win would be, with the change that could fix it, if one is known. A fix is a new version and needs a new run |
| the passes disagree | both are reported, and the ordinary pass is the one a reader without a tuned machine would get |

8. **Money.** The limits are $16.90, $8 and twice $12.50, **$49.90 for all four**. The launcher's estimates of the measuring time are $12.57, $5.50 and twice $10.23, $38.53 together, with builds and pauses to be added. A launch that fails is not
   repeated when that would take the four above $50.
   (Changed on 2026-12-24, before any run: the limit of the latency stage was $16 and its estimate $11.42, $49 and $37.38 for all four. The two trials added to it take 64 minutes more of measuring on each host, and the limit sets the time at which a host ends itself: 806 minutes at $16.
   A run takes about 2 s more than its nominal time (1.94 s on average over 1,159 runs of an earlier launch of this harness, from the times of its files), which the estimate leaves out: 704 minutes of measuring and about 85 of these for 2,640 runs, with the build and the reboot about 800.
   At $16.90 a host ends itself after 852 minutes, which leaves about 50. Tick to order keeps $8: 308 minutes of measuring and about 54 of these for 1,680 runs, of 403.)
9. **Commit.** The code has its own pull requests: `rt2`, tick to order, and the stages with their trials files, written by `scripts/rt2_trials.py`. The launched commit is tagged `launch/rt2` and compared with `main`, as in A19. All four launches are from one commit.
   A change to `rt2` after the first launch does not enter this round. Its fast path for a child that is awaited at once skips the run queue, so no `spawn` sample of an earlier `rt2` is used or pooled with these. (Added on 2026-12-24, before any run: with `rt2`'s share of 128 calls a poll, one `spawn` sample in 129 goes through the run queue and not through the fast path. That is under 1% of the samples, so a p99 hardly shows it and a p99.9 does.)

## Amendment A24: two versions of rt2 on the same host (2026-12-25, written before any run of it)
The author has not reviewed this amendment yet.

**Why.** After the runs of A22 `rt2` got fixes for hangs and faults (pull requests 190, 191 and 193). The fixes add work, so the published figures belong to the old version only. This round times both versions on the same hosts.
**Until it is scored, no figure of the new version is published.** It changes no result of A22.

| version | commit | what it is |
|---|---|---|
| `before` | `8c8cde509d3de4ac7f505274a06b114e4f01c8b9` | tag `launch/rt2`, the version that A22 measured |
| `after` | `1f58bf1f477089da2b80eb07c912f00220896111` | `main` on 2026-12-25, with the fixes |

**Hypothesis:** no change beyond noise in any scored cell.

**What was known before this page.** The results of A22, for the old version, with its spread between runs. For the new one only counted instructions (point 7), and no time from a benchmark host.

1. **The two binaries.** Each host builds both from the commits above, with the same Rust version, features and flags, in one source path. The new version is built from its named commit too, and not from the commit that is launched, so a later change to `src/` cannot change what is measured.
   The two commits stand in `scripts/before_after_build.sh`; no setting changes them, and the launcher refuses a commit that is not on `main`. Between them `src/` differs only in `src/rt2/` and in a doc test of `src/lib.rs`: the harness is the same. `Cargo.toml` and `Cargo.lock` differ too: they add packages for tests, examples and features that this build does not turn on, and change the version of no package that was there.
   The launcher refuses commits that are not the two in the table above. The compiler is Rust 1.88.0, as in A22; another one is a deviation.
   Every record names the commit and the sha256 of the binary that made it. A host ends without a result when the two binaries are equal, or when a binary is not the one it built.
2. **Trials.** All are `rt2` on core 3.

| trial | settings | mode |
|---|---|---|
| `before-direct`, `after-direct` | `pin_core` 3 | spinning, reads its sockets directly (the default) |
| `after-direct-aa` | the same | the new version a second time, for the noise floor |
| `before-epoll`, `after-epoll` | and `direct_sockets` 0 | spinning, with epoll |
| `before-park`, `after-park` | and `idle: park` | sleeps, with epoll |
| throughput: `before-spin`, `after-spin` | `pin_core` 3 | spinning; with 64 connections the server uses epoll, so these are not called direct |
| throughput: `before-park`, `after-park` | and `idle: park` | sleeps, with epoll |

3. **Stages.** The tests, their lengths and the ladder are the registered ones.

| launch | workloads | hosts | passes | trials | runs | limit |
|---|---|---|---|---|---|---|
| `ROUND=rt2 RT2_STAGE=main` | `spawn`, `wake`, `timer1ms`, `echo64`, `t2o-steady`, `t2o-burst` | 3 x c7i.2xlarge | ordinary and quiet | 7 | 12 | $6.25 |
| `ROUND=tput TPUT_STAGE=main` | `echo64r` | 2 x c7i.4xlarge | one | 4 | 20 | $3.75 |

   Each repeat is a block with every cell once, in an order that is shuffled per host, so both versions meet the same state of the machine. That is 1,008 runs a host in the first stage and 80 in the second.
   The two passes of a host use the same order, so they are not two independent shuffles.
4. **Scored cells.** For each pair of versions, after / before.
   - First stage, 67 cells: p50 and p99 of the six tests in both passes for the three pairs. The p99 of `t2o-steady` with parking in the ordinary pass is printed without a verdict, because in A22 its spread between runs was about as large as the figure.
   - **Four more cells count in one direction only:** spinning `wake` in the ordinary pass (p50 and p99, `direct` and `epoll`). When the rule of point 5 calls a slowdown there, it is a slowdown like any other, with the same limits. Otherwise the cell is "not judged", never "no slowdown" or "faster", and its figure is given.
     - `direct`, p50: in A22 the runs of `rt2`'s spinning trial fell into two groups, 8 of 90 near 190 ns and the others 733 to 935 ns, a spread of 43%. `direct`, p99: a spread of 25%.
     - What the rule finds there, with 36 pairs drawn from A22's two copies of one binary in three ways and a slowdown added:

       | added | 5% | 10% | 15% | 20% | 30% |
       |---|---|---|---|---|---|
       | p50 | 3 to 18% | 44 to 66% | 89 to 100% | 98 to 100% | 99 to 100% |
       | p99 | 3 to 9% | 11 to 23% | 64 to 96% | 89 to 100% | 97 to 100% |

       So a slowdown of about 15 to 20% would be found, and one near the limits (5% and 10%) mostly not. With nothing added the rule called a slowdown in at most 2% of the draws.
     - The second copy takes no result away in these cells. In A22 the two copies were 1.0% apart in the p50 and 5.0% in the p99; in the same draws they were over 5% apart in at most 2% (p50) and in 11 to 50% (p99). A slowdown still has to be larger than their difference.
     - `epoll` has no second copy. A22 did not measure it spinning in this pass; it is taken to be as noisy as `direct`, which is an assumption.
   - **How this list changed, before any run.** An earlier draft scored 71 cells in both directions. A later one printed these four without any verdict and scored 67, for a reason that was given for all four and is true only for the p99 of `direct`. Both rested on the data of A22, on the old version only. `wake` is scored in both directions in the quiet pass, and with parking in both passes.
   - Second stage, 18 cells: for the two pairs the peak (`mst1ms`), and p50 and p99 at `idle` and at the fixed rates `ladder1` to `ladder3`.
   - **Printed without a verdict:** `burst`, `c25`, `c50`, `c75` and `c90`, because their rate is a share of each run's own peak. At `burst` each version would get half of its own peak, so two versions with different peaks get different loads and their latencies cannot be compared. `ladder4` too: it is close to the peak, and its spread was over 60% on one host.
5. **The figure and the rule.** The two runs of a repeat are paired. The figure of a cell is the median of after / before over all pairs of all hosts, with a 95% bootstrap interval, resampled within hosts, and the same interval corrected for all cells of its stage that can be called a slowdown (Bonferroni: 71 and 18). The four cells that count in one direction are in the 71 as if they counted in both, so with them the rule is no looser than the draft with 71.
   A cell is a **slowdown** when all of these hold: it is more than 2% slower (for the peak: more than 2% lower); the corrected interval excludes no change; it is larger than the difference between the two copies in the same cell, where there is a copy; and every host points the same way.
   "Faster" is the same rule the other way round. The 2% is there because two copies of one binary differed by up to 1.7% in tick to order and 2.4% at the fixed rates and `idle` in A22.

| result | what follows |
|---|---|
| no slowdown in any cell, and every scored cell has a result | the new version may be published with its own figures and the sentence "no slowdown larger than X was found" for each test, beside the three costs of point 7. The same place names every cell that was not judged (spinning `wake` in the ordinary pass, and the p99 of `t2o-steady` with parking there) with its after / before and the corrected interval |
| a slowdown up to 5%, and in a p99 up to 10%, and every scored cell has a result | it is published as a cost of the fixes, beside the same sentences for the other tests and the same figures of the cells that were not judged |
| a slowdown above 5% in a p50 or in the peak, or above 10% in a p99 | nothing of the new version is published, also when another cell has no result. The cause is looked for and fixed, and this round is run again |
| a scored cell without a result, and no slowdown above these limits | nothing of the new version is published, because that cell can hide more than the limits. The last line is NO RESULT and names the cell, and any slowdown that was found |
| faster | reported as a difference and not as a speed-up, because none was planned |

   **X** is the worst "left open" of the scored cells of a test: the largest slowdown that the corrected interval does not exclude, rounded up to 0.1%. A test is here one pass, one workload (in the second stage one point) and one figure. The scorer prints the sentence for each, with the pairs it speaks of. It is not "could see", the smallest slowdown that the rule finds four times in five, which can be far smaller.
   Times are kept in whole steps, 1 ns up to 2047 ns and at most 0.1% above. In `spawn`, with 43 ns and 57 ns in A22, one step is 2.3% and 1.8%. So "left open" is one step more than the end of the interval, and "could see" is a whole number of steps above 2%: 2.3% and 3.5% there. The peak has no such step.
   A cell has no result when the two copies differ by more than 5% in it (not in the four cells that count in one direction), when the ticks were sent late by A22's rule, when a point is invalid, when requests at a point were lost, when the server could not keep up with a point, or when the peak is only a lower bound or no rate passed. "No slowdown" is not said of the whole run while a scored cell has no result.
   *Written on 2026-12-25 at 17:28Z, after the launch. The files of the second stage, which it is about, had been collected at 16:13Z. Both stages were scored at 18:34Z. It was reworded and merged after the score, and it changes no rule:* A18 holds here too, as it did in the scorer of the launched commit. A point that reached under 99% of its rate because of the server is valid and counts. A cell is without a result because "the server could not keep up with a point" only when its p50 or p99 could not be measured at all.
   Only the naming is new: since this change the scorer gives the number of such runs, in the cell and in the sentence for the test. The run was scored without that. None of its 640 judged points was short of its rate.
   *Corrected on 2026-12-25, after the score:* the pull requests that changed `src/rt2` between the two commits of this round are 172, 178, 184, 187, 189, 190 and 193, and not 190, 191 and 193 as "Why" says. 191 changes no source.
   The whole run has no result when a version, host, repeat or test is missing or doubled, a measurement is short (in the second stage a point under 4 s or 1,000 echoes), a record names another commit, binary or setting, or the versions were not mixed: on each host `before` has to come first in 20 to 80% of the pairs. The scorer is `scripts/rt2_before_after.py`.
6. **What it can and cannot find.** Worked out from the runs of `rt2` in A22. A22 has no trial that spins with epoll outside the throughput stage, so for that pair the figures are those of the spinning default. The smallest slowdown found four times in five in one cell, for a mean:
   0.3 to 3.1% in `spawn`, `timer1ms` and `echo64`, but 7% in the p99 of `timer1ms` with parking in the quiet pass; in `wake` 1.5 to 5% in the quiet pass and, with parking, 4 to 7% in the ordinary one; 2 to 4% in tick to order, but 6 to 9% in the p99 of `t2o-steady`; about 1% for the peak, 0.4 to 2.5% at the fixed rates, and at `idle` 2 to 3% in the p50 and about 11% in the p99.
   Two things make it larger: the correction for many cells, about 1.45 times, and the median, which needs about 1.25 times the difference that a mean needs. The scorer prints the figure of this run for each cell. With both, some scored cells cannot find a slowdown as small as the limit that stops the publication, for example the p50 of spinning `wake` in the quiet pass: about 7% against 5%. There "no slowdown" means only: none larger than X of point 5.
   - **A cost far below this is likely and stays unseen.** Some 30 instructions are about 10 ns, against about 3 us for an echo. The round can rule out a slowdown of a few percent; it cannot show that the cost is zero.
   - Two builds also place their code differently in memory, which alone can move a figure. The two copies are one binary, so they do not show this.
7. **Three costs that are counted and not timed.** No registered test reaches them, and no test is added. They were counted in instructions, new version against old: **31 more for each idle turn while an accept waits in direct mode, 125 more for each accept, and 43 more for each `block_on`**.
   Any text about the new version gives them as counted and says that they were not timed.
8. **Money.** The limits are $6.25 and $3.75, **$10 for both**. The launcher's estimates of the measuring time are $4.30 and $2.73, $7.03 together, without builds, pauses and the reboot. A host ends itself after 315 minutes in the first stage and 141 in the second.

## Amendment A25: `rt2` beside every rival at its best known setting (2026-12-25, 19:40Z, written before any run of it)
No run of this stage has happened when this is written. Ahmed asked whether `rt2` is faster than all five runtimes, tuned ones included, and has not reviewed this text.

**Changed on 2026-12-25, later the same day and still before any run of the stage.** The points below are the text as changed. What changed, and why:
- **Trials.** Out: `smol-awake`. In, each in all four tests: `smol-spin`, `smol-spin-helper`, `compio-spin` and `compio-spin-op`. The harness's task let an event wait for up to 200 turns of smol and 256 of compio, so neither could be kept awake fairly. The new settings take events on every turn or nearly so.
  In trial runs on shared machines, which support no claim, neither way for compio was best in all four tests: `compio-spin` was lower in `spawn` and `echo64`, `compio-spin-op` in `wake` and `timer1ms`. smol's own turns were faster in `spawn`, and in `wake` on some machines, while its helper thread and not the loop took the events. So both ways run for both.
- **No bar is left.** `rt2-base` could not be AHEAD of smol, nor of all five, in `timer1ms`; now it can, and it has more trials to be ahead of.
- **Size.** 27 trials and 59 pairs, and the limit is $18.50 and no longer $16.90 (point 1).
- **The scorer holds the 27 names itself** (point 3). Before, a trial taken out of the trials file would not have been missed.
- The rule for the four outcomes is unchanged.

**Added on 2026-12-26, before any run of the stage.** No rule below is changed by it.
- **The version of `rt2`** is the one of the commit that the run is built from. It has the cheaper `spawn` of #209, which was in none of the runs named below.
- **smol's helper threads start early, and that makes smol faster in `spawn` and `wake`.** We start them before the measured thread is pinned, so that they stay off its core. In the sleeping trials this changes who waits for events in `spawn` and `wake`: `async-io` did for over 99% of the run in 67 of 70 runs with the early start and in 32 of 70 without.
  In trials on five shared machines it moved the median p50 by -1 to -21% in `spawn` and -15 to +4% in `wake`, and p99 by -20 to +1% and -16 to +1%. Its p50 was slower in one case, `wake` on one machine (+4%). In `timer1ms` and `echo64` the holder is the same and p50 moved by about 2% at most. The early start stays, for `smol-pin` and `smol-local` too: a rival gets what helps it.
- **What a run is given.** Every run writes to one output path, as in A27, point 9, so the trial's name and the repeat are in no argument. Two things still differ in length from trial to trial: the name of the runtime, and the settings in `ARL_KNOBS` and `ARL_SMOL_PIN_CORE`, which are what makes the trial.
  A27 shows that the length of an argument alone can move `wake` on some processors. The two copies of a trial have the same settings, so the noise floor does not show such an effect, and it is not measured here.
- **Two checks more.** They were written before any data of this stage and can only refuse a run or end it, never change an outcome.
  *One launch.* Each host writes the id of its launch and its own number into `env.txt` before its first run. When the hosts do not all have the same id, when one has none, or when a host's records are in the folder of another one, the scorer stops with exit code 2 and gives no decision. Point 5 forbids pooling two launches; until now nothing checked it.
  *An end before the deadline.* 300 s before its deadline a host has to be done: a run starts only if it is over by then even when it hangs. The first run without that time ends the sweep with exit code 8, and the host sends what it has and shuts down. Such a host is not a finished one, as a host that is cut off was not one before, so the scorer gets no report from it.
  At the expected pace of 887 minutes that leaves about 38 of the 45 minutes to spare.

**Added later on 2026-12-26, after a review of the code and before any run of the stage.** The rule for the four outcomes, the trials, the pairs and the number of runs stay as they are.
- **`smol-spin` can change its state in the middle of a run, and that stays so.** When the measured core stands still for some 10 ms, smol's helper thread `async-io` takes over the events, and in `spawn` and `wake` nothing makes it let go before the end of the run.
  In trial runs on four shared machines with one stop of 30 ms, all such runs in `spawn` had a p50 of 130 to 363 ns, against 1,752 to 2,585 ns without a stop. Their p99 was lower too on each machine, by the median. In `wake` the p50 was far lower on three machines and a little higher on the fourth.
  A change that takes the events back was written, tried and taken out again. Without any stop it made `smol-spin` slower on AMD machines, by more than two copies of the old program differ: on one, p99 in `wake` was 10.4% higher, where the copy was 2.2% higher. Taking the events back less often, every 131,072 or 1,048,576 turns and not every 8,192, did not cure that. The Intel machines, the kind this stage runs on, showed no such loss on the whole. The condition for keeping the change was set before the trials and did not leave AMD out. All of this was on shared machines and supports no claim.
  So the program is the one from before the review, and the report lists the p50 of each run of `smol-spin` in `spawn`, where such a run stands out. No run is left out for it and no outcome uses the list.
- **A run that hangs is stopped 15 s after its planned end**, and no longer after 60; 5 s more if it ignores the signal. This holds for this stage only. The 38 minutes to spare then cover about 150 runs that hang on a host, where they covered about 38.
- **The summary names what is thin.** A row now says which of its trials have fewer good runs than planned, on which host and in which pass. No outcome changes by it.
- **Two binaries on one host** stop the scorer with exit code 2 and no decision. Point 1 asks for one binary; until now the scorer compared the commit only.
- **A third launch takes `SEED=7` or more.** Each launch uses three seeds, so the second one takes 4, 5 and 6. The launcher refuses 0 to 3 only and does not know of an earlier second launch, so whoever starts a third one has to see to it.
- **`rt2-park` in `timer1ms`.** The trial of tokio with a fine timer that `rt2-park` meets there, `tokio-worker-tfd`, is not pinned, and `rt2-park` is. So a lead of `rt2-park` over tokio in `timer1ms` is not claimed as one over tokio's best setting. No trial is added for it.
- **What the early start of smol's threads was compared with.** The figures above, -1 to -21% in `spawn` for example, are for the same program with and without that step. They are no gain over the code before this work: that started the threads before the pin too, but did not keep them off the pinned core.

**Why.** A22 cannot answer that. In `timer1ms` every trial of tokio had a timer that rounds to a whole millisecond, smol had no LocalExecutor in `spawn` and `echo64`, and no trial had tokio's `current_thread` flavor. `rt2` was pinned to core 3 and `tokio-awake` was not. A22 gives no reading over both passes either.
This stage gives the rivals these settings and fixes that reading.

**What was known before this page.** These figures did shape the choice of trials.
- A10 (two hosts, exploratory): tokio with a timerfd, on its worker and kept awake for 1 ms had a p99 of 4.9 us in `timer1ms` on both hosts. `current_thread` had 4.53 and 4.61 us in `echo64` against 5.17 and 5.39 for the setting of `tokio-worker`. The harness's task made smol better in `timer1ms` only.
- A22 (three hosts, `rt2` at `8c8cde50`), p99 on host 0 in the quiet pass: `rt2-base` had 0.06 us in `spawn`, 0.90 in `wake`, 0.34 in `timer1ms` and 3.96 in `echo64`. Over `tokio-awake` in `wake` its ratio was 0.684 to 0.747 in the quiet pass, ranked, and 0.777 to 0.869 in the ordinary one, not separated.
  `rt2-park` was ranked WORSE than `smol-pin` in `wake` in the quiet pass (1.179 to 1.240). So `rt2-park` may well be BEHIND again, and `rt2-base` LEVEL in `wake`.
- Never run beside `rt2`: the trials marked "new" below, tokio with a timerfd, and monoio kept awake.

1. **Stage.** `ROUND=rt2 RT2_STAGE=rivals`: 3 x c7i.2xlarge, 15 runs, the ordinary and the quiet pass, and `spawn`, `wake`, `timer1ms` and `echo64` with the times of A22. That is 2,790 runs and 46,890 s of measuring on each host.
   **Money.** The limit is $18.50 and the expected cost about $15.84. The deadline by which a host shuts itself down sets the limit, not the measuring time: a host ends itself after 90% of the time that the limit buys.
   At the pace of A22's latency stage (2.21 s a run above its warmup and measuring, 179 s a host outside the passes) this stage needs about 887 minutes a host. $16.90 gives 852, so the hosts would be cut off; $18.50 gives 932, about 45 to spare.
   **All trials, those of the rivals too, come from one binary of one commit, in both passes**, and the scorer refuses anything else. No figure is put beside one of A10 or A22.
   **Old and new figures of smol do not mix.** smol's helper threads could run on the measured core before; from this commit on they are kept off it. So `smol-pin` here is not the `smol-pin` of A22.
2. **Trials.** TCP_NODELAY is on in all of them. "Pinned" is core 3. There are 27. The five at the end run `timer1ms` only (`# only:` lines in the trials file), and there they are in no pair, table or test of another workload.

| trial | what it is | pinned | stays awake |
|---|---|---|---|
| `tokio-base`, `tokio-aa` | tokio's default, and its copy for the noise floor | no | no |
| `tokio-worker` | as in A22: one worker, the measured code on it | no | no |
| `tokio-awake` | the same with the harness's task, as in A22 | no | yes |
| `tokio-awake-pin` | new: `tokio-awake`, pinned | yes | yes |
| `tokio-ct` | new: `current_thread` | yes | no |
| `tokio-ct-awake` | new: the same with the harness's task | yes | yes |
| `smol-pin` | as in A22, with the helper threads off the core | yes | no |
| `smol-local` | new: the same with a LocalExecutor for the tasks it spawns | yes | no |
| `smol-spin` | new: `smol-local` in a loop of the harness that never sleeps and takes events on every turn | yes | yes |
| `smol-spin-helper` | new: the same loop, while smol's helper thread takes the events | yes | yes |
| `glommio-final`, `glommio-awake` | as in A22 | yes | at times (7 us); yes |
| `monoio-final`, `compio-final` | as in A22 | yes | no |
| `compio-spin` | new: `compio-final` in a loop of the harness that never sleeps and takes events on every turn | yes | yes |
| `compio-spin-op` | new: `compio-final` in its own loop, kept awake by an operation of the harness that is always done | yes | yes |
| `rt2-base`, `rt2-aa`, `rt2-noahead` | as in A22 | yes | yes |
| `rt2-park`, `rt2-park-noahead` | as in A22 | yes | no |
| `tokio-worker-tfd` | `tokio-worker` with the harness's timerfd | no | no |
| `tokio-awake-tfd` | `tokio-awake` with it | no | yes |
| `tokio-awake-pin-tfd`, `tokio-ct-awake-tfd` | `tokio-awake-pin` and `tokio-ct-awake` with it | yes | yes |
| `monoio-awake` | `monoio-final` with the harness's task for 1 ms after each wake | yes | yes |

   - **`tokio-ct` and `tokio-ct-awake` (and its `-tfd` twin) are pinned**, because a rival gets every setting that `rt2` gets.
   - `tokio-ct-awake` is not awake all the time in `wake`: in trial runs on shared machines (48 runs) its thread slept in 0 to 13% of the samples, against 99.8% or more without the task. The cause is not known.
   - **Pairs.** `rt2-base` over every trial of another runtime except `tokio-aa`. `rt2-park` over the tuned trials that may sleep, and over `rt2-base`; not over `tokio-base`, as in A22. `rt2-noahead` and `rt2-park-noahead` over the same trials of other runtimes as their twins. That is 21, 9, 21 and 8, 59 in all.
     A pass on a host has 200 comparisons: 47 pairs in each of `spawn`, `wake` and `echo64`, and 59 in `timer1ms`. With 15 runs a side the smallest p of the test is 1/20,001, and 200 times that is 0.01, so a pair can still be ranked. A pair without figures leaves the family, as in A22, so there can be fewer than 200.
   - **Cut, for cost.** The defaults of smol, glommio, monoio and compio, and `tokio-final`: A22 has them beside `rt2`, and this stage is about the tuned ones. `busypoll`: it is a plain loop and no rival. `smol-awake` and `compio-awake`: the four new trials take their place. So this stage alone does not speak of those four defaults.
3. **The rule, over both passes.** The test, the 10% margin, Holm over all pairs of a pass on a host, the noise floor (the larger of the two A/A pairs) and the read-ahead rule for `echo64` are those of A22, point 5. The scorer (`scripts/round2_verdict.py --a25`) then gives one outcome for each runtime and test:

| outcome | when |
|---|---|
| BEHIND | `rt2` is ranked WORSE on all three hosts over a trial of the runtime, in one pass or both. The pass is named |
| NO RESULT | not BEHIND, and for one of its trials a host, a pass, a cell, a pair or the floor is missing, or the lead cannot be claimed (point 4). It is never called level |
| LEVEL | neither of these, and over one of its trials `rt2` is not ranked in at least one pass. So is a lead in `echo64` that `rt2` does not have without `read_ahead` |
| AHEAD | ranked BETTER on all three hosts, in both passes, over **every** trial of that runtime in that test |

   "Ahead of all five" in a test needs AHEAD of each. `rt2-base` and `rt2-park` have their own outcomes, and one is not used for the other. A loss is printed in the same table and the same place as a lead.
   An AHEAD of `rt2-base` over a runtime without an awake trial there says that the lead costs a core; points 6 and 7 of A22 hold for the CPU figures and the wording.
   **A trial that failed as a whole** (no good run on any host) makes its runtime NO RESULT in that test, for each trial of `rt2` that is asked against it, and is never read as a lead. `rt2-park` is in no pair with a trial that stays awake, so a failure of `smol-spin-helper`, for example, leaves its row for smol as it is.
   **The scorer holds the 27 names and the five scopes of point 2 itself.** When the trials file has others, or the records of a pass on a host do, one too many or one too few, it stops with exit code 2 and gives no decision. The records are the rows and the list of planned runs that the sweep writes before its first run.
   So a trial that was planned and failed is NO RESULT, and one that was never planned stops the scoring.
4. **What still cannot be given.** The scorer has the same rows, and a test compares them. No lead is barred.

| workloads | runtime or trial | what is missing | a lead of `rt2-base` |
|---|---|---|---|
| `spawn`, `wake`, `echo64` | `monoio` | it has no setting for it, and the harness's task runs on it for a timer workload only | over sleeping trials only |

   - compio: neither way of staying awake was its best in all four tests, so a lead over compio is one over both. Its setting `sqpoll_idle_ms` is refused beside them, because the two were never tested together, so no trial has it.
     `compio-spin-op` also pays for one more task run, submission and completion on every turn.
   - smol: each look for events costs it several calls to the kernel. That is smol's own code and no setting that is held back here.
   - The rivals still read one message per call and allocate every task they spawn, as in A22.
5. **A change after this.** Another commit, trial, pair or rule needs a dated note here before the run. A launch that fails is started again from the same commit with all its trials; runs of two launches are not pooled.
   The three hosts of the first launch shuffle their runs with the seeds 1, 2 and 3. A later launch takes `SEED=4` or more, so that no host repeats an order; the launcher refuses a smaller one.

## Amendment A26: two throughput options of rt2, beside the same two of every runtime (2026-12-25 19:32Z, written before any run of it)
The author has not reviewed this amendment yet. No run of this round has happened.

**Why.** With TCP_NODELAY on in every trial, `rt2` measured 1.04 to 1.28 times the highest rate of the tuned runtimes on `echo64r` (A22, which did not count all of these as leads). `smol-final`, which turns it off, reached about 2.5 times `smol-base` (T1, A20). This round asks what `rt2` reaches with the same setting, and with joined writes. Both are options of the test's servers, which set TCP_NODELAY unless a trial turns it off. No default of `rt2` changes.

**What was known before this page**, so the round is exploratory and changes no earlier verdict: T1, A20, A22, A23, the throughput stage of A24, and the floor run (`floor-profile.md`). In A20 TCP_NODELAY off gave smol, tokio and glommio 2.0 to 2.5 times their rate on `echo64r`,
and a p99 at `burst-common` of about 10 ms against about 4. In the floor run `tokio-buffered` reached about 3 times `rt2-base`, and 6 of its 20 searches on one host were ended by the load generator. Nothing was known about `rt2` with either option.

1. **Trials**, 16, stage `options`, one binary with the features `mini-knob,rt2,floor`:

| runtime | TCP_NODELAY off | joined writes | settings of both |
|---|---|---|---|
| rt2 | `rt2-nagle`, `rt2-nagle-noahead` | `rt2-buffered` | `pin_core` 3; `-noahead` also `read_ahead` false |
| smol | `smol-final`, `smol-final-twin` | `smol-buffered` | `pin_core` 3 |
| tokio | `tokio-nagle` | `tokio-joined` | `multi_thread`, `event_interval` 255 |
| glommio | `glommio-nagle` | `glommio-buffered` | none |
| monoio | `monoio-nagle` | `monoio-buffered` | `driver` legacy (epoll) |
| compio | `compio-nagle` | `compio-buffered` | `event_interval` 256, `pin_core` 3 |

   With `rt2-base` and `rt2-twin` (`pin_core` 3, TCP_NODELAY on) that is 16. Joined writes: the server answers all whole messages that one read found with one write, with TCP_NODELAY on. All six such servers have the same hand-written loop. `tokio-joined` stands in place of the floor run's `tokio-buffered`, which copies each message twice.
   Each rival has the settings of its highest rate so far (T1, A20, A23).
2. **What is left out.** The rivals' trials with neither option, for cost. A20 measured what TCP_NODELAY off gives and costs smol, tokio and glommio; **for monoio and compio its cost is not measured**, here or there. Both options together are not tried.
3. **Runs.** `echo64r`, 2 x c7i.4xlarge, 20 runs a trial. Search, curve, ladder and generator as in T1, and `burst-common` as in A20.
4. **Pairs**, 30: `rt2-nagle`, `rt2-nagle-noahead` and `rt2-buffered` over each of the ten rival trials. Holm over 30 on each host; a pair that is missing still counts.
   **Ahead** is the rule of T1: 20 usable runs a side, Holm p under 0.05, and the low end above 1.05 and above the twin floor, on both hosts. The floor is the larger one of `rt2-twin` over `rt2-base` and `smol-final-twin` over `smol-final`.
   `rt2` takes several messages in one read and the rivals' `-nagle` servers do not, so a lead of `rt2-nagle` over any trial counts only where `rt2-nagle-noahead` has it too. A rival's lead needs no such control.
   **A lead over smol is printed and not claimed**, by point 5 of A22: smol's connections run on its own executor thread, without a LocalExecutor. "Competitive" is no lead and may be said.
5. **Like against like:** `rt2-nagle` over each rival's trial with TCP_NODELAY off, and `rt2-buffered` over each rival's joined writes. Ahead, behind (the same bar the other way) or level.
6. **Best against best.** `rt2` is ahead of a rival only when one named option of `rt2` is ahead of both options of that rival on both hosts. It is behind when one option of the rival is ahead of both options of `rt2` on both hosts. Otherwise level. No "better option" is picked from the data.
   - **Competitive with smol:** the median ratio of `rt2-nagle` over `smol-final`, or of `rt2-buffered` over `smol-buffered`, is 0.95 or more on both hosts. Each is said for its option alone, with the interval beside it.
   - **NO RESULT, never level:** a host, a trial or the floor is missing, a trial has under 20 usable runs, or a search was capped. For a search that the generator ended, point 10 holds; the floor run shows that it can happen with joined writes.
   - Level means that neither side cleared the bar. It does not mean equal.
7. **What an option costs.** p50 and p99 of `rt2-nagle` and `rt2-buffered` beside `rt2-base` at `ladder1` to `ladder3` and at `burst-common`. `ladder4` is close to the peak and is left out, as in A24. An option **trades latency for rate** when a p99 is worse than that of `rt2-base` by more than the latency floor, at any of these points on either host.
   That floor is how far `rt2-twin` and `rt2-base` are apart in the p99 at the same point on the same host, with the interval, built like the floor of the rate. A point with under 20 valid runs has no result. With requests lost the p99 is a lower bound: it can be worse, and never "no worse". The sentence stands beside every rate of that option.
8. **What it cannot say.** Tick to order always has TCP_NODELAY on, so this round cannot say what the option costs an order. It says nothing about more than one core or other message sizes.
   - The settings of the rivals were chosen with neither option on, so another setting may be better with joined writes. monoio's joined server exists on epoll only and its ring was not tried. `rt2` was not tuned for the options either.
   - The cost of point 7 holds for steady loads from `ladder1` up and for that burst. A few messages close together on a quiet connection are not measured. The p99.9 at `burst-common`, in the curve of each host, shows the longest waits.
   - The binary has the feature `floor`, which that of A22 did not have, so rates are compared inside this round only.
   - `rt2` is the one of the commit that the run is built from. It has the cheaper `spawn` of #209 (added 2026-12-25 23:15Z, before any run of this round), which was in none of the runs named above.
9. **Money.** The estimate is $12.00 to $12.10, the limit $14. That is 95 s a run and 8.4 hours a host. The scorer is `scripts/tput_verdict.py --options`.
   The first version said $11.40 to $11.70, from 92 s a run. In the stored runs a full run with that burst took 86 to 96 s, and joined writes should take about 97 s. The limit leaves each host 529 minutes, which is enough up to about 98 s a run.
10. **A search that the generator ended** (changed 2026-12-25 20:15Z, before any run of this round). The first version of this page gave NO RESULT to every pair of a trial with one such search.
    That would probably have lost the answer on joined writes, for a limit of the generator and not of a server. Such a search still says something: the server held the rate that is recorded, so its own limit is at least that. The recorded rate now counts as the value, in one direction only:
    - **In a trial of `rt2`** it can only understate `rt2`. "Ahead" and "competitive" stay possible; "behind", "level" and "not competitive" are NO RESULT.
    - **In a trial of a rival** it can only understate the rival. "Behind" and "not competitive" stay possible; "ahead", "level" and "competitive" are NO RESULT.
    - **On both sides** the pair is NO RESULT. The searches of both hosts count together, so one on each side on different hosts is also NO RESULT.
    - Each cell gives the number of such searches, and says "at least" or "at most" for its ratio.

    Checked against the statistics: with a lower value in a trial of `rt2`, its median, the ratio and both ends of the bootstrap interval can only fall or stay; with one in a rival's trial they can only rise or stay. The p does not follow the median. It tests the mean of the logarithms, two-sided, so a few very low bounds can give a small p in the wrong direction while the median still leads.
    The stricter reading holds: when the mean points to a side that cannot lead by the list above, the p of that pair is 1. It also stands as 1 in the Holm correction, so it makes no other pair easier.
    For a lead of `rt2-nagle`, a bound in `rt2-nagle-noahead` can only understate the control: a lead that the control has counts, and one that it does not have is NO RESULT.
    A bound in `rt2-base`, `smol-final` or one of their twins still leaves no floor, because a floor from it could be too low, and then nothing has a result. A capped search, a dropped run and a missing run void what they voided before.
11. **Runs that are missing** (added 2026-12-25 23:05Z, after a review of the scorer and before any run of this round).
    - **The floor.** `rt2-base`, `smol-final` and their twins need as many usable runs as every other trial. With fewer there is no floor, and nothing has a result. Before, 5 were enough for them.
    - **A host that its deadline cut off** (`exit=143` in its `status.txt`) is scored on the rounds that all 16 trials have finished, and there must be at least 18 of the 20. Every trial then needs a usable run in each of those rounds, where points 4, 6 and 7 say 20. What the cut round measured counts nowhere. The other host keeps its 20.
    - Any other missing run counts as before: its trial is a run short, and its pairs have no result. A run that failed in a finished round is one of these, also on a host that was cut off.
    - A host ends itself after a round in which one of the four floor trials had no good run, because the answer is lost then.
    - A record without its settings or its round is refused.
12. **Two readings of one pair.** "Behind" needs an interval wholly under 1/1.05 = 0.952 and "competitive" a ratio of 0.95 or more, so a pair between the two can be both. Then both are said.
13. **Order of the runs.** Host 0 has seed 1 and host 1 seed 2. A repeat takes a seed of 3 or more, so that no order comes twice.

## Amendment A27: the round of A24 again, for a newer `rt2` (2026-12-25, 22:55Z, written after A24 was scored and before any run of this round; changed 2026-12-26 after a review, still before any run)
The author has not reviewed this amendment yet.

**Why.** A24 was scored on 2026-12-25 at 18:34Z and allows no figure of the newer `rt2`. The author's comparisons use the newer version, so they need a round that clears it. `rt2` has changed again since, so this round times the newest version and not the one of A24.
**Until this round is scored, no figure of the new version is published.** It changes no result of A22 or A24, and the data of A24 is not pooled with it.

| version | commit | what it is |
|---|---|---|
| `before` | `8c8cde509d3de4ac7f505274a06b114e4f01c8b9` | tag `launch/rt2`, the version that A22 measured, as in A24 |
| `after` | `651e47476fb3d801a3ea7bbe63f6edbe854849d1` | `main` with pull request 209, the newest version |

`before` is the version of A22 and not the one before 209. So the round judges everything that changed in `rt2` between the two: pull requests 172, 178, 184, 187, 189, 190, 193, 199, 203 and 209. It does not say what 209 alone does.

**What was known before this page: all of A24.** Its last line was NO RESULT.
- Two of its 85 scored cells had no result: the p50 and the p99 of spinning `wake`, `direct`, in the quiet pass. The two copies of one binary differed by 28.7% and 19.5% there, over the limit of 5%.
  In the p50 the second copy was the slower one in 34 of 36 pairs. That is a lasting difference and not spread, so more repeats would confirm it and not remove it.
- **One cell was close to stopping everything:** the p50 of spinning `wake`, `epoll`, in the ordinary pass was +14.3%, slower on all three hosts and in 26 of 36 pairs. It counts in one direction only and was "not judged", because its corrected interval, 0.973 to 1.267, still held no change.
  Called a slowdown it is over the limit of 5%, and then nothing is published. A24's pairs of this cell, drawn again 400 times and judged by the same rule, gave a slowdown over 5% in 36% of the draws with 12 repeats and in 68% with 24, and "not judged" in the others. With the difference taken out it was 0% with both.
  So if that difference is real and stays, the likelier end of this round is that nothing is published. The cell has no second copy to compare with, and nothing below explains it.
- Nine cells were a slowdown, all of them a p99 and all under the limit of 10%: `spawn` in both passes for all three pairs (3.7 to 9.8%), and `timer1ms` spinning (2.5 and 3.0% in the ordinary pass, 3.6% for `direct` in the quiet one).
- Four things were changed because of A24's result: the version (point 2), the 24 repeats of `wake` (point 3), the output path (point 9) and the launch of `wake` before the others (point 10). So this is a second look at the same cells with a changed version, and not an independent repeat.

**Hypothesis:** no slowdown above the limits of A24 in any scored cell, and in the p99 of `spawn` a smaller one than A24 found, or none.

1. **What stays.** The rules, the scored cells, the four cells that count in one direction, the 71 and 18 cells of the correction, the limits, the table of what follows, the trials, the tests and their lengths, the hosts, the seeds and the compiler are those of A24, points 1 to 6, with its corrections. Nothing was made easier after its result was read. A24's shares of what the one-way rule finds were worked out for 36 pairs and do not hold for the 72 here.
   The seeds are the same and the order of the runs is not: `wake` is run apart from the other tests (point 10), so other runs come before each run than in A24.
   Where A24's table says that the cause is fixed "and this round is run again", the fixed version gets an amendment of its own. Point 5 is about data that fails its checks and about nothing else.
   The commands are those of A24, `ROUND=rt2 RT2_STAGE=main` and `ROUND=tput TPUT_STAGE=main`, the first of them twice with other `WORKLOADS` (point 10). They now run this round and no longer that of A24.
2. **What is new in the version.** After the `after` of A24 `rt2` got pull requests 199, 203 and 209. 199 and 203 count more calls towards the 128 that a task may make in one poll. 209 makes the drop of a task's handle cheaper, for a task that was awaited and for one that nobody waits for. Instructions of one spawn, from `scripts/spawn_counts/count.py`:

   | | `before` | `after` of A24 | with 209 |
   |---|---|---|---|
   | a task that is awaited, as in `spawn` | 513.6 | 517.6 | 502.6 |
   | a task whose handle is dropped at once (no registered test) | 402.0 | 402.4 | 391.4 |

   These are counted and not timed. Branch misses on x86 were not measured. Any text about the new version gives both, beside the three costs of A24, point 7. Those three were counted on the `after` of A24 and not again.
   That the 4 instructions more made the p99 of `spawn` slower was not shown.
3. **24 repeats of `wake`, in both passes,** and 12 of the other five tests. All 24 are blocks that hold only `wake`, on hosts that run nothing else (point 10), so each run but the first of each pass follows another `wake` run (corrected 2026-12-26, before any run: there are two passes). Such a block has 7 runs and one of A24 had 42, so its pairs are closer together, and the 24 blocks cover a shorter time. That is 336 runs of `wake` a host, and 840 of the other five tests on each host of theirs.
   They narrow the interval. They do not promise that the two copies agree, because the reason for the 28.7% is not known. When a cell has no result again, nothing is published, as in A24.
   What they can find, from the spread of A24 in the quiet pass and without the difference of the two copies ("could see"; A24, point 6, said about 7% for the p50):

   | `wake`, quiet pass | 12 repeats | 24 repeats | limit |
   |---|---|---|---|
   | p50, `direct` | 16.0% | 11.1% | 5% |
   | p50, `epoll` | 14.7% | 10.2% | 5% |
   | p99, `direct` | 15.9% | 11.0% | 10% |
   | p99, `epoll` | 12.6% | 8.8% | 10% |

   So with that spread 24 repeats do not reach the limit of 5%, and a slowdown between 5% and about 11% can be missed. The report gives "could see" and "left open" for each cell from its own data.
   All 24 count in one figure. No repeat is left out and none is added after a look at the data.
4. **The harness.** A24 says that `src/` differs only in `src/rt2/` and in a doc test. That does not hold for this pair. Pull requests 192 and 205 also changed `src/main.rs` and `src/tput/`: code behind the features `floor` and `floor-count`, which this build does not turn on, and how the servers of monoio, glommio and compio are stopped, which no trial here runs. The source of the tests and of the `rt2` server is the same. Their machine code was not compared: each binary is optimised as a whole, so it can differ.
   The new commit also has three more programs in `src/bin/`, which are built and not run. `Cargo.lock` gets more packages and changes the version of none that was there.
5. **All data counts, whatever comes out.** Each of the three launches is made once. One is made again only when its data does not pass A24's checks (a host or a run is missing, for example), then as a whole, by the same command and with a dated line here, and the first data is kept and named.
6. **Scoring.** `scripts/rt2_before_after.py --amendment A27`. It refuses the data of A24 there, and data of this round without that option. It takes the three launches by name, each with its own tests; one with other tests is refused. A24's own data gives the same report as before without it, byte for byte.
   Four checks of the data are new, and each can only refuse: the versions must be mixed in repeats 13 to 24 of `wake` as well, by the same 20 to 80% (a fair shuffle misses that on one of the three hosts in about 0.1% of the rounds; both passes of a host run in the same order); the hosts of each launch must be of that one launch; a search of the throughput stage must have steps; and its peak must be the rate of one that passed.
   One fault is corrected towards this page: a change of exactly 5%, 10% or 2% was counted as above that limit, by the rounding of the computer (55 over 50 gives a little more than 1.1). It now counts as at the limit, which is not above it.
   The three launches may be of different checkouts, which differ in `docs/` only: the launcher refuses the second and the third otherwise. Which runs were scored is said beside the result.
7. **Not done: other orders of the functions.** A comparison of `spawn` and `timer1ms` over several placements of the same code was considered as an explanation. It is left out, because it needs another linker on the hosts, which was not tried there. So a slowdown in this round can be placement, and it counts all the same. A gain can be placement too, and placement can hide a slowdown.
8. **Money.** The limits are $2.17, $5.46 and $3.97, **$11.60 together**, for `wake`, the other latency tests and the throughput. The launcher takes no higher one. They are for one launch of each: a second one by point 5 costs up to $1.95, $4.91 or $3.57 more. The launcher's estimates of the measuring time are $1.10, $3.75 and $2.73, $7.58 together, without builds, pauses and the reboots.
   With the builds a host is expected to need about 79, 245 and 120 minutes, and it ends itself after 109, 275 and 150. The launcher refuses a plan of this round that leaves fewer than 30 minutes, because a host that is cut off loses the launch. These are the smallest limits in whole cents that leave them. In A24 the slowest hosts took 278 and 112 minutes, and its $3.75 for the throughput left 21.
   *Changed on 2026-12-26, before any run:* until then the limits were $7.50 and $4, $11.50 for two launches. A launch of its own for `wake` builds both versions once more and keeps its own 30 minutes, on three hosts.
9. **One output path for every run** (added 2026-12-26, a change from A24). The program gets the path of its record as an argument. In A24 that path held the trial's name and the repeat, so its length was not the same for the two copies of one binary, nor for `before` and `after`. Now every run writes to one path, `results/rt2-main/run.out`, and the file goes to its place after a good run.
   - **What was seen.** One binary (`651e4747`, spinning `wake`) was started with paths of different lengths on 20 shared machines of GitHub, 540 shuffled blocks. 55 against 56 bytes made no difference, and neither did 57 against 58. Between 56 and 57 there is a step. The p50 with 58 bytes over that with 55, by processor:

   | processor | machines | p50, 58 / 55 bytes |
   |---|---|---|
   | Xeon 6975P-C | 5 | 0.895 |
   | Xeon 8573C | 4 | 1.022 |
   | Xeon 6973P-C | 1 | 1.021 |
   | AMD EPYC | 10 | 1.000 |

   - **What it does not show.** None of these machines is of the type of this round, and none was more than 3% slower with the longer path. In A24's quiet pass the paths of `after-direct` had 55 and 56 bytes and those of its second copy 58 and 59, and the second copy was the slower one by 28.7%. That the path caused it is not shown. The change takes away one known unlike thing between the runs and no more, so the two copies can still differ.
   - **What is left.** The path of the program itself is one byte longer for `before` than for `after` (43 and 42 bytes). In the same trial, one build under both names had a pooled p50 ratio of 1.000 (0.978 to 1.011 by machine). Its p99 differed on some machines (by machine since 2026-12-26, before any run; until then only the three EPYC 9V74 were given here, pooled):

     | processor | machines | p99, longer name / shorter | higher / lower, of 27 blocks |
     |---|---|---|---|
     | AMD EPYC 9V74 | one of three | 1.125 | 27 / 0 |
     | AMD EPYC 9V74 | the other two | 1.000, 1.004 | 13 / 7, 16 / 8 |
     | AMD EPYC 7763 | two of five | 0.956, 0.990 | 4 / 17, 3 / 16 |
     | AMD EPYC 7763 | the other three | 1.000 on each | 9 / 9, 11 / 8, 12 / 3 |
     | AMD EPYC 9V45 | both | 1.000 on each | 9 / 13, 9 / 8 |
     | Xeon | all ten | 0.993 to 1.014 | nothing clear |

     The trial copied the program to both names, so it cannot tell the name from the copy. On one machine the difference was more than the limit of 10% for a p99. The second copy in this round starts the same file as `after`, so it does not cover a difference of this kind.

     The throughput launch has one more unlike thing (added 2026-12-26, before any run): the trial's name is in the environment there (`ARL_TRIAL`) and is one byte longer for `before`; that launch has no second copy, and no effect is expected, which was not measured.
   - **Failed runs.** A run that fails leaves no record, also not one of an earlier run at its place. The one exception is the record in which `remote_wake` itself says why it failed, which `docs/remote-wake.md` registers; this round does not run that program.
10. **`wake` is launched first and can end the round** (added 2026-12-26, before any run, a change from A24).
   - **Why.** One cell without a result, or one slowdown over the limit, already means that nothing is published. In draws from A24's runs `wake` alone decided the round that way in 71% if its +14.3% is real and lasts while the two copies agree again, always if the 28.7% between the copies lasts too, and in 9% if both are gone. Nearly all of it is the p50 of spinning `wake`, `epoll`, in the ordinary pass. So the rest is paid for only when `wake` has left the round open.

   | launch | command | hosts |
   |---|---|---|
   | 1 | `ROUND=rt2 RT2_STAGE=main WORKLOADS=wake` | 3 |
   | 2 | `ROUND=rt2 RT2_STAGE=main WORKLOADS="spawn timer1ms echo64 t2o-steady t2o-burst"` | 3 |
   | 3 | `ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r` | 2 |

   - **Launch 1 is `wake` complete:** all seven trials, the second copy among them, 24 repeats, both passes with the reboot between them. It is scored before anything else is started, by `--first`, with the rules, the limits and the correction for 71 cells that the whole round has.
   - **The round ends there** when a cell of `wake` is a slowdown over its limit, or has no result. That is then the result of the round, as the table of A24, point 5, has it. Data that does not pass the checks is point 5 here. Otherwise launches 2 and 3 are made. The launcher refuses both without the scorer's answer "go on" about a launch of `wake`.
   - **Going on is no claim** about the version, and no figure of launch 1 is published because of it. Its records count in the final score as they are. Nothing is measured a second time, whatever they say.
   - **What it changes.** The hosts of `wake` are not those of the other tests, and what ran before a run differs from A24. A run is only ever compared with runs of the same host and the same launch. No limit, cell or number of repeats changes.

## Amendment A28: joined writes at five fixed rates (2026-12-26, written after the run of A26 was read, before any run of this round)
The author has not reviewed this amendment yet. No run of this round has happened.

**Why.** In A26 all five pairs with joined writes had no result. On one host three rivals' searches ended at the top of the range or by late senders; on the other so did those of `rt2-buffered` and `tokio-joined`. With joined writes no server came to the limit of its core at a rate the generator can send. The search found only where a nearly flat p99 curve meets 1 ms. This round measures the p99 at five rates that are the same for every trial, and has no search.

**What was known before this page**, so the round is exploratory and changes no earlier verdict: everything A26 names, and the records of A26 with joined writes. These were read before the rules below were written, at rates from about 300,000 requests a second to over 1,000,000. At 650,000 all five pairs were read, by interpolation between two steps of each search. The reading showed rates at which `rt2-buffered` was ahead of `smol-buffered` in the p99, the lower ones, and rates at which it was behind, the higher ones. The five rates and the measure were chosen after that. There was no twin with joined writes, so no floor, and the reading is no result.

1. **Trials**, 8, stage `joined`, the throughput code and the settings of A26: `rt2-buffered`, `rt2-buffered-twin`, `smol-buffered`, `smol-buffered-twin`, `tokio-joined`, `glommio-buffered`, `monoio-buffered`, `compio-buffered`. The trials with TCP_NODELAY off and the base trials are left out: A26 has their result.
2. **Runs.** `echo64r`, 2 x c7i.4xlarge, 20 rounds, each trial once a round in a shuffled order, seeds 3 and 4. In each run five steps, each with a fresh server: 350,000, 500,000, 650,000, 800,000 and 950,000 requests a second, half a second of warm-up and 4 s measured. Generator, connections and CPUs as in T1.
3. **A valid step:** sender lag p99 at most 50 us. A valid step with a lost request, or with under 99% of the offered rate achieved, counts as "does not hold this rate" and is worse than any p99.
4. **Floor**, for each rate and host: the larger one of `rt2-buffered-twin` over `rt2-buffered` and `smol-buffered-twin` over `smol-buffered` in the p99, with the interval, built as in A26.
5. **Pairs**, 25 on each host: `rt2-buffered` against each of the five rivals at each rate, on the p99. Holm over 25 on each host; a pair that is missing still counts.
   - **Ahead** (a lower p99): 20 valid runs a side, Holm p under 0.05, and the whole interval of the ratio under 1/1.05 and beyond the floor, on both hosts. **Behind** is the same bar the other way. Otherwise **level**, which does not mean equal.
   - **Competitive with smol** at a rate: the median p99 of `rt2-buffered` is at most 1/0.95 = 1.053 times that of `smol-buffered` on both hosts. It is said for each rate, with the interval beside it. "Over the joined range" needs all five rates.
   - **NO RESULT, never level:** a host, a twin or the floor is missing, or a side has under 20 valid runs at that rate.
   - **A lead over smol is printed and not claimed**, by point 5 of A22.
6. **Two groups.** For each trial and rate the 20 values are printed in order. When the largest gap between two neighbours is over 10% of the median and at least three runs lie on each side, the trial "ran in two groups" at that rate. That is said beside each of its ratios, and the ratio is quoted by the end of its interval that is worse for `rt2`.
7. **What it cannot say.** It gives no highest rate of any server: with three senders the generator ends at about 1.1 to 1.2 million requests a second, and that was under the limit of most of these servers. It says nothing about tick to order, more than one core, other message sizes or other numbers of connections. The limits of A26 point 8 hold. Below 350,000 a second the order can be another one: there `rt2-buffered` still answers message by message.
8. **Runs that are missing.** A host ends itself after a round once no rate is left at which each of the four floor trials had a valid step in every round so far. A rate that lost a floor trial's step has NO RESULT on that host, and the other rates go on; the status file names each rate when it is lost. A host cut off by its deadline is scored on its whole rounds, and needs 18 of them, as in A26 point 11.
9. **Money.** The estimate is $2.30, the limit $4. The runs are $1.78 of it, the figure that the launcher prints: 28 s a run and 75 minutes a host. The rest is about 20 minutes a host for boot, build and upload. The launcher ends a host after 151 minutes. The scorer is `scripts/tput_fixed_verdict.py`. Before the launch it is run with `--stored` on the records of A26 at 650,000 a second, and the author compares what it prints with their own notes of the reading named above. This page leaves the figures out.

## Amendment A29: smol before and after its tuning, with its helper threads on and off the measured core (2026-12-26, written before any run of it)
No run of this stage has happened when this is written.

**Why.** Tuned smol was pinned to core 3 in rounds 1 and 2, in the comparison and in A22. Its helper threads were started on the main thread before the pin, so they were allowed to run on that core too. Since the stage `rivals` (A25) they are kept off it. The gains stated for the tuning in `spawn` and `wake` are from the old setup, and the trials that compared the two setups ran on shared machines and were too noisy to rule out a difference. This stage measures smol as shipped, the old setup and the new one beside each other, once, on the machine type of the comparison. The rule below then says which gains keep their figures, which get new ones and which go.

**What was known before this page.** The trials on shared machines that A25 names, and all stored runs of smol. They shaped the choice of tests and the two limits of point 3.

1. **Trials**, 5, stage `helpers`, all from one binary of one commit:

| trial | settings | what it is |
|---|---|---|
| `smol-base` | none | smol as shipped |
| `smol-old`, `smol-old-aa` | `ARL_SMOL_PIN_CORE=3;ARL_SMOL_NODELAY=0;ARL_SMOL_HELPERS=same` | tuned smol as it was measured: helper threads started on the main thread before the pin, allowed on core 3 |
| `smol-new`, `smol-new-aa` | the same with `ARL_SMOL_HELPERS=away` | the helper threads are kept off core 3 |

   - The switch is new. Unset means `away`, which is what the program has done since A25. Old and new both set it, with values of equal length: A27 found that the length of an argument alone can move `wake`.
   - A side is pooled with its twin, so old and new have 60 runs each on a host, pass and test, and `smol-base` has 30. The twin pairs give the floor. It is printed and changes no outcome.
   - The old setup is not run from an old commit: that would change the harness along with the thing under test.
2. **Stage.** `ROUND=rt2 RT2_STAGE=helpers`: 3 x c7i.2xlarge, 30 runs of each trial, the ordinary and then the quiet pass, and `spawn`, `wake` and `echo64` with 1 s of warm-up and 10 s measured, as in the comparison. That is 900 runs and 9,900 s of measuring on each host.
   - **Money.** The limit is $6.00 and the expected cost about $4.13. At the pace of A25 (2.21 s a run above its warm-up and measuring, 179 s a host outside the passes) and with 30 minutes more for the builds, a host needs about 232 minutes; the limit ends it after 302. The launcher refuses a deadline with fewer than 30 minutes to spare.
   - **The end of a host.** As in A25: a run starts only if it is over 300 s before the deadline even when it hangs, and a run that hangs is stopped 15 s after its planned end.
   - **Noise**, measured on stored runs of the same machine type: pinned smol in the comparison (30 runs) and in A22 (15 runs), three hosts each. Half the width of the 95% interval of a ratio of two medians of one trial, resampled at 30 runs a side, from the lowest host to the highest. Pooling with the twin gives about 0.7 of it.

| pass, test | p50 | p99 |
|---|---|---|
| quiet `spawn` | 1.0 to 2.1% | 1.2 to 2.5% |
| quiet `wake` | 1.4 to 4.9% | 1.4 to 3.7% |
| quiet `echo64` | 1.3 to 2.2% | 1.0 to 2.4% |
| ordinary `spawn` | 1.2 to 4.7% | 1.5 to 19.3% |
| ordinary `wake` | 1.4 to 4.8% | 2.2 to 6.4% |
| ordinary `echo64` | 0.6 to 1.2% | 0.8 to 5.6% |

   - So the limits of point 3 can be met in the quiet pass in all three tests. In the ordinary pass the p99 of `spawn` can miss its limit from spread alone, on a host where the runs fall in two groups. Point 3 treats that like an effect.
   - `echo64` is in because the helper threads were on the measured core most there. `timer1ms` is out: it costs as much as the other three together, and its spread on one host of the comparison was too wide for the limit of 5%. This stage says nothing about it.
3. **The rule.** For each host, pass and test, over the p50 and the p99 of the runs: ratio = exp(median log A - median log B), with a 95% bootstrap interval and a fixed seed.
   - **Same:** the interval of new over old is inside 5% for the p50 and inside 10% for the p99, on all three hosts. An interval that touches a limit is not inside it.
   - **Win:** the p99 of new over `smol-base` is BETTER by the rule of the comparison (Holm p under 0.05, ratio 0.90 or less, interval below 1) on all three hosts. The Holm family is the three tests of one pass on one host.
   - A stated gain is judged on every pass and test that it rests on. `echo64` was said to have stayed as it was, so it has to be the same and needs no win; when it is not the same, what rests on it is corrected. The two statements without a figure of their own rest on the win alone.
   - What is judged, in 10 rows. The figures of single tests have a row for each test, so one test can be corrected while another is confirmed:

| statement | pass | has to be the same | has to be a win |
|---|---|---|---|
| round 1 | ordinary | `wake`, `spawn` | `wake`, `spawn` |
| round 2 | both | `wake`, `spawn`, `echo64` | `wake`, `spawn` |
| final comparison | quiet | `wake`, `spawn` | `wake`, `spawn` |
| latency gains, a row for `wake` and one for `spawn` | quiet | that test | that test |
| p99 after tuning, a row for `wake` and one for `spawn` | quiet | that test | that test |
| p99 after tuning, `echo64` | quiet | `echo64` | none |
| how many of the gains are in `spawn` and `wake`: the two of smol | quiet | none | `wake`, `spawn` |
| staying in one place | quiet | none | `wake` |

   - The outcomes:

| outcome | when | what happens |
|---|---|---|
| confirmed | same and win | the gain keeps its figures, all from the old runs |
| corrected | win, not same; an effect and too much spread are treated alike | before and after are both replaced by `smol-base` and new of this run, host 0, same pass; new is pooled with its twin. The scorer prints the p99 of every run in order. Whether they fall in two groups is judged by eye from that list, and then both are given |
| dropped | no win | the claim goes, and a count that included it is made again |

   - No pair of before and after holds an old and a new figure.
   - In the chart that orders the runtimes, smol's place after a correction is stated only if the old and the new figure give the same one. Otherwise it is a tie.
4. **No result.** When a host, a pass, a test or a trial is missing, or a trial has under 25 good runs in a test, pass and host, the run has no result for any gain, also not for those whose own runs are all there, and no figure of it is given. It is launched again as a whole from the same commit with `SEED=4`, because the hosts of the first launch have the seeds 1, 2 and 3. Two launches are never pooled. The scorer refuses records with other settings than those of point 1, and records of more than one commit, binary or launch.
5. **The scorer** is `scripts/helpers_verdict.py`; `scripts/round2_all.sh` runs it on the collected run. It ends with 0 when every row has an outcome, and with 1 for no result or refused records. The launcher refuses to start when the scorer is not in the launched commit, so the rule is fixed before the first run. Another commit, trial or rule needs a dated note here before the run.

## How the article departs from this page (2026-12-24, written after every result was read)
Added after an audit of the article; the author has not reviewed this note yet. No test, number or verdict changes.

- **The order of the five runtimes.** The article shows all five in one order per workload (its Figure 12) and words its `wake` result with tokio's defaults against the tuned
  thread-per-core runtimes, with the numbers of the pinned pass. This page said three things that this does not follow: runtimes are printed in two groups and a pair across the
  groups is not ranked ("The comparison between runtimes"); a tuned runtime is never ranked against another one's defaults (the same section, and point 4 of 05:55Z); and tokio is
  not ranked against glommio or compio at `wake` in the pinned pass (point 4 of 05:55Z).
  - Tested: `tokio-final` against `compio-final`, `glommio-final` and `monoio-final` at `wake`. Each of the three is WORSE than tokio and beyond the floor on all three hosts in
    both passes. The ratios, in that order: pinned 1.356, 1.431, 1.442 on host 0, 1.425, 1.482, 1.493 on host 1 and 1.343, 1.371, 1.397 on host 2; unpinned 1.411, 1.320, 1.479,
    then 1.408, 1.337, 1.504, then 1.366, 1.256, 1.469. `tokio-final` against `tokio-base` at `wake` is a tie on all three hosts in both passes.
  - Not tested: `tokio-base` against another runtime's final. It is not a contrast of `configs/comparison/trials`. In the pinned pass, which the article quotes, the median p99
    of `tokio-base` is 2.9, 2.9 and 3.2 µs on the three hosts, against 3.9 to 4.1, 4.0 to 4.2 and 4.2 to 4.4 µs for the three finals. In the unpinned pass on host 2 it is 3.6 µs
    against 4.2 µs for `glommio-final`: about 1.17 from the medians as printed, where the floor is 1.176. So tokio's defaults against tuned glommio would not be beyond the floor
    on that host in that pass.
  - Added 2026-12-27: a later version of the article also says that tuned smol beats the three thread-per-core runtimes at `wake` in the pinned pass. That too is a pair across the
    groups, which this page does not rank. Tested: `smol-final` against `compio-final`, `glommio-final` and `monoio-final`. Each of the three is WORSE than smol on all three
    hosts. The ratios, in that order: 1.49, 1.57, 1.58 on host 0, 1.56, 1.62, 1.63 on host 1 and 1.47, 1.50, 1.53 on host 2. It holds for smol after tuning only: its default
    does not beat compio or glommio there. The run of A29 has since confirmed smol's own gain at `wake` in that pass.
  - Beside the order, the article says which three runtimes are thread per core and that much of tokio's gap at `spawn` and `echo64` is the trip between threads. It does not
    print the registered note that the two groups "differ in design, not only in speed".
- **What the article leaves to the reports.** The article is a short telling. The reports are on the branch `results-article-data`.
  - Floors, p50, p99.9 and the second pass are in the reports and not beside each ratio in the article. From the comparison it gives p99 of the pinned pass, and the unpinned pass only for monoio's timer.
  - It does not use the words "exploratory", "closed-loop service time" or "small win", and it does not print amendments A2 to A6 or the number of extra candidates per runtime.
    Of glommio it says that the registered rule had stopped it after round 1 and that the search went on.
  - Tied neighbours in Figure 12 are drawn in the order of their numbers. The caption says that neighbours within about 10% are a tie.
  - Of `pin_core 3` on compio and monoio it says that pinning "gave both a small bonus at wake" in the search, where A7 asked for "kept by the search".
  - It does not say that the A9 rounds were added after the earlier rounds were read. It says in one sentence that round 4 of tokio and smol (A15) came after the comparison.
  - Its table of tokio on one worker is from round A of A10 (run art2-rnext-1797715736-55138, 10 runs on two hosts), which A16 calls exploratory. The article labels it
    "Ordinary machine, 10 runs each" and uses it to explain tokio's gap at `spawn` and `echo64`.
  - It gives smol's throughput gain with two points of its latency curve (p99 at half load and in a burst) and not with the full curve of A17 point 2. Its table says that the
    first place belongs to the setting.

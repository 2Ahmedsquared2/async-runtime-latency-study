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
- Two hosts, c7i.2xlarge, each with the full set of trials. Hosts are never pooled, and one host is never tested against the other.
- Both passes on each host: `aws-unpinned`, a reboot, then `aws-pinned`. The pinned pass always runs second, so pinned against
  unpinned is described, never tested.
- Workloads `spawn wake timer1ms echo64`. Measured time 10 s, timer1ms 30 s, warm-up 1 s. The raw io_uring pair (`uring-fixed`)
  runs echo64 only. p99.9 of timer1ms is printed as n/a (about 2,900 samples per run).
- No run is left out because of its result. A failed run (a `FAILED` line in `status.txt`) is counted and reported, and its cell
  is tested with the runs it has; a cell with fewer than 5 runs on one side is not tested and is printed as INSUFFICIENT DATA, as the frozen script does.
- Because every round has two hosts, `scripts/round2_verdict.py` titles each report "2 hosts, exploratory". The article uses the
  same words. "Both hosts agree" is the strongest thing any of these rounds can say.
- Absolute latencies are not compared between rounds or between hosts. Only ratios within one host, one pass and one round.

## Round 3: the settings together, then each left out once
**Which settings:** the rule "Which settings go on to round 3" in `docs/round2-second-run.md`, applied by
`scripts/round3_trials.py` to the reports of rounds 1 and 2. The script's list of every knob and its fate is committed with the
trials file before round 3 is launched. Nobody edits the trials file by hand. If two settings that go on cannot be combined (two
values of one setting, two different builds, flags that the runtime or the kernel refuses together), the script refuses, and the
choice of which one to drop is made by a person, written in the file with its reason, before launch. That choice may use the
round-1 and round-2 reports and nothing else.

**Two readings of the rule, fixed here at 05:46Z on 2026-12-14, still before any result of rounds 1 and 2 was read.**
They came up while the script was written, from the trials files alone.
- The same change under two trial names (round 1 `monoio-coop` and round 2 `monoio-coop-taskrun`; `monoio-defer` and
  `monoio-defer-taskrun`; any other pair whose settings against the base are identical) is one knob measured in both rounds. It is
  judged on round 2, as the rule says for a knob with the same name in both.
- When several values of one setting pass and they come from different rounds, round 2 has two passes and round 1 one. "Most
  cells" then counts cells of the unpinned pass only, which both rounds have. The tie rule uses the same cells.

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
  one cell (same workload, same pass) and WORSE than `all` on both hosts in none.
- A setting whose removal is BETTER in one cell on both hosts and WORSE in another on both hosts is a trade-off: it stays in,
  and the article prints both cells.
- Everything else stays in: also a setting that shows no effect inside the combination. Round 3 cannot show that it does nothing,
  only that we could not see what it does.
- The final configuration of a runtime is `all` minus the dropped settings. If `all` is WORSE than `base` on both hosts in any
  cell and no setting is dropped by the rule above, that runtime's final configuration is its defaults, and the article says
  that the settings did not combine.

**What round 3 may claim:** "On both machines we measured, the combination changed p99 by this much against the defaults", per
cell, with both ratios and both intervals; and for a setting, what leaving it out did. **What it may not claim:** that the
combination is the best one (only one combination and its leave-one-outs are measured, not every subset); that a setting has no
effect; anything about another machine type; anything from a cell where the hosts disagree, beyond printing both rows.
A setting was chosen because it looked good in rounds 1 or 2, so those rounds overstate it. Round 3 is measured on new hosts
with new runs, so its `all` against `base` numbers do not carry that bias, and the article quotes the size of an effect from
round 3 or later, never from the round that picked it.

## Round 4: only if rounds 2 and 3 are valid, and only if something was dropped
Round 4 measures the final configuration when it is not one that round 3 already measured.

**Round 4 is run for a runtime when** round 3 dropped at least one of its settings and at least one stays. Then
`<runtime>-final` equals no round-3 trial unless exactly one setting was dropped (then it is that `all-no-X`, and round 4 still
runs, because that trial was picked for looking good and needs new runs). Trials: `<runtime>-base`, `<runtime>-final`, and
`<runtime>-all` again. Contrasts: `final` against `base`, and `final` against `all`. 10 runs, two hosts, both passes.
A runtime with nothing dropped has no round 4: its final configuration is `all`, already measured in round 3.

**Rounds 2 and 3 are valid when all of these hold; otherwise the work stops at round 3**, the article says which condition
failed, and the comparison uses defaults for the runtime concerned:
1. No errors: both hosts finished both passes, the index has the planned number of rows per host, and no trial of that runtime
   has more than one failed run in any cell.
2. Stable variance: for that runtime's `base` trial, the spread of p99 between runs (the interquartile range of log p99) in
   round 3 is at most twice that of the same trial, pass, workload and host index in round 2, in at least three of the four
   workloads. Hosts are new in each round, so this is a coarse check for a broken host, not a test.
3. No regressions: `all` is not WORSE than `base` on both hosts in any cell, after the dropped settings are taken out
   (judged on the `all-no-X` trial when one setting was dropped, otherwise this waits for round 4 itself, and a `final` that is
   WORSE than `base` on both hosts in any cell goes back to defaults).

## The comparison between runtimes
**Configurations:** for each of tokio, smol, monoio, compio and glommio: its defaults (`<runtime>-base`) and its final
configuration (`<runtime>-final`, left out when it is the defaults). The raw io_uring pair is not a runtime: it is printed for
echo64 as a reference line and is in no test. Our own runtime is not in this comparison; it is measured later by the same rules.

**Runs and hosts:** 30 runs per cell, two hosts, both passes, the four workloads, the times above. Each host has its own run
order (seed plus the host's number). At 30 against 30 the permutation test is no longer exact; it uses 20,000 seeded draws,
whose smallest p is about 0.00005.

**What is compared with what** (same host, same pass, same workload):
1. Every pair of runtimes at their final configurations. 2. Every pair at their defaults. 3. Each runtime's final configuration
against its own defaults. Holm's family is all of these times the workloads, within one label of one host.

**A fair comparison means all of this:**
- One commit, one lock file, one compiler, the same build profile and allocator for every runtime, unless the allocator is itself
  a setting in that runtime's final configuration, which is then said in the table.
- Every runtime is measured on the same two hosts, in the same pass, in one randomised order that mixes the runtimes, so no
  runtime has the machine at a better hour.
- Every runtime got the same tuning effort: the same number of candidate settings in round 1 (about 15), the same rule to go on,
  the same rounds. Tuned is compared with tuned and default with default. A tuned runtime is never ranked against another one's
  defaults.
- The same workload code, load and measured time, and the same pinning rule in the pinned pass.
- Runtimes that run the measured task on one thread (monoio, compio, glommio, tokio `current_thread`) and those that hand it
  between threads (multi-threaded tokio, smol) are printed in two groups. Pairs inside a group are ranked. A pair across the
  groups is printed with its ratio and the note that the two differ in design, not only in speed.
- All latencies are closed-loop service times: the next request waits for the last answer. The article uses those words and
  does not call them response times under load.

**What the comparison may claim:** "A was at least 10% faster than B at p99 on this workload, on both machines we measured, in
this pass", for a pair that is BETTER on both hosts. **What it may not claim:** a single winner over all workloads unless one
runtime is BETTER than every other on both hosts in every workload and pass; an order between two runtimes whose pair is not
BETTER or WORSE on both hosts; anything where the hosts disagree, beyond both rows; anything about other machine types, real
networks (every echo is over loopback) or open-loop load.

## Four points made exact at 05:55Z on 2026-12-14, still before any result of rounds 1 and 2 was read
They came up while the scripts were written. None was changed by a result.
1. Validity condition 3, when round 3 dropped a setting: round 3 has no contrast of the final configuration against `base`, so
   round 3 cannot judge it. Round 4 does (`final` against `base`). In round 3 the condition is only: `all` is not WORSE than
   `base` on both hosts in any cell while nothing is dropped.
2. Validity conditions 1 and 2 are not in a verdict report. A person checks them from the index and status files of both
   rounds and writes the numbers in the decisions list. A runtime that fails one is put at its defaults by hand, with the
   reason in that list.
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

## Commands (after the yes for each; the aws agent sets region, profile and bucket)
```
CONFIRM_LAUNCH=yes ROUND=3 scripts/round2_launch.sh launch
CONFIRM_LAUNCH=yes ROUND=4 scripts/round2_launch.sh launch
CONFIRM_LAUNCH=yes ROUND=cmp scripts/round2_launch.sh launch
```
The launcher carries the numbers above as each round's defaults and prints a DEVIATION line for any that is overridden. It
refuses a trials file that `scripts/round3_trials.py check` does not accept. Each round ends with the closing list of
`docs/round2-second-run.md`.

## Known limits, said before the data
- Leave-one-out sees a setting only inside this one combination. Two settings that each help alone and do nothing together
  both look useless here; both stay in, by the rule above.
- 10 runs per cell and a 10% margin: an effect under about 10%, or any effect in a cell whose runs spread widely, ends as
  INCONCLUSIVE. That means "could not tell".
- The error rate adds up: up to 0.05 per label and host, so up to 0.20 per round here, and the rounds add to each other.

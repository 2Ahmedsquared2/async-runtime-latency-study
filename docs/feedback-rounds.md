# The rounds as a feedback loop

Written 2026-12-14, before any result of the two runs launched that day was opened. Where this page and an older plan
(`round3-registration.md`, `round2-second-run.md`, `article2-multiround-plan.md`) describe the rounds differently, this page counts.
Their method stays: two hosts per round, never pooled; ratios to a base on the same host in the same round; 10% margin; Holm; no run
left out because of its result.

| Round | Question | Built from |
|---|---|---|
| 1 | Which single settings help a runtime? | as many settings as possible, one change at a time |
| 2 | Which of them still help together? | the settings that won in round 1 |
| 3 | Which values around the best combination are better? | round 2 |
| 4 | Is there a better value still? The fastest setup per runtime. | round 3 |
| Comparison | How do the runtimes compare, defaults and fastest setups? | round 4, measured again on new hosts |
| Last | Can our own runtime, built from these observations, be faster? | everything above |

**Names.** The runs `art2-r1-*` and `art2-r2-*` of 2026-12-14 are both round 1: 73 settings once, and 8 of the settings again with a
pinned pass. They ran side by side because neither uses the other's results. `ROUND=3` in the launcher is round 2 of this page.

## How a round picks the next one
- **Round 1 to 2:** the rule "Which settings go on to round 3" in `round2-second-run.md` and the rule for settings that cannot be
  combined in `round3-registration.md`, unchanged. Round 2 runs, per runtime: the defaults, all winners together, and each winner
  left out once.
- **Score of a setup:** for each host, the geometric mean over the four workloads of p99 divided by the p99 of the defaults, per
  pass; the score is the worst of these values. Lower is better. A setup that is WORSE than the defaults on both hosts in any cell
  cannot be picked. Equal scores: the setup with fewer changed settings, then the name that comes first in the alphabet.
- **Round 2 to 3:** the setup with the best score goes on. For each of its settings that is a number, round 3 tries one value
  below and one above, halfway to the nearest values already tested (halfway on a log scale, rounded to a value the setting
  allows); at the edge of the tested range, half or double. One change at a time. On/off settings stay.
- **Round 3 to 4:** the changes that improved the score are combined, and the same step is taken again around that setup, with the
  new and closer neighbours.
- **The end:** the best score of round 4 is the fastest setup we found for that runtime. A runtime with no winner in round 1, or with
  nothing left to try, stops early and keeps its best setup so far.

## What the article may claim
- Rounds 1 to 4 are a search. Picking the best of many tries makes the winner look better than it is, so no number of the search is
  a result. The comparison measures the defaults and the final setups again, on new hosts, with 30 runs per cell; only that is.
- "Fastest" means the best score found here: four workloads, p99, this machine type. The article also prints every workload alone,
  and names the ones where the setup is slower.
- Our own runtime is measured the same way. The article reports the outcome, whatever it is.

Not written yet: the scripts and launcher modes for rounds 3 and 4. They follow this page and are reviewed before a launch.

## Details, added 2026-12-14 (still before any result of the two runs was opened)
**Names in the code:** round 2 of this page is `ROUND=3`, round 3 is `ROUND=4`, round 4 is `ROUND=5`.

**Score**
- The p99 of a cell is the median over its runs. The ratio is the one the reports print. Scores are compared rounded to three digits.
- A setup with fewer than 5 runs in any cell has no score and cannot be picked.
- WORSE is the same test as in the reports, against the defaults, with Holm over all setups of that round, per label and host.
- The defaults count as a setup with score 1. If they are the best, the runtime stops and keeps its defaults.
- `uring-fixed` runs echo64 only, so it is scored on echo64 alone.

**New values**
- "Already tested" means a value named in a trials file of any round so far. It is not tried again.
- A new value lies halfway between two tested values (log scale, half rounds up). At the edge of the tested range it is half or
  double, but only where this repo shows that the runtime accepts it. Otherwise that side is skipped.
- Special values stay as they are and are nobody's neighbour, such as `sqpoll_idle_ms` 0, which means the kernel's default.
  `pin_core` names a CPU and is not an amount, so it stays too.
- The rule for settings that cannot be combined holds for new values as well.

**Round 4**
- Of two values of one setting that both improved the score, the one with the better score is combined; equal scores as above.
- If the best setup of round 2, measured again in round 3, cannot be picked there, the best setup that can be picked takes its
  place and nothing is combined.
- Round 4 measures the best single setup of round 3 again, beside the combined one. Changes that help alone can clash together, and
  without this the search could end on something worse than it already had.
- A runtime stops when no new value is left and its middle setup has been measured.

**Finals file (added 2026-12-19, plan step 4):** `configs/screening-next/finals.md` is looked up first by `make-comparison`, one "stops and keeps"
line per runtime, each written by `finetune_trials.py write-final --runtime R --report VERDICTS.md --trials F --run-id ID` from the scored last round
(the best score of that round, ranked as above; the line names the run and the sha256 of the report and the trials file). The line for raw io_uring
is fixed text that cites A7 (the untuned floor). The named trial is found in the trials of rounds 3 to 5 or in a `configs/screening-next/*.trials`
file. A runtime with no line there falls back to the decisions files as before. Re-running `write-final` replaces only that runtime's line, so a
runtime that gets another round is updated alone. The launcher refuses the file and the trials files beside it unless they are the ones of the commit.

**Deviation (two sources disagree):** a finals line is not checked against the decisions files, so the two sources can name different setups without an A6 or A9 line and the finals line wins.

**Comparison:** `ROUND=cmp` measures each runtime's defaults and its final setup again, on new hosts. `finetune_trials.py
make-comparison --round5-run <folder>` writes the trials file. A runtime that round 5 ran takes the best setup there, or its
defaults when those were best. Any other runtime takes the trial that its newest decisions file says it "stops and keeps". If a
runtime has no such line yet (glommio and uring, until their rounds have run) the script names it, writes nothing, and the
launcher refuses. No setup is assumed for it. `finetune_trials.py check comparison` checks the file. Run ids are `art2-rcmp-...`,
and the launcher needs `ROUND5_RUN`, the collected run of round 5. The old `round4_trials.py make-comparison` followed an older
rule and is removed. A decisions file that has two "stops and keeps" lines for one runtime is refused. After a failed round the
launcher refuses the comparison for now: the registration's rule that the comparison then uses the defaults of every runtime is
not implemented.

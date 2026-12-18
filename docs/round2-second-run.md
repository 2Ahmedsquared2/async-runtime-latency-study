# Round 2, second run: what changes, and why

Written 2026-12-14 04:38Z, before the second run is launched. The first round-2 run finished at 00:21Z that day and its raw
files have been on a public branch since 00:24Z; no analysis of them is on record. (`results/round2/report` on that branch is
the empty placeholder of 2026-12-10, not a report of the run.) The pilot read at the end was added after this page was pushed. `docs/round2-preregistration.md` stays as it is. This page is the registration of the second run: the same
rules, with the differences below. Nothing here may change after the second run starts. It was changed once before that: see
"Second change" below.

Not a perfectly blind start: on 2026-12-13 at about 17:40Z, two result files of the first run (`tokio-mimalloc` and
`smol-mimalloc`, echo64, rep 1) were opened to check that the mimalloc builds worked, and their p50 (for one also the p99)
was written down. No base run and no timer1ms run was opened.

## Second change, 2026-12-14 05:09Z: two hosts in every round
Until now this page had one host for rounds 1 to 4 and two for the comparison. Now every round runs on two hosts, each with the
full set of trials. Trials, measured times, runs per cell, test, margin, seeds and exclusions stay the same.

- **When:** after the first round-2 run was read (the pilot read at the end of this page: base trials only, no knob compared with
  its base) and before any data of the second run exist.
- **Why:** the same setup differed by up to 30% between the two hosts of that run (p99 of timer1ms). The margin for a knob is 10%.
  On one host nobody could tell whether a result belongs to the knob or to the machine we happened to get.
- **It breaks a line of this page.** The pilot was not allowed to change the number of hosts, and here it did. The change is the
  same for every knob and every round, and it was made without looking at any knob's result.
- **What it costs:** the pre-registered report. `scripts/round2_verdict.py` prints that only for a run with one host, so both rounds
  will be titled exploratory.

## What changes
| | First run | Second run | Why |
|---|---|---|---|
| Measured time, timer1ms | 240 s | 30 s (`MEASURE_S_timer1ms=30`) | at 240 s, round 1 takes about 59 h per host and round 2 about 18 h |
| Hosts | 2 | 2 (was 1 before the second change) | two hosts of the same type differed by up to 30% |
| Active knobs | 4 | 8 | the four io_uring knobs were wired on 2026-12-13, after the first run had started |
| Code | before the bug fixes | after them | 38 bugs found in the audit of 2026-12-13 |

All other measured times stay at 10 s, warm-up at 1 s, 10 runs per cell, both passes (`aws-unpinned`, `aws-pinned`).
Round 1 uses the same times, unpinned only. The two runs are never pooled.

## Checked against the frozen text
- **Metric, test, margin, n, Holm, seeds, exclusions:** unchanged. `scripts/round2_verdict.py` has been
  changed since the freeze, but not in these rules: it now keeps hosts apart and names a host or phase that is missing.
- **Measured time:** the frozen text sets none. It does say a timer1ms run holds "about 2,900 samples", with about 29 in the
  tail. That is a 3 s run: round 1 has 2,899 to 2,911 samples per smol run and 1,351 to 1,438 per tokio run. The 240 s
  came 26 minutes after the freeze (PR 40), only to give p99.9 its 100,000 samples, and the frozen text calls p99.9
  exploratory. At 30 s, the local runs hold about 14,500 samples for tokio (145 in the tail) and 29,800 for smol (298).
- **Two hosts:** the frozen text has no rule for several hosts, so the script marks such a report exploratory. What it prints is
  described under "What two hosts let the article say".
- **Eight knobs:** the family is every active knob, so it grows from 13 contrasts per label to 29 (seven knobs on four
  workloads, `uring-regbuf` on echo64 only). Holm is stricter and power is lower than the frozen page's figures,
  which are for 12. With 10 runs per arm every contrast still passes the INSUFFICIENT POWER rule.
- **The sentence that does apply:** "A change after the first measured run is a new, named analysis, reported as
  exploratory." The first measured run has happened. Read strictly, the second run is exploratory under the old page,
  whatever its settings. It is therefore named "round 2, second run" and registered here before its data exist. The
  article calls it exploratory and says why.

## What is lost
- No p99.9 for timer1ms, in any round: 30 s gives 14,000 to 30,000 samples and the rule needs 100,000. It prints `n/a`.
- A noisier p99 for timer1ms: it rests on an eighth of the tail samples that 240 s gives. How much noisier on the
  benchmark host is not measured. In the local 30 s runs the spread between runs (sd of log p99, 10 runs) was 0.001 for
  tokio but 0.47 to 0.51 for smol. Above about 0.15 a 10% difference cannot be resolved with 10 runs, so expect
  INCONCLUSIVE for smol's timer cells.
- The pre-registered title, since each round has two hosts.

## What two hosts let the article say
What `scripts/round2_verdict.py` does with two hosts:
- Each host gets its own table. A knob is compared with its base on the same host, and Holm runs within one label of one host.
  Runs of two hosts are never put together.
- The title says "2 hosts, exploratory". There is no combined verdict, no winner, and no test of one host against the other.
- The report says how the error rate adds up: up to 0.05 per label and host, so up to 0.10 for round 1 (one label) and up to
  0.20 for round 2 (two labels).
- When a host or a phase is missing, the title says INCOMPLETE RUN and names it. The tables of what is there are still printed.

What the article can say from that:
- **Both hosts give the same verdict:** on both machines we measured, this knob did this, with both ratios and both intervals.
  Each interval covers the spread between runs on its own machine and nothing else.
- **The two hosts disagree:** the article prints both rows, names the host of each, and says that the result did not hold on both
  machines. It does not average them, pick one, or explain one away as the noisy host. BETTER on one host and WORSE on the other
  is a contradiction. BETTER on one and INCONCLUSIVE on the other is not: the second host could not tell.
- **In neither case** does it say "on c7i.2xlarge" in general or give a range between machines. Two machines can show that hosts
  differ, not how much they differ as a rule.
- Absolute latencies are not compared between hosts or between rounds, since each round gets new hosts. Only ratios to a base
  measured on the same host in the same round are used.

## Which settings go on to round 3
Written on 2026-12-14, before any data of rounds 1 and 2 of the second run exist. The frozen text has no such rule. This one only
picks what is tried next. It is not a result, and nothing may be claimed from it.
- **Goes on:** a knob that is BETTER on both hosts for the same workload and the same pass, and WORSE in no cell on either host.
- **Trade-off:** a knob that is BETTER on both hosts in one cell and WORSE anywhere stays out of round 3. The article lists it with
  both cells.
- **Everything else stays at its default:** BETTER on one host only, INCONCLUSIVE, no difference, not run.
- A knob measured in both rounds (the same trial name in both trials files) is judged on round 2, which has both passes.
- **Several values of one setting pass** (for example two worker counts of tokio): only one goes on. It is the value that is BETTER
  on both hosts in the most cells. If that is a tie: for each value take the p99 ratio to its base in those cells, on the host where
  the ratio is worse, and the value with the lowest such ratio goes on.
- The rule is applied by hand from the report's tables, and the list of knobs is committed before round 3 is launched. If no knob
  goes on for a runtime, that runtime keeps its defaults and has no round 3.

## The wake notifier and a pinned tokio
The `wake` workload has one extra thread, the notifier, that wakes the runtime. The rule (`src/placement.rs`): it may use the
CPUs the process started with, minus the runtime's own. On the first check host, glommio, compio and smol pinned to CPU 1 kept
it off CPU 1, while `tokio-pinned` let it use all eight. Looked at before round 1; nothing is changed, because:
- `tokio-pinned` starts one worker per CPU, so no CPU is free of workers. The rule, given all eight, also falls back to all eight.
- The code under test runs in `block_on` on the main thread, which is not pinned in `tokio-pinned` or in `tokio-base`. The
  workers are not what is being woken.
- By the code, the notifier has the same CPUs in `tokio-pinned` as in `tokio-base`, the only trial it is compared with. The
  host check of 2026-12-14 measured it: CPUs 0 to 7 in both.

What it does mean: `tokio-pinned` on `wake` shows what pinned, mostly idle workers do to an unpinned main thread. It is not "a
pinned task", and is not set beside `glommio-pin1` or `compio-pin1`. A later trial that pins fewer tokio workers than there are
CPUs would leave free ones; the rule must then count the workers' CPUs. No trial of rounds 1 and 2 does.

## Price of two hosts
At $0.357 per hour and host (us-east-1 list price, c7i.2xlarge). Both hosts run at the same time.

Rounds 1 and 2, from a dry run of the launch commands in `docs/round2-plan.md`. Hours and price are measuring time only. The steps
between runs come on top: 1.78 s per run, measured on 2026-12-14 on one host with short cells (49 gaps in each pass), not yet with
30 s cells. That makes about 15.5 h per host for round 1 (3,120 runs) and about 4.9 h for round 2 (1,000 runs), plus a few minutes
of setup: about $11.1 and $3.5 for both hosts. A host ends itself at the deadline.

| Round | Trials | Measuring, per host | Both hosts | Deadline, per host | Most it can cost (both hosts up to the deadline) |
|---|---|---|---|---|---|
| 1 | 78, 10 runs, unpinned | 13.9 h | $9.90 | 20.2 h | $14.4 |
| 2 | 14, 10 runs, both passes | 4.4 h | $3.13 | 7.6 h | $5.4 |

Later rounds are a forecast with the steps between runs counted; no trials file exists yet.

| Round | Assumption | Hours per host | Both hosts |
|---|---|---|---|
| 3 | up to 18 trials, a guess until round 2 is read | 7.2 | $5.1 |
| 4 | as round 3, only if valid | 7.2 | $5.1 |
| Comparison | 5 configs, 30 runs, both passes | 6.1 | $4.4 |

## How the first run may be read
As a pilot: "before the fixes, not comparable". Its use is limited now, so that it cannot steer the second run:
- allowed: run time per cell, failed runs, and the spread between runs of the `-base` trials;
- not allowed: any ratio of a knob to its base;
- it may correct the forecast above. It may not change trials, times, n, hosts or rules on this page. (Broken once, for the
  number of hosts: see "Second change".)

## Closing list of every round
1. `status` shows every host DONE, then `collect` exits 0.
2. Index rows and failed runs are counted against the plan.
3. The analysis runs, and the report says which commit it used.
4. The run's key prefix goes on the upload role's deny list.
5. `teardown`, then read back that nothing with the run's tag is left.
6. Hours and dollars are written next to the forecast.

## Pilot read of the first run, added 2026-12-14 after the page above was pushed
**Pilot, before the fixes, not comparable.** Base trials only; no knob was compared with its base. When this was
written, nothing above changed; the number of hosts changed later (see "Second change").

- **Failures:** none. Each of the two hosts has 340 unpinned and 340 pinned runs, every file readable, every error file empty.
- **Samples:** the 240 s timer1ms base runs hold at least 106,603 samples (tokio, unpinned). Scaled to 30 s that is about 13,300
  for tokio and 28,500 for smol: somewhat fewer than the local figures above.
- **Spread between runs (sd of log p99, 10 runs):**

| Workload | Pinned | Unpinned |
|---|---|---|
| echo64 | 0.002 to 0.023 | 0.002 to 0.077 |
| spawn | 0.002 to 0.017 | 0.003 to 0.028 |
| wake | 0.002 to 0.012 | 0.028 to 0.160 |
| timer1ms, host 0 | 0.013 to 0.194 | 0.024 to 0.203 |
| timer1ms, host 1 | 0.002 to 0.020 | 0.003 to 0.018 |

- **Two hosts of the same type differ.** Median p99 of the same base trial, host 1 over host 0: 0.97 to 1.09 for echo64 and spawn,
  0.99 to 1.23 for wake, 0.89 to 1.30 for timer1ms. On timer1ms host 0 was also up to about 15 times noisier. Why is not known.

What follows for the second run: on a host like host 0, most timer1ms cells cannot resolve a 10% difference; on one like host 1
they can, at least at 240 s (at 30 s it is not measured). Which kind of host we get is luck. Absolute timer1ms and wake
numbers from one host must not be printed as "c7i.2xlarge" numbers. This is why every round now has two hosts.

## Host checks: rules and changes
The two checks that run before a paid round (`scripts/host_check.sh`, `gate` and `combos`). Newest last.

- **2026-12-18, combination check skips glommio-preempt10us.** Both checks failed that day on the same setting. Round 1: 62 of 80
  runs of `glommio-preempt10us` did not finish (0 of 10 on echo64, timer1ms and wake on both hosts; spawn 10 of 10 and 8 of 10).
  In the `combos` check 39 of 52 runs with it hit the 30 s limit; none of the other 1742 did. The setting is listed in
  `configs/round3/skip`, which `scripts/round3_combo_check.sh` and `tests/round3_combos.rs` both read: a listed setting is in no pair.
  Reason: a hang has no exit code to expect, and 13 of the 52 runs passed, so expecting 124 would make the check a coin toss.
  `configs/round1/screening.trials` is frozen and keeps the setting. A skip row needs a reason, and a setting that exists.
- **2026-12-18, a hung child fails the test in 30 s and names the pair.** `tests/round3_combos.rs` ran the binary with no limit; the
  `gate` check stood still for 80 minutes in one `glommio-knob spawn` process. Each run is now killed after 30 s, as in the script,
  and the test says `hung, killed after 30 s: <pair>`.
- **2026-12-18, `gate` uploads its log while it runs.** `gate.txt` went up only after `local-checks.sh` returned, so the hang left
  nothing. The checks now run under `timeout -k 30 100m`, the log is uploaded every 30 s and on TERM, and `gate.txt` always ends with
  `sha=<sha> exit=<code>`, 124 after a timeout.
- **2026-12-18, gate cap 90 to 120 minutes.** The 100 minute timeout needs room for the setup and the notifier step. The launcher
  cap is 0.8 (0.8 x 151 = 120.8 min, so it allows 120), which makes the caps of `gate` and `combos` together $2.00: the test now
  says "within $2", not "under $2". Most one gate host costs: 120 min = $0.71 at $0.357/h (was $0.54 for 90 min). Both checks
  together at most $1.78.

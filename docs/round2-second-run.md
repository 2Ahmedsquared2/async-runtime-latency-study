# Round 2, second run: what changes, and why

Written 2026-12-14 04:38Z, before the second run is launched. The first round-2 run finished at 00:21Z that day and its raw
files have been on a public branch since 00:24Z; no analysis of them is on record. (`results/round2/report` on that branch is
the empty placeholder of 2026-12-10, not a report of the run.) The pilot read at the end was added after this page was pushed. `docs/round2-preregistration.md` stays as it is. This page is the registration of the second run: the same
rules, with the differences below. Nothing here may change after the second run starts.

Not a perfectly blind start: on 2026-12-13 at about 17:40Z, two result files of the first run (`tokio-mimalloc` and
`smol-mimalloc`, echo64, rep 1) were opened to check that the mimalloc builds worked, and their p50 (for one also the p99)
was written down. No base run and no timer1ms run was opened.

## What changes
| | First run | Second run | Why |
|---|---|---|---|
| Measured time, timer1ms | 240 s | 30 s (`MEASURE_S_timer1ms=30`) | at 240 s, round 1 takes about 59 h per host and round 2 about 18 h |
| Hosts | 2 | 1 | cost; and the frozen rules have no rule for two hosts |
| Active knobs | 4 | 8 | the four io_uring knobs were wired on 2026-12-13, after the first run had started |
| Code | before the bug fixes | after them | 38 bugs found in the audit of 2026-12-13 |

All other measured times stay at 10 s, warm-up at 1 s, 10 runs per cell, both passes (`aws-unpinned`, `aws-pinned`).
Round 1 uses the same times, unpinned only. The two runs are never pooled.

## Checked against the frozen text
- **Metric, test, margin, n, Holm, seeds, exclusions:** unchanged, and `scripts/round2_verdict.py` is not touched.
- **Measured time:** the frozen text sets none. It does say a timer1ms run holds "about 2,900 samples", with about 29 in the
  tail. That is a 3 s run: round 1 has 2,899 to 2,911 samples per smol run and 1,351 to 1,438 per tokio run. The 240 s
  came 26 minutes after the freeze (PR 40), only to give p99.9 its 100,000 samples, and the frozen text calls p99.9
  exploratory. At 30 s, the local runs hold about 14,500 samples for tokio (145 in the tail) and 29,800 for smol (298).
- **One host:** with one host the script prints the pre-registered report. With two it prints a table per host marked
  exploratory, because the frozen text has no rule for several hosts.
- **Eight knobs:** the family is every active knob, so it grows from 13 contrasts per label to 29 (seven knobs on four
  workloads, `uring-regbuf` on echo64 only). Holm is stricter and power is lower than the frozen page's figures,
  which are for 12. With 10 runs per arm every contrast still passes the INSUFFICIENT POWER rule.
- **The sentence that does apply:** "A change after the first measured run is a new, named analysis, reported as
  exploratory." The first measured run has happened. Read strictly, the second run is exploratory under the old page,
  whatever its settings. It is therefore named "round 2, second run" and registered here before its data exist. Until
  Ahmed decides otherwise, the article calls it exploratory and says why.

## What is lost
- No p99.9 for timer1ms, in any round: 30 s gives 14,000 to 30,000 samples and the rule needs 100,000. It prints `n/a`.
- A noisier p99 for timer1ms: it rests on an eighth of the tail samples that 240 s gives. How much noisier on the
  benchmark host is not measured. In the local 30 s runs the spread between runs (sd of log p99, 10 runs) was 0.001 for
  tokio but 0.47 to 0.51 for smol. Above about 0.15 a 10% difference cannot be resolved with 10 runs, so expect
  INCONCLUSIVE for smol's timer cells.
- Any measure of how much two hosts differ.

## What one host lets the article say
- It can say: on this one c7i.2xlarge, in this run, this knob changed p99 by this ratio against its own base. The interval
  covers the spread between runs on that machine and nothing else.
- It cannot say that the ratio holds on another c7i.2xlarge, or give a range between machines.
- Absolute latencies from two rounds are not compared, since each round gets a new host. Only ratios to a base
  measured on the same host in the same round are used.
- A round-2 winner measured again in round 3 is a check on a second machine. That is agreement or disagreement, not an
  estimate of the spread between hosts.

## The wake notifier and a pinned tokio
The `wake` workload has one extra thread, the notifier, that wakes the runtime. The rule (`src/placement.rs`): it may use the
CPUs the process started with, minus the runtime's own. On the first check host, glommio, compio and smol pinned to CPU 1 kept
it off CPU 1, while `tokio-pinned` let it use all eight. Looked at before round 1; nothing is changed, because:
- `tokio-pinned` starts one worker per CPU, so no CPU is free of workers. The rule, given all eight, also falls back to all eight.
- The code under test runs in `block_on` on the main thread, which is not pinned in `tokio-pinned` or in `tokio-base`. The
  workers are not what is being woken.
- By the code, the notifier has the same CPUs in `tokio-pinned` as in `tokio-base`, the only trial it is compared with. The
  next host check tests this.

What it does mean: `tokio-pinned` on `wake` shows what pinned, mostly idle workers do to an unpinned main thread. It is not "a
pinned task", and is not set beside `glommio-pin1` or `compio-pin1`. A later trial that pins fewer tokio workers than there are
CPUs would leave free ones; the rule must then count the workers' CPUs. No trial of rounds 1 and 2 does.

## Price of one host and of two
Worked out at $0.357 per hour (us-east-1 list price, c7i.2xlarge); only the overhead per cell is measured (1 to 2 s).

| Round | Assumption | Hours per host | One host | Two hosts |
|---|---|---|---|---|
| 1 | 78 trials, 10 runs, unpinned | 15.0 | $5.4 | $10.7 |
| 2 | 14 trials, 10 runs, both passes | 5.1 | $1.8 | $3.6 |
| 3 | up to 18 trials, a guess until round 2 is read | 7.2 | $2.6 | $5.1 |
| 4 | as round 3, only if valid | 7.2 | $2.6 | $5.1 |
| Comparison | 5 configs, 30 runs, both passes | 6.1 | $2.2 | $4.4 |
| Sum | | 40.6 | $14.5 | $29.0 |

Recommendation: one host for rounds 1 to 4, which pick settings, and two for the comparison, which carries the article's
headline: $16.7 in all. Two hosts need a rule for combining them, written before that run.

## How the first run may be read
As a pilot: "before the fixes, not comparable". Its use is limited now, so that it cannot steer the second run:
- allowed: run time per cell, failed runs, and the spread between runs of the `-base` trials;
- not allowed: any ratio of a knob to its base;
- it may correct the forecast above. It may not change trials, times, n, hosts or rules on this page.

## Closing list of every round
1. `status` shows every host DONE, then `collect` exits 0.
2. Index rows and failed runs are counted against the plan.
3. The analysis runs, and the report says which commit it used.
4. The run's key prefix goes on the upload role's deny list.
5. `teardown`, then read back that nothing with the run's tag is left.
6. Hours and dollars are written next to the forecast.

## Pilot read of the first run, added 2026-12-14 after the page above was pushed
**Pilot, before the fixes, not comparable.** Base trials only; no knob was compared with its base. Nothing above changes.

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
they can, at least at 240 s (at 30 s it is not measured). With one host, which of the two we get is luck. Absolute timer1ms
and wake numbers from one host must not be printed as "c7i.2xlarge" numbers. This supports two hosts for the comparison.

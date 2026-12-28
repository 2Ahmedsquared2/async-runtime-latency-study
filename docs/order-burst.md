# Order burst

How long does an urgent order take to leave while a burst of market data waits to be read? `order-burst` asks that of all six runtimes. It was written with one question about `rt2` in mind: a task may complete 128 socket calls per poll and then goes behind the other ready tasks ([rt2.md](rt2.md)). What does an order pay for that place in the queue?

It is a binary of its own, `src/bin/order_burst/`, so the study's program does not change by it. [tick-to-order.md](tick-to-order.md) times the same path with one feed and no flood.

## What it can decide, and what not

This is the measurement before a change. It is exploratory: nothing here is registered, and it ranks nobody.

- It can say, for each trial on this machine, whether an order takes more than 1.5 times as long at p99 when other feeds have messages waiting, and how many microseconds later the order of `rt2` leaves than with the `select` that `rt2` already has.
- It does not say whether anything should be built. There is no go and no stop about that on the page it prints, only whether the run counts and the figures that a later change has to beat.
- It shows a delay and not its cause. The share of 128 calls is one possible cause, and the wait behind tasks that were ready first is another.

## What happens in a run

A mock exchange inside the process sends 64-byte feed messages on 8, 32 or 64 connections and takes 64-byte orders on one more, over loopback. The program has one task per feed, unless a trial says otherwise. One feed is the marked one: in each of its bursts one message, at a place that changes, asks for an order, and the task that reads it sends the order.

| workload | feeds | what they get | messages a second | orders in a run |
|---|---|---|---|---|
| `order-calm` | 8 | one message at a time, evenly spread, so nothing ever waits | 2,000 | 1,250 |
| `order-alone-10` | 8 | bursts of 10 on the marked feed; the others are open and silent | 625 | 687 |
| `order-alone-200` | 8 | the same with bursts of 200 | 12,500 | 687 |
| `order-alone-64x10` | 64 | bursts of 10 on the marked feed; the others are open and silent | 625 | 687 |
| `order-alone-32x200` | 32 | the same with bursts of 200 | 12,500 | 687 |
| `order-burst-8x10` | 8 | a burst of 10 for every feed at the same moment | 5,000 | 687 |
| `order-burst-32x10` | 32 | the same | 20,000 | 687 |
| `order-burst-64x10` | 64 | the same | 40,000 | 687 |
| `order-burst-32x200` | 32 | a burst of 200 for every feed at the same moment | 400,000 | 687 |

The repeat does not run `order-burst-32x10`. The program still has it.

The name of a flood is its feeds times its messages per feed. **The control of a flood is `order-alone` with the same feeds and the same burst size**: `order-alone-10` for 8x10, `order-alone-64x10`, `order-alone-32x200`. Until the repeat it was the one with 8 feeds for every flood; see [the repeat](#the-repeat-idle-states-off-and-a-control-for-each-flood). The 10 is a guess at an ordinary burst, not taken from recorded data. 200 was chosen because it is more than the 128 calls of a poll. In `rt2` a read from its own buffer now counts as a quarter of a call, so there a burst of 200 that has arrived fits in one poll.

In every flood and in every control a burst comes every 16 ms, and the measured part is 11 s. So a flood differs from its control in the other feeds and not in how long the program has waited, and the messages a second grow with the feeds. In `order-calm` an order is asked for every 4 ms, for 5 s. Until the first trials the time between bursts was not the same everywhere: see [what changed](#the-time-between-bursts-changed-after-the-first-trials).

The schedule follows from a fixed seed, is the same for every runtime, and does not wait for the program.

**How a flood is held back.** One thread cannot write to 64 connections at one moment. So it starts early, 25 us per feed, and writes the whole burst to the kernel. The program may already see the first message, but the check that every message goes through holds it there until the burst is out. Then all feeds are free at once. The hold is 200 us with 8 feeds and 1.6 ms with 64. It has two effects on every trial:

- a runtime that sleeps is already awake when the burst is released, so waking up is not in these delays. This holds for a flood and its matched control, which are held equally long. A control with 8 feeds is held for 200 us and a flood of 64 for 1.6 ms, so a program that wakes slowly can be late in that control and awake in the flood;
- the time it is held is in `cpu_ms`.

All programs get the release at the same moment, but not with the same work behind them. This follows from the source and was not measured:

- `rt2` and `tokio-buffered` can have read a feed's whole burst before the release, the others one message of it. In a control that feed is always the marked one, in a flood it is usually another.
- `monoio` and `compio` hand their reads to the kernel beforehand, so the first read of each feed can finish during the hold.
- The timer of `glommio-latency` is 100 us, shorter than any hold. It should always have fired by the release, and then the trial makes way after its first message.

So a ratio is for one trial against its own control. Do not compare the ratios of two runtimes with each other.

Every byte of every feed message and of every order is compared. A wrong, missing or extra one ends the run with exit code 1 and no record.

## The two delays

- **From the due time** (`p50`, `p99`): from the moment the marked message should have been out until the exchange has read the whole order. This is the headline. A burst that the exchange released late makes it larger.
- **From the hand-over** (`order_from_sent_p50_ns`, `order_from_sent_p99_ns`): in a flood from the moment the burst was released, otherwise from just before the marked message's burst was written. **The ratio and the saving use this one**, so that a late exchange is not charged to a runtime. If the kernel did not take all of a burst because the program had not read the one before, that wait stays in.

wrk2, the open-source HTTP load generator, does the same: it counts from the time a request should have been sent, and prints the "uncorrected" delay from the real start beside it. It has one kind of request and no urgent one, which is what this adds.

| field | meaning |
|---|---|
| `hist_base64_v2`, `order_from_sent_hist_base64_v2` | the whole histogram of each delay |
| `order_waiting_feeds` | entry n: the orders whose message was taken while n other feeds were not read to the end of that burst |
| `order_waiting_feeds_p50` | the median of that |
| `order_foreign_messages_p50`, `_p99`, `_max` | messages of other feeds that the program handled between the release of the marked message and taking it, counted from 1 us before the release (since 2026-12-27; null for tokio with several threads) |
| `order_send_lag_p99_ns` | how late the exchange was |
| `order_feed_read_per_s` | feed messages read per second in the measured part |
| `order_feed_kept_up_pct` | feed messages read in the measured part, of those sent in it |
| `order_feed_delay_p50_ns`, `order_feed_delay_p99_ns` | from the due time of a feed's burst until its last message was read: what the other feeds pay |
| `order_program_cpus` | the CPUs that the program could use |
| `cpu_ms` | CPU time in the measured part without the exchange's two threads, which never sleep |

Counting the feeds that wait costs each feed one atomic add per burst, and the marked message one load before its order leaves (two in `order-calm`), whatever the number of feeds. Since 2026-12-27 each message of another feed also costs one load and one store, not atomic together, on a counter with a cache line of its own, and the marked message one load and one store before its order leaves. The exchange reads that counter 1 us before each release, so the first count after a release has to fetch the line again. At the end of its burst each feed also reads the clock and records its delay in a histogram of its own. In a flood up to 63 other feeds do that before the marked one, in a control none. The code is the same for every runtime. About 0.1 us a feed is an estimate, not a measurement.

## When a run or a trial has no result

- **A late run** is left out: the p99 of the exchange's own lateness is over 50 us. It is one number for every trial and workload, so it does not depend on how fast the runtime was.
- **A run whose bursts ran together** is left out too: a feed may not have been read to the end of one burst before the next one came.
- **SENT LATE**, **BURSTS RAN TOGETHER** or **n of 20 RUNS**: more than 2 of a trial's 20 runs in a workload are left out or missing, counted together. The words say which it was.
- **FEEDS BEHIND**: any run read under 99% of its feed messages in time. A runtime that sends orders early and drops behind on the feeds has not solved anything.
- **TWO GROUPS**: the runs fall into a fast and a slow group, and one median would describe neither.
- **HELPERS ON A MEASURED CPU**: smol's own threads could use a CPU that is measured, or one that shares a core with the exchange.
- **NO QUEUE**: a flood says something only if other feeds were waiting. In every valid run, at half of the orders or more, at least a quarter of the other feeds must have had unread messages when the marked one was taken.
- **FEEDS READ FIRST**: `smol-biased` and `glommio-latency`, by name, can read the other feeds before the marked one, and then few are left to count. They get this note in place of NO QUEUE when their median p50 from the hand-over is over twice the one of their control. No other trial has this exception.

The exact limits of the three new ones are in [the rules of the repeat](#rules-written-before-the-run).

**Runs that hang or fail** are counted in the row of their trial and named at the end of the page with their reason, and none is repeated. A run hung when orders or feed messages were still missing 10 s after its end, or when it had to be stopped from outside. That happens 20 s after its planned end.

Expect some from `glommio-latency`. In glommio 0.9.0 the executor starts its preemption timer and looks at it before it has run a task. If the timer has fired by then, it takes the empty round for "nothing to do" and parks, with ready tasks in its queues. With `Latency::Matters(100 us)` that timer is 100 us, so a short pause of the thread is enough. In trials on shared CI machines:

| program | runs that hung |
|---|---|
| glommio as it is | 2 of 398 |
| with a log of its sleeps, on three machines | 5 of 398, 65 of 350, 52 of 364 |
| with a change: no parking while a queue has work, on three machines | 0 of 1,198 |
| with the log, and the timer at 100 ms in place of 100 us | 0 of 398 |
| `glommio-one`, with the log | 0 of 400 |
| a pause of 300 us planted at that place | 19 of 20 |
| the same pause, with the change | 0 of 20 |

These are from before the change of the interval. With the present one `glommio-latency` hung in 1 of 30 runs at 32x200; the cause of that one was not traced.

The trial stays as it is, because this is the tool that glommio ships, used as meant.

## The table

`scripts/order_burst_table.py` divides the median p99 from the hand-over in each flood by the same trial's in its control, per host, with a 95% bootstrap interval. Whole interval above 1.5: `delay`. Whole interval at or below 1.5: `none`. Otherwise `open`. In the row of `rt2-base` it also prints the saving: its p99 from the hand-over minus that of `rt2-biased`, in microseconds.

The last column names the runs that a ratio does not have, of the flood and of its control: `none, 2 hung`, or `none, 1 failed in the control`.

The table refuses to print anything when the files do not belong together. With more than one index each must be in a folder `host-<n>`. It also refuses more than one commit, the same seed on two hosts, two binaries on one host, a run that is there twice, and a run that failed and is there too. Two hosts may have different binaries, because each builds its own.

Its first line says whether the run counts:

- **`RESULT: valid for plain, plain-held, rt2-base and rt2-biased on 2 hosts`**, followed by the rows that carry a note or have no figure. It says that the run can tell a delay from none. It says nothing about any other row.
- **`NO RESULT`**: a host whose idle states are not shown to be off in parts B and C, or whose runs left their planned order. Also: not two hosts, or `plain`, `plain-held`, `rt2-base` or `rt2-biased` has no figure in a flood or its control.
- **`NONE`**: the run cannot tell a delay from no delay, whatever `rt2` shows. One of those four had no queue in a flood, or `plain` or `plain-held` did not come out as it must. `plain` has no runtime and asks the marked feed first, and must be `none` in every flood on both hosts. `plain-held` is the same loop with a planted fault, it keeps the order until no feed has anything left, and must be `delay` in all of them.

`plain-held` is not fast in the controls either. It sends an order only after one turn over all feeds that found nothing, and that turn grows with the number of feeds. With 64 feeds its p50 from the hand-over in the control was 125 to 143 us on shared CI machines. So the flood has to hold the order for longer than that turn before the ratio shows it. The tests ask for more than twice the p50 of its own control in every flood.

### Why the limit for `plain` is 1.5 too

Every trial is called `delay` above 1.5, and that word should mean that other feeds held the order up. `plain` cannot hold it up for long: it asks the marked feed before every message of another one, so an order waits for one foreign message at most. What `plain` still loses in a flood is what the flood costs any program, for example reads that find their data in no cache. As long as that stays at or below 1.5, a ratio above 1.5 needs another cause. If `plain` itself were above it, a `delay` of a runtime could be that cost alone. So the two limits are one number, and `plain` cannot get a wider one of its own.

### `plain` runs first, and can end the run

A valid run needs `plain` within its limit, so each host runs `plain` and `plain-held` before the other trials, in all eight workloads, and judges `plain` on its own records. Only [part A](#three-parts-on-each-host) comes before them. The other 15 trials run only if `plain` is `none` in all three floods, each with a queue. Otherwise the host stops there:

- `plain` is above 1.5 in a flood, or its interval reaches above it: `NONE`.
- `plain` had no queue in a flood: `NONE`. (Added 2026-12-26. Before that such a host went on, and the page said `NONE` at the end.) Where `plain` also lacks a figure on that host, in any flood or control, that is named first, as `NO RESULT`.
- `plain` has no figure in a flood or its control, for any of the reasons above: `NO RESULT`.
- the idle states are not shown to be off, or the runs left their planned order: `NO RESULT`.

`plain-held` never stops a run. It is judged at the end with the rest. The price of the two stages is that the first two trials are not mixed in time with the others. Each trial is compared only with its own control, which is in the same stage.

**A stop is possible.** With the present design `plain` stayed under the limit in the trials below, on shared machines. How it does on the measured host is not known.

## The time between bursts changed after the first trials

When this section was written no run on a measured host had been made. The interval changed after trials on shared CI machines had put `plain` above its limit, and the change makes a stop less likely. **The 1.5 did not move**, neither for `plain` nor for the others.

Before, the messages a second were kept equal, so the bursts came less often with more feeds, and the control did not follow:

| flood | between bursts, flood | between bursts, control | `plain`, machine 5 below |
|---|---|---|---|
| 8x10 | 2 ms | 2 ms | 1.02 (0.94 to 1.08) |
| 32x10 | 8 ms | 2 ms | 1.46 (1.35 to 1.53) |
| 64x10 | 16 ms | 2 ms | 1.95 (1.78 to 2.04) |
| 32x200 | 16 ms | 4 ms | 1.12 (1.02 to 1.18) |

A program that sends an order eight times less often may be slower for that alone. A review found this after the trials. These are the figures of `plain` at 64x10 from before the change:

| machine | runs | `plain` at 64x10, old intervals |
|---|---|---|
| 1 | 5 | 1.50 |
| 2 | 5 | 1.26 |
| 3 | 20, short | 1.54 (1.48 to 1.58): stop |
| 4 | 20, short | 1.91 (1.75 to 2.01): stop |
| 5 | 20, short | 1.95 (1.78 to 2.04), with wider limits set there to test the second stage |

On machine 5 the 1.46 at 32x10 would have been a stop too, because its 95% interval reaches above 1.5. On machines 3 to 5 a run was 1 to 3 seconds long. Three more first stages ran beside them and say nothing about `plain`. In one the slow program was planted under the name `plain` (4.18 at 8x10). In one a busy program was planted on the CPU of the feed thread, and `plain` had no figure because its runs were sent late. In the third the program refused all 280 runs, because that machine pairs its CPUs 0,2 and 1,3.

**Why 16 ms.** It is what 64x10 and 32x200 had already. 64 feeds are held for 1.6 ms, a tenth of it, which is the most that a test allows; of 8 ms it would be a fifth. A burst must also be read before the next one comes, and at 32x200 the p99 of `plain`'s feed delay was 10.3 ms on machine 3 (median of 20 runs).

### The trial of both designs

Six shared CI machines, 20 runs of 5 s for each figure, old and new controls mixed in one random order. This is a trial and no claim about speed. The first figure is the flood against the new control, 16 ms in both. The second is the same flood against the old control, with 2 ms (10 messages) or 4 ms (200). Only 64x10 and 32x200 had 16 ms in the old design too, so only there is the second figure the old design's ratio.

| machine | CPU | trial | 8x10 | 32x10 | 64x10 | 32x200 |
|---|---|---|---|---|---|---|
| A | Xeon 6973P-C | `plain` | 0.98, 1.55 | 1.02, 1.60 | 1.08, 1.71 | 1.04, 1.09 |
| B | Xeon 6975P-C | `plain` | 1.03, 1.58 | 1.04, 1.60 | 1.08, 1.66 | 0.98, 1.06 |
| C | EPYC 9V74 | `plain` | 1.04, 1.38 | 1.10, 1.46 | 1.16, 1.55 | 1.01, 1.03 |
| D | EPYC 9V74 | `plain` | 1.01, 1.33 | 1.06, 1.39 | 1.09, 1.43 | 1.00, 1.03 |
| E | Xeon 6975P-C | `plain` | 1.00, 1.50 | 1.06, 1.59 | 1.13, 1.70 | 1.02, 1.07 |
| F | EPYC 9V74 | `plain` | 1.02, 1.30 | 1.05, 1.34 | 1.08, 1.38 | 1.01, 1.03 |
| A | Xeon 6973P-C | `rt2-base` | 3.20, 3.96 | 10.40, 12.88 | 19.37, 23.98 | 19.86, 22.42 |
| B | Xeon 6975P-C | `rt2-base` | 2.56, 3.26 | 7.21, 9.16 | 13.36, 16.97 | 15.57, 17.00 |
| C | EPYC 9V74 | `rt2-base` | 3.65, 4.43 | 12.13, 14.73 | 23.19, 28.17 | 20.97, 23.86 |
| D | EPYC 9V74 | `rt2-base` | 3.52, 4.22 | 11.99, 14.38 | 23.08, 27.68 | 21.65, 23.11 |
| E | Xeon 6975P-C | `rt2-base` | 2.38, 3.12 | 7.18, 9.39 | 13.32, 17.43 | 16.03, 18.32 |
| F | EPYC 9V74 | `rt2-base` | 3.52, 4.03 | 11.60, 13.30 | 22.73, 26.07 | 20.30, 21.42 |

With the new control the 95% interval of `plain` is under 1.5 in all 24 cells; the highest upper end is 1.26. At 64x10 with the old control it is wholly above 1.5 on A, B, C and E, reaches above it on D, and is under it on F. The new control makes every ratio in the table smaller, also those of `rt2-base`.

The new control against the old one, with no flood in either, shows the longer wait alone. Its p99 was 1.28 to 1.58 times as long for `plain` with 10 messages and 1.02 to 1.08 with 200; for `rt2-base` 1.15 to 1.31 and 1.05 to 1.14.

A run of 5 s has 312 orders, so its p99 rests on about 3, and in the old controls on 25 or 12. Part of the difference between the two controls can come from that, and the trial cannot tell how much. One of the 1,920 runs was sent late, by 1.0 ms (`plain`, 64x10, machine D), and is left out.

**Is a burst read before the next one comes?** All 20 trials ran at 32x200, 5 runs of 11 s on each of six machines, again shared ones. The slowest p99 of a feed's delay in any run was 10.1 ms (`plain-held`). `plain` had 9.4 ms there, and 11.3 ms in one of the 5 s runs above. All are under 16 ms. A p99 does not show the slowest 1% of bursts, so one of those may have run into the next. 599 of the 600 runs ended; the other is the hung one of `glommio-latency` named above, and it has no figure.

On machines 3 to 5 and in the trials of this section the exchange's two threads shared one core. On the measured host each should have its own.

## The first design had no queue

The first design sent the bursts of the feeds one after the other, 8 us apart, 200 messages each. A program that needs under 40 ns a message would have finished each burst before the next one came. No queue would have formed, and "no delay" would have said nothing. That is why a flood is now released at once, and why the record counts the feeds that wait.

Changed at the same time:

- bursts of 10, with a control of their own;
- one limit of 50 us for lateness. Before, a run was late above 10 us and a tenth of its own p99, which threw out fast runs and kept slow ones;
- both hosts and all four needed trials must be complete, with at most 2 of 20 runs lost;
- the page no longer ends with a decision about building.

The two stages and their stop rules came later, after the trials on machines 1 and 2, and the one time between bursts came last. The limit of 1.5 is from the first design.

## What each runtime was given

Each runtime runs once as a plain program, and once more with each tool it ships for work that must not wait.

| runtime | tool | trial |
|---|---|---|
| tokio | `task::unconstrained`: no share of calls to use up | `tokio-unconstrained` |
| tokio | `select!` with `biased`: one task for all feeds, the marked one asked first | `tokio-biased` |
| smol | two executors, as in the `priority` example of async-executor | `smol-priority` |
| smol | `future::or`, the marked feed first | `smol-biased` |
| glommio | a task queue with `Latency::Matters`, and `yield_if_needed` after each message | `glommio-latency` |
| monoio | `select!` with `biased` | `monoio-biased` |
| compio | ships none | none |
| rt2 | `select`, which asks the first one first, except after that one has used up the 128 calls of a poll | `rt2-biased` |

Asking the marked feed first helps less than it sounds. Where a runtime has no share of calls (smol, monoio), one poll of the other feeds goes on until they have nothing left, and only then is the marked one asked again.

Every runtime has one thread for the program, on CPU 3. smol's own threads are started from a thread that may not use CPU 3, so they never run there; the sibling of CPU 3 is not reserved and they may run on it. glommio starts a thread for the program itself, and the main thread waits for it; that one is not pinned and may use CPU 3. Each record lists every thread with the CPUs it may use. `rt2` never sleeps by default and the others do; `rt2-park` sleeps as they do.

The first run also had `tokio-base` (tokio as it comes, with a thread per CPU but not on the exchange's two cores), `rt2-aa` (`rt2-base` again, to show the noise) and `rt2-noahead` (`rt2` with one message per call). The repeat has none of them.

`rt2` also reads all that waits on a socket with one call, the others one message per call. `tokio-buffered` is tokio with that: each feed is read through tokio's `BufReader` of 32 KiB, as much as `rt2` reads ahead. There is no buffered `tokio-biased`, because no further trial fits into the time of the run. So `rt2-biased` against `tokio-biased` is not an even comparison: one reads ahead and the other does not.

## Running it

Linux with io_uring, and three free cores: two for the exchange, one for the runtime.

    cargo build --release --locked --features rt2
    ARL_ORDER_CPUS=2,4 ARL_KNOBS='{"pin_core":3}' target/release/order_burst rt2 order-burst-64x10 1 11 out.json

The CPUs here and in `configs/order-burst/trials` are those of the measured host, where 2, 3 and 4 are three cores. Look at `/sys/devices/system/cpu/cpu*/topology/thread_siblings_list` before you run it elsewhere. The program refuses to run when `pin_core` is on a core of the exchange, or when it cannot read which CPUs share one.

All three parts, and then the table. As root, because the idle states of CPUs 2, 3 and 4 are turned off after part A, and they stay off until the next start of the machine:

    TRIALS=configs/order-burst/trials VERSION=order-burst REPS=20 \
      WORKLOADS="order-calm order-alone-10 order-alone-200 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200" scripts/order_run.sh run
    python3 scripts/order_burst_table.py results/order-burst/index.csv --trials configs/order-burst/trials

Part A and the first stage have 82 minutes of warm-up and measuring, and all 2,900 runs have 8 hours and 52 minutes. Starting the runs comes on top: with an assumed 2.1 s each, about 18 minutes and 1 hour 42. A machine that shows no idle states on CPUs 2, 3 and 4, as most virtual ones, ends before the first run with `NO RESULT: idle states` in the status file. With the index of one host the first line is `NO RESULT: 1 of 2 hosts`, or `NONE` if `plain` was over its limit; the tables below it are printed either way.

`ROUND=order scripts/round2_launch.sh plan` prints the plan for the same on two c7i.4xlarge hosts, with the cost of the whole and of the first stage. The hosts have the seeds 3 and 4 (the first run had 1 and 2), a host ends itself after 730 minutes at the latest, and the budget is $20. It takes no other numbers.

## The repeat: idle states off, and a control for each flood

The first run on measured hosts (commit 521024eb) left three things open.

- **`order-calm` came out in two groups.** For every trial that sleeps, some of the 20 runs had a p50 near 20 us and the others near 140 us, with few between. A median over such runs shows how many fell on each side and not the runtime. The hosts ran as they come: the idle states of the CPUs were on, and no record says which state a CPU was in. That they are the cause is likely and was not shown.
- **The control was not the flood without the other feeds.** It had 8 connections and was held for 200 us; floods of 32 and 64 feeds are held for 800 us and 1.6 ms.
- **smol's own threads could use the runtime's CPU**, and no record says where they ran.

The repeat is one more launch on two hosts of the same type. It is exploratory like the first: nothing is registered and nobody is ranked. Its rules and three predictions are in this section, committed before the launch. The two runs are never pooled, the table refuses records of two commits, and the figures of the first run stay as its own table printed them. Another launch would need a section of its own.

**All results of the first run were known when the rules and predictions were written**, those of `rt2` included, and the trials and floods to leave out were chosen with them in view. `tokio-buffered` was kept because its p99 at 32x200 was below that of `rt2-base` on both hosts: without it the repeat would flatter `rt2`. These bear on the rules:

- `plain` was `none` and `plain-held` was `delay` in every flood on both hosts.
- The hosts disagreed on 5 of 80 verdicts.
- Every planned run was there and in its order.
- The p99 of the feed delay was at most 3.3 ms in any run. The largest delay was not recorded.
- The two-groups rule also marks rows outside `order-calm`, five on one host and six on the other. Nine of the eleven are smol trials with 8 feeds; the others are one of `tokio-biased` and one of `rt2-park`.

### What changes

| | first run | repeat |
|---|---|---|
| idle states of the three measured CPUs | as the host comes | every state but polling is turned off, after part A |
| smol's own threads | could use the runtime's CPU | cannot |
| control of a flood | 8 feeds | the feeds of the flood; the control with 8 feeds is still run |
| trials | 20 | 17: without `tokio-base`, `rt2-aa`, `rt2-noahead` |
| floods | four | three: without 32x10 |

`tokio-base` uses twelve CPUs. Turning the idle states off on all of them would make the sibling of the runtime's CPU poll, which changes every other trial. Nothing else on the host is tuned: no CPU is isolated and nothing is moved. The siblings of the three CPUs keep their idle states.

The time between bursts, the schedule, the lengths, the 20 runs in shuffled blocks, and the limits (1.5, 50 us, 99%, 2 of 20) are those of the first run.

### Three parts on each host

| part | idle states | what runs |
|---|---|---|
| A | on | `order-calm` for `tokio-one`, `smol-one`, `glommio-one`, `monoio-one`, `compio-one`, `rt2-park` and `plain`; `order-alone-10` for `tokio-one` and `smol-one` |
| B | off | `plain` and `plain-held`, all eight workloads; the host stops here if `plain` is not within its limit |
| C | off | the other 15 trials |

Part A is there to show the cause and not to suppose it. Its records are kept apart and are in no other table.

Between A and B, once the states are off, a command that does nothing runs once on each of the three CPUs. Linux counts an idle state when the CPU leaves it, and turning the state off does not wake a CPU that is in it. Without this step a sleep from before the switch-off could be counted in the first run of part B, and a good host would be refused. A host on which the command fails is `NO RESULT` and stops.

### What the records say now

| file or field | meaning |
|---|---|
| `order-state-before.txt`, `-after.txt`, `-end.txt` | the idle states of the measured CPUs and their siblings before part A, after the tuning and after the last run |
| `order-tune.txt` | the states read back after they were turned off |
| `order_idle` | per run, for the two CPUs of the exchange and the runtime's: each idle state, whether it was off at the start and at the end, how often the CPU entered it and for how long |
| `order_threads` | per run, every thread of the process at the end: its name, the CPUs it may use, the CPU it ran on last, its CPU time, and how long it was ready without a CPU. `main` marks the main thread, `runtime` the one that ran the runtime |
| `order_feed_delay_max_ns` | the largest delay of a feed's burst in the measured part |

The idle states are read before the first message and after the last one, the threads only after it. Nothing is read in the measured part. The times of a thread count from its start, so they include the warm-up.

For every runtime but glommio the thread marked `runtime` is the main one, and the list is made once the exchange has ended. glommio's thread is gone by then. It makes the list itself, after its last task has ended. The exchange's order thread can still be in that list; it is pinned to its own CPU.

### Rules, written before the run

- **Idle states.** A host counts only if its states were read back as off, and if no record of parts B and C shows a state above polling that was on, or that a measured CPU entered. Otherwise the first line is `NO RESULT` for that host. A host that shows no idle states stops before it measures anything. A host that stops because of its idle states sends that as its answer, as it does after part B, so that the other host can be ended: one host alone gives no result.
- **Order of runs.** The runs of each part must stand in the order that was written before its first run, and the parts in the order A, B, C. A run out of that order, or one that was not planned, is `NO RESULT`. A planned run that is not there is no fault of the order. It counts as a missing run.
- **A burst is read before the next one comes.** A run in which a feed's largest delay reaches 16 ms less the hold is left out and counted with the late and the missing runs. More than 2 of 20: `BURSTS RAN TOGETHER`, and the row has no figure. In the trial on shared machines `plain` had 3 such runs of 20 in one cell, one more than the rule allows; on a measured host that would end the run after its first stage.
- **Two groups.** The runs of a cell are sorted by their p50 from the hand-over. The widest step between two neighbours is looked for only where at least 2 runs lie on each side, so that one far run cannot hide a split of the others. If it is a factor of 2 or more, the row says `TWO GROUPS` and gives the runs and the medians of each group. It has no single median, and no ratio is made with it. One run apart is named and changes nothing.
- **Control.** `delay`, `none` and `open` are against the control with the feeds of the flood. The ratio against the control with 8 feeds is printed beside it and has no verdict.
- **smol.** A smol row has a figure only if none of smol's own threads could use the runtime's CPU or a core of the exchange in any run. Every row of every trial says how many other threads could use the runtime's CPU and how much CPU time they had, and how long the runtime's thread was ready without a CPU. Both say `runtime's thread not seen` when a run of the row does not mark exactly one thread as the runtime's, or marks the main one for glommio. That changes no delay and no verdict.
- **Two hosts.** A verdict that differs between the hosts is listed as such and is not a verdict of the run.
- **`valid`** names the four trials it covers and the rows that carry a note.

The 2 times and the 2 runs of the two-groups rule were chosen on the records of the first run: there the rule marks every sleeping trial in `order-calm` on both hosts and none of the six that never sleep.

### Three predictions

- **P1.** In part A the six trials that sleep are `TWO GROUPS` in `order-calm` on both hosts, at least five of six on each, and `plain` is not.
- **P2.** In parts B and C no trial is `TWO GROUPS` in `order-calm`, on either host.
- **P3.** In part A, the runs of the slower group entered an idle state deeper than the first one on the runtime's CPU at least ten times as often (median of `entered`) as the runs of the faster group.

P1 and P2 together: the two groups go with the idle states, on these hosts. P3 names the state. If P1 fails, the groups did not come back and nothing is shown about their cause. If P2 fails, the idle states are not the cause, or not the only one, and `order-calm` stays unquoted.

### What the repeat does not show

- Part A runs first and parts B and C after it, so idle states on and off are also two times of day. P3 is the part of the evidence that lies within one part.
- smol differs from the first run in two things, its threads and the idle states. The repeat does not separate them.
- Time that a helper thread spent on the sibling of the runtime's CPU is not measured. Its whole CPU time is, and bounds it.
- A CPU that polls and never sleeps may run at another clock speed. Do not set an absolute figure of the repeat beside one of the first run.
- `tokio-base`, `rt2-aa`, `rt2-noahead` and the flood 32x10 were not run again.

## What it does not show

It is one machine, loopback and a mock exchange: no network card, no encryption, no WebSocket, and no real exchange or account. The kernel does the receiving side of loopback on the exchange's CPU, which a network card would not. The program does nothing with a message but check it; a handler that does real work builds a longer queue.

A run has 687 orders in a flood or a control, so its p99 rests on about 7 of them (1,250 and about 12 in `order-calm`); only medians over many runs say something, and there is no p99.9 worth reading. Every run has the same schedule, so 20 runs show the noise of the machine and not of the schedule.

Runs on a shared machine, such as a CI runner, are called trials here. They show that the program works and nothing about speed.

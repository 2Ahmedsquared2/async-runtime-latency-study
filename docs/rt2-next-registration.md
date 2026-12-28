# The next paid round of `rt2`: two changes, and the order burst with every rival reading ahead

Written on 2026-12-27, before any run of it, and changed the same day after a review by a second reader, still before any run. The author has not reviewed this page yet. Nothing here is launched, and the launcher cannot launch it yet ([what is not built](#what-is-not-built-yet)).

Corrected on 2026-12-28, still before any run, and no threshold, count, cell, pair or price changed: compio gets a read-ahead of ours, because its own held bursts of 10 messages back ([reading ahead](#like-with-like)). The order launch comes first, so `wake` can drop a change only after it. No pair is judged after a failed control. The script refuses a file that is no data of these launches. The count of foreign messages starts 1 us before the release, and a planted wait is a minimum.

It asks two questions.

- **A. Before and after.** Two changes to `rt2` are being built. Each is timed against today's `rt2` on the same hosts, one by one. Which of them stays?
- **B. The order burst, like with like.** The first two order-burst runs could rank nobody, because `rt2` reads ahead and most rivals read one message per call ([order-burst.md](order-burst.md)). Here every rival reads ahead too, with a task per feed and with the order's feed asked first. After that a sentence about who is sooner is allowed, by the rule below and by no other.

| version | commit | what it is |
|---|---|---|
| `main` | `7ba00be8` | `rt2` on `main` on 2026-12-27 |
| `c0` | `COMMIT_C0` (not built yet) | `main` with a change in `src/rt2/` that does nothing and gives another binary: what the place of the code in memory does by itself |
| `c1` | `COMMIT_C1` (built, not reviewed or merged) | change 1: a read that is served from the read-ahead buffer counts as a quarter of one of the 128 calls of a poll, and `read_exact` is a future written by hand |
| `c2` | `COMMIT_C2` (built, not reviewed or merged) | change 2: replies are joined inside the runtime, one write for the requests that were read together. A program turns it on (`join_replies`); it is off by default |

Each of the last three is a commit whose parent is `main` above and that differs from it in `src/rt2/` only, tests and docs aside. A launch with a placeholder in this table is refused. If one change is not ready, the round runs with the other, its rows are left out, and nothing else changes. Both changes in one binary are not measured here: if both stay, the first figures of that `rt2` come from a later round.

## What was known before this page

Everything below, so the rules were set with it in view:

- Both order-burst runs, the first (commit `521024eb`) and the repeat (`c318d92a`), all trials. In the repeat `tokio-buffered` was sooner than `rt2-base` at p99 in the two bigger floods on both hosts, by about 7% at 64x10 and 29% at 32x200. That is why change 1 exists and why its target is that flood.
- The before-and-after rounds A24 and A27 with their spread, and the throughput rounds A26 and A28.
- **Change 1 on shared machines.** Four CI machines, all AMD EPYC, 8 repetitions each: at 32x200 the order's p99 was 21 to 27% lower than on `main`, `rt2-biased` was lower there too, spawn was 1 to 3% slower on three of the four, inside the noise. Nothing in the rules was taken from these figures, but they were known when the rules got their present form.
- The asked-first form of this page and the buffered twins only in short tests on shared machines, which check that they work and count messages (the table under [the turn](#like-with-like)). No run of `c2`, `c0` or this round on any measured host.

The margins below (2%, 5%, 10%, 15%) are those of A24 and A28 or were set here without a look at any figure of this round. What is predicted:

- **P1.** `c1-base` is better than `rt2-base` at 32x200 in the order's p99 and in the feeds' delay.
- **P2.** `c1-biased` is not worse than `rt2-biased` in the two bigger floods. The first form of this page predicted the opposite, for a change 1 in which a buffered read counted nothing: `rt2`'s own asked-first form relies on the 128 calls to hand the thread back. With a quarter the first future is asked again after at most 512 messages and not 128, so the risk is smaller and still there.
- **P3.** `c2` shows a higher peak in the throughput stage. Its order does not leave later in `order-alone-32x200`: the order goes out on a stream that has nothing read ahead, and such a write is not held.

**P2 and P3 can each drop a change.** The cells of the `-biased` rows and of `order-alone-32x200` count for DROP like every other. And as `main` was 29% behind at 32x200, a sentence that `rt2` is sooner than tokio in the biggest burst can only come from `c1`, and only if `c1` is KEEP.

## The three launches

| launch | hosts | what runs | blocks | estimate | limit | a host ends itself after |
|---|---|---|---|---|---|---|
| order | 2 x c7i.4xlarge | `configs/rt2/next-order.trials`: 34 trials, 7 workloads | 10 | $27.60 | $29.30 | 1,230 min |
| latency | 3 x c7i.2xlarge, ordinary and quiet pass | `spawn`, `wake`, `timer1ms`, `echo64`, `t2o-steady`, `t2o-burst`; 8 trials | 12, `wake` 24 | $7.00 | $8.10 | 125 min for `wake`, 328 min for the others |
| throughput | 2 x c7i.4xlarge | `echo64r`: the search and the ladder of A24; 8 trials | 20 | $5.30 | $6.00 | 252 min |

**$43.40 is the limit for all three, and the estimate is $39.90. Each launch is made once.** One whose data fails a check has no result. Making it again, as a whole, needs a dated line here and a new decision on the money: a second order launch would take the round past $50.

**The order launch is made first.** The planted fault, `plain` and `plain-held` are in it, and without them no change gets a verdict.

Where the figures come from:

- **Order.** A block has 208 runs: 29 trials in all seven workloads, four in `order-calm` alone and one in `order-alone-10` alone. That is 2,080 runs a host, 330 of 19 s (16 s measured) and 1,750 of 35 s (32 s measured), 1,125 minutes, and about 35 more for the start and four builds. In the repeat a run took about 2 s more than its warm-up and its measured part.
- **Latency.** In A27 a run took 12.8 s in `wake` and 17.0 s in the others, so 384 and 960 runs a host take 82 and 272 minutes. The estimate has 38 more for two starts, the reboots and eight builds.
- **Throughput.** In A27 a run took 81 s, so 160 runs take 217 minutes, and about 5 more for the start and the builds.

The latency and throughput launches are the stages of A24 and A27 with four versions in place of two. Their trials are `main-direct`, `main-direct-aa`, `c0-direct`, `c1-direct`, `c2-direct`, `main-park`, `c1-park`, `c2-park`, and for throughput the same with `spin` for `direct`. Tests, lengths, passes, hosts, the one output path and the ladder are those of A27. The pairs with epoll and spinning are left out. The rule is not A24's: every cell of this round is judged by the rule below.

### The order launch

The program, the exchange, the schedule, the hold and the checks of a run are those of [order-burst.md](order-burst.md). What differs from the repeat:

| | repeat | this round |
|---|---|---|
| measured part of a flood or a control | 11 s, 687 orders | 32 s, 2,000 orders |
| measured part of `order-calm` | 5 s, 1,250 orders | 16 s, 4,000 orders |
| orders behind a run's p99 | about 7 | 20 (40 in `order-calm`) |
| runs of a cell on a host | 20 | 10 |
| workloads | 8 | 7: `order-calm`, the three floods 8x10, 64x10 and 32x200, and the control of each |
| idle states of CPUs 2, 3 and 4 | on in part A, then off | off before the first run; there is no part A |
| seeds | 3 and 4 | 5 and 6 |

A block holds every trial of its stage once in each of its workloads, in an order that is shuffled for each block and host. **Two runs are only ever compared inside one block.** Each host builds the four versions from the commits of the table, in one source path, and every record names the commit and the sha256 of its binary. A host on which two versions give the same binary ends without a result.

**Stage 1** has five trials: `plain`, `plain-held`, `rt2-s1`, `rt2-s1-aa` and `rt2-s1-planted`. **Stage 2** has the other 29 and runs only if stage 1 passes on that host.

| trials of stage 2 | what they are |
|---|---|
| `tokio-buffered`, `smol-buffered`, `glommio-buffered`, `monoio-buffered`, `compio-buffered` | a task per feed, each feed read through the runtime's own buffered reader, compio's through ours |
| the same five with `-first`, and `tokio-buffered-first-ev1` and `compio-buffered-first-ev1` | one task holds all feeds and asks the marked one first; `-ev1` looks at the sockets on every turn. glommio's row is printed and stands in no pair |
| `tokio-buffered-aa`, `rt2-base-aa` | a second copy of the row without `-aa`, for the noise |
| `c0-base` | `rt2-base` on `c0`, for the place of the code |
| `rt2-base`, `rt2-first`, `rt2-park` | `main` with a task per feed, asked first, and with sleeping allowed |
| `rt2-biased`, `rt2-noahead` | `main` asked first by its own `select` alone, and with read-ahead off. In no rule of question B |
| `c1-base`, `c1-first`, `c1-biased`, `c1-park`; `c2-base`, `c2-first`, `c2-park` | the same rows on the two changes |
| `rt2-planted-small`, `rt2-planted-small-10` | `rt2-base` with a planted wait of 300 ns, in `order-calm` and in `order-alone-10` |

The three `-park` rows run in `order-calm` alone, by the `# only:` lines of the trials file. Its `# contrast:` lines are the pairs of question B and the copies.

## Like with like

**Reading ahead.** `rt2` reads up to 32 KiB that wait on a socket with one call. Every rival gets a reader with 32 KiB that goes to the socket only when it is empty. Four of them ship one: `BufReader` of tokio, smol (from futures-lite) and monoio, and `TcpStream::buffered_with` of glommio.

**compio's reader is written by this study.** The `BufReader` that compio 0.13.2 ships (compio-io 0.5.0) asks the socket again until a third of its capacity has come, also while whole messages lie in it unread. With 32 KiB a burst of 10 messages then waits for the next bursts, up to 16 of them, a quarter of a second, and the rows would have no figure in two of the three floods. So compio's rows use a small reader of ours (`CompioAhead` in `src/bin/order_burst/serve.rs`): one read of up to 32 KiB when the buffer is empty, and nothing else. A newer compio-io (0.10.1) reads again only when its buffer is empty. It is not used, because it would change every other compio trial and break the comparison with the stored records. A figure of these rows is one of compio with that reader and not of the reader that it ships, and a sentence about compio says so.

**Asked first.** One task holds all feeds and looks at the marked one before the others. tokio and monoio have `select!` with `biased`, smol has `future::or`, `rt2` has `select`. **glommio and compio ship nothing of the kind.** They get `future::or` of futures-lite, the function that smol's trial uses; it belongs to no runtime and asks its first future first. glommio's own tool, a task queue with `Latency::Matters`, ran in both earlier runs and is not run here: it hung in some runs for a reason that is in glommio ([order-burst.md](order-burst.md)), and it does not let one compare the same program.

**The turn.** Asking first is worth little when the task then reads every other feed to its end before it asks again. So in every `-first` trial each feed but the marked one hands the thread back after every message, and the marked one is asked before the next message of another feed. It is the same text for all six.

**The same text is not the same turn.** Asking the marked feed finds its message only once the runtime has looked at the sockets again, and how often it does that while a task keeps itself ready is a constant of each runtime. Messages of other feeds that are handled between the release of the marked message and taking it, at 32x200 (counted from 1 us before the release, so that the look at the count is in no order's time):

| runtime | from its sources | median of a run, six short test runs | what decides it |
|---|---|---|---|
| smol 2.0.2 | 1 | 0 to 1 | looks after each poll that was woken |
| monoio 0.2.4 | 3 | 0 to 3 | twice the number of tasks, plus one |
| `rt2`, `main` | 32 | 33 | 64 units of work, two for a message |
| tokio 1.54.1 | 61 | 61 | `event_interval`, 61 |
| compio 0.13.2 | 61 | 0 to 61 | `event_interval`, 61 |
| glommio 0.9.0 | up to 199 for each feed that it knows to be readable | 400 to 800 | runs its queue until it is empty or 100 ms are over |
| tokio and compio with `event_interval` 1 | 1 | 1 and 0 | the same loop |

The test runs were on shared CI machines, 25 orders each, and show counts, not speed. Why `rt2` shows 33 and not 32, and why compio's median is 0 in some runs and 61 in others, was not looked into. What follows from the table:

- **A lead or a lag in the asked-first form is one with this text and with these constants.** Every record has the count of its run (`order_foreign_messages_p50`, `_p99`, `_max`), and the report prints it beside each `-first` row.
- A user who writes this loop on tokio or compio would set the interval to 1. So both have a second asked-first row, `-ev1`, and `rt2` has to be ahead of both.
- glommio has no such setting that this page knows of, and no order is quick behind hundreds of messages. Its `-first` row is printed, and no sentence is made about it.
- The feeds pay for the turn, each runtime differently. So the feeds' delay of a `-first` pair is printed without a word.
- `rt2-biased` is printed beside `rt2-first` and enters no sentence.

**Settings.** Every runtime has one thread on CPU 3 and its defaults otherwise. The settings that the latency rounds tuned were tuned for other tests and are not applied; so a lead here is a lead at defaults.

**Awake or asleep.** `rt2` never sleeps by default and the rivals do. In a flood and in its control every program is held awake until the burst is out, so this plays no part there. In `order-calm` it does: there `rt2-park` stands against the rivals, and `rt2-base` is printed.

## The figure and the rule

For each run: the p50 and the p99 of the order's delay from the hand-over, and in a flood the p99 of the feeds' delay. A cell is one row against another in one workload and one figure. It holds one ratio for each block of each host, the two runs of that block divided.

There is no bootstrap and no random draw. A rule counts the blocks on one side of a margin, over all hosts, and compares the count with what fair coins give: with `N` blocks and `m` cells in the family, a change is called when the count has a chance of at most 0.05 / m / 2 under no change.

| family | cells | blocks | called at | within a limit at |
|---|---|---|---|---|
| a change, order launch | 53 cells for `c1` and 36 for `c2` | 20 | 18 | 15 |
| a change, latency launch | 47 cells | 36, `wake` 72 | 29, `wake` 51 | 25, `wake` 45 |
| a change, throughput launch | 18 cells | 40 | 30 | 27 |
| `rt2` against the rivals, the order's p50, and the same for its p99 | 38 pairs each | 20 | 18 | 18 |
| `rt2` against the rivals, the feeds' delay | 15 pairs | 20 | 17 | 17 |
| the planted fault, on each host by itself | 2 cells | 10 | 9 | |

**These are ten families, each with a chance of 5% of its own:** three for each change, three for the rivals, and the planted fault. So a wrong word somewhere in the round is likelier than 5%, up to about 40% if nothing differed at all. The families of a change that stays (question B, last points) come on top.

`scripts/rt2_next_verdict.py` holds the rules for the words, the verdict and the planted fault. It takes the cells from the trials file and from the lists of this page and not from the data: a registered cell without data is `no result`, and a change without data is named as left out. `tests/rt2_next_verdict_test.py` shows each rule saying yes and saying no, and that this page, the trials file and the script have the same cells, margins and counts.

**What the script refuses.** It checks the whole file before it prints a line, and ends with an error and without a verdict when

- an entry is not a finite number above 0, or a key stands twice, or the file is empty;
- a cell, a copy, a figure or a change is not registered;
- a host has more blocks than its launch (10; 12, and 24 of `wake`; 20), or a launch more hosts than the table of the launches gives it. `wake` has hosts of its own;
- a cell or a copy of the order launch is from a host on which the wait was not planted.

A block or a host that was lost makes a list shorter and is not refused: the rules below say what it costs.

**The copies.** A copy tells how far apart two rows are when nothing differs, and that distance is the floor: the largest distance from 1 of a host's median ratio. A copy gives a floor only with two hosts and at least 8 blocks on each. **Where the rule for a change calls the two copies different, they are no copies, and every cell that uses them has no result.** A wide floor that the rule does not call is still a floor: it hides every change that is smaller. A cell with two copies takes the larger floor and needs both.

| cells | copies, in the same workload or test, pass and figure |
|---|---|
| a change, order launch, every row | `rt2-base-aa` and `c0-base`, each over `rt2-base` |
| a change, latency launch, `direct` and `park` | `main-direct-aa` and `c0-direct`, each over `main-direct` |
| a change, throughput launch, `spin` and `park` | `main-spin-aa` and `c0-spin`, each over `main-spin` |
| the pairs with the rivals | `rt2-base-aa` over `rt2-base`, `tokio-buffered-aa` over `tokio-buffered` |
| the planted fault | `rt2-s1-aa` over `rt2-s1` |

`c0` shows one other place of the code and not all of them. A change that moves the code further can still gain or lose by that alone.

### A. Keep or drop

Each cell is change / `main`, so above 1 is worse (for the peak, `main` / change).

| word | when |
|---|---|
| **worse** | enough blocks are more than 2% worse (the count above), every host's median is more than 2% worse, and the median of all blocks is further from 1 than the floor |
| **better** | the same the other way |
| **within** | not worse, enough blocks are at or under the limit for a chance of 2.5%, every host's median is under it, and so is the floor |
| **open** | none of these: a slowdown as large as the limit cannot be ruled out |
| **no result** | fewer than two hosts, a host with fewer than 8 valid blocks, or no floor |

The limit is **5% for a p50 and for the peak, 10% for a p99, and 15% for both figures of `wake`**. `wake` has the wider one because A27 found that 24 repeats see about 11% there. "Within" is not corrected for the number of cells, because every guard has to pass.

Two kinds of cell are taken from A24 as they are. Spinning `wake` in the ordinary pass counts in one direction: it can be `worse`, and otherwise it is `not judged`. The p99 of `t2o-steady` with parking in the ordinary pass is printed without a word and is not among the 47.

**The cells of a change.** In the order launch: every row of the change against the same row of `main`, in the workloads it runs in, p50 and p99, and in the three floods the feeds' delay. In the latency launch: six tests, two passes, p50 and p99, `direct` and `park`. In the throughput launch: the peak, and p50 and p99 at `idle` and `ladder1` to `ladder3`, `spin` and `park`.

**What each change was built for.** `cX` stands for the change.

| change | has to be `better` in |
|---|---|
| `c1` | `cX-base/rt2-base order-burst-32x200 p99` and `cX-base/rt2-base order-burst-32x200 feeds p99` |
| `c2` | `cX-spin/main-spin peak`. A search of `c2` that ends at the top of its range counts with that rate; if `main`'s ends there too, the cell has no result |

**The guards.** KEEP needs it shown, and not only not refuted, that these twelve cells lost no more than their limit. There is one for each thing that a program gets from `rt2`, and they were chosen among the cells whose spread in old records lets the rule say `within` at all. The last three columns are worked out from records of the repeat and of A27: blocks made of two runs of one row of `rt2`, drawn at random, 400 rounds, two copies drawn the same way. They are a planning aid and decide nothing. The repeat's p99 rests on 7 orders and this round's on 20.

| guard | limit | `within` if nothing changed | `worse` if 5% slower | `within` if 5% slower |
|---|---|---|---|---|
| `cX-direct/main-direct quiet spawn p99` | 10% | 100% | 97% | 3% |
| `cX-direct/main-direct quiet wake p50` | 15% | 100% | 7% | 92% |
| `cX-direct/main-direct quiet timer1ms p99` | 10% | 100% | 80% | 20% |
| `cX-direct/main-direct quiet echo64 p50` | 5% | 100% | 100% | 0% |
| `cX-direct/main-direct quiet t2o-steady p50` | 5% | 100% | 89% | 1% |
| `cX-direct/main-direct quiet t2o-burst p99` | 10% | 100% | 26% | 73% |
| `cX-base/rt2-base order-burst-8x10 p99` | 10% | 95% | 1% | 48% |
| `cX-base/rt2-base order-burst-64x10 p99` | 10% | 100% | 17% | 82% |
| `cX-base/rt2-base order-alone-32x200 p99` | 10% | 86% | 0% | 33% |
| `cX-spin/main-spin ladder2 p99` | 10% | 100% | 81% | 19% |
| `cX-park/main-park peak` | 5% | 100% | 100% | 0% |
| `cX-spin/main-spin peak` (`c1` only) | 5% | 100% | 100% | 0% |
| `cX-base/rt2-base order-burst-32x200 p99` (`c2` only) | 10% | 100% | 89% | 11% |

If nothing changed, all twelve would be `within` or `better` in about 80% of the rounds, were they independent. Every other cell can only be `worse` or not. Many of them would be `open` in most rounds even if nothing changed: `within` came out in 24% of the rounds for the p50 of `order-calm` and in 53% for its p99. So **KEEP does not say that the calm order, or any cell that is no guard, stayed within a limit.** The report names each such cell that is open.

**The verdict**, in this order:

1. **NO VERDICT** if the launch cannot see: the planted fault was not seen, or `plain` or `plain-held` did not come out as they must.
2. **DROP** if any cell is `worse`, guard or not.
3. **NO VERDICT** if a cell it was built for has no result.
4. **DROP** if a cell it was built for shows no gain: enough blocks for a chance of 2.5% (15 of 20, 27 of 40) are at or above 1 / 1.02, and so is every host's median.
5. **NO VERDICT** if a cell it was built for is not `better`: a gain is neither shown nor ruled out.
6. **NO VERDICT** if a guard is neither `within` nor `better`. The report names it.
7. **KEEP** otherwise.

A change with NO VERDICT does not go to `main` on the strength of this round. A dropped change that is built again in another form is a new change and needs its own round.

### B. Who is sooner

A pair is `rt2`'s row over one row of a rival, so below 1 means that `rt2`'s order left sooner. There are 38 pairs for each of the order's two figures, and 15 for the feeds' delay:

- a task per feed, `rt2-base` against each of the five `-buffered` rows, in three floods: 15;
- asked first, `rt2-first` against the `-first` rows of tokio, smol, monoio and compio and the two `-ev1` rows, in three floods: 18, without the feeds' delay;
- `order-calm`, `rt2-park` against each `-buffered` row: 5, without the feeds' delay, which that workload does not have.

| word | when |
|---|---|
| **ahead** | enough blocks are more than 5% sooner, and on every host the median is more than 5% sooner and further from 1 than both copies differ by there |
| **behind** | the same the other way |
| **even** | enough blocks are under 1.10 and enough are over 1 / 1.10, and on every host the median is within 5% either way and so are both copies |
| **open** | none of these |
| **no result** | a host or a floor is missing, or a row has no figure by the rules of [order-burst.md](order-burst.md) (late, bursts ran together, feeds behind, two groups, smol's helpers on a measured CPU, more than 2 of 10 runs lost) |

A steady lag of 7% is therefore `open` and not `even`.

**No pair is judged when the launch cannot see**: when the planted fault was not seen, or `plain` or `plain-held` did not come out as they must, as in step 1 of the verdict.

The script prints the word of each pair and no sentence. What may be written from the words, and nothing beyond it:

- "In the flood F, with a task per feed (or: asked first), `rt2`'s order left sooner than X's at p99 on both machines", with both medians, when that pair is `ahead`. "Later" when it is `behind`. "About as soon, the medians within 5%" when it is `even`. Nothing when it is `open`, except that it is open.
- **"Sooner than tokio in the biggest burst"** needs `ahead` at 32x200 against `tokio-buffered`, `tokio-buffered-first` and `tokio-buffered-first-ev1`, in the p99. "In every figure" needs the p50 of all three too, and the feeds' delay with a task per feed.
- **"At least even with X"** needs `ahead` or `even` in every pair with X's rows. **"Sooner than every rival"** needs `ahead` in every pair. For glommio both mean a task per feed, and the sentence says so.
- A sentence about `rt2` with a change is allowed only if that change is KEEP, from the same pairs with its rows, as three families of their own.
- If `rt2-park` over the same rival row has its median on the other side of 1 on either host, the sentence says that the lead is not there when `rt2` may sleep.
- Every sentence names the machine type, loopback, the mock exchange, the defaults and that the three CPUs were kept out of their sleep states.

## Controls, and when a launch stops

- **A planted fault.** `rt2-s1-planted` is `rt2-s1` with 1,000 ns of busy waiting before each order is written. On each host by itself it has to be worse than `rt2-s1` in the p50 of `order-calm` and in that of `order-alone-10`, by the rule for a change: 9 of 10 blocks and the median more than 2% worse, and the median further from 1 than that of `rt2-s1-aa`. In the p99 of both, 1,000 ns were 6 to 13% in the repeat; those two cells are reported and decide nothing. In the floods they are under 1% and are not expected to be seen.
- **A planted wait is a minimum.** The loop that waits reads the clock, and those reads come on top. So the report gives the difference that was measured, in ns, and not 1,000 or 300.
- **A small one.** `rt2-planted-small` and `rt2-planted-small-10` wait 300 ns and stand against `rt2-base`. They are reported, p50 and p99, and decide nothing. They say how small a slowdown this launch still shows.
- The latency and throughput launches have no planted fault; their reports give, for each cell, the largest slowdown that its blocks do not rule out.
- **`plain` and `plain-held`**, as in the repeat: `plain` must be `none` in every flood with a queue and `plain-held` must be `delay`, by the rules of [order-burst.md](order-burst.md).
- **A host stops after stage 1** when `plain` is not `none` in every flood, when its idle states are not shown to be off, or when it does not see the planted fault by the rule above. That includes the case that the rule calls the two copies of stage 1 different. It sends that as its answer and the other host is ended. The launch then has no result, and about $5 are spent.
- **Stage 1 is not mixed in time with stage 2.** So stage 2 has `rt2-base` and its copies again, and no cell compares a run of one stage with a run of the other.
- **The latency launch runs `wake` first**, as in A27, on hosts of its own. It comes after the order launch, and `wake` alone drops a change only if that launch could see (step 1 of the verdict). The rest of the latency launch and the throughput launch are made unless `wake` alone has already dropped both changes.
- **Time.** A host ends itself after the minutes in the table of the launches. The shutdown is set by the first two commands of the host's script, before anything that can fail.
- **Teardown.** After each launch the hosts are listed by their tag until none is left, and the listing is kept with the cost.
- **All data counts.** No run is left out but by the rules above, none is repeated, and no block is added after a look at the data.

## What it cannot say

- One machine type, loopback and a mock exchange: no network card, no encryption, no parsing, no work per message.
- The three CPUs never sleep. On a host as it comes a program that sleeps lost over 100 us on a quiet price in the repeat, and that is not measured again.
- A p99 rests on 20 orders of a run. There is no p99.9.
- Ten blocks on two hosts see a difference only when nearly every block agrees. `open` is the likely word for anything under about 5%, and it does not mean equal.
- The asked-first form is this study's text, and how often each runtime looks at its sockets under it differs by a factor of hundreds. A rival's own tools for urgent work (`task::unconstrained`, glommio's latency queue, two executors in smol) are not run again.
- A rival at tuned settings is not measured.
- Why a change helps or hurts is not shown, only that it does. The two parts of change 1 are not measured apart.

## What is not built yet

On the branch of this page: the buffered twins, the turn, the count of foreign messages and the planted fault in `src/bin/order_burst/`, the trials file, the rules and their tests, and the earlier shutdown in the host's script. Still to build, each with its tests, before the launcher may take this round:

1. The launcher and the host's script for the round: four builds from the commits of the table, the two stages with the stop on each host, the lengths and the limits above. Today the launcher refuses the round, and `scripts/order_run.sh` drops the `# only:` and `# contrast:` lines of a trials file, without which the five rows for one workload would run in all seven.
2. The build script: `scripts/before_after_build.sh` knows two versions and builds one program. It has to build four, `order_burst` too. And `c0` itself, a commit that does nothing different and still gives another binary.
3. From the records to the cells: one ratio for each block, with the checks of a run from `scripts/order_burst_table.py` and the points of `scripts/rt2_before_after.py`, and the reported cells and counts that have no word.
4. The trials of the latency and throughput launches with four versions.
5. The two changes, reviewed, each as a commit on the parent above.
6. **The setting of change 2.** It is off by default, and the `c2` rows of the trials file do not turn it on, because `main` does not know the setting. As they stand they would time a runtime that does not join. The rows get `join_replies` with a dated line here before the launch. What the change costs a program that leaves it off is then not measured by this round.

This page is changed only with a dated line, and not after the first run of the round.

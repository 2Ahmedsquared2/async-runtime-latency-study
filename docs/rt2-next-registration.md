# The next paid round of `rt2`: two changes, and the order burst with every rival reading ahead

Written on 2026-12-27, before any run of it. The author has not reviewed this page yet. Nothing here is launched, and the launcher cannot launch it yet ([what is not built](#what-is-not-built-yet)).

It asks two questions.

- **A. Before and after.** Two changes to `rt2` are being built. Each is timed against today's `rt2` on the same hosts, one by one. Which of them stays?
- **B. The order burst, like with like.** The first two order-burst runs could rank nobody, because `rt2` reads ahead and most rivals read one message per call ([order-burst.md](order-burst.md)). Here every rival reads ahead too, with a task per feed and with the order's feed asked first. After that a sentence about who is sooner is allowed, by the rule below and by no other.

| version | commit | what it is |
|---|---|---|
| `main` | `7ba00be8` | `rt2` on `main` on 2026-12-27 |
| `c1` | `COMMIT_C1` (not built yet) | change 1: a read that is served from the read-ahead buffer no longer counts towards the 128 calls of a poll |
| `c2` | `COMMIT_C2` (not built yet) | change 2: replies are joined inside the runtime, one write when the poll of a task ends |

Each change is a commit whose parent is `main` above and that differs from it in `src/rt2/` only. A launch with a placeholder in this table is refused. If one change is not ready, the round runs with the other, its rows are left out, and nothing else changes. Both changes in one binary are not measured here: if both stay, the first figures of that `rt2` come from a later round.

## What was known before this page

Everything, so the rules were set with it in view:

- Both order-burst runs, the first (commit `521024eb`) and the repeat (`c318d92a`), all trials. In the repeat `tokio-buffered` was sooner than `rt2-base` at p99 in the two bigger floods on both hosts, by about 7% at 64x10 and 29% at 32x200. That is why change 1 exists and why its target is that flood.
- The before-and-after rounds A24 and A27 with their spread, and the throughput rounds A26 and A28.
- No run of `c1` or `c2` on any host, no run of any buffered twin but tokio's, and no run of the asked-first form of this page.

The margins below (2%, 5%, 10%, 15%) are those of A24 and A28 or were set here without a look at any figure of this round. What is predicted:

- **P1.** `c1-base` is better than `rt2-base` at 32x200 in the order's p99 and in the feeds' delay.
- **P2.** `c1-biased` is worse than `rt2-biased` in the two bigger floods. `rt2`'s own asked-first form relies on the 128 calls to hand the thread back, and change 1 takes most of them away. If P2 holds, change 1 is dropped as built, by the rule.
- **P3.** `c2` shows a higher peak in the throughput stage, and its order leaves later in `order-alone-32x200`, where up to 199 messages of the same poll can stand between the order and the end of the poll.

## The three launches

| launch | hosts | what runs | blocks | limit |
|---|---|---|---|---|
| order | 2 x c7i.4xlarge | `configs/rt2/next-order.trials`: 30 trials, 7 workloads | 10 | $30.00 |
| latency | 3 x c7i.2xlarge, ordinary and quiet pass | `spawn`, `wake`, `timer1ms`, `echo64`, `t2o-steady`, `t2o-burst`; 7 trials | 12, `wake` 24 | $8.00 |
| throughput | 2 x c7i.4xlarge | `echo64r`: the search and the ladder of A24; 7 trials | 20 | $5.50 |

**$43.50 is the limit for all three, and the round is made once.** The estimate is $38.20: $28.00, $6.10 and $4.10. The order launch is estimated from the repeat, which cost $15.23 for 2,900 runs a host of about 13 s each: here a host has 2,100 runs of 19 s (16 s measured) or 35 s (32 s measured), 1,148 minutes, and about 27 more for the start and three builds. The other two are from the times that A27 expected for a host (79 and 245 minutes, and 120 for throughput), with seven trials in the throughput stage in place of four and ten minutes for one more build.

The latency and throughput launches are the stages of A24 and A27 with three versions in place of two. Their trials are `main-direct`, `main-direct-aa`, `c1-direct`, `c2-direct`, `main-park`, `c1-park`, `c2-park`, and for throughput the same with `spin` for `direct`. Tests, lengths, passes, hosts, the one output path and the ladder are those of A27. The pairs with epoll and spinning are left out. The rule is not A24's: every cell of this round is judged by the rule below.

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

A block holds every trial of its stage once in each workload, in an order that is shuffled for each block and host. **Two runs are only ever compared inside one block.** Each host builds the three versions from the commits of the table, in one source path, and every record names the commit and the sha256 of its binary. A host on which two versions give the same binary ends without a result.

**Stage 1** has five trials: `plain`, `plain-held`, `rt2-s1`, `rt2-s1-aa` and `rt2-s1-planted`. **Stage 2** has the other 25 and runs only if stage 1 passes on that host.

| trials of stage 2 | what they are |
|---|---|
| `tokio-buffered`, `smol-buffered`, `glommio-buffered`, `monoio-buffered`, `compio-buffered` | a task per feed, each feed read through the runtime's own buffered reader |
| the same five with `-first`, and `tokio-buffered-first-ev1` | one task holds all feeds and asks the marked one first |
| `tokio-buffered-aa`, `rt2-base-aa` | a second copy of the row without `-aa`, for the noise |
| `rt2-base`, `rt2-first`, `rt2-park` | `main` with a task per feed, asked first, and with sleeping allowed |
| `rt2-biased`, `rt2-noahead` | `main` asked first by its own `select` alone, and with read-ahead off. Printed, in no rule of question B |
| `c1-base`, `c1-first`, `c1-biased`, `c1-park`; `c2-base`, `c2-first`, `c2-park` | the same rows on the two changes |

## Like with like

**Reading ahead.** `rt2` reads up to 32 KiB that wait on a socket with one call. Every rival ships a buffered reader, and each gets its own with 32 KiB: `BufReader` of tokio, smol (from futures-lite), monoio and compio, and `TcpStream::buffered_with` of glommio. None is written by this study.

**Asked first.** One task holds all feeds and looks at the marked one before the others. tokio and monoio have `select!` with `biased`, smol has `future::or`, `rt2` has `select`. **glommio and compio ship nothing of the kind.** They get `future::or` of futures-lite, the function that smol's trial uses; it belongs to no runtime and asks its first future first. glommio's own tool, a task queue with `Latency::Matters`, ran in both earlier runs and is not run here: it hung in some runs for a reason that is in glommio ([order-burst.md](order-burst.md)), and it does not let one compare the same program.

**The turn.** Asking first is worth little when the task then reads every other feed to its end before it asks again. In the earlier runs that was decided by each runtime's share of calls per poll: `rt2` stopped after 128, tokio after its own budget, and smol and monoio never. With buffered readers it gets worse for the rivals, because a read from a buffer uses no share in any of them. So in every `-first` trial each feed but the marked one hands the thread back after every message, and the marked one is asked before the next message of another feed. It is the same text for all six, it needs no runtime's budget, and it is what `plain` does. **A lead of `rt2` in the asked-first form is a lead with this text.** `rt2-biased` is printed beside it and enters no sentence.

tokio looks at its sockets only every 61 polls of a task while tasks are ready. A user who writes this loop would set that to 1, so tokio has a second asked-first row, `-ev1`, and `rt2` has to be ahead of both.

**Settings.** Every runtime has one thread on CPU 3 and its defaults otherwise. The settings that the latency rounds tuned were tuned for other tests and are not applied; so a lead here is a lead at defaults.

**Awake or asleep.** `rt2` never sleeps by default and the rivals do. In a flood and in its control every program is held awake until the burst is out, so this plays no part there. In `order-calm` it does: there `rt2-park` stands against the rivals, and `rt2-base` is printed.

## The figure and the rule

For each run: the p50 and the p99 of the order's delay from the hand-over, and in a flood the p99 of the feeds' delay. A cell is one row against another in one workload and one figure. It holds one ratio for each block of each host, the two runs of that block divided.

There is no bootstrap and no random draw. A rule counts the blocks on one side of a margin, over all hosts, and compares the count with what fair coins give: with `N` blocks and `m` cells in the family, a change is called when the count has a chance of at most 0.05 / m / 2 under no change. With 20 blocks that is 18 of them, for any `m` from 20 to 124, which covers every family of the order launch but the planted fault's (16 of 20). `scripts/rt2_next_verdict.py` holds every rule of this section, and `tests/rt2_next_verdict_test.py` shows each one saying yes and saying no.

**The two copies.** In each workload and figure, the two copies of one binary give the floor: the largest distance from 1 of a host's median ratio. A floor above 5% leaves the cell, and every cell that uses it, without a result. The order launch has `rt2-base-aa` and `tokio-buffered-aa`, the others `main-direct-aa` and `main-spin-aa`. A row without a copy of its own uses the copy of the same workload and figure.

### A. Keep or drop

Each cell is change / `main`, so above 1 is worse (for the peak, `main` / change).

| word | when |
|---|---|
| **worse** | enough blocks are more than 2% worse (the count above), every host's median is more than 2% worse, and the median of all blocks is further from 1 than the floor |
| **better** | the same the other way |
| **within** | not worse, and at least as many blocks are at or under the limit as a chance of 2.5% asks for (15 of 20, 25 of 36, 27 of 40), and every host's median is under it |
| **open** | none of these: a slowdown as large as the limit cannot be ruled out |
| **no result** | fewer than two hosts, a host with fewer than 8 valid blocks, or no floor |

The limit is **5% for a p50 and for the peak, 10% for a p99, and 15% for both figures of `wake`**. `wake` has the wider one because A27 found that 24 repeats see about 11% there. "Within" is not corrected for the number of cells, because every cell has to pass.

Two kinds of cell are taken from A24 as they are. Spinning `wake` in the ordinary pass counts in one direction: it can be `worse`, and otherwise it is `not judged`. The p99 of `t2o-steady` with parking in the ordinary pass is printed without a word.

**The cells of a change.** In the order launch: every row of the change against the same row of `main`, in all seven workloads, p50 and p99, and in the three floods the feeds' delay. That is 68 cells for `c1` and 51 for `c2`. In the latency launch: six tests, two passes, p50 and p99, `direct` and `park`, 48 cells. In the throughput launch: the peak, and p50 and p99 at `idle` and `ladder1` to `ladder3`, `spin` and `park`, 18 cells. Each launch is a family of its own.

**What each change was built for.**

| change | has to be `better` in |
|---|---|
| `c1` | `order-burst-32x200`, `c1-base` over `rt2-base`: the order's p99 and the feeds' p99 |
| `c2` | the peak of `echo64r`, `c2-spin` over `main-spin`. A search of `c2` that ends at the top of its range counts with that rate; if `main`'s ends there too, the cell has no result |

**The verdict**, in this order:

1. **NO VERDICT** if the launch cannot see: the planted fault was not seen, or `plain` or `plain-held` did not come out as they must.
2. **DROP** if any cell is `worse`. So wake, spawn, the timer, the echo, tick to order, the calm order, the floods in both forms and the throughput may not get worse beyond the two copies.
3. **NO VERDICT** if a cell it was built for has no result.
4. **DROP** if a cell it was built for is not `better`: a change that shows no gain has no reason to stay.
5. **NO VERDICT** if any other cell is `open` or has no result. The report names them.
6. **KEEP** otherwise.

A change with NO VERDICT does not go to `main`. A dropped change that is built again in another form (a weight of a quarter for a buffered read, say) is a new change and needs its own round.

### B. Who is sooner

A pair is `rt2`'s row over one row of a rival, so below 1 means that `rt2`'s order left sooner. With a task per feed `rt2-base` stands against each `-buffered` row, asked first `rt2-first` against each `-first` row and tokio's `-ev1`, and in `order-calm` `rt2-park` against each `-buffered` row: 38 pairs for each of the order's two figures, and 33 for the feeds' delay, which `order-calm` does not have. The three figures are three families, each at 5% on its own.

| word | when |
|---|---|
| **ahead** | enough blocks are more than 5% sooner (18 of 20), and on every host the median is more than 5% sooner and further from 1 than both copies differ by there |
| **behind** | the same the other way |
| **even** | enough blocks are under 1.10 and enough are over 1 / 1.10, and every host's median is between them |
| **open** | none of these |
| **no result** | a host or a floor is missing, or a row has no figure by the rules of [order-burst.md](order-burst.md) (late, bursts ran together, feeds behind, two groups, smol's helpers on a measured CPU, more than 2 of 10 runs lost) |

What may be written, and nothing beyond it:

- "In the flood F, with a task per feed (or: asked first), `rt2`'s order left sooner than X's at p99 on both machines", with both medians, when that pair is `ahead`. "Later" when it is `behind`. "About as soon, within 10%" when it is `even`. Nothing when it is `open`, except that it is open.
- **"Sooner than tokio in the biggest burst"** needs `ahead` at 32x200 against `tokio-buffered`, `tokio-buffered-first` and `tokio-buffered-first-ev1`, in the p99. "In every figure" needs the p50 and the feeds' delay too.
- **"At least even with X"** needs `ahead` or `even` in every pair with X's rows. **"Sooner than every rival"** needs `ahead` in every pair.
- A sentence about `rt2` with a change is allowed only if that change is KEEP, from the same pairs with its rows, as a family of its own.
- If `rt2-park` over the same rival row has its median on the other side of 1 on either host, the sentence says that the lead is not there when `rt2` may sleep.
- Every sentence names the machine type, loopback, the mock exchange, the defaults and that the three CPUs were kept out of their sleep states.

## Controls, and when a launch stops

- **A planted fault.** `rt2-s1-planted` is `rt2-s1` with 1,000 ns of busy waiting before each order is written. It has to be `worse` than `rt2-s1` in the p50 and the p99 of `order-calm` and of `order-alone-10`, as a family of four. There 1,000 ns are 6 to 13% of the p99 figures of the repeat, and more of a p50. In the floods they are under 1% and are not expected to be seen. The latency and throughput launches have no planted fault; their reports give, for each cell, the largest slowdown that its blocks do not rule out.
- **`plain` and `plain-held`**, as in the repeat: `plain` must be `none` in every flood with a queue and `plain-held` must be `delay`, by the rules of [order-burst.md](order-burst.md).
- **A host stops after stage 1** when `plain` is not `none` in every flood, when its idle states are not shown to be off, when the median over the blocks of the planted trial's p50 less that of `rt2-s1` is under 500 ns in `order-calm`, or when the two copies of stage 1 differ by more than 5% in a median p50. It sends that as its answer and the other host is ended. The launch then has no result, and about $5 are spent.
- **Stage 1 is not mixed in time with stage 2.** So stage 2 has `rt2-base` and its copy again, and no cell compares a run of one stage with a run of the other.
- **The latency launch runs `wake` first**, as in A27. The rest of it and the throughput launch are made unless `wake` alone has already dropped both changes.
- **Time.** A host ends itself after 1,260 minutes in the order launch, and after the times of A27 plus 10 minutes in the others. The shutdown is set by the first two commands of the host's script, before anything that can fail.
- **Teardown.** After each launch the hosts are listed by their tag until none is left, and the listing is kept with the cost.
- **All data counts.** No run is left out but by the rules above, none is repeated, and no block is added after a look at the data. A launch whose data fails a check is made again as a whole, once, with a dated line here.

## What it cannot say

- One machine type, loopback and a mock exchange: no network card, no encryption, no parsing, no work per message.
- The three CPUs never sleep. On a host as it comes a program that sleeps lost over 100 us on a quiet price in the repeat, and that is not measured again.
- A p99 rests on 20 orders of a run. There is no p99.9.
- Ten blocks on two hosts see a difference only when nearly every block agrees. `open` is the likely word for anything under about 5%, and it does not mean equal.
- The asked-first form is this study's text. A rival's own tools for urgent work (`task::unconstrained`, glommio's latency queue, two executors in smol) are not run again.
- A rival at tuned settings is not measured.
- Two builds place their code differently in memory, which can move a figure by itself. The two copies are one binary and do not show that.
- Why a change helps or hurts is not shown, only that it does.

## What is not built yet

On the branch of this page: the buffered twins, the turn and the planted fault in `src/bin/order_burst/`, the trials file, the rules and their tests, and the earlier shutdown in the host's script. Still to build, each with its tests, before the launcher may take this round:

1. The launcher and the host's script for the round: three builds from the commits of the table, the two stages, the lengths and the limits above. Today the launcher refuses it.
2. From the records to the cells: one ratio for each block, with the checks of a run from `scripts/order_burst_table.py` and the points of `scripts/rt2_before_after.py`.
3. The trials of the latency and throughput launches with three versions.
4. The two changes.

This page is changed only with a dated line, and not after the first run of the round.

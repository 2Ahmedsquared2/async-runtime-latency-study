# P1: `rt2` against every rival, and three changes before and after

Written on 2026-12-28, before any run of it. Nothing here is launched yet, and the parts under [what is not built](#what-is-not-built-yet) are missing.

P1 asks, for each latency figure below and each rival in its fastest known form: is `rt2` ahead, level, behind, or can it not be told? A loss is printed as plainly as a lead, and first. `scripts/p1_verdict.py` applies this page and nothing else. It holds the trials, the cells and the size of each family itself, and `tests/p1_verdict_test.py` keeps the two the same.

**What P1 covers:** `spawn`, `wake`, `timer1ms` and `echo64`, and one order-burst cell before and after a change. No sentence about P1 may leave that list out.

## What was known when the rule was made

- All p50, p99 and p99.9 figures of amendment A25 ([round3-registration.md](round3-registration.md)), the last paid latency run, on three Xeon 8488C. That includes `wake` p50 against smol, where `rt2` was 1.02 to 1.17 times as slow. The 5% margin below calls such a gap sooner than A25's 10%, in either direction.
- An exploratory look at the p50 and p99.9 in A25's stored records.
- Runs on shared CI machines, which rank nobody but were known. On EPYCs `rt2`'s `wake` p50 was behind, about 1.45 times tokio's and 1.2 times smol's in their awake forms. On a Xeon 6975P an awake monoio had the lower `wake` p99 in 19 or 20 of 20 blocks (0.84 to 0.87 of `rt2`'s); on a Xeon 8573C it did not. The same machines showed that #229 makes `echo64` 0.3 to 0.8% slower on the 6975P, and that the feeds' p50 in the order burst rose by 0.4 to 3.2% on 8 of 8 machines.

**Two lines were added after figures were seen.** `monoio-final-defer` and `monoio-spin-null-defer` came in on 2026-12-28, before any run of P1 and after the review of #232 had measured them on four shared machines. Asleep, `defer_taskrun` gave a p50 of `echo64` 2.6 to 3.5% lower than `monoio-final` on all four. Awake, with the poll on `/dev/null`, its `wake` p50 was 6 to 35% lower than with `coop_taskrun` on three AMD machines, and its p99 was 1.35 times as long on the Xeon. In `timer1ms` the awake form was level with `coop_taskrun`, so it runs in `wake` alone. They make it harder for `rt2`: it has to beat every line, and the older ones stay. To make room, a second planted wait of 50 ns, which was only to be printed, was taken out.

No margin, family or count was picked for the side that it favours.

## Hosts

| host | type | CPU | if it is lost |
|---|---|---|---|
| 0, 1, 2 | c7i.2xlarge | Xeon 8488C | with two left, the words are given for two hosts and the text says "two machines". With one left, the Intel set has no result |
| 3 | c6a.2xlarge | EPYC 7R13 | no word about AMD: "not measured on AMD" |
| 4 | c8i.2xlarge | Xeon 6975P-C | no word about the 6975P. The loss on shared machines stays the only evidence, and the text says so |

A host can also be lost for `wake` alone ([Controls](#controls-and-what-has-no-result)). Then the last column holds for `wake` and not for the other tests, and a loss of `rt2` in `wake` on that host is still printed. Where one is, the text about the 6975P does not call the shared machines the only evidence.

They are three sets, **Intel** (0 to 2), **AMD** (3) and **6975P** (4), each with its own table. Sets are never pooled. A host checks its CPU before the first run and ends without a result when it is another one.

There are two passes, *ordinary* and then *quiet*, as in A25. A host is lost for a pass when it has fewer than 12 valid blocks of 16 there. A block counts for its host when `tokio-base`, `tokio-aa`, `rt2-base` and `rt2-aa` each have a valid run in all four tests, because no word can do without them.

## Trials

**45 trials**, in the form `name|binary|runtime|settings`, with their tests behind the `#`: S is `spawn`, W `wake`, T `timer1ms`, E `echo64`. A run is measured for 10 s (T: 30 s, the order cell: 32 s) after 1 s of warm-up. TCP_NODELAY is on everywhere.

```
tokio-base|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}  # S W T E
tokio-aa|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}  # S W T E
tokio-final|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1}  # S W T E
tokio-worker|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true}  # S W T E
tokio-awake|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever"}  # S W T E
tokio-awake-pin|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever","pin_core":3}  # S W T E
tokio-ct|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"current_thread","pin_core":3}  # S W T E
tokio-ct-awake|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"current_thread","pin_core":3,"spinner_us":"forever"}  # S W T E
smol-pin|target/release/async-runtime-latency|smol|ARL_SMOL_PIN_CORE=3  # S W T E
smol-local|target/release/async-runtime-latency|smol|ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true}  # S W T E
smol-spin|target/release/async-runtime-latency|smol|ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true,"awake":"turn"}  # S W T E
smol-spin-helper|target/release/async-runtime-latency|smol|ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true,"awake":"helper"}  # S W T E
glommio-final|target/release/async-runtime-latency|glommio-knob|ARL_KNOBS={"pin_core":3,"spin_before_park_us":7}  # S W T E
glommio-awake|target/release/async-runtime-latency|glommio-knob|ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}  # S W T E
monoio-final|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"coop_taskrun":true}  # S W T E
monoio-final-defer|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"defer_taskrun":true}  # S W T E
compio-final|target/release/async-runtime-latency|compio-knob|ARL_KNOBS={"event_interval":256,"pin_core":3}  # S W T E
compio-spin|target/release/async-runtime-latency|compio-knob|ARL_KNOBS={"event_interval":256,"pin_core":3,"awake":"turn"}  # S W T E
compio-spin-op|target/release/async-runtime-latency|compio-knob|ARL_KNOBS={"event_interval":256,"pin_core":3,"awake":"op"}  # S W T E
tokio-worker-tfd|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true,"timer":"timerfd"}  # T
tokio-awake-tfd|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever","timer":"timerfd"}  # T
tokio-awake-pin-tfd|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever","pin_core":3,"timer":"timerfd"}  # T
tokio-ct-awake-tfd|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"current_thread","pin_core":3,"spinner_us":"forever","timer":"timerfd"}  # T
monoio-awake|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"coop_taskrun":true,"spinner_us":1000}  # T
monoio-spin-op|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"coop_taskrun":true,"awake":"op"}  # W T
monoio-spin-null|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"coop_taskrun":true,"awake":"op-null"}  # W T
monoio-spin-null-defer|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3,"defer_taskrun":true,"awake":"op-null"}  # W
rt2-base|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-aa|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-park|target/release/async-runtime-latency|rt2|ARL_KNOBS={"idle":"park","pin_core":3}  # S W T E
rt2-noahead|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3,"read_ahead":false}  # W E
rt2-park-noahead|target/release/async-runtime-latency|rt2|ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}  # E
rt2-prewake|target/release/async-runtime-latency|rt2|ARL_KNOBS={"idle":"prewake","pin_core":3}  # T
rt2-noahead-aa|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3,"read_ahead":false}  # W
rt2-ahead-said|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3,"read_ahead":true }  # W
rt2-base-padded|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3                   }  # W
rt2-planted|target/release/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3};ARL_PLANT_NS=200  # W T
rt2-pre223|target/release-rt2-pre223/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-at223|target/release-rt2-at223/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-at225|target/release-rt2-at225/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-pre229|target/release-rt2-pre229/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
rt2-at229|target/release-rt2-at229/async-runtime-latency|rt2|ARL_KNOBS={"pin_core":3}  # S W T E
biased-pre229|target/release-rt2-pre229/order_burst|rt2|ARL_KNOBS={"pin_core":3,"urgent":"biased"};ARL_ORDER_CPUS=1,2  # order
biased-at229|target/release-rt2-at229/order_burst|rt2|ARL_KNOBS={"pin_core":3,"urgent":"biased"};ARL_ORDER_CPUS=1,2  # order
biased-at229-aa|target/release-rt2-at229/order_burst|rt2|ARL_KNOBS={"pin_core":3,"urgent":"biased"};ARL_ORDER_CPUS=1,2  # order
```

- `tokio-aa`, `rt2-aa` and `rt2-noahead-aa` are second copies of the line without `-aa`. They show how far apart two equal lines are.
- `rt2-ahead-said` and `rt2-base-padded` have a settings string as long as that of `rt2-noahead`. They are for the wake control.
- `rt2-planted` waits at least 200 ns inside the timed span, by a busy loop in the harness.
- monoio has no awake form in S and E: with `coop_taskrun` none was lower there on shared machines, and with `defer_taskrun` none runs there either. A lead over monoio in those two tests is "over its sleeping form", in those words. That is now two lines, `monoio-final` and `monoio-final-defer`.
- `rt2-prewake` runs T alone. Without a deadline it is `rt2-park`.

The builds other than the launch commit:

| name | commit | what it is |
|---|---|---|
| `rt2-pre223` | `86efb2c1` | before the event buffer (#223) |
| `rt2-at223` | `3cec74fa` | after it, and before the faster reads (#225) |
| `rt2-at225` | `bbf8e385` | after the faster reads |
| `rt2-pre229` | `12ad8bf8` | before a self-waking task waits its turn (#229) |
| `rt2-at229` | `24403d16` | after it |

Each pair is a merge commit and its parent. The harness is the same inside a pair and not across pairs, so no figure of one pair stands beside one of another.

**16 blocks** on each host in each pass. A block holds every trial once in each of its tests, 127 runs, in an order shuffled for each block and host, with seeds 11 to 15 for hosts 0 to 4. With 16 blocks of the order cell after the quiet pass that is 4,112 runs a host. **Two runs are compared only inside one block.**

## The rule

A cell is one line against another in one test, metric and pass. It holds one ratio for each block of each host of the set. A word is called when the number of blocks beyond a margin has a chance of at most 0.05 / m / 2 under fair coins, m being the cells of the family. This is the counting rule of [rt2-next-registration.md](rt2-next-registration.md), and it replaces A25's rule. There is no random draw, with one exception: the p99.9 of `timer1ms`. The count is worked out from the blocks that are there. m stays as registered.

| family, in each set | cells | called at, of 48 / 32 / 16 blocks |
|---|---|---|
| F, `rt2` against the rivals | 906 | 39 / 28 / 16 |
| C, before and after | 48 | 36 / 26 / 15 |
| the wake control | 12 | 35 / 25 / 15 |
| N, the named tests | 6 in all sets together | 34 / 24 / 14 |
| the planted fault, each host by itself | 2 | 13 of 16 |
| "level" and "within" | | 32 / 23 / 13 |

The last line is a chance of 2.5% on one side, not corrected. **On one host F says ahead or behind only when all 16 blocks agree.** With one block lost it says neither.

F, C and the wake control in each of three sets, and N, are ten families. The pooled p99.9 adds one on each of five hosts. Each has 5% of its own, so a wrong word somewhere is far likelier than 5%: up to about 54% if nothing differed at all.

### F: who is ahead

The ratio is `rt2` / rival, so under 1 is good for `rt2`. The pairs in each pass, for each metric:

| row | S | W | T | E |
|---|---|---|---|---|
| `rt2-base` | 18 | 21 | 25 | 18 |
| `rt2-park` | 9 | 9 | 10 | 9 |
| `rt2-prewake` | | | 25 | |
| `rt2-noahead` | | | | 18 |
| `rt2-park-noahead` | | | | 9 |

`rt2-base`, `rt2-prewake` and `rt2-noahead` stand against every rival line of the test but `tokio-aa`. The two `-park` rows stand against the lines that may sleep: `tokio-final`, `tokio-worker`, `tokio-ct`, `smol-pin`, `smol-local`, `glommio-final`, `monoio-final`, `monoio-final-defer`, `compio-final`, and in T also `tokio-worker-tfd`. The metrics are the p50 and p99 of each run (171 pairs) and in S, W and E its p99.9 (111 pairs): 453 cells a pass.

| word | when |
|---|---|
| **ahead** | enough blocks are more than 5% lower, and on every host the median is more than 5% lower and further from 1 than both copies are there |
| **behind** | the same the other way |
| **level** | enough blocks are under 1.10 and enough are over 1 / 1.10, and on every host the median is within 5% and so are both copies |
| **cannot tell** | none of these. A gap of 7% in enough blocks is "behind" or "ahead", because the 5% margin holds; it is "cannot tell" when too few blocks show it, and never "level" |
| **no result** | the set has too few hosts, or on one of its hosts the cell or a copy is not valid |

Here more than 5% lower means a ratio under 1 / 1.05, and more than 5% higher one over 1.05. How far a ratio is from 1 is the same for it and for its inverse. So swapping `rt2` and the rival turns "ahead" into "behind" and nothing else. The two copies are `tokio-aa` / `tokio-base` and `rt2-aa` / `rt2-base` in the same test, pass and metric.

**One word for a runtime,** for each of `rt2-base`, `rt2-park` and `rt2-prewake`, each test and each metric, over all lines of that runtime and both passes:

1. **behind** if behind any line in either pass. The line and the pass are named.
2. **no result** if a cell has none.
3. **ahead** only if ahead of every line in both passes.
4. **level** if every cell is ahead or level.
5. **cannot tell** otherwise.

In E a lead counts only if the row without `read_ahead` has it too. If that row has no result, neither has the cell; otherwise the cell is "cannot tell".

The table prints behind first, then cannot tell, then level, then ahead, and last what has no result. **That `rt2` is level or ahead of every rival may be written for a set only when no row of it is behind, cannot tell or no result,** and only when `rt2` is not behind in `wake` on a host that is lost for `wake` alone ([Controls](#controls-and-what-has-no-result)). This holds for all three rows of `rt2` together.

### The p99.9 of `timer1ms`

A p99.9 needs 100,000 samples. A run of S, W or E with fewer leaves its block out of the p99.9. A run of T always has fewer, 13,214 to 29,993 in A25. So there the runs of a host and pass are pooled by adding their histograms, and the cell has one value for each side.

- The runs are those of the blocks in which both lines have a valid run. A cell with fewer than 12 of them, or under 100,000 samples on one side, has no result.
- The test shuffles whole runs between the two sides 20,000 times. The statistic is the absolute logarithm of the ratio. The 95% interval draws whole runs with replacement, 20,000 times.
- The family is the 120 cells of a host (60 pairs, two passes), so p has to be under 0.05 / 120.
- **ahead**: that p, a ratio more than 5% lower, an interval wholly under 1, and a ratio further from 1 than both copies' pooled ratios there. **behind** is the same the other way. **level**: the whole interval, the ratio and both copies are within 5%. Otherwise **cannot tell**.
- A set has a word only when all its hosts have the same one.
- The draw with seed 20261227 decides. It is made again with seed 7, and a word that then differs is named.
- Swapping `rt2` and the rival is mirrored in its words, but not draw for draw: the same draws then meet the other side's runs, so p can move a little, to neither side's advantage.

### N: the named tests

These are the places where shared machines showed a loss. They have the words of F, and in its own set a named cell carries the word of N.

| set | `rt2-base` over | test | metric | pass |
|---|---|---|---|---|
| AMD | `tokio-ct-awake` | `wake` | p50 | ordinary |
| AMD | `smol-spin` | `wake` | p50 | ordinary |
| 6975P | `monoio-spin-op` | `wake` | p99 | ordinary |
| 6975P | `monoio-spin-op` | `wake` | p99 | quiet |
| Intel | `monoio-spin-op` | `wake` | p99 | ordinary |
| Intel | `monoio-spin-op` | `wake` | p99 | quiet |

### C: before and after

After / before, so above 1 is worse: `rt2-at223` / `rt2-pre223`, `rt2-at225` / `rt2-at223` and `rt2-at229` / `rt2-pre229`, in four tests, two passes, p50 and p99.

| word | when |
|---|---|
| **worse** | enough blocks are more than 2% higher, and on every host the median is more than 2% higher and further from 1 than `rt2-aa` / `rt2-base` is there |
| **better** | the same the other way |
| **within** | neither, enough blocks are at or under the limit, every host's median is, and so is the distance of the copies |
| **open** | none of these: a loss as large as the limit cannot be ruled out |

The limit is 5% for a p50, 10% for a p99 and 15% for both in `wake`.

**#229 is dropped if any of its 16 cells is worse on the Intel hosts.** A worse cell of #223 or #225 is printed as plainly as a better one and leads to no automatic revert: #225 made the order's p99 in a burst 11 to 27% lower, and both figures are then put side by side. The report gives the median and the number of blocks over 1 for every cell, whatever its word, because the 0.3 to 0.8% seen in `echo64` is below what this rule can call.

### The wake control

`rt2-noahead` had the lower `wake` in A25, though the setting is not read in that test. The likely cause is that a longer settings string moves an object in memory. Three pairs in W, two passes, p50 and p99, with the words of C: `rt2-noahead` / `rt2-base`, `rt2-ahead-said` / `rt2-noahead` and `rt2-base-padded` / `rt2-base`. The copy of the second pair is `rt2-noahead-aa` / `rt2-noahead`.

- **placement**: the first pair is better, the second is within, and on every host the second is no further from 1 than its copy.
- **the setting**: the first pair is better and the second is worse.
- **no difference**: the first pair is within. Anything else is open.

If it is placement, the report names each `wake` pair with a smaller gap, because the settings string alone can do as much. No word of F changes.

## Controls, and what has no result

- **The planted fault has to be seen**, on each host by itself, in the quiet pass, in the p50 of W and of T: `rt2-planted` / `rt2-base` is more than 2% higher in 13 of 16 blocks and in the median, and the median is further from 1 than that of `rt2-aa` / `rt2-base`. What a host loses that does not see it is the next point.
- **The planted fault is judged for each test.** (Changed on 2026-12-28, after run 52361918550 and before any run of P1. Until then a host that missed it in one of the two tests was lost for everything.)
  - A host that does not see it in T, or has no quiet pass, is lost for both passes in every test. S and E have no planted wait of their own, and T stands for them.
  - A host that sees it in T and not in W is lost for `wake` alone, in both passes. That covers its W cells of F, C and N and the wake control. The set is then judged in W as with any lost host, and S, T and E keep their words.
  - **A loss of `rt2` is not hidden by this.** For a host that is lost for `wake` alone the report has a heading of its own. Under it stands each of its 180 cells of F in `wake` in which `rt2` is behind on that host by itself, with the ratio and the blocks: "behind, on a host that did not see the planted wait". That is the word of F for one host, so all 16 of its blocks have to agree. A named cell of that set has the count of N there as well, 14 of 16 blocks. The report prints no *ahead* and no *level* from such a host, and it says how many of the cells have no result there. While one such line stands, it may not be written for that set that `rt2` is level or ahead of every rival.
  - **The named cells, and losses that are near.** (Corrected on 2026-12-28, before any run of P1. Until then a named cell needed all 16 blocks on such a host too. The one on the 6975P is the known loss of `rt2`, and at 14 or 15 blocks, enough on a host that counts, the report would have said nothing.)
    - This looks at a named cell on one more host than the family was sized for, so a line by chance is a little likelier. If nothing differed, a host would have such a line in at most 0.7% of cases with all 16 blocks, and in at most 1.0% with some of them missing.
    - For each such host one line says how many of its W cells have a median more than 5% higher for `rt2` without being called behind, those without a result included. It is a count and no word, and it forbids nothing.
  - The reason: in that run, on four shared machines, 200 ns was seen in T on all four and in W on the three EPYCs. In W on a Xeon 6975P-C it was not: 12 of 16 blocks showed it in one group and 11 of 16 in the other, and 13 are needed. By the old rule one such miss would take S, T and E of a paid host with it. A planted wait of 1000 ns was seen everywhere, but it would only show that W sees 1000 ns, so it stays at 200.
  - All of this leans against `rt2` on purpose. The 6975P is where `rt2` was seen to lose in `wake`, and there the wait is most likely to be missed.
- **A run is not valid** when it failed, hung or was stopped, when an awake trial slept, or when a sleeping one did not. The bounds are those of `tests/measured_thread.rs`: an awake trial sleeps in under a tenth of its samples, in W in under half. monoio's awake lines rarely sleep in W, so there the bound is tighter: in under 1 in 100 of the samples with `coop_taskrun`, as in that test, and in under 1 in 50 of them for `monoio-spin-null-defer`, because an awake monoio with `defer_taskrun` slept up to 627 times in 100,000 samples on a shared machine and was sound. A trial that sleeps does so for at least half of the ticks of T. In the other tests it may have no reason to sleep and is not checked, and `glommio-final`, which stays awake for 7 us, is never checked.
- **`compio-spin` has no such bound in T, and only there.** This was decided on 2026-12-28, before any run of P1, when the figures of A25 were known: it slept in a tenth or more of its samples in 89 of 90 runs there. It stays a line that `rt2` has to beat. Its sleeps are printed beside it, and the report calls it "not kept awake in `timer1ms`". Without the line a rival would be gone, and with the bound compio would have no result for a fault known beforehand. `compio-spin-op`, which did stay awake, keeps its bound and has to be beaten as well. The cells and the sizes of the families do not change.
- **A run that is not valid leaves its block out of its cells.** A cell with fewer than 12 valid blocks on a host has no result. Each run left out is listed, and the report says for each cell how many blocks were left out and why.
- **Copies that are called different** (more than 5%, 13 of 16 blocks, on one host) are no copies. That test, pass and metric then has no result on that host. This holds for each of the three pairs of copies.
- **Refused by the script**, with exit 2 and before any word: hosts of different launches; a name with two binaries on a host; two of the builds with the same binary; a build from another commit than registered; a trial, test, block or settings string that is not registered, or a registered one that was not planned; a wrong CPU; a run that was measured for another time than registered; a planned run with neither a record nor a failure; a record without a row, one that does not agree with its row, or one with other settings than registered; blocks shuffled with another seed; two values of `run_id`, `sha` or `host_index` in one `env.txt` (added on 2026-12-28, before any run of P1); a file that is damaged, or a figure in it that is negative or no number. The refusal names the file, or the host, the pass and the run.
- **Missing data is never silently a lost host.** (Added on 2026-12-28, before any run of P1.) Every registered host, and every other one that was launched, has to be among the files given. Runs missing at the end of a pass are accepted only when `status.txt` has the `STOPPED` line that the sweep writes when it ends itself; the report then says how many were never made. A `FAILED` line stands for one run of one pass. Anything else that is missing is refused, and the refusal names it.
- **A host that died without that line, or sent nothing, is lost only when the caller says so,** with `--lost host-<i>=<reason>`. The whole host is then out, for every line and both passes, whichever way its figures point, and the report has the host and the reason at its top. This is refused without a reason, for a host with all its records, and for one that can be read as it is. The reason is committed before the first scoring.
- **The records of a lost host are counted on the disk.** (Changed on 2026-12-28, before any run of P1. Until then the rows of its `index.csv` were counted, so a damaged index was enough to throw away a host with every record.)
  - The script looks for each registered run in every phase, under `host-<i>` and `partial-host-<i>`, whether those files were given or not. If each one has a record that can be read, or a `FAILED` line, the host is not lost, whatever its `index.csv` says. The same holds when a `STOPPED` line accounts for the rest.
  - What cannot be counted stops `--lost`: a tarball that is not unpacked, `results.tgz` too and whatever its name is, or a link, because the search follows no link. The message names it. A tarball that cannot be unpacked has to be moved away, and the reason has to say so.
  - (Added on 2026-12-29, before any run of P1.) A damaged plan, or a `status.txt` that cannot be read or is cut off inside a line, is no way to lose a host that ended itself. `--lost` is refused when `status.txt` has a `STOPPED` line and there is no sound plan to place it in, when `status.txt` cannot be read or is cut off inside a line, and when a file on the disk is not the one that a tarball beside it holds. A `STOPPED` line behind the last round does not name its pass. It stands for a pass only if the trial that it names is planned there and has no good run in that round, and it excuses no pass that has a later one behind it.
  - (Changed on 2026-12-29, before any run of P1. Until then the first sentence of the point above spoke of any damaged file, which was not true, and the cases here were let through.) `--lost` is also refused when a line of `status.txt` is not, in full, one that the host writes about a registered run or trial; when a `STOPPED` line fits no plan of the host; and when `status.txt` has `exit=6`, `7` or `8`, with which the sweep ends itself, and no `STOPPED` line. The host sends its last `status.txt` once more in `DONE`. That file is held to the same, and a `STOPPED` line that is in `DONE` alone, because `results.tgz` never arrived, stops `--lost` too. So does a stop that the host tells of in the marker `FAILED`, which it sends before its results: `--lost` is refused when the marker `FAILED` begins with `exit=6`, `7` or `8`, or has a whole `STOPPED` line. Nothing else in the marker counts, because it also holds lines of the host's log. Such a host can then be neither read nor called lost, and there is no word until its `status.txt` is found. It may be made by hand from a sound `DONE` without its first line, and that is written down before the scoring. When no `DONE` arrived, it may be made from the `status.txt` of `partial.tgz` with the whole `STOPPED` line of `FAILED` put behind it, and that is written down before the scoring as well. A `status.txt` or `DONE` that is damaged in the bucket too is moved away, and the reason has to say so.
  - What stays open: a damaged record counts as a missing one, so a host that ended itself and has one can be called lost when no `FAILED` tells of the stop, and the report says how many records were there. When a `FAILED` does, that host can be neither read nor called lost until the record is found. A number that is damaged into another possible one is not seen. Without a `DONE` and without a `FAILED` that tells of the stop, neither is a stop that `status.txt` does not have, because the file is empty, gone, cut off between two lines or older than the stop. The report tells of an empty one, of a missing one within the limit named below, and of a missing `DONE`, not of the other two. So look for `DONE` and `FAILED` before a host is called lost.
  - A host that broke off leaves `partial.tgz` and `phase1.tgz` in `partial-host-<i>`, where `round2_unpack.py` does not look. They are unpacked by hand, each into a folder of its own, before the host is called lost. A collect that was broken off leaves `.staging-host-<i>`, which is searched too.
  - One missing record is enough for `--lost`. So the report says below the reason how much was thrown away, "N of 4,112 records were there", whether records that were there have no sound row in any `index.csv`, whether a `status.txt` was empty, and whether it was missing, in both phases or in one, whose folder it then names. For that it looks at folders with an `index.csv` or a plan: a phase that has neither, for example only single records under `trials/`, is not named when the other phase has its `status.txt`. It also says when no `DONE` was there. Of a host that sent nothing it says only "0 of 4,112 records were there" and that no `DONE` was. Read the reason together with that number.
- **A rehearsal gets no word.** `p1_verdict.py --records-only` says which planned runs, fields and cells are there and names each that is missing, on any CPU and with any number of blocks. It prints no ratio and no word. The normal call refuses the same records.
- **Time.** A host ends itself after 1,440 minutes. A run starts only if it ends 300 s before that.
- **One launch.** A stopped launch is not pooled with another, and no block is added later. A second one needs a dated line here and new seeds.

## Printed without a word

By the script: sleeps for each sample and CPU use of every line, as one median for each set and pass, and both CPU figures beside a lead of `rt2-base` over a line that sleeps; `rt2-at229` / `rt2-base`; the p99.9 of the three changes; `rt2-base` in ns on every host; and the feeds' p50 of the order cell, `biased-at229` / `biased-pre229` with its copy.

Not by the script yet, because the harness does not record them: on which CPU the notifier of `wake` ran, and the performance counters of `spawn` before and after #229.

Added on 2026-12-29, before the launch, no result seen: both are recorded now. The harness writes on which CPU the notifier of `wake` ran into the record of the run (#236), and `scripts/p1_host.sh` takes the counters after the order cell. The script still prints neither.

Added on 2026-12-29, before the launch, no result seen: host 3 gives no hardware counters. On one c6a.2xlarge (EPYC 7R13), `perf` answered `<not supported>` for cycles and instructions, and on one c8i.2xlarge (Xeon 6975P-C) it counted both. So the counters of `spawn` before and after #229 will be missing on host 3. That is not a zero.

## What it cannot say

- Loopback, one thread, no work for each message, three types of machine. `echo4k` and `timer100us` are not in it.
- AMD and the 6975P are one machine each. A word there is about that machine.
- `rt2-park` is not set against `tokio-base`, nor against awake rivals.
- Changes are timed with the awake default only. The sleeping mode before and after is not measured.
- A tail that lies at one value in every run cannot be told by the pooled test, however large the gap.
- One build is measured. (Added on 2026-12-28, before any run of P1.) The change to the harness in #236, which does not touch the source of `rt2`, moved `rt2` by up to 4.6% on shared machines (run 52349230108): the p99 of `timer1ms` was that much lower, 95% interval 1.6 to 7.3%, and both p50 were higher, by 3.5% in `wake` and 2.9% in `timer1ms`. A later run (52361918550) did not show these three shifts again. A word for `rt2` that rests on a gap of about that size is about this build.

## Not checked

- The CPU models of hosts 3 and 4, and whether they give performance counters. (Added on 2026-12-29, before the launch: read on one machine of each type. The models are those of the table, and the type of host 3 gives no hardware counters, that of host 4 does. Each host of the run compares its own model with the table before it builds.)
- Whether CPUs 1 and 2 are right for the order cell on a host with 8 CPUs. The program refuses a wrong pair.
- The sample counts of A25 on two of its three hosts.
- Why `compio-spin` slept in a tenth or more of its samples in T in 89 of 90 runs of A25. It has no bound there now ([above](#controls-and-what-has-no-result)). No other line that ran in A25 broke its bound in any run.
- The sleep bounds of the lines that did not run in A25, on records: `rt2-prewake`, `monoio-spin-op`, `monoio-spin-null`, `monoio-final-defer` and `tokio-final` in T, and `monoio-spin-op`, `monoio-spin-null` and `monoio-spin-null-defer` in W. The 627 sleeps behind the bound of the last one were seen with the poll on a socket (`op`). With the poll on `/dev/null`, as that line has it, up to 514 in 100,000 were seen on one shared Xeon.

## What is not built yet

The planted wait (`ARL_PLANT_NS`), and the launcher for five hosts and six builds. The trials file is there, `configs/rt2/p1.trials`, written by `scripts/rt2_trials.py` and held to the script by `tests/rt2_p1_trials_test.py`. Some of its lines run in two of the four tests, `# only: <trial>|wake,timer1ms`, and since 2026-12-28 `scripts/knob_sweep.sh` runs and `estimate()` in `scripts/round2_launch.sh` counts such a list; `tests/sh/knob_sweep_p1.sh` holds both to the 4,112 runs of this page. The script expects the order cell under the label `aws-order`, in the same folder as the two passes.

Added on 2026-12-29, before any run of P1: the launcher for the five hosts and the six builds is built, `RT2_STAGE=p1` in `scripts/round2_launch.sh`, with its tests in `tests/sh/p1_launch.sh` and `tests/sh/p1_host.sh`.

Added on 2026-12-29, before any run of P1: the planted wait is built too (#236), `ARL_PLANT_NS` in `src/workloads.rs`, with its tests in `tests/measured_thread.rs`.

This page is changed only with a dated line, and not after the first run of P1.

## The hosts, line by line

Added on 2026-12-29, before any run of P1. These are the lines of `configs/rt2/p1.hosts`, and `scripts/round2_launch.sh` plans nothing when the two differ. In order: host, type, CPU model, USD an hour in the estimate, USD an hour in the limit, seed, minutes until the host ends itself, passes, idle states in the quiet pass (`off`: turned off, `none`: the guest shows none).

```
0|c7i.2xlarge|8488C|0.357|0.357|11|1440|ordinary,quiet|off
1|c7i.2xlarge|8488C|0.357|0.357|12|1440|ordinary,quiet|off
2|c7i.2xlarge|8488C|0.357|0.357|13|1440|ordinary,quiet|off
3|c6a.2xlarge|7R13|0.306|0.42|14|1440|ordinary,quiet|none
4|c8i.2xlarge|6975P|0.375|0.42|15|1440|ordinary,quiet|off
```

A host is expected to need about 1,327 minutes, and the five together $38.75. If all of them run to their deadline at the limit prices, they cost $45.86. The limit is $46.00.

Added on 2026-12-29, before the launch, no result seen: **the quiet pass of host 3 does not turn idle states off.** The last column above came in with this line.

- What was read: one c6a.2xlarge (EPYC 7R13) and one c8i.2xlarge (Xeon 6975P-C), each started once with the image that was the newest on 2026-12-29, kernel 6.18.65. `launch` takes the one that is the newest at that moment. In the c6a.2xlarge Linux has no idle driver and shows no idle state on CPUs 1, 2 and 3, so there is nothing to turn off. In the c8i.2xlarge it shows four besides polling, and all of them turn off. No program of P1 ran on either.
- On host 3 "quiet" therefore means the CPU partition and the other settings of the quiet pass, but not idle states off. What the host below the guest does when a CPU halts is not known, and this run does not change it.
- All programs of a block run under the same condition there, so the ratios and the words are formed as registered. The size of a gap to a program that sleeps can be another one than with idle states off, and so can the word.
- **Every sentence on AMD's quiet pass has to say this.** `tune.txt` of the host says `0 of 0` and that the table allows it.
- A host whose CPUs show something else than its line says ends before any build. No other host, type or run goes without idle states off.
- No rule, count, seed, trial or price changes with this.

Added on 2026-12-29, before the launch, no result seen: a host that goes down and comes up again in its quiet pass ends there. Until now it would have started that pass again, and a run that is in the index twice is refused. It then has too few runs and no `STOPPED` line, and falls under "a host that died without that line" above.

Added on 2026-12-29, before the launch, no result seen: the prices are those of us-east-1, and P1 is launched in no other region. The $45.86 leaves out the disks (about $0.26), the public addresses and the uploads: about $0.86 together.

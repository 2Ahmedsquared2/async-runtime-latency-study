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
| `order-calm` | 8 | one message at a time, evenly spread, so nothing ever waits | 2,000 | 2,500 |
| `order-alone-10` | 8 | bursts of 10 on the marked feed; the others are open and silent | 5,000 | 2,500 |
| `order-alone-200` | 8 | the same with bursts of 200 | 50,000 | 2,500 |
| `order-burst-8x10` | 8 | a burst of 10 for every feed at the same moment | 40,000 | 2,500 |
| `order-burst-32x10` | 32 | the same | 40,000 | 1,250 |
| `order-burst-64x10` | 64 | the same | 40,000 | 937 |
| `order-burst-32x200` | 32 | a burst of 200 for every feed at the same moment | 400,000 | 1,250 |

The name of a flood is its feeds times its messages per feed. **The control of a flood is `order-alone` with the same burst size.** With more feeds the bursts come less often, so the messages a second stay the same. The 10 is a guess at an ordinary burst, not taken from recorded data. 200 is there because it is more than the 128 calls.

The schedule follows from a fixed seed, is the same for every runtime, and does not wait for the program.

**How a flood is held back.** One thread cannot write to 64 connections at one moment. So it starts early, 25 us per feed, and writes the whole burst to the kernel. The program may already see the first message, but the check that every message goes through holds it there until the burst is out. Then all feeds are free at once. This has two effects, the same for every trial:

- a runtime that sleeps is already awake when the burst is released, so waking up is not in these delays;
- the time it is held is in `cpu_ms`.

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
| `order_send_lag_p99_ns` | how late the exchange was |
| `order_feed_read_per_s` | feed messages read per second in the measured part |
| `order_feed_kept_up_pct` | feed messages read in the measured part, of those sent in it |
| `order_feed_delay_p50_ns`, `order_feed_delay_p99_ns` | from the due time of a feed's burst until its last message was read: what the other feeds pay |
| `order_program_cpus` | the CPUs that the program could use |
| `cpu_ms` | CPU time in the measured part without the exchange's two threads, which never sleep |

Counting the feeds that wait costs each feed one atomic add per burst, and the marked message one load before its order leaves (two in `order-calm`), whatever the number of feeds.

## When a run or a trial has no result

- **A late run** is left out: the p99 of the exchange's own lateness is over 50 us. It is one number for every trial and workload, so it does not depend on how fast the runtime was.
- **SENT LATE**, or **n of 20 RUNS**: more than 2 of a trial's 20 runs in a workload are late or missing, counted together.
- **FEEDS BEHIND**: any run read under 99% of its feed messages in time. A runtime that sends orders early and drops behind on the feeds has not solved anything.
- **NO QUEUE**: a flood says something only if other feeds were waiting. In every valid run, at half of the orders or more, at least a quarter of the other feeds must have had unread messages when the marked one was taken.
- **FEEDS READ FIRST**: `smol-biased` and `glommio-latency`, by name, can read the other feeds before the marked one, and then few are left to count. They get this note in place of NO QUEUE when their median p50 from the hand-over is over twice the one of their control. No other trial has this exception.

**Runs that hang or fail** are counted in the row of their trial and named at the end of the page with their reason, and none is repeated. A run hung when orders or feed messages were still missing 10 s after its end, or when it had to be stopped from outside.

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

The trial stays as it is, because this is the tool that glommio ships, used as meant.

## The table

`scripts/order_burst_table.py` divides the median p99 from the hand-over in each flood by the same trial's in its control, per host, with a 95% bootstrap interval. Whole interval above 1.5: `delay`. Whole interval at or below 1.5: `none`. Otherwise `open`. In the row of `rt2-base` it also prints the saving: its p99 from the hand-over minus that of `rt2-biased`, in microseconds.

Its first line says whether the run counts:

- **`RESULT: valid`**
- **`NO RESULT`**: not two hosts, or `plain`, `plain-held`, `rt2-base` or `rt2-biased` has no figure in a flood or a control.
- **`NONE`**: the run cannot tell a delay from no delay, whatever `rt2` shows. One of those four had no queue in a flood, or `plain` or `plain-held` did not come out as it must. `plain` has no runtime and asks the marked feed first, and must be `none` in every flood on both hosts. `plain-held` is the same loop with a planted fault, it keeps the order until no feed has anything left, and must be `delay` in all of them.

### Why the limit for `plain` is 1.5 too

Every trial is called `delay` above 1.5, and that word should mean that other feeds held the order up. `plain` cannot hold it up for long: it asks the marked feed before every message of another one, so an order waits for one foreign message at most. What `plain` still loses in a flood is what the flood costs any program, for example reads that find their data in no cache. As long as that stays at or below 1.5, a ratio above 1.5 needs another cause. If `plain` itself were above it, a `delay` of a runtime could be that cost alone. So the two limits are one number, and `plain` cannot get a wider one of its own.

### `plain` runs first, and can end the run

A valid run needs `plain` within its limit, so each host runs `plain` and `plain-held` first, in all seven workloads, and judges `plain` on its own records. The other 18 trials run only if `plain` is `none` in all four floods. Otherwise the host stops there:

- `plain` is above 1.5 in a flood, or its interval reaches above it: `NONE`.
- `plain` has no figure, because its runs were late or missing or its feeds behind: `NO RESULT`.

`plain-held` never stops a run. It is judged at the end with the rest. The price of the two stages is that the first two trials are not mixed in time with the others. Each trial is compared only with its own control, which is in the same stage.

**A stop is a likely outcome.** In trials on shared CI machines `plain` came close to the limit with 64 feeds of 10 messages, and then went above it:

| machine | runs | `plain` at 64x10 |
|---|---|---|
| 1 | 5 | 1.49 |
| 2 | 5 | 1.26 |
| 3 | 20, short | 1.54 (1.48 to 1.58): stop |
| 4 | 20, short | 1.91 (1.75 to 2.01): stop |
| 5 | 20, short | 1.95 (1.78 to 2.04), with wider limits set there to test the second stage |

On machines 3 to 5 a run was 1 to 3 seconds long and the exchange's two threads shared one core. None of this is a result. It is here because the limit was written down first and was not moved after these trials.

## The design changed before any measured run

No run on a measured host has been made yet. The first design sent the bursts of the feeds one after the other, 8 us apart, 200 messages each. A program that needs under 40 ns a message would have finished each burst before the next one came. No queue would have formed, and "no delay" would have said nothing. That is why a flood is now released at once, and why the record counts the feeds that wait.

Changed at the same time:

- bursts of 10, with a control of their own;
- one limit of 50 us for lateness. Before, a run was late above 10 us and a tenth of its own p99, which threw out fast runs and kept slow ones;
- both hosts and all four needed trials must be complete, with at most 2 of 20 runs lost;
- the page no longer ends with a decision about building.

The two stages and their stop rules came last, after the first two trials in the table above. The limit of 1.5 is from the first design.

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

`tokio-base` is tokio as it comes, with a thread per CPU, but not on the exchange's two cores. All others have one thread on CPU 3, so `tokio-base` has more CPUs than they do. The sibling of CPU 3, expected to be CPU 11 on the measured host, is not reserved: a helper thread that a runtime starts and does not pin, such as smol's own, may run there and share the core. `rt2` never sleeps by default and the others do; `rt2-park` sleeps as they do. `rt2-aa` is `rt2-base` again and shows the noise.

`rt2` also reads all that waits on a socket with one call, the others one message per call. `rt2-noahead` is without that, and `tokio-buffered` is tokio with it: each feed is read through tokio's `BufReader` of 32 KiB, as much as `rt2` reads ahead. There is no buffered `tokio-biased`, because no further trial fits into the time of the run. So `rt2-biased` against `tokio-biased` is not an even comparison: one reads ahead and the other does not.

## Running it

Linux with io_uring, and three free cores: two for the exchange, one for the runtime.

    cargo build --release --locked --features rt2
    ARL_ORDER_CPUS=2,4 ARL_KNOBS='{"pin_core":3}' target/release/order_burst rt2 order-burst-64x10 1 15 out.json

The CPUs here and in `configs/order-burst/trials` are those of the measured host, where 2, 3 and 4 are three cores. Look at `/sys/devices/system/cpu/cpu*/topology/thread_siblings_list` before you run it elsewhere. The program refuses to run when `pin_core` is on a core of the exchange, or when it cannot read which CPUs share one.

Both stages, and then the table:

    TRIALS=configs/order-burst/trials VERSION=order-burst REPS=20 \
      WORKLOADS="order-calm order-alone-10 order-alone-200 order-burst-8x10 order-burst-32x10 order-burst-64x10 order-burst-32x200" scripts/order_run.sh run
    python3 scripts/order_burst_table.py results/order-burst/index.csv --trials configs/order-burst/trials

The first stage takes about an hour, and all 20 trials about eleven. With the index of one host the first line is `NO RESULT: 1 of 2 hosts`, or `NONE` if `plain` was over its limit; the tables below it are printed either way.

`ROUND=order scripts/round2_launch.sh plan` prints the plan for the same on two c7i.4xlarge hosts, with the cost of the whole and of the first stage. It takes no other numbers.

## What it does not show

It is one machine, loopback and a mock exchange: no network card, no encryption, no WebSocket, and no real exchange or account. The kernel does the receiving side of loopback on the exchange's CPU, which a network card would not. The program does nothing with a message but check it; a handler that does real work builds a longer queue.

A run has 937 to 2,500 orders, so its p99 rests on 9 to 25 of them; only medians over many runs say something, and there is no p99.9 worth reading. Every run has the same schedule, so 20 runs show the noise of the machine and not of the schedule.

Runs on a shared machine, such as a CI runner, are called trials here. They show that the program works and nothing about speed.

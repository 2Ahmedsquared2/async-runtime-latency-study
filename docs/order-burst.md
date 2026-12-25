# Order burst

How long does an urgent order take to leave while market data floods in? `order-burst` asks that of all six runtimes. It is exploratory: nothing here is registered, and it ranks nobody. It was written to answer one question about `rt2`: does its fair share of 128 socket calls per poll ([rt2.md](rt2.md)) hold an order back after a task has read a lot?

It is a binary of its own, `src/bin/order_burst/`, so the study's program does not change by it. [tick-to-order.md](tick-to-order.md) times the same path with one feed and no flood.

## What happens in a run

A mock exchange inside the process sends 64-byte feed messages on 8, 32 or 64 connections and takes 64-byte orders on one more, over loopback. The program has one task per feed. One feed is the marked one: in each of its groups one message, at a place that changes, asks for an order, and the task that reads it sends the order.

| workload | feeds | what they get |
|---|---|---|
| `order-calm` | 8 | one message at a time, evenly spread, so nothing ever waits |
| `order-alone` | 8 | groups of 200 messages on the marked feed; the others are open and silent. **The control** |
| `order-burst-8`, `-32`, `-64` | 8, 32, 64 | a group of 200 for every feed, 8 us apart, in an order that changes |

A flood is 400,000 messages a second with any number of feeds; with more feeds the groups come less often and are longer together. The schedule follows from a fixed seed, is the same for every runtime, and does not wait for the program.

Every byte of every feed message and of every order is compared. A wrong, missing or extra one ends the run with exit code 1 and no record.

## The two delays

- **From the due time** (`p50`, `p99`): from the moment the marked message should have been sent until the exchange has read the whole order. This is the headline and is always printed. A message that the exchange sent late makes it larger.
- **From the hand-over** (`order_from_sent_p50_ns`, `order_from_sent_p99_ns`): from just before the exchange hands the marked message's group to the kernel. **The decision uses this one**, so that a late exchange is not charged to a runtime. If the kernel does not take the group because the program has not read the one before, that wait stays in.

wrk2, the open-source HTTP load generator, does the same: it counts from the time a request should have been sent, and prints the "uncorrected" delay from the real start beside it. It has one kind of request and no urgent one, which is what this adds.

| field | meaning |
|---|---|
| `order_send_lag_p99_ns` | how late the exchange handed over its groups, all feeds |
| `order_feed_read_per_s` | feed messages read per second in the measured part |
| `order_feed_kept_up_pct` | feed messages read in the measured part, of those sent in it |
| `order_feed_delay_p50_ns`, `order_feed_delay_p99_ns` | from the due time of a group until its last message was read: what the other feeds pay |
| `cpu_ms` | CPU time in the measured part without the exchange's two threads, which never sleep |

## When a run or a trial has no result

These limits were written down before the first run on a measured host.

- **Invalid run:** `order_send_lag_p99_ns` is over 10 us **and** over a tenth of the run's `order_from_sent_p99_ns`. Then the flood was not the one described above. The run is left out and counted.
- **SENT LATE:** more than a tenth of a trial's runs in a workload are invalid. Leaving out a few is allowed, more would pick the runs.
- **FEEDS BEHIND:** any run read under 99% of its feed messages in time. A runtime that sends orders early and drops behind on the feeds has not solved anything.
- Fewer than 5 valid runs.

## The decision

`scripts/order_burst_table.py` divides the median p99 from the hand-over in each flood by the same trial's in `order-alone`, per host, with a 95% bootstrap interval. Whole interval above 1.5: `delay`. Whole interval at or below 1.5: `none`. Otherwise `open`.

- **NONE:** the run cannot tell the two apart, whatever `rt2` shows. `plain` has no runtime and asks the marked feed first, and must be `none` everywhere. `plain-held` is the same loop with a planted fault, it keeps the order until no feed has anything left, and must be `delay` everywhere.
- **STOP:** `rt2-base` is `none` at 8, 32 and 64 feeds on every host. Then there is no problem to fix.
- **GO ON:** `rt2-base` is `delay` on every host for at least one number of feeds.
- **OPEN:** anything else.

### Why the limit for `plain` is 1.5 too

Every trial is called `delay` above 1.5, and that word should mean that other feeds held the order up. `plain` cannot hold it up for long: it asks the marked feed before every message of another one, so an order waits for one foreign message at most. What `plain` still loses in a flood is what the flood costs any program, for example reads that find their data in no cache. As long as that stays at or below 1.5, a ratio above 1.5 needs another cause. If `plain` itself were above it, a `delay` of a runtime could be that cost alone. So the two limits are one number, and `plain` cannot get a wider one of its own.

This was settled before any run on a measured host, and after trials on shared machines in which `plain` came close: with 64 feeds its ratio was 1.49 on one machine and 1.26 on another (5 runs each), with 8 feeds 1.03 and 1.05. The limit stayed as it was. A measured run in which the interval of `plain` reaches above 1.5 in any flood therefore says NONE.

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

`tokio-base` is tokio as it comes, with a thread per CPU. All others have one thread on CPU 3, so `tokio-base` has more CPUs than they do. `rt2` never sleeps by default and the others do; `rt2-park` sleeps as they do. `rt2` also reads all that waits on a socket with one call, the others one message per call; `rt2-noahead` is without that, and `tokio-buffered` is tokio with it: each feed is read through tokio's `BufReader` of 32 KiB, as much as `rt2` reads ahead. `rt2-aa` is `rt2-base` again and shows the noise.

## Running it

Linux with io_uring, and three free cores: two for the exchange, one for the runtime.

    cargo build --release --locked --features rt2
    ARL_ORDER_CPUS=2,4 ARL_KNOBS='{"pin_core":3}' target/release/order_burst rt2 order-burst-64 1 30 out.json

All trials, and the table:

    TRIALS=configs/order-burst/trials LABEL=local VERSION=order-burst REPS=20 MEASURE_S=10 MEASURE_S_order_burst_32=20 MEASURE_S_order_burst_64=30 \
      WORKLOADS="order-calm order-alone order-burst-8 order-burst-32 order-burst-64" scripts/knob_sweep.sh
    python3 scripts/order_burst_table.py results/order-burst/index.csv --trials configs/order-burst/trials

`ROUND=order scripts/round2_launch.sh plan` prints the same on two c7i.4xlarge hosts, with its cost.

## What it does not show

It is one machine, loopback and a mock exchange: no network card, no encryption, no WebSocket, and no real exchange or account. The kernel does the receiving side of loopback on the exchange's CPU, which a network card would not. The program does nothing with a message but check it. A run has about 900 to 2,500 orders, so its p99 rests on 9 to 25 of them; only medians over many runs say something, and there is no p99.9 worth reading. Runs on a shared machine, such as a CI runner, show that the program works and nothing about speed.

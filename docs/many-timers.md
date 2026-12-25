# Many timers: does rt2 need a timer wheel?

Exploratory. No registered stage uses this, and no ranking of runtimes comes from it.

A server with a timeout on every connection cancels one timer and sets another with each message. `rt2` keeps its timers in a heap, where that work grows with the number of timers. A wheel would not grow like that, but it is more code. This test decides whether that code is worth writing.

## What is measured

One thread runs two groups of N connections. In one group each connection waits for its next message with a timeout, in the other without. N is 100, 1,000 or 10,000. A run has three parts:

1. **Flood.** 64 messages at a time, in blocks of 4,096, with and without a timeout in turn. The cost of a re-arm (`rearm_ns`) is the mean time per message of the first group less that of the second. So it holds the timeout as the runtime offers it, not the timer structure alone.
2. **Paced.** 32 messages every millisecond over TCP, from a thread of its own. The delay runs from the time a message was due to the end of the poll that took it.
3. **Silence.** No more messages. Every timeout must now fire once and not before its deadline.

In the `usual` order each new deadline is later than all others, as with one fixed timeout for all connections. In the `mixed` order a timeout is between one and two times as long, so new deadlines fall between the old ones.

A run fails when a timeout fires early, over 2 s late, or while messages still run, when a message is lost or out of order, when a task is woken for nothing, or when not all N timeouts are live at the start and the end. Its record is still written, with the reason in `failed`.

The runtimes are tokio, smol, glommio, monoio, compio and `rt2`, each with its own timeout function. smol has none, so the test uses the form from its documentation, `or` with `Timer::after`.

## How to run it

On Linux with io_uring:

```
cargo build --release --locked --features rt2 --bin many_timers
ARL_TIMERS_CPU=1 ARL_KNOBS='{"pin_core":2}' target/release/many_timers tokio timers-10000-usual 0.5 2 /tmp/host-0/tokio-1.json
```

The arguments are the runtime, the workload (`timers-<N>-<usual or mixed>`), the warm-up and the measured time in seconds, and the file for the record. `ARL_TIMERS_CPU` is the CPU of the sending thread. `rt2` also takes `"idle":"park"`. With 0.5 and 2 s a run takes about 6 s in the usual order and up to 10 s in the mixed one, most of it silence.

Exit code 0 is a good run, 1 a run that broke a check, 2 a refused command and 3 a kernel that refused io_uring.

Then, with one folder of records for each host:

```
python3 scripts/many_timers_table.py /tmp/host-0 /tmp/host-1
```

It exits with 0 when there is a decision, 1 with NO RESULT and 2 when it refuses the input.

## The rules

They were written before the first run that was scored.

**No wheel when `rt2`'s heap is within 1.1 times the best of the six runtimes at 10,000 timers.** In detail:

- The figure is the cost of a re-arm, with a timeout less without, and not the time of the whole message. The median over the runs stands for a runtime.
- The ratio is `rt2` over the lowest of the other five. When `rt2` itself is the lowest, the ratio is below 1 and the answer is the same as with all six.
- The ratio has a 95% bootstrap interval. The lowest runtime is picked again in each resample, because which one is lowest is uncertain too.
- The whole interval at or below 1.1 is **NO WHEEL**. The whole interval above is **NOT WITHIN 1.1**. Anything else is **OPEN**.
- All hosts and both orders must give the same answer. Otherwise it is OPEN. Hosts and orders are never pooled.
- Runs that failed do not count. For a runtime with fewer than 5 good runs the comparison is made a second time with its failed runs in. If the answer changes, it is OPEN. This is there for compio, see below.
- `rt2` with `idle=park` is shown and never decides.
- **OPEN means that the runs are repeated once with twice the rounds.** If it is still OPEN, no wheel is built.

**NO RESULT** is not an answer. It is printed when a runtime is missing or has fewer than 5 runs, when `rt2` has fewer than 5 good ones, when a run has fewer than 10,000 paced messages of either group or fewer than 100,000 in the flood, when a cost is not above zero, or when the runs of a host differ in times or CPUs.

The delay decides nothing. A run whose sender was late is left out of the delay table, and when that is more than a tenth of the runs the table says SENT LATE.

## compio

compio 0.13.2, the version in `Cargo.lock`, fires timeouts early once others were cancelled. A cancelled timer stays in its heap, and when its time comes it completes the newer timer that got the same key. With one added line that also takes a cancelled timer out of the heap, no timeout was early. compio-runtime 0.9.0 still has the fault and 0.9.1 does not.

So all its runs fail here, and the test in `tests/many_timers.rs` expects that. If a later version is put in and the test goes red, that is why.

Its cost is still measured, and it is in the second comparison above. If it were the lowest, `rt2` could be within 1.1 of the others and not of compio, and the answer would be OPEN.

## What it cannot show

- **The timer structure alone.** The cost holds the whole timeout: its future, its waker, and the clock reads. A runtime can lose here for another reason than its heap or wheel.
- **Other patterns.** Every connection has one timeout and nearly all are cancelled. Many timers that do fire are another load.
- **More than 10,000 timers.** A heap gets slower with more.
- **A real network.** The paced messages come over loopback.
- **Anything from a shared machine.** A run there shows that the test works. The rules are for hosts that run nothing else.

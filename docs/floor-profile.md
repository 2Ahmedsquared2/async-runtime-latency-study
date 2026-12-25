# What one core can echo without a runtime, and where its time goes

Exploratory. No registered stage uses this, and no ranking of runtimes comes from it.

The claim to test: the kernel, and not `rt2`, limits the echo rate. Two reviews of the code came to it without a profile. This page is about the tool that can show them wrong.

## What is measured

1. **The highest rate** with a p99 of at most 1 ms, as in T0, for the ten trials of `configs/throughput/floor.trials`. Three of them have no runtime. `null` is the plain server of T0 and T1. `null-et` reads all that waits and answers each message with its own write. `null-batch` answers everything it read with one write. `tokio-buffered` is tokio with its buffered reader and writer, flushed when no whole message is left, so it is the twin of `null-batch`.
2. **The share of the server core outside the kernel**, at one fixed rate, with `perf`. Two rates: 137,073 a second, the half load of T1's ladder, and 90% of the lower highest rate of `rt2-park` and `tokio-base`.
3. **How many messages each read found**, at 50, 75, 90 and 100% of the trial's own highest rate.

`null` reached 0.83 and 0.81 of tokio in T1. Why is open. One repetition on a shared CI machine did not show the gap.

## How to run it

On Linux as root, on a machine with a spare core for the server:

```
CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release --locked --features rt2,floor
cargo build --release --locked --features floor-count --target-dir target/count
BIN=target/release/async-runtime-latency COUNT_BIN=target/count/release/async-runtime-latency \
  RATE=137073 GEN_CPUS=1,2,4,5,6,7 scripts/perf_profile.sh /tmp/profile
```

The tables go to the screen and to `/tmp/profile/report.md`. The trials pin `rt2` to core 3; on a smaller machine give a changed copy of the trials file in `TRIALS` and the core in `SERVER_CPU`.

One step at one rate, without `perf`: `ARL_TPUT_MODE=fixed ARL_TPUT_RATE=100000 ARL_TPUT_SECS=5`, with `ARL_TPUT_SERVER_CPU` and `ARL_TPUT_GEN_CPUS` as always.

The whole thing on two hosts is `ROUND=tput TPUT_STAGE=floor WORKLOADS=echo64r` of `scripts/round2_launch.sh`. On the host, `scripts/floor_run.sh` builds both programs and tries `perf` before the paid runs, and takes the profiles after them, three times each. Then:

```
python3 scripts/floor_table.py report <host 0>/results/throughput <host 1>/results/throughput
```

## The rows of the profile

| row | what is in it |
|---|---|
| kernel send, kernel receive, epoll | the kernel's work inside those calls |
| softirq | software interrupts, wherever they hit |
| call entry | the way into the kernel and back, with libc's function around it |
| other kernel | the rest of the kernel |
| runtime | `rt2`, tokio or mio, with what std does for them |
| program | the echo task itself |
| other user code | user code that no rule places; the most frequent functions are listed |
| other processes | another program that ran on this core |
| unknown | the server's samples that `perf` could not name |

"Outside the kernel" is runtime, program and other user code. The row under it adds all of `unknown`, as the worst case. The rows add up to 100%, but for rounding.

## The rules

They were written before the run.

- The claim is **refuted** if `null-et` reaches 1.2 times `rt2-base` or more on both hosts, or if `rt2-park` spends over 25% outside the kernel at the higher rate, in every repetition on both hosts.
- It **stands** if both hosts say no to both. For the second rule `unknown` then counts as outside.
- Anything between is **open**.
- Joined writes are worth building if `null-batch` reaches 1.5 times `null-et` or more on both hosts.
- A trial with fewer than 20 runs on a host, or a profile whose generator was late, is **no result**.

## What it cannot show

- **The network card.** Client and server share one machine. A send over loopback runs the receive path of the other side inside itself, so `softirq` holds the generator's half of the TCP work too. The kernel's share is larger here than for a server with a real card, and the runtime's is smaller.
- **Time with interrupts off.** The event is the clock (`cpu-clock`), because a cloud machine may have no hardware counters. It cannot fire while interrupts are off. That time shows at the function that turns them on again.
- **What spinning costs.** `rt2-base` and `rt2-noahead` spin when idle, so they are full at any rate. The profile takes `rt2-park` and `rt2-park-noahead`.
- **Speed, from the counting build.** It adds work to every call. Its rates are never quoted.
- **The same queue for every server.** `null` and the runtimes without read-ahead take one message a read, so three waiting messages show as a 3, a 2 and a 1. A server that takes them all shows one 3. Compare such a server only with one that reads the same way.
- **Causes below the call.** A large `kernel send` does not say which part of the TCP stack is slow.
- **The burst.** Its groups come every 10 ms and the CPU counter moves in steps of 10 ms, so no CPU figure is taken there.

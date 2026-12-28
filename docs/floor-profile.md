# What one core can echo without a runtime, and where its time goes

Exploratory. No registered stage uses this, and no ranking of runtimes comes from it.

The claim to test: the kernel, and not `rt2`, limits the echo rate. Two reviews of the code came to it without a profile. This page is about the tool that can show them wrong.

## What is measured

1. **The highest rate** with a p99 of at most 1 ms, as in T0, for the ten trials of `configs/throughput/floor.trials`. Three of them have no runtime. `null` is the plain server of T0 and T1. `null-et` reads all that waits and answers each message with its own write. `null-batch` answers everything it read with one write. `tokio-buffered` is tokio with its buffered reader and writer, flushed when no whole message is left, so it is the twin of `null-batch`.
2. **The share of the server core outside the kernel**, at one fixed rate, with `perf`. Two rates: 137,073 a second, the half load of T1's ladder, and 90% of the lower highest rate of `rt2-park` and `tokio-base`.
3. **How many messages each read found**, at 50, 75, 90 and 100% of the trial's own highest rate, which is the median of its 20 searches on that host.

The feature `floor` also builds six servers that came later and are not in `floor.trials`: `rt2-buffered`, `tokio-joined`, `smol-buffered`, `glommio-buffered`, `monoio-buffered` and `compio-buffered`. Each answers all whole messages of a read with one write, and all six have the same loop (`src/tput/buffered.rs`). Compare them with `tokio-joined` and not with `tokio-buffered`, which copies each message twice. They are for the stage `options` (amendment A26 of `round3-registration.md`), and nothing on this page was measured with them.

`null` reached 0.83 and 0.81 of tokio in T1. Why is open. One repetition on a shared CI machine did not show the gap.

## How to run it

On Linux as root, on a machine with a spare core for the server:

```
CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release --locked --features rt2,floor
cargo build --release --locked --features floor-count --target-dir target/count
BIN=target/release/async-runtime-latency COUNT_BIN=target/count/release/async-runtime-latency \
  RATE=137073 GEN_CPUS=1,2,4,5,6,7 scripts/perf_profile.sh /tmp/profile
```

The tables go to the screen and to `/tmp/profile/report.md`. `COUNT_BIN` adds a second run of each trial, for the calls of one echo. The host leaves it out, because it has taken its counts by then. The trials pin `rt2` to core 3; on a smaller machine give a changed copy of the trials file in `TRIALS` and the core in `SERVER_CPU`.

One step at one rate, without `perf`: `ARL_TPUT_MODE=fixed ARL_TPUT_RATE=100000 ARL_TPUT_SECS=5`, with `ARL_TPUT_SERVER_CPU` and `ARL_TPUT_GEN_CPUS` as always.

The whole thing on two hosts is `ROUND=tput TPUT_STAGE=floor WORKLOADS=echo64r` of `scripts/round2_launch.sh`. On the host, `scripts/floor_run.sh` builds both programs and tries `perf` before the paid runs. The try is a recording of 20 s at 137,073 a second, as in the profiles, and its time of `perf script` is in `floor/try.txt`. Over 45 s ends the host there, because the last profiles would not fit. After the runs it takes the counts of messages per read and then the profiles, three times each, the 90% rate before 137,073. The counts come first, and a copy of them is sent as `floor-counts.jsonl` before `perf` runs again, so nothing that goes wrong with `perf` can cost them. Then:

```
python3 scripts/floor_table.py report <host 0>/results/throughput <host 1>/results/throughput
```

Every run has a time limit. One that fails or hangs is a `FAILED` line in `floor/status.txt` and costs only itself. The rest goes on, and the status at the end is 1. Without a failure there is no `status.txt`. `floor_table.py` prints what there is, with NO RESULT where something is missing. Each profile folder has the version of `perf` in `perf-version.txt` and the seconds of each `perf script` in `script-seconds.txt`.

The counts and the profiles are not shuffled: in each repetition the trials come in the order of the file, and in the counts the rates go up from 50 to 100%. A host that drifts within a repetition would look like a difference between trials; the three repetitions show a drift only from one to the next.

No count and no profile runs into the last 300 s before the host's deadline, which are for the upload. What did not get a turn is a `FAILED` line with `no time left`.

**After a `FAILED` line the host is not lost, and nothing has to be paid for again.** Its status is 1, so it sends `results.tgz` and not `phase1.tgz`. `collect` then prints `MISSING phase1.tgz`, puts the host under `partial-host-<i>/` and ends with 2. All runs, and every count and profile that worked, are in `partial-host-<i>/results.tgz`. Unpack it, and the report reads it like any other.

If a host is lost before that last upload, what it had sent is in the same folder one file at a time. Bring it into the form that the report reads, in `partial-host-<i>/`:

```
mkdir floor && cp floor-counts.jsonl floor/counts.jsonl
cat trials/*/echo64r/rep*.json > host-<i>.jsonl
```

and give the report that folder. The profiles of that host are gone then. Before the second line, move away the `rep<n>.json` of every run that `results/throughput/status.txt` in `partial.tgz` names as `FAILED`: the host sends what such a run left too, and a cut record costs the host all its searches in the report.

## The rows of the profile

| row | what is in it |
|---|---|
| kernel send, kernel receive, epoll | the kernel's work inside those calls |
| softirq | software interrupts, wherever they hit |
| call entry | the way into the kernel and back, with libc's `send`, `recv` and `epoll_wait` but not its other functions around a call |
| idle loop and wake-up | what the kernel's idle loop does besides the halt, mostly the switch to the thread that was woken |
| other kernel | the rest of the kernel |
| runtime | `rt2`, tokio or mio, with what std does for them |
| program | the echo task itself |
| other user code | user code that no rule places; the most frequent functions are listed |
| other processes | another program that ran on this core |
| unknown | the server's samples that `perf` could not name |

"Outside the kernel" is runtime, program and other user code. The row under it adds all of `unknown`, as the worst case. The rows add up to 100%, but for rounding. Samples in the halt itself are idle and in no row.

libc's functions around the calls are user code as well, and they are split. `send`, `recv` and `epoll_wait` are in `call entry` and so not in this sum. `readv`, and the two functions that switch thread cancellation on and off around a call, are in `other user code` and so in it, under the names that `perf` gave them in the first paid run (`__GI___readv` and so on). There they were 43 to 64% of the sum for `rt2-park` at the 90% rates. With all of user mode counted, its share was 3.3 to 3.9% and not 2.6 to 3.1%. Mind this when servers are compared: `rt2` reads with `readv`, which counts as outside, and tokio with `recv`, which does not.

### Two clocks

There are two figures for how long the core was busy: the samples, and the idle column of `/proc/stat`. They can differ a lot on a core that sleeps often. In runs of 5.5 s at 40,000 a second on a CI machine, `/proc/stat` had 509 to 876 ms more busy time. It was about 0 for `rt2-base`, which never sleeps, and at 137,073 a second, where that core was full.

Between 49 and 68% of the gap was a mistake of the table: it counted all work in the kernel's idle loop as idle. That work has a row of its own now. The rest, 175 to 452 ms, fits the interrupt that wakes the core, but this is not proven. So neither clock is taken as the right one:

- the nanoseconds of a row come from its own samples, and the total by `/proc/stat` stands under them;
- the share outside the kernel has a **lower** figure, over the longer busy time, and an **upper** one, over the shorter;
- `with unknown` is the upper figure with all of `unknown` added, and `gap` is the difference of the clocks in percent of `/proc/stat`.

On the two hosts of the first paid run the gap had the other sign: the samples showed more busy time than `/proc/stat`, by up to 2.2 s of 20 s at 137,073 a second. That excess is the time of the samples in `cpuidle_enter_state`, to within 10 ms at the 90% rates and 101 ms at 137,073. This function is around the halt and counts as `idle loop and wake-up`, so as busy. It fits a halt whose time shows where interrupts go on again, which is suspected and not proven. If it is so, the core slept in that time, `/proc/stat` is the better clock there, and the upper figure is nearer than the lower one. The row `idle loop and wake-up` at 137,073 is then too large as well, and the shares of all other rows are too small. For `rt2-park` on host 0, first repetition, `cpuidle_enter_state` has 2,975 of the 38,590 busy samples: 7.7 points of a row of 18.4%.

A recording with fewer than 98% of the samples that its time should give is refused.

## Messages per read

A run **held its rate** when the generator was on time, no echo was lost, p99 was at most 1 ms and at least 99% of the offered rate came back. Only those runs are in the table of messages per read. The others have a table of their own. Fewer than 3 of 3 is printed in bold.

At 100% a run will often not hold, because the rate is a median: about half of the searches ended below it. A line there with NO RESULT, or with 1 or 2 runs, is expected and no fault of the host.

The counter costs some servers more than others. After each read that fills its buffer it asks the kernel how much is left (`FIONREAD`). Servers without read-ahead fill their buffer with every message, those with a 32 KB buffer almost never. So near the highest rate a server without read-ahead can fall behind because of the counter, and then find more messages a read. The table prints the time of these calls in percent of the server's CPU time. On a CI machine that was about 3% for `null`, `tokio-base`, `tokio-current` and `rt2-park-noahead`, and 0 with read-ahead.

## The rules

They were written before the run.

- The claim is **refuted** if `null-et` reaches 1.2 times `rt2-base` or more on both hosts, or if `rt2-park` spends over 25% outside the kernel at 90% of the lower highest rate, in every repetition on both hosts. The profile at 137,073 does not decide this, also when it is the higher of the two, unless the 90% rate is 137,073 itself.
- It **stands** if both hosts say no to both. For the second rule `unknown` then counts as outside.
- Anything between is **open**.
- Joined writes are worth building if `null-batch` reaches 1.5 times `null-et` or more on both hosts.
- A trial with fewer than 20 runs on a host, fewer than 3 profiles at a rate, or a profile that did not hold its rate, is **no result**. Held means the same as for the messages per read. A server that falls behind handles more messages a call, so its share is not the share at that rate. One such repetition is enough.
- The 90% rate comes from the medians of `rt2-park` and `tokio-base`. So the 25% rule is also **no result** when one of the two has fewer than 20 runs on a host, or when any of those runs is only a lower bound, because the search was capped or the generator ran out first. The profile was then taken at a rate that may not be 90% of the maximum. The report names the host and the reason under the rule.

The limits are as they were. The last point was settled in [a comment on #197](https://github.com/2Ahmedsquared2/async-runtime-latency-study/pull/197), before the run had a result, and only put into `floor_table.py` afterwards. Added later, also before the run: which rate decides and that it must be held, and, for the two clocks, the 25% rule says yes only if every lower figure is over 25, and no only if every figure with unknown is at most 25.

`null-et` sleeps when it has nothing to do and `rt2-base` never does. If sleeping costs something near the highest rate, that lowers `null-et` and helps the claim. So `null-et` over `rt2-park`, which sleeps too, is printed beside the first rule. It decides nothing.

## What it cannot show

- **The network card.** Client and server share one machine. A send over loopback runs the receive path of the other side inside itself, so `softirq` holds the generator's half of the TCP work too, and the waking of its threads. The kernel's share is larger here than for a server with a real card, and the runtime's is smaller.
- **Time with interrupts off.** The event is the clock (`cpu-clock`), because a cloud machine may have no hardware counters. It cannot fire while interrupts are off. That time shows at the function that turns them on again.
- **Calls that a runtime makes for nothing.** A second read that finds the socket empty is time in the kernel, but the runtime chose to make it. So a large kernel share does not clear the runtime. The comparison with `null-et` and the calls for one echo show such calls.
- **What spinning costs.** `rt2-base` and `rt2-noahead` spin when idle, so they are full at any rate. The profile takes `rt2-park` and `rt2-park-noahead`.
- **Speed, from the counting build.** It adds work to every call. Its rates are never quoted.
- **The same queue for every server.** `null` and the runtimes without read-ahead take one message a read, so three waiting messages show as a 3, a 2 and a 1. A server that takes them all shows one 3. Compare such a server only with one that reads the same way.
- **The runtime apart from the program, with every `perf`.** That needs a `perf` that names inlined functions. With one that does not, the two are in one function, and all of it counts for whichever of them that function is named after. In the first paid run that was `runtime` for `rt2-park`, with 0 samples in `program`, the echo task's own code included. The split says nothing then. The share outside the kernel stays the same.
- **A median that is only a lower bound.** The first table prints how many of a trial's runs are lower bounds. With 20 runs the median is the mean of the 10th and the 11th. If a lower bound is at or below the higher of these two, the median can be too low as well: read it, and a ratio with it on top, as "at least". The table does not say where the lower bounds stand; the host's `host-<i>.jsonl` does.
- **Causes below the call.** A large `kernel send` does not say which part of the TCP stack is slow.
- **The burst.** Its groups come every 10 ms and the CPU counter moves in steps of 10 ms, so no CPU figure is taken there.

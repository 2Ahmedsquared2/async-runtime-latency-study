# Remote wake: is a cheaper wake between cores worth building in rt2?

Exploratory. No registered stage uses this, and no ranking of runtimes comes from it.

A program with one runtime on each core passes messages between them, and each message ends in a wake that crosses cores. In `rt2` that wake takes four locked instructions, and data that different cores write lies close together. Two changes could make it cheaper: padding, and a waker that no longer counts itself in and out of the runtime it points to. This test decides whether either is worth its code.

**No run has been scored yet.** The rules below were written first. Runs on shared machines have only shown that the program works.

## What is measured

Four runtimes, each on a core of its own, with one task each. A message goes over a link from one task to the next and wakes it. A link has one writer and one reader, 256 slots of 128 bytes, and no locked instruction, so those that a run shows belong to the runtime.

- **Hop:** from just before a message is put in its link to the start of the poll that takes it. A poll takes only messages that were sent before it began.
- **Wake:** the time around the wake call. It holds the three plain stores that hand over the message, and the clock, as well. The control's wake shows what those cost.

| Layout | Who wakes whom | Hops of a message in a paced load |
|---|---|---|
| `ring4` | 0 to 1 to 2 to 3 to 0 | 4 |
| `pairs2` | 0 and 1, and beside them 2 and 3 | 2 |
| `pair1` | 0 and 1, two runtimes only | 2 |
| `pair1-busy` | 0 and 1, while 2 and 3 run and have nothing to do | 2 |
| `fanin` | 1, 2 and 3 wake 0 | 1 |

| Load | Messages |
|---|---|
| `idle` | one goes round |
| `expected` | one every 100 us |
| `burst` | 32 every 3.2 ms |
| `peak` | 32 go round |

In `pairs2` each pair has that load. In `fanin` each of the three senders has it, except that in `idle` one message visits them in turn. Only hops to runtime 0 count in `fanin`, and only their wakes. A thread on a fifth core sends the messages that come from outside. It is one more waker from another core where they enter, and it never has more than 128 messages on the way.

The trials are tokio, smol, glommio, monoio, compio, `rt2` that never parks and `rt2` with `idle=park`. The control, `floor`, is the same task with no runtime, on threads that never sleep. The five others sleep in the kernel when idle, so they stand beside `rt2` with `idle=park`.

A run fails when a message is lost, doubled, out of order or over 1 s on its way. Its record is still written, with the reason in `failed`.

## How to run it

On Linux with io_uring, and six CPUs on different cores: one for each runtime, one for the sending thread, and one left for everything else.

```
cargo build --release --locked --features rt2 --bin remote_wake
mkdir -p /tmp/host-0
ARL_WAKE_CPUS=1,2,3,4,5 ARL_KNOBS='{}' target/release/remote_wake tokio ring4-idle 0.5 3 /tmp/host-0/tokio-ring4-idle-1.json
```

The arguments are the runtime, `<layout>-<load>`, the warm-up and the measured time in seconds, and the file for the record. `ARL_WAKE_CPUS` is the CPU of each runtime, then the one of the sending thread. `pair1` takes three: the first two of the others and the same last one. For `rt2` that parks, `ARL_KNOBS` is `{"idle":"park"}`.

Exit code 0 is a good run, 1 a run that broke a check, 2 a refused command, and 3 a runtime that cannot run here: the kernel refused io_uring, or the waker of a task changed. monoio's does when the program is built in several codegen units, because a waker and its clone then do not compare as the same. The release profile of this repository builds one.

Then, with one folder of records for each host:

```
python3 scripts/remote_wake_table.py --runs 20 --hosts 2 /tmp/host-0 /tmp/host-1
python3 scripts/remote_wake_table.py --runs 20 --hosts 2 --decide padding /tmp/two-builds/host-0 /tmp/two-builds/host-1
```

The first compares all trials on one build. The second compares two builds of `rt2`, for `padding` or `lifetime`. There each host folder holds `base/` and `candidate/`, with the records of one build in each. Both exit with 0 when there is a decision, 1 with NO RESULT and 2 when they refuse the input.

`--runs` and `--hosts` are the numbers that were planned, whatever came back: the runs of each trial, layout and load on one host, and the hosts. Both are required.

The folder of a host, or `base/` and `candidate/` in it, is laid out as `scripts/knob_sweep.sh` leaves it: an `index.csv` with a row for each run that ended well, and beside it the records in `<label>/<trial>/<layout>-<load>/rep<k>.json`. `rt2` that parks is the trial `rt2-idle=park` there. The scorer takes the commit and the seed from the index.

`python3 scripts/remote_wake_locked.py target/release/remote_wake` counts the locked instructions of a wake in the program itself, with gdb.

## Registration

Fixed before the first scored run. The rule on lost data, under "No result", was added after the rest of this registration and before any run was scored. Until then a failed run was only printed, so a build that lost wakes in a few runs could still be kept. No threshold, trial or load changed with it.

- **Size.** Two hosts that run nothing else. 20 rounds on each. A round is every trial in every layout and load once, 8 x 5 x 4 = 160 runs, in a new random order. 0.5 s warm-up and 3 s measured. Two builds of `rt2` take turns on the same host.
- **Figure.** The p50 of a hop, and at `peak` the hops a second. The median over the runs stands for a cell, which is one layout with one load. Ratios are ratios of medians with a 95% bootstrap interval. Hosts are never pooled.
- **Runs that count.** Those whose `failed` is empty and that ended well. The others are printed, and beside each figure stands how many it lost.
- **A repeat is scored alone.** It has a seed and a folder of its own and is never pooled with the first runs.

### Is there anything to gain?

`rt2` that never parks is compared with the control in `ring4`, `pairs2` and `fanin` at every load, which is 12 ratios. Four more compare it with itself: `pairs2` over `pair1-busy`, at every load.

**STOP** when the whole interval is at or below 1.1 in all 16. Then no change to the wake can gain 1.1x, and none is built. Otherwise **GO ON**.

`pairs2` over `pair1-busy` asks what a second pair at work costs the first. It compares only runtimes 0 and 1, in both layouts. Runtimes 2 and 3 are on other cores, and two cores can be slower between them for that reason alone. With them in the figure, a difference between cores would look like a cost of the neighbours.

The same comparison is made again on the padded build before the lifetime change is begun.

### Is a change kept?

The base over the candidate, for `rt2` that never parks.

- **Padding** is decided by `ring4` and `pairs2`, the **lifetime** change by `fanin`, where several cores wake one.
- **KEPT:** one deciding cell is 1.1x faster or more with its whole interval above 1.0, and no cell of `ring4`, `pairs2` and `fanin` is worse.
- **NOT KEPT:** no deciding cell reaches 1.1x.
- **OPEN:** anything else. The rules then do not decide.

**Worse** needs both: the ratio of medians is worse by 5% or more, so a hop costs at least 1.05 times what it did, and the whole interval is on the worse side of 1.0. A cell that is worse by less, with its whole interval on that side, is printed as a **cost**. It blocks nothing.

The 5% are there because of the number of cells. When nothing has changed, about one interval in 40 still lies wholly on the worse side. With 12 cells on two hosts that would often block a change for no reason.

### No result

**NO RESULT** is not an answer.

**No decision is made with lost data.** One lost run is enough, on either host and in either build, in a cell that a ratio of the decision uses. A run is lost when it failed, hung, left no record or one that cannot be read, did not end well, or has fewer than 10,000 hops. The answer names the build, the cell and the number of runs, in the line of the host. When the program itself found the fault in `rt2`, it says so: a lost wake or message is a fault of that build and not noise. More runs than planned, or another number of hosts, are NO RESULT too.

These cells are used:

- for the first question, `rt2` that never parks and the control in `ring4`, `pairs2`, `fanin` and `pair1-busy`,
- for two builds, `rt2` that never parks in `ring4`, `pairs2` and `fanin` of both, and the control in `pairs2` and `pair1-busy` of the base.

Beyond that, NO RESULT is printed when

- a trial is missing in a cell or has fewer than 5 runs that count there,
- a run has fewer than 10,000 hops,
- messages were sent late: the median over the runs of the sender's p99 lateness is above 10 us,
- the runs of a host differ in times or CPUs,
- the control's own `pairs2` over `pair1-busy` is not within 0.95 to 1.05, because then the machine itself ties the cores together,
- there is only one host, or the hosts disagree.

When two builds are compared, only the cells that this needs must be there: `rt2` in the three layouts in both builds, and the control in `pairs2` and `pair1-busy` in the base.

Input is refused, with no table and no decision, when

- two threads of a run shared a core, or that is not known,
- two hosts have the same seed, because then they may be one host under two names,
- one build has runs of more than one commit, or of a commit that is not known,
- one folder has more than one seed, because then a repeat may be mixed with the first runs,
- a folder has no record at all or no index.

## What it cannot show

- **A single lost wake in a paced load.** The next message wakes the task again, and it finds both. So the lost wake shows only as a long hop, unless it was the last message: then nothing comes after it and the run fails. Where messages go round, a lost wake can hide in the same way behind other messages; in `idle` there is only one, and the run fails.
- **The wake alone.** A hop holds the way through the runtime's queue and the start of the poll too.
- **Which runtime is best.** The five others sleep and `rt2` in the decision does not.
- **Tasks that share a runtime.** Each has one task here, and one waker that is stored once and never dropped.
- **Anything from a shared machine.** A run there shows that the test works. The rules are for hosts that run nothing else.

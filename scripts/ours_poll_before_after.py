#!/usr/bin/env python3
"""What a change of src/tpc.rs costs at each poll: two versions of it on one machine, and the older one against itself as the control.

    ours_poll_before_after.py <commit before> <commit after>      Linux, from a clean checkout, on a machine that does nothing else

Builds examples/ours_poll.rs of this checkout with the src/tpc.rs of either commit, everything else the same, with the release profile.
Then 21 blocks; in each block every load runs once with `before`, `control` (the same program as `before`) and `after`, in a random order.
Prints a table: the median over the blocks in ns, and the median of the differences inside a block with its 95% interval (bootstrap).
"slower" or "faster" is said only if the interval leaves out 0 and lies beyond the interval of the control.
"""
import os, random, shutil, statistics, subprocess, sys

LOADS = {"main": 5_000_000, "expected": 5_000_000, "peak": 5_000_000, "idle": 400_000, "burst": 1_000_000}
SIDES, BLOCKS, SEED = ("before", "control", "after"), 21, 20261229
TPC = "src/tpc.rs"


def interval(diffs, rng):
    medians = sorted(statistics.median(rng.choices(diffs, k=len(diffs))) for _ in range(2000))
    return statistics.median(diffs), medians[49], medians[1949]


def verdict(after, control):
    """Each is (median, low, high) of the differences to `before`."""
    if after[1] > max(0, control[2]):
        return "slower"
    if after[2] < min(0, control[1]):
        return "faster"
    return "no difference seen"


def table(runs):
    """runs[load][side] = [(p50, p99) of block 0, of block 1, ...]"""
    rng = random.Random(SEED)
    lines = ["| Load | | before, ns | after, ns | after - before [95%] | control - before [95%] | |", "|---|---|---|---|---|---|---|"]
    for load, sides in runs.items():
        if len({len(sides[s]) for s in SIDES}) != 1:
            raise SystemExit(f"{load}: runs are missing")
        for i, name in enumerate(("p50", "p99")):
            column = {s: [run[i] for run in sides[s]] for s in SIDES}
            after, control = (interval([x - b for x, b in zip(column[s], column["before"])], rng) for s in ("after", "control"))
            show = lambda d: f"{d[0]:+.2f} [{d[1]:+.2f}, {d[2]:+.2f}]"
            lines.append(f"| {load} | {name} | {statistics.median(column['before']):.2f} | {statistics.median(column['after']):.2f} "
                         f"| {show(after)} | {show(control)} | {verdict(after, control)} |")
    return "\n".join(lines)


def build(commit, out):
    source = subprocess.run(["git", "show", f"{commit}:{TPC}"], check=True, capture_output=True).stdout
    with open(TPC, "wb") as f:
        f.write(source)
    subprocess.run(["cargo", "build", "--release", "--locked", "--example", "ours_poll"], check=True)
    shutil.copy("target/release/examples/ours_poll", out)


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    if subprocess.run(["git", "status", "--porcelain", "--", "src"], check=True, capture_output=True).stdout:
        raise SystemExit("src/ has changes: this script writes src/tpc.rs and puts the committed one back")
    programs = {"before": "target/ours_poll-before", "after": "target/ours_poll-after"}
    try:
        for side, commit in zip(("before", "after"), sys.argv[1:]):
            build(commit, programs[side])
    finally:
        subprocess.run(["git", "checkout", "-q", "HEAD", "--", TPC], check=True)
    programs["control"] = programs["before"]
    rng = random.Random(SEED)
    runs = {load: {side: [] for side in SIDES} for load in LOADS}
    for _ in range(BLOCKS):
        for load, polls in LOADS.items():
            for side in rng.sample(SIDES, 3):
                out = subprocess.run([programs[side], load, str(polls)], check=True, capture_output=True, text=True, timeout=120).stdout
                p50, p99 = map(float, out.split())
                runs[load][side].append((p50, p99))
    print(table(runs))


if __name__ == "__main__":
    main()

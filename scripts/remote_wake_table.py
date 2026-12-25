#!/usr/bin/env python3
"""Remote wake: what a hop from a runtime on one core to one on another costs, and whether a change to rt2's wake is worth building or keeping.

Usage: remote_wake_table.py HOST_FOLDER...                                 all trials on one build, and stop 1
       remote_wake_table.py --decide padding|lifetime HOST_FOLDER...       two builds of rt2: each folder holds `base` and `candidate`
Each folder holds the records of one host, at any depth, and nothing else that ends in .json. The rules are in docs/remote-wake.md.

The figure of a run is its hop p50, or at peak its hops a second; the figure of a cell is the median over its runs. Hosts are never pooled. A run counts only when
`failed` is null. Every ratio is a ratio of medians with a 95% bootstrap interval. `rt2` is rt2 that never parks.
Stop 1. STOP: rt2 is within 1.1x of the floor in ring4, pairs2 and fanin at every load, and its pair 0 and 1 in pairs2 within 1.1x of the same pair in pair1-busy, each with
its whole interval. Then no change to the wake can gain 1.1x. Otherwise GO ON.
Two builds. Padding is decided by ring4 and pairs2, a lifetime change by fanin. KEPT: one deciding cell is 1.1x faster or more with its whole interval above 1.0, and no cell of
the three layouts is worse. NOT KEPT: no deciding cell reaches 1.1x. Otherwise OPEN. A cell is worse when a hop costs 1.05x or more of the base and the whole interval of
base over candidate is below 1.0. With such an interval and less than 1.05x it is printed as a cost and blocks nothing.
NO RESULT: a trial is missing or has under 5 runs in a cell, a run has under 10,000 hops (100 above its p99), the sender was over 10 us late (median of its p99), the runs of a
host differ in their arguments, the floor's own pair 0 and 1 in pairs2 is not within 0.95 to 1.05 of pair1-busy, there is one host only, or the hosts disagree.
Exit code: 0 with a decision, 1 without a result, 2 for input that is refused. A run with two of its threads on one core, or where that is not known, is refused."""
import collections, json, os, random, statistics, sys

from round2_verdict import LATE_NS, MIN_RUNS, NBOOT, SEED

RUNTIMES = ("floor", "tokio", "smol", "glommio", "monoio", "compio", "rt2")
TRIALS = (*RUNTIMES, "rt2 idle=park")
LAYOUTS, LOADS = ("ring4", "pairs2", "pair1", "pair1-busy", "fanin"), ("idle", "expected", "burst", "peak")
CELLS = [(a, b) for a in LAYOUTS for b in LOADS]
WIDE = ("ring4", "pairs2", "fanin")      # four runtimes with something to do
DECIDES = {"padding": ("ring4", "pairs2"), "lifetime": ("fanin",)}
LIMIT, WORSE, COUPLED, LEAST = 1.1, 1.05, (0.95, 1.05), 10_000
FIGURES = ("p50", "p99", "hops_per_s", "count", "wake_mean_ns", "wake_p50_ns", "wake_p99_ns", "warmup_s", "measure_s")
median = statistics.median


def refuse(why):
    print(why, file=sys.stderr)
    sys.exit(2)


def record(text):
    """A record with its trial and the figures of the pair of runtimes 0 and 1. Raises when it is none."""
    r = json.loads(text)
    r["trial"] = " ".join([r["runtime"]] + [f"{k}={v}" for k, v in sorted(r["knobs"].items()) if (k, v) != ("idle", "never_park")])
    if r["trial"] not in TRIALS or (r["layout"], r["load"]) not in CELLS or len(r["nodes"]) < 2:
        raise ValueError
    if not all(isinstance(r[k], (int, float)) for k in FIGURES):
        raise ValueError
    r["failed"], r["shared_core"], r["cpus"], r["send_late_p99_ns"]
    pair = r["nodes"][:2]
    r["pair"] = {"p50": sum(n["hop_p50_ns"] for n in pair) / 2, "hops_per_s": sum(n["hops"] for n in pair) / r["measure_s"]}
    return r


def read(folder, seen):
    """{(trial, layout, load): [record]} of one folder. seen: {text: path} of all records so far."""
    cells = collections.defaultdict(list)
    for path in sorted(os.path.join(d, f) for d, _, files in os.walk(folder) for f in files if f.endswith(".json")):
        with open(path) as f:
            text = f.read()
        try:
            r = record(text)
        except (ValueError, KeyError, TypeError, AttributeError, ZeroDivisionError):
            refuse(f"error: {path} is not a record of remote_wake")
        if r["shared_core"] is not False or not r["cpus"]:
            refuse(f"error: {path}: shared_core is {json.dumps(r['shared_core'])}: each runtime and the sender need a core of their own")
        if text in seen:
            refuse(f"error: {seen[text]} and {path} are the same record")
        seen[text] = path
        cells[r["trial"], r["layout"], r["load"]].append(r)
    return cells or refuse(f"error: no record in {folder}")


def good(runs):
    return [r for r in runs if r["failed"] is None]


def arguments(builds):
    """What must be the same in all runs of a host. pair1 has the first two CPUs of the others, and the same sender."""
    runs = [r for cells in builds for by in cells.values() for r in by]
    return {(r["warmup_s"], r["measure_s"], *r["cpus"][:2], r["cpus"][-1]) for r in runs}, {tuple(r["cpus"]) for r in runs if r["layout"] != "pair1"}


def why_not(cells, needed, of=""):
    """Why the cells that are needed give no result: a list."""
    why, missing = [], collections.defaultdict(list)
    for cell in needed:
        t, at, runs = cell[0] + of, "-".join(cell[1:]), cells.get(cell, [])
        ok = good(runs)
        if not runs:
            missing[t].append(at)
        elif len(ok) < MIN_RUNS:
            why.append(f"{t} has {len(ok)} runs in {at}" + (f" that count, {len(runs) - len(ok)} failed" if len(ok) < len(runs) else ""))
        elif min(r["count"] for r in ok) < LEAST:
            why.append(f"{t} has a run with {min(r['count'] for r in ok)} hops in {at}, under {LEAST}")
        elif cell[2] in ("expected", "burst"):
            late = [r["send_late_p99_ns"] for r in ok]
            if None in late:
                why.append(f"no lateness in {at} of {t}")
            elif median(late) > LATE_NS:
                why.append(f"messages were sent late in {at} of {t}, by {median(late) / 1e3:.1f} us")
    return [f"{t} is missing in {', '.join(at)}" for t, at in missing.items()] + why


def costs(runs, load, pair=False):
    """What each run that counts says a hop costs. At peak the time for a hop of all together, so that a ratio reads the same at each load."""
    figures = [r["pair"] if pair else r for r in good(runs)]
    return [1e9 / f["hops_per_s"] if f["hops_per_s"] else float("inf") for f in figures] if load == "peak" else [f["p50"] for f in figures]


def over(a, b):
    return median(a) / median(b) if median(b) else float("inf")


def ratio(a, b, name):
    """The median of a over that of b, and its interval."""
    rng = random.Random(f"{SEED}|{name}")
    many = sorted(over(rng.choices(a, k=len(a)), rng.choices(b, k=len(b))) for _ in range(NBOOT))
    return over(a, b), many[int(.025 * NBOOT)], many[int(.975 * NBOOT) - 1]


def text(x, low, high, than=""):
    return f"{x:.2f}x{than} ({low:.2f} to {high:.2f})"


def beside(cells, trial, a, b, load):
    """The runs of the pair 0 and 1 in layout a, and the same two runtimes in b."""
    return costs(cells.get((trial, a, load), []), load, True), costs(cells.get((trial, b, load), []), load, True)


def coupled(cells):
    """Where the machine itself makes a pair slower or faster when the other pair has work."""
    why = []
    for load in LOADS:
        a, b = beside(cells, "floor", "pairs2", "pair1-busy", load)
        if a and b and not COUPLED[0] <= over(a, b) <= COUPLED[1]:
            why.append(f"the floor's own pairs2-{load} is {over(a, b):.2f}x of pair1-busy, not within {COUPLED[0]} to {COUPLED[1]}")
    return why


def no_result(why):
    return "NO RESULT: " + "; ".join(why[:10]) + (f"; and {len(why) - 10} more" if len(why) > 10 else "")


def same_arguments(builds):
    return [] if all(len(x) <= 1 for x in arguments(builds)) else ["the runs of this host have different arguments"]


def stop_1(host, cells):
    why = same_arguments([cells]) + why_not(cells, [(t, *c) for t in TRIALS for c in CELLS]) + coupled(cells)
    if why:
        return no_result(why)
    found = []
    for layout in WIDE:
        for load in LOADS:
            a, b = (costs(cells[t, layout, load], load) for t in ("rt2", "floor"))
            found.append((f"{layout}-{load}", " of the floor", ratio(a, b, f"{host}|{layout}|{load}")))
    for load in LOADS:
        found.append((f"pairs2-{load}", " of pair1-busy", ratio(*beside(cells, "rt2", "pairs2", "pair1-busy", load), f"{host}|pair|{load}")))
    above = [f"{at} {text(*x, than)}" for at, than, x in found if x[2] > LIMIT]
    return "GO ON: " + "; ".join(above) if above else f"STOP: the whole interval is at or below {LIMIT} in all {len(found)} ratios"


def two_builds(host, base, candidate, what):
    floor = [("floor", layout, load) for layout in ("pairs2", "pair1-busy") for load in LOADS]
    rt2 = [("rt2", layout, load) for layout in WIDE for load in LOADS]
    why = same_arguments([base, candidate]) + why_not(base, floor + rt2, " of base") + why_not(candidate, rt2, " of candidate") + coupled(base)
    if why:
        return no_result(why)
    gains = {(layout, load): ratio(costs(base[t, layout, load], load), costs(candidate[t, layout, load], load), f"{host}|{layout}|{load}") for t, layout, load in rt2}
    show = lambda cells: ", ".join(f"{'-'.join(c)} {text(*gains[c])}" for c in cells)
    deciding = [c for c in gains if c[0] in DECIDES[what]]
    reach = [c for c in deciding if gains[c][0] >= LIMIT]
    sure, slower = [c for c in reach if gains[c][1] > 1], [c for c in gains if gains[c][2] < 1]
    worse = [c for c in slower if gains[c][0] * WORSE <= 1]
    cost = [c for c in slower if c not in worse]
    say = f"base over candidate: {show(deciding)}" + (f"; worse: {show(worse)}" if worse else "") + (f"; cost: {show(cost)}" if cost else "")
    return ("NOT KEPT: " if not reach else "KEPT: " if sure and not worse else "OPEN: ") + say


def tables(host, cells):
    """All trials, side by side. Nothing here decides."""
    cell = lambda t, layout, load, keys: " / ".join(f"{median(r[k] for r in good(runs)):.0f}" for k in keys) if good(runs := cells.get((t, layout, load), [])) else "-"
    trials = [t for t in TRIALS if any(c[0] == t for c in cells)]
    for layout in LAYOUTS:
        print(f"## {host}, {layout}: hop p50 / p99, ns\n\n| trial | runs that count, of all | {' | '.join(LOADS)} | million hops a second at peak |\n" + "|---" * 7 + "|")
        for t in trials:
            runs = [cells.get((t, layout, load), []) for load in LOADS]
            count = f"{', '.join(str(len(good(x))) for x in runs)} of {', '.join(str(len(x)) for x in runs)}"
            peak = f"{median(r['hops_per_s'] for r in good(runs[-1])) / 1e6:.3f}" if good(runs[-1]) else "-"
            print(f"| {t} | {count} | {' | '.join(cell(t, layout, load, ('p50', 'p99')) for load in LOADS)} | {peak} |")
        print(f"\n## {host}, {layout}: the wake call, mean / p50 / p99, ns\n\n| trial | {' | '.join(LOADS)} |\n" + "|---" * 5 + "|")
        for t in trials:
            print(f"| {t} | {' | '.join(cell(t, layout, load, ('wake_mean_ns', 'wake_p50_ns', 'wake_p99_ns')) for load in LOADS)} |")
        print()
    print(f"## {host}: the pair 0 and 1, by what the other two cores do ({', '.join(LOADS)})\n\n| trial | pairs2 over pair1-busy | pair1-busy over pair1 |\n|---|---|---|")
    for t in trials:
        both = [", ".join(f"{over(a, b):.2f}" if a and b else "-" for load in LOADS for a, b in [beside(cells, t, *x, load)]) for x in (("pairs2", "pair1-busy"), ("pair1-busy", "pair1"))]
        print(f"| {t} | {' | '.join(both)} |")
    print()


def failures(cells, of=""):
    for (t, layout, load), runs in sorted(cells.items()):
        for why, n in sorted(collections.Counter(r["failed"] for r in runs if r["failed"] is not None).items()):
            print(f"FAILED {t}{of} {layout}-{load}, {n} of {len(runs)} runs: {why}")


def main(args):
    what = None
    if args[:1] == ["--decide"]:
        what, args = (args[1] if len(args) > 1 else ""), args[2:]
    if not args or (what is not None and what not in DECIDES) or any(a.startswith("--") for a in args):
        refuse(__doc__)
    hosts = [os.path.basename(os.path.abspath(f)) for f in args]
    if twice := [h for h in hosts if hosts.count(h) > 1]:
        refuse(f"error: {twice[0]} is given twice")
    seen = {}
    # All of it is read before anything is printed, so that refused input leaves no table behind.
    data = [[read(os.path.join(f, build), seen) for build in (("base", "candidate") if what else ("",))] for f in args]
    print("# Remote wake\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    said = {}
    for host, builds in zip(hosts, data):
        for cells, build in zip(builds, ("base", "candidate") if what else ("",)):
            tables(f"{host} {build}".strip(), cells)
            failures(cells, f" of {build}" if build else "")
        said[host] = two_builds(host, *builds, what) if what else stop_1(host, builds[0])
    print()
    for host, answer in said.items():
        print(f"DECISION {host}: {answer}")
    answers = {a.split(":")[0] for a in said.values()}
    if "NO RESULT" in answers:
        everywhere = "NO RESULT: a host has none"
    elif len(said) < 2:
        everywhere = "NO RESULT: one host is not enough"
    elif len(answers) > 1:
        everywhere = "NO RESULT: the hosts disagree"
    else:
        everywhere = f"{answers.pop()}: the same on every host"
    print(f"DECISION ALL: {everywhere}")
    sys.exit(everywhere.startswith("NO RESULT"))


if __name__ == "__main__":
    main(sys.argv[1:])

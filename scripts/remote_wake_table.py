#!/usr/bin/env python3
"""Remote wake: what a hop from a runtime on one core to one on another costs, and whether a change to rt2's wake is worth building or keeping.

Usage: remote_wake_table.py --runs N --hosts M HOST_FOLDER...                                 all trials on one build, and stop 1
       remote_wake_table.py --runs N --hosts M --decide padding|lifetime HOST_FOLDER...       two builds of rt2: each folder holds `base` and `candidate`
N and M are what was planned, not what came back: N runs of each trial, layout and load on each of M hosts. Each folder holds the records of one host and the index.csv of
knob_sweep.sh, and nothing else that ends in .json. The rules are in docs/remote-wake.md.

The figure of a run is its hop p50, or at peak its hops a second; the figure of a cell is the median over its runs. Hosts are never pooled. A run counts only when
`failed` is null and the index has it, which means that the program ended well. Every ratio is a ratio of medians with a 95% bootstrap interval. `rt2` is rt2 that never parks.
Stop 1. STOP: rt2 is within 1.1x of the floor in ring4, pairs2 and fanin at every load, and its pair 0 and 1 in pairs2 within 1.1x of the same pair in pair1-busy, each with
its whole interval. Then no change to the wake can gain 1.1x. Otherwise GO ON.
Two builds. Padding is decided by ring4 and pairs2, a lifetime change by fanin. KEPT: one deciding cell, the same on all hosts, is 1.1x faster or more with its whole interval
above 1.0, no cell of the three layouts is worse, and no run of rt2 of the candidate, parked or not, is lost in any of the 20 cells. NOT KEPT: the whole interval of every
deciding cell is under 1.1x. Otherwise OPEN. A cell is worse when a hop costs 1.05x or more of the base and the whole interval of base over candidate is below 1.0.
With such an interval and less than 1.05x it is printed as a cost and blocks nothing. The p99 of two builds and the cost of the clock are notes and decide nothing.
NO RESULT, for lost data: in a cell that a ratio of the decision uses, any planned run failed, left no record or one that cannot be read, did not end well, or has under 10,000
hops, or there are more runs than planned; or there is another number of hosts. For stop 1 those cells are rt2 and the floor in ring4, pairs2, fanin and pair1-busy. For two
builds they are rt2 in ring4, pairs2 and fanin of both, and the floor in pairs2 and pair1-busy of the base. Lost runs of other cells stand beside their figure, and those of
rt2 of the candidate prevent KEPT. Every trial is taken as planned in all 20 cells, in each build, so that what is in no file at all is shown as lost too. A trial without any
record that a comparison of two builds does not use stands with the others of its kind in one NOTE line.
NO RESULT, for the rest: a trial is missing or has under 5 runs in a cell, a run has under 10,000 hops (100 above its p99), the sender was over 10 us late (median of its p99),
the runs of a host differ in their arguments or those of two hosts in their times, the floor's own pair 0 and 1 in pairs2 is not within 0.95 to 1.05 of pair1-busy, there is one
host only, or the hosts disagree.
Exit code: 0 with a decision, 1 without a result, 2 for input that is refused. Refused: a run with two of its threads on one core, or where that is not known; two hosts with one
seed; one commit or one binary in both builds; more than one commit in a build; more than one index, label, seed or binary in a folder; a run number above N; a run that is not
one of these trials and cells, or lies in the folder of another; and a run that the status file of knob_sweep.sh calls failed and the index calls good. A repeat has its own seed:
it is scored alone, never with the first runs."""
import argparse, collections, csv, json, math, os, random, re, statistics, sys

from round2_verdict import LATE_NS, MIN_RUNS, NBOOT, SEED

RUNTIMES = ("floor", "tokio", "smol", "glommio", "monoio", "compio", "rt2")
TRIALS = (*RUNTIMES, "rt2 idle=park")
LAYOUTS, LOADS = ("ring4", "pairs2", "pair1", "pair1-busy", "fanin"), ("idle", "expected", "burst", "peak")
CELLS = [(a, b) for a in LAYOUTS for b in LOADS]
FOLDERS = {(t.replace(" ", "-"), f"{a}-{b}"): (t, a, b) for t in TRIALS for a, b in CELLS}      # where knob_sweep.sh puts the runs of a cell
WIDE = ("ring4", "pairs2", "fanin")      # four runtimes with something to do
DECIDES = {"padding": ("ring4", "pairs2"), "lifetime": ("fanin",)}
LIMIT, WORSE, COUPLED, LEAST = 1.1, 1.05, (0.95, 1.05), 10_000
FIGURES = ("p50", "p99", "hops_per_s", "count", "wake_mean_ns", "wake_p50_ns", "wake_p99_ns", "clock_read_ns")
NO_RECORD = (OSError, ValueError, KeyError, TypeError, AttributeError, ArithmeticError, RecursionError)
UNREAD, NOT_ENDED = "its record cannot be read", "it is not in index.csv, so the program did not end well"
SHORT = f"under {LEAST} hops"
REP = "[1-9][0-9]{0,8}"      # Python makes no number of over 4300 digits
# The trials that a comparison of two builds uses. Without one, all are used.
USED = {"": TRIALS, "base": ("floor", "rt2"), "candidate": ("rt2", "rt2 idle=park")}
median = statistics.median


def refuse(why, usage=""):
    """`why` may hold text of the files, so it stays on one line and prints no control character."""
    print("".join(c if c.isprintable() else repr(c)[1:-1] for c in why) + usage, file=sys.stderr)
    sys.exit(2)


def whole(x):
    return type(x) is int and x >= 0


def figure(x):
    """A number that a measurement can give. JSON of Python may also hold NaN, and True is a number there."""
    return type(x) in (int, float) and math.isfinite(x) and x > 0


# What every record must hold, and what one of a run that did not fail must hold besides.
ALWAYS = {"failed": lambda x: x is None or type(x) is str and x != "", "shared_core": lambda x: x is None or type(x) is bool,
          "cpus": lambda x: x is None or type(x) is list and all(map(whole, x)), "warmup_s": lambda x: x == 0 and type(x) in (int, float) or figure(x), "measure_s": figure}
MEASURED = dict.fromkeys(FIGURES, figure) | {"count": lambda x: whole(x) and figure(x), "send_late_p99_ns": lambda x: x is None or x == 0 and type(x) is int or figure(x)}


def record(text):
    """A record with its trial and the figures of the pair of runtimes 0 and 1. Raises one of NO_RECORD when it is none.
    A run that failed may have no figures, because nothing is made of them. Its `why` is what the program said, in quotes and on one line."""
    r = json.loads(text)
    r["trial"] = " ".join([r["runtime"]] + [f"{k}={v}" for k, v in sorted(r["knobs"].items()) if (k, v) != ("idle", "never_park")])
    if r["trial"] not in TRIALS or (r["layout"], r["load"]) not in CELLS or not all(ok(r[k]) for k, ok in ALWAYS.items()):
        raise ValueError
    r["why"] = r["failed"] and json.dumps(r["failed"])
    if r["failed"] is None:
        first, second = r["nodes"][:2]
        # In fanin only runtime 0 takes hops that count.
        if not all(ok(r[k]) for k, ok in MEASURED.items()) or not all(figure(n[k]) for n in (first, second) for k in ("hops", "hop_p50_ns") if r["layout"] != "fanin"):
            raise ValueError
        r["pair"] = {"p50": (first["hop_p50_ns"] + second["hop_p50_ns"]) / 2, "hops_per_s": (first["hops"] + second["hops"]) / r["measure_s"]}
    return r


def failed_runs(at):
    """(trial, workload, number, file) of each run that a status file of knob_sweep.sh in this folder calls failed."""
    names = [n for n in sorted(os.listdir(at)) if re.fullmatch(r"status(-.+)?\.txt", n)] or refuse(f"error: no status file of knob_sweep.sh in {at}")
    runs = []
    for path in [os.path.join(at, n) for n in names]:
        try:
            with open(path) as f:
                lines = [line for line in f.read().splitlines() if line.startswith("FAILED")]
        except (OSError, ValueError):
            lines = ["FAILED"]
        for line in lines:
            m = re.fullmatch(r"FAILED ([^/]+)/([^/]+)/rep([0-9]+)( \(.*\))?", line) or refuse(f"error: {path} is not a status file of knob_sweep.sh")
            runs.append((m[1], m[2], m[3], path))
    return runs


def index(folder, planned):
    """The runs that ended well, by the path of their record, with the commits, the binary and the seed of all of them. From the index.csv that knob_sweep.sh wrote here."""
    paths = sorted(os.path.join(d, "index.csv") for d, _, files in os.walk(folder) if "index.csv" in files) or refuse(f"error: no index.csv in {folder}")
    alone = "A repeat is scored alone, in a folder of its own"
    if len(paths) > 1:
        refuse(f"error: {folder} has more than one index.csv: {', '.join(paths)}. {alone}")
    path, at = paths[0], os.path.dirname(paths[0])
    try:
        with open(path, newline="") as f:
            table = [[r[k] for k in ("label", "trial", "workload", "rep", "commit", "bin_sha256", "seed")] for r in csv.DictReader(f)]
    except (OSError, ValueError, KeyError, csv.Error):
        table = [[None]]
    if any(None in row for row in table):
        refuse(f"error: {path} is not an index of knob_sweep.sh")
    if len(labels := sorted({row[0] for row in table})) > 1:
        refuse(f"error: {folder} has more than one label: {', '.join(labels)}. {alone}")
    failed = failed_runs(at)
    for trial, workload, rep, where in failed + [(*row[1:4], path) for row in table]:
        if (trial, workload) not in FOLDERS or not re.fullmatch(REP, rep):
            refuse(f"error: {where}: {trial}/{workload}/rep{rep} is not a run of remote_wake")
        if int(rep) > planned:
            refuse(f"error: {where}: rep{rep} is a run above the {planned} planned")
    good = {tuple(row[1:4]) for row in table}
    for *run, where in failed:      # the loss would be hidden by the run that was made later
        if tuple(run) in good:
            refuse(f"error: {where}: {run[0]}/{run[1]}/rep{run[2]} failed and is in index.csv too. {alone}")
    rows, commits, binaries, seeds = set(), set(), set(), set()
    for label, trial, workload, rep, commit, binary, seed in table:
        run = os.path.join(at, label, trial, workload, f"rep{rep}.json")
        if run in rows:
            refuse(f"error: {path}: {run} is there twice")
        if not re.fullmatch("[0-9a-f]{40}", commit):
            refuse(f"error: {path}: {commit!r} is not a commit")
        if not re.fullmatch("[0-9a-f]{64}", binary):
            refuse(f"error: {path}: {binary!r} is not a sha256")
        if not re.fullmatch("[0-9]+", seed):
            refuse(f"error: {path}: {seed!r} is not a seed")
        rows.add(run), commits.add(commit), binaries.add(binary), seeds.add(seed)
    if len(seeds) > 1:
        refuse(f"error: {folder} has more than one seed: {', '.join(sorted(seeds))}. {alone}")
    if len(binaries) > 1:
        refuse(f"error: {folder} has runs of more than one binary: {', '.join(sorted(binaries))}")
    return rows, commits, binaries, seeds


def read(folder, seen, planned):
    """{(trial, layout, load): [record]} of one folder, its commits, its binary and its seed. seen: {record: path} of all records so far that did not fail.
    Every trial has all its cells here, also those of which nothing came back."""
    cells = {cell: [] for cell in FOLDERS.values()}
    paths = sorted(os.path.join(d, f) for d, _, files in os.walk(folder) for f in files if f.endswith(".json"))
    for path in paths:
        if not (m := re.fullmatch(rf"rep({REP})\.json", os.path.basename(path))):
            refuse(f"error: {path} is not a record of remote_wake")
        if int(m[1]) > planned:
            refuse(f"error: {path} is a run above the {planned} planned")
    ended, *made = index(folder, planned) if paths else refuse(f"error: no record in {folder}")
    for path in paths:
        cell = FOLDERS.get(tuple(os.path.abspath(path).split(os.sep)[-3:-1])) or refuse(f"error: {path} is not a record of remote_wake")
        try:
            with open(path) as f:
                text = f.read()
            r = record(text)
            same = json.dumps(r, sort_keys=True)      # whatever the order and the white space of the file
        except NO_RECORD:
            cells[cell].append({"why": UNREAD})
            continue
        if (r["trial"], r["layout"], r["load"]) != cell:
            refuse(f"error: {path} holds a run of {r['trial']} in {r['layout']}-{r['load']}")
        if r["shared_core"] is not False or not r["cpus"]:
            refuse(f"error: {path}: shared_core is {json.dumps(r['shared_core'])}: each runtime and the sender need a core of their own")
        if r["failed"] is None:
            if same in seen:
                refuse(f"error: {seen[same]} and {path} are the same record")
            seen[same] = path
            if path not in ended:
                r["why"] = NOT_ENDED
        cells[cell].append(r)
    return cells, *made


def good(runs):
    return [r for r in runs if r["why"] is None]


def faults(runs):
    """How many of the runs the program itself found a fault in."""
    return sum(r.get("failed") is not None for r in runs)


def short(runs):
    return [r["count"] for r in good(runs) if r["count"] < LEAST]


def fate(runs, planned):
    """{why: number} of the runs that are lost: they failed, are too short or are not there."""
    gone = collections.Counter(r["why"] for r in runs if r["why"] is not None)
    return gone + collections.Counter({SHORT: len(short(runs)), None: planned - len(runs)})      # the sum leaves out what is not above zero


def arguments(builds):
    """What must be the same in all runs of a host. pair1 has the first two CPUs of the others, and the same sender."""
    runs = [r for cells in builds for by in cells.values() for r in by if "cpus" in r]
    return {(r["warmup_s"], r["measure_s"], *r["cpus"][:2], r["cpus"][-1]) for r in runs}, {tuple(r["cpus"]) for r in runs if r["layout"] != "pair1"}


def lost(name, at, runs, planned):
    """What is wrong with a cell that a ratio of the decision uses: every planned run has to count, and no other."""
    ok, gone, why = good(runs), fate(runs, planned), []
    absent, few = gone.pop(None, 0), short(runs)
    gone.pop(SHORT, None)      # said below
    if gone or absent:
        say = [f"{sum(gone.values())} failed ({' | '.join(sorted(gone))})"] * bool(gone) + [f"{absent} left no record"] * bool(absent)
        why.append(f"{name} has {len(ok)} runs in {at} that count, {', '.join(say)}, of {planned} planned"
                   + ": a lost wake or message is a fault of this build, not noise" * bool(name.startswith("rt2") and faults(runs)))
    if len(runs) > planned:
        why.append(f"{name} has {len(runs)} runs in {at}, more than the {planned} planned")
    if few:
        why.append(f"{name} has a run with {min(few)} hops in {at}, under {LEAST}: {len(few)} of {len(runs)} runs are short")
    return why


def why_not(cells, needed, used, planned, of=""):
    """Why the cells that are needed give no result. used: those of them that a ratio of the decision is made of. Two lists: what is lost, and the rest."""
    gone, why, missing = [], [], collections.defaultdict(list)
    for cell in needed:
        t, at, runs = cell[0] + of, "-".join(cell[1:]), cells.get(cell, [])
        ok = good(runs)
        if not runs:
            missing[t].append(at)
        elif cell in used and (some := lost(t, at, runs, planned)):
            gone += some
        elif len(ok) < MIN_RUNS:
            why.append(f"{t} has {len(ok)} runs in {at}" + (f" that count, {len(runs) - len(ok)} failed" if len(ok) < len(runs) else "") + f", under {MIN_RUNS}")
        elif min(r["count"] for r in ok) < LEAST:
            why.append(f"{t} has a run with {min(r['count'] for r in ok)} hops in {at}, under {LEAST}")
        elif cell[2] in ("expected", "burst"):
            late = [r["send_late_p99_ns"] for r in ok]
            if None in late:
                why.append(f"no lateness in {at} of {t}")
            elif median(late) > LATE_NS:
                why.append(f"messages were sent late in {at} of {t}, by {median(late) / 1e3:.1f} us")
    return [f"{t} is missing in {', '.join(at)}: none of the {planned} runs planned" for t, at in missing.items()] + gone, why


def costs(runs, load, pair=False):
    """What each run that counts says a hop costs. At peak the time for a hop of all together, so that a ratio reads the same at each load."""
    figures = [r["pair"] if pair else r for r in good(runs)]
    return [1e9 / f["hops_per_s"] if load == "peak" else f["p50"] for f in figures]


def over(a, b):
    return median(a) / median(b)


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


def no_result(gone, why):
    """All that is lost is named, and ten of the other reasons."""
    return "NO RESULT: " + "; ".join(gone + why[:10]) + (f"; and {len(why) - 10} more" if len(why) > 10 else "")


def same_arguments(builds):
    return [] if all(len(x) <= 1 for x in arguments(builds)) else ["the runs of this host have different arguments"]


def stop_1(host, cells, planned):
    used = {(t, layout, load) for t in ("floor", "rt2") for layout in (*WIDE, "pair1-busy") for load in LOADS}
    gone, why = why_not(cells, [(t, *c) for t in TRIALS for c in CELLS], used, planned)
    why = same_arguments([cells]) + why + coupled(cells)
    if gone or why:
        return no_result(gone, why)
    found = []
    for layout in WIDE:
        for load in LOADS:
            a, b = (costs(cells[t, layout, load], load) for t in ("rt2", "floor"))
            found.append((f"{layout}-{load}", " of the floor", ratio(a, b, f"{host}|{layout}|{load}")))
    for load in LOADS:
        found.append((f"pairs2-{load}", " of pair1-busy", ratio(*beside(cells, "rt2", "pairs2", "pair1-busy", load), f"{host}|pair|{load}")))
    above = [f"{at} {text(*x, than)}" for at, than, x in found if x[2] > LIMIT]
    return "GO ON: " + "; ".join(above) if above else f"STOP: the whole interval is at or below {LIMIT} in all {len(found)} ratios"


def two_builds(host, base, candidate, what, planned):
    """The answer of one host, and the cells that are sure to be faster in it."""
    floor = [("floor", layout, load) for layout in ("pairs2", "pair1-busy") for load in LOADS]
    rt2 = [("rt2", layout, load) for layout in WIDE for load in LOADS]
    gone, why = why_not(candidate, rt2, rt2, planned, " of candidate")
    gone_base, why_base = why_not(base, floor + rt2, floor + rt2, planned, " of base")
    gone, why = gone + gone_base, same_arguments([base, candidate]) + why + why_base + coupled(base)
    if gone or why:
        return no_result(gone, why), set()
    gains = {(layout, load): ratio(costs(base[t, layout, load], load), costs(candidate[t, layout, load], load), f"{host}|{layout}|{load}") for t, layout, load in rt2}
    show = lambda cells: ", ".join(f"{'-'.join(c)} {text(*gains[c])}" for c in cells)
    deciding = [c for c in gains if c[0] in DECIDES[what]]
    may_reach = any(max(gains[c]) >= LIMIT for c in deciding)
    sure, slower = {c for c in deciding if gains[c][0] >= LIMIT and gains[c][1] > 1}, [c for c in gains if gains[c][2] < 1]
    worse = [c for c in slower if gains[c][0] * WORSE <= 1]
    cost = [c for c in slower if c not in worse]
    own = [(f"{t} {a}-{b}", runs) for (t, a, b), runs in sorted(candidate.items()) if t.startswith("rt2")]
    fault = [f"{at}, {n} run{'s' * (n > 1)}" for at, runs in own if (n := faults(runs))]
    # A crash or a hang leaves no record. Nobody knows what ended such a run, and so nobody knows that it was not the change.
    unknown = lambda runs: sum(fate(runs, planned).values()) - faults(runs)
    gone = [f"{at}, {n} of {max(planned, len(runs))} runs" for at, runs in own if (n := unknown(runs))]
    say = f"base over candidate: {show(deciding)}" + (f"; worse: {show(worse)}" if worse else "") + (f"; cost: {show(cost)}" if cost else "")
    say += (f"; fault of candidate: {', '.join(fault)}" if fault else "") + (f"; lost in candidate: {', '.join(gone)}" if gone else "")
    return ("NOT KEPT: " if not may_reach else "KEPT: " if sure and not worse and not fault and not gone else "OPEN: ") + say, sure


def notes(host, names, builds):
    """What a reader should know beside the answer. Nothing here decides."""
    for name, cells in zip(names, builds):
        if clock := [r["clock_read_ns"] for runs in cells.values() for r in good(runs)]:
            print(f"NOTE {f'{host} {name}'.strip()}: one read of the clock costs {median(clock):.1f} ns")
    if len(builds) == 2:
        p99 = {(a, b): [[r["p99"] for r in good(cells.get(("rt2", a, b), []))] for cells in builds] for a in WIDE for b in LOADS}
        print(f"NOTE {host}: hop p99, base over candidate, decides nothing: {', '.join(f'{a}-{b} ' + (f'{over(*x):.2f}x' if all(x) else '-') for (a, b), x in p99.items())}")


def tables(host, cells, planned):
    """All trials, side by side, each figure with the runs that it does not have. Nothing here decides."""
    def beyond(t, load, *layouts):
        n = sum(sum(fate(cells[t, layout, load], planned).values()) for layout in layouts)
        return f" ({n} lost)" if n else ""
    def cell(t, layout, load, keys, form=lambda x: f"{x:.0f}"):
        runs = good(cells.get((t, layout, load), []))
        return (" / ".join(form(median(r[k] for r in runs)) for k in keys) if runs else "-") + beyond(t, load, layout)
    for layout in LAYOUTS:
        print(f"## {host}, {layout}: hop p50 / p99, ns\n\n| trial | runs that count, of those planned | {' | '.join(LOADS)} | million hops a second at peak |\n" + "|---" * 7 + "|")
        for t in TRIALS:
            runs = [cells.get((t, layout, load), []) for load in LOADS]
            count = f"{', '.join(str(len(good(x))) for x in runs)} of {', '.join([str(planned)] * len(LOADS))}"
            peak = cell(t, layout, "peak", ["hops_per_s"], lambda x: f"{x / 1e6:.3f}")
            print(f"| {t} | {count} | {' | '.join(cell(t, layout, load, ('p50', 'p99')) for load in LOADS)} | {peak} |")
        print(f"\n## {host}, {layout}: the wake call, mean / p50 / p99, ns\n\n| trial | {' | '.join(LOADS)} |\n" + "|---" * 5 + "|")
        for t in TRIALS:
            print(f"| {t} | {' | '.join(cell(t, layout, load, ('wake_mean_ns', 'wake_p50_ns', 'wake_p99_ns')) for load in LOADS)} |")
        print()
    print(f"## {host}: the pair 0 and 1, by what the other two cores do ({', '.join(LOADS)})\n\n| trial | pairs2 over pair1-busy | pair1-busy over pair1 |\n|---|---|---|")
    for t in TRIALS:
        both = [", ".join((f"{over(a, b):.2f}" if a and b else "-") + beyond(t, load, *x) for load in LOADS for a, b in [beside(cells, t, *x, load)])
                for x in (("pairs2", "pair1-busy"), ("pair1-busy", "pair1"))]
        print(f"| {t} | {' | '.join(both)} |")
    print()


def failures(cells, planned, build):
    of = f" of {build}" * bool(build)
    empty = [t for t in TRIALS if not any(cells[t, *c] for c in CELLS)]
    if unused := [t for t in empty if t not in USED[build]]:
        print(f"NOTE {build}: not run, or all lost, and not used here: {', '.join(unused)}")
    for t in [t for t in empty if t in USED[build]]:
        print(f"FAILED {t}{of} in every layout and load, {planned} of {planned} runs of each: no record")
    for (t, layout, load), runs in sorted((cell, runs) for cell, runs in cells.items() if cell[0] not in empty):
        for why, n in sorted(fate(runs, planned).items(), key=lambda x: x[0] or ""):
            print(f"FAILED {t}{of} {layout}-{load}, {n} of {max(planned, len(runs))} runs: {why or 'no record'}")


def number(text):
    if (n := int(text)) < 1:
        raise ValueError
    return n


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0], allow_abbrev=False)
    p.error = lambda why: refuse(f"error: {why}", f"\n\n{__doc__}")
    p.add_argument("--runs", type=number, required=True, help="the runs planned for each trial, layout and load on one host")
    p.add_argument("--hosts", type=number, required=True, help="the hosts planned")
    p.add_argument("--decide", choices=DECIDES, help="compare two builds of rt2: each folder holds `base` and `candidate`")
    p.add_argument("folders", nargs="+", metavar="HOST_FOLDER", help="the records of one host and their index.csv")
    plan = p.parse_args()
    what, args = plan.decide, plan.folders
    hosts = [os.path.basename(os.path.abspath(f)) for f in args]
    if twice := [h for h in hosts if hosts.count(h) > 1]:
        refuse(f"error: {twice[0]} is given twice")
    seen = {}
    # All of it is read before anything is printed, so that refused input leaves no table behind.
    names = ("base", "candidate") if what else ("",)
    data = [[read(os.path.join(f, build), seen, plan.runs) for build in names] for f in args]
    of_seed, of_build, made_of = {}, collections.defaultdict(set), collections.defaultdict(set)
    for host, builds in zip(hosts, data):
        for build, (_, commits, binaries, seeds) in zip(names, builds):
            of_build[build] |= commits
            made_of[build] |= binaries
            if len(of_build[build]) > 1:
                refuse(f"error: more than one commit{' in ' * bool(build)}{build}: {', '.join(sorted(of_build[build]))}")
            for seed in seeds:
                if of_seed.setdefault(seed, host) != host:
                    refuse(f"error: {of_seed[seed]} and {host} have the same seed, {seed}")
    for name, found in (("commit", of_build), ("binary", made_of)) if what else ():
        if same := found["base"] & found["candidate"]:
            refuse(f"error: base and candidate have the same {name}, {', '.join(sorted(same))}. knob_sweep.sh writes the commit of its own checkout, unless BINARIES is set")
    print("# Remote wake\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    said, faster, times = {}, [], set()
    for host, builds in zip(hosts, data):
        for build, (cells, commits, binaries, seeds) in zip(names, builds):
            name = f"{host} {build}".strip()
            print(f"{name}: commit {', '.join(commits) or 'not known'}, binary {', '.join(binaries) or 'not known'}, seed {', '.join(seeds) or 'not known'}\n")
            tables(name, cells, plan.runs)
            failures(cells, plan.runs, build)
        cells = [b[0] for b in builds]
        notes(host, names, cells)
        times |= {(r["warmup_s"], r["measure_s"]) for by in cells for runs in by.values() for r in runs if "cpus" in r}
        if what:
            said[host], sure = two_builds(host, *cells, what, plan.runs)
            faster.append(sure)
        else:
            said[host] = stop_1(host, *cells, plan.runs)
    print()
    for host, answer in said.items():
        print(f"DECISION {host}: {answer}")
    answers = {a.split(":")[0] for a in said.values()}
    if len(said) != plan.hosts:
        everywhere = f"NO RESULT: hosts: {len(said)}, planned: {plan.hosts}"
    elif "NO RESULT" in answers:
        everywhere = "NO RESULT: a host has none"
    elif len(said) < 2:
        everywhere = "NO RESULT: one host is not enough"
    elif len(times) > 1:
        everywhere = "NO RESULT: the hosts have different times"
    elif len(answers) > 1:
        everywhere = "NO RESULT: the hosts disagree"
    elif answers == {"KEPT"} and not set.intersection(*faster):
        everywhere = "NO RESULT: the hosts disagree: each keeps the change for another cell"
    else:
        everywhere = f"{answers.pop()}: the same on every host"
    print(f"DECISION ALL: {everywhere}")
    sys.exit(everywhere.startswith("NO RESULT"))


if __name__ == "__main__":
    main()

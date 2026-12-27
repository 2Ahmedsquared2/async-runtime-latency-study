#!/usr/bin/env python3
"""Does the gain of smol's tuning in spawn and wake survive when its helper threads stay off the core that smol is pinned to?

Usage: helpers_verdict.py INDEX_CSV... [--out DIR]     the index.csv files of one run of the stage helpers, unpacked by round2_unpack.py

Trials: smol as shipped (smol-base), tuned as it was measured before, with the helper threads allowed on the measured core (smol-old), and the same with them kept
off it (smol-new). Old and new each have a twin (-aa) with the same settings; the runs of a side and its twin are pooled.
For each host, pass and test, over the p50 and the p99 of the runs: ratio = exp(median log A - median log B), with a 95% bootstrap interval and a fixed seed.
  same: the interval of new over old is inside 5% for p50 and inside 10% for p99, on all three hosts. An interval that touches a limit is not inside it.
  win:  the p99 of new over shipped is BETTER by the rule of the comparison (round2_verdict.py: Holm p < 0.05, ratio 0.90 or less, interval below 1), on all three
        hosts. The Holm family is the three tests of one pass on one host.
A claim is judged on every pass and test that it rests on:
  confirmed  same and win: it keeps its figures, all from the old runs
  corrected  win, not same (an effect and too much spread are one outcome): both its figures, before and after, are replaced by those of this run printed below
  dropped    no win: the claim goes
The echo is claimed to have stayed as it was, so echo64 has to be the same and needs no win. A claim without a figure of its own rests on the win alone.
The floor is what two equal trials differ by, max(r, 1/r, hi, 1/lo) of a side against its twin. It is printed for the reader and changes no outcome.
A missing host, pass, test or trial, or a trial with fewer than 25 good runs in a test, pass and host: the run has no result for any claim and no figure is printed. It
is launched again as a whole, and two launches are never pooled.
Exit code: 0 with an outcome for every claim, 1 for no result or records that are refused, 2 for a wrong call."""
import collections, csv, math, os, random, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from round2_verdict import PASSES, SEED, _eff, boot_ci, hosts, verdicts

HOSTS, TESTS, MIN_GOOD = ("host-0", "host-1", "host-2"), ("spawn", "wake", "echo64"), 25
LIMIT = {"p50": 0.05, "p99": 0.10}
_TUNED = {"ARL_SMOL_PIN_CORE=3", "ARL_SMOL_NODELAY=0"}
_OLD, _NEW = _TUNED | {"ARL_SMOL_HELPERS=same"}, _TUNED | {"ARL_SMOL_HELPERS=away"}
SETTINGS = {"smol-base": set(), "smol-old": _OLD, "smol-old-aa": _OLD, "smol-new": _NEW, "smol-new-aa": _NEW}
SIDES = {"base": ("smol-base",), "old": ("smol-old", "smol-old-aa"), "new": ("smol-new", "smol-new-aa")}

# (claim, what has to be the same, what has to be a win), both as (pass, test)
_ORD, _QUIET = ([(p, w) for w in ("wake", "spawn")] for p in ("ordinary", "quiet"))
_ECHO = [(p, "echo64") for p in ("ordinary", "quiet")]
CLAIMS = (("round 1, ordinary pass: wake and spawn", _ORD, _ORD),
          ("round 2, both passes: wake and spawn, and the echo that stayed", _ORD + _QUIET + _ECHO, _ORD + _QUIET),
          ("final comparison, quiet pass: wake and spawn", _QUIET, _QUIET),
          *((f"latency gains, quiet pass: {c[1]}", [c], [c]) for c in _QUIET),
          *((f"p99 after tuning, quiet pass: {c[1]}", [c], [c]) for c in _QUIET),
          ("p99 after tuning, quiet pass: echo64", _ECHO[1:], []),
          ("how many gains are in spawn and wake, quiet pass: smol's two", [], _QUIET),
          ("staying in one place, quiet pass: wake", [], _QUIET[:1]))


def number(row, col, where):
    try: x = float(row[col])
    except (TypeError, ValueError): x = float("nan")
    if not (x > 0 and math.isfinite(x)): sys.exit(f"error: {where}: {col} must be finite and > 0, got {row[col]!r}")
    return x


def launch(f, host):
    """The launch that an index.csv is of, from the env.txt that the host wrote beside it."""
    p = os.path.join(os.path.dirname(os.path.abspath(f)), "env.txt")
    if not os.path.exists(p): sys.exit(f"error: {host or f}: no env.txt beside its index.csv")
    with open(p) as fh: env = dict(l.rstrip("\n").split("=", 1) for l in fh if "=" in l)
    if not env.get("run_id"): sys.exit(f"error: {host or f}: its env.txt does not name its launch")
    if f"host-{env.get('host_index')}" != host: sys.exit(f"error: {f} is not in the folder of its own host: it has host_index={env.get('host_index')}")
    return env["run_id"]


def read(files):
    """{(host, pass, test, trial): {rep: (p50, p99)}}. phase2 repeats the rows of phase1, and an identical row counts once."""
    names, runs, one = dict(PASSES), collections.defaultdict(dict), collections.defaultdict(set)
    for f, h in hosts(files).items():
        one["launch"].add(launch(f, h))
        with open(f, newline="") as fh:
            rd = csv.DictReader(fh)
            if miss := {"label", "trial", "workload", "rep", "settings", "p50_ns", "p99_ns", "commit", "bin_sha256"} - set(rd.fieldnames or []): sys.exit(f"error: {f}: missing column(s) {', '.join(sorted(miss))}")
            for r in rd:
                where = f"{f}:{rd.line_num}"; t = r["trial"]
                for what, x, known in (("host", h, HOSTS), ("pass", r["label"], names), ("test", r["workload"], TESTS), ("trial", t, SETTINGS)):
                    if x not in known: sys.exit(f"error: {where}: the stage has no {what} {x!r}")
                if {s for s in (r["settings"] or "").split(";") if s} != SETTINGS[t]: sys.exit(f"error: {where}: {t} has other settings than registered: {r['settings']!r}")
                one["commit"].add(r["commit"]); one["binary (bin_sha256)"].add(r["bin_sha256"])
                x = tuple(number(r, c, where) for c in ("p50_ns", "p99_ns"))
                if runs[h, names[r["label"]], r["workload"], t].setdefault(r["rep"], x) != x: sys.exit(f"error: {where}: repeat {r['rep']} of {t} is there twice, with different figures")
    for what, seen in one.items():
        if len(seen) > 1: sys.exit(f"error: the records are of more than one {what}: {', '.join(sorted(map(str, seen)))}")
    return runs


def inside(ci, limit):
    """1e-12: a ratio that is exactly at a limit can come out of the logarithms a hair inside it."""
    return ci[0] > 1 - limit + 1e-12 and ci[1] < 1 + limit - 1e-12


def compare(a, b, key):
    """(ratio, interval) of a over b. The seed is of this comparison, so no other one moves it."""
    return _eff(a, b), boot_ci(a, b, random.Random(f"{SEED}|{key}"))


def floor(x): return max(x[0], 1 / x[0], x[1][1], 1 / x[1][0])


def measure(runs):
    """{(pass, test): {host: figures}} and the pooled runs {(host, pass, test, side, figure): [ns]}, in the order of the repeats."""
    pool = {(h, p, w, side, fig): [x[i] for t in ts for _, x in sorted(runs[h, p, w, t].items(), key=lambda kv: int(kv[0]))]
            for h in HOSTS for _, p in PASSES for w in TESTS for side, ts in SIDES.items() for i, fig in enumerate(LIMIT)}
    # the first part of a key is the Holm family
    better = {r["key"]: r for r in verdicts({(f"{h}, {p} pass", "new", w): (pool[h, p, w, "new", "p99"], pool[h, p, w, "base", "p99"]) for h in HOSTS for _, p in PASSES for w in TESTS})}
    out = collections.defaultdict(dict)
    for h in HOSTS:
        for _, p in PASSES:
            for w in TESTS:
                e = {"same": {}, "floor": {}, "win": better[f"{h}, {p} pass", "new", w]}
                for i, fig in enumerate(LIMIT):
                    e["same"][fig] = compare(pool[h, p, w, "new", fig], pool[h, p, w, "old", fig], f"{h}|{p}|{w}|{fig}|new/old")
                    for side in ("new", "old"):
                        t, twin = ([x[i] for x in runs[h, p, w, name].values()] for name in SIDES[side])
                        e["floor"][side, fig] = floor(compare(twin, t, f"{h}|{p}|{w}|{fig}|{side} twin"))
                out[p, w][h] = e
    return out, pool


def outcome(claim, same, win):
    _, needs_same, needs_win = claim
    if not all(win[c] for c in needs_win): return "dropped"
    return "confirmed" if all(same[c] for c in needs_same) else "corrected"


def report(files):
    """(exit code, text)"""
    runs = read(files)
    L = ["# smol before and after its helper threads were kept off the pinned core", ""]
    cells = [(h, p, w, t) for h in HOSTS for _, p in PASSES for w in TESTS for t in SETTINGS]
    if short := [c for c in cells if len(runs.get(c, ())) < MIN_GOOD]:
        L += [f"NO RESULT: {len(short)} of {len(cells)} cells have fewer than {MIN_GOOD} good runs. The run is launched again as a whole; no figure of it is given.", ""]
        L += [f"- {h}, {p} pass, {w}, {t}: {len(runs.get((h, p, w, t), ()))} good runs" for h, p, w, t in short]
        L += ["", "## Outcomes", "", "| claim | outcome |", "|---|---|", *(f"| {c[0]} | no result |" for c in CLAIMS)]
        return 1, "\n".join(L) + "\n"
    cell, pool = measure(runs)
    same = {c: all(inside(e["same"][fig][1], lim) for e in by.values() for fig, lim in LIMIT.items()) for c, by in cell.items()}
    win = {c: all(e["win"]["verdict"] == "BETTER" for e in by.values()) for c, by in cell.items()}
    word = lambda x: "yes" if x else "no"
    show = lambda r, ci: f"{r:.3f} [{ci[0]:.3f}, {ci[1]:.3f}]"
    L += ["## Same and win", "", "| pass | test | same | win |", "|---|---|---|---|", *(f"| {p} | {w} | {word(same[p, w])} | {word(win[p, w])} |" for p, w in cell), "",
          "## Each host", "", "Ratios with their 95% intervals. The floors are those of the twins, p50 / p99.", "",
          "| pass | test | host | new over old, p50 | new over old, p99 | new over shipped, p99 | verdict | floor of new | floor of old |", "|" + "---|" * 9]
    for (p, w), by in cell.items():
        for h, e in by.items():
            L.append("| " + " | ".join([p, w, h, *(show(*e["same"][fig]) for fig in LIMIT), show(e["win"]["ratio"], e["win"]["ci"]), e["win"]["verdict"],
                                        *(" / ".join(f"{e['floor'][side, fig]:.3f}" for fig in LIMIT) for side in ("new", "old"))]) + " |")
    said = {c[0]: outcome(c, same, win) for c in CLAIMS}
    L += ["", "## Outcomes", "", "| claim | outcome |", "|---|---|", *(f"| {c} | {o} |" for c, o in said.items())]
    if redo := [c for c in cell if any(said[name] == "corrected" and c in needs for name, needs, _ in CLAIMS)]:
        L += ["", "## This run's figures", "", "For the corrected claims: both figures come from here, never one of them. host-0, in us; p50 and p99 are the medians over the runs, new with its twin.",
              "The last column has the p99 of every run in order: when the runs are in two groups, both are given.", "", "| pass | test | smol | p50 | p99 | p99 of every run |", "|" + "---|" * 6]
        for p, w in redo:
            for side, name in (("base", "as shipped"), ("new", "new")):
                p50, p99 = (pool["host-0", p, w, side, fig] for fig in LIMIT)
                L.append(f"| {p} | {w} | {name} | {statistics.median(p50) / 1e3:.2f} | {statistics.median(p99) / 1e3:.2f} | {' '.join(f'{x / 1e3:.2f}' for x in sorted(p99))} |")
    return 0, "\n".join(L) + "\n"


def main(a):
    out = None
    if "--out" in a:
        i = a.index("--out"); out = a[i + 1] if i + 1 < len(a) else ""; del a[i:i + 2]
    if not a or out == "" or any(x.startswith("--") or not x.endswith(".csv") for x in a):
        print("usage: helpers_verdict.py INDEX_CSV... [--out DIR]", file=sys.stderr); return 2
    code, text = report(a)
    print(text, end="")
    if out:
        os.makedirs(out, exist_ok=True)
        with open(os.path.join(out, "HELPERS.md"), "w") as f: f.write(text)
    return code


if __name__ == "__main__": sys.exit(main(sys.argv[1:]))

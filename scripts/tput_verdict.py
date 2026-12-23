#!/usr/bin/env python3
"""Throughput scorer for T0 and T1 (docs/round3-registration.md, A12 to A14).

Usage: tput_verdict.py HOST.jsonl [OTHER_HOST.jsonl]    T1: one report per host, then both together
       tput_verdict.py --t0 HOST.jsonl                  T0: twin floors and the ladder, no claim
       tput_verdict.py --cal HOST.jsonl                 calibration (A14, point 6): PASS or FAIL, sets nothing

One file is one host; hosts are never pooled. Unit: one MST1ms per run. Effect: ratio of the medians, bootstrap 95%
interval, permutation test, Holm within host and workload over every pair printed for it. The pairs are fixed here: each
final over its base, base over base, and final over final (mini-knob, which has one trial, stands with the finals).
The twin floor is the largest one on that host and workload; with a base or twin of the trials file absent there is none. A win needs 10 runs a side, Holm p < 0.05, and the low end
above 1.05 and above the floor, on both hosts, and no capped or generator-limited run on either side: there MST1ms
is only a lower bound.
A twin trial is named -twin (configs/throughput) or -aa (older rounds)."""
import argparse, itertools, json, os, random, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from round2_verdict import ALPHA, SEED, boot_ci, holm, perm_p

BAR, CPU_RATIO, MIN_TEST, MIN_WIN = 1.05, 1.25, 5, 10
SMALL = 1.20   # A17: a win is small below this, or below twice the distance of the twin floor from 1
RUNS = {"t0": 5, "t1": 10}   # registered runs of a trial
RUNTIMES = ("tokio", "smol", "monoio", "glommio", "compio")
CAL_WORKLOADS, CAL_BASES = ("echo64r", "echo4kr"), 4
TWINS = ("-twin", "-aa")
KINDS = ("base", "twin", "aa", "final")
FIELDS = ("runtime", "workload", "trial", "mst1ms", "mst_capped", "gen_limited", "steps", "points", "dropped", "gen_invalid")
CPU = ("server_cpu_ms", "gen_cpu_ms", "ops_per_cpu_s")
POINT = ("name", "offered", "achieved", "p50", "p75", "p99", "lost", "valid", *CPU)
FAILED = ("blocked_ms", "recv_busy")
STEP = ("offered_rate", "passed", *CPU, *FAILED)
LIMITS = {"capped": "mst_capped", "generator-limited": "gen_limited"}   # why MST1ms can be only a lower bound
NEVER = 2 ** 64 - 1   # the latency the binary writes for a point the server could not keep up with

med = statistics.median


def read(path):
    rows = []
    try:
        lines = open(path).read().splitlines()
    except (OSError, UnicodeDecodeError) as e:
        sys.exit(f"error: {path}: {e}")
    for n, line in enumerate(lines, 1):
        if not line.strip():
            continue
        try:
            r = json.loads(line)
            missing = [k for k in FIELDS if k not in r]
            missing += [k for name, keys in (("steps", STEP), ("points", POINT)) for p in r.get(name, []) for k in keys if k not in p]
            if missing:
                raise ValueError("missing " + ", ".join(sorted(set(missing))))
            float(r["mst1ms"])
        except (ValueError, TypeError, KeyError) as e:
            sys.exit(f"error: {path}:{n}: malformed line: {e}")
        rows.append(r)
    if not rows:
        sys.exit(f"error: {path}: no records")
    return rows


def expected(path):
    """The trial names of a trials file, one name|binary|runtime|settings a line."""
    try:
        return [ln.split("|")[0] for ln in open(path).read().splitlines() if ln and not ln.startswith("#")]
    except (OSError, UnicodeDecodeError) as e:
        sys.exit(f"error: {path}: {e}")


def format_factor(ratio, low):
    """The factor as measured. "2x" is the registered claim and stands beside it only with a low end of at least 2.0."""
    return f"{ratio:.2f}x" + (' ("2x")' if low >= 2.0 else "")


def compare(a, b, key):
    """Ratio of medians a over b with interval and p, or None when there is too little to test."""
    if min(len(a), len(b)) < MIN_TEST or min(a + b) <= 0:
        return None
    rng = random.Random(f"{SEED}|{key}")
    p = perm_p(a, b, rng)
    lo, hi = boot_ci(a, b, rng)
    return {"ratio": med(a) / med(b), "lo": lo, "hi": hi, "p": p, "n": (len(a), len(b))}


def place(trial):
    """Sort key: runtimes in the order of RUNTIMES, then KINDS, the rest by name. Each host has its own run order, so file order names no pair."""
    head, _, kind = trial.partition("-")
    return tuple(names.index(x) if x in names else len(names) for x, names in ((head, RUNTIMES), (kind, KINDS))) + (trial,)


def twin_of(trials, base):
    return next((base[:-5] + t for t in TWINS if base[:-5] + t in trials), None)


class Cell:
    """One workload on one host."""

    def __init__(self, workload, rows, want=()):
        self.workload = workload
        self.trials = sorted({r["trial"] for r in rows}, key=place)
        self.runs, self.bad = {t: [] for t in self.trials}, dict.fromkeys(self.trials, 0)
        for r in rows:
            t = r["trial"]
            if r["gen_invalid"]:
                self.bad[t] += 1
            else:
                self.runs[t].append(r)
        self.mst = {t: sorted(float(r["mst1ms"]) for r in rs) for t, rs in self.runs.items()}
        self.limited = {kind: {t: n for t, rs in self.runs.items() if (n := sum(1 for r in rs if r[field]))}
                        for kind, field in LIMITS.items()}
        self.absent = [t for t in want if t not in self.trials and not (t.endswith(TWINS[0]) and twin_of(self.trials, t[:-5] + "-base"))]
        self.bases = [t for t in self.trials if t.endswith("-base")]
        self.nagle = {t for t, rs in self.runs.items() if any((r.get("knobs") or {}).get("nodelay") is False for r in rs)}
        self.twins = {}
        for b in self.bases:
            t = twin_of(self.trials, b)
            if t:
                self.twins[b] = (t, compare(self.mst[t], self.mst[b], f"{workload}|{t}|{b}"))
        floors = [max(c["ratio"], 1 / c["ratio"], c["hi"], 1 / c["lo"]) for _, c in self.twins.values() if c]
        # A capped or generator-limited base or twin is a lower bound, so the floor from it could be too low: then there is none.
        # The same when one of the trials file is absent: its runtime may be the noisiest.
        loose = any(t.endswith(("-base", TWINS[0])) for t in self.absent) or any(self.limits(b, t) for b, (t, _) in self.twins.items())
        self.floor = max(floors) if floors and len(floors) == len(self.bases) and not loose else None

    def limits(self, *trials):
        """{"capped" or "generator-limited": those of the trials that have such runs}."""
        return {kind: hit for kind, runs in self.limited.items() if (hit := [t for t in trials if t in runs])}

    def untested(self, *trials):
        """Why compare() gave None for these trials."""
        why = []
        for t in trials:
            m = self.mst.get(t)
            if m is None:
                why.append(f"no records of {t}")
            elif len(m) < MIN_TEST:
                why.append(f"{t} has {len(m)} usable runs, needs {MIN_TEST}")
            if m and m[0] <= 0:
                why.append(f"no rate passed in {sum(1 for x in m if x <= 0)} of {len(m)} runs of {t}")
        return "; ".join(why)

    def points(self, trial):
        """{point name: valid points}, in the order the run recorded them."""
        out = {}
        for r in self.runs[trial]:
            for p in r["points"]:
                out.setdefault(p["name"], []).extend([p] if p["valid"] else [])
        return out

    def cpu(self, trial):
        """Median server CPU ms at 90% of the trial's own MST, the busiest curve point."""
        ps = self.points(trial).get("c90")
        return med(p["server_cpu_ms"] for p in ps) if ps else None

    def failed_step(self, trial):
        """Median over the runs of the FAILED figures at the lowest step that did not pass, or None."""
        low = [min(no, key=lambda s: s["offered_rate"]) for r in self.runs.get(trial, []) if (no := [s for s in r["steps"] if not s["passed"]])]
        return [med(s[k] for s in low) for k in FAILED] if low else None

    def step_cpu(self, trial):
        """Median of each CPU figure over the runs, from the highest step each run passed, or None. T0 has no curve points."""
        best = [max(ok, key=lambda s: s["offered_rate"]) for r in self.runs[trial] if (ok := [s for s in r["steps"] if s["passed"]])]
        return [med(s[k] for s in best) for k in CPU] if best else None

    def pairs(self):
        finals = [t for t in self.trials if t.endswith("-final") or t == "mini-knob"]
        own = [(f, f[:-6] + "-base") for f in finals if f[:-6] + "-base" in self.trials]
        return own + list(itertools.combinations(self.bases, 2)) + list(itertools.combinations(finals, 2))

    def score(self):
        out = {}
        for a, b in self.pairs():
            out[a, b] = compare(self.mst[a], self.mst[b], f"{self.workload}|{a}|{b}")
        tested = [c for c in out.values() if c]
        for c, q in zip(tested, holm([c["p"] for c in tested])):
            c["holm"] = q
        for (a, b), c in out.items():
            if c:
                c["cpu"] = (self.cpu(a), self.cpu(b))
                c["limits"] = self.limits(a, b)
                c["ahead"] = self.ahead(a, b, c)
        return out

    def note(self, a, b):
        """A17: the kernel may merge the echoes of a trial with TCP_NODELAY off, so its pairs with other trials say so."""
        off = [t for t in (a, b) if t in self.nagle]
        return f"; TCP_NODELAY is off in {off[0]} only, see its latency curve" if len(off) == 1 else ""

    def ahead(self, a, b, c):
        """The trial that clears the bar on this host, or None."""
        if c["limits"] or self.floor is None or min(c["n"]) < MIN_WIN or c["holm"] >= ALPHA:
            return None
        bar = max(BAR, self.floor)
        return a if c["lo"] > bar else b if 1 / c["hi"] > bar else None


def unsure(rs, untested=()):
    """"could not tell", with the reason when a pair was not tested or a trial has runs whose MST1ms is only a lower bound."""
    both = {k: dict.fromkeys(t for r in rs if r for t in r["limits"].get(k, [])) for k in LIMITS}
    why = "; ".join([*untested, *([limits] if (limits := say({k: names for k, names in both.items() if names})) else [])])
    return "could not tell" + (f" ({why})" if why else "")


def say(limits):
    return "; ".join(f"{kind} runs: {', '.join(names)}" for kind, names in limits.items())


def scaling(c):
    """True when one side used over 1.25 times the other's server CPU; None when that was not measured."""
    x, y = c["cpu"]
    return max(x, y) > CPU_RATIO * min(x, y) if x and y else None


def cells(path, want=()):
    by = {}
    for r in read(path):
        by.setdefault(r["workload"], []).append(r)
    return {w: Cell(w, rows, want) for w, rows in sorted(by.items())}


def print_runs(c, runs):
    print("CPU figures: the highest step each run passed, medians over the runs.\n")
    print("| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |")
    print("|---|---|---|---|---|---|---|---|")
    for t in c.trials:
        m = c.mst[t]
        if m:
            rng = random.Random(f"{SEED}|{c.workload}|{t}")
            b = sorted(med(rng.choices(m, k=len(m))) for _ in range(4000))
            cell = f"{med(m):,.0f} | {b[100]:,.0f} to {b[3899]:,.0f}"
        else:
            cell = "- | -"
        cpu = " | ".join(f"{x:,.0f}" for x in c.step_cpu(t) or []) or "- | - | -"
        print(f"| {t} | {len(m)} | {c.bad[t]} | {cell} | {cpu} |")
    print(f"\nDropped runs (generator lag over its limit): {sum(c.bad.values())}")
    count = {t: len(c.runs[t]) + c.bad[t] for t in c.trials} | dict.fromkeys(c.absent, 0)
    runs = max(runs, *count.values())   # T1 has 20 where its floor asks for them
    short = [f"{t} {count[t]}" for t in sorted(count, key=place) if count[t] < runs]
    if short:
        print(f"Missing runs ({runs} expected a trial): {', '.join(short)}")
    zero = [t for t in c.trials if any(x <= 0 for x in c.mst[t])]
    if zero:
        print(f"No rate passed in at least one run, so not tested: {', '.join(zero)}")
    why = {"capped": "every step of the search range passed", "generator-limited": "the load generator ended the search"}
    for kind, runs in c.limited.items():
        if runs:
            print(f"{kind.capitalize()} runs ({why[kind]}, so MST1ms is only a lower bound): "
                  + ", ".join(f"{t} {n} of {len(c.runs[t])}" for t, n in runs.items()))


def print_floor(c):
    for b, (t, r) in c.twins.items():
        if r:
            print(f"Twin floor, {t} over {b}: ratio {r['ratio']:.3f}, interval {r['lo']:.3f} to {r['hi']:.3f}")
        else:
            print(f"Twin floor, {t} over {b}: not tested ({c.untested(t, b)})")
        if c.limits(t, b):
            print(f"Twin floor, {t} over {b}: {' and '.join(c.limits(t, b))} runs, so the floor may be too low")
    print(f"Floor used: {c.floor:.3f}" if c.floor else "Floor used: none, a base has no usable twin (missing, too few runs, capped or generator-limited), so nothing can be claimed")


def print_null(c):
    """What a loop with no runtime reaches on that core. It voids nothing (A14, point 5)."""
    rest = {t: med(m) for t, m in c.mst.items() if t != "null" and m}
    if not c.mst.get("null") or not rest or max(rest.values()) <= 0:
        print("Null server: no usable runs, or no runtime to set beside it")
        return
    null, top = med(c.mst["null"]), max(rest, key=rest.get)
    print(f"Null server: {null:,.0f} ops/s, {null / rest[top]:.2f} times the fastest runtime ({top}, {rest[top]:,.0f} ops/s); information only")
    if c.limits(*c.runs):
        print(f"The ratio is not exact: {say(c.limits(*c.runs))}")


def latency(ps, k):
    """Median in us. A lost request has no latency, so with any lost the figure is only a lower bound."""
    v = med(p[k] for p in ps)
    if v >= NEVER / 2:   # half: the median of an even count can average NEVER with a real latency
        return "no figure"
    return (">= " if any(p["lost"] for p in ps) else "") + f"{v/1e3:.1f}"


def print_points(c):
    if not any(r["points"] for rs in c.runs.values() for r in rs):
        return
    print("\nCurve and ladder, medians over valid runs (latency from the intended send time, us).")
    print("Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).\n")
    print("| trial | point | offered ops/s | lost | p50 | p75 | p99 | server CPU ms | generator CPU ms | ops per server CPU s |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for t in c.trials:
        for name, ps in c.points(t).items():
            if ps:
                f = lambda k: med(p[k] for p in ps)
                hit = sum(1 for p in ps if p["lost"])
                lost = f"{sum(p['lost'] for p in ps):,} in {hit} of {len(ps)} runs" if hit else "0"
                print(f"| {t} | {name} | {f('offered'):,.0f} | {lost} | {' | '.join(latency(ps, k) for k in ('p50', 'p75', 'p99'))} "
                      f"| {f('server_cpu_ms'):,.0f} | {f('gen_cpu_ms'):,.0f} | {f('ops_per_cpu_s'):,.0f} |")
    print("\nMST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search):")
    for t in c.trials:
        best = []
        for r in c.runs[t]:
            ok = [p["offered"] for p in r["points"] if p["valid"] and p["name"] != "burst" and not p["lost"]
                  and p["achieved"] >= 0.99 * p["offered"] and p["p99"] <= 100_000]
            best.append(max(ok, default=0))
        if best:
            print(f"- {t}: {med(best):,.0f} ops/s" if med(best) else f"- {t}: no point passed")


def print_pairs(c, scores):
    m = sum(1 for r in scores.values() if r)
    print(f"\nPairs, Holm over {m} tests on this host and workload. This is one host; a win needs two.\n")
    print("| pair | factor | 95% interval | Holm p | server CPU ms at c90 | this host |\n|---|---|---|---|---|---|")
    for (a, b), r in scores.items():
        if not r:
            print(f"| {a} over {b} | - | - | - | - | {unsure([], [c.untested(a, b)])} |")
            continue
        cpu = " / ".join("-" if x is None else f"{x:,.0f}" for x in r["cpu"])
        says = f"{r['ahead']} ahead" if r["ahead"] else unsure([r])
        if r["ahead"] and scaling(r):
            says += ", scaling"
        says += c.note(a, b)
        print(f"| {a} over {b} | {r['ratio']:.2f}x | {r['lo']:.3f} to {r['hi']:.3f} | {r['holm']:.2g} | {cpu} | {says} |")


def report_host(path, want):
    print(f"# Throughput, host file {path}\n")
    out = {}
    for w, c in cells(path, want).items():
        print(f"## {w}\n")
        print_runs(c, RUNS["t1"])
        print()
        print_floor(c)
        print_null(c)
        print_points(c)
        scores = c.score()
        print_pairs(c, scores)
        out[w] = c, scores
        print()
    return out


def report_both(one, two):
    print("# Both hosts\n")
    for w in dict.fromkeys([*one, *two]):
        print(f"## {w}\n")
        if w not in one or w not in two:
            print("not a result: missing on at least one host.\n")
            continue
        (c0, x), (c1, y) = one[w], two[w]
        print("| pair | host 0 | host 1 | reading |\n|---|---|---|---|")
        for pair in dict.fromkeys([*x, *y]):
            rs = [x.get(pair), y.get(pair)]
            cols = ["-" if not r else f"{r['ratio']:.3f} ({r['lo']:.3f} to {r['hi']:.3f})" for r in rs]
            untested = [f"host {i}: {c.untested(*pair)}" for i, (c, r) in enumerate(zip((c0, c1), rs)) if not r]
            print(f"| {pair[0]} over {pair[1]} | {cols[0]} | {cols[1]} | {reading(pair, rs, untested, (c0.floor, c1.floor))}{c0.note(*pair) or c1.note(*pair)} |")
        print()


def reading(pair, rs, untested, floors):
    if not all(rs) or not rs[0]["ahead"] or rs[0]["ahead"] != rs[1]["ahead"]:
        return unsure(rs, untested)
    who = rs[0]["ahead"]
    fwd = who == pair[0]
    factors = [r["ratio"] if fwd else 1 / r["ratio"] for r in rs]
    low = min(r["lo"] if fwd else 1 / r["hi"] for r in rs)
    if any(scaling(r) for r in rs):
        kind = "scaling, not a speed-up"
    elif any(scaling(r) is None for r in rs):
        kind = "win, server CPU not compared"
    else:
        kind = "win"
    if kind.startswith("win") and low < max(SMALL, *(1 + 2 * (f - 1) for f in floors)):
        kind = "small " + kind
    return f"{who}: {kind}, {format_factor(min(factors), low)}"


def report_t0(path, want):
    print(f"# T0, host file {path}: floors and ladder, no claim\n")
    for w, c in cells(path, want).items():
        print(f"## {w}\n")
        print_runs(c, RUNS["t0"])
        print()
        print_floor(c)
        if c.floor and c.floor > BAR:
            print("The floor is above 5%: T1 runs 20 runs on this workload, with a dated note in the registration first.")
        print_null(c)
        gone = [r for r in RUNTIMES if not c.mst.get(f"{r}-base")]
        if gone:
            print(f"\nNo ladder: no usable base runs for {', '.join(gone)}.\n")
            continue
        unsafe = c.limits(*(f"{r}-base" for r in RUNTIMES))
        if unsafe:
            print(f"\nNo ladder: the lowest base is uncertain ({say(unsafe)}).\n")
            continue
        low = min((med(c.mst[f"{r}-base"]), r) for r in RUNTIMES)
        rates = [round(low[0] * q) for q in (.25, .5, .75, .9)]
        print(f"\nLadder, 25, 50, 75 and 90% of the lowest base ({low[1]}-base, {low[0]:,.0f} ops/s):")
        print(f"{w}|{','.join(map(str, rates))}\n")


def report_cal(path):
    """A14, point 6: on both workloads the null server and at least four of the five bases are neither capped nor generator-limited,
    and have an MST1ms above 0."""
    print(f"# Calibration, host file {path}: no claim, sets nothing\n")
    print("Blocked ms (time the senders waited on a full socket) and receiver busy (0 to 1) are at the lowest step that did not pass. After such")
    print("a wait the senders catch up, which counts as their lag: with much blocked time a generator-limited run may be a slow server.\n")
    by, passed = cells(path), True
    for w in CAL_WORKLOADS:
        c = by.get(w) or Cell(w, [])
        bases = [f"{r}-base" for r in RUNTIMES]
        twins = [twin_of(c.trials, b) or b[:-5] + TWINS[0] for b in bases]
        why = {t: "missing" if t not in c.trials else "dropped" if not c.runs[t]
               else ", ".join([*c.limits(t), *(["no rate passed"] if min(c.mst[t]) <= 0 else [])]) for t in ["null", *bases, *twins]}
        print(f"## {w}\n\n| trial | MST1ms (ops/s) | server CPU ms | generator CPU ms | ops per server CPU s | reading | blocked ms | receiver busy |")
        print("|---|---|---|---|---|---|---|---|")
        for t in ["null", *itertools.chain(*zip(bases, twins))]:
            mst = f"{med(c.mst[t]):,.0f}" if c.mst.get(t) else "-"
            cpu = " | ".join(f"{x:,.0f}" for x in (c.step_cpu(t) if t in c.runs else None) or []) or "- | - | -"
            low = c.failed_step(t)
            print(f"| {t} | {mst} | {cpu} | {why[t] or 'ok'} | " + (f"{low[0]:,.0f} | {low[1]:.2f} |" if low else "- | - |"))
        bad = [f"{b}: {why[b]}" for b in bases if why[b]]
        fails = [f"null: {why['null']}"] if why["null"] else []
        if len(bases) - len(bad) < CAL_BASES:
            fails.append(f"{len(bases) - len(bad)} of the {len(bases)} bases are usable, needs {CAL_BASES} ({', '.join(bad)})")
        print(f"\n{w}: " + (f"FAIL: {'; '.join(fails)}" if fails else "PASS") + "\n")
        passed = passed and not fails
    print(f"Calibration: {'PASS' if passed else 'FAIL'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("hosts", nargs="+", metavar="HOST.jsonl")
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--t0", action="store_true")
    mode.add_argument("--cal", action="store_true")
    ap.add_argument("--trials", help="the trials every host file must hold (default: configs/throughput/t1.trials, with --t0 t0.trials)")
    a = ap.parse_args()
    if a.cal:
        if len(a.hosts) > 1:
            ap.error("the calibration is one host file")
        report_cal(a.hosts[0])
        return
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "configs", "throughput")
    want = expected(a.trials or os.path.join(root, "t0.trials" if a.t0 else "t1.trials"))
    if a.t0:
        for path in a.hosts:
            report_t0(path, want)
        return
    if len(a.hosts) > 2:
        ap.error("give one or two host files")
    if len({os.path.realpath(p) for p in a.hosts}) != len(a.hosts):
        ap.error("the two host files are the same file")
    done = [report_host(p, want) for p in a.hosts]
    if len(done) == 2:
        report_both(*done)


if __name__ == "__main__":
    main()

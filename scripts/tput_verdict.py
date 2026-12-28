#!/usr/bin/env python3
"""Throughput scorer for T0 and T1 (docs/round3-registration.md, A12 to A14).

Usage: tput_verdict.py HOST.jsonl [OTHER_HOST.jsonl]    T1: one report per host, then both together; --runs 20 for a workload registered with 20
       tput_verdict.py --t0 HOST.jsonl                  T0: twin floors and the ladder, no claim
       tput_verdict.py --nagle HOST.jsonl [OTHER_HOST.jsonl]    A20: TCP_NODELAY off on three runtimes, its own trials and pairs, 20 runs
       tput_verdict.py --rounds HOST.jsonl [OTHER_HOST.jsonl]   A23: settings of the latency rounds, each over its own base, 20 runs
       tput_verdict.py --rt2 HOST.jsonl [OTHER_HOST.jsonl]      A22: rt2 over the five runtimes, 20 runs; a lead of rt2-base counts only where rt2-noahead has it too, one of rt2-park over another runtime never
       tput_verdict.py --options HOST.jsonl OTHER_HOST.jsonl    A26: two options of rt2 over the same two of the five runtimes, and what each costs in latency, 20 runs
       tput_verdict.py --cal HOST.jsonl                 calibration (A14, point 6): PASS or FAIL, sets nothing

One file is one host; hosts are never pooled. Unit: one MST1ms per run. Effect: ratio of the medians, bootstrap 95%
interval, permutation test, Holm within host and workload over every pair printed for it. The pairs are fixed here: each
final over its base, base over base, and final over final (mini-knob, which has one trial, stands with the finals).
The twin floor is the largest one on that host and workload; with a base or twin of the trials file absent there is none. A win needs all
registered runs (10 or 20) a side, Holm p < 0.05, and the low end above 1.05 and above the floor, on both hosts, and no capped or
generator-limited run on either side, dropped ones included: there MST1ms is only a lower bound.
A record that stands twice, in one file or in two, is refused: it is one run. So is a second record of one round (rep) of a trial and workload, and a run
with other settings than its line in the trials file. Two files that are read together are refused when the env.txt beside each names another launch or
commit, or the same host. What the records or env.txt do not name is not refused: the report says that it was not checked.
A twin trial is named -twin (configs/throughput) or -aa (older rounds).
With --options, status.txt beside a host file says whether the deadline cut that host off (exit=143): then only its whole rounds count, 18 at least.
There a record without its settings or its round is refused with exit 2."""
import argparse, itertools, json, math, os, random, re, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from round2_verdict import A22_READING, A22_RULE, ALPHA, SEED, VOUCHER, a22_not_given, boot_ci, held_back, holm, perm_p, ruled

BAR, CPU_RATIO, MIN_TEST = 1.05, 1.25, 5
SMALL = 1.20   # A17: a win is small below this, or below twice the distance of the twin floor from 1
RUNS = {"t0": 5, "t1": 10}   # registered runs of a trial; T1 has 20 where its floor asks for them (--runs)
RUNTIMES = ("tokio", "smol", "monoio", "glommio", "compio")
CAL_WORKLOADS, CAL_BASES = ("echo64r", "echo4kr"), 4
TWINS = ("-twin", "-aa")
KINDS = ("base", "twin", "aa", "final")
FIELDS = ("runtime", "workload", "trial", "mst1ms", "mst_capped", "gen_limited", "steps", "points", "dropped", "gen_invalid")
CPU = ("server_cpu_ms", "gen_cpu_ms", "ops_per_cpu_s")
POINT = ("name", "offered", "achieved", "p50", "p75", "p99", "lost", "valid", *CPU)
FAILED = ("blocked_ms", "recv_busy")
STEP = ("offered_rate", "achieved_rate", "passed", *CPU, *FAILED)
OPTIONAL = ("p99.9", "lag_p99", "blocked_ms", "recv_busy", "wall_ms", "echoes", "data_segs", "all_segs")   # may be null, or absent in older files
FLAGS = ("mst_capped", "gen_limited", "gen_invalid", "passed", "valid")
NAMES = ("runtime", "workload", "trial", "name")
UNUSED = ("steps", "points", "dropped")   # lists, and a count that is not read
LIMITS = {"capped": "mst_capped", "generator-limited": "gen_limited"}   # why MST1ms can be only a lower bound
LAG_LIMIT = 50_000   # ns, A12
SHARES = ("c25", "c50", "c75", "c90", "burst")
BURSTS = ("burst", "burst-common")
# A20, points 3 and 6. "-nagle" is a base with TCP_NODELAY off.
OWN_NAGLE = tuple((f"{r}-nagle", f"{r}-base") for r in ("smol", "tokio", "glommio"))
NAGLE_PAIRS = (*OWN_NAGLE, ("smol-pin", "smol-base"), ("smol-final", "smol-base"), ("smol-final", "smol-nagle"), ("smol-final", "smol-pin"),
               *itertools.combinations((a for a, _ in OWN_NAGLE), 2))
NAGLE_RUNS = 20
# A23, point 3: every setting over its own base, and nothing else.
ROUNDS_PAIRS = tuple((f"{r}-{t}", f"{r}-base") for r, ts in (("tokio", ("ct", "workers4", "ei255", "gqi127")), ("smol", ("threads4",)),
                     ("monoio", ("legacy", "sqpoll", "defer", "entries4096")), ("glommio", ("preempt1ms", "spin10", "spin32")), ("compio", ("ei1", "ei512", "ei153"))) for t in ts)
ROUNDS_RUNS = 20
# A22: rt2 over the five runtimes, asleep and awake; and rt2 when it sleeps. TCP_NODELAY is on in every trial.
RT2_ASLEEP = ("tokio-base", "smol-pin", "monoio-final", "glommio-final", "compio-final")   # tokio's final is its base on one core (A13, point 5)
RT2_PAIRS = (*((a, b) for a in ("rt2-base", "rt2-noahead") for b in (*RT2_ASLEEP, "smol-base", "monoio-base", "glommio-base", "compio-base", "glommio-awake")),
             *(("rt2-park", b) for b in RT2_ASLEEP), ("rt2-park", "rt2-base"))
RT2_TWINNED = ("tokio-base", "rt2-base")   # the floor is the larger one of these two twins; the other bases have none in this stage
RT2_RUNS = 20
RT2_PINNED = ("Pinning: rt2-base, rt2-noahead and rt2-park are pinned to core 3, and in this stage so is the server of every other trial, the five defaults (-base) included: "
              "the harness does it, and their lines in the trials file do not say so.")
RT2_NOTES = f"{A22_READING['tput']}{A22_RULE['tput']}\n\n{RT2_PINNED}\n\n{a22_not_given(('echo64r', 'echo4kr'))}\n"
LADDER = ("ladder1", "ladder2", "ladder3", "ladder4")
# A26: two options of rt2, TCP_NODELAY off and joined writes, over the same two of each runtime, all pairs.
OPTIONS_OURS, OPTIONS_CONTROL = ("rt2-nagle", "rt2-buffered"), "rt2-nagle-noahead"
DENIED = f"not ahead: {OPTIONS_CONTROL} does not have this lead"
OPTIONS_THEIRS = {"smol": ("smol-final", "smol-buffered"), "tokio": ("tokio-nagle", "tokio-joined"),
                  **{r: (f"{r}-nagle", f"{r}-buffered") for r in ("glommio", "monoio", "compio")}}   # in the order of OPTIONS_OURS
OPTIONS_PAIRS = tuple(itertools.product(("rt2-nagle", OPTIONS_CONTROL, "rt2-buffered"), itertools.chain(*OPTIONS_THEIRS.values())))
OPTIONS_TWINS = {"rt2-base": "rt2-twin", "smol-final": "smol-final-twin"}
OPTIONS_RUNS, COMPETITIVE = 20, 0.95
OPTIONS_ROUNDS = 18   # point 11: the least number of whole rounds of a host that its deadline cut off
OPTIONS_POINTS = (*LADDER[:3], "burst-common")   # ladder4 is close to the peak, as in A24
OPTIONS_SMOL = "; no claim over smol, whose connections run without a LocalExecutor (A22, point 5)"   # its server uses smol::spawn here too
OPTIONS_NOTES = """This round is exploratory (A26): the options were chosen with the results of T1, A20, A22 and the floor run known. Neither is a default of rt2.
In tick to order TCP_NODELAY is always on, so nothing here says what an option costs an order. A lead of rt2-nagle counts only where rt2-nagle-noahead has it too.
A lead of rt2 over a trial of smol is printed and not claimed: smol's connections run on its own executor thread, without a LocalExecutor (A22, point 5).
A search that the load generator ended counts with the rate it reached, a lower bound ("at least"). It can only understate its own trial, so it can neither give the other side of a pair
a lead nor make the pair level. In rt2-base, smol-final or their twins it leaves no floor and so no result.
"""
TRADES, NO_COST, CHEAP = "trades latency for rate", "NO RESULT for the cost in latency", "no p99 worse than the latency floor"
NEVER = 2 ** 64 - 1   # the latency the binary writes for a point the server could not keep up with

# A14, "Printed beside the numbers".
CPU_NOTE = """Server CPU ms: the time the server's core was not idle, in steps of 10 ms. The busy columns of /proc/stat are sampled at the clock tick, and an
evenly spaced load can fall between the ticks."""
RATE_NOTE = """Achieved rate (99% of the offered rate is needed to pass): short by about the median latency over the measured span, because echoes of the last
requests arrive after it. That is under 0.04% at 1 ms and 3 s."""
LAG_NOTE = """Generator-limited: a sender that waited on a full socket has to catch up, which counts as its lag, so a slow server can end a search this way.
That can only lower a result. By A18 it is not marked where the records show that the server was the limit."""

med = statistics.median


def check(o, keys):
    """Raise ValueError unless each of the keys holds what the scorer reads there."""
    missing = [k for k in keys if k not in o]
    if missing:
        raise ValueError("missing " + ", ".join(sorted(missing)))
    for k in keys:
        x = o[k]
        if k in UNUSED or k == "blocked_ms" and x is None and o["achieved_rate"] == 0:   # null: the step timed out
            continue
        if k in FLAGS:
            good, want = isinstance(x, bool), "true or false"
        elif k in NAMES:
            good, want = isinstance(x, str) and re.fullmatch("[a-z0-9-]+", x), "a name of a-z, 0-9 and -"
        else:
            good, want = type(x) in (int, float) and 0 <= x <= sys.float_info.max, "a number of at least 0"
        if not good:
            raise ValueError(f"{k} is {json.dumps(x)[:40]}, not {want}")


def check_record(r):
    if not isinstance(r, dict):
        raise ValueError("not an object")
    check(r, FIELDS)
    knobs = r.get("knobs") or {}
    if not isinstance(knobs, dict) or not isinstance(knobs.get("nodelay", True), bool):
        raise ValueError("knobs is not an object, or its nodelay is not true or false")
    for name, keys in (("steps", STEP), ("points", POINT)):
        if not isinstance(r[name], list) or not all(isinstance(p, dict) for p in r[name]):
            raise ValueError(f"{name} is not a list of objects")
        for p in r[name]:
            check(p, dict.fromkeys((*keys, *(k for k in OPTIONAL if p.get(k) is not None))))


def usable(r):
    """The points of a run. Those at a share of its MST1ms say nothing when that is 0: the binary ran them at 1 request a second."""
    return [p for p in r["points"] if r["mst1ms"] or p["name"] not in SHARES]


def server_behind(s, offered, achieved):
    """A18: the senders were late in this step because the server did not read. False when a figure is missing or not known; a wall time of 0 is not known."""
    lag, blocked, busy, server, wall = (s.get(k) for k in ("lag_p99", "blocked_ms", "recv_busy", "server_cpu_ms", "wall_ms"))
    if None in (lag, blocked, busy, server, wall) or not wall:
        return False
    return lag > LAG_LIMIT and achieved < 0.99 * offered and blocked * 1e6 >= lag and busy <= 0.80 and server >= 0.95 * wall


def reread(r):
    """Apply A18 to one record: the marks as they count. The file keeps the raw ones. Returns what changed."""
    changed = []
    low = min((s for s in r["steps"] if not s["passed"]), key=lambda s: s["offered_rate"], default=None)
    if r["gen_limited"] and low and server_behind(low, low["offered_rate"], low["achieved_rate"]):
        r["gen_limited"] = False
        changed.append("limit")
    late = [p for p in r["points"] if not p["valid"] and server_behind(p, p["offered"], p["achieved"])]
    for p in late:
        p["valid"] = True
    if late:
        changed.append("point")
        r["gen_invalid"] = not all(p["valid"] for p in r["points"])
    return changed


def read(path, seen):
    """The records of a host file. seen: where each record read so far stands, over all host files."""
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
            check_record(r)
        except ValueError as e:
            sys.exit(f"error: {path}:{n}: malformed line: {e}")
        first = seen.setdefault(json.dumps({k: v for k, v in r.items() if k != "rep"}, sort_keys=True), f"{path}:{n}")   # a copy is one under another round too
        if first != f"{path}:{n}":
            sys.exit(f"error: {path}:{n}: the same record as {first}; a run counts once, and two hosts share none")
        r["a18"], r["line"] = reread(r), n
        rows.append(r)
    if not rows:
        sys.exit(f"error: {path}: no records")
    return rows


def expected(path):
    """{trial: (runtime, its ARL_KNOBS, its other settings as text)} of a trials file, one name|binary|runtime|settings a line."""
    out = {}
    try:
        for ln in open(path).read().splitlines():
            if ln and not ln.startswith("#"):
                name, _, runtime, sets = (ln.split("|") + [""] * 3)[:4]
                sets = [x for x in sets.split(";") if x]
                knobs = [x.removeprefix("ARL_KNOBS=") for x in sets if x.startswith("ARL_KNOBS=")]
                out[name] = runtime, json.loads(knobs[0]) if knobs else {}, [x for x in sets if not x.startswith("ARL_KNOBS=")]
    except (OSError, UnicodeDecodeError, ValueError) as e:
        sys.exit(f"error: {path}: {e}")
    return out


def check_settings(path, rows, want):
    """Stop when a run has another runtime or other settings than its line in the trials file. A record without settings is named by not_recorded()."""
    text = lambda x: json.dumps(x, sort_keys=True)   # as text: 1 and true are not the same setting
    for r in rows:
        runtime, knobs, _ = want.get(r["trial"], (None,) * 3)
        if runtime and (r["runtime"], text(r.get("knobs") or {})) != (runtime, text(knobs)) and (r["runtime"] != runtime or r.get("knobs") is not None):
            sys.exit(f"error: {path}:{r['line']}: {r['trial']} ran with {r['runtime']} {text(r.get('knobs'))}, its line in the trials file says {runtime} {text(knobs)}")


def names_round(r):
    return type(r.get("rep")) is int


def check_rounds(path, rows):
    """Stop at a second record of the same round (rep) of a trial and workload: the round is one run, whatever the two records say."""
    first = {}
    for r in filter(names_round, rows):
        line = first.setdefault((r["trial"], r["workload"], r["rep"]), r["line"])
        if line != r["line"]:
            sys.exit(f"error: {path}:{r['line']}: a second record of round {r['rep']} of {r['trial']} on {r['workload']}, after line {line}")


def print_rounds(rows):
    """Older host files do not name the round, and then two records of one round look like two runs."""
    if gone := sum(not names_round(r) for r in rows):
        print(f"Not checked, whether a run stands twice with other figures: {gone} of the {len(rows)} records do not name their round (rep).\n")


def check_options(path, rows):
    """A26: the setting is what is measured, and the round decides what a cut-off host counts for. A record without either ends the scorer with 2."""
    seen = set()
    for r in rows:
        t, rep = r["trial"], r.get("rep")
        if r.get("knobs") is None:
            why = "has no settings (knobs)"
        elif type(rep) is not int or not 1 <= rep <= OPTIONS_RUNS:
            why = f"has no round (rep) from 1 to {OPTIONS_RUNS}"
        elif (t, rep) in seen:
            why = f"has two records of round {rep}"
        else:
            seen.add((t, rep))
            continue
        print(f"error: {path}:{r['line']}: {t} {why}", file=sys.stderr)
        sys.exit(2)


def check_hosts(paths):
    """Stop when the env.txt beside each host file says that the files are not two hosts of one launch and commit. Gives the line on what it does not say."""
    import one_launch   # here: scripts that take their functions from this file have a check of their own
    wrong, unchecked = one_launch.compare({f"host {i}": os.path.join(os.path.dirname(os.path.abspath(p)), "env.txt") for i, p in enumerate(paths)})
    if wrong:
        sys.exit("\n".join(f"error: {w}" for w in wrong))
    return one_launch.note(unchecked)


def whole_rounds(path, rows, trials):
    """A26, point 11: (the records that count, the runs a trial needs, a note). Rounds run one after the other, so a deadline can only cut the last one.
    In a round before that a missing run is a run short, as on a host that was not cut off."""
    try:
        status = open(os.path.join(os.path.dirname(path), "status.txt")).read().splitlines()
    except (OSError, UnicodeDecodeError):
        status = []
    if not any(re.fullmatch("exit=143( .*)?", ln) for ln in status):
        return rows, OPTIONS_RUNS, ""
    failed = {(m[1], int(m[2])) for ln in status if (m := re.match(r"FAILED ([a-z0-9-]+)/echo64r/rep(\d{1,2})\b", ln))}
    ended = {(r["trial"], r["rep"]) for r in rows} | failed
    last = max(rep for _, rep in ended)
    full = last if all((t, last) in ended for t in trials) else last - 1
    if full >= OPTIONS_RUNS:
        return rows, OPTIONS_RUNS, ""
    if full < OPTIONS_ROUNDS:
        return rows, OPTIONS_RUNS, f"cut off by its deadline after {full} whole rounds, and A26 needs {OPTIONS_ROUNDS}: no result"
    kept = [r for r in rows if r["rep"] <= full]
    left = f", and {len(rows) - len(kept)} records of round {last} are left out" if len(kept) < len(rows) else ""
    return kept, full, f"cut off by its deadline: rounds 1 to {full} are scored{left}"


def not_recorded(rows, want):
    """The settings that no check compared, because the records do not hold them."""
    out = []
    for t in dict.fromkeys(want):
        rs = [r for r in rows if r["trial"] == t]
        gone = sum(1 for r in rs if r.get("knobs") is None)
        what = [*(want[t][2] if rs else []), *([f"ARL_KNOBS in {gone} runs"] if gone else [])]
        if what:
            out.append(f"{t} ({', '.join(what)})")
    return out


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


def mean_log(m):
    return statistics.fmean(map(math.log, m))


def interval(m, key):
    """95% bootstrap interval of the median."""
    rng = random.Random(f"{SEED}|{key}")
    b = sorted(med(rng.choices(m, k=len(m))) for _ in range(4000))
    return b[100], b[3899]


def place(trial):
    """Sort key: runtimes in the order of RUNTIMES, then KINDS, the rest by name. Each host has its own run order, so file order names no pair."""
    head, _, kind = trial.partition("-")
    return tuple(names.index(x) if x in names else len(names) for x, names in ((head, RUNTIMES), (kind, KINDS))) + (trial,)


def twin_of(trials, base):
    return next((base[:-5] + t for t in TWINS if base[:-5] + t in trials), None)


class Cell:
    """One workload on one host."""

    def __init__(self, workload, rows, want=(), runs=RUNS["t1"], fixed=()):
        self.workload, self.fixed = workload, fixed   # fixed: the registered pairs of a stage that names them one by one
        self.nodelay = fixed == NAGLE_PAIRS   # A20 and A21: the segments and the burst at one rate for all
        self.curve = fixed != ROUNDS_PAIRS   # A23 searches the highest rate only: no curve, no bursts, no segments
        self.cpu_at = "c90" if self.curve else "the highest step passed"
        self.trials = sorted({r["trial"] for r in rows}, key=place)
        self.runs, self.bad = {t: [] for t in self.trials}, dict.fromkeys(self.trials, 0)
        for r in rows:
            t = r["trial"]
            if r["gen_invalid"]:
                self.bad[t] += 1
            else:
                self.runs[t].append(r)
        self.mst = {t: sorted(float(r["mst1ms"]) for r in rs) for t, rs in self.runs.items()}
        self.registered = runs
        self.need = max(runs, *map(len, self.runs.values()), 0)   # usable runs a side for a win
        # Dropped runs count here: a run that is both limited and dropped must not leave a better claim than one that is only limited.
        self.limited = {kind: {t: n for t in self.trials if (n := sum(1 for r in rows if r["trial"] == t and r[field]))}
                        for kind, field in LIMITS.items()}
        self.a18 = {kind: {t: ns for t in self.trials if (ns := [r["line"] for r in rows if r["trial"] == t and kind in r["a18"]])} for kind in ("limit", "point")}
        self.absent = [t for t in want if t not in self.trials and not (t.endswith(TWINS[0]) and twin_of(self.trials, t[:-5] + "-base"))]
        self.bases = [t for t in self.trials if t.endswith("-base")]
        self.nagle = {t for t, rs in self.runs.items() if any((r.get("knobs") or {}).get("nodelay") is False for r in rs)}
        self.no_ahead = {t for t, rs in self.runs.items() if any((r.get("knobs") or {}).get("read_ahead") is False for r in rs)}   # rt2 only, on by default
        self.twins = {}
        self.options = fixed == OPTIONS_PAIRS
        twinned = [*OPTIONS_TWINS] if self.options else [b for b in self.bases if fixed != RT2_PAIRS or b in RT2_TWINNED]
        for b in twinned:
            t = OPTIONS_TWINS[b] if self.options else twin_of(self.trials, b)
            if t in self.mst and b in self.mst:
                self.twins[b] = (t, compare(self.mst[t], self.mst[b], f"{workload}|{t}|{b}"))
        floors = [max(c["ratio"], 1 / c["ratio"], c["hi"], 1 / c["lo"]) for _, c in self.twins.values() if c]
        # A capped or generator-limited base or twin is a lower bound, so the floor from it could be too low: then there is none.
        # The same when one of the trials file is absent: its runtime may be the noisiest.
        loose = any(t.endswith(("-base", TWINS[0])) for t in self.absent) or any(self.limits(b, t) for b, (t, _) in self.twins.items())
        # A26, point 11: a floor from fewer runs than the pairs have can be too low.
        self.short = {t: n for t in itertools.chain(*OPTIONS_TWINS.items()) if (n := len(self.mst.get(t, ()))) < self.need} if self.options else {}
        self.floor = max(floors) if floors and len(floors) == len(twinned) and not loose and not self.short else None
        self.costs = {}   # of cost(), which several tables print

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
            for p in usable(r):
                out.setdefault(p["name"], []).extend([p] if p["valid"] else [])
        return out

    def cpu(self, trial):
        """Median of each CPU figure at 90% of the trial's own MST, the busiest curve point. Without a curve, step_cpu()."""
        if not self.curve:
            return (self.step_cpu(trial) if trial in self.runs else None) or [None] * len(CPU)
        ps = self.points(trial).get("c90")
        return [med(p[k] for p in ps) if ps else None for k in CPU]

    def failed_step(self, trial):
        """The FAILED figures as text, medians over the runs at the lowest step that did not pass."""
        low = [min(no, key=lambda s: s["offered_rate"]) for r in self.runs.get(trial, []) if (no := [s for s in r["steps"] if not s["passed"]])]
        if not low:
            return "-", "-"
        # The blocked time of a step that timed out was not measured: null, in older files 0.
        known = [s["blocked_ms"] for s in low if s["achieved_rate"] or s["blocked_ms"]]
        out = len(low) - len(known)
        blocked = (f"{med(known):,.0f}" if known else "not known") + (f" ({out} of {len(low)} timed out)" if out else "")
        return blocked, f"{med(s['recv_busy'] for s in low):.2f}"

    def step_cpu(self, trial):
        """Median of each CPU figure over the runs, from the highest step each run passed, or None. T0 has no curve points."""
        best = [max(ok, key=lambda s: s["offered_rate"]) for r in self.runs[trial] if (ok := [s for s in r["steps"] if s["passed"]])]
        return [med(s[k] for s in best) for k in CPU] if best else None

    def segments(self, trial, point):
        """Data segments per echo of the host in that step (A20, point 6), one figure a run that recorded them."""
        return [p["data_segs"] / p["echoes"] for p in (self.points(trial).get(point, []) if trial in self.runs else []) if p.get("data_segs") is not None and p.get("echoes")]

    def spread(self, trial, point):
        """(median, low, high) of segments(), or None with too few runs."""
        m = self.segments(trial, point)
        return (med(m), *interval(m, f"{self.workload}|{trial}|{point}|segments")) if len(m) >= MIN_TEST else None

    def counted(self, trial, point):
        """"n of 20", the runs that segments() has a figure from, with the reasons for the rest. A step that timed out records no count."""
        n, rs = len(self.segments(trial, point)), self.runs.get(trial, [])
        late = sum(1 for p in (self.points(trial).get(point, []) if rs else []) if not p["achieved"] and p.get("data_segs") is None)
        dropped = self.bad.get(trial, 0)
        why = {"timed out": late, "dropped": dropped, "without a count": len(rs) - n - late, "with no record": self.registered - len(rs) - dropped}
        short = ", ".join(f"{k} {text}" for text, k in why.items() if k > 0)
        return f"{n} of {self.registered}" + (f" ({short})" if short else "")

    def burst_p99(self, who, other):
        """A20, point 7: the p99 at burst-common of the trial that gains, beside that of the other one. Medians as printed in the curve table, no test.
        The number of runs behind a figure is named when it is under the registered one."""
        a, b = (self.points(t).get("burst-common") for t in (who, other))
        x, y = (latency(ps, "p99") if ps else "not measured" for ps in (a, b))
        # (lowest value it can have, whether it can be higher). Lost requests make a median a lower bound; "no figure" is above any latency.
        value = lambda s: (float("inf"), True) if s == "no figure" else (float(s.removeprefix(">= ")), s.startswith(">= "))
        if not a or not b:
            says = "cannot say"
        else:
            (u, u_open), (v, v_open) = value(x), value(y)
            says = "cannot say" if (v_open if u > v else u_open) else "HIGHER" if u > v else "not higher"
        unit = lambda s: s if s in ("no figure", "not measured") else f"{s} us"
        few = lambda ps: f" ({len(ps)} of {self.registered} runs)" if ps and len(ps) < self.registered else ""
        return f"p99 at burst-common {unit(x)}{few(a)}, {other} {unit(y)}{few(b)}: {says}"

    def pairs(self, absent=()):
        """The pairs of the trials that ran, and with those that did not (absent) the ones that were planned."""
        if self.fixed:
            return list(self.fixed)
        trials = sorted([*self.trials, *absent], key=place)
        finals = [t for t in trials if t.endswith("-final") or t == "mini-knob"]
        own = [(f, f[:-6] + "-base") for f in finals if f[:-6] + "-base" in trials]
        return own + list(itertools.combinations([t for t in trials if t.endswith("-base")], 2)) + list(itertools.combinations(finals, 2))

    def score(self):
        out = {}
        for a, b in self.pairs():
            out[a, b] = compare(self.mst.get(a, []), self.mst.get(b, []), f"{self.workload}|{a}|{b}")
        tested = [c for c in out.values() if c]
        if self.options:
            for (a, b), c in out.items():
                # perm_p tests the mean of the logarithms. With a bound on the wrong side for that direction its p can be too small.
                if c and self.limits(a, b) and (a if mean_log(self.mst[a]) > mean_log(self.mst[b]) else b) not in self.may_lead(a, b):
                    c["p"] = 1.0
        gone = [1.0] * (len(out) - len(tested)) if self.options else []   # a pair that is missing makes the others no easier
        for c, q in zip(tested, holm([c["p"] for c in tested] + gone)):
            c["holm"] = q
        for (a, b), c in out.items():
            if c:
                c["c90"] = list(zip(self.cpu(a), self.cpu(b)))
                c["cpu"] = c["c90"][0]
                c["limits"] = self.limits(a, b)
                c["ahead"] = self.ahead(a, b, c)
        if self.fixed == RT2_PAIRS:
            self.hold_back(out)
        if self.options:
            self.ask_control(out)
        return out

    def may_lead(self, a, b):
        """A26, point 10: the trials of a pair that can be ahead. A search that the generator ended is a lower bound, which can only understate its
        trial, so the other one cannot lead by it. A capped run leaves none."""
        bounds = self.limited["generator-limited"]
        return () if "capped" in self.limits(a, b) else tuple(t for t, other in ((a, b), (b, a)) if other not in bounds)

    def bound(self, a, b):
        """What such searches make of the ratio of a over b, for its cell, or ""."""
        hit = {t: n for t in (a, b) if (n := self.limited["generator-limited"].get(t))}
        way = "not known which way" if len(hit) > 1 else "at least" if a in hit else "at most"
        return f", {way}: " + ", ".join(f"{t} {n} of {len(self.runs[t]) + self.bad[t]} searches ended by the generator" for t, n in hit.items()) if hit else ""

    def ask_control(self, scores):
        """A26, point 4: a lead of rt2-nagle counts on a host only where the control, which reads message by message, has it too."""
        for (a, b), c in scores.items():
            other = scores[OPTIONS_CONTROL, b]
            if c and a == "rt2-nagle" and c["ahead"] == a and not (other and other["ahead"] == OPTIONS_CONTROL):
                n = self.limited["generator-limited"].get(OPTIONS_CONTROL)
                why = self.undecided(OPTIONS_CONTROL, b, other) or (f"generator-limited runs: {OPTIONS_CONTROL} {n}" if n else "")   # point 10
                c["ahead"], c["no_control"] = None, True
                c["held"] = f"NO RESULT ({why}, so the control cannot deny this lead)" if why else DENIED

    def cost(self, *what):
        """A26, point 7: a latency of a trial over that of rt2-base at one point: (ratio, low, high), or why there is none."""
        if what not in self.costs:
            self.costs[what] = self.work_out_cost(*what)
        return self.costs[what]

    def work_out_cost(self, trial, point, figure):
        a, b = (self.points(t).get(point, []) if t in self.runs else [] for t in (trial, "rt2-base"))
        for t, ps in ((trial, a), ("rt2-base", b)):
            if len(ps) < self.registered:
                return f"{len(ps)} of {self.registered} valid runs of {t}"
        if any(p["lost"] for p in b):
            return "requests lost in rt2-base"
        x, y = [p[figure] for p in a], [p[figure] for p in b]
        if min(x + y) <= 0:
            return "a latency of 0"
        return (med(x) / med(y), *boot_ci(x, y, random.Random(f"{SEED}|{self.workload}|{trial}|{point}|{figure}")))

    def latency_floor(self, point):
        """How far the p99 of rt2-twin and rt2-base are apart at that point, built as the floor of MST1ms, or why there is none."""
        c = self.cost("rt2-twin", point, "p99")
        if isinstance(c, str):
            return c
        if any(p["lost"] for p in self.points("rt2-twin")[point]):
            return "requests lost in rt2-twin"
        ratio, lo, hi = c
        return max(ratio, 1 / ratio, hi, 1 / lo)

    def hold_back(self, scores):
        """A22, point 5: rt2-base is ahead of another runtime only where rt2-noahead is too, rt2-park never, and no trial of rt2 over a trial that was not
        given what rt2 has. "led": the workload, when it was ahead before this rule."""
        for (a, b), c in scores.items():
            if c and c["ahead"] == a and ruled(a, b, self.workload):
                twin = VOUCHER["tput"].get(a)   # none for rt2-park, and none is needed for a trial that was not given what rt2 has
                other = scores[twin, b] if twin else None
                c["led"], c["undecided"] = self.workload, self.undecided(twin, b, other) if twin else ""
                c["held"] = held_back(a, b, self.workload, bool(other) and other["ahead"] == twin, [c["undecided"]] if c["undecided"] else [])
                if c["held"]:
                    c["ahead"] = None

    def undecided(self, a, b, c):
        """Why the pair could not be ahead whatever its figures are, or ""."""
        if not c:
            return self.untested(a, b)
        void = {kind: ts for kind, ts in c["limits"].items() if not self.options or kind == "capped"}   # A26: a bound of the generator is read by may_lead()
        return say(void) or ("" if min(c["n"]) >= self.need else f"{min(c['n'])} of {self.need} usable runs")

    def note(self, a, b):
        """A17: the kernel may merge the echoes of a trial with TCP_NODELAY off, so its pairs with other trials say so."""
        off = [t for t in (a, b) if t in self.nagle]
        note = f"; TCP_NODELAY is off in {off[0]} only, see its latency curve" if len(off) == 1 else ""
        slow = [t for t in (a, b) if t in self.no_ahead and self.fixed != RT2_PAIRS]   # A22: the others read message by message too, and RT2_NOTES say it
        return note + (f"; reading ahead is off in {slow[0]} only" if len(slow) == 1 else "")

    def ahead(self, a, b, c):
        """The trial that clears the bar on this host, or None."""
        if (c["limits"] and not self.options) or self.floor is None or min(c["n"]) < self.need or c["holm"] >= ALPHA:
            return None
        bar = max(BAR, self.floor)
        who = a if c["lo"] > bar else b if 1 / c["hi"] > bar else None
        return who if not self.options or who in self.may_lead(a, b) else None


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


def sides(xs):
    """One CPU figure of both trials of a pair."""
    return " / ".join("-" if x is None else f"{x:,.0f}" for x in xs)


def cells(rows, want=(), runs=RUNS["t1"], fixed=()):
    by = {}
    for r in rows:
        by.setdefault(r["workload"], []).append(r)
    return {w: Cell(w, rs, want, runs, fixed) for w, rs in sorted(by.items())}


def print_a18(c):
    for kind, text in (("limit", "MST1ms is measured and not a lower bound"), ("point", "a late curve or ladder point is kept with its latency")):
        if c.a18[kind]:
            print(f"Runs where the server and not the generator was the limit (A18, so {text}): " + ", ".join(
                f"{t} {len(ns)} (line{'s' * (len(ns) > 1)} {', '.join(map(str, ns))})" for t, ns in c.a18[kind].items()) + ". Lines of the host file.")


def print_runs(c, runs):
    print("CPU figures: the highest step each run passed, medians over the runs.\n")
    print("| trial | runs | dropped | median MST1ms (ops/s) | 95% interval | server CPU ms | generator CPU ms | ops per server CPU s |")
    print("|---|---|---|---|---|---|---|---|")
    for t in c.trials:
        m = c.mst[t]
        if m:
            lo, hi = interval(m, f"{c.workload}|{t}")
            cell = f"{med(m):,.0f} | {lo:,.0f} to {hi:,.0f}"
        else:
            cell = "- | -"
        cpu = " | ".join(f"{x:,.0f}" for x in c.step_cpu(t) or []) or "- | - | -"
        print(f"| {t} | {len(m)} | {c.bad[t]} | {cell} | {cpu} |")
    print(f"\nDropped runs (generator lag over its limit): {sum(c.bad.values())}")
    count = {t: len(c.runs[t]) + c.bad[t] for t in c.trials} | dict.fromkeys(c.absent, 0)
    runs = max(runs, *count.values())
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
                  + ", ".join(f"{t} {n} of {count[t]}" for t, n in runs.items()))
    print_a18(c)
    if c.nagle:
        print(f"TCP_NODELAY is off in {', '.join(sorted(c.nagle, key=place))}: with an open loop several echoes can be under way on one connection, and the kernel may merge or")
        print("delay them. A gain of such a trial is a gain of the setup, not of the runtime, and is read with its latency curve.")
    if c.no_ahead:
        print(f"Reading ahead is off in {', '.join(sorted(c.no_ahead, key=place))}: a setup of its own, not the default of rt2.")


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
    print("Lost: requests never echoed, summed over the runs. A latency with lost requests is a lower bound (>=).")
    print("p99.9: over the runs that recorded it, which takes more than 100,000 samples.")
    none = [f"{t} in {n} of {len(rs)} runs" for t, rs in c.runs.items() if (n := sum(1 for r in rs if len(usable(r)) < len(r["points"])))]
    if none:
        print(f"Left out, because no rate passed in the run: the points c25 to c90 and burst of {', '.join(none)}")
    print()
    print("| trial | point | offered ops/s | lost | p50 | p75 | p99 | p99.9 | server CPU ms | generator CPU ms | ops per server CPU s |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in c.trials:
        for name, ps in c.points(t).items():
            if ps:
                f = lambda k: med(p[k] for p in ps)
                hit = sum(1 for p in ps if p["lost"])
                lost = f"{sum(p['lost'] for p in ps):,} in {hit} of {len(ps)} runs" if hit else "0"
                tail = [p for p in ps if p.get("p99.9") is not None]
                p999 = (latency(tail, "p99.9") if tail else "-") + (f" ({len(tail)} of {len(ps)} runs)" if 0 < len(tail) < len(ps) else "")
                print(f"| {t} | {name} | {f('offered'):,.0f} | {lost} | {' | '.join(latency(ps, k) for k in ('p50', 'p75', 'p99'))} | {p999} "
                      f"| {f('server_cpu_ms'):,.0f} | {f('gen_cpu_ms'):,.0f} | {f('ops_per_cpu_s'):,.0f} |")
    print("\nMST100us, coarse (highest measured point with p99 at most 100 us and nothing lost, not a search), with the CPU figures of that point:")
    for t in c.trials:
        best = []
        for r in c.runs[t]:
            ok = [p for p in usable(r) if p["valid"] and p["name"] not in BURSTS and not p["lost"]
                  and p["achieved"] >= 0.99 * p["offered"] and p["p99"] <= 100_000]
            best.append(max(ok, key=lambda p: p["offered"], default=None))
        if best:
            rate, hit = med(p["offered"] if p else 0 for p in best), [p for p in best if p]
            server, gen, ops = (med(p[k] for p in hit) if hit else 0 for k in CPU)
            print(f"- {t}: {rate:,.0f} ops/s (server CPU {server:,.0f} ms, generator CPU {gen:,.0f} ms, {ops:,.0f} ops per server CPU s)" if rate
                  else f"- {t}: no point passed")


def print_segments(c):
    print("\nTCP segments of the whole host per echo, medians over valid runs (A20, point 6). Data: segments with new data; a request and an echo of one segment")
    print("each make 2. All: also those that only acknowledge. At c90 and burst the trials have different loads.\n")
    print("| trial | point | runs | offered ops/s | data per echo | 95% interval | all per echo |\n|---|---|---|---|---|---|---|")
    for t in c.trials:
        pts = c.points(t)
        for name in (*LADDER, "c90", *BURSTS):
            s, ps = c.spread(t, name), [p for p in pts.get(name, []) if p.get("all_segs") is not None and p.get("echoes")]
            if s and ps:
                print(f"| {t} | {name} | {len(ps)} | {med(p['offered'] for p in ps):,.0f} | {s[0]:.3f} | {s[1]:.3f} to {s[2]:.3f} | {med(p['all_segs'] / p['echoes'] for p in ps):.3f} |")
            else:
                print(f"| {t} | {name} | {len(ps)} | - | not counted | - | - |")


def print_merging(c0, c1):
    """The interval of the trial wholly under that of its base, on both hosts, where both have the same load: A20, point 6, and for the bursts A21."""
    def table(points, where):
        print("| pair | point | host 0 | host 1 | runs with a count, host 0; host 1 | reading |\n|---|---|---|---|---|---|")
        late = False
        for a, b in OWN_NAGLE:
            for name in points:
                both = [(c.spread(a, name), c.spread(b, name)) for c in (c0, c1)]
                cols = [" / ".join(f"{s[0]:.3f} ({s[1]:.3f} to {s[2]:.3f})" if s else "not counted" for s in pair) for pair in both]
                if not all(x and y for x, y in both):
                    says = "not tested"
                else:
                    says = f"shown{where}: fewer segments on both hosts" if all(x[2] < y[1] for x, y in both) else f"not shown{where}"
                    if any(len(c.segments(t, name)) < c.registered for c in (c0, c1) for t in (a, b)):
                        says += f", on fewer runs than the {c0.registered} registered"
                runs = "; ".join(f"{c.counted(a, name)} / {c.counted(b, name)}" for c in (c0, c1))
                late = late or "timed out" in runs
                print(f"| {a} over {b} | {name} | {cols[0]} | {cols[1]} | {runs} | {says} |")
        if late:
            print("\nRuns are missing above because their step timed out. Such a step has no count, so the runs where the server was furthest behind are not in these medians.")
        print()
    print("Are echoes merged? Data segments per echo at the ladder rates, with TCP_NODELAY off / its base.\n")
    table(LADDER, "")
    print("Are echoes merged in bursts? A second reading (A21), at the burst that is the same for every trial. It does not replace the one above and says nothing about steady load.\n")
    table(("burst-common",), " in bursts")


def print_pairs(c, scores):
    m = len(scores) if c.options else sum(1 for r in scores.values() if r)
    print(f"\nPairs, Holm over {m} tests on this host and workload. This is one host; a win needs two.\n")
    planned = c.pairs(c.absent)
    if m < len(planned) and not c.options:   # A26 counts a missing pair as a test
        # What compare() gives no result for: too few runs, or one that passed no rate.
        short = sorted({t for p in planned for t in p if len(ms := c.mst.get(t, ())) < MIN_TEST or min(ms) <= 0}, key=place)
        print(f"WARNING: no result for pairs with {', '.join(short)}, so the correction is over {m} of the {len(planned)} pairs. Fewer pairs make a win easier.\n")
    print(f"| pair | factor | 95% interval | Holm p | server CPU ms at {c.cpu_at} | generator CPU ms at {c.cpu_at} | ops per server CPU s at {c.cpu_at} | this host |")
    print("|---|---|---|---|---|---|---|---|")
    for (a, b), r in scores.items():
        if not r:
            print(f"| {a} over {b} | - | - | - | - | - | - | {unsure([], [c.untested(a, b)])} |")
            continue
        cpu = " | ".join(map(sides, r["c90"]))
        says = f"{r['ahead']} ahead" if r["ahead"] else r.get("held") or unsure([r])
        if r["ahead"] and scaling(r):
            says += ", scaling"
        says += c.note(a, b)
        if c.options and r["ahead"] == a and b.startswith("smol-"):
            says += OPTIONS_SMOL
        if c.nodelay and r["ahead"]:
            says += "; " + c.burst_p99(r["ahead"], b if r["ahead"] == a else a)
        print(f"| {a} over {b} | {r['ratio']:.2f}x{c.bound(a, b) if c.options else ''} | {r['lo']:.3f} to {r['hi']:.3f} | {r['holm']:.2g} | {cpu} | {says} |")


def from_run(path):
    """The path from the run folder on, or the file name alone: the rest can hold a user name, and a report may be published."""
    m = re.search(r"(?:^|/)(art2-[a-z0-9]+-\d+-\d+/.+)$", os.path.abspath(path))
    return m[1] if m else os.path.basename(path)


def report_host(path, rows, want, runs, fixed=(), cut=""):
    print(f"# Throughput, host file {from_run(path)}\n\n{CPU_NOTE}\n{RATE_NOTE}\n{LAG_NOTE}\n")
    if fixed == RT2_PAIRS:
        print(RT2_NOTES)
    if fixed == OPTIONS_PAIRS:
        print(OPTIONS_NOTES)
    if cut:
        print(f"This host was {cut}.\n")
    out = {}
    print_rounds(rows)
    if unknown := not_recorded(rows, want):
        print(f"Not recorded by the binary, so not checked against the trials file: {', '.join(unknown)}\n")
    for w, c in cells(rows, want, runs, fixed).items():
        print(f"## {w}\n")
        print_runs(c, runs)
        if c.options:
            print(f"On this host {say_cost(find_cost([c]))} (A26, point 7).")
        print()
        print_floor(c)
        if not c.fixed:   # A20, A22 and A23 have no null server
            print_null(c)
        print_points(c)
        if c.nodelay:
            print_segments(c)
        scores = c.score()
        print_pairs(c, scores)
        out[w] = c, scores
        print()
    return out


def report_both(one, two, cuts=(), note=""):
    print("# Both hosts\n")
    if note:
        print(f"{note}\n")
    if any(c.fixed == RT2_PAIRS for c, _ in one.values()):
        print(RT2_NOTES)
    if any(c.options for c, _ in one.values()):
        print(OPTIONS_NOTES)
    for i, cut in enumerate(cuts):
        if cut:
            print(f"Host {i} was {cut}.\n")
    for w in dict.fromkeys([*one, *two]):
        print(f"## {w}\n")
        if w not in one or w not in two:
            print("not a result: missing on at least one host.\n")
            continue
        (c0, x), (c1, y) = one[w], two[w]
        print(f"CPU figures at {c0.cpu_at}: the first trial / the second on host 0; then on host 1.\n")
        found = find_cost((c0, c1)) if c0.options else {}
        print(f"| pair | host 0 | host 1 | server CPU ms | generator CPU ms | ops per server CPU s |{' cost in latency of the first trial |' if found else ''} reading |\n"
              f"|---|---|---|---|---|---|---|{'---|' if found else ''}")
        for pair in dict.fromkeys([*x, *y]):
            rs = [x.get(pair), y.get(pair)]
            cols = ["-" if not r else f"{r['ratio']:.3f} ({r['lo']:.3f} to {r['hi']:.3f})" + (c.bound(*pair) if c.options else "") for c, r in zip((c0, c1), rs)]
            cpu = " | ".join("; ".join(sides(r["c90"][k]) if r else "-" for r in rs) for k in range(len(CPU)))
            untested = [f"host {i}: {c.untested(*pair)}" for i, (c, r) in enumerate(zip((c0, c1), rs)) if not r]
            says = reading(pair, rs, untested, (c0.floor, c1.floor))
            if found and says in [r.get("held") for r in rs if r] and (why := stand((one[w], two[w]), pair[:1], pair[1:])[2]):
                says = f"NO RESULT ({why})"   # as in the tables below
            says += c0.note(*pair) or c1.note(*pair)
            if found and winner(rs) == pair[0] and pair[1].startswith("smol-"):
                says += OPTIONS_SMOL
            if c0.nodelay and (who := winner(rs)):
                other = pair[1] if who == pair[0] else pair[0]
                says += "".join(f"; host {i}: {c.burst_p99(who, other)}" for i, c in enumerate((c0, c1)))
            price = f" {cost_word(found[pair[0]]) if pair[0] in found else 'not judged for this trial'} |" if found else ""
            print(f"| {pair[0]} over {pair[1]} | {cols[0]} | {cols[1]} | {cpu} |{price} {says} |")
        print()
        if c0.nodelay:
            print_merging(c0, c1)
        if c0.options:
            print_options((one[w], two[w]))


def stand(hosts, ours, theirs, bounds=True):
    """A26, points 5 and 6: (word, the options that lead, why there is no result). Ahead is one of ours over all of theirs on both hosts, behind the reverse.
    With a search that the generator ended in any of these trials there is no "level" (bounds=False: the caller reads them)."""
    why = {}
    for i, (c, s) in enumerate(hosts):
        if c.floor is None:
            few = ", ".join(f"{t} {n} of {c.need} usable runs" for t, n in c.short.items())
            why[f"host {i}: no twin floor" + (f" ({few})" if few else "")] = 1
        for a, b in itertools.product((*ours, *((OPTIONS_CONTROL,) if "rt2-nagle" in ours else ())), theirs):
            if text := c.undecided(a, b, s[a, b]):
                why[f"host {i}: {text}"] = 1
    if why:
        return "NO RESULT", [], "; ".join(why)
    leads = lambda who, pairs: all(s[p]["ahead"] == who for _, s in hosts for p in pairs)
    if up := [a for a in ours if leads(a, [(a, b) for b in theirs])]:
        return "ahead", up, ""
    if down := [b for b in theirs if leads(b, [(a, b) for a in ours])]:
        return "behind", down, ""
    bounds = bounds and ended(hosts, (*ours, *((OPTIONS_CONTROL,) if "rt2-nagle" in ours else ()), *theirs))
    if denied := bounds and denied_leads(hosts, ours, theirs):
        bounds = f"{denied}; not level: {bounds}"
    return ("NO RESULT", [], bounds) if bounds else ("level", [], "")


def denied_leads(hosts, ours, theirs):
    """The hosts on which only the control keeps rt2-nagle from a lead over all of theirs, as text, or "". Then that and no bound is why it is not ahead."""
    rows = [[s["rt2-nagle", b] for b in theirs] for _, s in hosts] if "rt2-nagle" in ours else []
    if not rows or not all(r["ahead"] == "rt2-nagle" or r.get("no_control") for host in rows for r in host):
        return ""
    here = [f"host {i}" for i, host in enumerate(rows) if any(r.get("held") == DENIED for r in host)]
    return f"{DENIED} on {' and '.join(here)}" if here else ""


def ended(hosts, trials):
    """The searches of these trials that the generator ended, as text, or ""."""
    hit = [(i, ", ".join(f"{t} {n} of {len(c.runs[t]) + c.bad[t]}" for t in trials if (n := c.limited["generator-limited"].get(t)))) for i, (c, _) in enumerate(hosts)]
    return "; ".join(f"host {i}: generator-limited runs: {names}" for i, names in hit if names)


def competitive(hosts, a, b):
    """A26, points 6 and 10: (reading, why there is no result). A bound in a leaves "competitive" only, one in b "not competitive" only."""
    word, _, why = stand(hosts, (a,), (b,), bounds=False)
    if word == "NO RESULT":
        return word, why
    near = all(s[a, b]["ratio"] >= COMPETITIVE for _, s in hosts)
    if why := ended(hosts, (b if near else a,)):
        return "NO RESULT", why
    return "competitive" if near else "not competitive", ""


def print_options(hosts):
    """The readings of A26 over both hosts."""
    figure = lambda r: f"{r['ratio']:.3f} ({r['lo']:.3f} to {r['hi']:.3f})" if r else "-"
    ratios = lambda pair: " | ".join(figure(s[pair]) + c.bound(*pair) for c, s in hosts)
    says = lambda word, why, text="": f"NO RESULT ({why})" if why else text or word
    unclaimed = lambda word, rival: OPTIONS_SMOL if word == "ahead" and rival == "smol" else ""
    found = find_cost([c for c, _ in hosts])
    print("Level: neither side clears the bar on both hosts. It does not mean equal.\n")
    print("### Like against like\n\n| pair | host 0 | host 1 | cost in latency | reading |\n|---|---|---|---|---|")
    for rival, theirs in OPTIONS_THEIRS.items():
        for a, b in zip(OPTIONS_OURS, theirs):
            word, _, why = stand(hosts, (a,), (b,))
            print(f"| {a} over {b} | {ratios((a, b))} | {cost_word(found[a])} | {says(word, why)}{unclaimed(word, rival)} |")
    print("\n### Best against best\n\nAhead: one option of rt2 is ahead of both options of the rival on both hosts. Behind: the reverse.\n\n| rival | cost in latency | reading |\n|---|---|---|")
    for rival, theirs in OPTIONS_THEIRS.items():
        word, who, why = stand(hosts, OPTIONS_OURS, theirs)
        beaten = theirs if word == "ahead" else OPTIONS_OURS
        text = f"{word}: {' and '.join(who)}{', each' if len(who) > 1 else ''} over {' and '.join(beaten)}" if who else ""
        print(f"| {rival} | {say_cost(found)} | {says(word, why, text)}{unclaimed(word, rival)} |")
    print(f"\n### Competitive with smol\n\nThe median ratio is {COMPETITIVE} or more on both hosts. The interval is information. \"Behind\" needs an interval wholly under {1 / BAR:.3f},\n"
          f"so with a ratio between {COMPETITIVE} and that a pair can be behind and competitive at once.\n")
    print("| pair | host 0 | host 1 | control | cost in latency | reading |\n|---|---|---|---|---|---|")
    for a, b in zip(OPTIONS_OURS, OPTIONS_THEIRS["smol"]):
        control = "without reading ahead " + "; ".join(figure(s[OPTIONS_CONTROL, b]) + c.bound(OPTIONS_CONTROL, b) for c, s in hosts) if a == "rt2-nagle" else "-"
        print(f"| {a} over {b} | {ratios((a, b))} | {control} | {cost_word(found[a])} | {says(*competitive(hosts, a, b))} |")
    print_cost([c for c, _ in hosts], found)


def find_cost(cells):
    """{option: (the points where its p99 is worse than the latency floor allows, those without a result)}."""
    found = {t: ([], []) for t in OPTIONS_OURS}
    for t, point, (i, c) in itertools.product(OPTIONS_OURS, OPTIONS_POINTS, enumerate(cells)):
        r, floor = c.cost(t, point, "p99"), c.latency_floor(point)
        known = not isinstance(r, str) and not isinstance(floor, str)
        if known and r[0] > floor:
            found[t][0].append(f"{point}, host {i}")
        elif not known or any(p["lost"] for p in c.points(t)[point]):   # with requests lost the p99 is a lower bound: it can be worse, and not "no worse"
            found[t][1].append(f"{point}, host {i}")
    return found


def cost_word(found):
    worse, gone = found
    return TRADES if worse else NO_COST if gone else CHEAP


def say_cost(found):
    return "; ".join(f"{t}{'' if points[0] else ':'} {cost_word(points)}" for t, points in found.items())


def print_cost(cells, found):
    print("\n### Cost of each option beside rt2-base\n\nLatency in us, option / rt2-base, then the ratio with its interval. Floor: rt2-twin over rt2-base at that point. Only a p99 is judged, "
          "and one host is enough.\nladder4 is close to the peak and is left out; it stands in the curve of each host.\n")
    print("| option | point | figure | host 0 | host 1 |\n|---|---|---|---|---|")
    for t, point, k in itertools.product(OPTIONS_OURS, OPTIONS_POINTS, ("p50", "p99")):
        cols = []
        for c in cells:
            r, floor = c.cost(t, point, k), c.latency_floor(point) if k == "p99" else None
            if isinstance(r, str) or isinstance(floor, str):
                cols.append(f"no result: {r if isinstance(r, str) else floor}")
            else:
                ours, base = c.points(t)[point], c.points("rt2-base")[point]
                lost = any(p["lost"] for p in ours)
                cols.append(f"{latency(ours, k)} / {latency(base, k)}, {'>= ' * lost}{r[0]:.2f} ({r[1]:.2f} to {r[2]:.2f})" + (f", floor {floor:.2f}" if floor else ""))
        print(f"| {t} | {point} | {k} | {' | '.join(cols)} |")
    print()
    for t, (worse, gone) in found.items():
        if worse:
            text = f"{TRADES} (p99 at {'; '.join(worse)})" + (f"; no result at {'; '.join(gone)}" if gone else "")
        else:
            text = f"NO RESULT ({'; '.join(gone)})" if gone else CHEAP
        print(f"- {t}: {text}")
    print()


def winner(rs):
    """The trial that is ahead on both hosts, or None."""
    return rs[0]["ahead"] if all(rs) and rs[0]["ahead"] == rs[1]["ahead"] else None


def reading(pair, rs, untested, floors):
    who = winner(rs)
    if not who:
        if all(r and r.get("led") for r in rs):   # A22: ahead on both hosts, but for the rule of point 5
            return held_back(*pair, rs[0]["led"], False, [f"host {i}: {r['undecided']}" for i, r in enumerate(rs) if r["undecided"]])
        if any(r and r.get("no_control") for r in rs) and all(r and (r["ahead"] == pair[0] or r.get("no_control")) for r in rs):   # A26, point 4
            return next(r["held"] for r in rs if r.get("no_control"))
        return unsure(rs, untested)
    fwd = who == pair[0]
    factors = [r["ratio"] if fwd else 1 / r["ratio"] for r in rs]
    low = min(r["lo"] if fwd else 1 / r["hi"] for r in rs)
    if any(scaling(r) for r in rs):
        kind = "scaling, not a speed-up"
    elif any(scaling(r) is None for r in rs):
        kind = "win, server CPU not compared"
    else:
        kind = "win"
    # A26, point 10: the factor is that of the host with the smaller one, and a search that the generator ended makes it a lower bound.
    bound = all(who in r["limits"].get("generator-limited", ()) for f, r in zip(factors, rs) if f == min(factors))
    if kind.startswith("win") and low < max(SMALL, *(1 + 2 * (f - 1) for f in floors)):
        kind = "small " + kind
    return f"{who}: {kind}, {'at least ' * bound}{format_factor(min(factors), low)}"


def report_t0(path, rows, want):
    print(f"# T0, host file {from_run(path)}: floors and ladder, no claim\n\n{CPU_NOTE}\n{RATE_NOTE}\n{LAG_NOTE}\n")
    print_rounds(rows)
    if unknown := not_recorded(rows, want):
        print(f"Not recorded by the binary, so not checked against the trials file: {', '.join(unknown)}\n")
    for w, c in cells(rows, want).items():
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
        short = [f"{r}-base {n}" for r in RUNTIMES if (n := len(c.mst[f"{r}-base"])) < RUNS["t0"]]
        if short:   # A17, point 3; the missing runs may be the slow ones
            print(f"\nNo ladder: it needs {RUNS['t0']} usable runs of each base ({', '.join(short)}).\n")
            continue
        unsafe = c.limits(*(f"{r}-base" for r in RUNTIMES))
        if unsafe:
            print(f"\nNo ladder: the lowest base is uncertain ({say(unsafe)}).\n")
            continue
        low = min((med(c.mst[f"{r}-base"]), r) for r in RUNTIMES)
        rates = [round(low[0] * q) for q in (.25, .5, .75, .9)]
        if min(rates) <= 0:
            print(f"\nNo ladder: {low[1]}-base has a median of {low[0]:,.0f} ops/s, so a rate of the ladder would be 0.\n")
            continue
        print(f"\nLadder, 25, 50, 75 and 90% of the lowest base ({low[1]}-base, {low[0]:,.0f} ops/s):")
        print(f"{w}|{','.join(map(str, rates))}\n")


def report_cal(path, rows):
    """A14, point 6: on both workloads the null server and at least four of the five bases are neither capped nor generator-limited,
    and have an MST1ms above 0."""
    print(f"# Calibration, host file {from_run(path)}: no claim, sets nothing\n\n{CPU_NOTE}\n{RATE_NOTE}\n")
    print_rounds(rows)
    print("Blocked ms (time the senders waited on a full socket) and receiver busy (0 to 1) are at the lowest step that did not pass. After such")
    print("a wait the senders catch up, which counts as their lag: with much blocked time a generator-limited run may be a slow server.")
    print("The blocked time of a step that timed out is not known, and no median counts it.\n")
    by, passed = cells(rows), True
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
            print(f"| {t} | {mst} | {cpu} | {why[t] or 'ok'} | {' | '.join(c.failed_step(t))} |")
        print_a18(c)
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
    mode.add_argument("--nagle", action="store_true")
    mode.add_argument("--rounds", action="store_true")
    mode.add_argument("--rt2", action="store_true")
    mode.add_argument("--options", action="store_true")
    ap.add_argument("--trials", help="the trials every host file must hold (default: configs/throughput/t1.trials, with --t0 t0.trials, and so on for --nagle, --rounds, --rt2 and --options)")
    ap.add_argument("--runs", type=int, choices=(10, 20), help="T1 only: the registered runs of a trial (default: 10)")
    a = ap.parse_args()
    if a.runs and (a.t0 or a.cal or a.nagle or a.rounds or a.rt2 or a.options):
        ap.error("--runs is for T1")
    if a.cal and len(a.hosts) > 1:
        ap.error("the calibration is one host file")
    if not a.t0 and len(a.hosts) > 2:
        ap.error("give one or two host files")
    if len({os.path.realpath(p) for p in a.hosts}) != len(a.hosts):
        ap.error("the host files are the same file")
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "configs", "throughput")
    want = {} if a.cal else expected(a.trials or os.path.join(root, "t0.trials" if a.t0 else "nagle.trials" if a.nagle else "rounds.trials" if a.rounds else "rt2.trials" if a.rt2 else "options.trials" if a.options else "t1.trials"))
    seen = {}
    hosts = [(p, read(p, seen)) for p in a.hosts]
    for path, rows in hosts:
        check_settings(path, rows, want)
        if not a.options:   # check_options() looks at the round itself
            check_rounds(path, rows)
    if a.cal:
        report_cal(*hosts[0])
        return
    if a.t0:
        for path, rows in hosts:
            report_t0(path, rows, want)
        return
    runs, fixed = (NAGLE_RUNS, NAGLE_PAIRS) if a.nagle else (ROUNDS_RUNS, ROUNDS_PAIRS) if a.rounds else (RT2_RUNS, RT2_PAIRS) if a.rt2 else (OPTIONS_RUNS, OPTIONS_PAIRS) if a.options else (a.runs or RUNS["t1"], ())
    if a.options and any(r["workload"] != "echo64r" for _, rows in hosts for r in rows):
        sys.exit("error: A26 is echo64r only")
    ready = [(path, rows, runs, "") for path, rows in hosts]
    if a.options:
        for path, rows in hosts:
            check_options(path, rows)
        ready = [(path, *whole_rounds(path, rows, want)) for path, rows in hosts]
    note = check_hosts(a.hosts) if len(a.hosts) == 2 else ""
    done = [report_host(path, rows, want, n, fixed, cut) for path, rows, n, cut in ready]
    if len(done) == 2:
        report_both(*done, [cut for *_, cut in ready], note)
    elif a.options:
        print("NO RESULT: A26 needs two hosts, and this is one.")


if __name__ == "__main__":
    main()

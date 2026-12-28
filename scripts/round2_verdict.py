#!/usr/bin/env python3
"""Round-2 pre-registered confirmatory verdicts. Rules are frozen in docs/round2-preregistration.md.
Usage: round2_verdict.py INDEX_CSV... [--trials F] [--workloads "a b"] [--out DIR]
Each knob is compared with ITS OWN runtime's base trial (same runtime column, name ending -base), per label and
workload; labels are never pooled. Unit = one process run's p99. Effect = exp(median log knob p99 - median log base p99).
Test = two-sided permutation test on the difference of MEAN log p99 (exact when C(n1+n2,n1) <= 200000, else 20000
seeded shuffles); Holm over every contrast with
>= MIN_RUNS runs in both arms, within one label (family). Margin = 10%. Verdicts (first match wins):
Exit non-zero on: active knob without -base, two -base per runtime, bad/missing p99_ns (file:line), conflicting
duplicate (label,trial,workload,rep), >1 commit per label (unless --allow-mixed-commits). NOT RUN (0 knob runs), INSUFFICIENT DATA (<5 runs in an arm), INSUFFICIENT POWER (smallest attainable p > 0.05/m), BETTER (Holm p<0.05, ratio <= 0.90, CI upper < 1), WORSE (Holm p<0.05, ratio >= 1.10, CI lower > 1),
NO PRACTICAL DIFFERENCE (95% bootstrap CI of the ratio inside (0.90, 1.10)), SIGNIFICANT, BELOW MARGIN (Holm p<0.05, CI excludes 1),
INCONCLUSIVE.
A trials file with "# contrast: A|B" lines (round 3, round 4, the comparison) is tested on exactly those pairs, A against B, in place of
each knob against its base. The test, the margin and the Holm family (contrasts times workloads, per label and host) stay the same.
Several hosts (files under host-<i>/ folders): each host is its own family with its own table, never pooled. That rule is not in the
frozen text, so that output is marked exploratory, also when only some host-<i> folders of the run are given. A run with one host prints exactly the pre-registered report.
A host or a phase tarball of the run that is not in the report (refused by round2_unpack.py, or kept as partial-host-<i>) makes the title
say INCOMPLETE RUN and name it. So does a host that uploaded nothing: it has no folder, but collect writes the number of hosts launched to
hosts_launched in the run folder. A run collected before that file existed has no such record, and there it cannot be seen.
A cell with fewer runs than the fullest one of its label and host is named in a WARNING line over the table, and one that has no run on any host in a "Not checked" line.
Neither changes a verdict."""
import collections, csv, glob, itertools, json, math, os, random, re, statistics, sys
ALPHA, MARGIN, MIN_RUNS, NPERM, NBOOT, SEED, EXACT_MAX = 0.05, 0.10, 5, 20000, 4000, 20261211, 200000

def holm(ps):
    o = sorted(range(len(ps)), key=lambda i: ps[i]); m = len(ps); adj = [0.0] * m; run = 0.0
    for r, i in enumerate(o):
        run = max(run, min(1.0, (m - r) * ps[i])); adj[i] = run
    return adj

def explicit(lines):
    """[(A, B)] of the "# contrast: A|B" lines: A is tested against the reference B. Empty when the file has none."""
    on = {l.split("|")[0] for l in map(str.strip, lines) if l and not l.startswith("#")}; out = []
    for l in map(str.strip, lines):
        if not re.match(r"#\s*contrast\s*:", l, re.I): continue
        m = re.fullmatch(r"# contrast: ([^|\s]+)\|([^|\s]+)", l)
        if not m: sys.exit(f"error: not of the form '# contrast: A|B': {l}")
        for t in m.groups():
            if t not in on: sys.exit(f"error: {l}: {t} is not an active trial of this file")
        if m[1] == m[2]: sys.exit(f"error: {l}: a trial against itself")
        if m.groups() in out: sys.exit(f"error: {l}: given twice")
        out.append(m.groups())
    return out

def scope(lines):
    """{trial: workload} of the lines "# only: <trial>|<workload>" (A25): the trial runs in that workload alone and is in no pair elsewhere. Empty when the file has none.
    A workload that this study does not have is refused, because its trial would drop out of every table."""
    on = {l.split("|")[0] for l in map(str.strip, lines) if l and not l.startswith("#")}; out = {}
    for l in map(str.strip, lines):
        if not re.match(r"#\s*only\s*:", l, re.I): continue
        m = re.fullmatch(r"# only: ([^|\s]+)\|([^|\s]+)", l)
        if not m: sys.exit(f"error: not of the form '# only: trial|workload': {l}")
        if m[1] not in on: sys.exit(f"error: {l}: {m[1]} is not an active trial of this file")
        if m[1] in out: sys.exit(f"error: {l}: {m[1]} has such a line already")
        if m[2] not in ("spawn", "wake", "timer1ms", *RULED): sys.exit(f"error: {l}: there is no workload {m[2]}")
        out[m[1]] = m[2]
    return out

def contrasts(lines):
    """Return ([(knob, base)] to test, [(knob, base)] planned but NOT RUN)."""
    if pairs := explicit(lines): return pairs, []
    rows = []
    for l in lines:
        l = l.strip(); m = re.match(r"# NOT RUN[^:]*: (.*)", l)
        if m: rows.append((m.group(1).split("|"), True))
        elif l and not l.startswith("#"): rows.append((l.split("|"), False))
    base = {}
    for f, _ in rows:
        if len(f) > 2 and f[0].endswith("-base"):
            if f[2] in base: sys.exit(f"error: runtime {f[2]} has two base trials: {base[f[2]]}, {f[0]}")
            base[f[2]] = f[0]
    act, nr = [], []
    for f, skipped in rows:
        if len(f) < 3 or f[0].endswith("-base"): continue
        b = base.get(f[2])
        if b is None:
            if skipped: b = "(no base)"
            else: sys.exit(f"error: active knob {f[0]} has no base trial for runtime {f[2]}")
        (nr if skipped else act).append((f[0], b))
    return act, nr

def _eff(a, b): return math.exp(statistics.median(map(math.log, a)) - statistics.median(map(math.log, b)))

def min_p(n1, n2):
    """Smallest attainable two-sided p of the exact test (depends on n only, never on outcomes)."""
    return 2 / math.comb(n1 + n2, n1)

def perm_p(a, b, rng):
    la, lb = [math.log(x) for x in a], [math.log(x) for x in b]; pool = la + lb; n, N = len(la), len(pool); T = sum(pool)
    st = lambda s: s / n - (T - s) / (N - n); obs = abs(st(sum(la))) - 1e-12
    if math.comb(N, n) <= EXACT_MAX:
        tot = hit = 0
        for c in itertools.combinations(pool, n):
            tot += 1; hit += abs(st(sum(c))) >= obs
        return hit / tot
    hit = 0
    for _ in range(NPERM):
        rng.shuffle(pool); hit += abs(st(sum(pool[:n]))) >= obs
    return (hit + 1) / (NPERM + 1)

def boot_ci(a, b, rng):
    r = sorted(_eff(rng.choices(a, k=len(a)), rng.choices(b, k=len(b))) for _ in range(NBOOT))
    return r[int(.025 * NBOOT)], r[int(.975 * NBOOT) - 1]

def verdicts(fam, seed=SEED):
    """fam: {(label, knob, workload): (knob_p99s, base_p99s)} -> list of result dicts (Holm per label)."""
    out = []
    for k in sorted(fam):
        a, b = fam[k]; rng = random.Random(f"{seed}|{'|'.join(k)}")
        r = {"key": k, "n": (len(a), len(b)), "ratio": None, "ci": None, "p": None, "p_holm": None, "m": None}
        if len(a) >= MIN_RUNS and len(b) >= MIN_RUNS:
            r["ratio"] = _eff(a, b); r["p"] = perm_p(a, b, rng); r["ci"] = boot_ci(a, b, rng)
        out.append(r)
    for lb in {r["key"][0] for r in out}:
        t = [r for r in out if r["key"][0] == lb and r["p"] is not None]
        for r in t:
            if min_p(*r["n"]) > ALPHA / len(t): r["power"] = False
        t2 = [r for r in t if r.get("power", True)]
        for r, q in zip(t2, holm([r["p"] for r in t2])): r["p_holm"] = q; r["m"] = len(t2)
    for r in out:
        if r["p"] is None: r["verdict"] = "NOT RUN" if not r["n"][0] else "INSUFFICIENT DATA"; continue
        if r.get("power") is False: r["verdict"] = "INSUFFICIENT POWER"; continue
        sig, x, (lo, hi) = r["p_holm"] < ALPHA, r["ratio"], r["ci"]
        if sig and x <= 1 - MARGIN and hi < 1: r["verdict"] = "BETTER"
        elif sig and x >= 1 + MARGIN and lo > 1: r["verdict"] = "WORSE"
        elif lo > 1 - MARGIN and hi < 1 + MARGIN: r["verdict"] = "NO PRACTICAL DIFFERENCE"
        elif sig and (hi < 1 or lo > 1): r["verdict"] = "SIGNIFICANT, BELOW MARGIN"
        else: r["verdict"] = "INCONCLUSIVE"
    return out

def hosts(files):
    """{file: name of the host-<i> folder it was collected into, "" when there is none}. Stops when two hosts could be mixed up."""
    at = {}
    for f in files:
        p = os.path.dirname(os.path.abspath(f))
        while p != os.path.dirname(p) and not re.fullmatch(r"host-\d+", os.path.basename(p)): p = os.path.dirname(p)
        at[f] = p if p != os.path.dirname(p) else ""
    dirs = sorted(set(at.values()))
    if len(dirs) > 1 and ("" in dirs or len({os.path.basename(d) for d in dirs}) < len(dirs)):
        sys.exit(f"error: cannot tell the hosts apart: give the files of one run, each inside its own host-<i> folder; got {', '.join(d or '(no host folder)' for d in dirs)}")
    return {f: os.path.basename(d) for f, d in at.items()}

def launched(run):
    """Names of the hosts launched, from the count that collect wrote in the run folder; none when there is no such file."""
    f = os.path.join(run, "hosts_launched")
    if not os.path.exists(f): return set()
    with open(f) as fh: n = fh.read().strip()
    if not re.fullmatch(r"[1-9][0-9]{0,5}", n): sys.exit(f"error: {f} is not a number of hosts")
    return {f"host-{i}" for i in range(int(n))}

def run_hosts(host):
    """From hosts(): (names of the hosts of the whole run, what is lost of the hosts given). The hosts are those given, every host-<i> and
    partial-host-<i> folder next to them, and those that were launched; for files under <run>/unpacked/ also those in <run>, where the
    collected tarballs are."""
    names, lost = set(host.values()), set()
    for f, h in host.items():
        p = os.path.dirname(os.path.abspath(f))
        if not h:
            for m in re.finditer(r"/partial-(host-\d+)(?=/)", p + "/"): lost.add("part of " + m[1]); names |= launched(p[:m.start()]) - {m[1]}
            continue
        while os.path.basename(p) != h: p = os.path.dirname(p)
        dirs = [os.path.dirname(p)]
        if os.path.basename(dirs[0]) == "unpacked":
            dirs.append(os.path.dirname(dirs[0]))
            for t in glob.glob(os.path.join(glob.escape(os.path.join(dirs[1], h)), "phase*.tgz")):
                name = os.path.basename(t)
                if not glob.glob(os.path.join(glob.escape(os.path.join(p, name[:-4])), "results", "*", "index.csv")): lost.add(f"{h} {name}")
        for d in dirs: names |= launched(d) | {m[1] for e in os.scandir(d) if e.is_dir() and (m := re.fullmatch(r"(?:partial-)?(host-\d+)", e.name))}
    return names, sorted(lost)

def host_order(names): return sorted(set(names), key=lambda h: int(h[5:] or 0))

ADDED = ("EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the "
         "pre-registration was frozen and is not part of it.")

EXPLICIT = "explicit contrasts from the trials file"

def round_name(trials, pairs=False):
    """For the titles: the trials file says which round it is."""
    d = os.path.basename(os.path.dirname(os.path.abspath(trials)))
    return d.replace("round", "round-").capitalize() if pairs or d == "comparison" or re.fullmatch(r"round\d+", d) else "Round-2"

def opt(a, k, d): return a[a.index(k) + 1] if k in a else d

def main(a):
    if a and a[-1] in {"--trials", "--workloads", "--out", "--labels", "--only-labels"}: sys.exit(f"error: {a[-1]} needs a value")
    tf = opt(a, "--trials", "configs/round2/trials"); out = opt(a, "--out", None)
    wls = opt(a, "--workloads", "spawn wake timer1ms echo64").split()
    only = opt(a, "--only-labels", None); only = set(only.split()) if only else None   # ROUND=next: one pass's label, its own trials file
    VAL = {"--trials", "--workloads", "--out", "--labels", "--only-labels"}; FLAG = {"--allow-mixed-commits", "--a7", "--a22", "--a25"}
    if "--a25" in a: use_a25()
    if {"--a22", "--a25"} & set(a): A7_TWIN.update(one="rt2", two="tokio")   # A22: the same columns, floors from its own two twins
    bad = [x for x in a if x.startswith("--") and x not in VAL | FLAG]
    if bad: sys.exit(f"error: unknown option(s) {' '.join(bad)}")
    skip = {a[i + 1] for i, x in enumerate(a) if x in VAL and i + 1 < len(a)}
    by_host, commits, sent = {}, {}, {}
    host = hosts([x for x in a if x.endswith(".csv") and x not in skip])
    for f in host:
        runs, seen = by_host.setdefault(host[f], ({}, {}))
        rd = csv.DictReader(open(f, newline=""))
        miss = [c for c in ("label", "trial", "workload", "rep", "p99_ns", "commit") if c not in (rd.fieldnames or [])]
        if miss: sys.exit(f"error: {f}: missing column(s) {', '.join(miss)}")
        for r in rd:
            if only is not None and r["label"] not in only: continue
            ln = rd.line_num
            try: x = float(r["p99_ns"])
            except (TypeError, ValueError): x = float("nan")
            if not (x > 0 and math.isfinite(x)): sys.exit(f"error: {f}:{ln}: p99_ns must be finite and > 0, got {r['p99_ns']!r}")
            k = (r["label"], r["trial"], r["workload"], r["rep"]); v = (x, r.get("file", ""), r["commit"])
            if k in seen:
                if seen[k][0] == v: continue
                sys.exit(f"error: duplicate run {k} with different data: {seen[k][1]} and {f}:{ln}")
            seen[k] = (v, f"{f}:{ln}"); commits.setdefault(r["label"], set()).add(r["commit"])
            runs.setdefault((r["label"], r["trial"], r["workload"]), []).append(x)
            if "--a22" in a and r["workload"].startswith("t2o-"): sent.setdefault(host[f], {}).setdefault(k[:3], []).append(number(raw(f, r), LAG))
    mixed = {lb: c for lb, c in commits.items() if len(c) > 1}
    if mixed and "--allow-mixed-commits" not in a: sys.exit(f"error: more than one commit inside a label: {mixed} (pass --allow-mixed-commits)")
    if "--a25" in a and len(every := set().union(*commits.values())) > 1: sys.exit(f"error: A25 has all trials and both passes from one commit, got {', '.join(sorted(every))}")
    lines = open(tf).read().splitlines(); only_in = scope(lines); act, nr = contrasts(lines); pairs = bool(explicit(lines)); name = round_name(tf, pairs)
    if "--a25" in a: a25_registered(lines, act, only_in, host)
    if only_in and "--a22" in a: sys.exit(f"error: {tf} has trials with a scope, which are trials of A25: give --a25")
    if out_of := sorted({k[1:3] for runs, _ in by_host.values() for k in runs if only_in.get(k[1], k[2]) != k[2]}): sys.exit(f"error: {out_of[0][0]} has runs in {out_of[0][1]}, and the trials file has it in {only_in[out_of[0][0]]} only")
    by_host = {h: by_host[h][0] for h in host_order(by_host)} or {"": {}}; found = {k[0] for runs in by_host.values() for k in runs}
    want = opt(a, "--labels", None); labels = sorted(set(want.split()) | found) if want else (sorted(found) or ["(none)"])
    for h, runs in by_host.items():
        for lb in labels:
            if want and not any(k[0] == lb for k in runs): print(f"warning: {h + ': ' if len(by_host) > 1 else ''}expected label {lb} has zero rows", file=sys.stderr)
    every, lost = run_hosts(host); left = host_order(every - set(by_host)); n = len(every)
    ext = a7_prepare(by_host, labels, act, wls, a7_groups(lines), not (left or lost), n, sent, only_in) if {"--a7", "--a22", "--a25"} & set(a) else {}
    both = a25_summary(ext, lines, wls, n, a25_short(host, by_host)) + a25_spin_p50(host) if RULES["a25"] and any(not x.endswith("-aa") for x, _ in act) else []
    ran = {k[1:] for runs in by_host.values() for k in runs}
    gone = f"; INCOMPLETE RUN, missing: {', '.join(left + lost)}" if left or lost else ""
    if n <= 1:
        L = report(by_host.popitem()[1], labels, act, nr, wls, pairs, *(ext.values() or [None]), lines, ran)
        if pairs: L[0] = f"# {name} verdicts: {EXPLICIT}"
        elif name not in ("Round-1", "Round-2"): L[0] = f"# {name} verdicts"
        if gone: L[:1] = [f"# {name} verdicts per host: 1 host, exploratory{gone}", "", "EXPLORATORY: part of the run is missing, so this is not the report that was planned before the run."]
        t = "\n".join(L + ([""] + both if both else [])) + "\n"
    else:
        t =(f"# {name} verdicts per host: {n} hosts, exploratory{gone}\n\n{ADDED}\n{EXPLICIT.capitalize() + '.' + chr(10) if pairs else ''}The error rate adds up: one label over {n} hosts is {n} families of {ALPHA}: up to {min(1, n * ALPHA):.2f}; "
             f"all {len(labels)} label(s): up to {min(1, n * len(labels) * ALPHA):.2f}. There is no combined verdict.\n")
        if left: t += f"Not given here: {', '.join(left)}.\n"
        if both: t += "\n" + "\n".join(both)
        for h, runs in by_host.items(): t += f"\n## {h or ', '.join(lost)}\n\n" + "\n".join(report(runs, labels, act, nr, wls, pairs, ext.get(h), lines, ran)[2:]) + "\n"
    print(t)
    if out:
        os.makedirs(out, exist_ok=True); open(out + "/VERDICTS.md", "w").write(t)

def family(runs, labels, act, wls, only={}):
    """only: scope(); a pair is in the family only where both its trials run."""
    return {(lb, kn, bs, w): (runs.get((lb, kn, w), []), runs.get((lb, bs, w), [])) for lb in labels for kn, bs in act for w in wls if only.get(kn, w) == w == only.get(bs, w)}

# --- Amendment A7 (docs/round3-registration.md): the noise floor, ties and host agreement. Only with --a7; without it nothing here runs. ---
A7_TWIN = {"one": "compio", "two": "smol"}                      # the A/A twin of each group: first in the alphabet (A7, "A/A twins")
A7_ONE = {"compio", "glommio", "monoio", "uring"}               # one thread (registration, groups point). uring never reaches a cell: round4_trials.pairs uses RUNTIMES only, and A7 puts raw io_uring in no group
A7_HEAD = ("A7 columns (docs/round3-registration.md, amendment A7): floor = max(r, 1/r, hi, 1/lo) of the same-run A/A twin of the group; "
           "beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); "
           "hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).")
A22_HEAD = ("A22 columns (docs/round3-registration.md, amendment A22, point 5): floor = the larger one of the two A/A twins, tokio and rt2, of this host, pass and workload, each max(r, 1/r, hi, 1/lo); "
            + A7_HEAD.split("group; ")[1])

# A22 point 3, tick to order only: a trial whose exchange sent its ticks late has no result. rt2_table.py uses the same functions.
LAG, LATE_NS = "t2o_send_lag_p99_ns", 10_000
A22_LATE = (" NO RESULT = the exchange sent the ticks of a trial of the pair late: the median over its runs of the p99 lateness is above 10 us, or a run did not record it (point 3). "
            "Such a pair has no verdict there and is not ranked; when the trial belongs to an A/A twin there is no floor, and no pair is ranked there.")

# A22 point 5, the additions of 2026-12-24. rt2 reads all that waits on a socket with one call and the five others read one message per call, so where
# messages wait a lead of rt2 can be its read buffer. In echo64 no message waits, but a read that comes back short tells rt2 that the socket is empty,
# and it saves the read that fails for tokio, smol and glommio. Per stage: the trial without read_ahead that has to be ranked too before a trial of rt2
# counts as ahead of another runtime; None: there is no such trial, so it never counts. tput_verdict.py and rt2_table.py use the same functions.
_BOTH = {"rt2-base": "rt2-noahead", "rt2-park": "rt2-park-noahead"}
VOUCHER = {"latency": _BOTH, "t2o": _BOTH, "tput": {"rt2-base": "rt2-noahead", "rt2-park": None}}
RULED = {"echo64": "latency", "t2o-steady": "t2o", "t2o-burst": "t2o", "echo64r": "tput", "echo4kr": "tput"}   # the workloads with the rule, and their stage
_READING = ("Reading: rt2-base and rt2-park read all that waits on a socket with one call (read_ahead, on by default); {} read one message "
            "per call in this harness. rt2-noahead is rt2-base without read_ahead")
_HOSTS = _READING.format("tokio, smol, glommio, monoio, compio and the plain loop (busypoll)") + ", and rt2-park-noahead is rt2-park without it."
A22_READING = {"latency": _HOSTS, "t2o": _HOSTS, "tput": _READING.format("tokio, smol, glommio, monoio and compio") + ". This stage has no parked rt2 without it."}
_RULE = "a lead of rt2-base over another runtime counts only if rt2-noahead is ranked over the same trial too, and "
_PARK = "a lead of rt2-park only if rt2-park-noahead is"
_CELL = " A lead that does not count says \"not ahead\" in the verdict column and in the last one."
A22_RULE = {"latency": " In echo64 no message waits behind another, but a read that comes back short tells rt2 that the socket is empty, and it saves the read that "
                       "fails for tokio, smol and glommio. So in echo64 " + _RULE + _PARK + "; spawn, wake and timer1ms read no socket and have no such rule (A22, point 5)." + _CELL,
            "t2o": " So " + _RULE + _PARK + " (A22, point 5)." + _CELL,
            "tput": " So " + _RULE + "rt2-park is never called ahead of another runtime here (A22, point 5)."}
NOT_AHEAD = "not ahead: "   # how every text of held_back begins

# A22 point 5, "Not given to the five" (2026-12-24): what a trial of another runtime lacks in this harness and rt2 has, so that a lead of rt2 over it cannot
# be claimed, whatever the figures say. (workloads, the trial or, with a dash at the end, every trial of that runtime, what it was not given). The page has
# the same rows, and tests/rt2_noahead_test.py compares the two.
NOT_GIVEN = ((("timer1ms",), "tokio-", "a timer that does not round (tokio rounds the deadline of a sleep up to the next whole millisecond of its driver's clock, and no trial of tokio has "
                                       "the harness's timerfd setting)"),
             (("spawn", "echo64", "echo64r", "echo4kr"), "smol-", "a LocalExecutor for the tasks it spawns (the child task in spawn, the echo server in echo64 and the connections in "
                                                                  "echo64r and echo4kr run on smol's own executor thread and not on the thread that spawns them)"),
             (("wake", "timer1ms", "echo64", "t2o-steady", "t2o-burst"), "smol-awake",
              "a way to stay awake that takes an event on every turn (with the harness's task smol polls the measured code once per 200 turns, so a socket, a timer or a wake that is "
              "ready waits up to 200 turns)"),
             (("spawn", "timer1ms", "echo64"), "compio-awake",
              "a way to stay awake other than the harness's task (with that task and event_interval 256 compio looks at sockets and timers once per 256 turns, and in spawn the p99 of its "
              "tuned setup was 4.17 and 4.23 us with the task against 0.26 us without it in the exploratory runs of A10; a wake from another thread it takes after every task)"))
# No bar, but said over every table of echo64: tokio's current_thread flavor, which no trial has, had the lowest p99 of tokio there in A10 (the figures are those of the page).
# Not for wake, where tokio's default and tuned setup, which are trials, had a lower p99 than current_thread.
CURRENT_THREAD = {"echo64": "4.53 and 4.61 us against 5.17 and 5.39"}
_CT = (" A lead of rt2 over tokio in {0} is a lead over tokio's multi-thread scheduler and is reported as that: no trial has its current_thread flavor, which had the lowest p99 "
       "of tokio in {0} in the exploratory runs of A10 ({1} for the setting of tokio-worker, two hosts).")

def not_given(a, b, workload):
    """Why a lead of a, a trial of rt2, over b in that workload cannot be claimed: the first row of NOT_GIVEN that names b there. "" when none does."""
    if not a.startswith("rt2-") or b.startswith("rt2-"): return ""
    for wls, who, what in RULES["rows"]:
        if workload in wls and (b.startswith(who) if who.endswith("-") else b == who): return f"{NOT_AHEAD}the lead over {b} cannot be claimed, because {b} was not given {what}"
    return ""

# --- Amendment A25: every rival at its best known setting, read over both passes. Only with --a25: all of --a22, with the lists below in place of its own. ---
# (workloads, trial, what it was not given): as NOT_GIVEN, a lead of rt2 over it cannot be claimed. The page has the same rows as these two lists, and tests/rt2_rivals_score_test.py compares them.
A25_NOT_GIVEN = ()   # none since the note of 2026-12-25 in A25: smol and compio have ways to stay awake that take events on every turn
# (workloads, runtime, why no trial of it stays awake there): no bar, but there rt2-base, which never sleeps, stands over sleeping trials only.
A25_ASLEEP = ((("spawn", "wake", "echo64"), "monoio", "it has no setting for it, and the harness's task runs on it for a timer workload only"),)
# The registered trials (A25, point 2), held here and not read from the trials file: a trial that is taken out of that file would otherwise go unmissed, and the others would read AHEAD without it.
A25_EVERYWHERE = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct", "tokio-ct-awake", "smol-pin", "smol-local", "smol-spin", "smol-spin-helper",
                  "glommio-final", "glommio-awake", "monoio-final", "compio-final", "compio-spin", "compio-spin-op", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead")
A25_TIMER = ("tokio-worker-tfd", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "monoio-awake")   # timer1ms only
A25_TWINS = ("tokio-base", "tokio-aa", "rt2-base", "rt2-aa")   # the A/A file, which gets no summary
A25_RUNS = 15   # of each trial in a test, a pass and a host
A25_HEAD = "Scored by amendment A25 (docs/round3-registration.md), which keeps the test, the floors and the read-ahead rule of A22 and has its own trials and lists. "
RULES = {"rows": NOT_GIVEN, "head": A22_HEAD, "a25": False}

def use_a25():
    RULES.update(rows=A25_NOT_GIVEN, head=A25_HEAD + A22_HEAD, a25=True)
    A22_READING["latency"] = _READING.format("tokio, smol, glommio, monoio and compio") + ", and rt2-park-noahead is rt2-park without it."   # no plain loop in this stage

def a25_not_given(wls):
    """The line over the tables: what cannot be claimed, and which runtimes have no trial that stays awake."""
    here = lambda ws: [w for w in ws if w in wls]
    bars = [f"{who} in {', '.join(here(ws))}: {what}" for ws, who, what in RULES["rows"] if here(ws)]
    rest = [f"{who} in {', '.join(here(ws))} ({why})" for ws, who, why in A25_ASLEEP if here(ws)]
    out = [f"a lead of rt2 over this trial cannot be claimed, {'; '.join(bars)}"] if bars else []
    if rest: out.append(f"no trial that stays awake, {'; '.join(rest)}. There rt2-base, which never sleeps, stands over sleeping trials only")
    return f"Not given: {'. Also: '.join(out)} (A25, point 4)." if out else ""

def a25_one_launch(files):
    """Exit 2 unless all files are of one launch (A25, point 5) and each is in the folder of its own host. files: {index.csv: host-<i>}. The host writes env.txt beside index.csv before its first run."""
    wrong, launches = [], set()
    for f, h in files.items():
        p = os.path.join(os.path.dirname(os.path.abspath(f)), "env.txt")
        if not os.path.exists(p): wrong.append(f"{h or f}: no env.txt beside its index.csv"); continue
        with open(p) as fh: env = dict(l.rstrip("\n").split("=", 1) for l in fh if "=" in l)
        if env.get("run_id"): launches.add(env["run_id"])
        else: wrong.append(f"{h or f}: its env.txt does not name its launch")
        if f"host-{env.get('host_index')}" != h: wrong.append(f"{h or f}: its env.txt has " + (f"host_index={env['host_index']}" if "host_index" in env else "no host_index"))
    if len(launches) > 1: wrong.append(f"the hosts are of {len(launches)} launches: {', '.join(sorted(launches))}")
    if wrong: print(f"error: {'; '.join(wrong)} (A25, point 5). No decision", file=sys.stderr); sys.exit(2)

def a25_registered(lines, act, only, files):
    """Exit 2, before any figure, unless the trials file and the records of every pass on every host have exactly the registered trials. The records of a pass are its rows and
    the order file that the sweep writes beside them before its first run: so a trial that was planned and has no good run is a failure (NO RESULT), and one that was never planned is refused."""
    def same(where, got, want):
        wrong = [f"{what} {', '.join(ts)}" for what, ts in (("without", sorted(set(want) - set(got))), ("not registered:", sorted(set(got) - set(want))), ("twice:", sorted({t for t in got if got.count(t) > 1}))) if ts]
        if wrong: print(f"error: {where} does not have the {len(want)} registered trials of A25 (point 2): {'; '.join(wrong)}. No decision", file=sys.stderr); sys.exit(2)
    every = (*A25_EVERYWHERE, *A25_TIMER); aa = bool(act) and all(x.endswith("-aa") for x, _ in act)
    same("the trials file", [l.split("|")[0] for l in map(str.strip, lines) if l and not l.startswith("#")], A25_TWINS if aa else every)
    if not aa and (off := sorted(set(only.items()) ^ {(t, "timer1ms") for t in A25_TIMER})):
        print(f"error: the '# only:' lines of the trials file are not those of A25 (point 2): {', '.join(sorted({t for t, _ in off}))}. No decision", file=sys.stderr); sys.exit(2)
    a25_one_launch(files); built = {}
    for f, h in files.items():
        had = {}
        with open(f, newline="") as fh:
            for r in csv.DictReader(fh): had.setdefault(r["label"], set()).add(r["trial"]); built.setdefault(h, set()).add(r.get("bin_sha256") or "")
        for lb, planned in a25_planned(f).items(): had.setdefault(lb, set()).update(t for t, _, _ in planned)
        for lb, names in sorted(had.items()): same(f"{f}, {lb},", sorted(names), every)
    if two := [f"{h} has records of {len(b)} binaries (bin_sha256 {', '.join(sorted(x[:12] or 'not given' for x in b))})" for h, b in built.items() if len(b) > 1]:
        print(f"error: A25 has all trials and both passes from one binary: {'; '.join(two)} (A25, point 1). No decision", file=sys.stderr); sys.exit(2)

def a25_planned(f):
    """{label: {(trial, workload, rep)}} from the lists of planned runs that the sweep wrote beside this index.csv."""
    out = {}
    for p in glob.glob(os.path.join(glob.escape(os.path.dirname(os.path.abspath(f))), "order-*-seed*.txt")):
        with open(p) as fh: runs = [l.strip().split("|") for l in fh if l.strip()]
        out.setdefault(re.fullmatch(r"order-(.+)-seed[^-]*\.txt", os.path.basename(p))[1], set()).update((r[0], r[-2], r[-1]) for r in runs)
    return out

def a25_short(files, by_host):
    """{(trial, workload): ["5 of 15 (host-1, quiet pass)", ...]}: every cell with fewer good runs than planned. A pass without its list of planned runs has the registered number."""
    out = {}
    for f, h in sorted(files.items(), key=lambda x: x[1]):
        lists = a25_planned(f)
        for lb, name in PASSES:
            if lb in lists: want = collections.Counter((t, w) for t, w, _ in lists[lb])
            else: want = {(t, w): A25_RUNS for x, t, w in by_host.get(h, {}) if x == lb}
            for (t, w), n in want.items():
                if (got := len(by_host.get(h, {}).get((lb, t, w), []))) < n: out.setdefault((t, w), []).append(f"{got} of {n} ({h}, {name} pass)")
    return out

def a25_spin_p50(files):
    """The p50 of every run of smol-spin in spawn and in wake, a line for each host and pass, or [] when there is none. It is for the reader and changes no outcome.
    A run can stand in the index of both phases, and is listed once."""
    seen, L = {}, []
    for f, h in files.items():
        with open(f, newline="") as fh:
            for r in csv.DictReader(fh):
                if r["trial"] == "smol-spin" and r["workload"] in SPIN_P50: seen.setdefault((r["workload"], h, r["label"]), set()).add((int(r["rep"]), float(r["p50_ns"])))
    for w, why in SPIN_P50.items():
        if here := {h for x, h, _ in seen if x == w}:
            L += [f"### smol-spin in {w}: the p50 of every run, in ns", "", f"{why} No outcome uses this list.", "",
                  *(f"- {h or 'this host'}, {name} pass: " + ", ".join(f"{p50:g} (round {rep})" for rep, p50 in sorted(seen[w, h, lb])) for h in host_order(here) for lb, name in PASSES if (w, h, lb) in seen), ""]
    return L

SPIN_P50 = {"spawn": "When the measured core stands still for some 10 ms, smol's helper thread can take over the events until the end of the run. The p50 is then far lower than in the other runs.",
            "wake": "The same can happen here."}
PASSES = (("aws-unpinned", "ordinary"), ("aws-pinned", "quiet"))
RIVALS = ("tokio", "smol", "glommio", "monoio", "compio")
OUTCOMES = ("BEHIND", "NO RESULT", "LEVEL", "AHEAD")   # over several passes, trials or runtimes the first one that occurs is the outcome

def worst(states): return min(states, key=OUTCOMES.index)

def a25_pass(ext, key, nhosts):
    """(outcome, reading in words) of one pair in one pass. ext: a7_prepare. A figure that is missing anywhere is NO RESULT, whatever the reading over the hosts says."""
    says = next(iter(ext.values()))["hosts"].get(key) if ext else None
    if says is None: return "NO RESULT", "the pair is not in the report"
    if gone := [f"{h or 'this host'} {r['verdict']}" for h, e in ext.items() for r in e["res"] if r["key"] == key and (r["ratio"] is None or r["p_holm"] is None)]: return "NO RESULT", ", ".join(gone)
    if none := [h or "this host" for h, e in ext.items() if e["cells"][key][2] == "no rank"]: return "NO RESULT", f"no floor or a failed A/A pair on {', '.join(none)}"
    if nhosts != 3 or says in ("no rank", "incomplete run", "fewer than 3 hosts"): return "NO RESULT", says if nhosts == 3 else f"{nhosts} host(s) and not 3"
    if says in ("ranked BETTER", "ranked WORSE"): return ("AHEAD" if says == "ranked BETTER" else "BEHIND"), says
    if says.startswith(NOT_AHEAD):
        lb, a, b, w = key; open_ = not_given(a, b, w) or a25_pass(ext, (lb, VOUCHER[RULED[w]][a], b, w), nhosts)[0] == "NO RESULT"
        return ("NO RESULT" if open_ else "LEVEL"), says[len(NOT_AHEAD):]
    return "LEVEL", says

def a25_summary(ext, lines, wls, nhosts, short={}):
    """The lines of the summary over both passes. The trials it asks for are those of the trials file, so a pair that was left out is NO RESULT and does not go unseen.
    short: a25_short. A row names the trials with too few runs that its outcome depends on: its own two sides, the read-ahead twin and the twins of the noise floor. It changes no outcome."""
    names = [l.split("|")[0] for l in map(str.strip, lines) if l and not l.startswith("#")]; only = scope(lines)
    awake = {t: who.startswith("always") for t, _, who in (l.strip()[len("# awake: "):].partition("|") for l in lines if l.startswith("# awake: "))}
    if silent := [t for t in names if t not in awake]: sys.exit(f"error: no awake line for {', '.join(silent)}")
    L = ["## Both passes: rt2 against each runtime (A25, point 3)", "",
         "AHEAD = ranked BETTER on all three hosts in both passes over every trial of the runtime in that test. BEHIND = ranked WORSE over one of them in at least one pass. "
         "NO RESULT = a host, pass, cell, pair or floor is missing, or a lead cannot be claimed. LEVEL = all the rest. BEHIND comes before NO RESULT, and that before LEVEL. "
         "rt2-base is asked against every trial, rt2-park against the tuned ones that may sleep (it is in no pair with tokio's default, as in A22). The ratios are those of the p99 over the hosts, lowest to highest."]
    for ours in ("rt2-base", "rt2-park"):
        L += ["", f"### {ours}", "", "| test | runtime | outcome | why |", "|---|---|---|---|"]
        for w in wls:
            by, thin = {}, ""
            for rt in RIVALS:
                rivals = [t for t in names if t.startswith(rt + "-") and not t.endswith("-aa") and only.get(t, w) == w and (ours == "rt2-base" or not (awake[t] or t.endswith("-base")))]
                states, held, top = [], [], (0, "")
                for t in rivals:
                    each = []
                    for lb, name in PASSES:
                        k = (lb, ours, t, w); state, says = a25_pass(ext, k, nhosts); each.append((state, name, says))
                        x = [r["ratio"] for e in ext.values() for r in e["res"] if r["key"] == k and r["ratio"] is not None]
                        if x: each[-1] += (f"{min(x):.3f} to {max(x):.3f}, ",); top = max(top, (max(x), t))
                    states.append(worst(e[0] for e in each))
                    if states[-1] != "AHEAD": held.append(f"{t}: " + ", ".join(f"{name} pass {state} ({''.join(x)}{says})" for state, name, says, *x in each))
                by[rt] = worst(states) if states else "NO RESULT"
                why = "; ".join(held) if held else f"ahead of {', '.join(rivals)}; the highest ratio is {top[0]:.3f} ({top[1]})" if states else "it has no trial here"
                if by[rt] == "AHEAD" and ours == "rt2-base" and not any(awake[t] for t in rivals): why += "; no trial of it stays awake, so this lead costs a core that they do not spend"
                used = dict.fromkeys((ours, *rivals, VOUCHER[RULED[w]].get(ours) if w in RULED else "", *A25_TWINS))
                if few := [f"{t} {_and(short[t, w])}" for t in used if (t, w) in short]: why += f"; fewer good runs than planned: {', '.join(few)}"; thin = "; some of their trials have fewer good runs than planned, see the rows above"
                L.append(f"| {w} | {rt} | {by[rt]} | {why} |")
            every = worst(by.values()); L.append(f"| {w} | all five | {every} | {'ahead of each of them' if every == 'AHEAD' else ', '.join(f'{rt} {s}' for rt, s in by.items() if s != 'AHEAD')}{thin} |")
    return L + [""]

def a22_not_given(wls):
    """The line over the tables of these workloads, "" when no row of NOT_GIVEN names one of them. In echo64 it ends with the sentence on tokio's current_thread."""
    if RULES["a25"]: return a25_not_given(wls)
    rows = [f"{'every trial of ' + who[:-1] if who.endswith('-') else who} in {', '.join(here)}: {what}" for ws, who, what in NOT_GIVEN if (here := [w for w in ws if w in wls])]
    return ("Not given: a lead of rt2 over one of these trials cannot be claimed, because the trial was not given something that rt2 has: "
            + "; ".join(rows) + " (A22, point 5)." + "".join(_CT.format(w, CURRENT_THREAD[w]) for w in wls if w in CURRENT_THREAD)) if rows else ""

def a22_stage(wls):
    """The stage of the two with hosts of their own whose rule covers one of these workloads, "" when none does."""
    return next((RULED[w] for w in wls if RULED.get(w) in ("latency", "t2o")), "")

def ruled(a, b, workload):
    """True when a lead of a over b in that workload does not count by itself."""
    return bool(not_given(a, b, workload)) or (workload in RULED and a in VOUCHER[RULED[workload]] and not b.startswith("rt2-"))

def held_back(a, b, workload, ranked, undecided):
    """Why a lead of a over b does not count, "" when it does. ranked: the trial that vouches for a is ranked over b by the rule of the stage.
    undecided: why that is not known, one text a host. A trial that was not given what rt2 has comes first: no trial of rt2 vouches for that."""
    if why := not_given(a, b, workload): return why
    twin = VOUCHER[RULED[workload]][a]
    if not twin: return f"{NOT_AHEAD}the lead over {b} cannot be told from the read buffer, because {a} reads ahead and this stage has no parked rt2 without it"
    if undecided: return f"{NOT_AHEAD}the lead cannot be told from the read buffer, because {twin} over {b} is not decided: {'; '.join(undecided)}"
    return "" if ranked else f"{NOT_AHEAD}the lead cannot be told from the read buffer, because {twin} is not ranked over {b}"

def _and(names): return names[0] if len(names) == 1 else f"{', '.join(names[:-1])} and {names[-1]}"

def a22_pinned(pairs, lines):
    """The line about the pin, from the settings in the trials file (lines): the trials of rt2 that are pinned, and every trial of another runtime that
    one of them is paired with and that is not. "" when there is no such pair. Not for throughput, where the harness puts every server on core 3."""
    env = {f[0]: "|".join(f[3:]) for f in (l.strip().split("|") for l in lines if l.strip() and not l.startswith("#"))}
    pin = lambda t: bool(re.search(r'"pin_core":|_PIN_CORE=', env.get(t, "")))
    loose = [(a, b) for a, b in pairs if a.startswith("rt2-") and not b.startswith("rt2-") and pin(a) and not pin(b)]
    if not loose: return ""
    ours, theirs = (list(dict.fromkeys(x)) for x in zip(*loose))
    return (f"Pinning: {_and(ours)} {'are' if len(ours) > 1 else 'is'} pinned to core 3; of the trials {'they are' if len(ours) > 1 else 'it is'} paired with, "
            f"{_and(theirs)} {'are' if len(theirs) > 1 else 'is'} not pinned to a core by {'their' if len(theirs) > 1 else 'its'} settings.")

def raw(index, row):
    """The raw record of one run, or {} when it cannot be read."""
    try:
        with open(os.path.join(os.path.dirname(index), *row["file"].split("/")[-4:])) as f: d = json.load(f)   # <label>/<trial>/<workload>/rep<n>.json beside the index
    except (OSError, ValueError): return {}
    return d if isinstance(d, dict) else {}

def number(d, k): return d[k] if type(d.get(k)) in (int, float) and d[k] >= 0 else None

def no_result(late):
    """Why a trial has no result, "" when it has one. late: the p99 lateness of each of its runs in ns, None where it was not recorded."""
    if None in late: return "lateness not recorded"
    return "ticks sent late" if late and statistics.median(late) > LATE_NS else ""

def a7_groups(lines):
    """{trial name: 'one' | 'two'}. A tokio trial follows its flavor; smol is always in the second group."""
    out = {}
    for l in map(str.strip, lines):
        if not l or l.startswith("#"): continue
        f = l.split("|"); rt = f[0].partition("-")[0]
        if A7_TWIN["one"] == "rt2": out[f[0]] = "one" if rt == "rt2" else "two"; continue
        out[f[0]] = "one" if rt in A7_ONE or (rt == "tokio" and "current_thread" in "|".join(f[3:])) else "two"
    return out

def a7_floors(runs, labels, wls, late):
    """{(label, group, workload): (floor or None, twin failed)} from the twins in this host's own runs; scored as report-aa scores them."""
    fam = {(lb, f"{s}-aa", f"{s}-base", w): (runs.get((lb, f"{s}-aa", w), []), runs.get((lb, f"{s}-base", w), [])) for lb in labels for s in A7_TWIN.values() for w in wls}
    out = {}
    for r in verdicts(fam):
        lb, kn, bs, w = r["key"]; g = "one" if kn.startswith(A7_TWIN["one"]) else "two"
        x, ci, bad = r["ratio"], r["ci"], r["verdict"] in ("BETTER", "WORSE")
        if (lb, kn, w) in late or (lb, bs, w) in late: out[lb, g, w] = (None, False)
        elif x is None or x == 0 or ci is None or ci[0] == 0: out[lb, g, w] = (None, bad)
        else: out[lb, g, w] = (max(x, 1 / x, ci[1], 1 / ci[0]), bad)
    return out

def a7_cells(r, grp, floors):
    """(floor, beyond, tie) cells of one result of one host."""
    lb, kn, bs, w = r["key"]
    for t in (kn, bs):
        if t not in grp: sys.exit(f"error: --a7: {t} is in no group of the trials file")
    if kn.endswith("-aa") and bs == kn[:-3] + "-base":
        fl, bad = floors[lb, grp[kn], w]
        return ("-" if fl is None else f"{fl:.3f}"), "-", ("no floor" if fl is None else "A/A failed" if bad else "A/A stable")
    # A22 point 5: the larger of the two twins for every pair, also for a pair of rt2 with itself
    fs = [floors[lb, g, w] for g in (A7_TWIN if A7_TWIN["one"] == "rt2" else sorted({grp[kn], grp[bs]}))]
    if any(f is None for f, _ in fs): return "-", "-", "no rank"
    fl = max(f for f, _ in fs)
    if any(floors[lb, g, w][1] for g in A7_TWIN): return f"{fl:.3f}", "-", "no rank"
    if r["verdict"].startswith("NO RESULT"): return f"{fl:.3f}", "-", "no rank"
    if r["ratio"] is None: return f"{fl:.3f}", "-", "-"
    if r["ratio"] == 0: return f"{fl:.3f}", "-", "no rank"
    out = max(r["ratio"], 1 / r["ratio"]) > fl
    return f"{fl:.3f}", "yes" if out else "no", "-" if out else "tie"

def a7_hosts(parts, whole, nhosts):
    """The reading of one pair over all hosts. parts: [(verdict, tie cell)] per host; whole: False when a host of the run is missing.
    nhosts: len(every), the hosts of the run. Ranked only when that is 3 and all 3 agree."""
    if not whole: return "incomplete run"
    if any(t == "no rank" for _, t in parts): return "no rank"
    kind = [("tie" if t == "tie" or v == "NO PRACTICAL DIFFERENCE" else v if v in ("BETTER", "WORSE") else "-") for v, t in parts]; n = len(kind)
    if kind.count("tie") == n: return "tie"
    for v in ("BETTER", "WORSE"):
        if kind.count(v) == n == 3 and nhosts == 3: return f"ranked {v}"
    if nhosts < 3 and any(kind.count(v) == n for v in ("BETTER", "WORSE")): return "fewer than 3 hosts"
    if any(2 <= kind.count(v) < n for v in ("BETTER", "WORSE")): return "hosts disagree"
    return "not separated"

def a7_prepare(by_host, labels, act, wls, grp, whole, nhosts, sent, only={}):
    """{host: {"res": verdicts, "cells": {key: (floor, beyond, tie)}, "hosts": {key: reading over all hosts}}}, each host scored once.
    sent: {host: {(label, trial, workload): [lateness per run]}}, tick to order only. A pair without a result stays in the Holm family (A22 point 5: over all pairs)."""
    out = {}
    for h, runs in by_host.items():
        late = {k: why for k, v in sent.get(h, {}).items() if (why := no_result(v))}
        res = verdicts(family(runs, labels, act, wls, only)); fl = a7_floors(runs, labels, wls, late)
        for r in res:
            lb, kn, bs, w = r["key"]
            if why := [f"{t}, {late[lb, t, w]}" for t in (kn, bs) if (lb, t, w) in late]: r.update(ratio=None, ci=None, p=None, p_holm=None, verdict="NO RESULT: " + "; ".join(why))
        out[h] = {"res": res, "cells": {r["key"]: a7_cells(r, grp, fl) for r in res}, "hosts": {}}
    for h in out:
        for k in out[h]["cells"]:
            if k[1].endswith("-aa") and k[2] == k[1][:-3] + "-base":
                bad = [x for x in out if out[x]["cells"][k][2] == "A/A failed"]
                out[h]["hosts"][k] = f"A/A failed on {len(bad)} of {len(out)} host(s)" if bad else "no rank" if any(r["key"] == k and r["verdict"].startswith("NO RESULT") for x in out for r in out[x]["res"]) else "A/A stable"
            else: out[h]["hosts"][k] = a7_hosts([(next(r["verdict"] for r in out[x]["res"] if r["key"] == k), out[x]["cells"][k][2]) for x in out], whole, nhosts)
    if A7_TWIN["one"] == "rt2":
        for h in out: a22_hold_back(out, out[h]["hosts"])
    return out

def a22_hold_back(out, reading):
    """Take the rank from every pair in reading, {key: reading over all hosts}, whose lead cannot be claimed (NOT_GIVEN) or the trial without read_ahead does not have too."""
    for (lb, a, b, w), says in reading.items():
        if says != "ranked BETTER" or not ruled(a, b, w): continue
        if why := not_given(a, b, w): reading[lb, a, b, w] = why; continue
        k = (lb, VOUCHER[RULED[w]][a], b, w); undecided = [] if k in reading else ["the pair is not in the trials file"]
        undecided += [f"{h or 'this host'} {r['verdict']}" for h in out for r in out[h]["res"] if r["key"] == k and (r["ratio"] is None or r["p_holm"] is None)]
        reading[lb, a, b, w] = held_back(a, b, w, reading.get(k) == says, undecided) or says

def uneven(counts):
    """(runs of the fullest cell, the cells with fewer as text, "" when there is none). counts: {(trial, workload): runs}, 0 for a cell that has none."""
    most, by = max(counts.values(), default=0), {}
    for (t, w), n in counts.items(): by.setdefault(w, {})[t] = n
    return most, "; ".join(f"{w}: " + (", ".join(f"{t} {n}" for t, n in ts.items() if n < most) if any(ts.values()) else "no runs") for w, ts in by.items() if min(ts.values()) < most)

def warnings(res, twins, ran):
    """The lines for each label on cells that have fewer runs than its fullest one. res: verdicts(). twins: {(label, trial, workload): runs} of the noise floor (A7).
    ran: every (trial, workload) with a run anywhere in the input. Not in it: a trial that ran in other workloads, or a workload where no trial ran. Such a cell may never
    have been planned, so it is named apart. A trial that ran nowhere counts as missing, since the trials file has it."""
    out, count, trials, wls = [], {}, {t for t, _ in ran}, {w for _, w in ran}
    for r in res:
        lb, kn, bs, w = r["key"]; count.setdefault(lb, {}).update({(kn, w): r["n"][0], (bs, w): r["n"][1]})
    for (lb, t, w), n in twins.items(): count.setdefault(lb, {})[t, w] = n
    for lb, cells in count.items() if ran else ():
        nowhere = {}
        for t, w in cells:
            if (t, w) not in ran and (t in trials or w not in wls): nowhere.setdefault(w, []).append(t)
        most, short = uneven({(t, w): n for (t, w), n in cells.items() if t not in nowhere.get(w, ())}); mine = [r for r in res if r["key"][0] == lb]; m = sum(r["m"] is not None for r in mine)
        holm = f" Holm is over {m} of {len(mine)} pairs." if m < len(mine) else ""
        if not any(cells.values()): out.append(f"WARNING: {lb}: no runs here, and there are some elsewhere in the input."); continue
        if short: out.append(f"WARNING: {lb}: fewer runs than the fullest cell, which has {most}. {short}. The missing runs may be the slow ones, so a verdict that rests on such a cell can be "
                             "too good or too bad for its trial." + holm)
        if nowhere: out.append(f"Not checked, whether runs of {lb} are missing: no host has one of " + "; ".join(f"{w}: {', '.join(ts) if w in wls else 'every trial'}" for w, ts in nowhere.items())
                               + ". The input does not say whether these cells were never planned or lost all their runs, which could be the slow ones." + ("" if short else holm))
    return out

def report(runs, labels, act, nr, wls, pairs=False, a7=None, lines=None, ran=()):
    """The lines of one family set: the whole input, or one host of it. a7: this host's part of a7_prepare, or None. lines: the trials file, for the line about the pin (A22).
    ran: as in warnings()."""
    fam = family(runs, labels, act, wls, scope(lines or ()))
    L = ["# Round-2 confirmatory verdicts (pre-registered: docs/round2-preregistration.md)", "",
         f"Metric p99 per run; {EXPLICIT + ', the knob column against the base column' if pairs else 'each knob vs its own runtime base'}; margin {int(MARGIN*100)}%; Holm alpha {ALPHA} per label; seed {SEED}.", "",
         "| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |" + (" floor | beyond | tie | hosts |" if a7 else ""),
         "|---|---|---|---|---|---|---|---|---|" + ("---|---|---|---|" if a7 else "")]
    if a7:
        L[4:4] = [RULES["head"] + (A22_LATE if any(w.startswith("t2o-") for w in wls) else "") if A7_TWIN["one"] == "rt2" else A7_HEAD, ""]
        if A7_TWIN["one"] == "rt2":
            st = a22_stage(wls); notes = (A22_READING[st] + A22_RULE[st] if st else "", a22_pinned(act, lines or ()), a22_not_given(wls))
            L[6:6] = [x for note in notes if note for x in (note, "")]
    res = a7["res"] if a7 else verdicts(fam)
    twins = {(lb, f"{s}-{x}", w): len(runs.get((lb, f"{s}-{x}", w), [])) for lb in labels for s in A7_TWIN.values() for x in ("base", "aa") for w in wls} if a7 else {}
    L[-2:-2] = [x for line in warnings(res, twins, ran) for x in (line, "")]   # over the head of the table
    more = lambda k: " " + " | ".join((*a7["cells"][k], a7["hosts"][k])) + " |" if a7 else ""
    for r in res:
        lb, kn, bs, w = r["key"]
        if a7 and a7["hosts"][r["key"]].startswith(NOT_AHEAD): r = r | {"verdict": f"{r['verdict']}, not ahead (last column)"}   # one cell copied alone must not read as a lead
        if r["ratio"] is None or r["p_holm"] is None:
            L.append(f"| {lb} | {kn} | {bs} | {w} | {r['n'][0]}/{r['n'][1]} | - | - | - | {r['verdict']} |" + more(r["key"])); continue
        L.append(f"| {lb} | {kn} | {bs} | {w} | {r['n'][0]}/{r['n'][1]} | {r['ratio']:.3f} [{r['ci'][0]:.3f}, {r['ci'][1]:.3f}] | {r['p']:.4f} | {r['p_holm']:.4f} ({r['m']}) | {r['verdict']} |" + more(r["key"]))
    for lb in labels:
        for kn, bs in nr:
            for w in wls: L.append(f"| {lb} | {kn} | {bs} | {w} | 0/0 | - | - | - | NOT RUN |" + (" - | - | - | - |" if a7 else ""))
    if not runs: L += ["", "No measured rows: every cell is a PLACEHOLDER until measured."]
    return L

if __name__ == "__main__": main(sys.argv[1:])

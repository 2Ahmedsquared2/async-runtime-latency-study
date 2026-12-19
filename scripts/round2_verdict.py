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
hosts_launched in the run folder. A run collected before that file existed has no such record, and there it cannot be seen."""
import csv, glob, itertools, math, os, random, re, statistics, sys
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
    VAL = {"--trials", "--workloads", "--out", "--labels", "--only-labels"}; FLAG = {"--allow-mixed-commits"}
    bad = [x for x in a if x.startswith("--") and x not in VAL | FLAG]
    if bad: sys.exit(f"error: unknown option(s) {' '.join(bad)}")
    skip = {a[i + 1] for i, x in enumerate(a) if x in VAL and i + 1 < len(a)}
    by_host, commits = {}, {}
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
    mixed = {lb: c for lb, c in commits.items() if len(c) > 1}
    if mixed and "--allow-mixed-commits" not in a: sys.exit(f"error: more than one commit inside a label: {mixed} (pass --allow-mixed-commits)")
    lines = open(tf).read().splitlines(); act, nr = contrasts(lines); pairs = bool(explicit(lines)); name = round_name(tf, pairs)
    by_host = {h: by_host[h][0] for h in host_order(by_host)} or {"": {}}; found = {k[0] for runs in by_host.values() for k in runs}
    want = opt(a, "--labels", None); labels = sorted(set(want.split()) | found) if want else (sorted(found) or ["(none)"])
    for h, runs in by_host.items():
        for lb in labels:
            if want and not any(k[0] == lb for k in runs): print(f"warning: {h + ': ' if len(by_host) > 1 else ''}expected label {lb} has zero rows", file=sys.stderr)
    every, lost = run_hosts(host); left = host_order(every - set(by_host)); n = len(every)
    gone = f"; INCOMPLETE RUN, missing: {', '.join(left + lost)}" if left or lost else ""
    if n <= 1:
        L = report(by_host.popitem()[1], labels, act, nr, wls, pairs)
        if pairs: L[0] = f"# {name} verdicts: {EXPLICIT}"
        elif name not in ("Round-1", "Round-2"): L[0] = f"# {name} verdicts"
        if gone: L[:1] = [f"# {name} verdicts per host: 1 host, exploratory{gone}", "", "EXPLORATORY: part of the run is missing, so this is not the report that was planned before the run."]
        t = "\n".join(L) + "\n"
    else:
        t =(f"# {name} verdicts per host: {n} hosts, exploratory{gone}\n\n{ADDED}\n{EXPLICIT.capitalize() + '.' + chr(10) if pairs else ''}The error rate adds up: one label over {n} hosts is {n} families of {ALPHA}: up to {min(1, n * ALPHA):.2f}; "
             f"all {len(labels)} label(s): up to {min(1, n * len(labels) * ALPHA):.2f}. There is no combined verdict.\n")
        if left: t += f"Not given here: {', '.join(left)}.\n"
        for h, runs in by_host.items(): t += f"\n## {h or ', '.join(lost)}\n\n" + "\n".join(report(runs, labels, act, nr, wls, pairs)[2:]) + "\n"
    print(t)
    if out:
        os.makedirs(out, exist_ok=True); open(out + "/VERDICTS.md", "w").write(t)

def report(runs, labels, act, nr, wls, pairs=False):
    """The lines of one family set: the whole input, or one host of it."""
    fam = {(lb, kn, bs, w): (runs.get((lb, kn, w), []), runs.get((lb, bs, w), [])) for lb in labels for kn, bs in act for w in wls}
    L = ["# Round-2 confirmatory verdicts (pre-registered: docs/round2-preregistration.md)", "",
         f"Metric p99 per run; {EXPLICIT + ', the knob column against the base column' if pairs else 'each knob vs its own runtime base'}; margin {int(MARGIN*100)}%; Holm alpha {ALPHA} per label; seed {SEED}.", "",
         "| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |", "|---|---|---|---|---|---|---|---|---|"]
    for r in verdicts(fam):
        lb, kn, bs, w = r["key"]
        if r["ratio"] is None or r["p_holm"] is None:
            L.append(f"| {lb} | {kn} | {bs} | {w} | {r['n'][0]}/{r['n'][1]} | - | - | - | {r['verdict']} |"); continue
        L.append(f"| {lb} | {kn} | {bs} | {w} | {r['n'][0]}/{r['n'][1]} | {r['ratio']:.3f} [{r['ci'][0]:.3f}, {r['ci'][1]:.3f}] | {r['p']:.4f} | {r['p_holm']:.4f} ({r['m']}) | {r['verdict']} |")
    for lb in labels:
        for kn, bs in nr:
            for w in wls: L.append(f"| {lb} | {kn} | {bs} | {w} | 0/0 | - | - | - | NOT RUN |")
    if not runs: L += ["", "No measured rows: every cell is a PLACEHOLDER until measured."]
    return L

if __name__ == "__main__": main(sys.argv[1:])

#!/usr/bin/env python3
"""Round 3's trials file, from the verdict reports of rounds 1 and 2. The rule is "Which settings go on to round 3" in
docs/round2-second-run.md, made exact in docs/round3-registration.md; it picks what is tried next and is not a result.
Usage: round3_trials.py make --round1-report R1 --round1-trials F1 --round2-report R2 --round2-trials F2 --out FILE
                             [--decisions FILE.md]
       round3_trials.py check FILE     (a trials file of round 3, round 4 or the comparison; exit 0, or the reason on stderr)
make writes, for each runtime with a setting that goes on: <rt>-base, <rt>-all (every such setting in one line) and, with two or more,
one <rt>-all-no-<trial> per setting, plus one "# contrast: A|B" line per comparison round2_verdict.py has to make.
It reads the Markdown tables of VERDICTS.md. Every knob of the trials file must have its row on both hosts, or nothing is written.
A setting is what a trial changes against its runtime's base: keys of ARL_KNOBS, other variables, the binary. It is never split.
Exit 2 and no trials file: a report that is not complete for its round (two hosts, every pass, the four workloads, every trial).
Of two values of one setting, and of two settings that cannot be combined (also configs/round3/incompatible), the rule in
docs/round3-registration.md keeps one and the file names the other with the reason. Nothing is dropped by hand."""
import argparse, collections, datetime, hashlib, itertools, json, math, os, re, subprocess, sys
import round2_verdict as v
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KNOWN = [os.path.join(ROOT, "configs", r) for r in ("round1/screening.trials", "round2/trials")]
INCOMPATIBLE = os.path.join(ROOT, "configs", "round3", "incompatible")
BINARIES = ("target/release/async-runtime-latency", "target/release-mimalloc/async-runtime-latency")
TIE = ("Of two values of one setting, and of two settings that cannot be combined, one stays: the one BETTER on both hosts in the most cells; on a tie the "
       "one whose highest p99 ratio over those cells and both hosts is lower; on an exact tie the name that comes first in the alphabet.")
READINGS = ("Fixed in docs/round3-registration.md before any result was read: the same change under two trial names is one knob, judged on round 2, also when "
            "it has no run there; settings judged on different rounds are compared on the cells of the unpinned pass only, also in a tie.")
UNPINNED = "aws-unpinned"                                        # the pass that rounds 1 and 2 both have
LABELS = {"round 1": {UNPINNED}, "round 2": {UNPINNED, "aws-pinned"}}; WORKLOADS = ("spawn", "wake", "timer1ms", "echo64"); HOSTS = {"host-0", "host-1"}
Trial = collections.namedtuple("Trial", "name rt flat raw")     # flat: {("binary"|"knob"|"env", key): value as text}

class Fate:
    def __init__(self, word, why, judged=""): self.word, self.why, self.judged = word, why, judged

def die(why): print(f"error: {why}", file=sys.stderr); sys.exit(2)

def parse(text, where):
    """{name: Trial} of the active lines."""
    out = {}
    for l in text.split("\n"):                                       # lines as knob_sweep.sh and the launcher read them
        if "\r" in l: die(f"{where}: a carriage return, which ends a line for some readers and not for knob_sweep.sh: {l!r}")
        if l[:1].isspace(): die(f"{where}: a line that begins with a space, which would not be read as a comment or an empty line everywhere: {l!r}")
        if not l or l.startswith("#"): continue
        if not re.fullmatch(r"[ -~]+", l): die(f"{where}: a character that is not plain ASCII: {l!r}")
        f = l.split("|")
        if len(f) != 4: die(f"{where}: not 4 fields (name|binary|runtime|env): {l}")
        name, binary, rt, env = f; flat = {("binary", ""): binary}
        if not re.fullmatch(r"[A-Za-z0-9-]+", name) or not binary or not rt: die(f"{where}: bad name, binary or runtime: {l}")
        if name in out: die(f"{where}: {name} is given twice")
        for e in filter(None, env.split(";")):
            k, eq, x = e.partition("=")
            if not eq or not re.fullmatch(r"[A-Z][A-Z0-9_]*", k) or ("env", k) in flat: die(f"{where}: {name}: bad or repeated variable: {e}")
            flat["env", k] = x
        if ("env", "ARL_KNOBS") in flat:
            try: knobs = json.loads(flat["env", "ARL_KNOBS"])
            except ValueError: knobs = None
            if not isinstance(knobs, dict): die(f"{where}: {name}: ARL_KNOBS is not a JSON object")
            flat["env", "ARL_KNOBS"] = ""; flat.update({("knob", k): json.dumps(x, sort_keys=True) for k, x in knobs.items()})
        out[name] = Trial(name, rt, flat, l)
    return out

def read(path):
    with open(path, newline="") as fh: return fh.read()              # a carriage return stays one, so parse() sees it

def known(files):
    """The trials of the rounds already run, in order. One name means one line in all of them."""
    out = {}
    for f in files:
        for n, t in parse(read(f), f).items():
            if out.setdefault(n, t).raw != t.raw: die(f"{n} is not the same trial in {' and '.join(files)}")
    return out

def bases(trials, where):
    out = {}
    for t in trials.values():
        if t.name.endswith("-base"):
            if t.rt in out: die(f"{where}: runtime {t.rt} has two -base trials")
            out[t.rt] = t
    for t in trials.values():
        if t.rt not in out: die(f"{where}: {t.name}: runtime {t.rt} has no -base trial")
    return out

def changes(t, base): return {k: t.flat.get(k) for k in (*t.flat, *base.flat) if t.flat.get(k) != base.flat.get(k)}

def settings(trials):
    b = bases(trials, "rounds 1 and 2"); return {n: changes(t, b[t.rt]) for n, t in trials.items() if t is not b[t.rt]}

def holds(big, small): return small.items() <= big.items()

def incompatible(trials):
    out = []
    for l in map(str.strip, read(INCOMPATIBLE).splitlines()):
        if not l or l.startswith("#"): continue
        f = l.split("|", 3)
        if len(f) != 4 or not f[3]: die(f"{INCOMPATIBLE}: not runtime|trial A|trial B|reason: {l}")
        for n in f[1:3]:
            if n not in trials or trials[n].rt != f[0]: die(f"{INCOMPATIBLE}: {n} is not a trial of {f[0]} in rounds 1 and 2")
        out.append((f[1], f[2], f[3]))
    return out

def read_report(path, trials_file, name):
    """{knob: {(label, workload): [(verdict, ratio or None) on each host]}} of a report of two hosts that is complete for the round called name."""
    lines = read(path).splitlines(); act, nr = v.contrasts(read(trials_file).splitlines()); hosts = {}; rows = None
    if "INCOMPLETE" in (lines or [""])[0]: die(f"{name}: the report is INCOMPLETE: {lines[0]}")
    if not lines or not re.fullmatch(r"# \S+ verdicts per host: 2 hosts, exploratory", lines[0]): die(f"{name}: the rule needs a report of two hosts, got: {(lines or ['an empty file'])[0]}")
    for l in lines:
        if l.startswith("## "): rows = hosts.setdefault(l[3:], {})
        elif l.startswith("| ") and not l.startswith("| label |"):
            c = [x.strip() for x in l.strip().strip("|").split("|")]
            if rows is None or len(c) != 9 or tuple(c[:4]) in rows: die(f"{name}: a row that is out of place, repeated or not 9 columns: {l}")
            rows[tuple(c[:4])] = c
    if set(hosts) != HOSTS: die(f"{name}: the rule needs the tables of host-0 and host-1, got {', '.join(hosts) or 'none'}")
    labels = {k[0] for r in hosts.values() for k in r}
    if labels != LABELS[name]: die(f"{name}: the report has the labels {', '.join(sorted(labels)) or '(none)'}; the rule needs {', '.join(sorted(LABELS[name]))}")
    want = {(lb, k, b, w) for lb in labels for k, b in act + nr for w in WORKLOADS}; out = {}
    for h, r in hosts.items():
        if set(r) != want: die(f"{name}: {h}: the rows do not match {trials_file} and the workloads {' '.join(WORKLOADS)}: {len(want - set(r))} missing, {len(set(r) - want)} not expected")
        for lb in sorted(labels):
            if all(c[4].split("/")[0] == "0" for k, c in r.items() if k[0] == lb): die(f"{name}: {h} has no runs for label {lb}")
        for lb, k, b, w in sorted(want):
            c = r[lb, k, b, w]; out.setdefault(k, {}).setdefault((lb, w), []).append((c[8], None if c[5] == "-" else float(c[5].split()[0])))
    return out

def fate(cells, judged):
    """The rule for one knob, before it is compared with others that go on."""
    say = lambda cs: ", ".join(f"{w} {lb} ({' and '.join('-' if x is None else format(x, '.3f') for _, x in cells[lb, w])})" for lb, w in cs)
    has = lambda word, test: [k for k, hs in cells.items() if test(x == word for x, _ in hs)]
    both, some, worse = has("BETTER", all), has("BETTER", any), has("WORSE", any)
    bad = f"; WORSE in {say(worse)}" if worse else ""
    if both and worse: return Fate("trade-off", f"BETTER on both hosts in {say(both)}{bad}", judged)
    if both: return Fate("on", f"BETTER on both hosts in {say(both)}, WORSE in no cell", judged)
    if some: return Fate("one host only", f"BETTER on one host in {say(some)}, on both in none{bad}", judged)
    if all(x == "NOT RUN" for hs in cells.values() for x, _ in hs): return Fate("default", "not run", judged)
    return Fate("default", f"BETTER in no cell{bad}", judged)

def unmergeable(a, b, ch, table):
    """Why two settings of one runtime cannot be in one trial, or None. table: the rows of incompatible()."""
    for k in ch[a].keys() & ch[b].keys():
        if ch[a][k] != ch[b][k]: return ("they need different binaries" if k[0] == "binary" else f"they set {k[1]} to different values") + f": {ch[a][k]} and {ch[b][k]}"
    for p, q, why in table:
        if holds(ch[a], ch[p]) and holds(ch[b], ch[q]) or holds(ch[a], ch[q]) and holds(ch[b], ch[p]): return why
    return None

def linked(names, clash):
    """The names in groups: each is linked to another of its group by a clash."""
    left, out = list(names), []
    while left:
        g = [left.pop(0)]
        for x in g:
            near = [y for y in left if frozenset((x, y)) in clash]; g += near; left = [y for y in left if y not in near]
        out.append(g)
    return out

def judge(trials, reports, table=()):
    """({knob: Fate}, the knobs that go on). A knob in the trials file of round 2 is judged on round 2 only, also when round 1 ran it under another name."""
    one, two = reports["round 1"], reports["round 2"]; ch = settings(trials)
    fates = {k: fate(two[k], "round 2") if k in two else fate(one[k], "round 1") for k in [*one, *(k for k in two if k not in one)]}
    fates = {k: fates[k] for k in [*(k for k in ch if k in fates), *(k for k in fates if k not in ch)]}
    change = lambda k: (trials[k].rt, frozenset(ch[k].items())); later = {change(k): k for k in reversed([*two]) if k in ch}
    same = {k: later[change(k)] for k in one if k in ch and k not in two and change(k) in later}                        # round 1's name: round 2's
    for k, o in same.items(): fates[k] = Fate(f"same knob as {o}", f"one change under two names, measured in both rounds; judged once, on round 2, as {o}", "round 2")
    for k, o in same.items(): fates[o].why += f". The same change as {k} of round 1, which is not judged by itself"
    def ranked(group):
        """The group, best first: most cells BETTER on both hosts, lowest worst ratio over them, name. Over two rounds only the pass both have counts."""
        mixed = len({fates[k].judged for k in group}) > 1; rank = {}
        for k in group:
            hits = [hs for (lb, _), hs in (two if k in two else one)[k].items() if (lb == UNPINNED or not mixed) and all(x == "BETTER" for x, _ in hs)]
            rank[k] = (-len(hits), max((x for hs in hits for _, x in hs), default=math.inf), k)
            note = f". Compared with {', '.join(x for x in group if x != k)}{', from another round, so on the unpinned pass only' if mixed else ''}: {len(hits)} such cell(s)"
            if len(group) > 1: fates[k].why += note + (f", worst ratio {rank[k][1]:.3f}" if hits else "")
        return sorted(group, key=rank.get)
    values, on = {}, []
    for k in ch:
        if k in fates and fates[k].word == "on": values.setdefault((trials[k].rt, frozenset(ch[k])), []).append(k)
    for g in values.values():
        best, *rest = ranked(g); on.append(best)
        for k in rest: fates[k].word = f"lost the tie to {best}"
    clash = {frozenset((a, b)): why for a, b in itertools.combinations(on, 2) if trials[a].rt == trials[b].rt and (why := unmergeable(a, b, ch, table))}
    for g in linked(on, clash):
        stays = []
        for k in ranked(g):
            lost = next((s for s in stays if frozenset((k, s)) in clash), None)
            if lost is None: stays.append(k); continue
            fates[k].word = f"dropped, cannot be combined with {lost}"; fates[k].why = f"{clash[frozenset((k, lost))]} ({fates[k].why})"; on.remove(k)
    return fates, sorted(on, key=list(ch).index)

def combine(names, ch): return {k: x for n in names for k, x in ch[n].items()}

def line(name, base, change):
    f = {k: x for k, x in {**base.flat, **change}.items() if x is not None}; knobs = {k: json.loads(x) for (kind, k), x in f.items() if kind == "knob"}
    env = [f"{k}={x}" for (kind, k), x in f.items() if kind == "env" and k != "ARL_KNOBS"]
    if knobs or ("env", "ARL_KNOBS") in f: env.insert(0, "ARL_KNOBS=" + json.dumps(knobs, separators=(",", ":")))
    return f"{name}|{f['binary', '']}|{base.rt}|{';'.join(env)}"

def check(text, where, trials):
    """Stops with the reason when the file should not be given to a host."""
    mine = parse(text, where); base = bases(mine, where); old = bases(trials, "rounds 1 and 2"); ch = settings(trials); pairs = incompatible(trials)
    if not mine: die(f"{where}: no trials")
    for t in mine.values():
        if t.flat["binary", ""] not in BINARIES: die(f"{where}: {t.name}: the hosts do not build the binary {t.flat['binary', '']}")
    for rt, b in base.items():
        if rt not in old or b.flat != old[rt].flat: die(f"{where}: {b.name} is not the base that rounds 1 and 2 ran for {rt}")
    for t in mine.values():
        c = changes(t, base[t.rt]); parts = [n for n in ch if trials[n].rt == t.rt and holds(c, ch[n])]
        new = [k[1] or k[0] for k in c if not any(k in ch[n] for n in parts)]
        if new: die(f"{where}: {t.name}: no trial of rounds 1 and 2 has this value of {', '.join(new)}")
        for a, b, why in pairs:
            if a in parts and b in parts: die(f"{where}: {t.name} holds {a} and {b}: {why}")
    if not v.explicit(text.splitlines()): die(f"{where}: no '# contrast: A|B' line, so the report would compare every trial with its base")

def make(a):
    for f in filter(None, (a.out, a.decisions)):
        if os.path.exists(f): die(f"{f} exists; move it away first, so that an old file is never taken for a new one")
    trials = known([a.round1_trials, a.round2_trials]); ch = settings(trials); base = bases(trials, "rounds 1 and 2")
    reports = {"round 1": read_report(a.round1_report, a.round1_trials, "round 1"), "round 2": read_report(a.round2_report, a.round2_trials, "round 2")}
    fates, on = judge(trials, reports, incompatible(trials))
    body, quiet = [], []
    for rt, b in base.items():
        short = b.name[:-len("-base")]; mine = [k for k in on if trials[k].rt == rt]
        if not mine: quiet.append(f"{short}: no setting passed, no round 3"); continue
        every = combine(mine, ch); body += [b.raw, line(f"{short}-all", b, every)]; links = [f"{short}-all|{short}-base"]
        for k in mine if len(mine) > 1 else []:
            rest = combine([m for m in mine if m != k], ch)
            if rest == every: die(f"{k}: the other settings that go on already hold all it changes, so leaving it out changes nothing; no trial of rounds 1 and 2 is like that, and the registration has no rule for it")
            body.append(line(f"{short}-all-no-{k}", b, rest)); links.append(f"{short}-all-no-{k}|{short}-all")
        body += [f"# contrast: {l}" for l in links]
    sha = {n: hashlib.sha256(open(f, "rb").read()).hexdigest() for n, f in (("round 1 report", a.round1_report), ("round 1 trials", a.round1_trials), ("round 2 report", a.round2_report), ("round 2 trials", a.round2_trials))}
    commit = subprocess.run(["git", "-C", ROOT, "describe", "--always", "--dirty", "--abbrev=40", "--exclude", "*"], capture_output=True, text=True).stdout.strip() or "unknown"
    made = [f"Made by scripts/round3_trials.py at commit {commit}, {datetime.datetime.now(datetime.timezone.utc):%Y-%m-%dT%H:%M:%SZ}.",
            *(f"{n}: sha256 {x}" for n, x in sha.items())]
    rule = ['The rule is "Which settings go on to round 3" in docs/round2-second-run.md. It picks what is tried next; it is not a result.', TIE, READINGS]
    if body:
        head = ["Round 3 trials: name|binary|runtime|ENV=VAL;ENV2=VAL2", *made, *rule, *quiet, *(f"knob {k}: {f.word}: {f.why}" for k, f in fates.items())]
        text = "\n".join([f"# {l}" for l in head] + body) + "\n"; check(text, "the file made", trials)
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, "x") as fh: fh.write(text)
    if a.decisions:
        rows = [f"| {k} | {f.judged} | {f.word} | {f.why.replace('|', '/')} |" for k, f in fates.items()]
        with open(a.decisions, "x") as fh:
            fh.write("\n".join(["# Which settings went on to round 3", "", *(f"- {l}" for l in made + rule + (quiet if body else ["no round 3: no setting of any runtime passed"])), "",
                                "Ratios are p99 against the base of the same host, host-0 and host-1.", "", "| knob | judged on | fate | why |", "|---|---|---|---|", *rows]) + "\n")
    print(f"{a.out}: {', '.join(on)}" if body else "no round 3: no setting of any runtime passed, no trials file written")

def main(argv):
    p = argparse.ArgumentParser(allow_abbrev=False); sub = p.add_subparsers(dest="verb", required=True)
    m = sub.add_parser("make", allow_abbrev=False); c = sub.add_parser("check"); c.add_argument("file")
    for o in ("--round1-report", "--round1-trials", "--round2-report", "--round2-trials", "--out"): m.add_argument(o, required=True)
    m.add_argument("--decisions")
    a = p.parse_args(argv)
    try: make(a) if a.verb == "make" else check(read(a.file), a.file, known(KNOWN))
    except OSError as e: die(e)

if __name__ == "__main__": main(sys.argv[1:])

#!/usr/bin/env python3
"""What round 3 decides, round 4's trials file and the comparison's. Every rule is in docs/round3-registration.md; nothing is decided by hand.
Usage: round4_trials.py make-round4     --round1-run D1 --round2-run D2 [--round3-run D3] --out FILE --decisions FILE.md
       round4_trials.py make-comparison (the same) [--round4-run D4]
       round4_trials.py make-comparison (the runs before round N) --failed-round N --failed-run F1 --failed-run F2 --out FILE --decisions FILE.md
                        (every runtime at its defaults: neither run of round N finished on both hosts; or one run and --result-opened)
       round4_trials.py check round4|comparison FILE          (exit 0, or the reason on stderr)
D<n> is a run folder after `collect` and scripts/round2_all.sh: hosts_launched, host-<i>/, unpacked/ and report/VERDICTS.md (round 2: the
verdicts written there with --out). Round 3 is left out only when no setting went on, and round 4 only when there was none; the script works out
both again from the reports and refuses anything else. --round<n>-trials gives another trials file than the one in configs/.
The decisions file is always written: each setting's fate with its cells, every number that conditions 1 to 3 compare, each runtime's
configuration. A trials file is written only when there is something to run. Neither is ever overwritten.
Exit 2 and no file at all: a run or report that is not complete (two hosts, both passes, four workloads, every trial), a trials file of round 3
or 4 that is not the one the scripts make from these reports, an index or status file that does not fit its trials file."""
import argparse, collections, csv, datetime, hashlib, itertools, math, os, re, statistics, subprocess, sys
import round2_verdict as v
import round3_trials as r3
from round3_trials import die
UP, PIN = PASSES = ("aws-unpinned", "aws-pinned"); HOSTS = sorted(r3.HOSTS); REPS = 10
RUNTIMES = ("compio", "glommio", "monoio", "smol", "tokio"); RAW = "uring"           # in the order of the alphabet, which says who is A in a pair
for _n in ("round 3", "round 4"): r3.LABELS.setdefault(_n, set(PASSES))
Run = collections.namedtuple("Run", "rows failed")                                   # rows: {(label, trial, workload, rep): p99}; failed: Counter of (label, trial, workload)

def planned(rt): return ("echo64",) if rt == "uring-fixed" else r3.WORKLOADS         # the raw pair runs echo64 only
def needed(rt): return 1 if rt == "uring-fixed" else 3                               # condition 2: cells that have to hold per host and pass
def short(base): return base.name[:-len("-base")]

# --- what is read ---
def read_run(d, n, trials, used):
    """{host: Run} of a run that collect took as complete, both passes unpacked."""
    f = os.path.join(d, "hosts_launched"); got = r3.read(f).strip(); out = {}
    if got != "2": die(f"round {n}: hosts_launched says {got}; the rule needs two hosts")
    for e in sorted(os.listdir(d)):
        if e.startswith("partial-host-"): die(f"round {n}: {e}: that host did not finish, so the run is not complete")
    for h in HOSTS:
        seen = []
        for p in (1, 2):
            if not os.path.exists(os.path.join(d, h, f"phase{p}.tgz")): die(f"round {n}: {h} has no phase{p}.tgz, so the run is not complete")
            u = os.path.join(d, "unpacked", h, f"phase{p}", "results", f"round{n}"); rows = {}
            with open(os.path.join(u, "index.csv"), newline="") as fh:
                for r in csv.DictReader(fh):
                    where = f"round {n} {h} phase{p} index.csv"
                    try: k, x = (r["label"], r["trial"], r["workload"], int(r["rep"])), float(r["p99_ns"])
                    except (KeyError, TypeError, ValueError): die(f"{where}: a row without a label, trial, workload, rep or p99_ns: {r}")
                    if not (x > 0 and math.isfinite(x)): die(f"{where}: p99_ns must be finite and > 0: {k}")
                    if k in rows: die(f"{where}: {k} is there twice")
                    t = trials.get(k[1])
                    if t is None or k[0] not in PASSES[:p] or k[2] not in planned(t.rt) or not 1 <= k[3] <= REPS: die(f"{where}: {k} is not planned")
                    rows[k] = x
            seen.append((rows, r3.read(os.path.join(u, "status.txt"))))
            used += [(f"round {n} {h} phase{p} {x}", os.path.join(u, x)) for x in ("index.csv", "status.txt")]
        (one, s1), (two, s2) = seen
        # status.txt does not name the pass of a FAILED line; phase 2 goes on writing in the file of phase 1, and that tells them apart
        if not s2.startswith(s1) or not one.items() <= two.items() or any(k[0] == UP and k not in one for k in two): die(f"round {n}: {h}: index.csv or status.txt of phase 2 does not go on from the one of phase 1")
        failed = collections.Counter()
        for lb, text in ((UP, s1), (PIN, s2[len(s1):])):
            for l in text.splitlines():
                if not l.startswith("FAILED"): continue
                m = re.match(r"FAILED ([A-Za-z0-9-]+)/([a-z0-9]+)/rep\d+( |$)", l)
                if not m or m[1] not in trials or m[2] not in planned(trials[m[1]].rt): die(f"round {n}: {h}: status.txt: not planned: {l}")
                failed[lb, m[1], m[2]] += 1
        out[h] = Run(two, failed)
    return out

def not_finished(d, n):
    """The hosts of a collected run that did not finish. It looks at file names only: nobody reads a result of such a run."""
    got = r3.read(os.path.join(d, "hosts_launched")).strip(); need = ("DONE", "phase1.tgz") if n == 1 else ("DONE", "phase1.tgz", "phase2.tgz")
    if got != "2": die(f"round {n}: hosts_launched says {got}; the rule needs two hosts")
    return [h for h in HOSTS if os.path.exists(os.path.join(d, f"partial-{h}")) or not all(os.path.exists(os.path.join(d, h, f)) for f in need)]

def failed_round(a):
    """(why, lines) when a round counts as failed for every runtime ("Which run counts" in the page), or None."""
    runs, n = a.failed_run or [], a.failed_round
    if n is None:
        if runs or a.result_opened: die("--failed-run and --result-opened need --failed-round")
        return None
    if len(runs) != (1 if a.result_opened else 2): die("give --failed-run twice, because a run that did not finish is launched again once, or one --failed-run with --result-opened when a result of it was opened")
    if len({os.path.realpath(d) for d in runs}) != len(runs): die("--failed-run: one run given twice")
    out = []
    for d in runs:
        name, lost = os.path.basename(os.path.normpath(d)), not_finished(d, n)
        if not lost: die(f"{name} finished on both hosts, so round {n} did not fail")
        out.append(f"round {n}, {name}: {', '.join(f'{h} did not finish' for h in lost)}")
    return f"round {n} failed: " + (f"a result of {name} was opened before it was launched again" if a.result_opened else "no run of it finished on both hosts"), out

def read_report(d, n, trials_file, used):
    f = os.path.join(d, "report", "VERDICTS.md"); used.append((f"round {n} report", f)); used.append((f"round {n} trials", trials_file))
    if not r3.read(f).startswith(f"# Round-{n} verdicts"): die(f"round {n}: the report is not one of Round-{n}")
    return r3.read_report(f, trials_file, f"round {n}")

def against(d, knob, base):
    """The cells of one contrast of a report that read_report took. It gives them by knob, and round 4 has one knob against two bases."""
    out = {}
    for l in r3.read(os.path.join(d, "report", "VERDICTS.md")).splitlines():
        c = [x.strip() for x in l.strip().strip("|").split("|")]
        if l.startswith("| ") and c[1:3] == [knob, base]: out.setdefault((c[0], c[3]), []).append((c[8], None if c[5] == "-" else float(c[5].split()[0])))
    return out

# --- the rules ---
def cells(contrast, word, test=all): return [k for k, hs in contrast.items() if test(x == word for x, _ in hs)]
def say(contrast, ks): return ", ".join(f"{w} {lb} ({' and '.join('-' if x is None else format(x, '.3f') for _, x in contrast[lb, w])})" for lb, w in ks)

def drop(contrast):
    """(word, why) for one setting, from its all-no-X against all."""
    b, w = cells(contrast, "BETTER"), cells(contrast, "WORSE"); one = [k for k in cells(contrast, "WORSE", any) if k not in w]
    why = [f"without it BETTER on both hosts in {say(contrast, b) or 'no cell'}", f"WORSE on both hosts in {say(contrast, w) or 'no cell'}"]
    if one: why.append(f"WORSE on one host only in {say(contrast, one)}")
    return ("dropped" if b and not w else "stays, trade-off" if b else "stays"), "; ".join(why)

def condition1(rt, n, run, trials):
    """(holds, lines): rows plus FAILED lines are the plan, and no cell has more than one failed run."""
    mine = [t.name for t in trials.values() if t.rt == rt]; want = len(mine) * len(planned(rt)) * REPS * 2; ok, out = True, []
    for h in HOSTS:
        rows = sum(k[1] in mine for k in run[h].rows); bad = {k: x for k, x in run[h].failed.items() if k[1] in mine}; gone = sum(bad.values())
        good = rows + gone == want and max(bad.values(), default=0) <= 1; ok &= good
        out.append(f"round {n} {h}: {rows} rows + {gone} failed = {rows + gone}, planned {want}; most failed runs in one cell: {max(bad.values(), default=0)}, "
                   f"allowed 1{''.join(f'; {t} {w} {lb}: {x} failed' for (lb, t, w), x in bad.items())}: {'holds' if good else 'does not hold'}")
    for t in mine:
        if not any(k[1] == t for h in HOSTS for k in run[h].rows): out.append(f"every run of {t} failed in round {n}")
    return ok, out

def spread(rows, lb, trial, w):
    """Interquartile range of ln p99 between runs; None with fewer than 5 runs."""
    x = [math.log(p) for (l, t, wl, _), p in rows.items() if (l, t, wl) == (lb, trial, w)]
    if len(x) < v.MIN_RUNS: return None
    q = statistics.quantiles(x, n=4, method="inclusive"); return q[2] - q[0]

def condition2(rt, base, r2, r3_):
    ok, out = True, []
    for h, lb in itertools.product(HOSTS, PASSES):
        held = 0
        for w in planned(rt):
            a, b = (spread(r[h].rows, lb, base, w) for r in (r2, r3_)); good = a is not None and b is not None and b <= 2 * a; held += good
            num = lambda x: "fewer than 5 runs" if x is None else repr(x)
            out.append(f"{base} {h} {lb} {w}: spread in round 2 {num(a)}, in round 3 {num(b)}, allowed {'-' if a is None else repr(2 * a)}: {'holds' if good else 'does not hold'}")
        ok &= held >= needed(rt); out.append(f"{h} {lb}: {held} of {len(planned(rt))} cells hold, {needed(rt)} needed: {'holds' if held >= needed(rt) else 'does not hold'}")
    return ok, out

def by_name_only(trials, reports, fates, on, table):
    """Groups whose order rests on the name alone: judged on different rounds, and two or more have no cell of the unpinned pass that counts."""
    ch = r3.settings(trials); two = reports["round 2"]; values = {}; out = []
    for k, f in fates.items():
        if f.word == "on" or f.word.startswith(("lost the tie", "dropped")): values.setdefault((trials[k].rt, frozenset(ch[k])), []).append(k)
    first = [k for k in fates if fates[k].word == "on" or fates[k].word.startswith("dropped")]
    clash = {frozenset(p) for p in itertools.combinations(first, 2) if trials[p[0]].rt == trials[p[1]].rt and r3.unmergeable(*p, ch, table)}
    for g in [*values.values(), *r3.linked(first, clash)]:
        none = sorted(k for k in g if not any(lb == UP for lb, _ in cells((two if k in two else reports["round 1"])[k], "BETTER")))
        if len({fates[k].judged for k in g}) > 1 and len(none) > 1: out.append(f"ordered by name only: {', '.join(none)} (settings judged on different rounds are compared on the unpinned pass, and these have no cell there)")
    return out

def pairs(final):
    """The contrasts of the comparison. final: {runtime: name of the trial at its final configuration}."""
    out = [f"{final[a]}|{final[b]}" for a, b in itertools.combinations(RUNTIMES, 2)] + [f"{a}-base|{b}-base" for a, b in itertools.combinations(RUNTIMES, 2)]
    return list(dict.fromkeys(out + [f"{final[a]}|{a}-base" for a in RUNTIMES if final[a] != f"{a}-base"]))

# --- files ---
def active(text): return [l for l in text.split("\n") if l and not l.startswith("#")]
def links(text): return [f"{a}|{b}" for a, b in v.explicit(text.splitlines())]

def same_file(path, body, contrasts, n):
    text = r3.read(path)
    if active(text) != body or links(text) != contrasts: die(f"{path} is not the file the rule gives for round {n} from these reports")

def check(kind, text, where, known):
    r3.check(text, where, known); mine = r3.parse(text, where); base = r3.bases(mine, where); got = sorted(links(text)); want = []
    if kind == "round4":
        for rt, b in base.items():
            s = short(b); ch = {t.name: r3.changes(t, b) for t in mine.values() if t.rt == rt}; f, a = ch.get(f"{s}-final"), ch.get(f"{s}-all")
            if set(ch) != {f"{s}-base", f"{s}-final", f"{s}-all"}: die(f"{where}: {s} needs the trials {s}-base, {s}-final and {s}-all, and no other")
            if not f or f == a or not r3.holds(a, f): die(f"{where}: {s}-final is not {s}-all with a setting left out")
            want += [f"{s}-final|{s}-base", f"{s}-final|{s}-all"]
    else:
        if {short(b) for b in base.values()} != {*RUNTIMES, RAW}: die(f"{where}: the comparison needs the base of {', '.join(RUNTIMES)} and {RAW}")
        for t in mine.values():
            if t is not base[t.rt] and (t.name != f"{short(base[t.rt])}-final" or not r3.changes(t, base[t.rt])): die(f"{where}: {t.name} is neither a base nor a final configuration that differs from it")
        want = pairs({s: f"{s}-final" if f"{s}-final" in mine else f"{s}-base" for s in RUNTIMES})
    if got != sorted(want): die(f"{where}: the contrasts are not the registered ones: missing {sorted(set(want) - set(got))}, not expected {sorted(set(got) - set(want))}")

def make(a):
    cmp_ = a.verb == "make-comparison"; used, say_, dec = [], [], []
    for f in (a.out, a.decisions):
        if os.path.exists(f): die(f"{f} exists; move it away first, so that an old file is never taken for a new one")
    if os.path.abspath(a.out) == os.path.abspath(a.decisions): die("--out and --decisions are one file")
    gone = failed_round(a); end = a.failed_round or 5                                                             # end: the round that failed
    for n in (1, 2, 3, 4):
        d = getattr(a, f"round{n}_run", None)
        if n < min(end, 3) and not d: die(f"--round{n}-run is needed")
        if n >= end and d: die(f"--round{n}-run is given, but round {end} failed, and nothing is made from it or from a round after it")
    trials = r3.known([a.round1_trials, a.round2_trials]); ch = r3.settings(trials); base = r3.bases(trials, "rounds 1 and 2"); table = r3.incompatible(trials)
    reports = {f"round {n}": read_report(d, n, f, used) for n, d, f in ((1, a.round1_run, a.round1_trials), (2, a.round2_run, a.round2_trials)) if d}
    fates, on = r3.judge(trials, reports, table) if len(reports) == 2 else ({}, [])
    if fates: say_ += by_name_only(trials, reports, fates, on, table)
    line = lambda b, name, ks: r3.line(f"{short(b)}-{name}", b, r3.combine(ks, ch)); mine = {rt: [k for k in on if trials[k].rt == rt] for rt in base}
    state = {rt: ("defaults", [], "no setting went on to round 3") for rt in base}; rows = []                       # {runtime: (word, settings, why)}
    if end == 3 and not on: die("no setting went on to round 3, so there is no round 3 that can have failed")
    if end != 3 and bool(on) != bool(a.round3_run): die("round 3 is needed: settings went on to it; give --round3-run" if on else "a round-3 run is given, but no setting went on to round 3")
    if on and end != 3:
        body, want = [], []
        for rt, ks in mine.items():
            if not ks: continue
            b = base[rt]; s = short(b); no = ks if len(ks) > 1 else []
            body += [b.raw, line(b, "all", ks), *(line(b, f"all-no-{k}", [x for x in ks if x != k]) for k in no)]; want += [f"{s}-all|{s}-base", *(f"{s}-all-no-{k}|{s}-all" for k in no)]
        same_file(a.round3_trials, body, want, 3); trials3 = r3.parse(r3.read(a.round3_trials), a.round3_trials)
        rep3 = read_report(a.round3_run, 3, a.round3_trials, used); trials2 = r3.parse(r3.read(a.round2_trials), a.round2_trials)
        run2, run3 = read_run(a.round2_run, 2, trials2, used), read_run(a.round3_run, 3, trials3, used)
        for rt, ks in mine.items():
            if not ks: continue
            s = short(base[rt]); out = []
            for k in ks:
                word, why = drop(rep3[f"{s}-all-no-{k}"]) if len(ks) > 1 else ("stays", "the only setting that went on, so there is no trial without it")
                rows.append(f"| {k} | {s} | {word} | {why} |"); out += [k] if word == "dropped" else []
            (ok2, l2), (ok3, l3), (ok, l) = condition1(rt, 2, run2, trials2), condition1(rt, 3, run3, trials3), condition2(rt, f"{s}-base", run2, run3)
            worse = cells(rep3[f"{s}-all"], "WORSE"); keep = [k for k in ks if k not in out]; bad = []
            c3 = f"{s}-all against {s}-base WORSE on both hosts in {say(rep3[f'{s}-all'], worse) or 'no cell'}"
            c3 += "; not asked, because round 3 dropped a setting" if out else ": does not hold" if worse else ": holds"
            dec += [f"{s} {x}" for x in l2 + l3] + [f"{s}: condition 2: {x}" for x in l] + [f"{s}: condition 3: {c3}"]
            if not ok2 or not ok3: bad.append("condition 1 (no errors) does not hold: " + "; ".join(x for x in l2 + l3 if not x.endswith(": holds")))
            if not ok: bad.append("condition 2 (stable variance) does not hold: " + "; ".join(x for x in l if x.startswith("host-") and x.endswith("does not hold")))
            if worse and not out: bad.append(f"condition 3: the settings did not combine: {c3}")
            if bad: state[rt] = ("defaults", [], "; ".join(bad)); say_.append(f"!!! {s} goes to its DEFAULTS with all its settings, no round 4: {'; '.join(bad)}")
            else:
                say_.append(f"{s}: rounds 2 and 3 are valid")
                state[rt] = ("round 4", keep, f"round 3 dropped {', '.join(out)}") if out and keep else ("defaults", [], "every setting dropped") if out else ("tuned", ks, "round 3 dropped nothing")
                if out and not keep: say_.append(f"{s}: every setting dropped in round 3, so it has its defaults and no round 4")
    four = [rt for rt, x in state.items() if x[0] == "round 4"]; body, want = [], []
    for rt in four:
        b = base[rt]; s = short(b); body += [b.raw, line(b, "final", state[rt][1]), line(b, "all", mine[rt])]; want += [f"{s}-final|{s}-base", f"{s}-final|{s}-all"]
    if cmp_:
        if end == 4 and not four: die("there is no round 4, so it cannot have failed")
        if end != 4 and bool(four) != bool(a.round4_run): die(f"round 4 is needed for {', '.join(short(base[rt]) for rt in four)}: give --round4-run" if four else "a round-4 run is given, but there is no round 4")
        if four and end != 4:
            same_file(a.round4_trials, body, want, 4); trials4 = r3.parse(r3.read(a.round4_trials), a.round4_trials); read_report(a.round4_run, 4, a.round4_trials, used); run4 = read_run(a.round4_run, 4, trials4, used)
            for rt in four:
                s = short(base[rt]); ok, l = condition1(rt, 4, run4, trials4); rep4 = against(a.round4_run, f"{s}-final", f"{s}-base"); worse = cells(rep4, "WORSE"); bad = []
                dec += [f"{s} {x}" for x in l] + [f"{s}: round 4: {s}-final against {s}-base WORSE on both hosts in {say(rep4, worse) or 'no cell'}"]
                if worse: bad.append(f"{s}-final is WORSE than {s}-base on both hosts in {say(rep4, worse)}")
                if not ok: bad.append("condition 1 (no errors) does not hold in round 4: " + "; ".join(x for x in l if not x.endswith(": holds")))
                state[rt] = ("defaults", [], "; ".join(bad)) if bad else ("tuned", state[rt][1], state[rt][2] + "; round 4 kept the rest")
                if bad: say_.append(f"!!! {s} goes to its DEFAULTS after round 4: {'; '.join(bad)}")
        if gone:
            state = {rt: ("defaults", [], gone[0]) for rt in base}; dec += gone[1]; say_.append(f"!!! every runtime goes to its DEFAULTS: {gone[0]}")
        final, body, table_ = {}, [], []
        for s in (*RUNTIMES, RAW):
            b = next(x for x in base.values() if short(x) == s); word, ks, _ = state[b.rt]; final[s] = f"{s}-final" if word == "tuned" else f"{s}-base"
            body += [b.raw] + ([line(b, "final", ks)] if word == "tuned" else [])
        mine_ = r3.parse("\n".join(body), "the file made"); want = pairs({s: final[s] for s in RUNTIMES}); group = {}
        for t in mine_.values():
            s = t.name.rsplit("-", 1)[0]
            group[t.name] = "between threads" if s == "smol" or s == "tokio" and t.flat.get(("knob", "flavor")) != '"current_thread"' else "one thread"
            word = "tuned" if t.name.endswith("-final") else "defaults: tuning found nothing" if final[s] == t.name else "defaults"
            table_.append(f"| {t.name} | {s} | {word} | {'reference line, in no test' if s == RAW else group[t.name]} | {'mimalloc' if 'mimalloc' in t.flat['binary', ''] else 'system'} |")
        ranks = []
        for p in want:
            x, y = p.split("|"); names = {x.rsplit("-", 1)[0], y.rsplit("-", 1)[0]}
            word = "a runtime against its own defaults" if len(names) == 1 else "across the groups: not ranked" if group[x] != group[y] else "inside a group: ranked"
            if word.endswith(": ranked") and "tokio" in names and names & {"glommio", "compio"}: word += ", but not wake in aws-pinned"
            ranks.append(f"| {x} against {y} | {word} |")
        count = lambda f, rt: sum(t.rt == rt and not t.name.endswith("-base") for t in r3.parse(r3.read(f), f).values())
        tried = [f"candidate settings of {s}: {count(a.round1_trials, rt)} in round 1, {count(a.round2_trials, rt)} in round 2" for s in RUNTIMES for rt, b in base.items() if short(b) == s]
    elif not four: say_.append("no round 4: " + ("round 3 dropped no setting of a valid runtime that keeps another one" if any("| dropped |" in r for r in rows) else "round 3 dropped no setting" if on else "there is no round 3") + "; no trials file written")
    sha = []
    for n, f in used:
        with open(f, "rb") as fh: sha.append(f"{n}: sha256 {hashlib.sha256(fh.read()).hexdigest()}")
    commit = subprocess.run(["git", "-C", r3.ROOT, "describe", "--always", "--dirty", "--abbrev=40", "--exclude", "*"], capture_output=True, text=True).stdout.strip() or "unknown"
    made = [f"Made by scripts/round4_trials.py {a.verb} at commit {commit}, {datetime.datetime.now(datetime.timezone.utc):%Y-%m-%dT%H:%M:%SZ}.", "The rules are those of docs/round3-registration.md.", *sha]
    fin = [f"{short(base[rt])}: {w}{' ' + ', '.join(ks) if ks else ''}: {why}" for rt, (w, ks, why) in state.items()]
    text = "\n".join([f"# {l}" for l in [f"{'Comparison' if cmp_ else 'Round 4'} trials: name|binary|runtime|ENV=VAL;ENV2=VAL2", *made, *say_, *fin]] + body + [f"# contrast: {x}" for x in want]) + "\n"
    if body: check("comparison" if cmp_ else "round4", text, "the file made", trials)
    L = [f"# Decisions before {'the comparison between runtimes' if cmp_ else 'round 4'}", "", *(f"- {l}" for l in made + say_), "", "## Configuration of each runtime", "", *(f"- {l}" for l in fin), "",
         "## Settings in round 3", "", "Ratios are p99 without the setting against the whole combination, host-0 and host-1.", "", "| setting | runtime | fate | why |", "|---|---|---|---|", *rows, "", "## Every number the conditions compared", "", *(f"- {l}" for l in dec)]
    if cmp_: L += ["", "## The comparison", "", *(f"- {l}" for l in tried), "", "| trial | runtime | configuration | group | allocator |", "|---|---|---|---|---|", *table_, "", "| contrast | how it is printed |", "|---|---|", *ranks]
    with open(a.decisions, "x") as fh: fh.write("\n".join(L) + "\n")
    if body:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, "x") as fh: fh.write(text)
    print("\n".join([*say_, *fin, *([f"{a.out}: {len(active(text))} trials, {len(want)} contrasts"] if body else [])]))

def main(argv):
    p = argparse.ArgumentParser(allow_abbrev=False); sub = p.add_subparsers(dest="verb", required=True)
    for verb in ("make-round4", "make-comparison"):
        m = sub.add_parser(verb, allow_abbrev=False)
        for o in ("--out", "--decisions"): m.add_argument(o, required=True)
        for o in ("--round1-run", "--round2-run", "--round3-run"): m.add_argument(o)
        m.set_defaults(failed_round=None, failed_run=None, result_opened=False)
        if verb == "make-comparison":
            m.add_argument("--round4-run"); m.add_argument("--failed-round", type=int, choices=(1, 2, 3, 4)); m.add_argument("--failed-run", action="append"); m.add_argument("--result-opened", action="store_true")
        for n, f in ((1, r3.KNOWN[0]), (2, r3.KNOWN[1]), *((n, os.path.join(r3.ROOT, "configs", f"round{n}", "trials")) for n in (3, 4))): m.add_argument(f"--round{n}-trials", default=f)
    c = sub.add_parser("check"); c.add_argument("kind", choices=("round4", "comparison")); c.add_argument("file"); a = p.parse_args(argv)
    try: make(a) if a.verb != "check" else check(a.kind, r3.read(a.file), a.file, r3.known(r3.KNOWN))
    except OSError as e: die(e)

if __name__ == "__main__": main(sys.argv[1:])

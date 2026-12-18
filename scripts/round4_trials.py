#!/usr/bin/env python3
"""What the trials files of round 4 and of the comparison have to look like, and the contrasts they list.
Usage: round4_trials.py check round4|comparison FILE          (exit 0, or the reason on stderr)
The files are made by scripts/finetune_trials.py (rounds 4 and 5, and the comparison with make-comparison);
what the comparison has to be is in docs/feedback-rounds.md. This script keeps the checks on a file and the readers other scripts use."""
import argparse, collections, csv, itertools, math, os, re, sys
import round2_verdict as v
import round3_trials as r3
from round3_trials import die
UP, PIN = PASSES = ("aws-unpinned", "aws-pinned"); HOSTS = sorted(r3.HOSTS); REPS = 10
RUNTIMES = ("compio", "glommio", "monoio", "smol", "tokio"); RAW = "uring"           # in the order of the alphabet, which says who is A in a pair
AA = ("compio", "smol")  # the runtimes that have an A/A twin in the comparison
for _n in ("round 3", "round 4"): r3.LABELS.setdefault(_n, set(PASSES))
Run = collections.namedtuple("Run", "rows failed")                                   # rows: {(label, trial, workload, rep): p99}; failed: Counter of (label, trial, workload)

def planned(rt): return ("echo64",) if rt == "uring-fixed" else r3.WORKLOADS         # the raw pair runs echo64 only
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

# --- the rules ---
def pairs(final):
    """The contrasts of the comparison. final: {runtime: name of the trial at its final configuration}."""
    out = [f"{final[a]}|{final[b]}" for a, b in itertools.combinations(RUNTIMES, 2)] + [f"{a}-base|{b}-base" for a, b in itertools.combinations(RUNTIMES, 2)]
    return list(dict.fromkeys(out + [f"{final[a]}|{a}-base" for a in RUNTIMES if final[a] != f"{a}-base"]))

# --- files ---
def active(text): return [l for l in text.split("\n") if l and not l.startswith("#")]
def links(text): return [f"{a}|{b}" for a, b in v.explicit(text.splitlines())]

def twin(b):
    """The A/A twin of a base: its line with only the name changed."""
    return f"{short(b)}-aa" + b.raw[len(b.name):]

def aa_text(base):
    """The aa.trials that goes with a comparison file; base: {runtime: base Trial}. The maker writes this text and the checker compares the file with it, so there is one definition.
    The twins are scored on their own, outside the Holm family of the main file's contrasts."""
    by = {short(b): b for b in base.values()}; head = ["A/A twins of the comparison: a twin is its base under another name, so a contrast of the two can only show noise.",
                                                      "Scored apart from the main file, outside its Holm family. Made by scripts/finetune_trials.py make-comparison."]
    body = [l for s in AA for l in (by[s].raw, twin(by[s]))]
    return "\n".join([f"# {l}" for l in head] + body + [f"# contrast: {s}-aa|{s}-base" for s in AA]) + "\n"

def aa_beside(where):
    """The text of aa.trials in the folder of a comparison file, or None when there is none."""
    f = os.path.join(os.path.dirname(os.path.abspath(where)), "aa.trials")
    return r3.read(f) if os.path.exists(f) else None

def check(kind, text, where, known, aa=None):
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
            b = base[t.rt]
            if t is b or (t.name == f"{short(b)}-final" and r3.changes(t, b)): continue
            if t.name == f"{short(b)}-aa" and short(b) in AA:
                if t.raw != twin(b): die(f"{where}: {t.name} is not {b.name} with only the name changed")
                continue
            die(f"{where}: {t.name} is neither a base, a final configuration that differs from it, nor the A/A twin of {', '.join(AA)}")
        for s in AA:
            if f"{s}-aa" not in mine: die(f"{where}: {s}-aa, the A/A twin of {s}-base, is missing")
        want = pairs({s: f"{s}-final" if f"{s}-final" in mine else f"{s}-base" for s in RUNTIMES})
        if aa is None: die(f"{where}: aa.trials is missing beside it; the A/A twins are scored from that file")
        if aa != aa_text(base): die(f"{where}: aa.trials is not the one these bases give (the {' and '.join(AA)} bases and their twins, and the contrasts " + ", ".join(f"{s}-aa|{s}-base" for s in AA) + ")")
    if got != sorted(want): die(f"{where}: the contrasts are not the registered ones: missing {sorted(set(want) - set(got))}, not expected {sorted(set(got) - set(want))}")

def main(argv):
    p = argparse.ArgumentParser(allow_abbrev=False); sub = p.add_subparsers(dest="verb", required=True)
    c = sub.add_parser("check"); c.add_argument("kind", choices=("round4", "comparison")); c.add_argument("file"); a = p.parse_args(argv)
    try: check(a.kind, r3.read(a.file), a.file, r3.known(r3.KNOWN), aa_beside(a.file))
    except OSError as e: die(e)

if __name__ == "__main__": main(sys.argv[1:])

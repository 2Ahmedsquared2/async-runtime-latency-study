#!/usr/bin/env python3
"""The feedback rounds 3 and 4 of docs/feedback-rounds.md (ROUND=4 and ROUND=5 in the launcher): score, pick, next values, trials file.
Usage: finetune_trials.py make-round4 --round3-run D --round3-trials F --out FILE --decisions FILE.md
       finetune_trials.py make-round5 --round3-trials F --round4-run D --round4-trials F --out FILE --decisions FILE.md
       finetune_trials.py make-comparison --round5-run D --out FILE --decisions FILE.md [--configs DIR]
       finetune_trials.py check round4|round5 FILE --round3-trials F [--round4-trials F]      (exit 0, or the reason on stderr)
       finetune_trials.py check comparison FILE
D is a run folder after `collect` (hosts_launched, host-<i>/, unpacked/). --round1-trials and --round2-trials default to configs/.
The decisions file is always written (scores, the best setup, why a runtime stops); a trials file only when something is left to try.
Neither is ever overwritten. Exit 2 and no file: a run that is not complete, a trials file that does not fit its rules."""
import argparse, collections, csv, glob, hashlib, json, math, os, re, sys
import round2_verdict as v
import round3_trials as r3
import round4_trials as r4
from round3_trials import die
HOSTS, PASSES = r4.HOSTS, r4.PASSES
U32, I32 = 2 ** 32 - 1, 2 ** 31 - 1
Limit = collections.namedtuple("Limit", "lo hi pow2 special")      # lo, hi: the end the repo shows the runtime accepts; None = not shown, so no value beyond the tested range
Result = collections.namedtuple("Result", "name rt score worse nset")


def L(lo=None, hi=None, pow2=False, special=()): return Limit(lo, hi, pow2, special)


# Numbers only; a setting that is not here (on/off, pin_core, a name) stays as it is. What the repo shows: tokio's go straight to the builder (src/tuned_rt.rs),
# smol's socket options are positive i32 (src/main.rs), sqpoll_idle_ms, entries, cq_entries fit u32 (src/adapters.rs), the raw ring's entries are a power of two up to 4096
# (src/uring_fixed.rs). Crate and kernel limits were not checked, so glommio's, SMOL_THREADS and compio's thread_pool_limit have no end.
TABLE = {("tokio-knob", "knob", k): L(1, U32) for k in ("worker_threads", "event_interval", "global_queue_interval", "max_blocking_threads", "thread_keep_alive_ms")}
TABLE |= {("compio-knob", "knob", "event_interval"): L(1, 2 ** 64 - 1), ("compio-knob", "knob", "thread_pool_limit"): L()}      # compio's event_interval goes straight to the builder as a usize (src/adapters.rs:225), the same evidence as tokio's
TABLE |= {(rt, "knob", k): L(1, U32) for rt in ("compio-knob", "monoio-knob") for k in ("entries", "cq_entries")}
TABLE |= {(rt, "knob", "sqpoll_idle_ms"): L(1, U32, special=(0,)) for rt in ("compio-knob", "monoio-knob")}      # 0 = the kernel's default of 1 s
TABLE |= {("glommio-knob", "knob", k): L() for k in ("spin_before_park_us", "ring_depth", "io_memory_kb", "preempt_timer_us")}
TABLE |= {("smol", "env", "SMOL_THREADS"): L()} | {("smol", "env", k): L(1, I32) for k in ("ARL_SMOL_RCVBUF", "ARL_SMOL_SNDBUF", "ARL_SMOL_BUSY_POLL_US")}
TABLE |= {("uring-fixed", "knob", "entries"): L(1, 4096, pow2=True)}


# --- the score ---
def evaluate(runs, trials):
    """{trial: Result} of every setup of the round. The p99 ratios and verdicts are those of the reports, per host, Holm over all setups of the round per pass."""
    if sorted(runs) != HOSTS: die(f"the rule needs both hosts, each on its own and never pooled; got {sorted(runs)}")
    base, per = r3.bases(trials, "this round"), {}
    for h in HOSTS:
        cell = collections.defaultdict(list)
        for (lb, tr, w, _), x in runs[h].rows.items(): cell[lb, tr, w].append(x)
        fam = {(lb, t.name, w): (cell[lb, t.name, w], cell[lb, base[t.rt].name, w]) for t in trials.values() if t is not base[t.rt] for lb in PASSES for w in r4.planned(t.rt)}
        per[h] = {r["key"]: r for r in v.verdicts(fam)}
    out = {}
    for t in trials.values():
        if t is base[t.rt]: continue
        wl = r4.planned(t.rt); rows = [[per[h][lb, t.name, w]["ratio"] for w in wl] for h in HOSTS for lb in PASSES]
        score = None if any(x is None for row in rows for x in row) else round(max(math.exp(sum(map(math.log, row)) / len(row)) for row in rows), 3)
        worse = [(lb, w) for lb in PASSES for w in wl if all(per[h][lb, t.name, w]["verdict"] == "WORSE" for h in HOSTS)]
        out[t.name] = Result(t.name, t.rt, score, worse, len(r3.changes(t, base[t.rt])))
    return out


def ranked(res, rt, base):
    """The setups of a runtime that can be picked, with the defaults as a setup of score 1, best first: score, fewer settings, name."""
    ok = [r for r in res.values() if r.rt == rt and r.score is not None and not r.worse]
    return sorted([*ok, Result(base, rt, 1.0, [], 0)], key=lambda r: (r.score, r.nset, r.name))


# --- the next values ---
def num(kind, x):
    try: y = json.loads(x) if kind == "knob" else int(x)
    except (TypeError, ValueError): return None
    return y if isinstance(y, int) and not isinstance(y, bool) else None


def tested_values(files, rt):
    """{(kind, key): {numbers}} named in any trials file so far, for one runtime. A default nobody named is not in it."""
    out = collections.defaultdict(set)
    for ts in files:
        for t in ts.values():
            for k, x in t.flat.items():
                if t.rt == rt and k[0] != "binary" and num(k[0], x) is not None: out[k].add(num(k[0], x))
    return out


def mid(x, y, pow2):
    """Halfway between x and y on the log scale, rounded half up, worked out in integers."""
    if pow2: return 2 ** ((x.bit_length() + y.bit_length() - 1) // 2)
    p = x * y; r = math.isqrt(p); return r + (4 * p >= 4 * r * r + 4 * r + 1)


def neighbours(rt, middle, tested):
    """[(setting, value)] new values one below and one above each number of a setup; middle: {setting: value text}, tested: {setting: {numbers}}."""
    out = []
    for k, text in sorted(middle.items()):
        lim = TABLE.get((rt, *k)); x = num(k[0], text) if lim and text is not None else None
        if x is None or x in lim.special: continue
        seen = {y for y in tested.get(k, ()) if y not in lim.special} | {x}; low, up = [y for y in seen if y < x], [y for y in seen if y > x]
        below = mid(x, max(low), lim.pow2) if low else (x // 2 if lim.pow2 else (x + 1) // 2) if lim.lo is not None else None      # at the edge: half, double
        above = mid(x, min(up), lim.pow2) if up else 2 * x if lim.hi is not None else None
        out += [(k, c) for c in (below, above) if c is not None and c not in seen and (lim.lo is None or c >= lim.lo) and (lim.hi is None or c <= lim.hi)]
    return sorted(set(out))


# --- the widened search: amendments A2 to A4 of docs/round3-registration.md (approved 2026-12-17, after round 1, before any result of round 2) ---
# A2: a setup that changes tokio's scheduler class to current_thread: the numbers that apply there are swept from their defaults by the halfway rule above.
CLASS_DEFAULTS = {("knob", "event_interval"): 61, ("knob", "global_queue_interval"): 31}      # tokio docs for Builder, not re-checked for the locked version
# A3: a setting BETTER on both hosts in one runtime, tried once on the best setup of every other runtime that accepts it (src/adapters.rs): smol's pin core 3.
TRANSFERS = [(("knob", "pin_core"), "3", ("compio-knob", "monoio-knob", "glommio-knob", "uring-fixed"))]
# A4: significant on both hosts in some cell, below the margin and WORSE in no cell of round 1 or in the art2-r2 run (the first ROUND=2 launch): monoio's defer_taskrun
# (art2-r2: wake 0.91, both hosts). A side trial: it is measured and shown, and never enters a final setup (see side_names).
NEAR = [("monoio-knob", ("knob", "defer_taskrun"), "true")]


def extras(rt, middle, tested):
    """[(name part, setting, value text)] added to the neighbours of a middle setup in round 4. middle: {setting: value text}, tested: as for neighbours."""
    out, tag = [], lambda k: k[1].lower().replace("_", "-")
    if rt == "tokio-knob" and middle.get(("knob", "flavor")) == '"current_thread"':
        for k, default in CLASS_DEFAULTS.items():
            if k not in middle: out += [(f"{tag(k)}-{x}", k, str(x)) for _, x in neighbours(rt, {k: str(default)}, tested)]
    fixed = [(k, x) for k, x, rts in TRANSFERS if rt in rts] + [(k, x) for r, k, x in NEAR if r == rt]
    return out + [(f"{tag(k)}-{x}" if k[1] == "pin_core" else tag(k), k, x) for k, x in sorted(fixed) if k not in middle]


def side_names(rt, s):
    """The A4 trials of a runtime (short name s): measured and shown, never picked, never combined, never in a round 5 setup."""
    return {f"{s}-best-{k[1].lower().replace('_', '-')}" for r, k, x in NEAR if r == rt}


def clash(rt, c, known):
    """Why a setup cannot be run, or "". A value no trial has is judged through its setting: sqpoll_idle_ms 10 is held to what sqpoll_idle_ms 100 was."""
    ks = {k for k, x in c.items() if x is not None}; ch = r3.settings(known)
    on = [n for n, s in ch.items() if known[n].rt == rt and s and {k for k, x in s.items() if x is not None} <= ks]
    return next((f"{a} and {b} cannot be combined: {why}" for a, b, why in r3.incompatible(known) if a in on and b in on), "")


# --- the files ---
def check(kind, text, where, earlier):
    """Stops with the reason when the file should not be given to a host. earlier: the trials of rounds 1 and 2, then those of the rounds after."""
    known = earlier[0]; mine = r3.parse(text, where); base = r3.bases(mine, where); old = r3.bases(known, "rounds 1 and 2")
    if not mine: die(f"{where}: no trials")
    for t in mine.values():
        if t.flat["binary", ""] not in r3.BINARIES: die(f"{where}: {t.name}: the hosts do not build the binary {t.flat['binary', '']}")
    for rt, b in base.items():
        if rt not in old or b.flat != old[rt].flat: die(f"{where}: {b.name} is not the base that rounds 1 and 2 ran for {rt}")
        s, tv = r4.short(b), tested_values(earlier, rt); ch = {t.name: r3.changes(t, b) for t in mine.values() if t.rt == rt}; texts = {(k, x) for ts in earlier for t in ts.values() if t.rt == rt for k, x in t.flat.items()}
        middles = {f"{s}-best", *([f"{s}-combined"] if kind == "round5" else [])}
        if f"{s}-best" not in ch: die(f"{where}: {s} needs the trial {s}-best")
        for name, c in ch.items():
            if name == b.name: continue
            if clash(rt, c, known): die(f"{where}: {name}: {clash(rt, c, known)}")
            if name in middles:
                if any(x is not None and (k, x) not in texts for k, x in c.items()): die(f"{where}: {name} holds a value that no trial so far has")
                if kind == "round5":
                    prev = earlier[-1]; pb = r3.bases(prev, "round 4")[rt]; was = r3.changes(prev[f"{s}-best"], pb) if f"{s}-best" in prev else {}
                    for r, k, x in NEAR:
                        if r == rt and c.get(k) == x and was.get(k) != x: die(f"{where}: {name} holds {k[1]} {x}, a side trial (A4) that never enters a final setup")
                continue
            p = next((m for m in sorted(middles) if name.startswith(m + "-") and m in ch), None)
            if p is None: die(f"{where}: {name} is not a trial of {kind}: it is {s}-base, {s}-best{', ' + s + '-combined' if kind == 'round5' else ''} or a neighbour of one")
            diff = [k for k in {*c, *ch[p]} if c.get(k) != ch[p].get(k)]
            if len(diff) != 1: die(f"{where}: {name} must differ from {p} in exactly one setting, not {len(diff)}")
            k = diff[0]
            if kind == "round4" and p == f"{s}-best" and any(name == f"{p}-{tag}" and (k, c.get(k)) == (k2, x2) for tag, k2, x2 in extras(rt, ch[p], tv)): continue      # A2 to A4
            lim = TABLE.get((rt, *k)); x = num(k[0], c.get(k)); seen = tv.get(k, set()) | {num(k[0], ch[p].get(k))}
            if lim is None or x is None or x in lim.special: die(f"{where}: {name}: {k[1]} is not a number that gets new values")
            if x in seen: die(f"{where}: {name}: the value {x} of {k[1]} is already tested")
            if (lim.lo is not None and x < lim.lo) or (lim.hi is not None and x > lim.hi) or (lim.pow2 and x & (x - 1)): die(f"{where}: {name}: {x} is outside what {k[1]} allows")
            if (x > max(seen) and lim.hi is None) or (x < min(seen) and lim.lo is None): die(f"{where}: {name}: {x} is beyond the tested range of {k[1]}, and nothing in this repo shows the runtime accepts it")
    want = sorted(f"{t.name}|{base[t.rt].name}" for t in mine.values() if t is not base[t.rt])
    if sorted(r4.links(text)) != want: die(f"{where}: the contrasts are not the registered ones: every trial against its base")


def note(r, top, side=()):
    if r.name in side: return "side trial, never kept"
    if r.score is None: return "no score: a cell has fewer than 5 runs, so it cannot be picked"
    if r.worse: return "cannot be picked: WORSE than the defaults on both hosts in " + ", ".join(f"{w} {lb}" for lb, w in r.worse)
    return "best" if r.name == top else ""


def make(a):
    r5 = a.verb == "make-round5"; n = 4 if r5 else 3; where = getattr(a, f"round{n}_trials"); used = []
    for f in (a.out, a.decisions):
        if os.path.exists(f): die(f"{f} exists; move it away first, so that an old file is never taken for a new one")
    if os.path.abspath(a.out) == os.path.abspath(a.decisions): die("--out and --decisions are one file")
    known = r3.known([a.round1_trials, a.round2_trials]); earlier = [known]; used += [("round 1 trials", a.round1_trials), ("round 2 trials", a.round2_trials)]
    if r5: t3 = r3.read(a.round3_trials); r3.check(t3, a.round3_trials, known); earlier.append(r3.parse(t3, a.round3_trials)); used.append(("round 3 trials", a.round3_trials))
    text = r3.read(where); cur = r3.parse(text, where); used.append((f"round {n} trials", where))
    if r5: check("round4", text, where, earlier)
    else: r3.check(text, where, known)
    res = evaluate(r4.read_run(getattr(a, f"round{n}_run"), n, cur, used), cur); allt = [*earlier, cur]; base, bk = r3.bases(cur, where), r3.bases(known, "rounds 1 and 2")
    measured = {(t.rt, tuple(sorted((k, x) for k, x in r3.changes(t, bk[t.rt]).items() if x is not None))) for ts in allt for t in ts.values()}
    body, want, dec, fin = [], [], [], []
    for rt, b in sorted(base.items(), key=lambda kv: kv[1].name):
        s = r4.short(b); side = side_names(rt, s) if r5 else set(); rank = [r for r in ranked(res, rt, b.name) if r.name not in side]; top = rank[0]
        dec += [f"## {s}", "", "| setup | score | note |", "|---|---|---|", f"| {b.name} | 1.000 | defaults |",
                *(f"| {r.name} | {'-' if r.score is None else format(r.score, '.3f')} | {note(r, top.name, side)} |" for r in sorted(res.values(), key=lambda r: r.name) if r.rt == rt), ""]
        if top.name == b.name: fin.append(f"{s}: defaults: the defaults are best, so {s} stops and keeps its defaults"); continue
        topc = r3.changes(cur[top.name], b); combined, parent, extra = None, "best", ""
        if r5:
            best = res.get(f"{s}-best")
            if best in rank:         # the middle setup, measured again, can be picked: what improved on it is combined (reading: improved = a better score than it, at 3 digits)
                bc, pick = r3.changes(cur[best.name], b), {}
                for r in rank:
                    if r.name.startswith(f"{s}-best-") and r.score < best.score:
                        c = r3.changes(cur[r.name], b); k = next(k for k in c if c[k] != bc.get(k)); pick[k] = min(pick.get(k, r), r, key=lambda y: (y.score, y.nset, y.name))   # two values of one setting: the better
                combined = {**bc, **{k: r3.changes(cur[r.name], b)[k] for k, r in pick.items()}} if pick else None
                if combined == topc: combined = None
            else: extra = f"; {s}-best cannot be picked, so {top.name} takes its place and nothing is combined"
        middle = combined or topc; parent = "combined" if combined else "best"; nb = neighbours(rt, middle, tested_values(allt, rt))
        ex = [] if r5 else [e for e in extras(rt, middle, tested_values(allt, rt)) if not clash(rt, {**middle, e[1]: e[2]}, known)]      # A2 to A4, round 4 only; one that cannot be combined with the middle setup is left out
        if not nb and not ex and (rt, tuple(sorted((k, x) for k, x in middle.items() if x is not None))) in measured:
            fin.append(f"{s}: {top.name}: no new value is left and the middle setup has been measured, so {s} stops and keeps {top.name}{extra}"); continue
        new = [(f"{s}-best", topc), *([(f"{s}-combined", combined)] if combined else []), *((f"{s}-{parent}-{k[1].lower().replace('_', '-')}-{x}", {**middle, k: str(x)}) for k, x in nb), *((f"{s}-best-{tag}", {**middle, k: x}) for tag, k, x in ex)]
        body += [b.raw, *(r3.line(name, b, c) for name, c in new)]; want += [f"{name}|{b.name}" for name, _ in new]
        fin.append(f"{s}: {len(nb)} new values around {parent}{' (' + ', '.join(f'{k[1]} {x}' for k, x in nb) + ')' if nb else ''}{'; widened (A2 to A4): ' + ', '.join(f'{k[1]} {x}' for _, k, x in ex) if ex else ''}; best so far {top.name}{extra}")
    sha = []
    for label, f in used:
        with open(f, "rb") as fh: sha.append(f"{label}: sha256 {hashlib.sha256(fh.read()).hexdigest()}")
    made = [f"Made by scripts/finetune_trials.py {a.verb}. The rules are those of docs/feedback-rounds.md.", *sha]
    out = "\n".join([f"# {l}" for l in [f"Round {n} of the feedback loop, trials: name|binary|runtime|ENV=VAL;ENV2=VAL2", *made, *fin]] + body + [f"# contrast: {x}" for x in want]) + "\n"
    if body: check("round5" if r5 else "round4", out, "the file made", allt)
    with open(a.decisions, "x") as fh: fh.write("\n".join([f"# Decisions: finetune_trials.py {a.verb}", "", *(f"- {l}" for l in made + fin), "", *dec]) + "\n")
    if body:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, "x") as fh: fh.write(out)
    print("\n".join([*fin, *([f"{a.out}: {len([l for l in body if l])} trials"] if body else [])]))

# --- the comparison: the final setup of every runtime, from the decisions of the rounds ---
STOPS = re.compile(r"^- (\w+): .*\bstops and keeps (its defaults|[\w.-]+)", re.M)


def stops_of(f):
    """{runtime: what it stops and keeps} in one decisions file. Two lines for one runtime would leave the choice to the order, so that is refused."""
    out = {}
    for m in STOPS.finditer(r3.read(f)):
        if m[1] in out: die(f"{f}: {m[1]} stops and keeps twice ({out[m[1]]} and {m[2]}); keep one line")
        out[m[1]] = m[2]
    return out


def candidates(parsed, folder):
    """{trial name: (Trial, [files it is in])} over the trials of rounds 3 to 5 (already parsed) and every *.trials file of configs/screening-next. One name is one line everywhere."""
    out = {}
    for d in parsed:
        for n, t in d.items(): out.setdefault(n, (t, []))
    for f in sorted(glob.glob(os.path.join(folder, "*.trials"))):
        for n, t in r3.parse(r3.read(f), f).items():
            have = out.setdefault(n, (t, []))
            if have[0].raw != t.raw: die(f"{n} is not the same trial in {f} and in the trials before it")
            have[1].append(f)
    return out


def make_comparison(a):
    """A runtime that round 5 ran takes its best setup there. Any other takes what the newest decisions file says it "stops and keeps": that trial of the round
    before, or its defaults. One with no such line (glommio, the raw ring) stops the file: no defaults are assumed, its rounds have to run first."""
    aa_file = os.path.join(os.path.dirname(os.path.abspath(a.out)), "aa.trials")
    for f in (a.out, a.decisions, aa_file):
        if os.path.exists(f): die(f"{f} exists; move it away first, so that an old file is never taken for a new one")
    if os.path.abspath(a.out) == os.path.abspath(a.decisions): die("--out and --decisions are one file")
    cfg = a.configs or os.path.join(r3.ROOT, "configs"); at = lambda *p: os.path.join(cfg, *p); used = []
    t1, t2 = at("round1", "screening.trials"), at("round2", "trials"); known = r3.known([t1, t2]); used += [("round 1 trials", t1), ("round 2 trials", t2)]
    trials = {n: r3.parse(r3.read(at(f"round{n}", "trials")), at(f"round{n}", "trials")) for n in (3, 4, 5)}; used += [(f"round {n} trials", at(f"round{n}", "trials")) for n in (3, 4, 5)]
    check("round5", r3.read(at("round5", "trials")), at("round5", "trials"), [known, trials[3], trials[4]])
    base = {r4.short(b): b for b in r3.bases(known, "rounds 1 and 2").values()}
    if set(base) != {*r4.RUNTIMES, r4.RAW}: die(f"rounds 1 and 2 have no base for each of {', '.join((*r4.RUNTIMES, r4.RAW))}")
    cur = trials[5]; res = evaluate(r4.read_run(a.round5_run, 5, cur, used), cur); ran = {b.rt: b for b in r3.bases(cur, "round 5").values()}
    looked = [(at("round5", "decisions.md"), trials[4]), (at("round4", "decisions.md"), trials[3]), (at("round3", "decisions.md"), known)]
    stops = [(f, stops_of(f), prev) for f, prev in looked if os.path.exists(f)]; used += [("decisions " + os.path.basename(os.path.dirname(f)), f) for f, _, _ in stops]
    fin_file = at("screening-next", "finals.md"); finals = stops_of(fin_file) if os.path.exists(fin_file) else {}
    cand = candidates([*trials.values(), known], at("screening-next")) if finals else {}
    if finals: used.append(("finals", fin_file))
    final, why, missing = {}, {}, []
    for s in (*r4.RUNTIMES, r4.RAW):
        b = base[s]
        if s in finals:                                      # looked up first: a runtime's last round, scored by write-final
            name = finals[s]; t = None if name == "its defaults" else cand.get(name)
            if name != "its defaults" and (t is None or t[0].rt != b.rt): die(f"{fin_file}: {s} stops and keeps {name}, and no trials file of rounds 3 to 5 or of configs/screening-next has such a trial of {b.rt}")
            if t: used += [(f"trials of {name}", f) for f in t[1]]
            final[s], why[s] = (r3.changes(t[0], b) or None) if t else None, f"{os.path.relpath(fin_file, cfg)}: {name}"
            continue
        if b.rt in ran:
            rank = [r for r in ranked(res, b.rt, b.name) if r.name not in side_names(b.rt, s)]; top = rank[0]
            final[s], why[s] = (r3.changes(cur[top.name], b) if top.name != b.name else None), f"round 5 run: {top.name}, score {top.score:.3f}"
            continue
        f, name, prev = next(((f, d[s], prev) for f, d, prev in stops if s in d), (None, None, None))
        if f is None: missing.append(s); continue
        t = None if name == "its defaults" else prev.get(name)
        if name != "its defaults" and (t is None or t.rt != b.rt): die(f"{f}: {s} stops and keeps {name}, and the trials of the round before have no such trial of {b.rt}")
        final[s], why[s] = (r3.changes(t, b) or None) if t else None, f"{os.path.relpath(f, cfg)}: {name}"
    line = lambda s: [r3.line(f"{s}-final", base[s], final[s])] if final.get(s) else []
    if missing:
        print("\n".join(l for s in final for l in line(s) or [f"{s}-base: its defaults"]))
        die(f"{', '.join(missing)}: no \"stops and keeps\" line in {', '.join(os.path.relpath(f, cfg) for f, _ in looked)} and no final setup from a run, so its feedback rounds "
            f"have to run first; no defaults are assumed. Nothing is written.")
    body = [l for s in (*r4.RUNTIMES, r4.RAW) for l in [base[s].raw, *line(s), *([r4.twin(base[s])] if s in r4.AA else [])]]
    want = r4.pairs({s: f"{s}-final" if final[s] else f"{s}-base" for s in r4.RUNTIMES})
    sha = []
    for label, f in used:
        with open(f, "rb") as fh: sha.append(f"{label}: sha256 {hashlib.sha256(fh.read()).hexdigest()}")
    made = ["Made by scripts/finetune_trials.py make-comparison. The rules are those of docs/feedback-rounds.md.", *sha]; fin = [f"{s}: {why[s]}" for s in why]
    out = "\n".join([f"# {l}" for l in ["Comparison trials: name|binary|runtime|ENV=VAL;ENV2=VAL2", *made, *fin]] + body + [f"# contrast: {x}" for x in want]) + "\n"
    aa = r4.aa_text(r3.bases(r3.parse(out, "the file made"), "the file made"))
    check_comparison(out, "the file made", known, aa, cfg)
    with open(a.decisions, "x") as fh: fh.write("\n".join(["# Decisions: finetune_trials.py make-comparison", "", *(f"- {l}" for l in made + fin), ""]) + "\n")
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    with open(a.out, "x") as fh: fh.write(out)
    with open(aa_file, "x") as fh: fh.write(aa)
    print("\n".join([*fin, f"{a.out}: {len(r4.active(out))} trials, {len(want)} contrasts", f"{aa_file}: {len(r4.active(aa))} trials, {len(r4.AA)} contrasts, scored outside the Holm family"]))


def candidate_files(cfg):
    """Rounds 3 to 5 and every configs/screening-next/*.trials file, the candidate trials the launcher pins once finals.md is there."""
    files = [os.path.join(cfg, f"round{n}", "trials") for n in (3, 4, 5)]
    files += sorted(glob.glob(os.path.join(cfg, "screening-next", "*.trials")))
    return [f for f in files if os.path.isfile(f)]


def with_tested(known, cfg):
    """The trials of rounds 1 and 2 plus the candidate files. A name that already means the same line is one trial; a name that means another line is kept under a second name, so its value still counts as tested."""
    out, n = dict(known), 0
    for f in candidate_files(cfg):
        for name, t in r3.parse(r3.read(f), f).items():
            have = out.get(name)
            if have is not None and have.raw == t.raw: continue
            if have is None: out[name] = t; continue
            n += 1; key = f"cand-{n}-{name}"
            while key in out: n += 1; key = f"cand-{n}-{name}"
            if key.endswith("-base"): key = key[:-len("-base")] + "-value"
            out[key] = t._replace(name=key)
    return out


def check_comparison(text, where, known, aa=None, configs=None):
    cfg = configs or os.path.join(r3.ROOT, "configs")
    r4.check("comparison", text, where, with_tested(known, cfg), aa)


# --- finals.md: one "stops and keeps" line per runtime, written from the scored last round of that runtime (docs/feedback-rounds.md: "the best score of the last round") ---
FINALS = os.path.join(r3.ROOT, "configs", "screening-next", "finals.md")
FINALS_HEAD = ["# The final setup of each runtime, looked up first by finetune_trials.py make-comparison. One line per runtime, each written by",
               "# finetune_trials.py write-final from the scored last round of that runtime (report and trials file named by their sha256); never typed by hand.",
               "# A runtime without a line here falls back to the decisions files of rounds 3 to 5."]
URING_LINE = "- uring: raw io_uring is the untuned floor (A7, Ahmed 2026-12-18), so uring stops and keeps its defaults"
CELL = re.compile(r"\|\s*([^|\s]+)\s*\|\s*([^|\s]+)\s*\|\s*([^|\s]+)\s*\|\s*([a-z0-9]+)\s*\|[^|]*\|\s*([^|]*?)\s*\|[^|]*\|[^|]*\|\s*([^|]+?)\s*\|\s*$")


def cell_ratio(cell, where):
    """The p99 ratio of one cell, or None when the cell is not a number (n/a, -). A number that is not finite and above 0 is refused, including 0.000 and 1.2.3."""
    part = cell.split()[0] if cell.split() else ""
    if part in ("", "-", "n/a"): return None
    try: x = float(part)
    except ValueError: die(f"{where}: a ratio that is not finite and above 0: {part}")
    if not (math.isfinite(x) and x > 0): die(f"{where}: a ratio that is not finite and above 0: {part}")
    return x


def report_cells(text, where, runtime):
    """{host: {(trial, base, workload): (ratio or None, verdict)}} of one pass whose label names the runtime. A verdict may hold a comma. Two such passes are refused."""
    out, host, labels = {}, None, set()
    for l in text.splitlines():
        if l.startswith("## "): host = l[3:].strip(); out[host] = {}; continue
        m = CELL.match(l) if host else None
        if not m or m[2] == "knob" or runtime not in m[1].split("-"): continue
        labels.add(m[1]); out[host][m[2], m[3], m[4]] = (cell_ratio(m[5], where), m[6].strip())
    if len(labels) > 1: die(f"{where}: {runtime}'s rows come from two passes ({', '.join(sorted(labels))})")
    return out


def score_of(rows): return round(max(math.exp(sum(map(math.log, r)) / len(r)) for r in rows), 3)


def rows_from_cells(cells, trial, base, wl, where):
    """One row of ratios per host. A planned cell that is missing, or whose ratio is not a number, is refused."""
    rows = []
    for h, tab in cells.items():
        row = []
        for w in wl:
            cell = tab.get((trial, base, w))
            if cell is None or cell[0] is None: die(f"{where}: {trial} {w} on {h} is missing or not numeric")
            row.append(cell[0])
        rows.append(row)
    return rows


def load_index(path, runtime, where):
    """(hosts, {(host, trial, workload): [p99]}) of one pass of the runtime in an index.csv beside the report, or dies."""
    buckets, labels = collections.defaultdict(list), set()
    with open(path, newline="") as fh:
        rdr = csv.DictReader(fh); need = {"host", "label", "trial", "workload", "p99_ns"}
        if not rdr.fieldnames or not need <= set(rdr.fieldnames): die(f"{where}: index.csv needs the columns {', '.join(sorted(need))}")
        for r in rdr:
            if runtime not in (r.get("label") or "").split("-"): continue
            labels.add(r["label"])
            try: x = float(r["p99_ns"])
            except (TypeError, ValueError): die(f"{where}: index.csv p99_ns is not finite and above 0: {r.get('p99_ns')}")
            if not (math.isfinite(x) and x > 0): die(f"{where}: index.csv p99_ns is not finite and above 0: {r['p99_ns']}")
            buckets[r["host"], r["trial"], r["workload"]].append(x)
    if len(labels) > 1: die(f"{where}: {runtime}'s rows come from two passes ({', '.join(sorted(labels))})")
    hosts = sorted({h for h, _, _ in buckets})
    if len(hosts) < 2: die(f"{where}: index.csv needs at least two hosts; it has {hosts}")
    return hosts, buckets


def rows_from_index(loaded, trial, base, wl, where):
    """Ratios from the raw p99s, v._eff per host and workload, the same ratio the rounds score."""
    hosts, buckets = loaded; rows = []
    for h in hosts:
        row = []
        for w in wl:
            a, b = buckets.get((h, trial, w)), buckets.get((h, base, w))
            if not a or not b: die(f"{where}: {trial} {w} on {h} is missing or not numeric")
            x = v._eff(a, b)
            if not (math.isfinite(x) and x > 0): die(f"{where}: a ratio that is not finite and above 0: {x}")
            row.append(x)
        rows.append(row)
    return rows


def scored(rt, text, trials, where):
    """(base, ranked results, rounded) of the setups of a runtime. The score is the worst host of the geometric mean of the p99 ratios.
    index.csv beside the report supplies the unrounded ratios; without it the three-digit ratios are used and rounded is true. A planned cell that is missing or not numeric is refused, and so is a report in which no setup can be scored."""
    cells = report_cells(text, where, rt); base = next((b for b in r3.bases(trials, where).values() if r4.short(b) == rt), None)
    if base is None: die(f"{where}: the trials file has no {rt}-base")
    wl, runtime = r4.planned(base.rt), base.rt
    if len(cells) < 2: die(f"{where}: the report needs a section for each of at least two hosts; it has {sorted(cells)}")
    index = os.path.join(os.path.dirname(os.path.abspath(where)), "index.csv")
    raw = load_index(index, rt, where) if os.path.isfile(index) else None
    out = []
    for t in trials.values():
        if t.rt != runtime or t is base: continue
        rows = rows_from_cells(cells, t.name, base.name, wl, where)
        if raw is not None: rows = rows_from_index(raw, t.name, base.name, wl, where)
        worse = [w for w in wl if all(h.get((t.name, base.name, w), (0, ""))[1] == "WORSE" for h in cells.values())]
        out.append(Result(t.name, runtime, score_of(rows), worse, len(r3.changes(t, base))))
    if not out: die(f"{where}: the trials file has no setup of {rt} besides its defaults")
    return base, ranked({r.name: r for r in out}, runtime, base.name), raw is None


def sha(f):
    with open(f, "rb") as fh: return hashlib.sha256(fh.read()).hexdigest()


def write_final(a):
    rt = a.runtime
    if rt == r4.RAW: line = URING_LINE
    else:
        if rt not in r4.RUNTIMES: die(f"{rt}: not a runtime of the comparison ({', '.join((*r4.RUNTIMES, r4.RAW))})")
        if not (a.report and a.trials and a.run_id): die("--report, --trials and --run-id are needed")
        if not re.fullmatch(r"art2-(r[1-5]|rcmp|rnext)-[0-9]+-[0-9]+", a.run_id): die(f"{a.run_id}: not a run id (art2-rnext-<n>-<n>)")
        trials = r3.parse(r3.read(a.trials), a.trials); base, rank, rounded = scored(rt, r3.read(a.report), trials, a.report); top = rank[0]
        what = "its defaults" if top.name == base.name else top.name
        why = "the defaults are best" if top.name == base.name else f"score {top.score:.3f}, the worst host of the geometric mean of the p99 ratios to {base.name}"
        if rounded: why += "; ratios: rounded"
        line = f"- {rt}: {what}: {why}; run {a.run_id}; report sha256 {sha(a.report)}; trials sha256 {sha(a.trials)}; so {rt} stops and keeps {what}"
    old = r3.read(a.finals).splitlines() if os.path.exists(a.finals) else []
    keep = [l for l in old if l and not l.startswith("#") and not re.match(rf"- {rt}:", l)]
    body = sorted([*keep, line], key=lambda l: l.split(":")[0]); text = "\n".join([*FINALS_HEAD, *body]) + "\n"
    if len(STOPS.findall(text)) != len(body): die(f"{a.finals}: a line that make-comparison would not read as a \"stops and keeps\" line")     # nothing is written then
    os.makedirs(os.path.dirname(os.path.abspath(a.finals)), exist_ok=True); tmp = a.finals + ".tmp"
    with open(tmp, "w") as fh: fh.write(text)
    os.replace(tmp, a.finals); print(line)


def main(argv):
    p = argparse.ArgumentParser(allow_abbrev=False); sub = p.add_subparsers(dest="verb", required=True)
    c = sub.add_parser("make-comparison", allow_abbrev=False); c.add_argument("--round5-run", required=True); c.add_argument("--configs")
    c.add_argument("--out", required=True); c.add_argument("--decisions", required=True)
    w = sub.add_parser("write-final", allow_abbrev=False); w.add_argument("--runtime", required=True); w.add_argument("--report"); w.add_argument("--trials")
    w.add_argument("--run-id"); w.add_argument("--finals", default=FINALS)
    for verb in ("make-round4", "make-round5", "check"):
        m = sub.add_parser(verb, allow_abbrev=False)
        if verb == "check": m.add_argument("kind", choices=("round4", "round5", "comparison")); m.add_argument("file")
        else: m.add_argument("--out", required=True); m.add_argument("--decisions", required=True)
        m.add_argument("--round1-trials", default=r3.KNOWN[0]); m.add_argument("--round2-trials", default=r3.KNOWN[1]); m.add_argument("--round3-trials")
        m.add_argument("--round4-trials"); m.add_argument("--round3-run"); m.add_argument("--round4-run")
    a = p.parse_args(argv)
    if a.verb == "make-comparison": return make_comparison(a)
    if a.verb == "write-final": return write_final(a)
    if a.verb == "check" and a.kind == "comparison": return check_comparison(r3.read(a.file), a.file, r3.known(r3.KNOWN), r4.aa_beside(a.file))
    need = {"make-round4": ("round3_run", "round3_trials"), "make-round5": ("round3_trials", "round4_run", "round4_trials"), "check": ("round3_trials",)}[a.verb]
    for k in need:
        if not getattr(a, k): die(f"--{k.replace('_', '-')} is needed")
    if a.verb != "check": return make(a)
    earlier = [r3.known([a.round1_trials, a.round2_trials]), r3.parse(r3.read(a.round3_trials), a.round3_trials)]
    if a.kind == "round5":
        if not a.round4_trials: die("--round4-trials is needed")
        earlier.append(r3.parse(r3.read(a.round4_trials), a.round4_trials))
    check(a.kind, r3.read(a.file), a.file, earlier)


if __name__ == "__main__": main(sys.argv[1:])

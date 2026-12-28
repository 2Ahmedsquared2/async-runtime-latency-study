#!/usr/bin/env python3
"""The tables of a run of ROUND=tput TPUT_STAGE=floor (docs/floor-profile.md).

Usage: floor_table.py medians HOST.jsonl        trial and median highest rate, a line each: what scripts/floor_run.sh reads. A median of 0 is no rate
       floor_table.py report HOST_DIR HOST_DIR  both hosts; each folder holds host-<i>.jsonl, floor/ and env.txt

One folder given twice, and hosts whose env.txt names another launch or commit or the same host, are refused. What env.txt does not show is said in the
first line. A run that stands twice, in one file or in both, costs that file its searches, and a repetition counted twice its second line.
What was not measured is a line with NO RESULT. A file that is missing or cannot be read costs only its own lines: everything else is
printed first, then the error, and the status is 1.
The hosts are never pooled. Exploratory: the last lines say what the two questions of the page came to, and no trial is ranked.
"""
import collections, glob, json, math, os, pathlib, re, statistics, sys

RUNS = 20   # searches for the highest rate, a trial on a host
REPS = 3    # profiles at a rate, and counts at a part of the highest rate
PARTS = (50, 75, 90, 100)
FIXED = 137073   # the lower rate of the profiles, the same on every host
SPINS = ("rt2-base", "rt2-noahead")   # busy with nothing to do, so scripts/perf_profile.sh leaves them out
RATE_FROM = ("rt2-park", "tokio-base")   # 90% of the lower median of these two is the higher rate of the profiles
OUTSIDE = ("runtime", "program", "other user code")
NONE = "NO RESULT"
TRIALS = pathlib.Path(__file__).resolve().parent.parent / "configs/throughput/floor.trials"
BROKEN = (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError, ArithmeticError)   # what a missing or damaged file raises


def refuse(what, *figures):
    """json reads NaN and Infinity, and max and min can drop a NaN without a word."""
    for x in figures:
        if not (math.isfinite(x) and x >= 0):
            raise ValueError(f"{what} is {x}")


def name_of(r):
    if not isinstance(r["trial"], str):
        raise ValueError(f"a trial is called {r['trial']}")
    return r["trial"]


def highest(path, seen=None):
    """trial -> (median highest rate, runs, runs whose highest rate is only a lower bound)
    seen: where each record read so far stands, over both hosts. A record that stands twice is one run, also under another round (rep)."""
    got, seen = collections.defaultdict(list), {} if seen is None else seen
    with open(path) as f:
        for n, line in enumerate(f, 1):
            r = json.loads(line)
            refuse(f"a highest rate of {name_of(r)}", r["mst1ms"])
            here = f"{path}, line {n}"
            first = seen.setdefault(json.dumps({k: v for k, v in r.items() if k != "rep"}, sort_keys=True), here)
            if first != here:
                raise ValueError(f"line {n} is the same record as {first}")
            got[r["trial"]].append((r["mst1ms"], r["mst_capped"] or r["gen_limited"]))
    out = {t: (statistics.median(m for m, _ in v), len(v), sum(b for _, b in v)) for t, v in got.items()}
    for t, (m, *_) in out.items():
        refuse(f"the median highest rate of {t}", m)   # the sum of two finite rates can be too large
    return out


def held(r):
    """The generator was on time, no echo was lost, p99 is at most 1 ms, and at least 99% of the offered rate came back."""
    return bool(r["valid"]) and r["lost"] == 0 and r["p99"] <= 1_000_000 and r["achieved"] * 100 >= r["offered"] * 99


def shares_of(s):
    """One trial of a shares.json. The samples and /proc/stat do not agree on the busy time, so a share has a lower and an upper figure."""
    for k in ("busy", "sample_ms", "server_cpu_ms", "offered", "achieved", "p99", "lost"):
        refuse(k, s[k])
    for k, n in s["rows"].items():
        refuse(f"the row {k}", n)
    busy, cpu = s["busy"] * s["sample_ms"], s["server_cpu_ms"]
    out = sum(s["rows"].get(r, 0) for r in OUTSIDE) * s["sample_ms"]
    unknown = s["rows"].get("unknown", 0) * s["sample_ms"]
    return {"lower": 100 * out / max(busy, cpu), "upper": 100 * out / min(busy, cpu), "unknown": 100 * (out + unknown) / min(busy, cpu),
            "gap": 100 * (cpu - busy) / cpu, "valid": bool(s["valid"]), "held": held(s)}


def profiles(d, errors):
    """the rates that were tried, and (rate, trial) -> the shares of each repetition"""
    rates, got = set(), collections.defaultdict(list)
    for p in sorted(glob.glob(os.path.join(d, "floor", "profile-*-*"))):
        m = re.search(r"profile-(\d+)-\d+$", p)
        if not m:
            continue
        rates.add(int(m[1]))   # also without a table in it: then every trial at this rate failed
        path = os.path.join(p, "shares.json")
        if not os.path.exists(path):
            continue
        try:
            with open(path) as f:
                trials = json.load(f).items()
        except BROKEN as e:
            errors.append(f"{path}: {type(e).__name__}: {e}")
            continue
        for t, s in trials:
            try:
                got[int(m[1]), t].append(shares_of(s))
            except BROKEN as e:
                errors.append(f"{path}: {t}: {type(e).__name__}: {e}")
    return sorted(rates), got


def counts(d, errors):
    """(trial, part) -> the runs that counted, one for each repetition"""
    got, path = collections.defaultdict(list), os.path.join(d, "floor", "counts.jsonl")
    try:
        with open(path) as f:
            lines = f.readlines()
    except BROKEN as e:
        errors.append(f"{path}: {type(e).__name__}: {e}")
        return got
    for i, line in enumerate(lines, 1):
        try:
            r = json.loads(line)
            run, c = r["run"], r["run"]["calls"]
            for k in ("offered", "achieved", "p99", "lost", "echoes", "ask_ns", "server_cpu_ms"):
                refuse(k, run[k])
            refuse("a count", r["rep"], c["reads"], c["epolls"], c["asked"], *c["waiting"])
            if any(x["rep"] == r["rep"] for x in got.get((name_of(run), r["part"]), [])):
                raise ValueError(f"{run['trial']} at {r['part']}% has two counts of repetition {r['rep']}")
            got[name_of(run), r["part"]].append({
                "rep": r["rep"], "held": held(run), "valid": bool(run["valid"]), "kept": run["achieved"] / run["offered"], "p99": run["p99"], "lost": run["lost"],
                "found": collections.Counter({k: n for k, n in enumerate(c["waiting"], 1)}), "echoes": run["echoes"], "reads": c["reads"],
                "epolls": c["epolls"], "asked_ms": c["asked"] * run["ask_ns"] / 1e6, "cpu_ms": run["server_cpu_ms"]})
        except BROKEN as e:
            errors.append(f"{path}, line {i}: {type(e).__name__}: {e}")
    return got


def table(head, lines):
    print("| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for l in lines:
        print("| " + " | ".join(l) + " |")
    print()


def span(v, key):
    return f"{min(x[key] for x in v):.1f} to {max(x[key] for x in v):.1f}"


def ratio(hosts, a, b):
    """a over b on each host. None where a run is missing, where a median is 0 or where b is only a lower bound."""
    out = []
    for h in hosts:
        if a not in h or b not in h or h[a][1] < RUNS or h[b][1] < RUNS or h[b][2] or not h[a][0] or not h[b][0]:
            return None
        out.append((h[a][0] / h[b][0], h[a][2] > 0))
    return out


def at_least(r, limit):
    """yes and no only when both hosts say so. A lower bound can say yes and never no."""
    if r is None:
        return NONE
    if all(x >= limit for x, _ in r):
        return "yes"
    if all(x < limit and not bound for x, bound in r):
        return "no"
    return "open"


def highest_table(hosts, trials):
    print("## Highest rate with a p99 of at most 1 ms, median of a host\n")
    lines = []
    for t in trials:
        l = [t]
        for h in hosts:
            m, n, bound = h.get(t, (0, 0, 0))
            base = h.get("rt2-base", (0, 0, 0))[0]
            l += [f"{m:,.0f}" if m else NONE, f"{n}" + (f", {bound} a lower bound" if bound else ""), f"{m / base:.2f}" if m and base else "-"]
        lines.append(l)
    table(["trial", "host 0", "runs", "over rt2-base", "host 1", "runs", "over rt2-base"], lines)


def profile_table(hosts, shares, trials):
    print("## Percent of the busy server core outside the kernel, lowest and highest repetition\n")
    print("The busy time is known from the samples and from /proc/stat. Lower divides by the longer of the two, upper by the shorter. With unknown:")
    print("upper, if every sample without a name were outside too. Gap: how much longer /proc/stat is, in percent of it. Rates in requests a second.\n")
    lines = []
    for i, (rates, s) in enumerate(shares):
        for rate in sorted({FIXED, *rates}):
            for t in [t for t in trials if t not in SPINS or (rate, t) in s]:
                v = s.get((rate, t), [])
                late, slow = sum(not x["valid"] for x in v), sum(x["valid"] and not x["held"] for x in v)
                note = f"{len(v)} of {REPS}" + (f", {REPS - len(v)} missing" if len(v) < REPS else "")
                note += (f", {late} not valid" if late else "") + (f", {slow} did not hold the rate" if slow else "")
                lines.append([str(i), f"{rate:,}", t, *([span(v, k) for k in ("lower", "upper", "unknown", "gap")] if v else [NONE, "-", "-", "-"]), note])
        if not set(rates) - {FIXED} and right_rate(hosts[i]) != FIXED:
            note = f"0 of {REPS}, {REPS} missing" if right_rate(hosts[i]) else "the rate is not known"
            lines.append([str(i), "90% of the lower maximum", "every trial", NONE, "-", "-", "-", note])
    table(["host", "rate", "trial", "lower", "upper", "with unknown", "gap", "repetitions"], lines)


def count_table(found, trials):
    print("## Messages that a read found waiting, percent of the reads that found any\n")
    print("The rate is a part of the trial's own median highest rate on that host. Only runs that held their rate are in it. The counter: the time of")
    print("its own calls that ask how much is left, in percent of the CPU time of the server.\n")
    lines, apart = [], []
    for i, c in enumerate(found):
        for t in trials:
            for part in PARTS:
                every = sorted(c.get((t, part), []), key=lambda r: r["rep"])
                runs = [r for r in every if r["held"]]
                w = sum((r["found"] for r in runs), collections.Counter())
                echoes, cpu, all_ = sum(r["echoes"] for r in runs), sum(r["cpu_ms"] for r in runs), sum(w.values())
                cells = [NONE] + ["-"] * 7
                if all_ and echoes:
                    cells = [f"{100 * sum(n for k, n in w.items() if lo <= k <= hi) / all_:.1f}" for lo, hi in ((1, 1), (2, 2), (3, 4), (5, 10**9))]
                    cells += [f"{sum(k * n for k, n in w.items()) / all_:.2f}", *(f"{sum(r[k] for r in runs) / echoes:.2f}" for k in ("reads", "epolls"))]
                    cells.append(f"{100 * sum(r['asked_ms'] for r in runs) / cpu:.1f}" if cpu else "-")
                n = f"{len(runs)} of {REPS}"
                lines.append([str(i), t, f"{part}%", *cells, n if len(runs) >= REPS else f"**{n}**"])
                apart += [[str(i), t, f"{part}%", str(r["rep"]), f"{r['kept']:.3f}", f"{r['p99'] / 1000:.0f}", str(r["lost"]), "yes" if r["valid"] else "**no**"]
                          for r in every if not r["held"]]
    table(["host", "trial", "of its highest", "1", "2", "3 to 4", "more", "mean", "reads an echo", "epoll_wait an echo", "the counter, %", "runs that held"], lines)
    if apart:
        print("## Runs that counted and did not hold their rate\n")
        print("Not in the table above: under 99% of the offered rate, a p99 over 1 ms, an echo lost, or the generator late.\n")
        table(["host", "trial", "of its highest", "repetition", "achieved / offered", "p99 us", "lost", "generator on time"], apart)


def why_no_rate(h):
    """Why the rate of the 25% rule is not known on this host: too few runs, one among them that is only a lower bound, or a median of 0."""
    why = []
    for t in RATE_FROM:
        m, n, bound = h.get(t, (0, 0, 0))
        if n < RUNS:
            why.append(f"{t} has {n} runs and not {RUNS}")
        if bound:
            why.append(f"{bound} of the {n} runs of {t} are only a lower bound")
        if n and not int(m) * 9 // 10:
            why.append(f"the median of {t} is no rate")
    return why


def right_rate(h):
    """The rate that the 25% rule asks for, worked out as scripts/floor_run.sh does. It can be under FIXED, so the highest rate found is not it.
    None when why_no_rate has a reason."""
    return None if why_no_rate(h) else min(int(h[t][0]) for t in RATE_FROM) * 9 // 10


def rules(hosts, shares):
    print("## The rules of docs/floor-profile.md\n")
    null = at_least(ratio(hosts, "null-et", "rt2-base"), 1.2)
    print(f"- null-et at 1.2 times rt2-base or more, on both hosts: {null}")
    park = ratio(hosts, "null-et", "rt2-park")
    print("  null-et over rt2-park, which sleeps as null-et does: " + (" and ".join(("at least " if bound else "") + f"{x:.2f}" for x, bound in park) if park else NONE))
    top = [s.get((right_rate(h), "rt2-park"), []) for h, (_, s) in zip(hosts, shares)]
    if any(len(v) < REPS or not all(x["held"] for x in v) for v in top):   # held: also that the generator was on time
        out = NONE
    elif all(x["lower"] > 25 for v in top for x in v):
        out = "yes"
    elif all(x["unknown"] <= 25 for v in top for x in v):
        out = "no"
    else:
        out = "open"
    print(f"- rt2-park over 25% outside the kernel at 90% of the lower maximum, in every repetition on both hosts: {out}")
    for i, why in enumerate(map(why_no_rate, hosts)):
        if why:
            print(f"  the 90% rate of host {i} is not known: {', '.join(why)}")
    said = (null, out)
    end = "refuted" if "yes" in said else "stands" if said == ("no", "no") else NONE if NONE in said else "open"
    print(f"- so \"the kernel, and not rt2, limits the echo rate\": {end}")
    print(f"- null-batch at 1.5 times null-et or more, on both hosts (joined writes are worth building): {at_least(ratio(hosts, 'null-batch', 'null-et'), 1.5)}")


def report(dirs):
    """Prints everything there is and returns what could not be read. Two folders that are no two hosts of one launch end it before that."""
    import one_launch   # here, because the host that is measured has only this script, for `medians`
    if len({os.path.realpath(d) for d in dirs}) < len(dirs):
        sys.exit("error: both hosts are the same folder")
    wrong, unchecked = one_launch.compare({f"host {i}": os.path.join(d, "env.txt") for i, d in enumerate(dirs)})
    if wrong:
        sys.exit("\n".join(f"error: {w}" for w in wrong))
    if unchecked:
        print(one_launch.note(unchecked) + "\n")
    errors, hosts, failed, seen = [], [], [], {}
    for i, d in enumerate(dirs):
        paths = sorted(glob.glob(os.path.join(d, "host-*.jsonl")))
        path = paths[0] if paths else os.path.join(d, "host-*.jsonl")
        try:
            hosts.append(highest(path, seen))
        except BROKEN as e:
            hosts.append({})
            errors.append(f"{path}: {type(e).__name__}: {e}")
        status = pathlib.Path(d, "floor", "status.txt")
        if status.exists():
            failed += [f"- host {i}: {l}" for l in status.read_text().splitlines()]
    shares, found = [profiles(d, errors) for d in dirs], [counts(d, errors) for d in dirs]
    listed = [l.split("|")[0] for l in TRIALS.read_text().splitlines() if l and not l.startswith("#")]
    seen = {t for h in hosts for t in h} | {t for _, s in shares for _, t in s} | {t for c in found for t, _ in c}
    trials = listed + sorted(seen - set(listed))
    highest_table(hosts, trials)
    profile_table(hosts, shares, trials)
    count_table(found, trials)
    if failed:
        print("## What failed on a host\n\n" + "\n".join(failed) + "\n")
    rules(hosts, shares)
    return errors


def main(a):
    if len(a) == 2 and a[0] == "medians":
        try:
            for t, (m, *_) in highest(a[1]).items():
                if int(m):
                    print(t, int(m))
        except BROKEN as e:
            sys.exit(f"error: {a[1]}: {type(e).__name__}: {e}")
    elif len(a) == 3 and a[0] == "report":
        errors = report(a[1:])
        if errors:
            sys.exit("\n".join(f"error: {e}" for e in errors))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])

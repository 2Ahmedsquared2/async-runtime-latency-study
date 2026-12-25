#!/usr/bin/env python3
"""The tables of a run of ROUND=tput TPUT_STAGE=floor (docs/floor-profile.md).

Usage: floor_table.py medians HOST.jsonl        trial and median highest rate, a line each: what scripts/floor_run.sh reads
       floor_table.py report HOST_DIR HOST_DIR  both hosts; each folder holds host-<i>.jsonl and floor/

The hosts are never pooled. Exploratory: the last lines say what the two questions of the page came to, and no trial is ranked.
"""
import collections, glob, json, os, re, statistics, sys

RUNS = 20
OUTSIDE = ("runtime", "program", "other user code")


def highest(path):
    """trial -> (median highest rate, runs, runs whose highest rate is only a lower bound)"""
    got = collections.defaultdict(list)
    with open(path) as f:
        for line in f:
            r = json.loads(line)
            got[r["trial"]].append((r["mst1ms"], r["mst_capped"] or r["gen_limited"]))
    return {t: (statistics.median(m for m, _ in v), len(v), sum(b for _, b in v)) for t, v in got.items()}


def profiles(d):
    """(rate, trial) -> [(percent outside the kernel, the same with unknown added, valid)], one for each repetition"""
    got = collections.defaultdict(list)
    for p in sorted(glob.glob(os.path.join(d, "floor", "profile-*", "shares.json"))):
        rate = int(re.search(r"profile-(\d+)-\d+$", os.path.dirname(p))[1])
        with open(p) as f:
            for t, s in json.load(f).items():
                out = sum(s["rows"].get(r, 0) for r in OUTSIDE)
                got[rate, t].append((100 * out / s["busy"], 100 * (out + s["rows"].get("unknown", 0)) / s["busy"], s["valid"]))
    return got


def counts(d):
    """(trial, part) -> (reads by messages found, valid runs, runs), summed over the repetitions"""
    got = collections.defaultdict(lambda: [collections.Counter(), 0, 0])
    with open(os.path.join(d, "floor", "counts.jsonl")) as f:
        for line in f:
            r = json.loads(line)
            c = got[r["run"]["trial"], r["part"]]
            c[0].update({i + 1: n for i, n in enumerate(r["run"]["calls"]["waiting"])})
            c[1] += r["run"]["valid"]
            c[2] += 1
    return got


def table(head, lines):
    print("| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for l in lines:
        print("| " + " | ".join(l) + " |")
    print()


def span(values):
    return f"{min(values):.1f} to {max(values):.1f}"


def ratio(hosts, a, b):
    """a over b on each host. None where a run is missing or where b is only a lower bound."""
    out = []
    for h in hosts:
        if a not in h or b not in h or h[a][1] < RUNS or h[b][1] < RUNS or h[b][2]:
            return None
        out.append((h[a][0] / h[b][0], h[a][2] > 0))
    return out


def at_least(r, limit):
    """yes and no only when both hosts say so. A lower bound can say yes and never no."""
    if r is None:
        return "NO RESULT"
    if all(x >= limit for x, _ in r):
        return "yes"
    if all(x < limit and not bound for x, bound in r):
        return "no"
    return "open"


def report(dirs):
    hosts = [highest(sorted(glob.glob(os.path.join(d, "host-*.jsonl")))[0]) for d in dirs]
    shares = [profiles(d) for d in dirs]
    found = [counts(d) for d in dirs]
    trials = list(hosts[0])
    print("## Highest rate with a p99 of at most 1 ms, median of a host\n")
    lines = []
    for t in sorted(trials):
        l = [t]
        for h in hosts:
            m, n, bound = h.get(t, (0, 0, 0))
            base = h.get("rt2-base", (0, 0, 0))[0]
            l += [f"{m:,.0f}", f"{n}" + (f", {bound} a lower bound" if bound else ""), f"{m / base:.2f}" if base else "-"]
        lines.append(l)
    table(["trial", "host 0", "runs", "over rt2-base", "host 1", "runs", "over rt2-base"], lines)

    print("## Percent of the busy server core outside the kernel, lowest and highest repetition\n")
    print("In brackets: the same if every sample without a name were outside too. Rates in requests a second.\n")
    lines = []
    for i, s in enumerate(shares):
        for (rate, t), v in sorted(s.items()):
            bad = sum(not ok for *_, ok in v)
            lines.append([str(i), f"{rate:,}", t, f"{span([a for a, *_ in v])} ({span([b for _, b, _ in v])})", f"{len(v)}" + (f", {bad} not valid" if bad else "")])
    table(["host", "rate", "trial", "outside the kernel", "repetitions"], lines)

    print("## Messages that a read found waiting, percent of the reads that found any\n")
    print("The rate is a part of the trial's own median highest rate on that host.\n")
    lines = []
    for i, c in enumerate(found):
        for (t, part), (w, ok, n) in sorted(c.items()):
            all_, some = sum(w.values()), lambda lo, hi: sum(n for k, n in w.items() if lo <= k <= hi)
            if not all_:
                raise ValueError(f"host {i}: {t} at {part}%: no read found a message")
            mean = sum(k * n for k, n in w.items()) / all_
            lines.append([str(i), t, f"{part}%", *(f"{100 * some(*p) / all_:.1f}" for p in ((1, 1), (2, 2), (3, 4), (5, 10**9))), f"{mean:.2f}", f"{ok} of {n}"])
    table(["host", "trial", "of its highest", "1", "2", "3 to 4", "more", "mean", "valid runs"], lines)

    print("## The rules of docs/floor-profile.md\n")
    null = at_least(ratio(hosts, "null-et", "rt2-base"), 1.2)
    print(f"- null-et at 1.2 times rt2-base or more, on both hosts: {null}")
    top = []
    for s in shares:
        rates = [r for r, t in s if t == "rt2-park"]
        top.append(s[max(rates), "rt2-park"] if rates else [])
    if any(len(v) < 3 or not all(ok for *_, ok in v) for v in top):
        out = "NO RESULT"
    elif all(a > 25 for v in top for a, *_ in v):
        out = "yes"
    elif all(b <= 25 for v in top for _, b, _ in v):
        out = "no"
    else:
        out = "open"
    print(f"- rt2-park over 25% outside the kernel at the higher rate, in every repetition on both hosts: {out}")
    said = (null, out)
    end = "refuted" if "yes" in said else "stands" if said == ("no", "no") else "NO RESULT" if "NO RESULT" in said else "open"
    print(f"- so \"the kernel, and not rt2, limits the echo rate\": {end}")
    print(f"- null-batch at 1.5 times null-et or more, on both hosts (joined writes are worth building): {at_least(ratio(hosts, 'null-batch', 'null-et'), 1.5)}")


def main(a):
    try:
        if len(a) == 2 and a[0] == "medians":
            for t, (m, *_) in highest(a[1]).items():
                print(t, int(m))
        elif len(a) == 3 and a[0] == "report":
            report(a[1:])
        else:
            sys.exit(__doc__)
    except (OSError, ValueError, KeyError, IndexError) as e:
        sys.exit(f"error: {type(e).__name__}: {e}")


if __name__ == "__main__":
    main(sys.argv[1:])

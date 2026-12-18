#!/usr/bin/env python3
"""Judge scripts/bench_mini_base.sh: per load and workload, the ratio of each arm's median to main-a's, for p50, p99, p99.9
and for the rate (samples per second of the closed loop, higher is better). main-b over main-a is the A/A: the noise of this run.
A ratio inside the noise counts as no change. noise = the larger of the A/A deviation seen on that row and the floor of the
audit (projects/article-2/knowledge/audit-noise-and-wins-2026-12-18.md section 1, p99 at 10 v 10 runs, p99.9 twice that).
Exit 1 when branch or knob-empty is slower than main-a beyond the noise at p50, p99 or the rate; p99.9 is printed, not judged.
Usage: bench_mini_base_read.py index.csv"""
import csv, statistics, sys
from collections import defaultdict
FLOOR = {"spawn": .02, "wake": .19, "timer1ms": .11, "echo64": .10}   # audit section 1(b), worst of unpinned and pinned
rows = list(csv.DictReader(open(sys.argv[1])))
v = defaultdict(list)
for r in rows:
    k = (r["label"], r["workload"], r["trial"])
    v[k + ("p50",)].append(int(r["p50_ns"]))
    v[k + ("p99",)].append(int(r["p99_ns"]))
    v[k + ("p99.9",)].append(int(r["p999_ns"]))
    v[k + ("rate",)].append(int(r["count"]) / float(r["measure_s"]))
med = {k: statistics.median(x) for k, x in v.items()}
n = {k: len(x) for k, x in v.items()}
bad = 0
print("load | workload | metric | main-a | A/A (main-b) | branch | knob-empty | noise  (ratios to main-a; latency up = slower, rate down = slower)")
for (lab, wl) in sorted({(k[0], k[1]) for k in med}):
    for m in ("p50", "p99", "p99.9", "rate"):
        g = lambda t: med.get((lab, wl, t, m))
        a, b, br, ke = g("mini-main-a"), g("mini-main-b"), g("mini-branch"), g("mini-knob-empty")
        if None in (a, b, br, ke):
            print(f"{lab} | {wl} | {m} | MISSING ARM"); bad = 1; continue
        s = lambda x: (a / x if m == "rate" else x / a)   # above 1 is slower
        aa = s(b); floor = FLOOR[wl] * (2 if m == "p99.9" else 1); noise = max(abs(aa - 1), floor)
        out = []
        for x in (br, ke):
            r = s(x)
            out.append("slower" if r > 1 + noise else "faster" if r < 1 - noise else "no change")
            if out[-1] == "slower" and m != "p99.9": bad = 1
        print(f"{lab} | {wl} | {m} | {a:.0f} | {aa:.3f} | {s(br):.3f} {out[0]} | {s(ke):.3f} {out[1]} | +-{noise:.3f}, n={n[(lab, wl, 'mini-main-a', m)]}")
print("RESULT:", "FAIL: the branch is slower than main beyond the noise (see rows)" if bad else "PASS: no row slower beyond the noise")
sys.exit(bad)

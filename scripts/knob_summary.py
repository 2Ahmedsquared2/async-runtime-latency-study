#!/usr/bin/env python3
"""Findings table from a knob-sweep index.csv: per trial x workload, median of per-run
p50/p99/p99.9 and its delta vs the runtime baseline (<runtime>-base), with a 95% percentile
bootstrap CI on the difference of medians (seeded). Pilot use only; the paper's tests are
in src/analysis.rs. Usage: knob_summary.py results/v1-pilot/index.csv"""
import csv, random, statistics, sys
from collections import defaultdict
rows = list(csv.DictReader(open(sys.argv[1])))
g = defaultdict(lambda: defaultdict(list))
for r in rows:
    for k in ("p50_ns", "p99_ns", "p999_ns"):
        g[(r["trial"], r["workload"])][k].append(int(r[k]))
rng = random.Random(1)
def ci(a, b, n=2000):
    d = sorted(statistics.median(rng.choices(a, k=len(a))) - statistics.median(rng.choices(b, k=len(b))) for _ in range(n))
    return d[int(.025 * n)], d[int(.975 * n) - 1]
us = lambda x: f"{x/1000:.1f}"
print("| Trial | Workload | n | p50 us | Δp50 us [95% CI] | p99 us | Δp99 us [95% CI] | p99.9 us | Δp99.9 us [95% CI] |")
print("|---|---|---|---|---|---|---|---|---|")
for (t, w) in sorted(g):
    base = (t.split("-")[0] + "-base", w)
    cells = []
    for k in ("p50_ns", "p99_ns", "p999_ns"):
        a = g[(t, w)][k]; m = statistics.median(a)
        if t == base[0] or base not in g: cells += [us(m), "baseline"]; continue
        b = g[base][k]; lo, hi = ci(a, b)
        cells += [us(m), f"{us(m - statistics.median(b))} [{us(lo)}, {us(hi)}]"]
    print(f"| {t} | {w} | {len(g[(t, w)]['p50_ns'])} | " + " | ".join(cells) + " |")

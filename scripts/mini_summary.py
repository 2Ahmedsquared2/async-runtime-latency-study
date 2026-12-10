#!/usr/bin/env python3
"""Findings tables for the staged `mini` runtime (docs/mini-runtime.md). For each
percentile (p50, p99, p99.9) and each trial x workload: median across runs, delta vs
the previous mini step and vs busypoll-base, each with a seeded 95% percentile
bootstrap CI on the difference of medians. LOCAL pilot only; paper stats stay in
src/analysis.rs. Usage: mini_summary.py results/mini-local/index.csv"""
import csv, random, statistics, sys
from collections import defaultdict
rows = list(csv.DictReader(open(sys.argv[1])))
label = ",".join(sorted({r["label"] for r in rows})).upper()
g = defaultdict(lambda: defaultdict(list))
for r in rows:
    for k in ("p50_ns", "p99_ns", "p999_ns"):
        g[(r["trial"], r["workload"])][k].append(int(r[k]))
rng = random.Random(1)
def ci(a, b, n=2000):
    d = sorted(statistics.median(rng.choices(a, k=len(a))) - statistics.median(rng.choices(b, k=len(b))) for _ in range(n))
    return d[int(.025 * n)], d[int(.975 * n) - 1]
us = lambda x: f"{x/1000:.1f}"
def delta(a, b):
    if not b: return "n/a"
    lo, hi = ci(a, b)
    return f"{us(statistics.median(a) - statistics.median(b))} [{us(lo)}, {us(hi)}]"
def prev(t):
    if not t.startswith("mini-s"): return None
    n = int(t[6:])
    return f"mini-s{n-1}" if n > 1 else None
for k, name in (("p50_ns", "p50"), ("p99_ns", "p99"), ("p999_ns", "p99.9")):
    print(f"\n### {name} ({label}; us; delta = median difference [95% bootstrap CI])\n")
    print(f"| Trial | Workload | n | {name} us | Δ vs previous step | Δ vs busypoll-base |")
    print("|---|---|---|---|---|---|")
    for (t, w) in sorted(g, key=lambda x: (x[1], x[0])):
        a = g[(t, w)][k]; p = prev(t)
        dp = delta(a, g[(p, w)][k]) if p and (p, w) in g else "n/a"
        db = "baseline" if t == "busypoll-base" else (delta(a, g[("busypoll-base", w)][k]) if ("busypoll-base", w) in g else "n/a")
        print(f"| {t} | {w} | {len(a)} | {us(statistics.median(a))} | {dp} | {db} |")

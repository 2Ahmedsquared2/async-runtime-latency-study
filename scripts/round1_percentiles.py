#!/usr/bin/env python3
"""Round-1 per-trial p50/p99/p99.9 with 95% bootstrap CIs from results/round1/index-host*.csv.
Cell = median across runs (both hosts pooled) of each run's percentile; CI resamples runs (seeded)."""
import csv, glob, random, statistics, sys
def load(root):
    rows = []
    for f in sorted(glob.glob(root + "/index-host*.csv")):
        rows += list(csv.DictReader(open(f)))
    return rows
def ci(v, nb, rng):
    m = sorted(statistics.median(rng.choices(v, k=len(v))) for _ in range(nb))
    return m[int(.025 * nb)], m[max(int(.975 * nb) - 1, 0)]
def summarize(rows, nb=10000, seed=20261211):
    rng = random.Random(seed); cells = {}
    for r in rows:
        cells.setdefault((r["runtime"], r["trial"], r["workload"]), []).append(r)
    out = []
    for k in sorted(cells):
        rs = cells[k]; o = {"key": k, "n": len(rs)}
        for c in ("p50_ns", "p99_ns", "p999_ns"):
            v = [float(r[c]) for r in rs]; lo, hi = ci(v, nb, rng)
            o[c] = (statistics.median(v), lo, hi)
        out.append(o)
    return out
def table(s):
    us = lambda x: f"{x/1000:.1f}"
    L = ["| runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] |", "|---|---|---|---|---|---|---|"]
    for o in s:
        c = " | ".join(f"{us(o[k][0])} [{us(o[k][1])}, {us(o[k][2])}]" for k in ("p50_ns", "p99_ns", "p999_ns"))
        L.append(f"| {' | '.join(o['key'])} | {o['n']} | {c} |")
    return "\n".join(L) + "\n"
if __name__ == "__main__":
    t = table(summarize(load(sys.argv[1] if len(sys.argv) > 1 else "results/round1")))
    print(t)
    if len(sys.argv) > 2: open(sys.argv[2], "w").write(t)

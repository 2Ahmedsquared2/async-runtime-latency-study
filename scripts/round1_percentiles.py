#!/usr/bin/env python3
"""Round-1 per-trial p50/p99/p99.9 with 95% bootstrap CIs from results/round1/index-host*.csv.
Cell = median across runs (both hosts pooled) of each run's percentile; CI resamples runs (seeded)."""
import csv, glob, random, statistics, sys
def load(root):
    rows = []
    for f in sorted(glob.glob(root + "/index-host*.csv")):
        with open(f) as fh:
            rows += list(csv.DictReader(fh))
    return rows
def ci(v, nb, rng):
    if len(v) < 3:
        return None, None
    m = sorted(statistics.median(rng.choices(v, k=len(v))) for _ in range(nb))
    return m[int(.025 * nb)], m[max(int(.975 * nb) - 1, 0)]
MINN = 100000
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
            if c == "p999_ns" and any(float(r.get("count", 0) or 0) < MINN for r in rs): o[c] = (None, None, None)
        out.append(o)
    return out
HEADER = """# Round-1 percentiles (AWS, 2 hosts x 5 reps = n=10 per cell)

Method: each cell is the median across runs of each run's percentile. The 95% CI is a seeded
bootstrap (10,000 draws, seed 20261211) resampling whole runs. Both hosts are pooled and runs
are treated as interchangeable, so the intervals ignore host-to-host differences and may be
too narrow if the hosts differ. CI shows n/a when a cell has fewer than 3 runs.

LOW-SAMPLE: p99.9 is n/a for any cell with a run under 100,000 samples (all timer1ms and echo64 cells).
echo64 p99.9 rests on about 30 tail samples, so it is not shown. Round 1 is index-only: no raw JSON.

NOT RUN: smol-mimalloc failed (binary missing, 0 rows); tokio-mimalloc was not in the run
order. There are no numbers for either.

"""
def table(s):
    us = lambda x: "n/a" if x is None else f"{x/1000:.1f}"
    L = ["| runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] |", "|---|---|---|---|---|---|---|"]
    for o in s:
        f = lambda k: "n/a (count<100000)" if k == "p999_ns" and o[k][0] is None else f"{us(o[k][0])} [{us(o[k][1])}, {us(o[k][2])}]"
        c = " | ".join(f(k) for k in ("p50_ns", "p99_ns", "p999_ns"))
        L.append(f"| {' | '.join(o['key'])} | {o['n']} | {c} |")
    return "\n".join(L) + "\n"
if __name__ == "__main__":
    t = HEADER + table(summarize(load(sys.argv[1] if len(sys.argv) > 1 else "results/round1")))
    print(t)
    if len(sys.argv) > 2: open(sys.argv[2], "w").write(t)

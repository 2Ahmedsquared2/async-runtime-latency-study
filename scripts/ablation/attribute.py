#!/usr/bin/env python3
"""Per-change attribution over LOCAL run JSONs (not AWS).
Effect = median-of-runs(B) - median-of-runs(A) per percentile, in microseconds,
95% bootstrap CI (10k resamples of runs, seed 42), two-sided permutation p on the
difference of medians. Prints a markdown table."""
import json, glob, random, statistics as st, sys, re
random.seed(42)
P = ["p50", "p99", "p999"]
def load(pat):
    out = {}
    for f in glob.glob(pat):
        d = json.load(open(f)); out.setdefault((d["runtime"], d["workload"]), []).append(d)
    return out
def eff(a, b, k):
    xa = [r[k]/1000 for r in a]; xb = [r[k]/1000 for r in b]
    d = st.median(xb) - st.median(xa)
    bs = sorted(st.median(random.choices(xb, k=len(xb))) - st.median(random.choices(xa, k=len(xa))) for _ in range(10000))
    allx = xa + xb; n = len(xa); hits = 0
    for _ in range(5000):
        random.shuffle(allx)
        if abs(st.median(allx[n:]) - st.median(allx[:n])) >= abs(d) - 1e-12: hits += 1
    return d, bs[250], bs[9749], (hits+1)/5001, st.median(xa)
def row(name, a, b):
    cells = []
    for k in P:
        d, lo, hi, p, base = eff(a, b, k)
        cells.append(f"{d:+.2f} [{lo:+.2f}, {hi:+.2f}] p={p:.3f} ({100*d/base:+.0f}%)")
    print(f"| {name} | " + " | ".join(cells) + " |")
hdr = "| Comparison | Δp50 µs [95% CI] | Δp99 µs [95% CI] | Δp99.9 µs [95% CI] |\n|---|---|---|---|"
pin, unp = load("data/local/pinned/*_run*.json"), load("data/local/unpinned/*_run*.json")
print("### Pinning (unpinned -> taskset -c 1)\n" + hdr)
for c in sorted(pin): row(f"{c[0]} {c[1]}", unp[c], pin[c])
for lab, src in (("unpinned", unp), ("pinned", pin)):
    print(f"\n### Scheduler flavor, {lab} (tokio-mt -> tokio-ct)\n" + hdr)
    for w in sorted({c[1] for c in src}): row(w, src[("tokio-mt", w)], src[("tokio-ct", w)])
    print(f"\n### Runtime, {lab} (tokio-ct -> smol)\n" + hdr)
    for w in sorted({c[1] for c in src}): row(w, src[("tokio-ct", w)], src[("smol", w)])
al = {}
for f in glob.glob("data/local/ablation-allocator/*.json"):
    a = re.match(r".*/(system|mimalloc)_", f).group(1); d = json.load(open(f))
    al.setdefault((d["runtime"], d["workload"], a), []).append(d)
print("\n### Allocator, pinned (system -> mimalloc)\n" + hdr)
for (r, w, a) in sorted(al):
    if a == "system": row(f"{r} {w}", al[(r, w, "system")], al[(r, w, "mimalloc")])

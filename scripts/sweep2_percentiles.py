#!/usr/bin/env python3
"""Per-runtime p50/p99/p99.9 with 95% percentile-bootstrap CIs from sweep2 data
(pinned-full2r + unpinned-full2), excluding rows listed in DISCARDED-contaminated-index.csv.
Unit of resampling = one run (rep): the cell statistic is the median across reps of each
run's percentile; the CI resamples reps with replacement (seeded). Stdlib only.
Usage: sweep2_percentiles.py [results/sweep2] [--boot N] [--seed S] [--out table.md]"""
import argparse, csv, glob, json, os, random, statistics, re

KEYS = (("p50", "p50"), ("p99", "p99"), ("p999", "p999"))

def discarded(path):
    s = set()
    if os.path.exists(path):
        for r in csv.DictReader(open(path)):
            if r.get("version", "full2") != "full2":
                continue
            s.add((r["trial"], r["workload"], int(r["rep"])))
    return s

def load(root, disc_csv):
    bad = discarded(disc_csv)
    rows = []
    for f in sorted(glob.glob(os.path.join(root, "*", "aws", "*", "*", "rep*.json"))):
        p = os.path.relpath(f, root).split(os.sep)
        ds, trial, wl = p[0], p[2], p[3]
        rep = int(re.search(r"rep(\d+)", p[4]).group(1))
        # the contaminated index names the unpinned full2 run only
        if ds == "unpinned-full2" and (trial, wl, rep) in bad:
            continue
        d = json.load(open(f))
        rows.append({"dataset": ds, "trial": trial, "runtime": d.get("runtime", ""),
                     "workload": wl, "rep": rep, **{k: d[j] for k, j in KEYS}})
    return rows

def ci(vals, n_boot, rng):
    meds = sorted(statistics.median(rng.choices(vals, k=len(vals))) for _ in range(n_boot))
    return meds[int(0.025 * n_boot)], meds[max(int(0.975 * n_boot) - 1, 0)]

def summarize(rows, n_boot=2000, seed=1):
    rng = random.Random(seed)
    cells = {}
    for r in rows:
        cells.setdefault((r["dataset"], r["trial"], r["workload"]), []).append(r)
    out = []
    for key in sorted(cells):
        rs = cells[key]
        o = {"dataset": key[0], "trial": key[1], "workload": key[2], "n": len(rs), "runtime": rs[0]["runtime"]}
        for k, _ in KEYS:
            v = [r[k] for r in rs]
            lo, hi = ci(v, n_boot, rng)
            o[k] = {"median": statistics.median(v), "lo": lo, "hi": hi}
        out.append(o)
    return out

def table(summary):
    us = lambda x: f"{x/1000:.1f}"
    L = ["| dataset | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] |",
         "|---|---|---|---|---|---|---|"]
    for o in summary:
        c = " | ".join(f"{us(o[k]['median'])} [{us(o[k]['lo'])}, {us(o[k]['hi'])}]" if o["n"] >= 3
                       else f"{us(o[k]['median'])} [n/a]" for k, _ in KEYS)
        L.append(f"| {o['dataset']} | {o['trial']} | {o['workload']} | {o['n']} | {c} |")
    return "\n".join(L) + "\n"

if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("root", nargs="?", default="results/sweep2")
    a.add_argument("--boot", type=int, default=10000); a.add_argument("--seed", type=int, default=20261211)
    a.add_argument("--out")
    x = a.parse_args()
    rows = load(x.root, os.path.join(x.root, "DISCARDED-contaminated-index.csv"))
    t = table(summarize(rows, x.boot, x.seed))
    print(t)
    if x.out: open(x.out, "w").write(t)

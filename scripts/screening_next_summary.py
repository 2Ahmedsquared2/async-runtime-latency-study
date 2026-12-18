#!/usr/bin/env python3
"""Per-cell p50, p99, p99.9 and mean for the screening-next passes (docs/screening-next-registration.md).

Same method as scripts/round1_percentiles.py (median across runs, seeded bootstrap CI over runs), which this imports and does not
change. The index has no mean column, so the mean is read from each run's own JSON file (the index's `file` column, or the same
tail <label>/<trial>/<workload>/rep<n>.json under the index's folder). A run whose file cannot be read has no mean: a cell with any
such run prints n/a, never a mean of the rest.
Usage: screening_next_summary.py <results folder with index-host*.csv> [output.md]"""
import json, os, statistics, sys, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import round1_percentiles as r1

COLS = ("p50_ns", "p99_ns", "p999_ns", "mean_ns")


def run_mean(row, root):
    """The mean in ns of one run, or None."""
    f = row.get("file", "")
    tail = os.sep.join(f.replace("\\", "/").split("/")[-4:])
    for p in (f, os.path.join(root, tail)):
        try:
            with open(p) as fh:
                return float(json.load(fh)["mean"])
        except (OSError, ValueError, KeyError, TypeError):
            continue
    return None


def load(root):
    rows = r1.load(root)
    for r in rows:
        m = run_mean(r, root)
        r["mean_ns"] = "" if m is None else repr(m)
    return rows


def cell_key(r):
    """A cell is one label (pass) on one host (index file): runs of different passes or hosts are never pooled."""
    return (r.get("label", ""), r.get("_index", ""), r["runtime"], r["trial"], r["workload"])


def summarize(rows, nb=10000, seed=20261211):
    rng = random.Random(seed); cells = {}
    for r in rows:
        cells.setdefault(cell_key(r), []).append(r)
    out = []
    for k in sorted(cells):
        rs = cells[k]; o = {"key": k, "n": len(rs)}
        for c in COLS:
            raw = [r.get(c, "") for r in rs]
            if c == "mean_ns" and any(x in ("", None) for x in raw):
                o[c] = (None, None, None); continue
            v = [float(x) for x in raw]; lo, hi = r1.ci(v, nb, rng)
            o[c] = (statistics.median(v), lo, hi)
            if c == "p999_ns" and any(float(r.get("count", 0) or 0) < r1.MINN for r in rs): o[c] = (None, None, None)
        out.append(o)
    return out


def table(s):
    us = lambda x: "n/a" if x is None else f"{x/1000:.1f}"
    L = ["| label | index | runtime | trial | workload | n | p50 us [95% CI] | p99 us [95% CI] | p99.9 us [95% CI] | mean us [95% CI] |", "|---|---|---|---|---|---|---|---|---|---|"]
    for o in s:
        f = lambda k: "n/a (count<100000)" if k == "p999_ns" and o[k][0] is None else f"{us(o[k][0])} [{us(o[k][1])}, {us(o[k][2])}]"
        L.append(f"| {' | '.join(o['key'])} | {o['n']} | {' | '.join(f(k) for k in COLS)} |")
    return "\n".join(L) + "\n"


POOLED = "The {h} hosts are pooled and runs are treated as interchangeable, so the intervals ignore host-to-host\ndifferences and may be too narrow if the hosts differ.\n"


def report(root):
    rows = load(root)
    # the header counts cells with round 1's key: give it ours, so n per cell is not a pooled count
    hdr_rows = [dict(r, trial="|".join(cell_key(r)[:2] + (r["trial"],))) for r in rows]
    hdr = r1.header(hdr_rows, os.path.exists(os.path.join(root, "NOTE.md")))
    hosts = len({r["_index"] for r in rows})
    # round 1 pools hosts; here each cell is one label on one host, so its pooled-hosts sentence is false
    hdr = hdr.replace(POOLED.format(h=hosts), "Each cell is one label on one host (one index file); runs of different labels or hosts are never mixed in one row.\n")
    return hdr + table(summarize(rows))


if __name__ == "__main__":
    root = sys.argv[1] if len(sys.argv) > 1 else "results/screening-next"
    t = report(root)
    print(t)
    if len(sys.argv) > 2: open(sys.argv[2], "w").write(t)

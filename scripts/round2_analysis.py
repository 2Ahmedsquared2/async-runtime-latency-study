#!/usr/bin/env python3
"""Round-2 analysis: per-trial p50/p99/p99.9 table with 95% bootstrap CIs + SVG chart.
Usage: round2_analysis.py INDEX_CSV... [--trials configs/round2/trials] [--out DIR]
Trials commented '# NOT RUN' in the trials file appear as PLACEHOLDER rows (no numbers)."""
import csv, os, random, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from round1_percentiles import summarize, table
def not_run(path):
    return [m.group(1) for l in open(path) if (m := re.match(r"# NOT RUN[^:]*: (\S+)\|", l))]
def svg(s):
    w = 40 + 70 * max(len(s), 1); mx = max([o["p99_ns"][2] or o["p99_ns"][0] for o in s] + [1])
    b = "".join(f'<rect x="{40+70*i}" y="{200-180*o["p99_ns"][0]/mx:.1f}" width="50" height="{180*o["p99_ns"][0]/mx:.1f}"><title>{"/".join(o["key"])} p99 {o["p99_ns"][0]/1000:.1f}us</title></rect>' for i, o in enumerate(s))
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="220">{b}</svg>'
def main(a):
    trials = a[a.index("--trials")+1] if "--trials" in a else "configs/round2/trials"
    out = a[a.index("--out")+1] if "--out" in a else None
    idx = [x for i, x in enumerate(a) if x.endswith(".csv")]
    rows = [r for f in idx for r in csv.DictReader(open(f))]
    s = summarize(rows)
    t = "# Round-2 percentiles (95% bootstrap CI; runs pooled)\n\n" + table(s)
    nr = not_run(trials)
    if nr: t += "\nPLACEHOLDER / NOT RUN (knob not wired, no numbers): " + ", ".join(nr) + "\n"
    if not rows: t += "\nNo measured rows: every number is a placeholder.\n"
    print(t)
    if out:
        os.makedirs(out, exist_ok=True)
        open(out + "/PERCENTILES.md", "w").write(t); open(out + "/p99.svg", "w").write(svg(s))
if __name__ == "__main__": main(sys.argv[1:])

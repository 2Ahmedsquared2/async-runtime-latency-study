#!/usr/bin/env python3
"""Build the article-2 Word draft skeleton from results/article2/summary.json + figures.
Every number from a cell with fewer than final_reps runs is written as [PLACEHOLDER: ...]."""
import json, os, sys
from docx import Document
from docx.shared import Inches, RGBColor

out = sys.argv[1] if len(sys.argv) > 1 else "results/article2"
S = json.load(open(os.path.join(out, "summary.json"))); cells = S["cells"]
doc = Document()
def ph(text):
    p = doc.add_paragraph(); r = p.add_run(f"[PLACEHOLDER: {text}]"); r.bold = True; r.font.color.rgb = RGBColor(0xC0, 0, 0)
def para(t): doc.add_paragraph(t)
def num(c, m): v = c.get(m, {}).get("median"); return "n/a" if v is None else f"{v/1000:.1f} us"

doc.add_heading("Your Async Runtime Is Lying to You (a Little): Tail Latency Across Rust Runtimes", 0)
para("Review draft. Anything in red brackets is a placeholder, not a result. The final 30-run AWS Tokyo round replaces it.")
doc.add_heading("TL;DR", 1); ph("one-sentence verdict from the 30-run round: which runtime config has the worst p99, on which workload, by how much (with CI)")
doc.add_heading("1. The question", 1)
para("Most people pick an async runtime the way they pick a gym: whichever one their friends use. We wanted to know what that choice costs in the slowest 1% and 0.1% of requests, "
     "the p99 and p99.9 that wake people up at night. Every runtime ran the same small workloads: cross-thread wake, spawn and join, timers at 100 us and 1 ms, and TCP loopback echo.")
para("We wrote our claims down before measuring (docs/round2-preregistration.md). Only those pre-named comparisons count as confirmed. Anything else we report is exploratory.")
doc.add_heading("2. How we measured", 1)
para("One process run measures one runtime on one workload. We throw away the warm-up, then record a fixed window into an HdrHistogram. Runs go in shuffled blocks so time of day hits every runtime equally. "
     "Each run also logs CPU steal and the binary's hash, so a swapped build would show up.")
ph("instance type, kernel version, run count per cell (target 30), machine-hours and AWS cost, all from the final round's logs; region is ap-northeast-1")
doc.add_heading("3. Results", 1)
for f, cap in (("p99_by_cell.png", "p99 per cell, median across runs with 95% bootstrap CI"),
               ("percentile_ladder.png", "How each runtime climbs from p50 to max"),
               ("run_spread.png", "Every run's p99: how noisy is noisy?")):
    p = os.path.join(out, f)
    if os.path.exists(p): doc.add_picture(p, width=Inches(6)); para(f"Figure: {cap}. PLACEHOLDER figure from pre-final data." if any(c["placeholder"] for c in cells) else f"Figure: {cap}.")
t = doc.add_table(rows=1, cols=6); t.style = "Light Grid Accent 1"
for i, h in enumerate(("runtime", "workload", "runs", "p50", "p99", "p99.9")): t.rows[0].cells[i].text = h
for c in cells:
    r = t.add_row().cells; tag = "PLACEHOLDER " if c["placeholder"] else ""
    vals = (c["runtime"], c["workload"], str(c["n"]), tag + num(c, "p50"), tag + num(c, "p99"), tag + num(c, "p999"))
    for i, v in enumerate(vals): r[i].text = v
kp = os.path.join(out, "knob_deltas.json")
if os.path.exists(kp):
    kd = json.load(open(kp))
    doc.add_heading("3b. Round 1 screening: one knob at a time", 1)
    para("Each knob is changed alone and compared with the same runtime's default on the same workload. A negative change means a lower p99, which is better. "
         "A knob only counts as a winner if the change is bigger than the baseline's normal run-to-run noise and survives the Holm correction we committed to in advance.")
    wp = os.path.join(out, "winners.json")
    if os.path.exists(wp):
        W = json.load(open(wp)); para("Winner rule: Holm-adjusted permutation p < 0.05, 95% CI of the p99 ratio excludes 1, and the change is larger than 2x the baseline's run-to-run CV.")
        wt = doc.add_table(rows=1, cols=5); wt.style = "Light Grid Accent 1"
        for i, h in enumerate(("trial", "workload", "p99 ratio", "Holm p", "verdict")): wt.rows[0].cells[i].text = h
        for d in W:
            r = wt.add_row().cells; tag = "PLACEHOLDER " if d["placeholder"] else ""
            ra = "n/a" if d["ratio"] is None else f"{d['ratio']:.2f}"; hp = "n/a" if d["p_holm"] is None else f"{d['p_holm']:.3g}"
            for i, v in enumerate((d["trial"], d["workload"], tag + ra, tag + hp, d["verdict"])): r[i].text = v
    for f, cap in (("winners_forest.png", "p99 ratio of each knob against its baseline, with 95% CI; left of 1 is better"),
                   ("quickack_before_after.png", "smol quickack p99 per run, before and after fix #59")):
        fp = os.path.join(out, f)
        if os.path.exists(fp): doc.add_picture(fp, width=Inches(5.5)); para(f"Figure: {cap}. If stamped PLACEHOLDER, it is drawn from pre-final or illustrative data and shows layout only.")
    ph("smol quickack p99 before vs after fix #59, 30 runs each on the same host; needs Round 1 data plus a run of the pre-#59 commit")
    t = doc.add_table(rows=1, cols=5); t.style = "Light Grid Accent 1"
    for i, h in enumerate(("trial", "workload", "runs", "p99 vs base", "base p99")): t.rows[0].cells[i].text = h
    for d in kd:
        r = t.add_row().cells; tag = "PLACEHOLDER " if d["placeholder"] else ""
        pct = "n/a" if d["pct"] is None else f"{d['pct']:+.1f}%"
        for i, v in enumerate((d["trial"], d["workload"], str(d["n"]), tag + pct, tag + f"{d['base_p99']/1000:.1f} us")): r[i].text = v
doc.add_heading("3c. Rounds 2-4: stacking the winners", 1)
ph("Round 2 stacks every Round 1 winner per runtime and compares with baseline; Round 3 drops one winner at a time to find interactions; Round 4 runs only if Round 3 says it is meaningful. Report effect sizes with bootstrap CIs")
doc.add_heading("3d. Head-to-head: best config of each runtime", 1)
ph("each runtime's best config, 30 runs each, pairwise tests with Holm correction; state total AWS spend and machine-hours")
doc.add_heading("4. What surprised us", 1); ph("two or three findings from the 30-run round, each with its effect size and CI and marked confirmed (preregistered) or exploratory")
doc.add_heading("5. Caveats", 1)
for c in ("These are loopback microbenchmarks on one instance type. They say nothing about real network latency or other hardware.",
          "Any number from fewer than 30 runs is marked PLACEHOLDER and is not a result.",
          "Tokio's timer wheel ticks at about 1 ms, so its timer100us cell measures that tick, not a 100 us timer.",
          "In smol, spawn and fanout hand work to another thread. Single-threaded runtimes skip that handoff, so the comparison is not like for like.",
          "A timer that fires early is recorded as 0 ns late, not as a negative number.",
          "The pinned config pins the whole process to a set of CPUs, not each worker thread to its own core."):
    doc.add_paragraph(c, style="List Bullet")
doc.add_heading("6. Which runtime should you pick?", 1); ph("recommendation drawn from the final numbers only; this section stays empty until they exist")
doc.add_heading("Reproduce it", 1); para("cargo build --release --locked; then scripts/article2/make_all.sh <data dir> regenerates every number and figure in this draft.")
p = os.path.join(out, "article2_draft.docx"); doc.save(p); print(p)

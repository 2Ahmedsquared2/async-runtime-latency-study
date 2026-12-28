#!/usr/bin/env python3
"""Article 2 analysis: one command from run JSONs to stats + figures.

Usage: analyze.py DATA_DIR [DATA_DIR...] [--out DIR] [--final-reps 30] [--seed N] [--label L] [--host H]

Reads every <runtime>_<workload>_run<k>.json (harness output) under DATA_DIR(s).
Per (runtime, workload) cell: median across runs of p50/p99/p99.9/max with a seeded
bootstrap 95% CI of that median (n/a below 5 runs). A cell with fewer than
--final-reps runs is marked PLACEHOLDER everywhere (tables, JSON, figure stamps):
those numbers are pipeline checks, never results.
Runs of one workload must share label, host, version, commit, machine and measure window, else the script stops and
names what differs. --label and --host pick one of each (host = the host-<i> folder or index-host<i>.csv; label of a
JSON run = its folder). p99.9 is n/a for a cell with a run under 100,000 samples.
"""
import argparse, csv, glob, json, os, random, re, statistics
import matplotlib.ticker
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt

METRICS = ("p50", "p99", "p999", "max")
PALETTE = {"tokio-mt": "#1b9e77", "tokio-ct": "#d95f02", "smol": "#7570b3",
           "monoio": "#e7298a", "compio": "#66a61e", "glommio": "#e6ab02"}
CONTROLS = {"floor"}  # never ranked; shown only as a labelled reference

MIN_P999 = 100000  # as round1_percentiles.py and round2_analysis.py
SAME = {"_label": "label", "_host": "host", "version": "version", "commit": "commit", "host": "machine", "measure_s": "measure window (s)"}

def host_of(f):
    """host-0 from .../host-0/..., host1 from index-host1.csv, else ""."""
    m = re.findall(r"(?:^|/)(host-?\d+)(?=/)", os.path.abspath(f)) or re.findall(r"^index-(host-?\d+)\.csv$", os.path.basename(f))
    return m[-1] if m else ""

def select(rows, label=None, host=None):
    for k, want in (("_label", label), ("_host", host)):
        if want is None: continue
        have = sorted({r[k] for r in rows}); rows = [r for r in rows if r[k] == want]
        if not rows: raise SystemExit(f"error: no run with {SAME[k]} {want!r}; found: {', '.join(x or '(none)' for x in have)}")
    return rows

def one_population(rows):
    """Cells and their base arms are compared within a workload, so nothing but the trial may differ there."""
    g, seen = {}, {}
    for r in rows: g.setdefault(r["workload"], []).append(r)
    for wl, rs in sorted(g.items()):
        diff = [f"{name}: {', '.join(v or '(none)' for v in vs)}" for k, name in SAME.items() for vs in [sorted({str(r.get(k) or "") for r in rs})] if len(vs) > 1]
        if diff: raise SystemExit(f"error: workload {wl} mixes runs that must not be pooled; {'; '.join(diff)}. Pick one with --label and --host, or pass a narrower DATA_DIR.")
    for r in rows:
        if r.get("_rep") is None: continue
        k = (r["runtime"], r["workload"], str(r["_rep"]))
        if k in seen: raise SystemExit(f"error: same run {k} twice: {seen[k]} and {r['_file']} (two hosts or two batches?)")
        seen[k] = r["_file"]

def load(dirs):
    rows, seen = [], set()
    for d in dirs:
        for f in sorted(glob.glob(os.path.join(d, "**", "*_run*.json"), recursive=True)):
            if not re.search(r"_run\d+\.json$", f): continue
            with open(f) as fh: j = json.load(fh)
            j.update(_file=f, _host=host_of(f), _label=os.path.basename(os.path.dirname(os.path.abspath(f))), _rep=re.search(r"_run(\d+)\.json$", f).group(1)); rows.append(j)
        # index CSVs (round1/round2 AWS data of record): one row per run, cell = (trial, workload)
        for f in sorted(glob.glob(os.path.join(d, "**", "index*.csv"), recursive=True)):
            with open(f, newline="") as fh:
                for r in csv.DictReader(fh):
                    if not r.get("p99_ns"): continue
                    # phase2.tgz repeats the phase-1 rows: the same row in two index files is one run
                    k = (host_of(f), *r.items())
                    if k in seen: continue
                    seen.add(k)
                    j = {"runtime": r["trial"], "workload": r["workload"], "_file": f, "_host": host_of(f), "_label": r.get("label", ""), "_rep": r.get("rep"),
                         **{c: r.get(c) for c in ("version", "commit", "host", "measure_s", "count")}}
                    for m in ("p50", "p99", "p999"):
                        if r.get(f"{m}_ns"): j[m] = float(r[f"{m}_ns"])
                    rows.append(j)
    return rows

def boot_ci(v, rng, nb=5000):
    if len(v) < 5: return None, None
    m = sorted(statistics.median(rng.choices(v, k=len(v))) for _ in range(nb))
    return m[int(.025 * nb)], m[int(.975 * nb) - 1]

def summarise(rows, final_reps, seed=20261211):
    one_population(rows); g = {}
    for r in rows: g.setdefault((r["runtime"], r["workload"]), []).append(r)
    out = {}
    for k, rs in sorted(g.items()):
        rng = random.Random(f"{seed}|{k[0]}|{k[1]}")
        c = {"runtime": k[0], "workload": k[1], "n": len(rs), "placeholder": len(rs) < final_reps}
        for m in METRICS:
            v = [float(r[m]) for r in rs if m in r]
            if not v: continue
            lo, hi = boot_ci(v, rng)
            if m == "p999" and any(float(r.get("count") or 0) < MIN_P999 for r in rs): c["p999_low_samples"] = True; continue
            c[m] = {"median": statistics.median(v), "lo": lo, "hi": hi, "runs": v}
        out[k] = c
    return out

def us(x): return "n/a" if x is None else f"{x / 1000:.1f}"

def stamp(ax, any_ph, size=26):
    if any_ph:
        ax.text(.5, .5, "PLACEHOLDER\nnot final 30-run data", transform=ax.transAxes, ha="center",
                va="center", fontsize=size, color="red", alpha=.25, rotation=20, weight="bold")

def colors(rts):
    cm = plt.get_cmap("tab20")
    return {rt: cm(i % 20) for i, rt in enumerate(rts)}

def figures(s, out):
    cells = list(s.values()); ph = any(c["placeholder"] for c in cells)
    wls = sorted({c["workload"] for c in cells})
    rts = sorted({c["runtime"] for c in cells if c["runtime"] not in CONTROLS}); col = colors(rts)
    # p99 median + CI per cell, grouped by workload (log scale); one distinct colour per runtime config
    fig, ax = plt.subplots(figsize=(max(8, 2.2 * len(wls)), 5)); w = .8 / max(1, len(rts))
    for i, rt in enumerate(rts):
        xs, ys, el, eh = [], [], [], []
        for j, wl in enumerate(wls):
            c = s.get((rt, wl))
            if not c or "p99" not in c: continue
            m = c["p99"]; xs.append(j + i * w); ys.append(m["median"] / 1e3)
            el.append((m["median"] - (m["lo"] or m["median"])) / 1e3); eh.append(((m["hi"] or m["median"]) - m["median"]) / 1e3)
        ax.bar(xs, ys, w, yerr=[el, eh], capsize=2, label=rt, color=col[rt])
    floor_labelled = False
    for j, wl in enumerate(wls):
        fc = s.get(("floor", wl))
        if not fc or "p99" not in fc: continue
        y = fc["p99"]["median"] / 1e3
        ax.hlines(y, j - .05, j + .8, colors="k", linestyles="dashed", label=None if floor_labelled else "floor (control)")
        floor_labelled = True
    ax.set_xticks([j + w * (len(rts) - 1) / 2 for j in range(len(wls))], wls)
    ax.set_yscale("log"); ax.set_ylabel("p99 latency (us), median of runs, 95% CI")
    ax.legend(fontsize=8, loc="upper left", bbox_to_anchor=(1.01, 1))
    stamp(ax, ph); fig.tight_layout(); fig.savefig(os.path.join(out, "p99_by_cell.png"), dpi=150); plt.close(fig)
    # percentile ladder: 2-column grid of workloads, one shared legend outside
    nc = 2; nr = (len(wls) + nc - 1) // nc
    fig, axs = plt.subplots(nr, nc, figsize=(11, 3.6 * nr), squeeze=False)
    for k, wl in enumerate(wls):
        ax = axs[k // nc][k % nc]
        for rt in rts:
            c = s.get((rt, wl))
            if not c: continue
            ax.plot(range(len(METRICS)), [c[m]["median"] / 1e3 if m in c else None for m in METRICS], "o-", label=rt, color=col[rt])
        fc = s.get(("floor", wl))
        if fc:
            ax.plot(range(len(METRICS)), [fc[m]["median"] / 1e3 if m in fc else None for m in METRICS], "k--", label="floor (control)")
        ax.set_xticks(range(len(METRICS)), [{"p50":"p50","p99":"p99","p999":"p99.9","max":"max"}.get(m, m) for m in METRICS]); ax.set_yscale("log")
        ax.set_title(wl, fontsize=10); ax.set_ylabel("latency (us)"); stamp(ax, ph, 14)
    for k in range(len(wls), nr * nc): axs[k // nc][k % nc].axis("off")
    h, l = axs[0][0].get_legend_handles_labels()
    fig.legend(h, l, fontsize=8, loc="center left", bbox_to_anchor=(1.0, .5))
    fig.tight_layout(); fig.savefig(os.path.join(out, "percentile_ladder.png"), dpi=150, bbox_inches="tight"); plt.close(fig)
    # run-to-run spread of p99: one panel per workload, one row per runtime config, each dot = one run
    fig, axs = plt.subplots(1, len(wls), figsize=(3.4 * len(wls), .32 * max(1, len(rts)) + 1.5), squeeze=False, sharey=True)
    for ax, wl in zip(axs[0], wls):
        for i, rt in enumerate(rts):
            v = [x / 1e3 for x in s.get((rt, wl), {}).get("p99", {}).get("runs", [])]
            ax.scatter(v, [i] * len(v), s=12, color=col[rt], alpha=.7)
        fc = s.get(("floor", wl))
        if fc and "p99" in fc:
            ax.axhline(fc["p99"]["median"] / 1e3, color="k", ls="--", lw=.8, label="floor (control)")
            ax.legend(fontsize=7, loc="upper right")
        ax.set_xscale("log"); ax.xaxis.set_major_locator(matplotlib.ticker.LogLocator(subs=(1, 2, 5))); ax.xaxis.set_major_formatter(matplotlib.ticker.FormatStrFormatter("%g")); ax.xaxis.set_minor_formatter(matplotlib.ticker.NullFormatter()); ax.set_title(wl, fontsize=10); ax.set_xlabel("p99 per run (us)"); stamp(ax, ph, 12)
    if rts: axs[0][0].set_yticks(range(len(rts)), rts, fontsize=8); axs[0][0].invert_yaxis()
    fig.tight_layout(); fig.savefig(os.path.join(out, "run_spread.png"), dpi=150); plt.close(fig)

def write(s, out, final_reps, source=""):
    cells = list(s.values())
    json.dump({"final_reps": final_reps, "cells": cells}, open(os.path.join(out, "summary.json"), "w"), indent=1)
    L = [f"# Article 2 summary\n", f"Cells with fewer than {final_reps} runs are **PLACEHOLDER** (pipeline check, not a result).{source}\n",
         "| runtime | workload | runs | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | floor p99 us (control) |", "|---|---|---|---|---|---|---|---|"]
    for c in cells:
        if c["runtime"] in CONTROLS: continue
        f = lambda m: f"{us(c[m]['median'])} [{us(c[m]['lo'])}, {us(c[m]['hi'])}]" if m in c else "n/a (count<100000)" if c.get(f"{m}_low_samples") else "n/a"
        fc = s.get(("floor", c["workload"]))
        floor = us(fc["p99"]["median"]) if fc and "p99" in fc else "n/a"
        L.append(f"| {c['runtime']} | {c['workload']} | {c['n']} | {'PLACEHOLDER' if c['placeholder'] else 'final'} | {f('p50')} | {f('p99')} | {f('p999')} | {floor} |")
    open(os.path.join(out, "summary.md"), "w").write("\n".join(L) + "\n")

def knob_deltas(s):
    """Round-1 screening: each <rt>-<knob> trial vs <rt>-base on the same workload, % change of median p99."""
    out = []
    for (t, wl), c in s.items():
        if t in CONTROLS or "-" not in t or t.endswith("-base") or "p99" not in c: continue
        b = s.get((t.split("-")[0] + "-base", wl))
        if not b or "p99" not in b: continue
        bm, km = b["p99"]["median"], c["p99"]["median"]
        out.append({"trial": t, "workload": wl, "n": c["n"], "base_p99": bm, "p99": km,
                    "pct": 100 * (km - bm) / bm if bm else None, "placeholder": c["placeholder"] or b["placeholder"]})
    return sorted(out, key=lambda d: (d["workload"], d["pct"] if d["pct"] is not None else 0))

def winners(rows, final_reps, k_cv=2.0, seed=20261211):
    """Winner rule (docs/article2-multiround-plan.md): per (<rt>-<knob>, workload) vs <rt>-base, preregistered
    permutation test on log p99 + Holm per workload family (scripts/round2_verdict.py), plus a noise threshold:
    |ratio - 1| must exceed k_cv x the base arm's run-to-run CV of p99. WINNER/LOSER need Holm p < 0.05, CI excluding 1,
    and the threshold. Base arm with < final_reps runs -> PLACEHOLDER (threshold not yet from the 30-run baseline)."""
    import sys; sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    import round2_verdict as v
    one_population(rows); g = {}
    for r in rows:
        if r["runtime"] in CONTROLS: continue
        if "p99" in r and r["p99"] > 0: g.setdefault((r["runtime"], r["workload"]), []).append(float(r["p99"]))
    fam = {}
    for (t, wl), a in g.items():
        if "-" not in t or t.endswith("-base"): continue
        b = g.get((t.split("-")[0] + "-base", wl))
        if b: fam[("wl:" + wl, t, wl)] = (a, b)
    out, fullest = [], {}
    for (_, wl), x in g.items(): fullest[wl] = max(len(x), fullest.get(wl, 0))
    for r in v.verdicts(fam, seed):
        a, b = fam[r["key"]]
        cv = statistics.stdev(b) / statistics.mean(b) if len(b) > 1 else None
        thr = None if cv is None else k_cv * cv
        d = {"trial": r["key"][1], "workload": r["key"][2], "n": r["n"], "ratio": r["ratio"], "ci": r["ci"],
             "p": r["p"], "p_holm": r["p_holm"], "m": r["m"], "base_cv": cv, "threshold": thr,
             "placeholder": len(b) < final_reps or len(a) < 5}
        if r["p_holm"] is None or thr is None: w = r["verdict"]
        else:
            lo, hi = r["ci"]; big = abs(r["ratio"] - 1) > thr; sig = r["p_holm"] < v.ALPHA
            w = ("WINNER" if sig and big and hi < 1 else "LOSER" if sig and big and lo > 1 else "NOT A WINNER")
        d["verdict"] = ("PLACEHOLDER " + w) if d["placeholder"] else w
        most = fullest[d["workload"]]
        if min(r["n"]) < most:
            others = f", and another trial has {most}" if max(r["n"]) < most else ""
            d["warning"] = f"{len(a)} runs against {len(b)}{others}: the missing ones may be the slow ones"
        out.append(d)
    return sorted(out, key=lambda d: (d["workload"], d["ratio"] or 1))

def missing(s, ran, trials):
    """The cells without a run that take a pair of winners() out of a workload: (those that another host or label has, those that nothing in the input has).
    s: the scored cells. ran: every (trial, workload) of the input. trials: those of the label that is scored, on any host, since one that lost all of its
    runs on a host has no cell in s. A trial whose base ran nowhere, or a base without a trial, has no pair to lose."""
    gone = {}
    pairs = [(b, t) for t in sorted(trials) if "-" in t and not t.endswith("-base") and (b := t.split("-")[0] + "-base") in trials]
    for w in sorted({w for _, w in s}):
        for pair in pairs: gone.update({(t, w): None for t in pair if (t, w) not in s})
    return [f"{t} in {w}" for t, w in gone if (t, w) in ran], [f"{t} in {w}" for t, w in gone if (t, w) not in ran]

def winners_figure(W, out):
    """Forest plot: p99 ratio (knob / base) with 95% CI per trial; stamped PLACEHOLDER if any row is."""
    W = [d for d in W if d.get("ratio") is not None]
    fig, ax = plt.subplots(figsize=(7, max(2.5, .3 * len(W) + 1)))
    for i, d in enumerate(W):
        lo, hi = d.get("ci") or (d["ratio"], d["ratio"])
        ax.errorbar(d["ratio"], i, xerr=[[d["ratio"] - lo], [hi - d["ratio"]]], fmt="o",
                    color="#1b9e77" if d["verdict"].endswith("WINNER") and "NOT" not in d["verdict"] else "#777")
    ax.axvline(1, color="k", lw=.8); ax.set_yticks(range(len(W)))
    ax.set_yticklabels([f"{d['trial']} / {d['workload']}" + (f" ({d['n'][0]} runs against {d['n'][1]})" if "warning" in d else "") for d in W], fontsize=7)
    ax.set_xlabel("p99 ratio vs runtime baseline (<1 = better), 95% CI")
    ph = not W or any(d["placeholder"] for d in W); stamp(ax, ph)
    fig.tight_layout(); fig.savefig(os.path.join(out, "winners_forest.png"), dpi=150); plt.close(fig); return ph

def quickack_figure(qa, out):
    """smol quickack p99 before vs after #59. qa = {"before": [p99 ns...], "after": [...]} or None -> illustrative placeholder."""
    ph = qa is None or min(len(qa.get("before", [])), len(qa.get("after", []))) < 30
    illustrative = qa is None
    if qa is None: qa = {"before": [100.0, 110, 120], "after": [90.0, 95, 100]}  # illustrative shape only, NOT data
    fig, ax = plt.subplots(figsize=(4.5, 3.5))
    ax.boxplot([[v / 1000 for v in qa["before"]], [v / 1000 for v in qa["after"]]])
    ax.set_xticks([1, 2]); ax.set_xticklabels(["before #59", "after #59"])
    ax.set_ylabel("smol quickack p99 per run (us)"); stamp(ax, ph, 18)
    if illustrative: ax.set_title("ILLUSTRATIVE SHAPE ONLY: no measured data yet", fontsize=8, color="red")
    fig.tight_layout(); fig.savefig(os.path.join(out, "quickack_before_after.png"), dpi=150); plt.close(fig); return ph

def main():
    a = argparse.ArgumentParser(); a.add_argument("dirs", nargs="+"); a.add_argument("--out", default="results/article2")
    a.add_argument("--final-reps", type=int, default=30); a.add_argument("--seed", type=int, default=20261211)
    a.add_argument("--label"); a.add_argument("--host"); o = a.parse_args()
    rows = load(o.dirs)
    if not rows: raise SystemExit(f"no *_runN.json or index*.csv under {o.dirs}")
    ran = {(r["runtime"], r["workload"]) for r in rows}   # on any host and under any label
    trials = {r["runtime"] for r in select(rows, o.label)}
    rows = select(rows, o.label, o.host); s = summarise(rows, o.final_reps, o.seed); os.makedirs(o.out, exist_ok=True)
    picked = [f"{k} {v}" for k, v in (("label", o.label), ("host", o.host)) if v is not None]
    write(s, o.out, o.final_reps, f" Only {', '.join(picked)}." if picked else ""); figures(s, o.out)
    W = winners(rows, o.final_reps); json.dump(W, open(os.path.join(o.out, "winners.json"), "w"), indent=1)
    winners_figure(W, o.out)
    qp = os.path.join(o.dirs[0], "quickack_before_after.json")
    quickack_figure(json.load(open(qp)) if os.path.exists(qp) else None, o.out)
    kd = knob_deltas(s); json.dump(kd, open(os.path.join(o.out, "knob_deltas.json"), "w"), indent=1)
    print(f"{len(rows)} runs, {len(s)} cells, {sum(c['placeholder'] for c in s.values())} PLACEHOLDER -> {o.out}")
    for d in W:
        if "warning" in d: print(f"WARNING: {d['trial']} in {d['workload']}: {d['warning']}")
    lost, unknown = missing(s, ran, trials)
    if lost: print(f"WARNING: no runs of {', '.join(lost)}. Holm in such a workload is over fewer pairs, which makes a winner easier")
    if unknown: print(f"Not checked, whether runs are missing: the input has none of {', '.join(unknown)}. It does not say whether they were never planned or are all lost. "
                      "If they are lost, Holm in such a workload is over fewer pairs, which makes a winner easier")

if __name__ == "__main__": main()

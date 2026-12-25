#!/usr/bin/env python3
"""Round-2 analysis. Usage: round2_analysis.py INDEX_CSV... [--trials F] [--out DIR] [--reps N] [--workloads "a b"] [--baseline NAME]
Expected cells = planned trials x workloads x labels. Missing cell -> NOT RUN row; fewer than REPS runs -> partial k/N.
Identical rows count once; the same (label,trial,workload,rep) with different data (a second host, another run) is an error, as in round2_verdict.py.
Several hosts (files under host-<i>/ folders) each get their own table and chart and are never pooled; a rule added after the freeze, so exploratory.
Cells group by (label,trial,workload): labels are never pooled. CI = seeded bootstrap of whole-run medians, n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory.
p99.9 is n/a when any run has <100000 samples (timer1ms at 10s is usually n/a); Header host/vCPU is derived from the host column."""
import csv, hashlib, html, os, random, re, statistics, sys
from round2_verdict import ADDED, host_order, hosts, round_name, scope
def opt(a, k, d): return a[a.index(k)+1] if k in a else d
def plan(path):
    act, nr = [], []
    for l in open(path).read().splitlines():
        m = re.match(r"# NOT RUN[^:]*: (\S+?)\|", l)
        if m: nr.append(m.group(1))
        elif l.strip() and not l.startswith("#"): act.append(l.split("|")[0])
    return act, nr
def ci(v, rng, nb=10000):
    if len(v) < 5: return None, None
    m = sorted(statistics.median(rng.choices(v, k=len(v))) for _ in range(nb))
    return m[int(.025*nb)], m[max(int(.975*nb)-1, 0)]
def us(x): return "n/a" if x is None else f"{x/1000:.1f}"
def build(rows, act, nr, wls, reps, seed=20261211, only={}):
    cells = {}
    for r in rows: cells.setdefault((r["label"], r["trial"], r["workload"]), []).append(r)
    labels = sorted({k[0] for k in cells}) or ["(none)"]
    out = []
    for lb in labels:
        for t in act + nr:
            for w in wls:
                rs = cells.get((lb, t, w), [])
                if not rs and only.get(t, w) != w: continue   # its trials file has it in another workload only
                o = {"label": lb, "trial": t, "wl": w, "n": len(rs), "reps": reps}
                if t in nr or not rs: o["status"] = "NOT RUN"
                else:
                    o["status"] = "ok" if len(rs) >= reps else f"partial {len(rs)}/{reps}"
                    rng = random.Random(f"{seed}|{lb}|{t}|{w}")
                    for c in ("p50_ns", "p99_ns", "p999_ns"):
                        v = [float(r[c]) for r in rs]; lo, hi = ci(v, rng); o[c] = (statistics.median(v), lo, hi)
                    o["low_samples"] = min(float(r["count"]) for r in rs) < 100000
                out.append(o)
    return out
def table(s, base):
    L = ["| label | trial | workload | status | p50 us [CI] | p99 us [CI] | p99.9 us [CI] | p99 vs own-runtime base (exploratory, point estimate) |", "|---|---|---|---|---|---|---|---|"]
    bm = {(o["label"], o["trial"], o["wl"]): o["p99_ns"][0] for o in s if "p99_ns" in o}
    for o in s:
        if "p99_ns" not in o: L.append(f"| {o['label']} | {o['trial']} | {o['wl']} | {o['status']} | - | - | - | - |"); continue
        c = [f"{us(o[k][0])} [{us(o[k][1])}, {us(o[k][2])}]" for k in ("p50_ns", "p99_ns", "p999_ns")]
        if o["low_samples"]: c[2] = "n/a (<100000 samples)"
        rt = o["trial"].split("-")[0]; bt = rt + "-base"
        b = bm.get((o["label"], bt, o["wl"])); d = "baseline" if o["trial"] == bt else (f"{(o['p99_ns'][0]/b-1)*100:+.1f}%" if b else "n/a")
        L.append(f"| {o['label']} | {o['trial']} | {o['wl']} | {o['status']} | {' | '.join(c)} | {d} |")
    return "\n".join(L) + "\n"
def svg(s):
    v = [o for o in s if "p99_ns" in o]
    if not v: return '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"/>\n'
    import math
    hi = max(o["p99_ns"][2] or o["p99_ns"][0] for o in v); lo = min(o["p99_ns"][0] for o in v)
    lg = hi / max(lo, 1) > 20; f = (lambda x: math.log10(max(x, 1))) if lg else (lambda x: x)
    top = f(hi); y = lambda x: 200 - 180 * f(x) / top
    b = []
    for i, o in enumerate(v):
        x = 40 + 70 * i; p, l, h = o["p99_ns"]
        b.append(f'<rect x="{x}" y="{y(p):.1f}" width="50" height="{200-y(p):.1f}"><title>{html.escape(o["label"]+"/"+o["trial"]+"/"+o["wl"])} p99 {p/1000:.1f}us</title></rect>')
        if l is not None: b.append(f'<line x1="{x+25}" x2="{x+25}" y1="{y(l):.1f}" y2="{y(h):.1f}" stroke="red"/>')
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{40+70*len(v)}" height="220">{"".join(b)}<text x="2" y="215">p99 {"log" if lg else "linear"} scale</text></svg>\n'
def host_info(rows, planned=8):
    hs = sorted({r.get("host", "") for r in rows if r.get("host", "")})
    cp = sorted({int(m.group(1)) for h in hs for m in [re.search(r"(\d+)cpu", h)] if m})
    if not hs: return "host unknown", ""
    line = f"{len(hs)} host(s): " + "; ".join(hs)
    w = ""
    if len(hs) > 1 or cp != [planned]:
        w = f"WARNING: host mismatch: vCPU seen {cp or 'unknown'} vs planned {planned}, hosts={len(hs)}; results are not comparable with the plan.\n\n"
    return line, w
def main(a):
    tf = opt(a, "--trials", "configs/round2/trials"); out = opt(a, "--out", None)
    reps = int(opt(a, "--reps", 10)); wls = opt(a, "--workloads", "spawn wake timer1ms echo64").split()
    base = opt(a, "--baseline", "tokio-base"); skip = {a[i+1] for i, x in enumerate(a) if x.startswith("--")}
    idx = [x for x in a if x.endswith(".csv") and x not in skip]
    by_host, host = {}, hosts(idx)
    for f in idx:
        rows, seen = by_host.setdefault(host[f], ([], {}))
        with open(f, newline="") as fh:
            rd = csv.DictReader(fh)
            for r in rd:
                k = tuple(r.get(c, "") for c in ("label", "trial", "workload", "rep")); at = f"{f}:{rd.line_num}"
                if k not in seen: seen[k] = (r, at); rows.append(r)
                elif seen[k][0] != r: sys.exit(f"error: duplicate run {k} with different data: {seen[k][1]} and {at} (two hosts or two runs? analyse them separately)")
    act, nr = plan(tf)
    with open(tf) as fh: only = scope(fh.read().splitlines())
    h = hashlib.sha256(b"".join(open(f, "rb").read() for f in idx)).hexdigest()[:12]
    by_host = {k: by_host[k][0] for k in host_order(by_host)} or {"": []}; many = len(by_host) > 1
    cells = {k: build(rows, act, nr, wls, reps, only=only) for k, rows in by_host.items()}
    t = f"# {round_name(tf)} percentiles per host: {len(by_host)} hosts\n\n{ADDED}\n\n" if many else ""
    t += "\n".join(report(rows, cells[k], f"## {k}:" if many else f"# {round_name(tf)} percentiles", h, reps, base) for k, rows in by_host.items())
    print(t)
    if out:
        os.makedirs(out, exist_ok=True)
        with open(out+"/PERCENTILES.md", "w") as fh: fh.write(t)
        for k, s in cells.items():
            with open(f"{out}/p99-{k}.svg" if many else out+"/p99.svg", "w") as fh: fh.write(svg(s))
def report(rows, cells, title, h, reps, base):
    commits = sorted({r.get("commit", "") for r in rows})
    hostline, warn = host_info(rows)
    t = f"{title} ({hostline})\n\n{warn}Inputs: commit={','.join(commits) or 'none'} index_sha256={h} seed=20261211 reps_expected={reps} baseline={base}\nCI: 95% seeded bootstrap of whole-run medians; n/a below 5 runs; n<10 is low-power. Only pre-named contrasts are confirmatory; the rest is exploratory. Labels are not pooled.\n\n" + table(cells, base)
    if not rows: t += "\nNo measured rows: every number is a placeholder.\n"
    return t
if __name__ == "__main__": main(sys.argv[1:])

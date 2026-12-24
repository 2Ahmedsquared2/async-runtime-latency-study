#!/usr/bin/env python3
"""The three throughput figures of a T1 report (docs/round3-registration.md, A12 to A19). Needs matplotlib (requirements-dev.txt).

Usage: tput_figures.py REPORT.md OUT_DIR [--format png|svg]
REPORT.md is what `tput_verdict.py [--runs 20] HOST0.jsonl HOST1.jsonl` printed. For each workload in it:
  c10-<workload>-host-<i>   p50 and p99 against the offered rate, base and final, one panel per runtime
  c11-<workload>            the highest rate with p99 at most 1 ms, base and final, with the 95% interval, the twin floor and the null server
  c12-<workload>-host-<i>   operations per server CPU second against the offered rate, one panel per runtime

Every number is read from the report as printed. Nothing is worked out here but the ends of the twin floor band (the base's median divided by and
multiplied by the floor), so a figure cannot disagree with the tables. Hosts are never pooled. The marks of the scorer go with the numbers: runs
where A18 applied, runs whose rate is only a lower bound, dropped runs, lost requests, TCP_NODELAY.

c11 and c12 show the gain of smol's final, so both have its latency curve (A17, point 2).

A report is taken as a measurement only when both host files stood where a collected run has them, in one folder with a real run id: art2-rtput-<10
digits>-<number>/[unpacked/]host-<i>/[results/throughput/]host-<i>.jsonl. Otherwise each picture says MADE-UP DATA. The folder name is all that is looked at."""
import argparse, os, re, sys, textwrap

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

RUNTIMES = ("tokio", "smol", "monoio", "glommio", "compio")
PANELS = (*RUNTIMES, "mini-knob")
CURVE = ("idle", "c25", "c50", "c75", "c90")
LADDER = ("ladder1", "ladder2", "ladder3", "ladder4")
BLUE, ORANGE, INK, SOFT, GRID, BAND = "#257de0", "#f47230", "#191919", "#666666", "#e4e4e4", "#e3e3e3"
KIND = {"base": (BLUE, "base"), "final": (ORANGE, "final")}   # color follows the setup, in every figure
RUN_ID = re.compile(r"(?:^|/)(art2-rtput-\d{10}-\d+)/(?:unpacked/)?host-\d+/(?:results/throughput/)?host-\d+\.jsonl$")   # as `collect` and the unpacking leave it
RATE = "offered rate, thousand requests per second"


class Bad(Exception):
    pass


def number(s):
    """A printed number, or None for "-"."""
    s = s.strip()
    if s == "-":
        return None
    if not re.fullmatch(r"[\d,]+(\.\d+)?", s):
        raise Bad(f"not a number: {s[:40]}")
    return float(s.replace(",", ""))


def latency(s):
    """(us or None, whether it is only a lower bound). "no figure": the server never kept up."""
    s = s.strip()
    return (None, True) if s == "no figure" else (number(s.removeprefix(">= ")), s.startswith(">= "))


def table(lines, head):
    """The rows of the one table whose header starts with head, each as {column: text}."""
    at = [i for i, ln in enumerate(lines) if ln.startswith(head)]
    if len(at) != 1:
        raise Bad(f"{len(at)} tables start with {head!r}, expected 1")
    split = lambda ln: [x.strip() for x in ln.strip().strip("|").split("|")]
    names, out = split(lines[at[0]]), []
    for ln in lines[at[0] + 2:]:
        if not ln.startswith("|"):
            break
        row = split(ln)
        if len(row) != len(names):
            raise Bad(f"a row with {len(row)} cells under {len(names)} columns: {ln[:60]}")
        out.append(dict(zip(names, row)))
    return out


def line(lines, start):
    """The one line that starts with start, or None."""
    hit = [ln for ln in lines if ln.startswith(start)]
    if len(hit) > 1:
        raise Bad(f"{len(hit)} lines start with {start!r}")
    return hit[0] if hit else None


def need(lines, start):
    found = line(lines, start)
    if found is None:
        raise Bad(f"no line starts with {start!r}")
    return found


class Host:
    """What the report prints for one workload on one host."""

    def __init__(self, lines):
        self.mst = {}
        for r in table(lines, "| trial | runs |"):
            lo, _, hi = r["95% interval"].partition(" to ")
            self.mst[r["trial"]] = {"runs": r["runs"], "dropped": r["dropped"], "median": number(r["median MST1ms (ops/s)"]), "lo": number(lo),
                                    "hi": number(hi or "-")}
        self.points = {}
        for r in table(lines, "| trial | point |"):
            p50, p99 = latency(r["p50"]), latency(r["p99"])
            self.points.setdefault(r["trial"], {})[r["point"]] = {"rate": number(r["offered ops/s"]), "p50": p50[0], "p99": p99[0], "least": p50[1] or p99[1],
                                                                  "ops": number(r["ops per server CPU s"])}
        floor = re.match(r"Floor used: (?:([\d.]+)$|none)", need(lines, "Floor used: "))
        if not floor:
            raise Bad("the floor line cannot be read")
        self.floor = float(floor[1]) if floor[1] else None
        self.null = need(lines, "Null server: ")
        self.marks = [x for x in (line(lines, "Runs where the server and not the generator was the limit (A18, so MST1ms"),
                                  line(lines, "Capped runs ("), line(lines, "Generator-limited runs ("),
                                  line(lines, "No rate passed in at least one run")) if x]
        self.missing = line(lines, "Missing runs (")
        self.late = line(lines, "Runs where the server and not the generator was the limit (A18, so a late")
        self.left_out = line(lines, "Left out, because no rate passed in the run")
        nagle = (line(lines, "TCP_NODELAY is off in ") or "").removeprefix("TCP_NODELAY is off in ").split(":")[0]
        self.nagle = f"TCP_NODELAY is off in {nagle}: a gain of it is a gain of the setup, not of the runtime." if nagle else None
        self.least = {t for x in self.marks if x.startswith(("Capped", "Generator")) for t in re.findall(r"([a-z0-9-]+) \d+ of \d+", x.split("): ", 1)[1])}

    def dropped(self):
        hit = [f"{t} {m['dropped']}" for t, m in self.mst.items() if m["dropped"] != "0"]
        return f"Dropped runs (generator lag over its limit), not in any number: {', '.join(hit)}." if hit else None


def parse(text):
    """({workload: [host 0, host 1]}, {workload: rows of the table over both hosts}, run id or None)"""
    parts = re.split(r"^# (.*)$", text, flags=re.M)
    heads = list(zip(parts[1::2], parts[2::2]))
    paths = [h.removeprefix("Throughput, host file ") for h, _ in heads if h.startswith("Throughput, host file ")]
    if len(paths) != 2 or [h for h, _ in heads][2:] != ["Both hosts"]:
        raise Bad("not a T1 report of two hosts, as tput_verdict.py HOST0.jsonl HOST1.jsonl prints it")

    def workloads(body):
        p = re.split(r"^## (.*)$", body, flags=re.M)
        return {w: b.splitlines() for w, b in zip(p[1::2], p[2::2])}

    one, two, both = (workloads(body) for _, body in heads)
    if not one or set(one) != set(two):
        raise Bad("the hosts do not have the same workloads")
    ids = {m[1] if (m := RUN_ID.search(p)) else None for p in paths}
    if len(ids) > 1:
        raise Bad("the two host files are not of one run")
    return {w: [Host(one[w]), Host(two[w])] for w in one}, {w: table(both[w], "| pair |") for w in one}, ids.pop()


def trials(panel, points):
    """[(trial, kind)] of a panel. mini-knob is one trial, with no base."""
    names = [(panel, "final")] if panel == "mini-knob" else [(f"{panel}-{k}", k) for k in KIND]
    return [(t, k) for t, k in names if t in points]


def style(ax):
    ax.spines[["top", "right"]].set_visible(False)
    ax.spines[["left", "bottom"]].set_color(SOFT)
    ax.tick_params(colors=SOFT, labelsize=8)
    ax.grid(True, color=GRID, linewidth=.6)
    ax.set_axisbelow(True)


def finish(fig, title, notes, run, path, height, *legends):
    """Title above, notes below, and the stamp on anything that is not a measured run."""
    short = lambda n: re.sub(r" \(lines? [\d, ]+\)|\. Lines of the host file(?=\.)", "", n)   # the line numbers of the runs stay in the report
    text = "\n".join(textwrap.fill(short(n), 165) for n in notes if n)
    foot = .17 * (text.count("\n") + 1) + .2
    height += foot   # inches: long notes make the picture longer and not the panels smaller
    fig.set_size_inches(11, height)
    fig.suptitle(title, x=.012, y=1 - .1 / height, ha="left", va="top", fontsize=12, color=INK)
    for n, legend in enumerate(legends):
        fig.legend(handles=legend, loc="upper left", bbox_to_anchor=(.005, 1 - (.36 + .22 * n) / height), ncols=len(legend), frameon=False, fontsize=8.5, labelcolor=INK)
    fig.text(.012, .08 / height, text, ha="left", va="bottom", fontsize=8, color=SOFT, linespacing=1.25)
    fig.tight_layout(rect=(0, foot / height, 1, 1 - (.4 + .22 * len(legends)) / height))
    if run is None:
        fig.text(.5, .5, "MADE-UP DATA\nnot a measurement", ha="center", va="center", rotation=24, fontsize=46, color="#ec4647", alpha=.28, weight="bold", zorder=99)
    meta = {"Date": None} if path.endswith(".svg") else None
    fig.savefig(path, dpi=160, facecolor="white", metadata=meta)
    plt.close(fig)


def key(**kw):
    return plt.Line2D([], [], **kw)


def curve(ax, points, names, values):
    """Lines through the curve and ladder points in order of rate, the burst apart. values: [(field, line style)]"""
    for t, kind in names:
        color = KIND[kind][0]
        for field, dash in values:
            ps = sorted((p["rate"] / 1000, p[field], p["least"] and field != "ops", n) for n, p in points[t].items() if n in CURVE + LADDER and p[field] is not None)
            ax.plot([p[0] for p in ps], [p[1] for p in ps], color=color, linestyle=dash, linewidth=3.4 if kind == "base" else 1.4, zorder=3)   # equal curves: the base shows behind the final
            for x, y, least, n in ps:
                ax.plot(x, y, marker="^" if least else "o", markersize=(6.5 if least else 4.5) + 1.5 * (kind == "base"), color=color, markeredgecolor="white", markeredgewidth=.8, linestyle="", zorder=4)
            b = points[t].get("burst")
            if b and b[field] is not None and field != "ops":
                ax.plot(b["rate"] / 1000, b[field], marker="^" if b["least"] else "D", markersize=8 if kind == "base" else 4.5, markeredgewidth=1.4,
                        markerfacecolor="white" if dash != "-" else color, markeredgecolor=color, linestyle="", zorder=5)   # an equal base shows around the final


def latency_axis(ax):
    ax.set_yscale("log")
    ax.axhline(1000, color=SOFT, linewidth=1, linestyle=(0, (1, 2)))
    ax.yaxis.set_major_formatter(matplotlib.ticker.FuncFormatter(lambda v, _: f"{v:g}"))
    ax.yaxis.set_minor_formatter(matplotlib.ticker.NullFormatter())
    ax.set_ylim(top=max(2000, ax.get_ylim()[1]))


def gaps(h, runtimes=PANELS, names=(*CURVE, "burst", *LADDER)):
    """What a latency curve of these runtimes does not show, or shows only as a lower bound."""
    at = [(f"{t} {n}", h.points[t][n]) for p in runtimes for t, _ in trials(p, h.points) for n in names if n in h.points[t]]
    dead, lost = [n for n, p in at if p["p99"] is None], [n for n, p in at if p["p99"] is not None and p["least"]]
    return [f"Not drawn, because the server never kept up and there is no latency: {', '.join(dead)}." if dead else None,
            f"Requests were lost, so the latency is at least what is drawn (triangle): {', '.join(lost)}." if lost else None]


def curve_notes(h):
    return [h.late, h.left_out, h.missing, h.dropped()]


SMOL = ("smol",), (*CURVE, "burst")   # what smol_curve draws


def smol_curve(ax, h, where):
    """A17, point 2: a gain of smol's final is never shown without its latency at idle, 25, 50, 75, 90% and burst beside that of its base."""
    style(ax)
    names = trials("smol", h.points)
    curve(ax, {t: {n: p for n, p in h.points[t].items() if n in SMOL[1]} for t, _ in names}, names, (("p50", "--"), ("p99", "-")))
    latency_axis(ax)
    ax.set_title(f"smol, {where}: latency at idle, 25, 50, 75, 90% and burst", loc="left", fontsize=10, color=INK)
    ax.set_xlabel(RATE, fontsize=8.5, color=SOFT)


def panels(h, below=False):
    """A grid of one panel per runtime, the panels that have data, and with below one wide panel under them."""
    fig = plt.figure(figsize=(11, 9.2 if below else 6.4))
    grid = fig.add_gridspec(3 if below else 2, 3)
    first = fig.add_subplot(grid[0, 0])
    axes = np.array([[first if r == c == 0 else fig.add_subplot(grid[r, c], sharex=first, sharey=first) for c in range(3)] for r in range(2)])
    used = []
    for ax, panel in zip(axes.flat, PANELS):
        names = trials(panel, h.points)
        style(ax)
        ax.set_title(panel + (" (one setup, no base)" if panel == "mini-knob" else ""), loc="left", fontsize=10, color=INK)
        ax.tick_params(labelbottom=True, labelleft=True)
        if names:
            used.append((ax, names))
        else:
            ax.text(.5, .5, "no data in this report", transform=ax.transAxes, ha="center", color=SOFT, fontsize=9)
    if not used:
        raise Bad("no base or final trial in the report")
    for ax in axes[1]:
        ax.set_xlabel(RATE, fontsize=8.5, color=SOFT)
    return fig, axes, used, fig.add_subplot(grid[2, :]) if below else None


def setups():
    return [key(color=c, linewidth=2, label=name) for c, name in KIND.values()]


def points_key():
    return [key(color=INK, linestyle="-", label="p99"), key(color=INK, linestyle="--", label="p50"),
            key(color=INK, marker="D", linestyle="", markersize=5, label="burst (hollow: p50)"), key(color=INK, marker="^", linestyle="", label="requests lost: at least this")]


def c10(w, i, h, run, path):
    fig, axes, used, _ = panels(h)
    for ax, names in used:
        curve(ax, h.points, names, (("p50", "--"), ("p99", "-")))
    for ax, _ in used:
        latency_axis(ax)
    axes[0, 0].set_xlim(left=0)
    for ax in axes[:, 0]:
        ax.set_ylabel("latency, us (log)", fontsize=8.5, color=SOFT)
    finish(fig, f"Latency against load, {w}, host {i}" + (f"  ({run})" if run else ""),
           ["Medians over the valid runs of this host, as tput_verdict.py prints them, from the intended send time. Points: idle, 25, 50, 75 and 90% of each "
            "run's own highest rate, and the four rates that all setups share. No interval is registered for a point. Dotted line: the 1 ms limit. "
            f"Server CPU at these points: figure c12-{w}-host-{i}.",
            h.nagle, *curve_notes(h), *gaps(h)], run, path, 6.4, [*setups(), *points_key()])


def c12(w, i, h, run, path):
    smol = "smol-final" in h.points
    fig, axes, used, below = panels(h, smol)
    for ax, names in used:
        curve(ax, {t: {n: p | {"ops": p["ops"] / 1000} for n, p in h.points[t].items() if p["ops"] is not None} for t, _ in names}, names, (("ops", "-"),))
    axes[0, 0].set_ylim(bottom=0)
    axes[0, 0].set_xlim(left=0)
    for ax in axes[:, 0]:
        ax.set_ylabel("thousand ops per server CPU second", fontsize=8, color=SOFT)
    if smol:
        smol_curve(below, h, f"host {i}")
        below.set_xlim(left=0)
        below.set_ylabel("latency, us (log)", fontsize=8.5, color=SOFT)
    finish(fig, f"Work per CPU second against load, {w}, host {i}" + (f"  ({run})" if run else ""),
           ["Medians over the valid runs of this host, as tput_verdict.py prints them. Server CPU is the time the server's core was not idle, in steps of 10 ms and "
            "sampled at the clock tick, so an evenly spaced load can fall between the ticks. No test is made on it.",
            "The burst point has no work per CPU second here: its rate changes within the step.", h.nagle, *curve_notes(h), *(gaps(h, *SMOL) if smol else [])],
           run, path, 9.2 if smol else 6.4, [*setups(), *(points_key() if smol else [])])


def c11(w, hosts, both, run, path):
    smol = any("smol-final" in h.points for h in hosts)   # A17: a gain of smol's final is never shown without its latency curve
    height = 7.4 if smol else 4.4
    fig, axes = plt.subplots(2 if smol else 1, 2, figsize=(11, height), squeeze=False, height_ratios=(1.35, 1) if smol else None, sharex="row", sharey="row")
    for i, (h, ax) in enumerate(zip(hosts, axes[0])):
        style(ax)
        ax.grid(False, axis="y")
        rows = [(p, trials(p, h.mst)) for p in PANELS] + [("null server", [("null", None)] if "null" in h.mst else [])]
        ticks = []
        for y, (name, names) in enumerate(rows):
            ticks.append(name)
            base = h.mst.get(f"{name}-base", {}).get("median")
            if h.floor and base:
                ax.barh(y, (base * h.floor - base / h.floor) / 1000, left=base / h.floor / 1000, height=.8, color=BAND, zorder=1)
            for n, (t, kind) in enumerate(names):
                m, at = h.mst[t], y + (.17 if kind == "final" and len(names) > 1 else -.17 if len(names) > 1 else 0)
                if m["median"] is None:
                    ax.text(0, at, f" {t}: no usable run", va="center", fontsize=8, color=SOFT)
                    continue
                color, least = KIND[kind][0] if kind else SOFT, t in h.least
                ax.plot([m["lo"] / 1000, m["hi"] / 1000], [at, at], color=color, linewidth=2, solid_capstyle="round", zorder=3)
                ax.plot(m["median"] / 1000, at, marker=">" if least else "o", markersize=8, color=color, markeredgecolor="white", linestyle="", zorder=4)
                ax.annotate(f"{'at least ' if least else ''}{m['median'] / 1000:,.1f}", (max(m["hi"], m["median"]) / 1000, at), xytext=(7, 0), textcoords="offset points",
                            va="center", fontsize=8, color=INK)
        ax.set_yticks(range(len(ticks)), ticks, color=INK, fontsize=9)
        ax.set_title(f"host {i}: " + (f"twin floor {h.floor:.3f}" if h.floor else "no usable twin floor, nothing can be claimed"), loc="left", fontsize=10, color=INK)
        ax.set_xlabel("highest rate with p99 at most 1 ms, thousand requests per second", fontsize=8.5, color=SOFT)
        ax.set_xlim(0, max(m["hi"] or 0 for g in hosts for m in g.mst.values()) / 1000 * 1.15 or 1)
    axes[0][0].invert_yaxis()
    legend = [*setups(), key(color=INK, linewidth=2, label="95% interval"), plt.Rectangle((0, 0), 1, 1, color=BAND, label="twin floor around the base"),
              key(color=INK, marker=">", linestyle="", label="only a lower bound")]
    if smol:
        for i, (h, ax) in enumerate(zip(hosts, axes[1])):
            smol_curve(ax, h, f"host {i}")
        axes[1][0].set_xlim(left=0)   # after both hosts are drawn: the axis is shared, and a limit set earlier cuts off the second
        axes[1][0].set_ylabel("latency, us (log)", fontsize=8.5, color=SOFT)
    say = [f"{r['pair']}: {r['reading']}." for r in both if re.fullmatch(r"([a-z]+)-final over \1-base", r["pair"])]
    notes = ["Medians and 95% intervals over the runs of each host, as tput_verdict.py prints them. Reading of both hosts together. " + " ".join(say)
             + f" Server CPU: figures c12-{w}-host-0 and -1.",
             "The null server is a loop with no runtime. It is information only (A14, point 5) and not an upper bound: "
             + " ".join(f"Host {i}: {h.null.removeprefix('Null server: ').rstrip('.')}." for i, h in enumerate(hosts))]
    if off := next((h.nagle for h in hosts if h.nagle), None):
        notes.append(off + " Against another final, read it with figure c10.")
    if w == "echo4kr":
        notes.append("Every echo4kr result depends on A18: without it T0 gave no ladder and no twin floor here (A19, point 4).")
    notes += [f"Host {i}: {x}" for i, h in enumerate(hosts) 
              for x in (*h.marks, h.missing, h.dropped(), *([h.late, h.left_out, *gaps(h, *SMOL)] if smol else [])) if x]
    finish(fig, f"Highest rate with p99 at most 1 ms, {w}" + (f"  ({run})" if run else ""), notes, run, path, height, legend, *([points_key()] if smol else []))


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("report")
    a.add_argument("out")
    a.add_argument("--format", choices=("png", "svg"), default="png")
    a = a.parse_args()
    plt.rcParams.update({"font.family": "DejaVu Sans", "svg.hashsalt": "tput"})
    try:
        with open(a.report) as fh:
            hosts, both, run = parse(fh.read())
        os.makedirs(a.out, exist_ok=True)
        for w, hs in hosts.items():
            if not re.fullmatch("[a-z0-9]+", w):
                raise Bad(f"not a workload name: {w[:40]}")
            made = [(c11, (w, hs, both[w]), f"c11-{w}")]
            for i, h in enumerate(hs):
                made += [(c10, (w, i, h), f"c10-{w}-host-{i}"), (c12, (w, i, h), f"c12-{w}-host-{i}")]
            for draw, args, name in made:
                path = os.path.join(a.out, f"{name}.{a.format}")
                draw(*args, run, path)
                print(path)
    except (OSError, UnicodeDecodeError, Bad, KeyError) as e:
        sys.exit(f"error: {a.report}: {e}")
    if run is None:
        print("No run id in the paths of the host files, so every picture says MADE-UP DATA.")


if __name__ == "__main__":
    main()

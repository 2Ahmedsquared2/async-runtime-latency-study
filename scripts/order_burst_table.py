#!/usr/bin/env python3
"""Order burst (docs/order-burst.md): every trial per host and workload, each flood against the same trial's own control, and the decision.

Usage: order_burst_table.py INDEX_CSV... --trials configs/order-burst/trials

EXPLORATORY: nothing here is registered. Medians over the runs of the runs' own figures; hosts are never pooled. The headline is the delay from
the time the marked message was due. The ratio and the decision use the delay from its hand-over to the kernel, so that a late exchange is not
charged to a runtime. The control is order-alone: the marked feed gets the same groups, and the other feeds are silent. Ratio: median p99 in the
flood over median p99 in order-alone, with a 95% bootstrap interval. "delay": the whole interval is above 1.5. "none": the whole interval is at
or below 1.5. Otherwise "open".
A run is invalid and left out when the p99 of the exchange's own lateness is over 10 us and over a tenth of the run's p99 from the hand-over.
A trial has no result in a workload when more than a tenth of its runs are invalid (SENT LATE), when under 5 valid runs are left, or when it
read under 99% of the feed messages in time in any run (FEEDS BEHIND)."""
import csv, json, os, random, re, statistics, sys

from round2_verdict import MIN_RUNS, SEED, _eff, boot_ci

CONTROL, FLOODS, LIMIT = "order-alone", ("order-burst-8", "order-burst-32", "order-burst-64"), 1.5
FIELDS = {"sent99": "order_from_sent_p99_ns", "late": "order_send_lag_p99_ns", "kept": "order_feed_kept_up_pct", "rate": "order_feed_read_per_s",
          "feed99": "order_feed_delay_p99_ns", "cpu": "cpu_ms"}


def read(paths):
    """{(host, workload): {trial: [run]}}"""
    cells, seen = {}, set()
    for path in paths:
        host = re.search(r"/(host-\d+)/", os.path.abspath(path))
        host = host[1] if host else "one host"
        with open(path, newline="") as f:
            for r in csv.DictReader(f):
                k = (host, r["workload"], r["trial"], r["rep"])
                if k in seen:
                    sys.exit(f"error: {path}: run {k} is there twice")
                seen.add(k)
                raw = r["file"] if os.path.exists(r["file"]) else os.path.join(os.path.dirname(path), r["file"].split("/", 2)[-1])
                with open(raw) as g:
                    d = json.load(g)
                run = {n: float(d[x]) for n, x in FIELDS.items()} | {"p50": float(r["p50_ns"]), "p99": float(r["p99_ns"]), "s": float(r["measure_s"])}
                cells.setdefault((host, r["workload"]), {}).setdefault(r["trial"], []).append(run)
    return cells


def med(runs, name):
    return statistics.median(r[name] for r in runs)


def on_time(runs):
    """The valid runs: those in which the exchange itself was not late."""
    return [r for r in runs if r["late"] <= max(10_000, r["sent99"] / 10)]


def why_not(runs):
    """Why these runs give no result, or an empty string."""
    valid = on_time(runs)
    if (len(runs) - len(valid)) * 10 > len(runs):
        return "SENT LATE"
    if len(valid) < MIN_RUNS:
        return f"{len(valid)} RUNS"
    return "FEEDS BEHIND" if min(r["kept"] for r in runs) < 99 else ""


def against_control(cells, host, trial, wl):
    """(verdict, ratio, low, high, why there is none)"""
    flood, alone = (cells.get((host, w), {}).get(trial, []) for w in (wl, CONTROL))
    if why := why_not(flood) or why_not(alone):
        return "no result", None, None, None, why
    a, b = ([r["sent99"] for r in on_time(x)] for x in (flood, alone))
    lo, hi = boot_ci(a, b, random.Random(f"{SEED}|{host}|{trial}|{wl}"))
    return "delay" if lo > LIMIT else "none" if hi <= LIMIT else "open", _eff(a, b), lo, hi, ""


def decide(seen, hosts):
    for host in hosts:
        for wl in FLOODS:
            for trial, want in (("plain", "none"), ("plain-held", "delay")):
                if (got := seen[host, trial, wl][0]) != want:
                    return f"NONE: {trial} should be '{want}' and is '{got}' on {host}, {wl}: this run cannot tell a delay from no delay"
    got = {wl: [seen[h, "rt2-base", wl][0] for h in hosts] for wl in FLOODS}
    if on := [wl for wl in FLOODS if set(got[wl]) == {"delay"}]:
        return f"GO ON: {', '.join(on)}: rt2-base shows a delay at p99 against {CONTROL} on every host"
    if all(set(v) == {"none"} for v in got.values()):
        return f"STOP: rt2-base shows no delay at p99 against {CONTROL} on any host at any number of feeds"
    return "OPEN: rt2-base " + "; ".join(f"{wl}: {', '.join(v)}" for wl, v in got.items())


def main(a):
    if "--trials" not in a or a[-1] == "--trials" or len(a) < 3:
        sys.exit(__doc__)
    i = a.index("--trials")
    with open(a[i + 1]) as f:
        names = [l.split("|")[0] for l in f if l.strip() and not l.startswith("#")]
    cells = read(a[:i] + a[i + 2:])
    hosts = sorted({h for h, _ in cells})
    print("# Order burst\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    for host, wl in sorted(cells):
        print(f"## {host}, {wl}\n\n| trial | runs | sent late | p50, us | p99, us | p99 from the hand-over, us | sent late p99, us | feed messages/s | read in time, lowest % | feed delay p99, us | cores | |\n" + "|---" * 12 + "|")
        for t in names:
            if runs := cells[host, wl].get(t):
                # Invalid runs are counted, and are in no other figure unless every run is invalid.
                valid = on_time(runs) or runs
                us = " | ".join(f"{med(valid, n) / 1e3:.1f}" for n in ("p50", "p99", "sent99", "late"))
                cores = statistics.median(r["cpu"] / 1e3 / r["s"] for r in valid)
                print(f"| {t} | {len(runs)} | {len(runs) - len(on_time(runs))} | {us} | {med(valid, 'rate'):.0f} | {min(r['kept'] for r in runs):.1f} | {med(valid, 'feed99') / 1e3:.1f} | {cores:.2f} | {why_not(runs)} |")
            else:
                print(f"| {t} | 0 |" + " - |" * 9 + " NOT RUN |")
        print()
    seen = {(h, t, wl): against_control(cells, h, t, wl) for h in hosts for t in names for wl in FLOODS}
    for host in hosts:
        print(f"## {host}: each flood against {CONTROL}, p99 from the hand-over\n\n| trial | workload | ratio | 95% interval | |\n|---|---|---|---|---|")
        for t in names:
            for wl in FLOODS:
                v, x, lo, hi, why = seen[host, t, wl]
                print(f"| {t} | {wl} | no result: {why} | - | - |" if why else f"| {t} | {wl} | {x:.2f} | {lo:.2f} to {hi:.2f} | {v} |")
        print()
    print("DECISION: " + decide(seen, hosts))


if __name__ == "__main__":
    main(sys.argv[1:])

#!/usr/bin/env python3
"""Order burst (docs/order-burst.md): whether the run counts, then every trial per host and workload, and each flood against its own control.

Usage: order_burst_table.py INDEX_CSV... --trials configs/order-burst/trials

EXPLORATORY: nothing here is registered, and this page decides nothing: it is the measurement before a change. Medians over the valid runs of the
runs' own figures; hosts are never pooled. The headline is the delay from the time the marked message was due. The ratio and the saving use the
delay from its hand-over to the kernel, so that a late exchange is not charged to a runtime. p99.9 is not decided.
The control of a flood is order-alone with the same number of messages per burst: the marked feed gets the same bursts, and the other feeds are
silent. Ratio: median p99 in the flood over median p99 in the control, with a 95% bootstrap interval. "delay": the whole interval is above 1.5.
"none": the whole interval is at or below 1.5. Otherwise "open".
Saving: p99 from the hand-over of rt2-base minus that of rt2-biased. It can be below 0.
A run is left out when the p99 of the exchange's own lateness is over 50 us. A trial is without a figure in a workload when more than 2 of its 20
runs are late (SENT LATE) or missing (n of 20 RUNS), counted together, or when it read under 99% of the feed messages in time in any run (FEEDS BEHIND).
A flood has a queue when in every valid run, at half of the orders or more, at least a quarter of the other feeds had unread messages as the
marked one came. Without that the row says NO QUEUE. smol-biased reads the other feeds before the marked one, so few are left waiting: its row
says FEEDS READ FIRST when its median p50 from the hand-over is over twice the one of its control.
First line: NO RESULT (a host or a needed trial is incomplete), NONE (a needed trial had no queue, plain is slow, or plain-held is not), or valid.
The needed trials are plain, plain-held, rt2-base and rt2-biased, in the floods and their controls."""
import csv, json, os, random, re, statistics, sys

from round2_verdict import SEED, _eff, boot_ci

HOSTS, RUNS, MAX_LOST, LATE_NS, LIMIT = 2, 20, 2, 50_000, 1.5
CONTROLS = ("order-alone-10", "order-alone-200")
FLOODS = ("order-burst-8x10", "order-burst-32x10", "order-burst-64x10", "order-burst-32x200")
NEEDED = ("plain", "plain-held", "rt2-base", "rt2-biased")
FIELDS = {"sent99": "order_from_sent_p99_ns", "sent50": "order_from_sent_p50_ns", "late": "order_send_lag_p99_ns", "kept": "order_feed_kept_up_pct",
          "rate": "order_feed_read_per_s", "feed99": "order_feed_delay_p99_ns", "cpu": "cpu_ms", "feeds": "order_feeds", "waiting": "order_waiting_feeds_p50"}
COLUMNS = ("trial", "runs", "sent late", "p50, us", "p99, us", "p99 from the hand-over, us", "sent late p99, us", "feed messages/s", "read in time, lowest %",
           "feed delay p99, us", "cores", "other feeds waiting, p50", "rt2-base minus rt2-biased, p99 from the hand-over, us", "")


def control(flood):
    """The control with the same number of messages per burst."""
    return "order-alone-" + flood.rsplit("x", 1)[1]


def read(paths):
    """{(host, workload): {trial: [run]}}. A run's file is the one beside its own index, never one found from the current folder: every host has the same names."""
    cells, seen = {}, set()
    for path in paths:
        path = os.path.abspath(path)
        host = re.search(r"/(host-\d+)/", path)
        host = host[1] if host else "one host"
        with open(path, newline="") as f:
            for r in csv.DictReader(f):
                k = (host, r["workload"], r["trial"], r["rep"])
                if k in seen:
                    sys.exit(f"error: {path}: run {k} is there twice")
                seen.add(k)
                if r["rep"] not in map(str, range(1, RUNS + 1)):
                    sys.exit(f"error: {path}: run {k}: {r['rep']} is not a run from 1 to {RUNS}")
                raw = os.path.join(os.path.dirname(path), r["label"], r["trial"], r["workload"], f"rep{r['rep']}.json")
                try:
                    with open(raw) as g:
                        d = json.load(g)
                except (OSError, ValueError) as e:
                    sys.exit(f"error: {raw}: {e}")
                if (d["runtime"], d["workload"], float(d["p99"])) != (r["runtime"], r["workload"], float(r["p99_ns"])):
                    sys.exit(f"error: {raw} is not the run in {path}: another runtime, workload or p99")
                run = {n: float(d[x]) for n, x in FIELDS.items()} | {"p50": float(r["p50_ns"]), "p99": float(r["p99_ns"]), "s": float(r["measure_s"])}
                cells.setdefault((host, r["workload"]), {}).setdefault(r["trial"], []).append(run)
    return cells


def med(runs, name):
    return statistics.median(r[name] for r in runs)


def on_time(runs):
    """The valid runs: those in which the exchange itself was not late."""
    return [r for r in runs if r["late"] <= LATE_NS]


def why_not(runs):
    """Why these runs give no result, or an empty string."""
    late, missing, why = len(runs) - len(on_time(runs)), RUNS - len(runs), []
    if late + missing > MAX_LOST:
        why += ["SENT LATE"] * (late > 0) + [f"{len(runs)} of {RUNS} RUNS"] * (missing > 0)
    if any(r["kept"] < 99 for r in runs):
        why.append("FEEDS BEHIND")
    return ", ".join(why)


def queued(runs):
    """Whether a quarter of the other feeds waited, in every valid run."""
    return all(r["waiting"] * 4 >= r["feeds"] - 1 for r in on_time(runs))


def against_control(cells, host, trial, wl):
    """(verdict, ratio, low, high, why there is none, note on the queue)"""
    flood, alone = (cells.get((host, w), {}).get(trial, []) for w in (wl, control(wl)))
    if why := why_not(flood) or why_not(alone):
        return "no result", None, None, None, why, ""
    flood, alone = on_time(flood), on_time(alone)
    a, b = ([r["sent99"] for r in x] for x in (flood, alone))
    lo, hi = boot_ci(a, b, random.Random(f"{SEED}|{host}|{trial}|{wl}"))
    note = "" if queued(flood) else "FEEDS READ FIRST" if trial == "smol-biased" and med(flood, "sent50") > 2 * med(alone, "sent50") else "NO QUEUE"
    return "delay" if lo > LIMIT else "none" if hi <= LIMIT else "open", _eff(a, b), lo, hi, "", note


def saving(cell):
    """How much later the order of rt2-base leaves than that of rt2-biased, at p99 from the hand-over, in us."""
    base, biased = (cell.get(t, []) for t in ("rt2-base", "rt2-biased"))
    if why_not(base) or why_not(biased):
        return "no result"
    return f"{(med(on_time(base), 'sent99') - med(on_time(biased), 'sent99')) / 1e3:.1f}"


def verdict(cells, seen, hosts):
    """The first line of the page."""
    if len(hosts) != HOSTS:
        return f"NO RESULT: {len(hosts)} of {HOSTS} hosts"
    for host in hosts:
        for wl in CONTROLS + FLOODS:
            for trial in NEEDED:
                if why := why_not(cells.get((host, wl), {}).get(trial, [])):
                    return f"NO RESULT: {trial} on {host}, {wl}: {why}"
    for host in hosts:
        for wl in FLOODS:
            for trial in NEEDED:
                if not queued(cells[host, wl][trial]):
                    return f"NONE: {trial} had no queue on {host}, {wl}"
    for host in hosts:
        for wl in FLOODS:
            for trial, want in (("plain", "none"), ("plain-held", "delay")):
                if (got := seen[host, trial, wl][0]) != want:
                    return f"NONE: {trial} should be '{want}' and is '{got}' on {host}, {wl}: this run cannot tell a delay from no delay"
    return "RESULT: valid"


def main(a):
    if "--trials" not in a or a[-1] == "--trials" or len(a) < 3:
        sys.exit(__doc__)
    i = a.index("--trials")
    with open(a[i + 1]) as f:
        names = [l.split("|")[0] for l in f if l.strip() and not l.startswith("#")]
    cells = read(a[:i] + a[i + 2:])
    hosts = sorted({h for h, _ in cells})
    # The needed trials are judged even if the trials file does not name them.
    seen = {(h, t, wl): against_control(cells, h, t, wl) for h in hosts for t in dict.fromkeys((*names, *NEEDED)) for wl in FLOODS}
    first = verdict(cells, seen, hosts)
    print(f"{first}\n\n# Order burst\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    for host, wl in sorted(cells):
        print(f"## {host}, {wl}\n\n| {' | '.join(COLUMNS)} |\n" + "|---" * len(COLUMNS) + "|")
        for t in names:
            if runs := cells[host, wl].get(t):
                # Invalid runs are counted, and are in no other figure unless every run is invalid.
                valid = on_time(runs) or runs
                us = " | ".join(f"{med(valid, n) / 1e3:.1f}" for n in ("p50", "p99", "sent99", "late"))
                cores = statistics.median(r["cpu"] / 1e3 / r["s"] for r in valid)
                waiting = f"{med(valid, 'waiting'):g} of {med(valid, 'feeds') - 1:g}"
                saved = saving(cells[host, wl]) if t == "rt2-base" else "-"
                print(f"| {t} | {len(runs)} | {len(runs) - len(on_time(runs))} | {us} | {med(valid, 'rate'):.0f} | {min(r['kept'] for r in runs):.1f} | {med(valid, 'feed99') / 1e3:.1f} | {cores:.2f} | {waiting} | {saved} | {why_not(runs)} |")
            else:
                print(f"| {t} | 0 |" + " - |" * (len(COLUMNS) - 3) + " NOT RUN |")
        print()
    for host in hosts:
        print(f"## {host}: each flood against its control, p99 from the hand-over\n\n| trial | workload | ratio | 95% interval | |\n|---|---|---|---|---|")
        for t in names:
            for wl in FLOODS:
                v, x, lo, hi, why, note = seen[host, t, wl]
                print(f"| {t} | {wl} | no result: {why} | - | - |" if why else f"| {t} | {wl} | {x:.2f} | {lo:.2f} to {hi:.2f} | {v}{note and ', ' + note} |")
        print()
    sys.exit(first.startswith("NO RESULT"))


if __name__ == "__main__":
    main(sys.argv[1:])

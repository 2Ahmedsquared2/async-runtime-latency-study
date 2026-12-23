#!/usr/bin/env python3
"""A22: one table per host, pass and workload with every trial, who keeps a core awake in it, and the CPU time it took.

Usage: rt2_table.py INDEX_CSV... --trials configs/rt2/<stage>.trials

Medians over the runs of the runs' own p50, p99 and p99.9. No test is made here: the verdicts are in VERDICTS.md. p99.9 only when every run has 100,000 operations.
Cores: CPU time of the process in the measured part over the length of that part, from the raw file of each run. In the tick-to-order workloads the exchange's thread
is not in it. In the other workloads the harness's own helper threads are, for every trial alike. Sleeps: how often the runtime's thread gave up its core by itself
(voluntary context switches), per operation. Sent late: p99 of how late the exchange sent its ticks, tick to order only; above 10 us the trial has no result in that
table (A22, point 3), whatever VERDICTS.md says."""
import csv, json, os, re, statistics, sys

LATE_US = 10


def trials(path):
    """[(name, who keeps a core awake)] in the order of the file."""
    with open(path) as f:
        lines = [l.strip() for l in f]
    said = dict(l[len("# awake: "):].split("|", 1) for l in lines if l.startswith("# awake: "))
    names = [l.split("|")[0] for l in lines if l and not l.startswith("#")]
    if silent := [n for n in names if n not in said]:
        sys.exit(f"error: {path}: no awake line for {', '.join(silent)}")
    return [(n, said[n]) for n in names]


def raw(index, row):
    """The raw record of one run, or {} when it cannot be read."""
    try:
        with open(os.path.join(os.path.dirname(index), *row["file"].split("/")[-4:])) as f:   # <label>/<trial>/<workload>/rep<n>.json beside the index
            d = json.load(f)
    except (OSError, ValueError):
        return {}
    return d if isinstance(d, dict) else {}


def number(d, k):
    return d[k] if type(d.get(k)) in (int, float) and d[k] >= 0 else None


def median(xs, form):
    """One run without the figure leaves the cell without one: the rest would be another set of runs."""
    return "not recorded" if None in xs else format(statistics.median(xs), form)


def lag(late):
    return median(late, ".1f") + (": NO RESULT" if None in late or statistics.median(late) > LATE_US else "")


def main(a):
    if "--trials" not in a or a[-1] == "--trials":
        sys.exit(__doc__)
    i = a.index("--trials")
    names, cells = trials(a[i + 1]), {}
    for path in a[:i] + a[i + 2:]:
        host = re.search(r"/(host-\d+)/", os.path.abspath(path))
        with open(path, newline="") as f:
            for r in csv.DictReader(f):
                d = raw(path, r)
                cpu, ops, slept, late = (number(d, k) for k in ("cpu_ms", "count", "measured_thread_vcsw", "t2o_send_lag_p99_ns"))
                cells.setdefault((host[1] if host else "one host", r["label"], r["workload"]), {}).setdefault(r["trial"], []).append(
                    (float(r["p50_ns"]) / 1e3, float(r["p99_ns"]) / 1e3, float(r["p999_ns"]) / 1e3 if int(r["count"]) >= 100_000 else None,
                     None if cpu is None else cpu / 1e3 / float(r["measure_s"]), None if slept is None or not ops else slept / ops, None if late is None else late / 1e3))
    print("# A22: every trial, who keeps a core awake, and its CPU time\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    for (host, label, wl), by in sorted(cells.items()):
        print(f"## {host}, {label}, {wl}\n\n| trial | who keeps a core awake | runs | p50, us | p99, us | p99.9, us | cores used | sleeps per operation | sent late, us |\n|---|---|---|---|---|---|---|---|---|")
        for name, who in names:
            v = by.get(name)
            if not v:
                print(f"| {name} | {who} | 0 | - | - | - | - | - | - |")
                continue
            p50, p99, p999, cores, slept, late = zip(*v)
            tail = "n/a" if None in p999 else median(p999, ".2f")
            print(f"| {name} | {who} | {len(v)} | {median(p50, '.2f')} | {median(p99, '.2f')} | {tail} | {median(cores, '.2f')} | {median(slept, '.3f')} | {lag(late) if wl.startswith("t2o-") else "-"} |")
        print()


if __name__ == "__main__":
    main(sys.argv[1:])

#!/usr/bin/env python3
"""A22: one table per host, pass and workload with every trial, who keeps a core awake in it, and the CPU time it took.

Usage: rt2_table.py INDEX_CSV... --trials configs/rt2/<stage>.trials [--a25]   (--a25: the stage rivals, amendment A25)

Medians over the runs of the runs' own p50, p99 and p99.9. No test is made here: the verdicts are in VERDICTS.md. p99.9 only when every run has 100,000 operations.
Cores: CPU time of the process in the measured part over the length of that part, from the raw file of each run. In the tick-to-order workloads the exchange's thread
is not in it. In the other workloads the harness's own helper threads are, for every trial alike. Sleeps: how often the runtime's thread gave up its core by itself
(voluntary context switches), per operation; in tick to order an operation is a tick, and about one tick in seven leads to an order. Sent late: p99 of how late the exchange sent its ticks, tick to order only; above 10 us the trial has no result in that
table (A22, point 3), and VERDICTS.md gives its pairs no verdict there.
A host packs its whole results folder after each pass, so its second index file holds the rows of the first pass again: a row that is the same is counted once."""
import csv, os, re, statistics, sys

from round2_verdict import A22_READING, LAG, a22_not_given, a22_pinned, a22_stage, explicit, no_result, number, raw, scope, uneven, use_a25


def trials(path):
    """([(name, who keeps a core awake)] in the order of the file, its pairs)."""
    with open(path) as f:
        lines = [l.strip() for l in f]
    said = dict(l[len("# awake: "):].split("|", 1) for l in lines if l.startswith("# awake: "))
    names = [l.split("|")[0] for l in lines if l and not l.startswith("#")]
    if silent := [n for n in names if n not in said]:
        sys.exit(f"error: {path}: no awake line for {', '.join(silent)}")
    return [(n, said[n]) for n in names], explicit(lines), lines


def median(xs, form):
    """One run without the figure leaves the cell without one: the rest would be another set of runs."""
    return "not recorded" if None in xs else format(statistics.median(xs), form)


def lag(late):
    return median([None if x is None else x / 1e3 for x in late], ".1f") + (": NO RESULT" if no_result(late) else "")


def main(a):
    amendment = "A22"
    if "--a25" in a:
        a = [x for x in a if x != "--a25"]; amendment = "A25"; use_a25()
    if "--trials" not in a or a[-1] == "--trials":
        sys.exit(__doc__)
    i = a.index("--trials")
    (names, pairs, lines), cells, seen = trials(a[i + 1]), {}, {}
    for path in a[:i] + a[i + 2:]:
        host = re.search(r"/(host-\d+)/", os.path.abspath(path)); host = host[1] if host else "one host"
        with open(path, newline="") as f:
            rd = csv.DictReader(f)
            for r in rd:
                k = (host, r["label"], r["trial"], r["workload"], r["rep"]); at = f"{path}:{rd.line_num}"
                if k in seen:   # the same rule as round2_verdict.py: the second archive of a host repeats the rows of its first pass
                    if seen[k][0] == r: continue
                    sys.exit(f"error: duplicate run {k[1:]} with different data: {seen[k][1]} and {at}")
                seen[k] = (r, at)
                d = raw(path, r)
                cpu, slept, late = (number(d, x) for x in ("cpu_ms", "measured_thread_vcsw", LAG))
                ops = number(d, "t2o_ticks" if r["workload"].startswith("t2o-") else "count")
                cells.setdefault((host, r["label"], r["workload"]), {}).setdefault(r["trial"], []).append(
                    (float(r["p50_ns"]) / 1e3, float(r["p99_ns"]) / 1e3, float(r["p999_ns"]) / 1e3 if int(r["count"]) >= 100_000 else None,
                     None if cpu is None else cpu / 1e3 / float(r["measure_s"]), None if slept is None or not ops else slept / ops, late))
    only = scope(lines)
    print(f"# {amendment}: every trial, who keeps a core awake, and its CPU time\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    wls = sorted({wl for _, _, wl in cells}); stage = a22_stage(wls)
    for note in (A22_READING[stage] if stage else "", a22_pinned(pairs, lines), a22_not_given(wls)):
        if note:
            print(note + "\n")
    for (host, label, wl), by in sorted(cells.items()):
        print(f"## {host}, {label}, {wl}\n\n| trial | who keeps a core awake | runs | p50, us | p99, us | p99.9, us | cores used | sleeps per operation | sent late, us |\n|---|---|---|---|---|---|---|---|---|")
        for name, who in names:
            v = by.get(name)
            if not v:
                if only.get(name, wl) != wl:   # it does not run here, so nothing is missing
                    continue
                print(f"| {name} | {who} | 0 | - | - | - | - | - | - |")
                continue
            p50, p99, p999, cores, slept, late = zip(*v)
            tail = "n/a" if None in p999 else median(p999, ".2f")
            print(f"| {name} | {who} | {len(v)} | {median(p50, '.2f')} | {median(p99, '.2f')} | {tail} | {median(cores, '.2f')} | {median(slept, '.3f')} | {lag(late) if wl.startswith('t2o-') else '-'} |")
        print()
        most, short = uneven({(name, wl): len(by.get(name, ())) for name, _ in names if only.get(name, wl) == wl})
        if short:
            print(f"WARNING: fewer runs than the fullest row, which has {most}. {short}. The missing runs may be the slow ones, so the medians of such a row can be too low.\n")


if __name__ == "__main__":
    main(sys.argv[1:])

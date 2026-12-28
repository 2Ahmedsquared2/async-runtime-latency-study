#!/usr/bin/env python3
"""Two latency tables made from the JSON file of each run. Medians only: no test, no interval, no verdict. Hosts are never pooled.

Usage: latency_tables.py cpu RUN_DIR              CPU time beside every cell of a comparison run, as CSV
       latency_tables.py percentiles ROOT...      base and final p50, p75 and p99, as Markdown; each ROOT holds folders named by run id

cpu: cpu_ms is user + system time of the whole process in the measured part of a run, ops its operation count (`count`). The CPU time of an
operation is worked out per run, and the median is taken over the runs. A run without a cpu_ms above 0 is refused: the binary writes 0 when nothing
was charged.
percentiles: the pairs are those of configs/tables/base-final. p50 and p99 are stored in the file of a run. p75 is not, so it is read from the
stored histogram by the same rule (the highest value that counts as equal to the one at that rank). Every file is checked: p50 and p99 read in
this way must be the stored ones. A cell is the median over the runs. The speed-up is base over final of these medians.

A run that stands twice in a folder (each phase repeats the earlier ones) counts once, and two different files for one run are refused."""
import base64, csv, itertools, json, math, os, re, statistics, struct, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAIRS = os.path.join(ROOT, "configs/tables/base-final")
WORKLOADS = ("wake", "spawn", "timer1ms", "echo64")
RUN_FILE = re.compile(r"(?:.*/)?(host-\d+)/(?:.*/)?([^/]+)/([^/]+)/([^/]+)/rep(\d+)\.json")
V2 = 0x1C849313   # cookie of an uncompressed HdrHistogram V2, 8-byte words
med = statistics.median


def load(run, label=None):
    """{(host, label, trial, workload): {repeat: record}} of a run folder, published or collected."""
    out, first = {}, {}
    for d, dirs, files in os.walk(run):
        dirs.sort()
        for f in sorted(files):
            path = os.path.join(d, f)
            m = RUN_FILE.fullmatch(os.path.relpath(path, run))
            if not m or label not in (None, m[2]):
                continue
            with open(path, "rb") as fh:
                raw = fh.read()
            key = m.groups()
            if key in first:
                if first[key][1] != raw:
                    sys.exit(f"error: two different files for one run: {first[key][0]} and {path}")
                continue
            first[key] = path, raw
            try:
                out.setdefault(key[:4], {})[int(key[4])] = json.loads(raw)
            except ValueError as e:
                sys.exit(f"error: {path}: {e}")
    if not out:
        sys.exit(f"error: no run file host-<i>/.../{label or '<label>'}/<trial>/<workload>/rep<k>.json in {run}")
    return out


def uneven(name, counts):
    """A warning that names the cells with fewer runs than the fullest one, in a list of none or one. counts: {cell as text: its runs}."""
    most = max(counts.values(), default=0)
    short = [f"{cell} {n}" for cell, n in counts.items() if n < most]
    return [f"WARNING: {name}: fewer runs than the fullest cell, which has {most}: {', '.join(short)}. The missing runs may be the slow ones."] if short else []


def cpu_warnings(rows):
    """uneven() for each label of cpu_table(). A trial that ran on one host only has a cell with 0 runs on the others. One that ran in no
    workload but some may never have been planned in the rest, so these cells are named apart. So is a trial that only another label has."""
    rows, out, nowhere, gone = rows[1:], [], {}, []
    hosts, ran, trials = dict.fromkeys(r[0] for r in rows), {(r[2], r[3]) for r in rows}, dict.fromkeys(r[2] for r in rows)
    for label in dict.fromkeys(r[1] for r in rows):
        runs = {(r[0], r[2], r[3]): r[4] for r in rows if r[1] == label}
        cells = list(itertools.product(dict.fromkeys(t for _, t, _ in runs), dict.fromkeys(w for *_, w in runs)))
        out += uneven(label, {" ".join((h, *c)): runs.get((h, *c), 0) for h in hosts for c in cells if c in ran})
        nowhere |= dict.fromkeys(" ".join(c) for c in cells if c not in ran)
        if absent := [t for t in trials if not any(r[1:3] == (label, t) for r in rows)]:
            gone.append(f"{label} has no run of {', '.join(absent)}, which another label has")
    for what in ([f"no host has one of {', '.join(nowhere)}"] if nowhere else []) + gone:
        out.append(f"Not checked, whether runs are missing: {what}. The run files do not say whether these were never planned or are all lost.")
    return out


def cpu_table(run):
    rows = [("host", "label", "setup", "workload", "runs", "cpu_ms_median", "ops_median", "cpu_us_per_op_median", "p99_ns_median")]
    for key, runs in sorted(load(run).items()):
        rs = list(runs.values())
        if any(not r.get("cpu_ms") or not r.get("count") for r in rs):
            sys.exit(f"error: {' '.join(key)}: a run without a CPU time or an operation count")
        rows.append((*key, len(rs), med(r["cpu_ms"] for r in rs), med(r["count"] for r in rs), round(med(1000 * r["cpu_ms"] / r["count"] for r in rs), 4),
                     med(r["p99"] for r in rs)))
    return rows


def histogram(text):
    """[(highest equivalent value, count)] of a base64 HdrHistogram V2, in rising order."""
    raw = base64.b64decode(text, validate=True)
    cookie, size, offset, digits, low, _, ratio = struct.unpack_from(">Iiiiqqd", raw)
    if cookie != V2 or offset or ratio not in (0.0, 1.0) or low < 1 or len(raw) != 40 + size:
        raise ValueError("not a plain HdrHistogram V2")
    sub = 1 << math.ceil(math.log2(2 * 10 ** digits))   # counts in the first bucket; each later bucket adds half as many
    half, unit = sub // 2, int(math.log2(low))
    out, i, at = [], 0, 40
    while at < len(raw):
        n = shift = 0
        for k in range(9):   # ZigZag LEB128: 7 bits a byte, the ninth byte whole
            b = raw[at]; at += 1
            n |= (b if k == 8 else b & 127) << shift; shift += 7
            if k < 8 and not b & 128:
                break
        n = (n >> 1) ^ -(n & 1)
        if n < 0:      # that many empty counts
            i -= n
            continue
        if n:
            bucket, pos = (0, i) if i < sub else (i // half - 1, i % half + half)
            out.append((((pos + 1) << (bucket + unit)) - 1, n))
        i += 1
    return out


def at_share(counts, share):
    need, seen = max(1, math.ceil(share * sum(n for _, n in counts))), 0
    for value, n in counts:
        seen += n
        if seen >= need:
            return value
    raise ValueError("the histogram is empty")


def percentiles(r):
    """p50, p75, p99 of one run in ns."""
    counts = histogram(r["hist_base64_v2"])
    if sum(n for _, n in counts) != r["count"]:
        raise ValueError("the histogram does not hold `count` samples")
    out = [min(at_share(counts, q), r["max"]) for q in (.50, .75, .99)]
    if (out[0], out[2]) != (r["p50"], r["p99"]):
        raise ValueError(f"p50 and p99 read from the histogram are {out[0]} and {out[2]}, the stored ones {r['p50']} and {r['p99']}")
    return out


def us(ns):
    x = ns / 1000
    return f"{x:.2f}" if x < 10 else f"{x:.1f}" if x < 1000 else f"{x:.0f}"


def pairs(path=PAIRS):
    with open(path) as fh:
        return [ln.rstrip("\n").split("|") for ln in fh if ln.strip() and not ln.startswith("#")]


def percentile_table(roots, wanted=None):
    wanted = wanted or pairs()
    where = {}
    for run in dict.fromkeys(p[1] for p in wanted):
        hit = [d for r in roots if os.path.isdir(d := os.path.join(r, run))]
        if len(hit) != 1:
            print(f"error: {'no folder' if not hit else 'more than one folder'} {run} in {' '.join(roots)}. The raw files of the search runs are not in this "
                  "repository", file=sys.stderr)
            sys.exit(64)
        where[run] = hit[0]
    lines = ["# Base and final of each runtime: p50, p75, p99 in us", "",
             "Made by `scripts/latency_tables.py percentiles` from the search runs in `configs/tables/base-final`. Each cell is the median over the runs of one host.",
             "Descriptive: no test and no interval. The comparison run, and not this table, is the source of latency claims. The hosts of two run ids are",
             "different machines, so a number here is read beside its own base only.", "",
             "Some finals were chosen on these same runs, which can make their speed-ups look larger than they are. A final is a setup and not only a runtime:",
             "`smol-pin3-nodelayoff` has TCP_NODELAY off, and `glommio-pin3-spin7` keeps its core busy for up to 7 us before it sleeps. CPU time is not in this table.", "",
             "| runtime | workload | host | n | base p50 / p75 / p99 (us) | final p50 / p75 / p99 (us) | speed-up p50 / p75 / p99 |", "|---|---|---|---|---|---|---|"]
    warnings = []
    for name, run, label, *trials in wanted:
        data, counts = load(where[run], label), {}
        for w in WORKLOADS:
            for host in sorted({k[0] for k in data}):
                cells = []
                for t in trials:
                    rs = data.get((host, label, t, w))
                    if not rs:
                        sys.exit(f"error: {run}: no runs of {t} {w} on {host}")
                    try:
                        cells.append((len(rs), [med(v) for v in zip(*map(percentiles, rs.values()))]))
                    except (ValueError, KeyError, struct.error, IndexError) as e:
                        sys.exit(f"error: {run} {host} {label} {t} {w}: {e}")
                (n, b), (m, f) = cells
                counts |= {f"h{host[5:]} {t} {w}": k for t, (k, _) in zip(trials, cells)}
                lines.append(f"| {name} | {w} | h{host[5:]} | {n}/{m} | {' / '.join(map(us, b))} | {' / '.join(map(us, f))} | "
                             + " / ".join(f"{x / y:.1f}x" for x, y in zip(b, f)) + " |")
        warnings += uneven(name, counts)
    return "\n".join(lines + ([""] + warnings if warnings else [])) + "\n"


def main(a):
    if len(a) == 2 and a[0] == "cpu":
        rows = cpu_table(a[1])
        csv.writer(sys.stdout, lineterminator="\n").writerows(rows)
        for line in cpu_warnings(rows):
            print(line, file=sys.stderr)   # not in the CSV, which reproduce_tables.sh compares byte for byte
    elif len(a) > 1 and a[0] == "percentiles":
        print(percentile_table(a[1:]), end="")
    else:
        print(__doc__, file=sys.stderr)
        sys.exit(64)


if __name__ == "__main__":
    main(sys.argv[1:])

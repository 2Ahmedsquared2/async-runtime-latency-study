"""Scratch, never merged: the helper of .github/trial.sh.
trial.py fit <folder>           copies the two trials files there, with the exchange on CPUs that this machine can give it. The program keeps CPU 3.
trial.py sys <folder>           a made-up /sys with 16 CPUs, polling and three idle states each, as in tests/sh/order_host.sh
trial.py counts <results> <page>   what the records and the page hold, without any delay or ratio
trial.py verdicts <index.csv>   the figures of plain and plain-held; refuses records of any other trial"""
import collections, csv, glob, json, os, re, sys

sys.path.insert(0, "scripts")
import order_burst_table as T

FLOODS = T.FLOODS
# Only these words of a row are printed. The rest of its last column can hold figures.
LABELS = ("SENT LATE", "BURSTS RAN TOGETHER", "TWO GROUPS", "HELPERS ON A MEASURED CPU", "FEEDS BEHIND", "ONE RUN APART", "EVERY RUN FAILED", "NOT RUN",
          "NO QUEUE", "FEEDS READ FIRST", "runtime's thread not seen", "no result", *(f"{n} of 20 RUNS" for n in range(1, 20)))


def core_of(cpu):
    with open(f"/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list") as f:
        out = []
        for part in f.read().strip().split(","):
            a, _, b = part.partition("-")
            out += range(int(a), int(b or a) + 1)
        return out


def fit(folder):
    cpus = sorted(os.sched_getaffinity(0))
    free = [c for c in cpus if c not in core_of(3)]
    assert 3 in cpus and len(free) >= 2, (cpus, core_of(3))
    a, b = free[:2]
    print(f"MACHINE {len(cpus)} CPUs, cores {sorted({tuple(core_of(c)) for c in cpus})}: exchange {a},{b}, program 3")
    os.makedirs(folder, exist_ok=True)
    for name in ("trials", "idle-on.trials"):
        with open(f"configs/order-burst/{name}") as f:
            text = f.read()
        trials = sum(bool(l.strip()) and not l.startswith("#") for l in text.splitlines())
        assert text.count("ARL_ORDER_CPUS=2,4") == trials, (name, trials)
        print(f"{name}: {trials} trials fitted")
        with open(os.path.join(folder, name), "w") as f:
            f.write(text.replace("ARL_ORDER_CPUS=2,4", f"ARL_ORDER_CPUS={a},{b}"))


def made_up_sys(folder):
    for c in range(16):
        for k in range(4):
            d = os.path.join(folder, f"devices/system/cpu/cpu{c}/cpuidle/state{k}")
            os.makedirs(d)
            for name, value in (("disable", "0"), ("name", f"S{k}")):
                with open(os.path.join(d, name), "w") as f:
                    f.write(value + "\n")


def counts(folder, page):
    index = os.path.join(folder, "index.csv")
    with open(index, newline="") as f:
        rows = list(csv.DictReader(f))
    print("rows by label:", dict(collections.Counter(r["label"] for r in rows)))
    print("rows by label and workload:", {f"{a} {b}": n for (a, b), n in sorted(collections.Counter((r["label"], r["workload"]) for r in rows).items())})
    for label in ("aws-idle-on", "aws"):
        print(f"runs of each trial, {label}:", dict(sorted(collections.Counter(r["trial"] for r in rows if r["label"] == label).items())))
    records = glob.glob(os.path.join(glob.escape(folder), "aws*", "*", "*", "rep*.json"))
    seen, runtime_marked, idle_lists, idle_cpus = 0, collections.Counter(), collections.Counter(), collections.Counter()
    for path in records:
        with open(path) as f:
            d = json.load(f)
        seen += 1
        runtime_marked[d["runtime"], sum(bool(t["runtime"]) for t in d["order_threads"])] += 1
        idle_cpus[",".join(sorted(d["order_idle"]))] += 1
        idle_lists["empty" if not any(d["order_idle"].values()) else "with states"] += 1
    print(f"records on disk: {seen}; idle lists: {dict(idle_lists)}; CPUs in them: {dict(idle_cpus)}")
    print("records by runtime and number of threads marked as the runtime's:", {f"{a} {n}": c for (a, n), c in sorted(runtime_marked.items())})
    parts, hosts = T.read([index])
    for h, of in hosts.items():
        print(f"{h}: order of the runs: {T.order_fault(of) or 'as planned'}")
        print(f"{h}: idle states: {T.idle_fault(h, parts[T.OFF][0], of) or 'off'}")
    print("failed runs by label:", {label: len(parts[label][1]) for label in parts})
    with open(page) as f:
        lines = f.read().splitlines()
    print("page, first line:", lines[0])
    end = lines.index("## Failed runs")
    print("page, rows under Failed runs:", sum(l.startswith("| one host") for l in lines[end:]))
    for line in lines[:end]:
        if line.startswith("## "):
            print("page, section:", line)
        elif re.match(r"\| (one host|[a-z0-9]+(-[a-z0-9]+)*) \|", line) and not line.startswith(("| trial ", "| host ")):
            cells = [c.strip() for c in line.strip("| ").split("|")]
            names = [c for c in cells[:3] if c == "one host" or re.fullmatch(r"(order-|tokio|smol|glommio|monoio|compio|rt2|plain)[a-z0-9-]*", c)]
            print("  row:", " ".join(names), "|", ", ".join(x for x in LABELS if re.search(rf"(?<!\d){re.escape(x)}", line)) or "no label")
    with open(sys.argv[4]) as f:
        names = [l.split("|")[0] for l in f if l.strip() and not l.startswith("#")]
    for name, _, held, why in T.predictions(parts, hosts, names, T.refused(parts, hosts)):
        print(f"{name}: {held}" + (f": {why}" if held == "NOT SHOWN" else ""))


def verdicts(index):
    parts, hosts = T.read([index])
    cells = parts[T.OFF][0]
    assert {t for trials in cells.values() for t in trials} <= {"plain", "plain-held"}
    ok = True
    for trial, want in (("plain", "none"), ("plain-held", "delay")):
        for wl in FLOODS:
            flood, alone = (cells.get(("one host", w), {}).get(trial, []) for w in (wl, T.control(wl)))
            v, x, lo, hi, why, note = T.against_control(cells, "one host", trial, wl)
            ok = ok and v == want
            figures = f"{x:.2f} ({lo:.2f} to {hi:.2f})" if x is not None else why
            p99 = " / ".join(f"{T.med(T.good(r) or r, 'sent99') / 1e3:.1f}" if r else "-" for r in (flood, alone))
            left = " / ".join(f"{len(T.good(r))} of {len(r)}" for r in (flood, alone))
            print(f"VERDICT {trial} | {wl} against {T.control(wl)} | {v}, wanted {want} | {figures} | p99 us flood / control: {p99} | valid runs: {left} | {note or 'queue seen'}")
    print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
    sys.exit(not ok)


{"fit": lambda: fit(sys.argv[2]), "sys": lambda: made_up_sys(sys.argv[2]), "counts": lambda: counts(sys.argv[2], sys.argv[3]),
 "verdicts": lambda: verdicts(sys.argv[2])}[sys.argv[1]]()

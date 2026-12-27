#!/usr/bin/env python3
"""Order burst (docs/order-burst.md): whether the run counts, then every trial per host and workload, and each flood against its own control.

Usage: order_burst_table.py INDEX_CSV... --trials configs/order-burst/trials
       order_burst_table.py INDEX_CSV --first-stage   (on a host, after plain and plain-held: one line, "go on: ..." or "stop: ...")

EXPLORATORY: nothing here is registered, and this page decides nothing: it is the measurement before a change. Medians over the valid runs of the
runs' own figures; hosts are never pooled. The headline is the delay from the time the marked message was due. The ratio and the saving use the
delay from its hand-over to the kernel, so that a late exchange is not charged to a runtime. p99.9 is not decided.
The control of a flood is order-alone with the same feeds and the same number of messages per burst: the marked feed gets the same bursts, and the
other feeds are silent. Ratio: median p99 in the flood over median p99 in the control, with a 95% bootstrap interval. "delay": the whole interval is
above 1.5. "none": the whole interval is at or below 1.5. Otherwise "open". The ratio against the control with 8 feeds is beside it, without a verdict.
A verdict that differs between the hosts is no verdict of the run ("hosts differ").
Saving: p99 from the hand-over of rt2-base minus that of rt2-biased. It can be below 0.
A run is left out when the p99 of the exchange's own lateness is over 50 us, or when the largest delay of a feed's burst reaches 16 ms less the time
that a burst is held, 25 us a feed. A trial is without a figure in a workload when more than 2 of its 20 runs are late (SENT LATE), left out for the
other reason (BURSTS RAN TOGETHER) or missing (n of 20 RUNS), each counted once and together, or when it read under 99% of the feed messages in time
in any run (FEEDS BEHIND). It has none either when its valid runs lie in TWO GROUPS: sorted by their p50 from the hand-over, the widest step with at
least 2 runs on each side is 2 times or more. A single run that far from the others is named (ONE RUN APART) and changes nothing.
A smol row has no figure when one of smol's own threads could use a measured core in any run (HELPERS ON A MEASURED CPU). The columns on threads give
the largest of the runs. They say "runtime's thread not seen" when a record does not mark the one thread that ran the runtime.
The runs with the idle states on (part A) are in a section of their own, with the three predictions.
A flood has a queue when in every valid run, at half of the orders or more, at least a quarter of the other feeds had unread messages as the
marked one came. Without that the row says NO QUEUE. smol-biased and glommio-latency can read the other feeds before the marked one, so few are
left waiting: their rows say FEEDS READ FIRST when their median p50 from the hand-over is over twice the one of their control.
A run hung when orders or feed messages were still missing 10 s after its end, or when it had to be stopped. Hung runs are among the failed ones.
No failed run is repeated. Each is counted in its row and named at the end. A ratio names the runs that it does not have, of the flood and of its control.
First line: NO RESULT (the idle states of a host are not shown to be off in parts B and C, its runs left their planned order, or a host or a needed
trial is incomplete), NONE (a needed trial had no queue, plain is slow, or plain-held is not), or valid for the four needed trials, with the rows that
carry a note or have no figure. The needed trials are plain, plain-held, rt2-base and rt2-biased, in the floods and their controls. plain and
plain-held run first. A host on which plain is not "none" in every flood, or had no queue in one, stops there, and the first line is NONE, or NO RESULT when
plain has no figure."""
import csv, functools, glob, json, os, random, re, statistics, sys

from round2_verdict import SEED, _eff, boot_ci

HOSTS, RUNS, MAX_LOST, LATE_NS, LIMIT = 2, 20, 2, 50_000, 1.5
CONTROLS = ("order-alone-10", "order-alone-64x10", "order-alone-32x200")
FLOODS = ("order-burst-8x10", "order-burst-64x10", "order-burst-32x200")
WORKLOADS = ("order-calm", "order-alone-10", "order-alone-200", *CONTROLS[1:], *FLOODS)
SLEEP = ("tokio-one", "smol-one", "glommio-one", "monoio-one", "compio-one", "rt2-park")   # the trials of part A that sleep; plain does not
# The runs with the idle states off (parts B and C) and those with them on (part A), and where the sweep of each names its failed runs.
OFF, ON = "aws", "aws-idle-on"
STATUS = {OFF: "status*.txt", ON: "order-status-idle-on.txt"}
# Each part's label and the name of its order file, as they run on a host.
PARTS = ((ON, "idle-on"), (OFF, "first"), (OFF, "rest"))
MEASURED, PIN = ("2", "3", "4"), 3   # the exchange's two CPUs, and between them the runtime's
MEASURED_CORES = (2, 3, 4, 10, 12)   # these and the siblings of the exchange's. The runtime's, 11, is free for smol's own threads.
PERIOD_NS, HOLD_NS = 16_000_000, 25_000   # between two bursts, and how long a burst is held for each feed
GROUP_STEP, GROUP_RUNS = 2, 2
# With one of these a row has no figure to print, and not only a mark beside it.
BLANK = ("BURSTS RAN TOGETHER", "TWO GROUPS", "HELPERS ON A MEASURED CPU")
NEEDED = ("plain", "plain-held", "rt2-base", "rt2-biased")
FIELDS = {"sent99": "order_from_sent_p99_ns", "sent50": "order_from_sent_p50_ns", "late": "order_send_lag_p99_ns", "kept": "order_feed_kept_up_pct",
          "rate": "order_feed_read_per_s", "feed99": "order_feed_delay_p99_ns", "cpu": "cpu_ms", "feeds": "order_feeds", "waiting": "order_waiting_feeds_p50"}
NEW_FIELDS = ("order_idle", "order_threads", "order_feed_delay_max_ns")   # a record without them is of the first run, which had other rules
READ_THE_OTHERS_FIRST =("smol-biased", "glommio-latency")   # the same two as in tests/order_burst.rs
HUNG = re.compile(r"orders did not arrive|did not read its feeds to the end|^stopped after |^killed: over ")
COLUMNS = ("trial", "runs", "failed", "of these hung", "sent late", "p50, us", "p99, us", "p99 from the hand-over, us", "sent late p99, us", "feed messages/s", "read in time, lowest %",
           "bursts ran together", "feed delay p99, us", "cores", "other threads that may use CPU 3", "runtime's thread ready without a CPU, ms", "other feeds waiting, p50", "rt2-base minus rt2-biased, p99 from the hand-over, us", "")


def control(flood):
    """The control with the feeds and the burst of the flood. The one of 8x10 has the name that it had in the first run."""
    return "order-alone-10" if flood == "order-burst-8x10" else flood.replace("burst", "alone")


def failures(folder, label):
    """{(trial, workload, run): (whether it hung, why it failed)}, from the FAILED lines of knob_sweep.sh and what the program itself said."""
    lost = {}
    for path in glob.glob(os.path.join(glob.escape(folder), STATUS[label])):
        with open(path) as f:
            for m in filter(None, (re.fullmatch(r"FAILED ([^/\s]+)/([^/\s]+)/rep(\d+)(?: \((.*)\))?", l.rstrip("\n")) for l in f)):
                said = []
                for err in glob.glob(os.path.join(glob.escape(folder), label, m[1], m[2], f"rep{m[3]}.err")):
                    with open(err, errors="replace") as g:
                        said += [re.sub(r"^order-burst: (\S+ order-\S+: )?", "", l.strip()) for l in g if l.strip()]
                why = m[4] or (said[-1] if said else "no reason given")
                lost[m[1], m[2], m[3]] = bool(HUNG.search(why)), why.replace("|", "/")
    return lost


def read(paths):
    """({label: ({(host, workload): {trial: [run]}}, {(host, workload, trial, run): (hung, why)} of the failed runs, and the runs that are there)},
    {host: its folder, its seeds, and its runs in the order of the index}). Runs of two labels never meet in one figure.
    A run's file is the one beside its own index, never one found from the current folder: every host has the same names.
    All runs are of one commit. Two hosts have two seeds, as the launcher gives them; the same seed twice is one host under two names."""
    parts, hosts, commits, seeds, binaries = {label: ({}, {}, set()) for label in STATUS}, {}, set(), {}, {}
    for path in paths:
        path = os.path.abspath(path)
        host = re.search(r"/(host-\d+)/", path)
        if not host and len(paths) > 1:
            sys.exit(f"error: {path}: of several hosts, each has its files in a folder host-<n>")
        host = host[1] if host else "one host"
        with open(path, newline="") as f:
            for r in csv.DictReader(f):
                k = (host, r["workload"], r["trial"], r["rep"])
                if r["label"] not in parts:
                    sys.exit(f"error: {path}: run {k}: the label {r['label']} is none of {', '.join(parts)}")
                cells, _, seen = parts[r["label"]]
                commits.add(r["commit"])
                if len(commits) > 1:
                    sys.exit(f"error: {path}: run {k}: more than one commit: {', '.join(sorted(commits))}")
                if seeds.setdefault(r["seed"], host) != host:
                    sys.exit(f"error: {path}: {seeds[r['seed']]} and {host} have the same seed, {r['seed']}")
                if binaries.setdefault(host, r["bin_sha256"]) != r["bin_sha256"]:
                    sys.exit(f"error: {path}: run {k}: more than one binary on {host}")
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
                if gone := [x for x in NEW_FIELDS if x not in d]:
                    sys.exit(f"error: {raw} has no {', '.join(gone)}: a record of an earlier program is not scored here")
                if sum(t["main"] for t in d["order_threads"]) != 1:
                    sys.exit(f"error: {raw} does not name one main thread")
                hold = 0 if r["workload"] == "order-calm" else HOLD_NS * d["order_feeds"]
                h = hosts.setdefault(host, {"folder": os.path.dirname(path), "seeds": set(), "rows": []})
                h["seeds"].add(r["seed"])
                h["rows"].append((r["label"], r["trial"], r["workload"], r["rep"]))
                run = {n: float(d[x]) for n, x in FIELDS.items()} | {"rep": r["rep"], "runtime": d["runtime"], "idle": d["order_idle"], "threads": d["order_threads"],
                       "together": d["order_feed_delay_max_ns"] >= PERIOD_NS - hold} | {"p50": float(r["p50_ns"]), "p99": float(r["p99_ns"]), "s": float(r["measure_s"])}
                cells.setdefault((host, r["workload"]), {}).setdefault(r["trial"], []).append(run)
        for label, (_, lost, seen) in parts.items():
            for (trial, wl, rep), why in failures(os.path.dirname(path), label).items():
                if (host, wl, trial, rep) in seen:
                    sys.exit(f"error: {path}: run {rep} of {trial}, {wl} failed and is there too: no run may be repeated")
                lost[host, wl, trial, rep] = why
    return parts, hosts


def not_off(run):
    """What a record shows of a measured CPU that could sleep, or an empty string. A CPU without a state above polling is not shown to be awake."""
    for cpu in MEASURED:
        above = (run["idle"].get(cpu) or [])[1:]
        if not above:
            return f"CPU {cpu} lists no state above polling"
        for s in above:
            if s["off_start"] is not True or s["off_end"] is not True:
                return f"{s['name']} of CPU {cpu} was not off at the start and at the end"
            if s["entered"] != 0:
                return f"CPU {cpu} entered {s['name']}, times: {s['entered']}"
    return ""


def idle_fault(host, cells, of):
    """Why the idle states of this host are not shown to be off in parts B and C, or an empty string."""
    try:
        with open(os.path.join(of["folder"], "order-tune.txt")) as f:
            tune = f.read()
    except OSError:
        return "order-tune.txt is missing"
    ended, off = re.findall(r"^tune_exit=(.*)$", tune, re.M), re.findall(r"^idle_states_off=(\d+) of (\d+)\b", tune, re.M)
    if ended != ["0"] or len(off) != 1 or off[0][0] != off[0][1] or int(off[0][0]) == 0:
        return f"order-tune.txt has tune_exit={','.join(ended)} and {', '.join(' of '.join(x) for x in off) or 'none'} off"
    return next((f"{t}, {wl}, run {r['rep']}: {why}" for (h, wl), trials in cells.items() if h == host for t, runs in trials.items() for r in runs if (why := not_off(r))), "")


def order_fault(of):
    """Where the runs of a host leave the order that was written before them, or an empty string. A planned run without a row is a missing run and
    no fault of the order. The file of the last part may be missing when no run of it is there: the host stopped after its first stage. A host that was
    cut off in the last part has it without the part in its name, because order_run.sh renames it only when the part ends."""
    if len(of["seeds"]) != 1:
        return f"more than one seed: {', '.join(sorted(of['seeds']))}"
    planned = []
    for label, part in PARTS:
        begun = f"order-{label}-seed{min(of['seeds'])}"
        name = f"{begun}-{part}.txt"
        if part == "rest" and not os.path.exists(os.path.join(of["folder"], name)):
            name = f"{begun}.txt"
        try:
            with open(os.path.join(of["folder"], name)) as f:
                for line in f:
                    trial, *_, wl, rep = line.rstrip("\n").split("|")
                    planned.append((label, trial, wl, rep))
        except OSError:
            if part != "rest":
                return f"{name} is missing"
        except ValueError:
            return f"{name} has a line that names no run"
    at = {k: i for i, k in enumerate(planned)}
    if len(at) != len(planned):
        return "a run is planned twice"
    last = -1
    for k in of["rows"]:
        if k not in at:
            return f"run {k[3]} of {k[1]}, {k[2]} ({k[0]}) is in no order file"
        if at[k] < last:
            return f"run {k[3]} of {k[1]}, {k[2]} ({k[0]}) came after a run that was planned behind it"
        last = at[k]
    return ""


def refused(parts, hosts):
    """Why a host does not count at all, or an empty string."""
    for says, fault in (("idle states", lambda h: idle_fault(h, parts[OFF][0], hosts[h])), ("order of runs", lambda h: order_fault(hosts[h]))):
        for h in sorted(hosts):
            if why := fault(h):
                return f"NO RESULT: {h}: {says}: {why}"
    return ""


def med(runs, name):
    return statistics.median(r[name] for r in runs)


def good(runs):
    """The valid runs: the exchange itself was not late, and every burst was read before the next one came."""
    return [r for r in runs if r["late"] <= LATE_NS and not r["together"]]


def step(v, i):
    """How many times the i-th of the sorted runs has the p50 of the one before it."""
    return v[i]["sent50"] / max(v[i - 1]["sent50"], 1)


def two_groups(runs):
    """The valid runs as (faster, slower) when they lie in two groups by their p50 from the hand-over, or None. The widest step is looked for only
    where enough runs lie on each side, so that one far run cannot hide a real split of the others."""
    v = sorted(good(runs), key=lambda r: r["sent50"])
    at = max(range(GROUP_RUNS, len(v) - GROUP_RUNS + 1), key=lambda i: step(v, i), default=None)
    return (v[:at], v[at:]) if at and step(v, at) >= GROUP_STEP else None


def apart(runs):
    """The one run that lies as far from all others as two groups do, at either end, in words. It changes nothing."""
    v = sorted(good(runs), key=lambda r: r["sent50"])
    if len(v) < 3 or two_groups(runs):
        return ""
    far = [v[0]] * (step(v, 1) >= GROUP_STEP) + [v[-1]] * (step(v, len(v) - 1) >= GROUP_STEP)
    return ", ".join(f"ONE RUN APART: run {r['rep']} with p50 {r['sent50'] / 1e3:.1f} us" for r in far)


def may_use(thread, cpus):
    """Whether a thread may run on one of these CPUs. One whose list could not be read may."""
    ends = [r.partition("-") for r in (thread["cpus"] or "").split(",") if r]
    return not ends or any(int(a) <= c <= int(b or a) for a, _, b in ends for c in cpus)


def helpers_in_the_way(runs):
    """Whether one of smol's own threads could use a measured core in any run."""
    return any(re.match(r"smol-|async-io$", t["name"] or "") and may_use(t, MEASURED_CORES) for r in runs for t in r["threads"])


def why_not(runs):
    """Why these runs give no result, or an empty string."""
    late, together = sum(r["late"] > LATE_NS for r in runs), sum(r["together"] for r in runs)
    missing, why = RUNS - len(runs), []
    if len(runs) - len(good(runs)) + missing > MAX_LOST:   # a run that is late and ran together is one run
        why += ["SENT LATE"] * (late > 0) + ["BURSTS RAN TOGETHER"] * (together > 0) + [f"{len(runs)} of {RUNS} RUNS"] * (missing > 0)
    if any(r["kept"] < 99 for r in runs):
        why.append("FEEDS BEHIND")
    if two_groups(runs):
        why.append("TWO GROUPS")
    if helpers_in_the_way(runs):
        why.append("HELPERS ON A MEASURED CPU")
    return ", ".join(why)


def group_words(runs):
    """The runs and the medians of each group."""
    return "; ".join(f"{len(g)} runs with p50 {med(g, 'sent50') / 1e3:.1f} and p99 {med(g, 'sent99') / 1e3:.1f} us from the hand-over" for g in two_groups(runs) or ())


def beside_the_runtime(runs):
    """(how many threads beside the runtime's could use its CPU, with their CPU time; how long the runtime's thread was ready without a CPU):
    the largest of the runs. glommio's main thread only waits for the one that runs glommio, so its times are never given as the runtime's."""
    own = [[t for t in r["threads"] if t.get("runtime")] for r in runs]
    if any(len(o) != 1 or r["runtime"] == "glommio" and o[0]["main"] for r, o in zip(runs, own)):
        return ("runtime's thread not seen",) * 2
    others = [[t for t in r["threads"] if not t.get("runtime") and may_use(t, {PIN})] for r in runs]
    ran, waited = [t["run_ns"] for r in others for t in r], [t["wait_ns"] for o in own for t in o]
    time = "time not read" if None in ran else f"{max(sum(t['run_ns'] for t in r) for r in others) / 1e6:.1f} ms"
    return f"{max(map(len, others))}" + (f" ({time})" if ran else ""), "not read" if None in waited else f"{max(waited) / 1e6:.2f}"


def queued(runs):
    """Whether a quarter of the other feeds waited, in every valid run."""
    return all(r["waiting"] * 4 >= r["feeds"] - 1 for r in good(runs))


@functools.cache
def interval(flood, alone, trial, wl):
    """The host is not in the seed: a host does not know its name in the archive, and must judge its first stage as this page does."""
    return boot_ci(flood, alone, random.Random(f"{SEED}|{trial}|{wl}"))


def against_control(cells, host, trial, wl):
    """(verdict, ratio, low, high, why there is none, note on the queue)"""
    flood, alone = (cells.get((host, w), {}).get(trial, []) for w in (wl, control(wl)))
    if why := why_not(flood) or why_not(alone):
        return "no result", None, None, None, why, ""
    flood, alone = good(flood), good(alone)
    a, b = ([r["sent99"] for r in x] for x in (flood, alone))
    lo, hi = interval(tuple(a), tuple(b), trial, wl)
    note = "" if queued(flood) else "FEEDS READ FIRST" if trial in READ_THE_OTHERS_FIRST and med(flood, "sent50") > 2 * med(alone, "sent50") else "NO QUEUE"
    return "delay" if lo > LIMIT else "none" if hi <= LIMIT else "open", _eff(a, b), lo, hi, "", note


def against_8_feeds(cells, host, trial, wl):
    """The ratio against the control that has the burst of the flood and 8 feeds, held for less time than the flood. It has no verdict."""
    small = "order-alone-" + wl.rsplit("x", 1)[1]
    if small == control(wl):
        return "the same"
    flood, alone = (cells.get((host, w), {}).get(trial, []) for w in (wl, small))
    if why := why_not(flood) or why_not(alone):
        return f"no result: {why}"
    return f"{_eff(*([r['sent99'] for r in good(x)] for x in (flood, alone))):.2f}"


def hosts_differ(seen, hosts, trial, wl):
    """The verdicts of the hosts, in words, when they are not the same. A host without a figure has no verdict that could differ."""
    got = {h: seen[h, trial, wl][0] for h in hosts}
    if "no result" in got.values() or len(set(got.values())) < 2:
        return ""
    return "hosts differ: " + ", ".join(f"{v} on {h}" for h, v in got.items())


def marked(cells, seen, hosts, names):
    """The rows that carry a note or have no figure, as "trial workload host"."""
    rows = []
    for t in names:
        for wl in WORKLOADS:
            for h in hosts:
                runs, noted = cells.get((h, wl), {}).get(t, []), False
                if wl in FLOODS:
                    v, *_, note = seen[h, t, wl]
                    noted = v == "no result" or note or hosts_differ(seen, hosts, t, wl)
                if noted or why_not(runs) or apart(runs):
                    rows.append(f"{t} {wl} {h}")
    return ", ".join(rows) or "none"


def not_on(run):
    """What a record of part A shows of a measured CPU that could not sleep, or an empty string."""
    for cpu in MEASURED:
        above = (run["idle"].get(cpu) or [])[1:]
        if not above or any(s["off_start"] is not False or s["off_end"] is not False for s in above):
            return f"CPU {cpu} is not shown with its idle states on"
    return ""


def unfit(runs):
    """Why these runs cannot say whether they lie in two groups, or an empty string."""
    return ", ".join(w for w in why_not(runs).split(", ") if w not in ("", "TWO GROUPS"))


def deeper(runs):
    """(whether the slower group was in a state deeper than the first one at least ten times as often as the faster one, on the runtime's CPU and by
    the median, the states in words), or (None, why that is not known)."""
    states = [r["idle"][str(PIN)] for r in runs]
    names = [s["name"] for s in states[0]][2:]
    if not names or any([s["name"] for s in x][2:] != names or any(s["entered"] is None for s in x) for x in states):
        return None, "no deeper state was read in every run"
    fast, slow = ([statistics.median(r["idle"][str(PIN)][i]["entered"] for r in g) for i in range(2, 2 + len(names))] for g in two_groups(runs))
    return any(b >= 10 * a and b > 0 for a, b in zip(fast, slow)), ", ".join(f"{n} {b:g} against {a:g}" for n, a, b in zip(names, fast, slow))


def predictions(parts, of, names, refusal):
    """The three predictions of the page as (name, what it says, held or not held or NOT SHOWN, why)."""
    hosts, on, off = sorted(of), parts[ON][0], parts[OFF][0]
    calm = {(h, t): on.get((h, "order-calm"), {}).get(t, []) for h in hosts for t in (*SLEEP, "plain")}
    # What part A cannot show: whether its states were on, or that it ran before the tuning.
    unknown = [f"{len(hosts)} of {HOSTS} hosts"] * (len(hosts) != HOSTS) + [f"{h}: order of runs: {why}" for h in hosts if (why := order_fault(of[h]))]
    unknown += [f"{h}: {t}, {wl}, run {r['rep']}: {why}" for (h, wl), trials in on.items() for t, runs in trials.items() for r in runs if (why := not_on(r))]
    few = [f"{t} on {h}: {why}" for (h, t), runs in calm.items() if (why := unfit(runs))]
    split = {h: [t for t in (*SLEEP, "plain") if two_groups(calm[h, t])] for h in hosts}
    count = "; ".join(f"{h}: {sum(t in SLEEP for t in split[h])} of {len(SLEEP)}, plain {'too' if 'plain' in split[h] else 'not'}" for h in hosts)
    p1 = ("NOT SHOWN", (unknown + few)[0]) if unknown + few else ("held" if all(sum(t in SLEEP for t in x) >= 5 and "plain" not in x for x in split.values()) else "not held", count)

    quiet = {(h, t): off.get((h, "order-calm"), {}).get(t, []) for h in hosts for t in dict.fromkeys((*names, *off.get((h, "order-calm"), {})))}
    back = [f"{t} on {h}" for (h, t), runs in quiet.items() if two_groups(runs)]
    gap = [refusal] if refusal else [] if back else [f"{len(hosts)} of {HOSTS} hosts"] * (len(hosts) != HOSTS) + [f"{t} on {h}: {why}" for (h, t), runs in quiet.items() if (why := unfit(runs))]
    p2 = ("NOT SHOWN", gap[0]) if gap else ("not held", f"two groups: {', '.join(back)}") if back else ("held", f"{len(quiet)} rows, none in two groups")

    cells = {k: runs for k, runs in calm.items() if two_groups(runs) and not unfit(runs)}
    none = [f"no trial in two groups on {h}" for h in hosts if not any(k[0] == h for k in cells)]
    found = {k: (None, "") for k in cells} if unknown else {k: deeper(runs) for k, runs in cells.items()}
    unread = [f"{t} on {h}: {why}" for (h, t), (ok, why) in found.items() if ok is None]
    p3 = ("NOT SHOWN", (unknown + none + unread)[0]) if unknown + none + unread else (
        "held" if all(ok for ok, _ in found.values()) else "not held", "; ".join(f"{t} on {h}: {'' if ok else 'NOT, '}{why}" for (h, t), (ok, why) in found.items()))
    return (("P1", "idle states on: at least five of the six trials that sleep are in two groups in order-calm on each host, and plain is not", *p1),
            ("P2", "idle states off: no trial is in two groups in order-calm on either host", *p2),
            ("P3", "idle states on: the slower group entered a state deeper than the first one at least ten times as often, by the median, on the runtime's CPU", *p3))


def saving(cell):
    """How much later the order of rt2-base leaves than that of rt2-biased, at p99 from the hand-over, in us."""
    base, biased = (cell.get(t, []) for t in ("rt2-base", "rt2-biased"))
    if why_not(base) or why_not(biased):
        return "no result"
    return f"{(med(good(base), 'sent99') - med(good(biased), 'sent99')) / 1e3:.1f}"


def lost_runs(there, lost, host, wl, trial):
    """How many of the runs hung, failed otherwise, or left nothing at all, as words; those that are 0 are not named."""
    runs = [(host, wl, trial, str(r)) for r in range(1, RUNS + 1)]
    hung = [lost[k][0] for k in runs if k in lost]
    counts = {"hung": sum(hung), "failed": len(hung) - sum(hung), "missing": sum(k not in there and k not in lost for k in runs)}
    return [f"{n} {what}" for what, n in counts.items() if n]


def not_as_wanted(seen, host, wl, trial, want):
    got, ratio, lo, hi, _, _ = seen[host, trial, wl]
    if got == want:
        return ""
    return f"NONE: {trial} should be '{want}' and is '{got}' on {host}, {wl} ({ratio:.2f}, {lo:.2f} to {hi:.2f}): this run cannot tell a delay from no delay"


def slow_plain(seen, hosts):
    """Why plain is above its limit, or may be, on one of these hosts. Then no other trial can make the run valid."""
    return next((not_as_wanted(seen, h, wl, "plain", "none") for h in hosts for wl in FLOODS if seen[h, "plain", wl][0] in ("delay", "open")), "")


def idle_plain(cells, hosts):
    """Which flood of plain had no queue on one of these hosts. That too no other trial can make valid. A host on which plain lacks a figure, in a flood or a control, is named for that."""
    return next((f"NONE: plain had no queue on {h}, {wl}" for h in hosts if not any(why_not(cells.get((h, x), {}).get("plain", [])) for x in CONTROLS + FLOODS)
                 for wl in FLOODS if not queued(cells[h, wl]["plain"])), "")


def first_stage(paths):
    """Whether the other trials are worth their cost. Only plain decides: they run when it is shown to be within its limit in every flood, with a queue."""
    parts, hosts = read(paths)
    # What refuses the host at the end is known now, before the other trials are paid for.
    if why := refused(parts, hosts):
        return f"stop: {why}"
    cells, host = parts[OFF][0], next(iter(hosts), "one host")
    seen = {(host, "plain", wl): against_control(cells, host, "plain", wl) for wl in FLOODS}
    if why := slow_plain(seen, [host]):
        return f"stop: {why}"
    for wl in CONTROLS + FLOODS:
        if why := why_not(cells.get((host, wl), {}).get("plain", [])):
            return f"stop: NO RESULT: plain on {host}, {wl}: {why}"
    if why := idle_plain(cells, [host]):
        return f"stop: {why}"
    return f"go on: plain is at or below {LIMIT} times its control: " + ", ".join(f"{wl} {x[1]:.2f} ({x[2]:.2f} to {x[3]:.2f})" for (_, _, wl), x in seen.items())


def verdict(cells, seen, hosts, names, refusal):
    """The first line of the page."""
    if refusal:
        return refusal
    # Before anything that is missing: a run that stopped after its first stage has no other trial.
    if why := slow_plain(seen, hosts) or idle_plain(cells, hosts):
        return why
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
                if why := not_as_wanted(seen, host, wl, trial, want):
                    return why
    return f"RESULT: valid for {', '.join(NEEDED[:-1])} and {NEEDED[-1]} on {HOSTS} hosts. Rows with a note or without a figure: {marked(cells, seen, hosts, names)}"


def main(a):
    if a[1:] == ["--first-stage"]:
        return print(first_stage(a[:1]))
    if "--trials" not in a or a[-1] == "--trials" or len(a) < 3:
        sys.exit(__doc__)
    i = a.index("--trials")
    with open(a[i + 1]) as f:
        names = [l.split("|")[0] for l in f if l.strip() and not l.startswith("#")]
    parts, of = read(a[:i] + a[i + 2:])
    cells, lost, there = parts[OFF]
    hosts = sorted(of)
    # The needed trials are judged even if the trials file does not name them.
    seen = {(h, t, wl): against_control(cells, h, t, wl) for h in hosts for t in dict.fromkeys((*names, *NEEDED)) for wl in FLOODS}
    refusal = refused(parts, of)
    first = verdict(cells, seen, hosts, names, refusal)
    on, on_lost, _ = parts[ON]
    # A cell without any run or failure has NOT RUN in its row, and is not listed run by run.
    begun = {k[:3] for k in there | set(lost)}
    gone = [(*c, str(r)) for c in sorted(begun) for r in range(1, RUNS + 1) if (*c, str(r)) not in there and (*c, str(r)) not in lost]
    print(f"{first}\n\nFailed runs: {len(lost)}, of these hung: {sum(h for h, _ in lost.values())}. " + (f"Missing without a word: {len(gone)}. " if gone else "")
          + (f"With the idle states on, failed: {len(on_lost)}. " if on_lost else "")
          + "Each one is named at the end of this page.\n\n# Order burst\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    for host, wl in sorted({k[:2] for k in begun}):
        print(f"## {host}, {wl}\n\n| {' | '.join(COLUMNS)} |\n" + "|---" * len(COLUMNS) + "|")
        for t in names:
            hung = [h for k, (h, _) in lost.items() if k[:3] == (host, wl, t)]
            failed = f"{len(hung)} | {sum(hung)}"
            if runs := cells.get((host, wl), {}).get(t):
                # Invalid runs are counted, and are in no other figure unless every run is invalid.
                valid, why = good(runs) or runs, why_not(runs)
                show = lambda text: "-" if any(b in why for b in BLANK) else text
                us = [show(f"{med(valid, n) / 1e3:.1f}") for n in ("p50", "p99", "sent99", "late")]
                cores = statistics.median(r["cpu"] / 1e3 / r["s"] for r in valid)
                print(f"| {t} | {len(runs)} | {failed} | " + " | ".join((
                    str(sum(r["late"] > LATE_NS for r in runs)), *us, show(f"{med(valid, 'rate'):.0f}"), f"{min(r['kept'] for r in runs):.1f}",
                    str(sum(r["together"] for r in runs)), show(f"{med(valid, 'feed99') / 1e3:.1f}"), show(f"{cores:.2f}"), *beside_the_runtime(runs),
                    show(f"{med(valid, 'waiting'):g} of {med(valid, 'feeds') - 1:g}"), saving(cells[host, wl]) if t == "rt2-base" else "-",
                    ", ".join(filter(None, (why, group_words(runs), apart(runs)))))) + " |")
            else:
                print(f"| {t} | 0 | {failed} |" + " - |" * (len(COLUMNS) - 5) + (" EVERY RUN FAILED |" if hung else " NOT RUN |"))
        print()
    for host in hosts:
        print(f"## {host}: each flood against its control, p99 from the hand-over\n\n| trial | workload | ratio | 95% interval | ratio against 8 feeds, no verdict | |\n|---|---|---|---|---|---|")
        for t in names:
            for wl in FLOODS:
                v, x, lo, hi, why, note = seen[host, t, wl]
                left_out = lost_runs(there, lost, host, wl, t) + [f"{x} in the control" for x in lost_runs(there, lost, host, control(wl), t)]
                last = ", ".join(filter(None, ("" if why else v, note, *left_out))) or "-"
                print(f"| {t} | {wl} | " + (f"no result: {why} | -" if why else f"{x:.2f} | {lo:.2f} to {hi:.2f}") + f" | {against_8_feeds(cells, host, t, wl)} | {last} |")
        print()
    if len(hosts) == HOSTS:
        print(f"## Both hosts: the verdict of each flood\n\n| trial | workload | {' | '.join(hosts)} | |\n|---|---|---|---|---|")
        for t in names:
            for wl in FLOODS:
                got = [seen[h, t, wl][0] for h in hosts]
                both = hosts_differ(seen, hosts, t, wl) or ("no verdict" if "no result" in got else got[0])
                print(f"| {t} | {wl} | {' | '.join(', '.join(filter(None, (seen[h, t, wl][0], seen[h, t, wl][5]))) for h in hosts)} | {both} |")
        print()
    print("## Idle states on: part A, in no other table\n\n| host | trial | workload | runs | failed | p50 from the hand-over, us | p99 from the hand-over, us | |\n|---|---|---|---|---|---|---|---|")
    for h, wl, t in sorted({k[:3] for k in on_lost} | {(h, wl, t) for (h, wl), trials in on.items() for t in trials}):
        runs = on.get((h, wl), {}).get(t, [])
        why, valid = why_not(runs), good(runs)
        us = ["-" if not valid or any(b in why for b in BLANK) else f"{med(valid, n) / 1e3:.1f}" for n in ("sent50", "sent99")]
        print(f"| {h} | {t} | {wl} | {len(runs)} | {sum(k[:3] == (h, wl, t) for k in on_lost)} | {us[0]} | {us[1]} | {', '.join(filter(None, (why, group_words(runs), apart(runs))))} |")
    print("\nThe three predictions of docs/order-burst.md:\n")
    for name, says, held, why in predictions(parts, of, names, refusal):
        print(f"- {name} ({says}): **{held}**. {why}")
    for (h, wl, t, r), (hung, why) in sorted(on_lost.items()):
        print(f"- {'hung' if hung else 'failed'}: {t}, {wl}, run {r} on {h}: {why}")
    print("\n## Failed runs\n\n| host | trial | workload | run | | why |\n|---|---|---|---|---|---|")
    for (host, wl, t, r), (h, why) in sorted(lost.items()):
        print(f"| {host} | {t} | {wl} | {r} | {'hung' if h else 'failed'} | {why} |")
    for host, wl, t, r in gone:
        print(f"| {host} | {t} | {wl} | {r} | missing | no record and no line in status.txt |")
    sys.exit(first.startswith("NO RESULT"))


if __name__ == "__main__":
    main(sys.argv[1:])

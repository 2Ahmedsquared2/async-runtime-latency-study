#!/usr/bin/env python3
"""Many timers: the cost of a re-arm per runtime with 100, 1,000 and 10,000 timeouts live, and whether rt2 needs a timer wheel.

Usage: many_timers_table.py --runs N --hosts M HOST_FOLDER...
N and M are what was planned, not what came back: N runs of each runtime, size and order on each of M hosts. Each folder holds the records of one host, at any
depth, and nothing else that ends in .json. The env.txt of the host is in that folder or beside it. Hosts whose env.txt names another launch or commit, or the
same host, are refused; what it does not name is said in the report.

Cost of a re-arm: mean time per message with a timeout that is cancelled and set again, less the same without one (`rearm_ns`). A figure of a trial is the
median over its runs. Hosts and orders are never pooled. A run counts only when `failed` is null.
The rule, fixed before any result: no wheel when rt2's heap is within 1.1x of the best of the six runtimes, at 10,000 timers.
Ratio: rt2's median cost over the lowest median of the other five, with a 95% bootstrap interval in which the lowest is picked anew each time. NO WHEEL: the whole
interval is at or below 1.1. NOT WITHIN 1.1: the whole interval is above. Otherwise OPEN.
A runtime whose runs failed does not count. If it would change the answer, the decision is OPEN and says so.
NO RESULT, at 10,000 timers: a runtime has another number of runs than planned, failed ones included, or under 5; a run of rt2 failed; a run has under 10,000 paced
messages of a kind (313 bursts of 32 that are late together, so about 3 above the p99) or under 100,000 in the flood (10 for each timer); or a cost is not above zero.
For all sizes: the runs of a host differ in their arguments or were made without pin_core or ARL_TIMERS_CPU. For all hosts: another number than planned, or other times.
Delay: from the time a paced message was due to the end of the poll that took it. A run is left out of it when the sender's own p99 lateness is over 10 us and over a
tenth of the delay's p99. SENT LATE: that is more than a tenth of the runs, and the delay has no result. The cost does not depend on the sender.
Longest time inside a poll: from the moment a paced message was taken to the end of that poll, the largest of all runs that count. It decides nothing.
Exit code: 0 with a decision, 1 without a result, 2 for input that is refused."""
import argparse, collections, json, math, os, random, statistics, sys

import one_launch
from round2_verdict import MIN_RUNS, NBOOT, SEED

SIX, SIZES, ORDERS, LIMIT = ("tokio", "smol", "glommio", "monoio", "compio", "rt2"), (100, 1000, 10_000), ("usual", "mixed"), 1.1
LEAST = {"count": 10_000, "delay_control_count": 10_000, "flood_messages": 100_000}
median = statistics.median


def whole(x):
    return type(x) is int and 0 <= x < 2 ** 64


def finite(x):
    return type(x) in (int, float) and math.isfinite(x)


KNOBS = {"pin_core": whole, "idle": lambda x: x in ("never_park", "park", "prewake")}
# What each field that is read here must be. A run with no messages in the flood has no cost. Text that is printed is one line.
FIELDS = {
    "runtime": lambda x: x in SIX, "timers": lambda x: whole(x) and x in SIZES, "order": lambda x: x in ORDERS,
    "knobs": lambda x: type(x) is dict and all(k in KNOBS and KNOBS[k](v) for k, v in x.items()), "sender_cpu": lambda x: x is None or whole(x),
    "failed": lambda x: x is None or type(x) is str and x != "" and x.isprintable(), "rearm_ns": lambda x: x is None or finite(x),
    "warmup_s": lambda x: finite(x) and x >= 0, "measure_s": lambda x: finite(x) and x > 0,
    **dict.fromkeys(("count", "delay_control_count", "flood_messages", "p50", "p99", "delay_control_p99_ns", "send_late_p99_ns", "inside_timed_max_ns", "inside_control_max_ns"), whole)}


def refuse(why):
    print(why, file=sys.stderr)
    sys.exit(2)


def read(folder, seen):
    """{(order, timers): {trial: [record]}} of one host. A trial is a runtime with its settings, except the CPU that it is pinned to.
    seen: {content: path} of the records of all hosts. The content is what the record says, however it is written."""
    cells = collections.defaultdict(lambda: collections.defaultdict(list))
    for path in sorted(os.path.join(d, f) for d, _, files in os.walk(folder) for f in files if f.endswith(".json")):
        try:
            with open(path, encoding="utf-8") as f:
                text = f.read()
            r = json.loads(text)
            wrong = [k for k, ok in FIELDS.items() if not ok(r[k])]
            content = json.dumps(json.loads(text, parse_int=float), sort_keys=True)
        except (OSError, ValueError, KeyError, TypeError, OverflowError, RecursionError) as e:
            refuse(f"error: {path} is not a record of many_timers: {type(e).__name__}: {e}")
        if wrong:
            refuse(f"error: {path} is not a record of many_timers: {', '.join(wrong)}")
        trial = " ".join([r["runtime"]] + [f"{k}={v}" for k, v in sorted(r["knobs"].items()) if k != "pin_core"])
        if content in seen:
            refuse(f"error: {seen[content]} and {path} are the same record")
        seen[content] = path
        cells[r["order"], r["timers"]][trial].append(r)
    return cells or refuse(f"error: no record in {folder}")


def commit_of(hosts, folders):
    """The commit of the runs when each host names it, and a line on what could not be checked. Stops when the hosts are not of one launch and commit.
    The records name neither: the host writes them into env.txt, which is in the folder of its records or beside it."""
    files, many = {}, []
    for host, folder in zip(hosts, folders):
        inside = [os.path.join(d, "env.txt") for d, _, names in os.walk(folder) if "env.txt" in names]
        if len(inside) > 1:
            many.append(f"{host} has {len(inside)} env.txt files")
        else:
            files[host] = inside[0] if inside else os.path.join(os.path.dirname(os.path.abspath(folder)), "env.txt")
    wrong, unchecked = one_launch.compare(files)
    if wrong:
        refuse("\n".join(f"error: {w}" for w in wrong))
    unchecked = many + unchecked
    if len(hosts) == 1 and not unchecked:   # nothing to compare it with, so only the commit counts
        unchecked = [f"the env.txt of {h} has no sha" for h, f in files.items() if not one_launch.facts(f)["sha"]]
    shas = [sha for f in {os.path.realpath(f) for f in files.values()} for sha in (one_launch.facts(f) or {"sha": []})["sha"]]
    lines = [f"Commit: {one_launch.shown(shas[0])}"] if len(shas) == len(hosts) else []   # an env.txt of its own for each host, and all the same or refused above
    if unchecked:
        lines.append(one_launch.note(unchecked) if len(hosts) > 1 else f"Not checked, of which commit the runs are: {'; '.join(unchecked)}.")
    return "\n".join(lines)


def arguments(r):
    return r["warmup_s"], r["measure_s"], r["sender_cpu"], r["knobs"].get("pin_core")


def good(runs):
    return [r for r in runs if r["failed"] is None]


def why_not(name, runs, planned):
    """Why these runs give no decision, or an empty list."""
    if not runs:
        return [f"{name} is missing"]
    ok, why = good(runs), []
    if len(runs) != planned:
        why.append(f"{name} has {len(runs)} runs of the {planned} planned")
    elif len(runs) < MIN_RUNS:
        why.append(f"{name} has {len(runs)} runs, under {MIN_RUNS}")
    if name == "rt2" and len(ok) < len(runs):
        why.append(f"rt2 has {len(runs) - len(ok)} failed runs of {len(runs)} ({' | '.join(sorted({r['failed'] for r in runs} - {None}))})")
    for r in ok if len(ok) >= MIN_RUNS else runs:
        for what, least in LEAST.items():
            if r[what] < least:
                return why + [f"{name} has a run with {what} {r[what]}, under {least}"]
        if r["rearm_ns"] is None or r["rearm_ns"] <= 0:
            return why + [f"{name} has a run with a cost of {'none' if r['rearm_ns'] is None else r['rearm_ns']}"]
    return why


def unlike(runs):
    """What is wrong with the arguments of the runs of one host, or an empty string."""
    if len({arguments(r) for r in runs}) != 1:
        return "the runs of this host have different arguments"
    return "the runs of this host were made without pin_core or ARL_TIMERS_CPU" if None in arguments(runs[0]) else ""


def compare(costs, rng):
    """rt2 against the lowest of the others: (answer, the best, ratio, low, high)"""
    def ratio(medians):
        return medians["rt2"] / min(m for t, m in medians.items() if t != "rt2")
    now = {t: median(c) for t, c in costs.items()}
    many = sorted(ratio({t: median(rng.choices(c, k=len(c))) for t, c in costs.items()}) for _ in range(NBOOT))
    low, high = many[int(.025 * NBOOT)], many[int(.975 * NBOOT) - 1]
    answer = "NO WHEEL" if high <= LIMIT else "NOT WITHIN 1.1" if low > LIMIT else "OPEN"
    return answer, min((t for t in now if t != "rt2"), key=now.get), ratio(now), low, high


def decide(host, order, trials, planned, wrong):
    """The decision at 10,000 timers on one host in one order. wrong: what `unlike` says."""
    if why := [wrong] * bool(wrong) + [w for t in SIX for w in why_not(t, trials.get(t, []), planned)]:
        return "NO RESULT: " + "; ".join(why)
    counts = {t: [r["rearm_ns"] for r in good(trials[t])] for t in SIX if len(good(trials[t])) >= MIN_RUNS}
    out = [t for t in SIX if t not in counts]
    if set(counts) == {"rt2"}:
        return "NO RESULT: the runs of all other runtimes failed"
    def text(costs):
        answer, best, x, low, high = compare(costs, random.Random(f"{SEED}|{host}|{order}"))
        return answer, f"rt2 {median(costs['rt2']):.1f} ns is {x:.2f}x of {best} {median(costs[best]):.1f} ns, 95% interval {low:.2f} to {high:.2f}"
    answer, say = text(counts)
    if some := [f"{t} {len(trials[t]) - len(counts[t])}" for t in counts if len(counts[t]) < len(trials[t])]:
        say += f"; failed runs not counted: {', '.join(some)}"
    if not out:
        return f"{answer}: {say}"
    names = " and ".join(out)
    with_all, say_all = text(counts | {t: [r["rearm_ns"] for r in trials[t]] for t in out})
    if with_all != answer:
        return f"OPEN: {answer} without {names}, whose runs failed ({say}), and {with_all} with it ({say_all})"
    return f"{answer}: {say}; {names} does not count, its runs failed; the same answer with it ({say_all})"


def cost(runs):
    """The median of the runs that count. If none does, of the failed ones, and marked."""
    xs = [r["rearm_ns"] for r in good(runs) or runs]
    return "-" if not xs or None in xs else f"{median(xs):.1f}" + ("" if good(runs) else " FAILED")


def delay(runs):
    runs = good(runs) or runs
    if not runs:
        return "-"
    on_time = [r for r in runs if r["send_late_p99_ns"] <= max(10_000, min(r["p99"], r["delay_control_p99_ns"]) / 10)]
    if (len(runs) - len(on_time)) * 10 > len(runs):
        return "NO RESULT: SENT LATE"
    return " / ".join(f"{median(r[k] for r in on_time) / 1e3:.1f}" for k in ("p50", "p99", "delay_control_p99_ns"))


def inside(runs):
    """The largest of the runs that count: a median would hide the one with a stall."""
    runs = good(runs) or runs
    return " / ".join(f"{max(r[k] for r in runs) / 1e3:.1f}" for k in ("inside_timed_max_ns", "inside_control_max_ns")) if runs else "-"


def number(text):
    if (n := int(text)) < 1:
        raise ValueError
    return n


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0], allow_abbrev=False)
    p.add_argument("--runs", type=number, required=True, help="the runs planned for each runtime, size and order on one host")
    p.add_argument("--hosts", type=number, required=True, help="the hosts planned")
    p.add_argument("folders", nargs="+", metavar="HOST_FOLDER", help="the records of one host, at any depth, and nothing else that ends in .json")
    plan = p.parse_args()
    folders = plan.folders
    hosts = [os.path.basename(os.path.abspath(f)) for f in folders]
    if twice := [h for h in hosts if hosts.count(h) > 1]:
        refuse(f"error: {twice[0]} is given twice")
    commit = commit_of(hosts, folders)
    print("# Many timers\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    print(commit + "\n")
    said, seen, times = {}, {}, set()
    for host, folder in zip(hosts, folders):
        cells = read(folder, seen)
        records = [r for by in cells.values() for runs in by.values() for r in runs]
        wrong = unlike(records)
        times |= {(r["warmup_s"], r["measure_s"]) for r in records}
        names = {t for by in cells.values() for t in by}
        names = sorted(names, key=lambda t: (SIX.index(t.split()[0]), t))
        for order in ORDERS:
            row = lambda t: [cells[order, n].get(t, []) if (order, n) in cells else [] for n in SIZES]
            head = " | ".join(f"{n:,}" for n in SIZES)
            print(f"## {host}, {order} order: cost of a re-arm, ns, by number of live timeouts\n\n| trial | runs that count, of all | {head} |\n" + "|---" * 5 + "|")
            for t in names:
                print(f"| {t} | {', '.join(f'{len(good(x))} of {len(x)}' for x in row(t))} | {' | '.join(map(cost, row(t)))} |")
            print(f"\n## {host}, {order} order: delay p50 / p99 / p99 of connections without a timeout, us\n\n| trial | {head} |\n" + "|---" * 4 + "|")
            for t in names:
                print(f"| {t} | {' | '.join(map(delay, row(t)))} |")
            print(f"\n## {host}, {order} order: longest time inside a poll, with a timeout / without, us\n\n| trial | {head} |\n" + "|---" * 4 + "|")
            for t in names:
                print(f"| {t} | {' | '.join(map(inside, row(t)))} |")
            print()
            said[f"{host}, {order}"] = decide(host, order, cells.get((order, SIZES[-1]), {}), plan.runs, wrong)
    for k, v in said.items():
        print(f"DECISION {k}: {v}")
    answers = {v.split(":")[0] for v in said.values()}
    why = [f"{len(hosts)} hosts of the {plan.hosts} planned"] * (len(hosts) != plan.hosts) + ["the hosts were measured for different times"] * (len(times) > 1)
    if "NO RESULT" in answers:
        why.append("not every host and order has a result, see above")
    if why:
        print(f"DECISION ALL: NO RESULT: {'; '.join(why)}")
    elif len(answers) == 1:
        print(f"DECISION ALL: {answers.pop()}: the same on every host and in both orders")
    else:
        print("DECISION ALL: OPEN: not the same everywhere, see above")
    sys.exit(bool(why))


if __name__ == "__main__":
    main()

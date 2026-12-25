#!/usr/bin/env python3
"""Many timers: the cost of a re-arm per runtime with 100, 1,000 and 10,000 timeouts live, and whether rt2 needs a timer wheel.

Usage: many_timers_table.py HOST_FOLDER...      each folder holds the records of one host, at any depth, and nothing else that ends in .json

Cost of a re-arm: mean time per message with a timeout that is cancelled and set again, less the same without one (`rearm_ns`). A figure of a trial is the
median over its runs. Hosts and orders are never pooled. A run counts only when `failed` is null.
The rule, fixed before any result: no wheel when rt2's heap is within 1.1x of the best of the six runtimes, at 10,000 timers.
Ratio: rt2's median cost over the lowest median of the other five, with a 95% bootstrap interval in which the lowest is picked anew each time. NO WHEEL: the whole
interval is at or below 1.1. NOT WITHIN 1.1: the whole interval is above. Otherwise OPEN.
A runtime whose runs failed does not count. If it would change the answer, the decision is OPEN and says so.
NO RESULT: a runtime is missing or has under 5 runs, a run has under 10,000 paced messages of a kind (100 above its p99) or under 100,000 in the flood (10 for each
timer), a cost is not above zero, or the runs of a host differ in their arguments.
Delay: from the time a paced message was due to the end of the poll that took it. A run is left out of it when the sender's own p99 lateness is over 10 us and over a
tenth of the delay's p99. SENT LATE: that is more than a tenth of the runs, and the delay has no result. The cost does not depend on the sender.
Exit code: 0 with a decision, 1 without a result, 2 for input that is refused."""
import collections, json, os, random, statistics, sys

from round2_verdict import MIN_RUNS, NBOOT, SEED

SIX, SIZES, ORDERS, LIMIT = ("tokio", "smol", "glommio", "monoio", "compio", "rt2"), (100, 1000, 10_000), ("usual", "mixed"), 1.1
LEAST = {"count": 10_000, "delay_control_count": 10_000, "flood_messages": 100_000}
median = statistics.median


def refuse(why):
    print(why, file=sys.stderr)
    sys.exit(2)


def read(folder, seen):
    """{(order, timers): {trial: [record]}} of one host. A trial is a runtime with its settings, except the CPU that it is pinned to.
    seen: {text: path} of the records of all hosts."""
    cells = collections.defaultdict(lambda: collections.defaultdict(list))
    for path in sorted(os.path.join(d, f) for d, _, files in os.walk(folder) for f in files if f.endswith(".json")):
        with open(path) as f:
            text = f.read()
        try:
            r = json.loads(text)
            trial = " ".join([r["runtime"]] + [f"{k}={v}" for k, v in sorted(r["knobs"].items()) if k != "pin_core"])
            r["failed"], r["rearm_ns"], where = r["failed"], r["rearm_ns"], (r["order"], r["timers"])
        except (ValueError, KeyError, TypeError):
            refuse(f"error: {path} is not a record of many_timers")
        if text in seen:
            refuse(f"error: {seen[text]} and {path} are the same record")
        seen[text] = path
        cells[where][trial].append(r)
    return cells or refuse(f"error: no record in {folder}")


def arguments(r):
    return r["warmup_s"], r["measure_s"], r["sender_cpu"], r["knobs"].get("pin_core")


def good(runs):
    return [r for r in runs if r["failed"] is None]


def why_not(name, runs):
    """Why these runs give no decision, or an empty string."""
    if not runs:
        return f"{name} is missing"
    ok = good(runs)
    if name == "rt2" and len(ok) < MIN_RUNS and len(ok) < len(runs):
        return f"rt2 has {len(ok)} runs that count, {len(runs) - len(ok)} failed"
    if len(runs) < MIN_RUNS:
        return f"{name} has {len(runs)} runs"
    for r in ok if len(ok) >= MIN_RUNS else runs:
        for what, least in LEAST.items():
            if r[what] < least:
                return f"{name} has a run with {what} {r[what]}, under {least}"
        if r["rearm_ns"] is None or r["rearm_ns"] <= 0:
            return f"{name} has a run with a cost of {'none' if r['rearm_ns'] is None else r['rearm_ns']}"
    return ""


def compare(costs, rng):
    """rt2 against the lowest of the others: (answer, the best, ratio, low, high)"""
    def ratio(medians):
        return medians["rt2"] / min(m for t, m in medians.items() if t != "rt2")
    now = {t: median(c) for t, c in costs.items()}
    many = sorted(ratio({t: median(rng.choices(c, k=len(c))) for t, c in costs.items()}) for _ in range(NBOOT))
    low, high = many[int(.025 * NBOOT)], many[int(.975 * NBOOT) - 1]
    answer = "NO WHEEL" if high <= LIMIT else "NOT WITHIN 1.1" if low > LIMIT else "OPEN"
    return answer, min((t for t in now if t != "rt2"), key=now.get), ratio(now), low, high


def decide(host, order, trials, same):
    """The decision at 10,000 timers on one host in one order."""
    if not same:
        return "NO RESULT: the runs of this host have different arguments"
    if why := [w for t in SIX if (w := why_not(t, trials.get(t, [])))]:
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


def main(folders):
    if not folders:
        refuse(__doc__)
    hosts = [os.path.basename(os.path.abspath(f)) for f in folders]
    if twice := [h for h in hosts if hosts.count(h) > 1]:
        refuse(f"error: {twice[0]} is given twice")
    print("# Many timers\n\n" + __doc__.split("\n\n", 2)[2] + "\n")
    said, seen = {}, {}
    for host, folder in zip(hosts, folders):
        cells = read(folder, seen)
        same = len({arguments(r) for by in cells.values() for runs in by.values() for r in runs}) == 1
        names = {t for by in cells.values() for t in by}
        names = sorted(names, key=lambda t: (SIX.index(t.split()[0]) if t.split()[0] in SIX else len(SIX), t))
        for order in ORDERS:
            row = lambda t: [cells[order, n].get(t, []) if (order, n) in cells else [] for n in SIZES]
            head = " | ".join(f"{n:,}" for n in SIZES)
            print(f"## {host}, {order} order: cost of a re-arm, ns, by number of live timeouts\n\n| trial | runs that count, of all | {head} |\n" + "|---" * 5 + "|")
            for t in names:
                print(f"| {t} | {', '.join(f'{len(good(x))} of {len(x)}' for x in row(t))} | {' | '.join(map(cost, row(t)))} |")
            print(f"\n## {host}, {order} order: delay p50 / p99 / p99 of connections without a timeout, us\n\n| trial | {head} |\n" + "|---" * 4 + "|")
            for t in names:
                print(f"| {t} | {' | '.join(map(delay, row(t)))} |")
            print()
            said[f"{host}, {order}"] = decide(host, order, cells.get((order, SIZES[-1]), {}), same)
    for k, v in said.items():
        print(f"DECISION {k}: {v}")
    answers = sorted({v.split(":")[0] for v in said.values()})
    everywhere = "NO RESULT" if "NO RESULT" in answers else answers[0] if len(answers) == 1 else "OPEN"
    print(f"DECISION ALL: {everywhere}: " + ("the same on every host and in both orders" if len(answers) == 1 else "not the same everywhere, see above"))
    sys.exit(everywhere == "NO RESULT")


if __name__ == "__main__":
    main(sys.argv[1:])

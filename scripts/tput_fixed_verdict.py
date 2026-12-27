#!/usr/bin/env python3
"""Scorer of joined writes at five fixed rates (docs/round3-registration.md): the p99 of rt2-buffered over that of five rivals.

Usage: tput_fixed_verdict.py HOST.jsonl OTHER_HOST.jsonl
       tput_fixed_verdict.py --stored [--at RATE] HOST.jsonl OTHER_HOST.jsonl    records of the A26 search, read between two steps; no result of the round

A line of a host file is one run: {"rep": round, "steps": [five objects as ARL_TPUT_MODE=fixed prints them, one a rate]}. A step whose process failed is left out.
env.txt beside it names the launch (run_id), the commit (sha) and the host (host_index); status.txt says whether the deadline cut the host off
or the host ended itself because no rate was left: then it has no result at any rate.

One file is one host; hosts are never pooled. Unit: one p99 per run and rate. Effect, interval and test as in tput_verdict.py; Holm over 25 on each host.
A step with late senders is no valid run. A valid step with a lost request, or under 99% of the rate, is worse than any p99.
Records that are not what the page registers are refused before any figure is printed."""
import argparse, itertools, json, os, re, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from tput_verdict import (ALPHA, BAR, COMPETITIVE, LAG_LIMIT, NEVER, OPTIONS_RUNS, OPTIONS_SMOL, check, check_options, check_settings, compare, expected, from_run, holm,
                          read, whole_rounds)

RATES = (350_000, 500_000, 650_000, 800_000, 950_000)
OURS, SMOL = "rt2-buffered", "smol-buffered"
RIVALS = (SMOL, "tokio-joined", "glommio-buffered", "monoio-buffered", "compio-buffered")
TWINS = {OURS: OURS + "-twin", SMOL: SMOL + "-twin"}
TRIALS = (OURS, TWINS[OURS], SMOL, TWINS[SMOL], *RIVALS[1:])
PAIRS = len(RIVALS) * len(RATES)   # Holm counts them all, also the missing ones
GAP, GROUP = 0.10, 3   # two groups: a gap over this share of the median, with this many runs on each side
STEP_MS = 4500   # half a second of warm-up and 4 s measured
STEP = ("kind", "runtime", "workload", "trial", "offered", "achieved", "lost", "p99", "valid", "wall_ms")
MISSING, LATE = "missing", "late"
NOTES = f"""This round is exploratory: the records of the A26 search were read before its rules were written, at rates from about 300,000 requests a second to over 1,000,000.
At 650,000 all five pairs were read, on the line between two steps. Against {SMOL}, {OURS} had the lower p99 at the lower rates and the higher one at the higher rates.
The five rates and the measure were chosen after that. That reading is no result.
The round says nothing about the highest rate of a server, nor about rates under 350,000.
Ratio: the median p99 of {OURS} over that of the rival, with its 95% interval and p after Holm over {PAIRS}. Under 1 {OURS} answers faster.
A run that does not hold the rate counts as worse than any p99.
"""
STORED = """NOT A RESULT OF THIS ROUND: stored records of the A26 search, each p99 read on the line between the two steps around the rate.
"""

med = statistics.median


def refuse(why):
    print(f"error: {why}", file=sys.stderr)
    sys.exit(2)


def outcome(s):
    """The p99 of one step; NEVER when the server did not hold the rate; LATE when the senders were late, whatever else is in it."""
    if not s["valid"] or (s["lag_p99"] or 0) > LAG_LIMIT:
        return LATE
    return NEVER if s["lost"] or s["achieved"] < 0.99 * s["offered"] else s["p99"]


def between(steps, rate):
    """The outcome at a rate of a search, on the line between its two nearest steps."""
    low = max((s for s in steps if s["offered_rate"] <= rate), key=lambda s: s["offered_rate"], default=None)
    high = min((s for s in steps if s["offered_rate"] >= rate), key=lambda s: s["offered_rate"], default=None)
    if not low or not high:
        return MISSING
    a, b = (outcome({"offered": s["offered_rate"], "achieved": s["achieved_rate"], "p99": s["corrected_p99"], **{k: s.get(k) for k in ("lag_p99", "lost", "valid")}})
            for s in (low, high))
    if LATE in (a, b) or NEVER in (a, b):
        return LATE if LATE in (a, b) else NEVER
    x, y = low["offered_rate"], high["offered_rate"]
    return a if x == y else a + (b - a) * (rate - x) / (y - x)


def check_step(s):
    if not isinstance(s, dict):
        raise ValueError("a step is not an object")
    if s.get("kind") != "tput-fixed":
        raise ValueError(f"kind is {json.dumps(s.get('kind'))[:40]}, not \"tput-fixed\"")
    timed_out = s.get("lag_p99", 0) is None and s.get("achieved") == 0 and s.get("lost")   # the senders never finished: the binary knows no lag then
    check({**s, "name": s["kind"]}, (*STEP[1:], *(() if timed_out else ("lag_p99",))))
    if s["workload"] != "echo64r":
        raise ValueError("only echo64r is registered")
    if not isinstance(s.get("knobs"), dict):
        raise ValueError(f"{s['trial']} has no settings (knobs)")
    if s["offered"] not in RATES:
        raise ValueError(f"{s['offered']:,} requests a second is not a registered rate")
    if not s["p99"] and (s["achieved"] or s["lost"] < 4 * s["offered"]):   # only a step without one measured echo has a p99 of 0: all requests of its 4 s are lost then
        raise ValueError("p99 is 0")
    if s["wall_ms"] < STEP_MS:
        raise ValueError(f"wall_ms is {s['wall_ms']}, and a step takes at least {STEP_MS}")


def check_run(r):
    if not isinstance(r, dict):
        raise ValueError("not an object")
    steps = r.get("steps")
    if not isinstance(steps, list) or not steps:
        raise ValueError("steps is not a list of at least one step")
    for s in steps:
        check_step(s)
    what = [json.dumps([s[k] for k in ("trial", "runtime", "workload", "knobs")], sort_keys=True) for s in steps]
    if len(set(what)) > 1:
        raise ValueError("trial, runtime, workload or knobs differ between its steps")
    if steps[0]["trial"] not in TRIALS:
        raise ValueError(f"{steps[0]['trial']} is not a registered trial")
    if len({s["offered"] for s in steps}) < len(steps):
        raise ValueError("a rate stands twice")


def read_fixed(path, seen):
    """The runs of a host file. seen: where each run read so far stands, over all host files."""
    rows = []
    try:
        lines = open(path).read().splitlines()
    except (OSError, UnicodeDecodeError) as e:
        refuse(f"{path}: {e}")
    for n, line in enumerate(lines, 1):
        if not line.strip():
            continue
        try:
            r = json.loads(line)
            check_run(r)
        except ValueError as e:
            refuse(f"{path}:{n}: malformed line: {e}")
        first = seen.setdefault(json.dumps(r["steps"], sort_keys=True), f"{path}:{n}")
        if first != f"{path}:{n}":
            refuse(f"{path}:{n}: the same record as {first}; a run counts once, and two hosts share none")
        rows.append({"rep": r.get("rep"), "line": n, "steps": r["steps"], **{k: r["steps"][0][k] for k in ("trial", "runtime", "knobs")}})
    if not rows:
        refuse(f"{path}: no records")
    return rows


def settings():
    """{trial: (runtime, knobs, other settings)}: those of the A26 trials file, a twin with those of its base."""
    a26 = expected(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "configs", "throughput", "options.trials"))
    return {t: a26[t.removesuffix("-twin")] for t in TRIALS}


def check_launch(paths):
    """Two hosts are one result only when they are two hosts of one launch with one commit."""
    found = {"run_id": [], "sha": [], "host_index": []}
    for p in paths:
        try:
            lines = open(os.path.join(os.path.dirname(os.path.abspath(p)), "env.txt")).read().splitlines()
        except (OSError, UnicodeDecodeError):
            refuse(f"{p}: no env.txt beside it that can be read, so its launch and commit are not known")
        env = dict(ln.split("=", 1) for ln in lines if "=" in ln)
        for k, xs in found.items():
            if not env.get(k):
                refuse(f"{p}: its env.txt has no {k}")
            xs.append(env[k])
    for k, what in (("run_id", "launches"), ("sha", "commits")):
        if len(set(found[k])) > 1:
            refuse(f"the hosts are of {len(set(found[k]))} {what}: {', '.join(found[k])}")
    if len(set(found["host_index"])) < len(paths):
        refuse(f"the host files have the same host_index {found['host_index'][0]}")


def ended_itself(path):
    """What status.txt beside a host file says of a host that stopped because no rate was left: (round, why), or None."""
    try:
        text = open(os.path.join(os.path.dirname(os.path.abspath(path)), "status.txt")).read()
    except (OSError, UnicodeDecodeError):
        return None
    m = re.search(r"^STOPPED after round (\d+): (.*)$", text, re.MULTILINE)
    return m and m.groups()


def two_groups(values):
    """The largest gap between neighbours is over 10% of the median, with at least three runs on each side."""
    v = sorted(values)
    gaps = [b - a for a, b in itertools.pairwise(v)]
    return bool(gaps) and max(gaps) > GAP * med(v) and any(g == max(gaps) and GROUP <= i <= len(v) - GROUP for i, g in enumerate(gaps, 1))


def is_near(ratio):
    return ratio <= 1 / COMPETITIVE


def holds(values):
    """False when the median run does not hold the rate. Half of NEVER: the median of an even number is a mean of two."""
    return med(values) < NEVER / 2


def add_holm(scores):
    """Holm over all registered pairs of a host: one that is missing makes the others no easier."""
    tested = [c for c in scores.values() if c]
    for c, q in zip(tested, holm([c["p"] for c in tested] + [1.0] * (PAIRS - len(tested)))):
        c["holm"] = q


class Host:
    """One host. outcomes: {(trial, rate): one outcome a run}. need: the valid runs a trial needs at a rate."""

    def __init__(self, outcomes, rates, need, cut="", ended=None):
        self.outcomes, self.rates, self.need, self.cut, self.ended = outcomes, rates, need, cut, ended
        self.valid = {k: sorted(x for x in xs if x not in (MISSING, LATE)) for k, xs in outcomes.items()}
        self.twins = {(t, rate): self.compare(TWINS[t], t, rate) for t in TWINS for rate in rates}
        self.scores = {(rival, rate): self.compare(OURS, rival, rate) for rival in RIVALS for rate in rates}
        add_holm(self.scores)

    def compare(self, a, b, rate):
        return compare(self.valid[a, rate], self.valid[b, rate], f"{rate}|{a}|{b}")

    def short(self, rate, *trials):
        return [f"{t} {n} of {self.need} valid runs" for t in trials if (n := len(self.valid[t, rate])) < self.need]

    def floor(self, rate):
        """The larger distance of the two twins from their base, or None."""
        if self.short(rate, *TWINS, *TWINS.values()):
            return None
        return max(x for t in TWINS for c in [self.twins[t, rate]] for x in (c["ratio"], 1 / c["ratio"], c["hi"], 1 / c["lo"]))

    def no_result(self, rival, rate):
        """Why the pair has no result here, or ""."""
        why = [f"it ended itself after round {self.ended[0]}"] if self.ended else []
        why += self.short(rate, OURS, rival)
        if few := self.short(rate, *TWINS, *TWINS.values()):
            why.append(f"no twin floor ({', '.join(few)})")
        return "; ".join(why)

    def notes(self, name):
        """What the report says of the host before its figures."""
        if self.cut:
            print(f"{name} was {self.cut}.\n")
        if self.ended:
            print(f"{name} ended itself after round {self.ended[0]} and has no result at any rate: {self.ended[1]}.\n")

    def side(self, rival, rate):
        """"ahead" or "behind" when rt2 clears the bar on this host, else "level"."""
        c, bar = self.scores[rival, rate], max(BAR, self.floor(rate))
        if c["holm"] >= ALPHA:
            return "level"
        return "ahead" if c["hi"] < 1 / bar else "behind" if c["lo"] > bar else "level"

    def split(self, *trials, rate):
        return [t for t in trials if two_groups(self.valid[t, rate])]

    def cell(self, rival, rate):
        c = self.scores[rival, rate]
        if not c:
            return "-"
        text = f"{show(c['ratio'])} ({show(c['lo'])} to {show(c['hi'])}), p {c['holm']:.4f}"
        if hit := self.split(OURS, rival, rate=rate):
            text += f"; {' and '.join(hit)} ran in two groups, quoted as {show(c['hi'])}"   # the higher end is the worse one for rt2
        return text


def show(ratio):
    """A side that does not hold the rate has no p99, so the ratio is no number."""
    return "no end" if ratio > 1e6 else "0" if ratio < 1e-6 else f"{ratio:.3f}"


def show_p99(ns):
    return "does not hold" if ns >= NEVER / 2 else f"{ns / 1000:.0f}"


def host_of(rows, rates, need, cut, at, ended=None):
    """at(row, rate): the outcome of one run at one rate."""
    return Host({(t, rate): [at(r, rate) for r in rows if r["trial"] == t] for t in TRIALS for rate in rates}, rates, need, cut, ended)


def fixed_at(row, rate):
    return next((outcome(s) for s in row["steps"] if s["offered"] == rate), MISSING)


def print_host(path, h):
    print(f"# Host file {from_run(path)}\n")
    h.notes("This host")
    for rate in h.rates:
        print(f"## {rate:,} requests a second\n\n| trial | valid runs | median p99, us | every valid run in order, us | |\n|---|---|---|---|---|")
        for t in TRIALS:
            v, says = h.valid[t, rate], []
            if n := h.outcomes[t, rate].count(LATE):
                says.append(f"late senders in {n}")
            if n := v.count(NEVER):
                says.append(f"does not hold this rate in {n} of {len(v)}")
            says += ["ran in two groups"] if two_groups(v) else []
            print(f"| {t} | {len(v)} of {h.need} | {show_p99(med(v)) if v else '-'} | {' '.join('x' if x == NEVER else f'{x / 1000:.0f}' for x in v)} | {'; '.join(says)} |")
        floor = h.floor(rate)
        twins = "; ".join(f"{TWINS[t]} over {t} {show(c['ratio'])} ({show(c['lo'])} to {show(c['hi'])})" for t in TWINS if (c := h.twins[t, rate]))
        print(f"\nTwin floor: {show(floor) if floor else 'none, ' + ', '.join(h.short(rate, *TWINS, *TWINS.values()))}. {twins}\n")


def reading(hosts, rival, rate):
    if why := no_result(hosts, rival, rate):
        return why
    sides = {h.side(rival, rate) for h in hosts}
    word = sides.pop() if len(sides) == 1 else "level"
    return word + (OPTIONS_SMOL if (word, rival) == ("ahead", SMOL) else "")


def no_result(hosts, rival, rate):
    why = "; ".join(f"host {i}: {text}" for i, h in enumerate(hosts) if (text := h.no_result(rival, rate)))
    return f"NO RESULT ({why})" if why else ""


def near_smol(hosts, rate):
    """By the median ratios, whatever the interval, the floor and the groups say; but a result it needs, and a rate that rt2 holds."""
    if why := no_result(hosts, SMOL, rate):
        return why
    if down := [str(i) for i, h in enumerate(hosts) if not holds(h.valid[OURS, rate])]:
        return f"not competitive: {OURS} does not hold this rate on host {' and '.join(down)}"
    return "competitive" if all(is_near(h.scores[SMOL, rate]["ratio"]) for h in hosts) else "not competitive"


def print_both(hosts):
    print("# Both hosts\n")
    for i, h in enumerate(hosts):
        h.notes(f"Host {i}")
    rates, head = hosts[0].rates, "| rate | pair | host 0 | host 1 | reading |\n|---|---|---|---|---|"
    line = lambda rate, rival, says: print(f"| {rate:,} | {OURS} over {rival} | {' | '.join(h.cell(rival, rate) for h in hosts)} | {says} |")
    print(f"### Pairs\n\nAhead: a lower p99, with the whole interval beyond {BAR} and the twin floor and p under {ALPHA} on both hosts. Behind: the same the other way.\n"
          f"Level: neither. It does not mean equal.\n\n{head}")
    for rate, rival in itertools.product(rates, RIVALS):
        line(rate, rival, reading(hosts, rival, rate))
    print(f"\n### Competitive with smol\n\nThe median ratio is at most 1/{COMPETITIVE} = {1 / COMPETITIVE:.3f} on both hosts. The interval is information.\n\n{head}")
    near = {rate: near_smol(hosts, rate) for rate in rates}
    for rate, says in near.items():
        line(rate, SMOL, says)
    if rates == RATES:
        names = lambda word: ", ".join(f"{rate:,}" for rate, says in near.items() if says.startswith(word))
        far, none = names("not competitive"), names("NO RESULT")
        print(f"\nOver the joined range: {f'not competitive at {far}' if far else f'NO RESULT at {none}' if none else 'competitive at all five rates'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("hosts", nargs="+", metavar="HOST.jsonl")
    ap.add_argument("--stored", action="store_true", help="the files are search records of A26; not a result of the round")
    ap.add_argument("--at", type=int, metavar="RATE", help="with --stored: requests a second (default: 650000)")
    a = ap.parse_args()
    if a.at is not None and not a.stored:
        ap.error("--at is for --stored: the rates of the round are fixed")
    if len(a.hosts) > 2:
        ap.error("give one or two host files")
    if len({os.path.realpath(p) for p in a.hosts}) != len(a.hosts):
        ap.error("the host files are the same file")
    seen, want, hosts = {}, settings(), []
    if not a.stored:
        check_launch(a.hosts)
    for path in a.hosts:
        rows = [r for r in read(path, seen) if r["trial"] in TRIALS] if a.stored else read_fixed(path, seen)
        check_options(path, rows)
        check_settings(path, rows, want)
        if a.stored:
            rate = a.at or 650_000
            hosts.append(host_of(rows, (rate,), OPTIONS_RUNS, "", lambda r, rate: between(r["steps"], rate)))
        else:
            hosts.append(host_of(*(lambda rows, need, cut: (rows, RATES, need, cut))(*whole_rounds(path, rows, TRIALS)), fixed_at, ended_itself(path)))
    print(STORED if a.stored else NOTES)
    for path, h in zip(a.hosts, hosts):
        print_host(path, h)
    if len(hosts) == 2:
        print_both(hosts)
    else:
        print("NO RESULT: two hosts are needed, and this is one.")


if __name__ == "__main__":
    main()

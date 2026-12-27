#!/usr/bin/env python3
"""The rules of docs/rt2-next-registration.md, as functions. No random draw and no seed: every call counts blocks and compares the count
with an exact binomial one.

A cell holds, per host, one ratio for each block: two runs of the same block, one divided by the other.
  a change:  change / main, so above 1 is worse (for a rate the caller gives main / change)
  a pair:    rt2 / rival, so below 1 means that rt2 was sooner
Usage: rt2_next_verdict.py cells.json   (the cells as scripts that read the records write them; see the test for the layout)"""
import json, sys
from math import comb
from statistics import median

CALL = 1.02    # a change of 2% or less is never called, as in A24
AHEAD = 1.05   # a lead under 5% is no lead
EVEN = 1.10    # "even": within 10% either way
APART = 0.05   # two copies of one binary that differ by more leave the cell without a result
LEAST = 8      # valid blocks a host needs


def needed(n, alpha):
    """The smallest k for which k or more of n fair coins come up heads with a chance of alpha or less. None if n of n is still too likely."""
    tail = 0
    for k in range(n, -1, -1):
        tail += comb(n, k)
        if tail > alpha * 2 ** n:
            return k + 1 if k < n else None
    return 0


def _all(hosts):
    return [r for rs in hosts.values() for r in rs]


def floor(twin):
    """How far two copies of one binary are apart: the largest distance from 1 of a host's median. None when that is over 5%, or no copy ran."""
    if not twin or any(len(rs) < 1 for rs in twin.values()):
        return None
    f = max(abs(median(rs) - 1) for rs in twin.values())
    return None if f > APART else f


def _counted(hosts, least):
    return len(hosts) >= 2 and all(len(rs) >= least for rs in hosts.values())


def judge(hosts, *, limit, family, floor=0.0, least=LEAST):
    """One cell of a change. `limit` is 0.05, 0.10 or 0.15, or None for a cell that counts in one direction only.
    worse / better: enough blocks beyond 2% for `family` cells and both directions, every host's median beyond 2%, and the median of all
    blocks further from 1 than the two copies. within: not worse, and shown to be within the limit (one side, 2.5%, no correction, because
    every cell has to pass). open: neither. not judged: a one-direction cell without a slowdown."""
    out = {"n": len(_all(hosts)), "hosts": {h: round(median(rs), 4) for h, rs in sorted(hosts.items()) if rs}}
    if floor is None or not _counted(hosts, least):
        return {**out, "word": "no result"}
    rs, meds = _all(hosts), [median(x) for x in hosts.values()]
    out["median"] = round(median(rs), 4)
    k = needed(len(rs), 0.05 / family / 2)
    if k is not None and abs(median(rs) - 1) > floor:
        if sum(r > CALL for r in rs) >= k and all(m > CALL for m in meds):
            return {**out, "word": "worse"}
        if limit is not None and sum(r < 1 / CALL for r in rs) >= k and all(m < 1 / CALL for m in meds):
            return {**out, "word": "better"}
    if limit is None:
        return {**out, "word": "not judged"}
    k = needed(len(rs), 0.025)
    ok = k is not None and sum(r <= 1 + limit for r in rs) >= k and all(m <= 1 + limit for m in meds)
    return {**out, "word": "within" if ok else "open"}


def planted_seen(words, planted):
    """The run can see: every cell of the planted fault came out worse."""
    return all(words.get(c) == "worse" for c in planted)


def change(words, targets, valid=True):
    """KEEP, DROP or NO VERDICT for one change, with the reason. `words`: cell -> word of judge. `targets`: the cells it was built to improve."""
    goal = {t: words[t] for t in targets}
    rest = {c: w for c, w in words.items() if c not in goal}
    if not valid:
        return "NO VERDICT", "the run decides nothing: the planted fault was not seen, or a control failed"
    worse = sorted(c for c, w in words.items() if w == "worse")
    if worse:
        return "DROP", "worse in " + ", ".join(worse)
    blind = sorted(c for c, w in goal.items() if w == "no result")
    if blind:
        return "NO VERDICT", "no result where it was meant to help: " + ", ".join(blind)
    flat = sorted(c for c, w in goal.items() if w != "better")
    if flat:
        return "DROP", "no gain in " + ", ".join(flat)
    unsure = sorted(c for c, w in rest.items() if w in ("open", "no result"))
    if unsure:
        return "NO VERDICT", "a gain, and nothing worse, but not shown to be within the limit: " + ", ".join(unsure)
    return "KEEP", "better in " + ", ".join(sorted(goal)) + ", and within its limit everywhere else"


def pair(hosts, *, family, floors, least=LEAST):
    """rt2 against one row of a rival in one flood. ahead / behind: enough blocks beyond 5% for `family` pairs and both directions, and on
    every host the median beyond 5% and beyond what the two copies differ by there. even: shown to be within 10% both ways."""
    out = {"n": len(_all(hosts)), "hosts": {h: round(median(rs), 4) for h, rs in sorted(hosts.items()) if rs}}
    if not _counted(hosts, least) or any(floors.get(h) is None for h in hosts):
        return {**out, "word": "no result"}
    rs = _all(hosts)
    meds = {h: median(x) for h, x in hosts.items()}
    k = needed(len(rs), 0.05 / family / 2)
    if k is not None:
        if sum(r < 1 / AHEAD for r in rs) >= k and all(m < 1 / AHEAD and 1 - m > floors[h] for h, m in meds.items()):
            return {**out, "word": "ahead"}
        if sum(r > AHEAD for r in rs) >= k and all(m > AHEAD and m - 1 > floors[h] for h, m in meds.items()):
            return {**out, "word": "behind"}
        if sum(r < EVEN for r in rs) >= k and sum(r > 1 / EVEN for r in rs) >= k and all(1 / EVEN < m < EVEN for m in meds.values()):
            return {**out, "word": "even"}
    return {**out, "word": "open"}


def said(by_flood):
    """What may be said of one rival's row over the floods, and the floods by word."""
    words = list(by_flood.values())
    if all(w == "ahead" for w in words):
        return "ahead in every flood"
    head = "at least even in every flood" if all(w in ("ahead", "even") for w in words) else "no sentence over the floods"
    parts = [f"{w} in " + ", ".join(f for f, x in by_flood.items() if x == w) for w in ("no result", "behind", "open", "even", "ahead")
             if w in words and not (w == "even" and head.startswith("at least"))]
    return "; ".join([head] + parts)


def main(path):
    doc = json.load(open(path))
    for name, c in doc.get("changes", {}).items():
        words, plant = {}, {}
        for cell, d in c["cells"].items():
            got = judge(d["hosts"], limit=d.get("limit"), family=c["family"], floor=floor(d.get("twin")))
            (plant if d.get("plant") else words)[cell] = got["word"]
            print(f"{name}: {cell}: {got['word']} (median {got.get('median', 'none')}, by host {got['hosts']}, {got['n']} blocks)")
        valid = planted_seen(plant, c.get("planted", []))
        if not valid:
            print(f"{name}: the planted fault was not seen")
        verdict, why = change(words, c["targets"], valid)
        print(f"{name}: {verdict}: {why}")
    pairs = doc.get("pairs", {})
    for cell, d in pairs.get("cells", {}).items():
        floors = {h: max((abs(median(t[h]) - 1) for t in d["twins"] if t.get(h)), default=None) for h in d["hosts"]}
        floors = {h: (None if f is None or f > APART else f) for h, f in floors.items()}
        got = pair(d["hosts"], family=pairs["family"], floors=floors)
        print(f"{cell}: {got['word']} (by host {got['hosts']}, {got['n']} blocks)")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])

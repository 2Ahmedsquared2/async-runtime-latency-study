#!/usr/bin/env python3
"""The rules of docs/rt2-next-registration.md, as functions. No random draw and no seed: every call counts blocks and compares the count
with an exact binomial one.

A cell holds, per host, one ratio for each block: two runs of the same block, one divided by the other.
  a change:  change / main, so above 1 is worse (for a rate the caller gives main / change)
  a pair:    rt2 / rival, so below 1 means that rt2 was sooner
Which cells there are comes from configs/rt2/next-order.trials and from LATENCY and THROUGHPUT below, never from the data: a registered cell
that the data does not have is "no result". The whole file is checked before a line is printed (`check`): a cell that is not registered, a figure
that is no ratio, and more blocks or other hosts than the launches have end the command with an error and without a verdict.

Usage: rt2_next_verdict.py cells.json
  {"controls_ok": true,                                   plain and plain-held came out as they must on every host
   "planted": {cell of PLANTED: {"hosts": H, "copy": H}}, H is {host: [one ratio for each block]}
   "changes": {"c1": {cell: {"hosts": H, "twins": {"aa": H, "c0": H}}}},
   "pairs": {"rt2": {"p99": {cell: {"hosts": H, "twins": {"rt2-base-aa": H, "tokio-buffered-aa": H}}}}}}   also "c1", "c2": their rows"""
import json, os, sys
from math import comb
from statistics import median

CALL = 1.02    # a change of 2% or less is never called, as in A24
AHEAD = 1.05   # a lead under 5% is no lead, and a host's median within 5% can be even
EVEN = 1.10    # "even": this many blocks are within 10% either way
LEAST = 8      # valid blocks a host needs

FLOODS = ("order-burst-8x10", "order-burst-64x10", "order-burst-32x200")
WORKLOADS = ("order-calm", "order-alone-10", "order-alone-64x10", "order-alone-32x200", *FLOODS)
LAUNCHES = {"order": (2, 10), "wake": (3, 24), "latency": (3, 12), "throughput": (2, 20)}   # hosts, blocks on each. wake: part of the latency launch, on its own hosts
STAGE_1 = {"plain", "plain-held", "rt2-s1", "rt2-s1-aa", "rt2-s1-planted"}
LATENCY = ("spawn", "wake", "timer1ms", "echo64", "t2o-steady", "t2o-burst")
POINTS = ("idle", "ladder1", "ladder2", "ladder3")
PLANTED = ("rt2-s1-planted/rt2-s1 order-calm p50", "rt2-s1-planted/rt2-s1 order-alone-10 p50")   # each host has to see both
COPIES = {"change": ("aa", "c0"), "pair": ("rt2-base-aa", "tokio-buffered-aa")}

# What a change was built for, and the cells in which KEEP needs it shown that nothing was lost. Every other cell can only be worse.
TARGETS = {"c1": ["c1-base/rt2-base order-burst-32x200 p99", "c1-base/rt2-base order-burst-32x200 feeds p99"], "c2": ["c2-spin/main-spin peak"]}
_GUARDS = ("{0}-direct/main-direct quiet spawn p99", "{0}-direct/main-direct quiet wake p50", "{0}-direct/main-direct quiet timer1ms p99",
           "{0}-direct/main-direct quiet echo64 p50", "{0}-direct/main-direct quiet t2o-steady p50", "{0}-direct/main-direct quiet t2o-burst p99",
           "{0}-base/rt2-base order-burst-8x10 p99", "{0}-base/rt2-base order-burst-64x10 p99", "{0}-base/rt2-base order-alone-32x200 p99",
           "{0}-spin/main-spin ladder2 p99", "{0}-park/main-park peak")
GUARDS = {"c1": [g.format("c1") for g in _GUARDS] + ["c1-spin/main-spin peak"],
          "c2": [g.format("c2") for g in _GUARDS] + ["c2-base/rt2-base order-burst-32x200 p99"]}


# --- what is registered

def trials(path=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "configs", "rt2", "next-order.trials")):
    """(the rows, {row: the workloads it is kept to}, [(row, the row it is set against)]) of the order launch."""
    rows, only, against = [], {}, []
    with open(path) as f:
        for ln in f.read().splitlines():
            if ln.startswith("# only: "):
                row, where = ln[8:].split("|")
                only[row] = tuple(where.split())
            elif ln.startswith("# contrast: "):
                against.append(tuple(ln[12:].split("|")))
            elif ln and not ln.startswith("#"):
                rows.append(ln.split("|")[0])
    return rows, only, against


def _limit(figure, wake=False):
    return 0.15 if wake else 0.10 if figure.endswith("p99") else 0.05


def registered(name, order):
    """{cell: its launch, its key in LAUNCHES ("on"), its limit, and how many cells its launch has} for change `name`. A limit of None counts in
    one direction only."""
    rows, only, _ = order
    out = {}
    for row in (r for r in rows if r.startswith(name + "-")):
        for wl in only.get(row, WORKLOADS):
            for figure in ("p50", "p99") + (("feeds p99",) if wl in FLOODS else ()):
                out[f"{row}/rt2{row[len(name):]} {wl} {figure}"] = {"launch": "order", "on": "order", "limit": _limit(figure)}
    for kind in ("direct", "park"):
        for when in ("ordinary", "quiet"):
            for test in LATENCY:
                for figure in ("p50", "p99"):
                    if (kind, when, test, figure) != ("park", "ordinary", "t2o-steady", "p99"):   # printed without a word, as in A24
                        limit = None if (kind, when, test) == ("direct", "ordinary", "wake") else _limit(figure, test == "wake")
                        out[f"{name}-{kind}/main-{kind} {when} {test} {figure}"] = {"launch": "latency", "on": "wake" if test == "wake" else "latency", "limit": limit}
    for kind in ("spin", "park"):
        for figure in ("peak", *(f"{p} {q}" for p in POINTS for q in ("p50", "p99"))):
            out[f"{name}-{kind}/main-{kind} {figure}"] = {"launch": "throughput", "on": "throughput", "limit": _limit(figure)}
    launches = [c["launch"] for c in out.values()]
    return {cell: {**c, "family": launches.count(c["launch"])} for cell, c in out.items()}


def registered_pairs(name, order):
    """{figure: its pairs, "row/rival workload"} for rt2, or for a change with its own rows. The feeds' delay has a word with a task per feed only."""
    rows, only, against = order
    out = {"p50": [], "p99": [], "feeds p99": []}
    for row, other in against:
        if row in STAGE_1 or not row.startswith("rt2-") or other.startswith("rt2-"):
            continue   # two rows of rt2, or two copies of one row
        for wl in only.get(row, FLOODS):
            for figure in out:
                if figure != "feeds p99" or row == "rt2-base":
                    out[figure].append(f"{name}{row[3:]}/{other} {wl}")
    return out


# --- the rules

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


def _counted(hosts, least):
    return len(hosts) >= 2 and all(len(rs) >= least for rs in hosts.values())


def _called(hosts, family):
    """"worse" or "better" when enough blocks and every host's median are beyond 2% on that side, else None. Knows nothing of a floor."""
    rs, meds = _all(hosts), [median(x) for x in hosts.values()]
    k = needed(len(rs), 0.05 / family / 2)
    if k is not None and sum(r > CALL for r in rs) >= k and all(m > CALL for m in meds):
        return "worse"
    if k is not None and sum(r < 1 / CALL for r in rs) >= k and all(m < 1 / CALL for m in meds):
        return "better"
    return None


def floors(twins, family, least=LEAST):
    """{host: how far the copies of one version are apart there}, the larger where there are several. None when a copy did not run on two
    hosts with enough blocks, or when the rule for a change calls it different: then it is no copy, and nothing can be read against it."""
    if not twins or any(not t or set(t) != set(twins[0]) or not _counted(t, least) or _called(t, family) for t in twins):
        return None
    return {h: max(abs(median(t[h]) - 1) for t in twins) for h in twins[0]}


def floor(twin, family, least=LEAST):
    """The largest of floors() for one copy: the largest distance from 1 of a host's median."""
    f = floors([twin], family, least)
    return None if f is None else max(f.values())


def judge(hosts, *, limit, family, floor=0.0, least=LEAST):
    """One cell of a change. `limit` is 0.05, 0.10 or 0.15, or None for a cell that counts in one direction only.
    worse / better: enough blocks beyond 2% for `family` cells and both directions, every host's median beyond 2%, and the median of all
    blocks further from 1 than the copies. within: not worse, and shown to be within the limit (one side, 2.5%, no correction, because
    every guard has to pass), where the copies are no further apart than the limit. open: neither. not judged: a one-direction cell without
    a slowdown. no_gain: shown, by the same count of 2.5%, not to be 2% better."""
    out = {"n": len(_all(hosts)), "hosts": {h: round(median(rs), 4) for h, rs in sorted(hosts.items()) if rs}, "no_gain": False}
    if floor is None or not _counted(hosts, least):
        return {**out, "word": "no result"}
    rs, meds = _all(hosts), [median(x) for x in hosts.values()]
    out["median"] = round(median(rs), 4)
    k = needed(len(rs), 0.025)
    out["no_gain"] = k is not None and sum(r >= 1 / CALL for r in rs) >= k and all(m >= 1 / CALL for m in meds)
    word = _called(hosts, family) if abs(median(rs) - 1) > floor else None
    if word == "worse" or word and limit is not None:
        return {**out, "word": word}
    if limit is None:
        return {**out, "word": "not judged"}
    ok = k is not None and floor <= limit and sum(r <= 1 + limit for r in rs) >= k and all(m <= 1 + limit for m in meds)
    return {**out, "word": "within" if ok else "open"}


def planted_seen(ratios, copy):
    """One host by itself, one of the two cells of PLANTED: the wait is worse by the rule for a change, and larger than what the two copies
    differ by. `ratios` and `copy` are the blocks of that host. Never seen where the same rule calls the two copies different."""
    if min(len(ratios), len(copy)) < LEAST or _called({"": copy}, len(PLANTED)):
        return False
    return _called({"": ratios}, len(PLANTED)) == "worse" and median(ratios) - 1 > abs(median(copy) - 1)


def change(cells, targets, guards, valid=True):
    """KEEP, DROP or NO VERDICT for one change, with the reason. `cells`: cell -> what judge gave. `targets`: the cells it was built to
    improve. `guards`: the cells that have to be shown within their limit."""
    word = {c: d["word"] for c, d in cells.items()}
    goal, guard = {t: word[t] for t in targets}, {g: word[g] for g in guards}
    named = lambda cs: ", ".join(sorted(cs))
    if not valid:
        return "NO VERDICT", "the run decides nothing: the planted fault was not seen, or a control failed"
    if worse := [c for c, w in word.items() if w == "worse"]:
        return "DROP", "worse in " + named(worse)
    if blind := [c for c, w in goal.items() if w == "no result"]:
        return "NO VERDICT", "no result where it was meant to help: " + named(blind)
    if flat := [c for c in goal if cells[c]["no_gain"]]:
        return "DROP", "no gain in " + named(flat)
    if unsure := [c for c, w in goal.items() if w != "better"]:
        return "NO VERDICT", "a gain is neither shown nor ruled out in " + named(unsure)
    if unsure := [c for c, w in guard.items() if w not in ("within", "better")]:
        return "NO VERDICT", "a gain, and nothing worse, but not shown to be within the limit: " + named(unsure)
    rest = [c for c, w in word.items() if w in ("open", "no result") and c not in guard]
    return "KEEP", f"better in {named(goal)}, and within the limit in every guard" + (f". Not shown either way in {len(rest)} other cells: {named(rest)}" if rest else "")


def pair(hosts, *, family, floors, least=LEAST):
    """rt2 against one row of a rival in one flood. ahead / behind: enough blocks beyond 5% for `family` pairs and both directions, and on
    every host the median beyond 5% and beyond what the copies differ by there. even: as many blocks within 10% both ways, and every
    host's median and its copies within 5%."""
    out = {"n": len(_all(hosts)), "hosts": {h: round(median(rs), 4) for h, rs in sorted(hosts.items()) if rs}}
    if not _counted(hosts, least) or floors is None or any(floors.get(h) is None for h in hosts):
        return {**out, "word": "no result"}
    rs = _all(hosts)
    meds = {h: median(x) for h, x in hosts.items()}
    k = needed(len(rs), 0.05 / family / 2)
    if k is not None:
        if sum(r < 1 / AHEAD for r in rs) >= k and all(m < 1 / AHEAD and 1 - m > floors[h] for h, m in meds.items()):
            return {**out, "word": "ahead"}
        if sum(r > AHEAD for r in rs) >= k and all(m > AHEAD and m - 1 > floors[h] for h, m in meds.items()):
            return {**out, "word": "behind"}
        if sum(r < EVEN for r in rs) >= k and sum(r > 1 / EVEN for r in rs) >= k and all(1 / AHEAD <= m <= AHEAD and floors[h] <= AHEAD - 1 for h, m in meds.items()):
            return {**out, "word": "even"}
    return {**out, "word": "open"}


# --- the command

def read(path):
    """The document of a file. Python's json takes NaN and Infinity, and of a key that stands twice the last one. Here each is an error."""
    def once(items):
        keys = [k for k, _ in items]
        if twice := sorted({k for k in keys if keys.count(k) > 1}):
            raise ValueError("a key stands twice: " + ", ".join(twice))
        return dict(items)

    def refuse(constant):
        raise ValueError(f"{constant} is no ratio")

    with open(path) as f:
        try:
            return json.load(f, object_pairs_hook=once, parse_constant=refuse)
        except ValueError as e:
            sys.exit(f"error: {path}: {e}")


def _parts(d, known, where):
    """The items of `d`, which has to be an object with no other keys than `known`."""
    if not isinstance(d, dict):
        sys.exit(f"error: {where}: not an object")
    if odd := sorted(set(d) - set(known)):
        sys.exit(f"error: {where}: not registered: " + ", ".join(odd))
    return d.items()


def check(doc, order):
    """Refuse a document that is no data of the three launches, before a line of any verdict is printed. Every entry is a ratio: a number,
    finite and above 0. No launch has more hosts, and no host more blocks, than LAUNCHES gives it, and the hosts of the order launch are those
    on which the wait was planted. What was lost is a shorter list or a missing name, and that is no error."""
    seen = {launch: set() for launch in LAUNCHES}

    def cell(d, launch, copies, where):
        most = LAUNCHES[launch][1]
        parts = dict(_parts(d, ("hosts", *copies), where))
        for part, hosts in parts.items():
            if part != "hosts" and hosts is None:
                continue   # a copy that is not there
            for host, blocks in _parts(hosts, hosts or (), f"{where}, {part}"):
                at = f"{where}, {part}, {host}"
                if not isinstance(blocks, list) or len(blocks) > most:
                    sys.exit(f"error: {at}: not a list of at most {most} blocks, which is what the launch has")
                if bad := [r for r in blocks if type(r) not in (int, float) or not 0 < r <= sys.float_info.max]:
                    sys.exit(f"error: {at}: not a finite number above 0: {str(bad[0])[:40]}")
                seen[launch].add(host)

    def judged(d, launch, kind, where):
        d = dict(_parts(d, ("hosts", "twins"), where))
        twins = dict(_parts(d.pop("twins", {}), COPIES[kind], f"{where}, twins"))
        cell({**d, **twins}, launch, COPIES[kind], where)

    if doc == {}:
        sys.exit("error: an empty document")
    _parts(doc, ("controls_ok", "planted", "changes", "pairs"), "the document")
    planted = set()
    for name, d in _parts(doc.get("planted", {}), PLANTED, "planted"):
        cell(d, "order", ("copy",), name)
        planted |= set(d.get("hosts", {}))
    for name, cells in _parts(doc.get("changes", {}), TARGETS, "changes"):
        known = registered(name, order)
        for c, d in _parts(cells, known, name):
            judged(d, known[c]["on"], "change", c)
    for name, figures in _parts(doc.get("pairs", {}), ("rt2", *TARGETS), "pairs"):
        known = registered_pairs(name, order)
        for figure, cells in _parts(figures, known, f"pairs of {name}"):
            for c, d in _parts(cells, known[figure], f"pairs of {name}, {figure}"):
                judged(d, "order", "pair", f"{c} {figure}")
    for launch, hosts in seen.items():
        if len(hosts) > LAUNCHES[launch][0]:
            sys.exit(f"error: {len(hosts)} hosts, and the launch has {LAUNCHES[launch][0]} ({launch}): " + ", ".join(sorted(hosts)))
    # Without any planted cell the launch cannot see, which is a verdict and no error.
    if planted and (odd := sorted(seen["order"] - planted)):
        sys.exit("error: in the order launch, and not among the hosts of the planted wait: " + ", ".join(odd))


def _data(given, known, kind):
    """{cell: (its blocks, its copies)} for every registered cell. One that is not there has none."""
    return {c: (given.get(c, {}).get("hosts", {}), [given.get(c, {}).get("twins", {}).get(t) for t in COPIES[kind]]) for c in known}


def can_see(doc):
    """The controls came out as they must, and every host saw the planted wait in both of its cells."""
    ok = doc.get("controls_ok") is True
    if not ok:
        print("a control failed, or the cells do not say that they passed")
    for cell in PLANTED:
        d = doc.get("planted", {}).get(cell, {})
        seen = {h: planted_seen(rs, (d.get("copy") or {}).get(h, [])) for h, rs in sorted(d.get("hosts", {}).items())}
        if len(seen) < 2 or not all(seen.values()):
            print(f"the planted fault was not seen: {cell}, by host {seen}")
            ok = False
    return ok


def main(path):
    doc, order = read(path), trials()
    check(doc, order)
    valid, kept = can_see(doc), {"rt2"}
    for name in TARGETS:
        if name not in doc.get("changes", {}):
            print(f"{name}: left out: it is not in the data")
    for name, given in doc.get("changes", {}).items():
        known, cells = registered(name, order), {}
        for cell, (hosts, twins) in _data(given, known, "change").items():
            family = known[cell]["family"]
            f = floors(twins, family)
            got = cells[cell] = judge(hosts, limit=known[cell]["limit"], family=family, floor=None if f is None or set(f) != set(hosts) else max(f.values()))
            print(f"{name}: {cell}: {got['word']} (median {got.get('median', 'none')}, by host {got['hosts']}, {got['n']} blocks)")
        verdict, why = change(cells, TARGETS[name], GUARDS[name], valid)
        print(f"{name}: {verdict}: {why}")
        if verdict == "KEEP":
            kept.add(name)
    for name in ("rt2", *TARGETS):
        if name in kept and name not in doc.get("pairs", {}):
            print(f"{name}: its pairs are left out: they are not in the data")
    for name, figures in doc.get("pairs", {}).items():
        if not valid or name not in kept:
            print(f"{name}: no pair is judged: " + ("the launch cannot see" if not valid else "the change does not stay"))
            continue
        for figure, cells in registered_pairs(name, order).items():
            for cell, (hosts, twins) in _data(figures.get(figure, {}), cells, "pair").items():
                got = pair(hosts, family=len(cells), floors=floors(twins, len(cells)))
                print(f"{cell} {figure}: {got['word']} (by host {got['hosts']}, {got['n']} blocks)")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])

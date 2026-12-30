#!/usr/bin/env python3
"""The rule of docs/p1-registration.md (the paid latency run P1): is rt2 ahead of, level with or behind each rival, and what did three changes do?

Usage: p1_verdict.py [--lost host-<i>=<reason>]... INDEX_CSV...     the index.csv files of one launch, unpacked by round2_unpack.py: host-<i>/phase<n>/results/<round>/index.csv
       p1_verdict.py --records-only INDEX_CSV...

Every registered host has to be among the files. One that died or sent nothing is named with --lost and a reason, and then nothing of it is used. That is
refused for a host with all its records on the disk, whatever its index.csv says, and for one that can be read as it is. The report says how many were there.

The 45 trials, the cells and the size of each family stand here and are not read from a file. Everything is checked before a line is printed. Records of
another launch, trial, line, build, CPU or plan end the command with exit 2 and no word. A run that failed leaves its block out, and a host or a cell with
too few blocks has no result: that is a word and no error. The tables have behind first, then cannot tell, level, ahead, and last what has no result.
Two runs are compared only inside one block, by counting blocks. The one random draw is in the p99.9 of timer1ms, whose runs are pooled.
--records-only is for a rehearsal: it says which planned runs, fields and cells are there and names what is missing, on any CPU and with any number of blocks.
It compares nothing, so it prints no ratio and no word.
Exit code: 0 with the words, or when --records-only finds everything; 2 for records that are refused or incomplete, or a wrong call."""
import array, bisect, collections, concurrent.futures, csv, functools, glob, json, math, os, random, re, struct, sys, tarfile
from statistics import median
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from latency_tables import at_share, histogram
from one_launch import KEYS, values
from round2_verdict import PASSES as LABELS, host_order, hosts as host_folders, raw, run_hosts
from rt2_next_verdict import needed

MARGIN, EVEN, CALL = 1.05, 1.10, 1.02                    # ahead and behind; level; worse and better
LIMIT = {"p50": 0.05, "p99": 0.10, "wake": 0.15}         # what "within" may lose
BLOCKS, LEAST, SAMPLES = 16, 12, 100_000                 # blocks of a host and pass; valid ones that a cell needs; samples that a p99.9 needs
SEEDS, DRAWS = (20261227, 7), 20_000                     # the pooled p99.9: the first seed decides
SETS = {"Intel": (0, 1, 2), "AMD": (3,), "6975P": (4,)}
FEWEST = {"Intel": 2, "AMD": 1, "6975P": 1}              # hosts without which a set has no result
MODELS = {0: "8488C", 1: "8488C", 2: "8488C", 3: "7R13", 4: "6975P"}
PASSES = ("ordinary", "quiet")
TESTS, ORDER, ORDER_LABEL = ("spawn", "wake", "timer1ms", "echo64"), "order-burst-32x200", "aws-order"
SECONDS = {"spawn": 10, "wake": 10, "timer1ms": 30, "echo64": 10, ORDER: 32}   # how long a run is measured
RIVALS = ("tokio", "smol", "glommio", "monoio", "compio")
WORDS = ("behind", "cannot tell", "level", "ahead", "no result")   # the order in which they are printed

Trial = collections.namedtuple("Trial", "binary runtime settings tests")
Cell = collections.namedtuple("Cell", "row other test metric when")
Row = collections.namedtuple("Row", "row test metric runtime word cells")


# --- what is registered

def _trials():
    main, out = "target/release/async-runtime-latency", {}

    def add(tests, name, runtime, settings, binary=main):
        out[name] = Trial(binary, runtime, settings, tuple(dict(zip("SWTE", TESTS))[x] for x in tests) if tests != "order" else (ORDER,))

    tokio = '"flavor":"multi_thread","worker_threads":1,"driven":true'
    for name, knobs in (("base", '"flavor":"multi_thread"'), ("aa", '"flavor":"multi_thread"'), ("final", '"flavor":"multi_thread","worker_threads":1'), ("worker", tokio),
                        ("awake", tokio + ',"spinner_us":"forever"'), ("awake-pin", tokio + ',"spinner_us":"forever","pin_core":3'),
                        ("ct", '"flavor":"current_thread","pin_core":3'), ("ct-awake", '"flavor":"current_thread","pin_core":3,"spinner_us":"forever"')):
        add("SWTE", f"tokio-{name}", "tokio-knob", f"ARL_KNOBS={{{knobs}}}")
    for name, more in (("pin", ""), ("local", ';ARL_KNOBS={"local_executor":true}'), ("spin", ';ARL_KNOBS={"local_executor":true,"awake":"turn"}'),
                       ("spin-helper", ';ARL_KNOBS={"local_executor":true,"awake":"helper"}')):
        add("SWTE", f"smol-{name}", "smol", "ARL_SMOL_PIN_CORE=3" + more)
    add("SWTE", "glommio-final", "glommio-knob", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":7}')
    add("SWTE", "glommio-awake", "glommio-knob", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}')
    monoio, defer = ('"timer":"timerfd","pin_core":3,"' + x + '_taskrun":true' for x in ("coop", "defer"))
    add("SWTE", "monoio-final", "monoio-knob", f"ARL_KNOBS={{{monoio}}}")
    add("SWTE", "monoio-final-defer", "monoio-knob", f"ARL_KNOBS={{{defer}}}")
    for name, more in (("final", ""), ("spin", ',"awake":"turn"'), ("spin-op", ',"awake":"op"')):
        add("SWTE", f"compio-{name}", "compio-knob", f'ARL_KNOBS={{"event_interval":256,"pin_core":3{more}}}')
    for name in ("worker", "awake", "awake-pin", "ct-awake"):
        add("T", f"tokio-{name}-tfd", "tokio-knob", out[f"tokio-{name}"].settings[:-1] + ',"timer":"timerfd"}')
    add("T", "monoio-awake", "monoio-knob", f'ARL_KNOBS={{{monoio},"spinner_us":1000}}')
    add("WT", "monoio-spin-op", "monoio-knob", f'ARL_KNOBS={{{monoio},"awake":"op"}}')
    add("WT", "monoio-spin-null", "monoio-knob", f'ARL_KNOBS={{{monoio},"awake":"op-null"}}')
    add("W", "monoio-spin-null-defer", "monoio-knob", f'ARL_KNOBS={{{defer},"awake":"op-null"}}')
    base = 'ARL_KNOBS={"pin_core":3}'
    for tests, name, settings in (("SWTE", "base", base), ("SWTE", "aa", base), ("SWTE", "park", 'ARL_KNOBS={"idle":"park","pin_core":3}'),
                                  ("WE", "noahead", 'ARL_KNOBS={"pin_core":3,"read_ahead":false}'),
                                  ("E", "park-noahead", 'ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}'),
                                  ("T", "prewake", 'ARL_KNOBS={"idle":"prewake","pin_core":3}'),
                                  ("W", "noahead-aa", 'ARL_KNOBS={"pin_core":3,"read_ahead":false}'), ("W", "ahead-said", 'ARL_KNOBS={"pin_core":3,"read_ahead":true }'),
                                  ("W", "base-padded", 'ARL_KNOBS={"pin_core":3' + " " * 19 + "}"),
                                  ("WT", "planted", base + ";ARL_PLANT_NS=200")):
        add(tests, f"rt2-{name}", "rt2", settings)
    for name in ("rt2-pre223", "rt2-at223", "rt2-at225", "rt2-pre229", "rt2-at229"):
        add("SWTE", name, "rt2", base, f"target/release-{name}/async-runtime-latency")
    for name, build in (("biased-pre229", "rt2-pre229"), ("biased-at229", "rt2-at229"), ("biased-at229-aa", "rt2-at229")):
        add("order", name, "rt2", 'ARL_KNOBS={"pin_core":3,"urgent":"biased"};ARL_ORDER_CPUS=1,2', f"target/release-{build}/order_burst")
    return out


TRIALS = _trials()
COMMITS = {"rt2-pre223": "86efb2c1", "rt2-at223": "3cec74fa", "rt2-at225": "bbf8e385", "rt2-pre229": "12ad8bf8", "rt2-at229": "24403d16",
           "biased-pre229": "12ad8bf8", "biased-at229": "24403d16", "biased-at229-aa": "24403d16"}
COPIES = (("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base"), ("rt2-noahead-aa", "rt2-noahead"))   # the last one runs in wake alone
CHANGES = {"223": ("rt2-at223", "rt2-pre223"), "225": ("rt2-at225", "rt2-at223"), "229": ("rt2-at229", "rt2-pre229")}   # after, before
OUTCOMES = ("rt2-base", "rt2-park", "rt2-prewake")
TWIN = {"rt2-base": "rt2-noahead", "rt2-park": "rt2-park-noahead"}   # the same without read_ahead, for echo64
ROWS = (*OUTCOMES, *TWIN.values())
SLEEPS = ("tokio-final", "tokio-worker", "tokio-ct", "smol-pin", "smol-local", "glommio-final", "monoio-final", "monoio-final-defer", "compio-final", "tokio-worker-tfd")   # what rt2-park is set against
SLEEPERS = (*SLEEPS, "tokio-base", "tokio-aa", "rt2-park", "rt2-park-noahead", "rt2-prewake")
AT_TIMES = ("glommio-final",)   # 7 us awake before it sleeps: no bound
WAKE_UNDER = {"monoio-spin-op": 0.01, "monoio-spin-null": 0.01, "monoio-spin-null-defer": 0.02}   # sleeps for each sample of wake; every other awake line has 0.5
SLEPT = {False: "slept", True: "did not sleep"}   # why a run is not valid, by whether its line may sleep
NOT_KEPT = ("compio-spin", "timer1ms")   # it slept beyond the bound in 89 of 90 runs of A25: no bound there, its sleeps are printed beside it


def pairs(test):
    """[(row of rt2, line of a rival)] in one test."""
    rivals = [t for t, x in TRIALS.items() if t.split("-")[0] in RIVALS and t != "tokio-aa" and test in x.tests]
    asleep = [t for t in rivals if t in SLEEPS]
    against = {"rt2-base": rivals, "rt2-park": asleep, "rt2-prewake": rivals, "rt2-noahead": rivals if test == "echo64" else (), "rt2-park-noahead": asleep}
    return [(row, t) for row in ROWS if test in TRIALS[row].tests for t in against[row]]


def f_cells():
    return [Cell(a, b, test, metric, when) for when in PASSES for test in TESTS for metric in ("p50", "p99", "p99.9") if (test, metric) != ("timer1ms", "p99.9") for a, b in pairs(test)]


def pooled_cells():
    return [Cell(a, b, "timer1ms", "p99.9", when) for when in PASSES for a, b in pairs("timer1ms")]


def c_cells():
    return [Cell(*pair, test, metric, when) for pair in CHANGES.values() for when in PASSES for test in TESTS for metric in ("p50", "p99")]


def control_cells():
    against = (("rt2-noahead", "rt2-base"), ("rt2-ahead-said", "rt2-noahead"), ("rt2-base-padded", "rt2-base"))
    return [Cell(*pair, "wake", metric, when) for pair in against for when in PASSES for metric in ("p50", "p99")]


_MONOIO = [Cell("rt2-base", "monoio-spin-op", "wake", "p99", when) for when in PASSES]
NAMED = {"Intel": _MONOIO, "AMD": [Cell("rt2-base", t, "wake", "p50", "ordinary") for t in ("tokio-ct-awake", "smol-spin")], "6975P": _MONOIO}
FAMILY = {"F": 906, "C": 48, "control": 12, "N": 6}   # as registered: a lost cell does not make a family smaller
PLANTED, POOLED_FAMILY = 2, 120


# --- the words. A cell is {host: [one ratio for each block]}, floors are {host: how far the copies are apart there, None for no result}

def dist(r):
    """How far from 1, the same for a ratio and its inverse: 1.10 and 1 / 1.10 are both 0.10."""
    return max(r, 1 / r) - 1


def called_at(n, m):
    """How many of n blocks have to agree in a family of m cells with two directions. None: not even all of them are enough."""
    return needed(n, 0.05 / m / 2)


def shown_at(n):
    """The same for "level" and "within": one side, 2.5%, not corrected."""
    return needed(n, 0.025)


def _beyond(hosts, floors, margin, m):
    """1 or -1 when enough blocks, and every host's median, are beyond the margin over or under 1, and each median is further from 1 than the copies. Else 0."""
    rs, meds = [r for x in hosts.values() for r in x], {h: median(x) for h, x in hosts.items()}
    k = called_at(len(rs), m)
    if k is None or any(dist(x) <= floors[h] for h, x in meds.items()):
        return 0
    if sum(r > margin for r in rs) >= k and all(x > margin for x in meds.values()):
        return 1
    return -1 if sum(r < 1 / margin for r in rs) >= k and all(x < 1 / margin for x in meds.values()) else 0


def _empty(hosts, floors):
    return not hosts or any(floors[h] is None or len(rs) < LEAST for h, rs in hosts.items())


def word(hosts, floors, m):
    """rt2 / rival: ahead, behind, level, cannot tell or no result."""
    if _empty(hosts, floors):
        return "no result"
    if side := _beyond(hosts, floors, MARGIN, m):
        return "behind" if side > 0 else "ahead"
    rs = [r for x in hosts.values() for r in x]
    k = shown_at(len(rs))
    level = sum(r < EVEN for r in rs) >= k and sum(r > 1 / EVEN for r in rs) >= k and all(1 / MARGIN <= median(x) <= MARGIN for x in hosts.values())
    return "level" if level and max(floors[h] for h in hosts) <= MARGIN - 1 else "cannot tell"


def changed(hosts, floors, limit, m):
    """after / before: worse, better, within, open or no result."""
    if _empty(hosts, floors):
        return "no result"
    if side := _beyond(hosts, floors, CALL, m):
        return "worse" if side > 0 else "better"
    rs = [r for x in hosts.values() for r in x]
    held = sum(r <= 1 + limit for r in rs) >= shown_at(len(rs)) and all(median(x) <= 1 + limit for x in hosts.values()) and max(floors[h] for h in hosts) <= limit
    return "within" if held else "open"


def differ(blocks):
    """Two copies on one host that the rule of F calls ahead or behind, at the count of the planted fault: they are no copies."""
    return _beyond({0: blocks}, {0: 0.0}, MARGIN, PLANTED) != 0


def seen(planted, copies):
    """One host by itself sees the planted wait in one test. planted: rt2-planted / rt2-base. copies: rt2-aa / rt2-base."""
    if min(len(planted), len(copies)) < LEAST or differ(copies):
        return False
    return _beyond({0: planted}, {0: dist(median(copies))}, CALL, PLANTED) > 0


def control(first, second, near):
    """What the wake control says of one pass and metric. first: noahead / base. second: ahead-said / noahead. near: on every host ahead-said is no
    further from noahead than noahead's own copy is."""
    if "no result" in (first, second):
        return "no result"
    if first == "within":
        return "no difference"
    if first == "better" and second == "worse":
        return "the setting"
    return "placement" if first == "better" and second == "within" and near else "open"


def with_twin(said, twin):
    """The echo: a lead counts only if the row without read_ahead has it too."""
    if said != "ahead" or twin == "ahead":
        return said
    return "no result" if twin == "no result" else "cannot tell"


def outcome(cells):
    """The word of a row from the words of its cells, over all lines of a runtime and both passes."""
    words = set(cells.values())
    if "behind" in words:
        return "behind"
    if not words or "no result" in words:
        return "no result"
    return "ahead" if words == {"ahead"} else "level" if words <= {"ahead", "level"} else "cannot tell"


# --- the p99.9 of timer1ms. A run is ((value, count), ...) in rising order. Runs are pooled by adding counts, and the unit of every draw is a whole run

def _rank(n):
    return (999 * n + 999) // 1000


def pooled_p999(runs):
    counts = collections.Counter()
    for run in runs:
        counts.update(dict(run))
    need, got = _rank(sum(counts.values())), 0
    for value in sorted(counts):
        got += counts[value]
        if got >= need:
            return value
    raise ValueError("no samples")


class Pool:
    """Runs whose pooled p99.9 is asked many times. The p99.9 of any mix lies between the lowest and the highest p99.9 of its runs, so each run is kept as its
    cumulative counts at the values between those, and its total, packed into one whole number: adding runs is adding numbers."""
    def __init__(self, runs):
        ends = [pooled_p999([r]) for r in runs]
        self.values = sorted({x for r in runs for x, _ in r if min(ends) <= x <= max(ends)})
        self.packed = [self._pack(r) for r in runs]

    def _pack(self, run):
        at, sums = [x for x, _ in run], [0]
        for _, n in run:
            sums.append(sums[-1] + n)
        return int.from_bytes(array.array("I", [*(sums[bisect.bisect_right(at, x)] for x in self.values), sums[-1]]).tobytes(), sys.byteorder)

    def p999(self, total):
        n = len(self.values)
        sums = memoryview(total.to_bytes(array.array("I").itemsize * (n + 1), sys.byteorder)).cast("I")
        return self.values[bisect.bisect_left(sums, _rank(sums[n]), 0, n)]


@functools.lru_cache(maxsize=None)
def _draws(seed, n):
    """(which n of 2n runs go to the first side, which n runs with replacement for each side), DRAWS times. The same draws for all cells with n blocks."""
    rng = random.Random(f"{seed}|{n}")
    return [rng.sample(range(2 * n), n) for _ in range(DRAWS)], [(rng.choices(range(n), k=n), rng.choices(range(n), k=n)) for _ in range(DRAWS)]


def _share(xs, q):
    """The q-quantile of a sorted list, linear between two values."""
    at = q * (len(xs) - 1)
    low = int(at)
    return xs[low] + (at - low) * (xs[min(low + 1, len(xs) - 1)] - xs[low])


_tested = {}   # {(a, b, seed): result}: many cells share a side, and some both


def pooled_test(a, b, seed):
    """(ratio of the pooled p99.9, 95% interval from drawing whole runs, p of shuffling whole runs between the sides)"""
    prepare([(a, b, seed)])
    return _tested[a, b, seed]


def prepare(jobs):
    """Makes the pooled tests that are not there yet."""
    jobs = [job for job in dict.fromkeys(jobs) if job not in _tested]
    if jobs:
        _tested.update(zip(jobs, _pooled_tests(jobs)))


def _pooled_tests(jobs, processes=None):
    """The results in the order of the jobs. Each job draws from its own seed, so the number of processes changes nothing but the time."""
    processes = processes or (max(1, (os.cpu_count() or 1) - 1) if len(jobs) >= 16 else 1)
    if processes == 1:
        return [_pooled_test(*job) for job in jobs]
    with concurrent.futures.ProcessPoolExecutor(processes) as pool:
        return list(pool.map(_pooled_test, *zip(*jobs)))


def _pooled_test(a, b, seed):
    n, pool, one_side, other_side = len(a), Pool([*a, *b]), Pool(a), Pool(b)   # a draw of the interval stays inside a side, whose own values are fewer
    runs, every = pool.packed, sum(pool.packed)
    ratio = pool.p999(sum(runs[:n])) / pool.p999(sum(runs[n:]))
    shuffles, boots = _draws(seed, n)
    gap, hits = abs(math.log(ratio)) - 1e-12, 0
    for some in shuffles:
        one = sum([runs[i] for i in some])
        hits += abs(math.log(pool.p999(one) / pool.p999(every - one))) >= gap
    spread = sorted(one_side.p999(sum([one_side.packed[i] for i in x])) / other_side.p999(sum([other_side.packed[i] for i in y])) for x, y in boots)
    return ratio, _share(spread, 0.025), _share(spread, 0.975), (hits + 1) / (DRAWS + 1)


def enough(a, b):
    """Whether two sides have the blocks and the samples of a pooled p99.9."""
    return min(len(a), len(b)) >= LEAST and min(sum(n for r in x for _, n in r) for x in (a, b)) >= SAMPLES


def pooled_word(a, b, floor, seed, family):
    """One host. a, b: the runs of the same blocks."""
    if floor is None or not enough(a, b):
        return "no result"
    ratio, lo, hi, p = pooled_test(tuple(a), tuple(b), seed)
    if p < 0.05 / family and dist(ratio) > floor:
        if ratio < 1 / MARGIN and hi < 1:
            return "ahead"
        if ratio > MARGIN and lo > 1:
            return "behind"
    return "level" if 1 / MARGIN < lo <= hi < MARGIN and 1 / MARGIN <= ratio <= MARGIN and floor <= MARGIN - 1 else "cannot tell"


# --- the score. data: {(host, pass, trial, test): {block: run}}, a run being {p50, p99, p99.9, count, sleeps for each sample, cpu in cores, hist}

def sleep_bound(name, test):
    """(least, under) sleeps for each sample, the bounds of tests/measured_thread.rs, or None. An awake trial sleeps in under a tenth of the samples, in wake
    in under half, and monoio there in under WAKE_UNDER. One that may sleep does so for at least half of the ticks; in the other tests it may have no reason to."""
    if name in AT_TIMES or (name, test) == NOT_KEPT or test == ORDER:
        return None
    if name in SLEEPERS:
        return (0.5, math.inf) if test == "timer1ms" else None
    return (0, WAKE_UNDER.get(name, 0.5) if test == "wake" else 0.1)


def valid(name, test, run):
    bound = sleep_bound(name, test)
    return bound is None or bound[0] <= run["sleeps"] < bound[1]


class Score:
    def __init__(self, data):
        self.dropped_runs = [(*k, b) for k, runs in sorted(data.items()) for b, r in sorted(runs.items()) if not valid(k[2], k[3], r)]
        self.out = set(self.dropped_runs)
        self.runs = {k: {b: r for b, r in runs.items() if (*k, b) not in self.out} for k, runs in data.items()}
        present = sorted({k[0] for k in data})
        self._floors, self._pooled, self.unstable, self.medians = {}, {}, [], {}
        plant = lambda name, test, h: self.ratios(Cell(name, "rt2-base", test, "p50", "quiet"), h)
        full = {(h, when): self._blocks(h, when) >= LEAST for h in present for when in PASSES}
        self.seen = {h: {test: full[h, "quiet"] and seen(plant("rt2-planted", test, h), plant("rt2-aa", test, h)) for test in ("wake", "timer1ms")} for h in present}
        # the hosts of spawn, timer1ms and echo64. Those of a test are given by on(): in wake, a host that does not see the planted wait there is missing too
        self.hosts = {where: {when: [h for h in hs if h in present and self.seen[h]["timer1ms"] and full[h, when]] for when in PASSES} for where, hs in SETS.items()}
        self.alone = {where: self._alone(where) for where in SETS}
        self.named = {where: {c: self._word(c, where, FAMILY["N"]) for c in cells} for where, cells in NAMED.items()}
        self.changes = {where: {c: self._changed(c, where, FAMILY["C"], ("rt2-aa",)) for c in c_cells()} for where in SETS}
        self.controls = {where: {c: self._changed(c, where, FAMILY["control"], self._copy_of(c)) for c in control_cells()} for where in SETS}
        self.control = {where: {(when, metric): self._control(where, when, metric) for when in PASSES for metric in ("p50", "p99")} for where in SETS}
        self._prepare()
        self.cells = {where: self._cells(where) for where in SETS}
        self.rows = {where: self._rows(where) for where in SETS}

    def _blocks(self, h, when):
        """The blocks of a host and pass that count for the host: all of tokio-base, tokio-aa, rt2-base and rt2-aa ran in it in every test. No word can do without them."""
        need = [self.runs.get((h, when, t, test), {}) for pair in COPIES[:2] for t in pair for test in TESTS]
        return len(set.intersection(*map(set, need)))

    def _pairs(self, cell, h):
        """The blocks of a host in which both runs of a cell are there."""
        a, b = (self.runs.get((h, cell.when, t, cell.test), {}) for t in (cell.row, cell.other))
        return [(a[i], b[i]) for i in sorted(set(a) & set(b))]

    def ratios(self, cell, h):
        few = SAMPLES if cell.metric == "p99.9" else 0
        return [x[cell.metric] / y[cell.metric] for x, y in self._pairs(cell, h) if min(x["count"], y["count"]) >= few]

    def on(self, where, when, test):
        """The hosts that are judged in one test and pass."""
        return [h for h in self.hosts[where][when] if test != "wake" or self.seen[h]["wake"]]

    def _present(self, where, when, test):
        hs = self.on(where, when, test)
        return hs if len(hs) >= FEWEST[where] else []

    def _alone(self, where):
        """{host that is lost for wake alone: {each cell of F in wake: its word on that host by itself}}, a named cell of the set at the count of N.
        Only what is behind may be printed of it, and how many cells are near that."""
        lost = {h: [when for when in PASSES if h in self.hosts[where][when]] for h in SETS[where] if h in self.seen and self.seen[h]["timer1ms"] and not self.seen[h]["wake"]}
        return {h: {c: word({h: self.ratios(c, h)}, {h: self.floor(c, h, ("tokio-aa", "rt2-aa"))}, FAMILY["N" if c in NAMED[where] else "F"])
                    for c in f_cells() if c.test == "wake" and c.when in passes} for h, passes in lost.items()}

    def behind_alone(self, where):
        """[(host, cell)]: where rt2 is behind in wake on a host that did not see the planted wait there."""
        return [(h, c) for h, cells in self.alone[where].items() for c, w in cells.items() if w == "behind"]

    def floor(self, cell, h, copies):
        """How far the copies named are apart in the cell's test, pass and metric. None when one of all the pairs of copies there has too few blocks or is called different."""
        key = h, cell.when, cell.test, cell.metric
        if key not in self._floors:
            at = {}
            for one, other in COPIES:
                if cell.test in TRIALS[one].tests:
                    c = Cell(one, other, cell.test, cell.metric, cell.when)
                    if c.test == "timer1ms" and c.metric == "p99.9":
                        a, b = self._hists(c, h)
                        at[one] = None if pooled_word(a, b, 0.0, SEEDS[0], PLANTED) in ("ahead", "behind", "no result") else dist(pooled_p999(a) / pooled_p999(b))
                    else:
                        rs = self.ratios(c, h)
                        at[one] = None if len(rs) < LEAST or differ(rs) else dist(median(rs))
            self._floors[key] = None if None in at.values() else at
        at = self._floors[key]
        return None if at is None else max(at[c] for c in copies)

    def _cell(self, cell, where, copies):
        hosts = self._present(where, cell.when, cell.test)
        return {h: self.ratios(cell, h) for h in hosts}, {h: self.floor(cell, h, copies) for h in hosts}

    def _word(self, cell, where, m):
        return word(*self._cell(cell, where, ("tokio-aa", "rt2-aa")), m)

    def _changed(self, cell, where, m, copies):
        return changed(*self._cell(cell, where, copies), LIMIT["wake" if cell.test == "wake" else cell.metric], m)

    def _hists(self, cell, h):
        both = self._pairs(cell, h)
        return tuple(x["hist"] for x, _ in both), tuple(y["hist"] for _, y in both)

    def _prepare(self):
        """The pooled tests that the cells will ask for, all at once: first those of the copies, because a cell whose copies differ needs none."""
        at = [(h, when) for where in SETS for when in PASSES for h in self._present(where, when, "timer1ms")]
        copies = [self._hists(Cell(*pair, "timer1ms", "p99.9", when), h) for h, when in at for pair in COPIES if "timer1ms" in TRIALS[pair[0]].tests]
        prepare([(a, b, SEEDS[0]) for a, b in copies if enough(a, b)])
        cells = [self._hists(c, h) for h, when in at for c in pooled_cells() if c.when == when and self.floor(c, h, ("tokio-aa", "rt2-aa")) is not None]
        prepare([(a, b, seed) for a, b in cells if enough(a, b) for seed in SEEDS])

    def _pooled_word(self, cell, h):
        if (cell, h) not in self._pooled:
            a, b = self._hists(cell, h)
            floor = self.floor(cell, h, ("tokio-aa", "rt2-aa"))
            said, again = (pooled_word(a, b, floor, seed, POOLED_FAMILY) for seed in SEEDS)
            self._pooled[cell, h] = said
            if said != again:
                self.unstable.append((cell, h, said, again))
        return self._pooled[cell, h]

    def word(self, cell, where):
        """The word of a cell of F in a set. A named cell carries the word of its own family."""
        if cell in NAMED[where]:
            return self.named[where][cell]
        if (cell.test, cell.metric) != ("timer1ms", "p99.9"):
            return self._word(cell, where, FAMILY["F"])
        words = {self._pooled_word(cell, h) for h in self._present(where, cell.when, cell.test)}
        return "no result" if not words or "no result" in words else words.pop() if len(words) == 1 else "cannot tell"

    def _cells(self, where):
        """The words of F that the rows and the printed list both read: a lead in the echo has been held against its twin."""
        said = {c: self.word(c, where) for c in f_cells() + pooled_cells()}
        return {c: with_twin(w, said[c._replace(row=TWIN[c.row])]) if c.test == "echo64" and c.row in TWIN else w for c, w in said.items()}

    @staticmethod
    def _copy_of(cell):
        return ("rt2-noahead-aa",) if cell.other == "rt2-noahead" else ("rt2-aa",)

    def _control(self, where, when, metric):
        first, second = (Cell(a, b, "wake", metric, when) for a, b in (("rt2-noahead", "rt2-base"), ("rt2-ahead-said", "rt2-noahead")))
        words = self.controls[where][first], self.controls[where][second]
        near = "no result" not in words and all(dist(median(self.ratios(second, h))) <= self.floor(second, h, ("rt2-noahead-aa",)) for h in self._present(where, when, "wake"))
        return control(*words, near)

    def _rows(self, where):
        out, said = [], self.cells[where]
        for row in OUTCOMES:
            for test in TRIALS[row].tests:
                for metric in ("p50", "p99", "p99.9"):
                    for runtime in RIVALS:
                        cells = {c: w for c, w in said.items() if (c.row, c.test, c.metric) == (row, test, metric) and c.other.split("-")[0] == runtime}
                        out.append(Row(row, test, metric, runtime, outcome(cells), cells))
        return sorted(out, key=lambda r: WORDS.index(r.word))


def score(data):
    return Score(data)


def everywhere(got, where):
    """Whether "level or ahead of every rival" may be written for a set. A loss on a host that is lost for wake alone forbids it."""
    return all(r.word in ("level", "ahead") for r in got.rows[where]) and not got.behind_alone(where)


def dropped(got):
    """Whether #229 is dropped: one of its cells is worse on the Intel hosts."""
    return any(w == "worse" for c, w in got.changes["Intel"].items() if (c.row, c.other) == CHANGES["229"])


# --- the records

def plain(text):
    """Text that may come from a file, on one line and without codes that a terminal acts on: what cannot be printed is written as repr() does."""
    return "".join(c if c.isprintable() else repr(c)[1:-1] for c in text[:400]) + ("..." if len(text) > 400 else "")


def refuse(faults):
    print("refused, no word is given:\n" + "\n".join(f"  {plain(f)}" for f in faults[:20]) + (f"\n  and {len(faults) - 20} more" if len(faults) > 20 else ""), file=sys.stderr)
    sys.exit(2)


# rows: {(host, pass or order label, trial, test, block): (index.csv, row)}. failed: such keys. failures: {(host, run): FAILED lines of status.txt}.
# cut: [(host, pass, planned runs that were never made)] of the sweeps that ended themselves
Index = collections.namedtuple("Index", "rows failed launch faults failures hosts cut")
COLUMNS = ("runtime", "settings", "p50_ns", "p99_ns", "p999_ns", "count", "host", "commit", "file", "measure_s", "bin_sha256", "seed")
FIRST_SEED = 11   # the blocks of host i are shuffled with seed 11 + i
LABELS_ALL = {**dict(LABELS), ORDER_LABEL: ORDER_LABEL}   # {label in the files: pass}
TARBALL = re.compile(r"\.(tgz|tbz2?|txz|tar|zip)(\.|$)", re.IGNORECASE)   # for one whose first bytes are damaged
# the first bytes of gzip, bzip2, xz, lzma, zstd, lz4, lzip, compress, 7z, zip (two) and rar. A plain tar has "ustar" at byte 257
PACKED = (b"\x1f\x8b", b"BZh", b"\xfd7zXZ\0", b"]\0\0", b"\x28\xb5\x2f\xfd", b"\x04\x22\x4d\x18", b"LZIP", b"\x1f\x9d", b"7z\xbc\xaf\x27\x1c", b"PK\x03\x04", b"PK\x05\x06", b"Rar!")
KNOBS = {name: json.loads(m[1]) if (m := re.search(r"ARL_KNOBS=(\{.*?\})", t.settings)) else None for name, t in TRIALS.items()}   # what a record says of its settings


def _figure(x):
    try:
        return 0 < float(x) < math.inf
    except (TypeError, ValueError):
        return False


def _lines(path, faults):
    """The lines of a text file, none when it is not there. One that cannot be read is a fault."""
    try:
        with open(path, encoding="utf-8") as fh:
            return fh.read().split("\n")
    except FileNotFoundError:
        return []
    except (OSError, UnicodeDecodeError) as e:
        faults.append(f"{path}: cannot be read: {e}")
        return []


def _csv(path, faults):
    try:
        with open(path, encoding="utf-8", newline="") as fh:
            return list(csv.DictReader(fh))
    except (OSError, UnicodeDecodeError, csv.Error) as e:
        faults.append(f"{path}: cannot be read: {e}")
        return []


def _or_refuse(get, *args):
    """What a helper of round2_verdict.py gives. Where it would end the command, this one refuses."""
    try:
        return get(*args)
    except SystemExit as e:
        refuse([str(e.code)])
    except (OSError, ValueError) as e:
        refuse([f"the folder of the run cannot be read: {e}"])


def _folders(files):
    """{index.csv: the name of its host folder}"""
    if gone := [f for f in files if not os.path.isfile(f)]:
        refuse([f"{f}: no such file" for f in gone])
    return _or_refuse(host_folders, files)


def _aside(host):
    """Where `round2_launch.sh collect` leaves a host that is not whole, and one that it did not finish."""
    return f"partial-{host}", f".staging-{host}"


def _on_disk(at, host):
    """({path: size} of every plain file under host-<i>, partial-host-<i> and .staging-host-<i> of the run, what is there and cannot be searched). It follows no link, so it ends."""
    todo, files, odd = set(), {}, []
    for f, h in at.items():
        p = os.path.dirname(os.path.abspath(f))
        while os.path.basename(p) != h:
            p = os.path.dirname(p)
        run = os.path.dirname(p)
        run = os.path.dirname(run) if os.path.basename(run) == "unpacked" else run
        todo |= {os.path.join(d, name) for d in (run, os.path.join(run, "unpacked")) for name in (host, *_aside(host))}
    todo = [d for d in todo if os.path.lexists(d)]
    while todo:
        d = todo.pop()
        try:
            if os.path.islink(d):      # the folder of the host itself
                raise OSError
            with os.scandir(d) as found:
                for e in found:
                    if e.is_dir(follow_symlinks=False):
                        todo.append(e.path)
                    elif e.is_file(follow_symlinks=False):
                        files[e.path] = e.stat(follow_symlinks=False).st_size
                    else:
                        odd.append(e.path)
        except OSError:
            odd.append(d)
    return files, sorted(odd)


def _is_packed(p):
    """Whether a file is a tarball or another archive, by its first bytes or its name. One that cannot be read is, unless it has the name of a file of the run."""
    try:
        with open(p, "rb") as fh:
            head = fh.read(262)
    except OSError:
        return not p.endswith((".json", ".csv", ".txt"))
    return head.startswith(PACKED) or head[257:] == b"ustar" or bool(TARBALL.search(os.path.basename(p)))


def _unpacked(tarball, files):
    """"" when every file of a tarball lies below one folder of the host, with its path, size and bytes, or else what is wrong."""
    try:
        with tarfile.open(tarball) as t:
            held = [(os.path.normpath(m.name), m.size if m.isreg() else -1) for m in t if not m.isdir()]
            # tarfile ends at a damaged header without an error. Behind the last file there are only zeros, and reading them has the checksum looked at
            t.fileobj.seek(t.offset)
            zeros = 0
            while part := t.fileobj.read(1 << 20):
                if part.strip(b"\0"):
                    raise tarfile.ReadError
                zeros += len(part)
            if zeros < tarfile.BLOCKSIZE:
                raise tarfile.ReadError
        tops = [p[:-len(held[0][0])] for p in files if p.endswith("/" + held[0][0])] if held else []
        tops = [top for top in tops if all(files.get(top + name) == size for name, size in held)]
        if not tops:
            return "its files are not"
        with tarfile.open(tarball) as t:
            for m in t:
                if m.isreg():
                    name, kept = os.path.normpath(m.name), t.extractfile(m).read()
                    tops = [top for top in tops if _bytes(top + name) == kept]
                    if not tops:
                        return f"holds another {name}"
    except Exception:      # a damaged archive can raise nearly anything, a RecursionError too, and none of it may pass for unpacked
        return "cannot be read to its end"
    return ""


def _bytes(p):
    try:
        with open(p, "rb") as fh:
            return fh.read()
    except OSError:
        return None


def _run(h, label, name, test, rep):
    """The key of a registered run, or None."""
    if label in LABELS_ALL and name in TRIALS and test in TRIALS[name].tests and _belongs(label, test) and re.fullmatch("[1-9][0-9]?", rep or "") and int(rep) <= BLOCKS:
        return h, LABELS_ALL[label], name, test, int(rep)


# The lines of status.txt in full, as scripts/knob_sweep.sh and finish() in scripts/round2_user_data.sh write them
WRITTEN = re.compile(r"FAILED (?P<failed>\S+)(?: \((?:stopped after [0-9.]+s|killed: over [0-9.]+s, or out of memory|another binary|unreadable json)\))?"
                     r"|STOPPED before (?P<before>\S+): it may take [0-9.]+s and [0-9]+s more, and the sweep has to end by second [0-9]+"
                     r"|STOPPED after round [0-9]{1,4}: no good run of (?P<trial>\S+) in it"
                     r"|STOPPED: cannot remove \S+/run\.out or \S+/(?P<file>[^/\s]+/[^/\s]+/[^/\s]+)\.json, which the next run would leave in its place"
                     r"|exit=[0-9]+ phase=(?:results|phase[12])")


def _written(line):
    """Whether a line of status.txt is one that the host writes, about a registered run or trial."""
    if not (m := WRITTEN.fullmatch(line)):
        return False
    if m["trial"]:
        return m["trial"] in TRIALS
    if not (run := m["failed"] or m["before"] or m["file"]):
        return True
    name, test, rep = (run.split("/") + ["", ""])[:3]
    return name in TRIALS and test in TRIALS[name].tests and run in {f"{name}/{test}/rep{b}" for b in range(1, BLOCKS + 1)}


def _status(p):
    """(the lines of a status.txt or a DONE, what is wrong with it, or ""). DONE is a line exit=<n> and then status.txt."""
    if (text := _bytes(p)) is None:
        return [], "cannot be read"
    lines = text.decode(errors="replace").split("\n")
    if not text.strip():
        return lines, "is empty"
    if not text.endswith(b"\n"):      # every line is written whole, so a last one without its end is cut off
        return lines, "is cut off inside a line"
    first = os.path.basename(p) == "DONE" and re.fullmatch("exit=[0-9]+", lines[0]) is not None
    if (odd := next((ln for ln in lines[first:-1] if not _written(ln)), None)) is not None:
        return lines, f"has a line that no script writes: {odd[:100]}"
    # the sweep ends with these three, each behind its STOPPED line
    if (code := next((m[0] for ln in lines if (m := re.match(r"exit=[678]\b", ln))), None)) and not any(ln.startswith("STOPPED") for ln in lines):
        return lines, f"has {code} and no STOPPED line"
    return lines, ""


def _marked(p):
    """The line of a marker FAILED that tells of a stop: its first one with exit=6, 7 or 8, or a whole STOPPED line. Else "". The marker has up to 40 lines of the
    log of the host as well, so nothing else in it counts."""
    lines = (_bytes(p) or b"").decode(errors="replace").split("\n")
    return lines[0] if re.match(r"exit=[678]\b", lines[0]) else next((ln for ln in lines if ln.startswith("STOPPED") and _written(ln)), "")


def _kept(h, files):
    """What is left of a host, by its files and not by its index: (runs with a record that can be read, runs with one that cannot, runs with a sound row in an
    index.csv, whether there is an index.csv, {(host, label): sound plan}, {label: a file of a pass that has no sound plan}, FAILED lines, STOPPED lines,
    {status.txt: what is wrong with it, or ""}, {DONE: the same}, {STOPPED line: a DONE that has it}, folders with an index.csv or a plan and no status.txt)."""
    there, broken, rowed, indexes, failures, stops, status = set(), set(), set(), 0, collections.Counter(), collections.Counter(), {}
    found, sound, done, told, homes = {}, collections.defaultdict(list), {}, {}, set()
    for p in sorted(files):
        at, name = p.split("/")[-4:], os.path.basename(p)
        if (m := re.fullmatch(r"rep(\d+)\.json", name)) and len(at) == 4 and (key := _run(h, *at[:3], m[1])):
            if key not in there:
                (there if record(os.path.join(p[:-len("/".join(at))], "index.csv"), {"file": "/".join(at)}) else broken).add(key)
        elif name == "index.csv":
            indexes += 1
            homes.add(os.path.dirname(p))
            rowed |= {_run(h, r.get("label"), r.get("trial"), r.get("workload"), r.get("rep")) for r in _csv(p, [])
                      if all(r.get(c) for c in COLUMNS) and all(_figure(r[c]) for c in ("p50_ns", "p99_ns", "p999_ns", "count", "measure_s"))}
        elif name == "status.txt":
            lines, status[p] = _status(p)
            failures |= collections.Counter(m[1] for ln in lines if (m := re.match(r"FAILED (\S+)", ln)))
            stops |= collections.Counter(ln for ln in lines if ln.startswith("STOPPED"))
        elif name == "DONE":
            lines, done[p] = _status(p)
            told |= {ln: p for ln in lines if ln.startswith("STOPPED")}
        elif (m := re.fullmatch(r"order-(.+)-seed[0-9]{1,9}\.txt", name)) and m[1] in LABELS_ALL:
            homes.add(os.path.dirname(p))
            found[m[1]], plan = p, [ln for ln in _lines(p, []) if ln.strip()]
            if sorted(plan) == sorted(_registered(LABELS_ALL[m[1]])) and plan not in sound[m[1]]:
                sound[m[1]].append(plan)
    plans = {(h, label): copies[0] for label, copies in sound.items() if len(copies) == 1}      # two orders for one pass: nobody knows which one was run
    bare = sorted(homes - {os.path.dirname(p) for p in status})
    return there, broken - there, rowed, indexes, plans, {label: p for label, p in found.items() if (h, label) not in plans}, failures, stops, status, done, told, bare


def _thrown_away(at, host):
    """(why a host cannot be called lost, how much of it is thrown away when it is). Its other faults play no part: a host with all its records is judged or
    refused, and never left out."""
    files, odd = _on_disk(at, host)
    if odd:
        return [f"but {odd[0]} is a link, a folder that cannot be read or no plain file, and cannot be searched: put the files themselves there, or move it away and say so in the reason"], ""
    tarballs = [p for p in sorted(files) if _is_packed(p)]
    if packed := next(((p, why) for p in tarballs if (why := _unpacked(p, files))), None):
        return [f"but {packed[0]} is there and {packed[1]}: unpack it again, into a folder of its own, or, if it cannot be unpacked, move it away and say so in the reason"], ""
    h, mine = int(host[5:]), [f for f, x in at.items() if x == host]
    there, broken, rowed, indexes, plans, damaged, failures, stops, status, done, told, bare = _kept(h, files)
    anew = "unpack its tarball again" if tarballs else "no tarball of it is here: fetch it again"
    every = {k for label in LABELS_ALL for name, t in TRIALS.items() for test in t.tests for b in range(1, BLOCKS + 1) if (k := _run(h, label, name, test, str(b)))}
    said = f"{len(there):,} of {len(every):,} records were there" + (f", and {len(broken):,} that cannot be read" if broken else "")
    if there and not indexes:
        said += "; no index.csv of it was there"
    elif there - rowed:
        said += f"; its index.csv is damaged or cut off: it has no sound row for {len(there - rowed):,} of them"
    if files and not status:
        said += "; no status.txt of it was there"
    elif bare:
        said += "; no status.txt of it was in " + plain(", ".join(re.sub(rf".*/((?:partial-|\.staging-)?{host}(?:/|$))", r"\1", d) for d in bare))
    if "is empty" in status.values():
        said += "; its status.txt is empty" if len(set(status.values())) == 1 else "; one status.txt of it is empty"
    if not done:
        said += "; no DONE of it was there"
    known = {os.path.realpath(f) for f in mine}
    aside = next((d for d in _aside(host) if any(d in p.split("/") for p in files)), None)
    why = [f"but {p} is there: give it too" for p in sorted(files) if os.path.basename(p) == "index.csv" and not {*_aside(host)} & {*p.split("/")} and os.path.realpath(p) not in known][:1]
    gone = collections.Counter(f"{name}/{test}/rep{b}" for _, _, name, test, b in every - there)
    again = "" if there <= rowed else f". For a sound index.csv, {anew}"
    again += f". A folder {aside} is read when it is named {host}" if aside else ""
    left = stops.copy()
    _, never, faults = _passes(h, plans, there, failures, left)      # it takes out the lines that it has used
    # a pass without a sound plan, unless the sweep had ended the host before it
    unknown = [damaged.get(label) or f"order-{label}-seed{FIRST_SEED + h}.txt" for label, when in LABELS_ALL.items() if (h, label) not in plans and (label in damaged or when not in {x[1] for x in never})]
    if all(n <= failures[run] for run, n in gone.items()):
        why.append(f"and no run of it is missing: {said}" + ("; status.txt has a FAILED line for each of the others" if gone else "") + again)
    elif mine and not (index := _collect(mine)).faults and set(index.rows) <= there:
        why.append("and it can be read as it is")
    elif not faults:
        why.append(f"and every run that is missing has its line in status.txt: {said}" + again)
    elif bad := next(((p, x) for p, x in status.items() if x not in ("", "is empty")), None):
        why.append(f"but {bad[0]} {bad[1]}: {anew}, or, if it is like that there too, move it away and say so in the reason")
    elif bad := next(((p, x) for p, x in done.items() if x), None):      # no tarball holds it
        why.append(f"but {bad[0]} {bad[1]}: fetch it again, or, if it is like that there too, move it away and say so in the reason")
    elif only := next((ln for ln in told if ln not in stops), None):
        why.append(f"but {told[only]} has a STOPPED line that no status.txt of it has, so the host ended itself: {only}")
    elif stops and unknown:
        why.append(f"but its status.txt has a STOPPED line, and {unknown[0]}, the plan to place it in, is missing or damaged: {anew}")
    elif over := next((ln for ln in stops if left[ln] > 0), None):
        why.append(f"but its status.txt has a STOPPED line that fits no plan of it: {over}")
    elif mark := next(((p, ln) for p in sorted(files) if os.path.basename(p) == "FAILED" and (ln := _marked(p))), None):
        why.append(f"but {mark[0]} tells of a stop, so the host ended itself: {mark[1]}")
    return why, said


def whole_launch(files, lost):
    """(the files of the hosts that are judged, {host called lost: how much of it is thrown away}). Each host that is registered or was launched is among the
    files or is called lost. lost: {host: reason}"""
    at, known = _folders(files), {f"host-{h}" for h in MODELS}
    if odd := [f"{f}: {h or 'no host folder'} is no host of this run" for f, h in at.items() if h not in known] + [f"--lost {h}: no host of this run" for h in lost if h not in known]:
        refuse(odd)
    launched, packed = _or_refuse(run_hosts, at)
    faults = [f"{x}: collected, and not unpacked" for x in packed if x.split()[0] not in lost]
    faults += [f"{h}: launched or registered, and not among the files. If it died or sent nothing, say so: --lost {h}=<reason>" for h in host_order((launched | known) - set(at.values()) - set(lost))]
    thrown = {}
    for h in lost:
        why, thrown[h] = _thrown_away(at, h)
        faults += [f"{h}: called lost, {x}" for x in why]
    if faults:
        refuse(faults)
    return [f for f, h in at.items() if h not in lost], thrown


def _belongs(label, test):
    return (test == ORDER) == (label == ORDER_LABEL)


def read_index(files, records_only=False):
    """The rows of all index.csv files. Whatever does not belong to one launch of the registered trials ends the command. With records_only it is listed in
    `faults`, every planned run without a record is in `failed`, and the CPU and the number of blocks are free."""
    index = _collect(files, records_only)
    if index.faults and not records_only:
        refuse(index.faults)
    return index


def _collect(files, records_only=False):
    at = _folders(files)
    names, faults, rows, plans, launches = LABELS_ALL, [], {}, {}, set()
    failures, stops, rowed, records = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter), set(), {}
    for f, folder in at.items():
        if folder not in {f"host-{h}" for h in MODELS}:
            faults.append(f"{f}: {folder or 'no host folder'} is no host of this run")
            continue
        h, d = int(folder[5:]), os.path.dirname(os.path.abspath(f))
        text = {name: _lines(os.path.join(d, name), faults) for name in ("env.txt", "status.txt")}
        # only the keys that name the launch: each pass adds the state of the host, with the same keys and other values
        env = {key: list(dict.fromkeys(x.strip() for x in values("\n".join(text["env.txt"]), key) if x.strip())) for key in KEYS}
        faults += [f"{folder}: its env.txt has {len(xs)} values of {key}: {', '.join(xs)}" for key, xs in env.items() if len(xs) > 1]
        launches |= set(env["run_id"])
        if not env["run_id"]:
            faults.append(f"{folder}: its env.txt does not name its launch")
        if env["host_index"] != [str(h)]:
            faults.append(f"{folder}: its env.txt has host_index={', '.join(env['host_index']) or None}")
        # one line for each pass in which the run failed. phase2 repeats the lines of phase1, so the larger count of the two stands
        failures[h] |= collections.Counter(m[1] for ln in text["status.txt"] if (m := re.match(r"FAILED (\S+)", ln)))
        stops[h] |= collections.Counter(ln for ln in text["status.txt"] if ln.startswith("STOPPED"))
        records |= {(h, os.path.relpath(p, d)): folder for p in glob.glob(os.path.join(glob.escape(d), "*", "*", "*", "rep*.json"))}
        for p in glob.glob(os.path.join(glob.escape(d), "order-*-seed*.txt")):
            m = re.fullmatch(r"order-(.+)-seed([0-9]{1,9})\.txt", os.path.basename(p))
            if not m:
                faults.append(f"{p}: no plan of this run")
                continue
            if int(m[2]) != FIRST_SEED + h and not records_only:
                faults.append(f"{p}: shuffled with seed {m[2]}, not {FIRST_SEED + h}")
            plan = [ln for ln in _lines(p, faults) if ln.strip()]
            if plans.setdefault((h, m[1]), plan) != plan:
                faults.append(f"{folder}: two plans for {m[1]}")
        for r in _csv(f, faults):
            name, test, label = r.get("trial"), r.get("workload"), r.get("label")
            at_ = f"{label}/{name}/{test}/rep{r.get('rep')}.json"
            what = f"{folder} {label} {name}/{test}/rep{r.get('rep')}"
            rowed.add((h, at_))
            if label not in names or name not in TRIALS or test not in TRIALS[name].tests or not _belongs(label, test):
                faults.append(f"{what}: not registered")
                continue
            if not re.fullmatch("[1-9][0-9]{0,3}", r.get("rep") or "") or int(r["rep"]) > BLOCKS and not records_only:
                faults.append(f"{what}: the run has blocks 1 to {BLOCKS}")
                continue
            if gone := [c for c in COLUMNS if not r.get(c)]:
                faults.append(f"{what}: no {', '.join(gone)} in its row")
                continue
            if "/".join(r["file"].split("/")[-4:]) != at_:
                faults.append(f"{what}: another file than its row: {r['file']}")
                continue
            if (r["runtime"], r["settings"]) != (TRIALS[name].runtime, TRIALS[name].settings):
                faults.append(f"{what}: another line than registered: {r['runtime']} {r['settings']}")
            if bad := [c for c in ("p50_ns", "p99_ns", "p999_ns", "count", "measure_s") if not _figure(r[c])]:
                faults.append(f"{what}: no figure in {', '.join(bad)}")
            elif float(r["measure_s"]) != SECONDS[test] and not records_only:
                faults.append(f"{what}: measured for {r['measure_s']} s, not {SECONDS[test]}")
            if MODELS[h] not in r["host"] and not records_only:
                faults.append(f"{what}: the CPU is {r['host']}, not a {MODELS[h]}")
            if r["seed"] != str(FIRST_SEED + h) and not records_only:
                faults.append(f"{what}: of seed {r['seed']}, not {FIRST_SEED + h}")
            key = h, names[label], name, test, int(r["rep"])
            if key in rows and {**rows[key][1], "file": ""} != {**r, "file": ""}:
                faults.append(f"{what}: there twice, with different entries")
            rows[key] = f, r
    if len(launches) > 1:
        faults.append(f"the hosts are of {len(launches)} launches: {', '.join(sorted(launches))}")
    faults += _builds(rows)
    faults += [f"{records[k]}: {k[1]}: a record without a row" for k in sorted(set(records) - rowed)]
    faults += [f"host-{h}: a plan for {label}, which is no pass of this run" for h, label in plans if label not in names]
    failed, cut = [], []
    for h in sorted(failures):
        got, never, more = _passes(h, plans, rows, failures[h], stops[h], records_only)
        failed += got
        cut += never
        faults += more
    return Index(rows, failed, launches.pop() if launches else "", list(dict.fromkeys(faults)), collections.Counter({(h, run): n for h, runs in failures.items() for run, n in runs.items()}), sorted(failures), cut)


def _passes(h, plans, rows, failures, stops, records_only=False):
    """(runs that failed, [(host, pass, planned runs that were never made)], faults) of the passes of one host. rows: the runs that are there."""
    failed, cut, faults, left, ended, have = [], [], [], failures.copy(), False, {k[1] for k in rows if k[0] == h}
    begun = [(h, label) in plans or when in have for label, when in LABELS_ALL.items()]
    for n, (label, when) in enumerate(LABELS_ALL.items()):
        plan = plans.get((h, label))
        if not begun[n]:
            if ended and not any(begun[n:]):      # the sweep before it ended the host
                cut.append((h, when, len(_registered(when))))
            elif not records_only:
                faults.append(f"host-{h} {label}: neither a plan nor a record of this pass, and " + ("a later pass is there" if ended else "no STOPPED line in status.txt before it"))
            continue
        got, never, more = _planned(h, label, when, plan, rows, left, stops, records_only)
        failed += got
        faults += more
        ended |= never is not None      # 0 after a stop behind the last round
        cut += [(h, when, never)] if never else []
    return failed, cut, faults


def _builds(rows):
    """Each name has one binary on a host, the binaries of the six builds differ, and each is from its registered commit."""
    faults, sha, commits = [], collections.defaultdict(set), collections.defaultdict(set)
    for (h, _, name, _, _), (_, r) in rows.items():
        sha[h, name].add(r["bin_sha256"])
        commits[name].add(r["commit"])
    for (h, name), found in sorted(sha.items()):
        if len(found) > 1:
            faults.append(f"host-{h}: {name} has more than one binary")
    for h in sorted({h for h, _ in sha}):
        of = collections.defaultdict(set)
        for (at, name), found in sha.items():
            if at == h:
                of[TRIALS[name].binary] |= found
        for path, found in sorted(of.items()):
            if len(found) > 1:
                faults.append(f"host-{h}: {path} is more than one binary")
        paths = sorted(of)
        faults += [f"host-{h}: {a} and {b} are the same binary" for i, a in enumerate(paths) for b in paths[i + 1:] if of[a] & of[b]]
    main = set()
    for name, found in sorted(commits.items()):
        if odd := [c for c in found if not re.fullmatch("[0-9a-f]{40}", c) or not c.startswith(COMMITS.get(name, ""))]:
            faults.append(f"{name}: built from {', '.join(sorted(odd))}" + (f", registered is {COMMITS[name]}" if name in COMMITS else ", which is no clean commit"))
        if name not in COMMITS:
            main |= found
    if len(main) > 1:
        faults.append(f"{TRIALS['rt2-base'].binary} is from more than one commit: {', '.join(sorted(main))}")
    return faults


def _stopped_at(line, label, runs, there):
    """The place in a plan at which a STOPPED line of scripts/knob_sweep.sh says that the pass ended, or None when the line is about another pass.
    there: for each run of the plan, whether it has a record."""
    if m := re.match(r"STOPPED after round ([0-9]{1,4}): (?:no good run of (\S+) in it$)?", line):
        n = int(m[1])
        # Behind the last round no run of this pass is missing, and the line does not name its pass. It is about this one only if the trial is planned in it and has no
        # good run in that round
        last = n == max(run[2] for run in runs) and m[2] in {run[0] for run in runs} and not any(x and (run[0], run[2]) == (m[2], n) for run, x in zip(runs, there))
        return next((i for i, run in enumerate(runs) if run[2] > n), len(runs) if last else None)
    if m := re.match(r"STOPPED before (\S+): ", line):
        run = m[1]
    elif m := re.match(rf"STOPPED: cannot remove \S+ or (?:\S+/)?{re.escape(label)}/(\S+)\.json, ", line):
        run = m[1]
    else:
        return None
    return next((i for i, (name, test, b) in enumerate(runs) if f"{name}/{test}/rep{b}" == run), None)


def _registered(when, blocks=BLOCKS):
    """{line of the plan of a pass: (trial, test, block)}"""
    return {"|".join((name, t.binary, t.runtime, t.settings, test, str(b))): (name, test, b) for name, t in TRIALS.items() for test in t.tests if _belongs(when, test) for b in range(1, blocks + 1)}


def _planned(h, label, when, plan, rows, failures, stops, records_only):
    """(runs that failed, how many were never made or None without a stop, faults) of one pass on one host, from the list that the sweep writes first. A trial that is
    not on it was never planned. Each planned run has a record or a line in failures, or comes after the place at which a line in stops ended the pass. Each
    line is for one run or one pass, and is taken out of its counter. With records_only the plan says how many blocks there are, and every planned run
    without a record is in the first list."""
    at = f"host-{h} {label}"
    if plan is None:
        return [], None, [f"{at}: no plan (order-*-seed*.txt) beside its records"]
    blocks = max((int(m[1]) for ln in plan if (m := re.search(r"\|([1-9][0-9]{0,3})$", ln))), default=BLOCKS) if records_only else BLOCKS
    want = _registered(when, blocks)
    faults = [f"{at}: planned, and not registered: {ln}" for ln in plan if ln not in want]
    if gone := sorted({want[ln][:2] for ln in set(want) - set(plan)}):
        faults.append(f"{at}: registered, and not in the plan: " + ", ".join("/".join(x) for x in gone))
    if len(set(plan)) != len(plan):
        faults.append(f"{at}: a run is planned twice")
    if faults and not records_only:
        return [], None, faults
    runs = [want[ln] for ln in dict.fromkeys(plan) if ln in want]
    there = [(h, when, *run) in rows for run in runs]
    if records_only:
        return [(h, when, *run) for run, x in zip(runs, there) if not x], None, faults
    tail = max((i for i, x in enumerate(there) if x), default=-1) + 1      # no run from here on has a record
    end, line = next(((i, ln) for ln in stops if stops[ln] > 0 and (i := _stopped_at(ln, label, runs, there)) is not None and i >= tail), (len(runs), None))
    stops[line] -= 1
    failed, gone = [run for run, x in zip(runs[:end], there) if not x], []
    for run in failed:
        key = f"{run[0]}/{run[1]}/rep{run[2]}"
        if failures[key] < 1:
            gone.append(run)
        failures[key] -= 1
    if gone:
        faults.append(f"{at}: {len(gone)} run{'s' if len(gone) > 1 else ''} with neither a record nor a failure in status.txt" + (", and no STOPPED line there for the end of the pass" if line is None and tail < len(runs) else "")
                      + ", of " + ", ".join(sorted({run[0] for run in gone})))
    return [(h, when, *run) for run in failed], None if line is None else len(runs) - end, faults


def record(f, r):
    """The record of a row, or {} when it is missing or cannot be read."""
    try:
        return raw(f, r)
    except (RecursionError, MemoryError):
        return {}


def _number(x):
    return type(x) in (int, float) and 0 <= x < 2 ** 63      # NaN is not, and a bool or a text is no number


def too_many(test, count, seconds):
    """More ticks than a run of timer1ms can hold, with room to spare. The sums of the pooled test have 32 bits."""
    return test == "timer1ms" and count > 2000 * seconds


def _wakes(d):
    """{CPU: wakes that the notifier sent from it} of a record of wake, or "missing" or "damaged". No fault of the record: these counts are only printed."""
    if "notifier_wakes_per_cpu" not in d:
        return "missing"
    got = d["notifier_wakes_per_cpu"]
    if type(got) is not dict or not all(re.fullmatch("0|[1-9][0-9]{0,3}", cpu) and type(n) is int and 0 < n < 2 ** 63 for cpu, n in got.items()):
        return "damaged"
    # each sample is one wake, and the warm-up is counted too
    return {int(cpu): n for cpu, n in got.items()} if got and sum(got.values()) >= d["count"] else "damaged"


def checked(f, r):
    """(the run of a row, or the feeds' p50 of the order cell; what is wrong with its record, or None)"""
    d, test = record(f, r), r["workload"]
    if not d:
        return None, "the record is missing or cannot be read"
    numbers = ("p50", "p99", "p999", "count", *(("order_feed_delay_p50_ns",) if test == ORDER else ("cpu_ms", "measured_thread_vcsw")), *(("max",) if test == "timer1ms" else ()))
    if gone := [k for k in ("runtime", "workload", *numbers, *(("hist_base64_v2",) if test == "timer1ms" else ())) if d.get(k) is None]:
        return None, f"the record has no {', '.join(gone)}"
    if bad := [k for k in numbers if not _number(d[k])]:
        return None, f"no figure in {', '.join(bad)} of the record"
    knobs = KNOBS[r["trial"]]
    if d.get("knobs") != knobs or json.dumps(d.get("knobs"), sort_keys=True) != json.dumps(knobs, sort_keys=True):      # as text too: 1 is not true
        return None, "the record has other settings than registered"
    odd = "the record does not agree with its row"
    if [d["runtime"], d["workload"], *(float(d[k]) for k in numbers[:4])] != [r["runtime"], test, *(float(r[k]) for k in ("p50_ns", "p99_ns", "p999_ns", "count"))]:
        return None, odd
    if test == ORDER:
        feed = float(d["order_feed_delay_p50_ns"])
        return (feed, None) if feed > 0 else (None, odd)
    seconds = float(r["measure_s"])
    run = {"p50": d["p50"], "p99": d["p99"], "p99.9": d["p999"], "count": d["count"], "sleeps": d["measured_thread_vcsw"] / d["count"], "cpu": d["cpu_ms"] / 1000 / seconds, "hist": None}
    if test == "timer1ms":
        if too_many(test, d["count"], seconds):
            return None, f"more ticks than {seconds:g} s can hold"
        try:
            run["hist"] = tuple(histogram(d["hist_base64_v2"]))
        except (TypeError, ValueError, IndexError, OverflowError, MemoryError, struct.error):
            return None, "its histogram cannot be read"
        if sum(n for _, n in run["hist"]) != d["count"] or [min(at_share(run["hist"], q), d["max"]) for q in (.5, .99, .999)] != [d["p50"], d["p99"], d["p999"]]:
            return None, odd
    if test == "wake":
        run["wakes"] = _wakes(d)
    return run, None


def _value(text, key, form):
    """What a file says of a key, in one whole line of the form that the host writes, or "missing" or "damaged"."""
    found = re.findall(rf"^{key}=([^\n]*)(\n?)", text, re.MULTILINE)
    if len(found) != 1:
        return f"damaged (there {len(found)} times)" if found else "missing"
    value, end = found[0]
    parts = re.fullmatch("([0-9]+) of ([0-9]+) .*", value)
    sound = end and re.fullmatch(form, value) and not (parts and int(parts[1]) > int(parts[2]))
    return value if sound else f"damaged ('{plain(value[:100])}')"


def _state_file(p, h, name):
    """What env.txt or tune.txt of host h says, as {key: value}. None when it is not there, {} when it cannot be read."""
    if not os.path.lexists(p):
        return None
    if not os.path.isfile(p) or (raw_ := _bytes(p)) is None:      # opening a pipe would wait for ever
        return {}
    text = raw_.decode(errors="replace")
    if name == "env.txt":
        return {"cpus_1_2_3": _value(text, "cpus_1_2_3", "free|NOT FREE")}
    said = {"tune_exit": _value(text, "tune_exit", "[0-9]{1,3}"), "idle_states_off": _value(text, "idle_states_off", "[0-9]{1,4} of [0-9]{1,4} on the pinned CPUs"),
            "idle_states_missing": _value(text, "idle_states_missing", rf"allowed for host {h} by configs/rt2/p1\.hosts")}
    # scripts/round2_host_tune.sh writes this line only for a host without idle states, and the governors behind it
    if said["idle_states_missing"] == "missing" and re.search(r"^governors=[^\n]*\n", text, re.MULTILINE):
        said["idle_states_missing"] = "not written"
    return said


def host_state(files):
    """{host: {"env.txt" or "tune.txt": what it says}}, from the folders of the index.csv files. It is only printed, and nothing in these files refuses a host here."""
    out, at = {}, _folders(files)
    for h in sorted({int(folder[5:]) for folder in at.values()}):
        out[h] = {}
        for name in ("env.txt", "tune.txt"):
            said = [s for f, folder in at.items() if folder == f"host-{h}" and (s := _state_file(os.path.join(os.path.dirname(f), name), h, name)) is not None]
            if not said:
                out[h][name] = "missing"
            elif {} in said:
                out[h][name] = "damaged: it cannot be read"
            else:      # each phase has a copy
                values_ = {key: sorted({s[key] for s in said}, key=str.lower) for key in said[0]}
                out[h][name] = "; ".join(f"{key} {xs[0] if len(xs) == 1 else 'damaged: ' + ' / '.join(xs)}" for key, xs in values_.items())
    return out


def read(files, records_only=False):
    """(the index, the runs of the four tests, {(host, trial): {block: the feeds' p50}} of the order cell). With records_only what is wrong with a record is
    added to the faults of the index."""
    index, data, feeds, faults = read_index(files, records_only), collections.defaultdict(dict), collections.defaultdict(dict), []
    for (h, label, name, test, b), (f, r) in index.rows.items():
        if records_only and not all(_figure(r[c]) for c in ("p50_ns", "p99_ns", "p999_ns", "count", "measure_s")):
            continue      # the index has that fault already
        run, why = checked(f, r)
        if why:
            faults.append(f"host-{h} {label} {name}/{test}/rep{b}: {why} ({r['file']})")
        elif label == ORDER_LABEL:
            feeds[h, name][b] = run
        else:
            data[h, label, name, test][b] = run
    if faults and not records_only:
        refuse(faults)
    index.faults.extend(faults)
    return index, dict(data), dict(feeds)


def check_records(files):
    """(what --records-only prints, whether everything is there). Nothing is compared here: no ratio and no word."""
    index, data, feeds = read(files, records_only=True)
    there = collections.defaultdict(set, {k: set(x) for k, x in data.items()} | {(h, ORDER_LABEL, name, ORDER): set(x) for (h, name), x in feeds.items()})
    copies = [Cell(*pair, test, metric, when) for pair in COPIES for when in PASSES for test in TRIALS[pair[0]].tests for metric in ("p50", "p99", "p99.9")]
    planted = [Cell("rt2-planted", "rt2-base", test, "p50", "quiet") for test in ("wake", "timer1ms")]
    order = [Cell(a, b, ORDER, "feeds' p50", ORDER_LABEL) for a, b in (("biased-at229", "biased-pre229"), ("biased-at229-aa", "biased-at229"))]
    cells = list(dict.fromkeys(f_cells() + pooled_cells() + c_cells() + control_cells() + copies + planted + order))
    L, missing, notes = ["# Records only: what is there and what is missing. Nothing is compared.", ""], list(index.faults), []
    at, lost = _folders(files), collections.defaultdict(list)
    missing += [f"{h}: launched, and not among the files" for h in host_order(_or_refuse(run_hosts, at)[0] - set(at.values()))]
    for *run, b in index.failed:
        lost[tuple(run)].append(b)
    for (h, label, name, test), bs in lost.items():
        missing.append(f"host-{h} {label} {name}/{test}: planned, and no record of block " + ", ".join(f"{b}{' (failed)' if (h, f'{name}/{test}/rep{b}') in index.failures else ''}" for b in sorted(bs)))
    for h in index.hosts:
        for label in (*PASSES, ORDER_LABEL):
            rows = [k for k in index.rows if k[:2] == (h, label)]
            here = [c for c in cells if c.when == label]
            if not rows:
                missing.append(f"host-{h} {label}: nothing of it is there, so none of its {len(here)} cells")
                continue
            gone = [c for c in here if not there[h, label, c.row, c.test] & there[h, label, c.other, c.test]]
            blocks, planned = len({k[4] for k in rows}), len(rows) + sum(x[:2] == (h, label) for x in index.failed)
            L.append(f"- host-{h} {label}: {len(rows)} of {planned} planned runs, {blocks} block{'s' if blocks > 1 else ''}, {len(here) - len(gone)} of {len(here)} cells")
            metrics = collections.defaultdict(list)
            for c in gone:
                metrics[c.row, c.other, c.test].append(c.metric)
            missing += [f"host-{h} {label}: no block for the cell {a} / {b}, {test} {', '.join(ms)}" for (a, b, test), ms in metrics.items()]
    notes += [f"{test}: measured for {s} s, not {SECONDS[test]}" for test, s in sorted({(k[3], r["measure_s"]) for k, (_, r) in index.rows.items() if _figure(r["measure_s"]) and float(r["measure_s"]) != SECONDS[k[3]]})]
    for (h, when, name, test), runs in sorted(data.items()):
        for said, bs in (("outside its sleep bound", [b for b, r in runs.items() if not valid(name, test, r)]),
                         (f"under {SAMPLES:,} samples, too few for a p99.9,", [b for b, r in runs.items() if test != "timer1ms" and r["count"] < SAMPLES])):
            if bs:
                notes.append(f"host-{h} {when} {name}/{test}: {said} in block {', '.join(map(str, sorted(bs)))}")
    L += ["", f"## Missing or wrong: {len(missing)}", "", *(f"- {plain(x)}" for x in missing)] if missing else ["", "Nothing is missing."]
    L += ["", "## There, and would not count", "", *(f"- {plain(x)}" for x in notes)] if notes else []
    return "\n".join(L), not missing


# --- the report

def _medians(got, cell, where):
    """{host: the median ratio of a cell, or that of its pooled p99.9}, worked out once."""
    if (cell, where) not in got.medians:
        hosts = got.on(where, cell.when, cell.test)
        if (cell.test, cell.metric) == ("timer1ms", "p99.9"):
            got.medians[cell, where] = {h: pooled_p999(a) / pooled_p999(b) for h in hosts for a, b in (got._hists(cell, h),) if a}
        else:
            got.medians[cell, where] = {h: median(rs) for h in hosts if (rs := got.ratios(cell, h))}
    return got.medians[cell, where]


def _show(meds):
    return " / ".join(f"{x:.3f}" for x in meds.values()) or "none"


def left_out(got, cell, where, failed):
    """How many blocks of a cell were left out on each host that has records, and why. A line is named for each block that it did not give."""
    few, hosts = SAMPLES if cell.metric == "p99.9" and cell.test != "timer1ms" else 0, []
    for h in (h for h in SETS[where] if h in got.seen):
        blocks, why = set(), collections.Counter()
        for name in (cell.row, cell.other):
            key = h, cell.when, name, cell.test
            runs = got.runs.get(key, {})
            for b in range(1, BLOCKS + 1):
                if b in runs and runs[b]["count"] >= few:
                    continue
                blocks.add(b)
                why[name, f"under {SAMPLES:,} samples" if b in runs else SLEPT[name in SLEEPERS] if (*key, b) in got.out else "failed" if (*key, b) in failed else "not run"] += 1
        if blocks:
            hosts.append(f"host-{h} {len(blocks)} ({', '.join(f'{name} {reason} {n}' for (name, reason), n in why.items())})")
    return "blocks left out: " + ", ".join(hosts) if hosts else "no block left out"


def _not_kept(got, cells, where):
    """The label of the line that is not kept awake, with its sleeps, when it is among the cells."""
    runs = [r for when in sorted({c.when for c in cells if (c.other, c.test) == NOT_KEPT}) for h in got.on(where, when, NOT_KEPT[1]) for r in got.runs.get((h, when, *NOT_KEPT), {}).values()]
    return f"; {NOT_KEPT[0]} not kept awake in {NOT_KEPT[1]}, {median(r['sleeps'] for r in runs):.3f} sleeps a sample" if runs else ""


def _cores(got, name, cell, where):
    xs = [r["cpu"] for h in got.on(where, cell.when, cell.test) for r in got.runs.get((h, cell.when, name, cell.test), {}).values()]
    return f"{median(xs):.2f}" if xs else "none"


def _why(got, r, where):
    """The lines that decide a row, or the closest one of a lead, with the medians of the hosts."""
    show = lambda c: f"{c.other} ({c.when}) {_show(_medians(got, c, where))}"
    if r.word != "ahead":
        return "; ".join(show(c) for c, w in r.cells.items() if w == r.word) + _not_kept(got, r.cells, where)
    meds = {c: max(_medians(got, c, where).values()) for c in r.cells}
    c = max(meds, key=meds.get)
    out = "closest: " + show(c)
    if r.row == "rt2-base" and any(x.other in SLEEPERS for x in r.cells):
        c = max((x for x in r.cells if x.other in SLEEPERS), key=meds.get)
        out += f"; cores {_cores(got, r.row, c, where)}, and {c.other}, which sleeps, {_cores(got, c.other, c, where)}"
    if r.runtime == "monoio" and r.test in ("spawn", "echo64"):
        out += "; over its sleeping form"
    return out + _not_kept(got, r.cells, where)


def _over(got, c, where):
    rs = [r for h in got.on(where, c.when, c.test) for r in got.ratios(c, h)]
    return f"{sum(r > 1 for r in rs)} of {len(rs)} blocks over 1"


def _wake_report(got, where):
    """What a set says of its hosts that are lost for wake alone: how many are left there, and each cell in which rt2 is behind on one of them."""
    if not got.alone[where]:
        return []
    L, behind = [f"Lost for wake alone: {', '.join(f'host-{h}' for h in got.alone[where])}."], got.behind_alone(where)
    if short := [when for when in PASSES if got._present(where, when, "timer1ms") and not got._present(where, when, "wake")]:
        L.append(f"NO RESULT in wake, in the {' and the '.join(short)} pass: too few hosts.")
        if where != "Intel" and not behind:
            L.append("wake was not measured on AMD." if where == "AMD" else "In wake the loss on shared machines stays the only evidence.")
    if where == "Intel" and any(len(got.on(where, when, "wake")) == 2 for when in PASSES):
        L.append("In wake two machines, not three.")
    L += ["", "### Behind in wake, on a host that did not see the planted wait", ""]
    for h, c in behind:
        rs = got.ratios(c, h)
        L.append(f"- host-{h}, {c.when} pass: {c.row} / {c.other}, {c.test} {c.metric}: behind, on a host that did not see the planted wait ({median(rs):.3f}; {sum(r > MARGIN for r in rs)} of {len(rs)} blocks over {MARGIN})")
    L += ["", "While a line stands here, that rt2 is level or ahead of every rival may not be written for this set."] if behind else ["No cell."]
    for h, cells in got.alone[where].items():
        near = sum(w != "behind" and median(got.ratios(c, h) or [1.0]) > MARGIN for c, w in cells.items())
        L.append(f"host-{h}, cells with a median more than 5% higher for rt2 that are not called behind: {near} of {len(cells)}. This is a count and no word.")
        if none := sum(w == "no result" for w in cells.values()):
            L.append(f"host-{h}: {none} of its {len(cells)} cells have no result, so a loss there would not be seen.")
    return L


def _set_report(got, where, failed):
    rows, count = got.rows[where], collections.Counter(r.word for r in got.rows[where])
    out = lambda c: left_out(got, c, where, failed)
    L = [f"## {where}", "", "; ".join(f"{when} pass: " + (", ".join(f"host-{h}" for h in got.hosts[where][when]) or "no host") for when in PASSES) + "."]
    if short := [when for when in PASSES if not got._present(where, when, "timer1ms")]:
        L.append(f"NO RESULT in the {' and the '.join(short)} pass: too few hosts." + ({"AMD": " Not measured on AMD.", "6975P": " The loss on shared machines stays the only evidence."}.get(where, "")))
    elif where == "Intel" and any(len(got.hosts[where][when]) == 2 for when in PASSES):
        L.append("Two machines, not three.")
    if len(SETS[where]) == 1:
        L.append("One machine: with 16 blocks, a cell against a rival is ahead or behind only when all 16 agree, and a named test when 14 do. The pooled p99.9 has its own test.")
    L += _wake_report(got, where)
    may = "may be written" if everywhere(got, where) else "may not be written"
    L += ["", f"{', '.join(f'{count[w]} {w}' for w in WORDS)}. That rt2 is level or ahead of every rival {may} for this set. P1 covers spawn, wake, timer1ms and echo64, and the order cell.", "",
          "| rt2 | test | metric | runtime | word | lines, with rt2 / rival on each host |", "|---|---|---|---|---|---|"]
    L += [f"| {r.row} | {r.test} | {r.metric} | {r.runtime} | {r.word} | {_why(got, r, where)} |" for r in rows]
    L += ["", "### Named tests", ""] + [f"- {c.row} over {c.other}, {c.test} {c.metric}, {c.when} pass: {w} ({_show(_medians(got, c, where))}; {out(c)})" for c, w in got.named[where].items()]
    L += ["", "### Before and after", ""]
    first = {"worse": 0, "open": 1, "no result": 2}
    L += [f"- {c.row} / {c.other}, {c.test} {c.metric}, {c.when} pass: {w} ({_show(_medians(got, c, where))}; {_over(got, c, where)}; {out(c)})" for c, w in sorted(got.changes[where].items(), key=lambda x: first.get(x[1], 3))]
    L += ["", "### The wake control", ""]
    for (when, metric), says in got.control[where].items():
        L.append(f"- {metric}, {when} pass: {says}. " + "; ".join(f"{c.row} / {c.other} {w} ({_show(_medians(got, c, where))}; {out(c)})" for c, w in got.controls[where].items() if (c.when, c.metric) == (when, metric)))
        if says == "placement":
            size = min(dist(x) for x in _medians(got, Cell("rt2-noahead", "rt2-base", "wake", metric, when), where).values())
            under = [c for c in got.cells[where] if (c.test, c.metric, c.when) == ("wake", metric, when) and (m := _medians(got, c, where)) and max(map(dist, m.values())) < size]
            L.append(f"  The knob string alone can do as much as these pairs show: {', '.join(f'{c.row} over {c.other}' for c in under) or 'none'}.")
    L += ["", "### Every cell against the rivals", ""]
    L += [f"- {c.row} / {c.other}, {c.test} {c.metric}, {c.when} pass: {w} ({_show(_medians(got, c, where))}; {out(c)}){_not_kept(got, [c], where)}" for c, w in sorted(got.cells[where].items(), key=lambda x: WORDS.index(x[1]))]
    return L + [""]


def _printed(got, feeds):
    """What has no word."""
    L = ["## Printed without a word", ""]
    for title, a, b, metrics, tests in (("One runtime source in two binaries", "rt2-at229", "rt2-base", ("p50", "p99"), TESTS), *((f"p99.9 of #{n}", *pair, ("p99.9",), TESTS) for n, pair in CHANGES.items())):
        L += [f"- {title}, {a} / {b}, {test} {metric}, {when} pass, {where}: {_show(_medians(got, c, where))}" for where in SETS for when in PASSES for test in tests for metric in metrics
              if (c := Cell(a, b, test, metric, when)) and _medians(got, c, where)]
    hosts = sorted(got.seen)
    for when in PASSES:
        for test in TESTS:
            for metric in ("p50", "p99"):
                L.append(f"- rt2-base in ns by host, {test} {metric}, {when} pass: " + (", ".join(f"host-{h} {median(r[metric] for r in runs.values()):.0f}" for h in hosts if (runs := got.runs.get((h, when, "rt2-base", test)))) or "none"))
    for h in sorted({h for h, _ in feeds}):
        runs = {name: feeds.get((h, name), {}) for name in ("biased-pre229", "biased-at229", "biased-at229-aa")}
        for a, b in (("biased-at229", "biased-pre229"), ("biased-at229-aa", "biased-at229")):
            if rs := [runs[a][i] / runs[b][i] for i in sorted(set(runs[a]) & set(runs[b]))]:
                L.append(f"- feeds' p50 in {ORDER}, {a} / {b}, host-{h}: {median(rs):.3f}, {sum(r > 1 for r in rs)} of {len(rs)} blocks over 1")
    for name, t in TRIALS.items():
        for test in t.tests:
            of = [f"{where} {when} {median(r['cpu'] for r in runs):.2f} cores, {median(r['sleeps'] for r in runs):.3f} sleeps a sample" for where, hs in SETS.items() for when in PASSES
                  if (runs := [r for h in hs for r in got.runs.get((h, when, name, test), {}).values()])]
            if of:
                L.append(f"- {name}, {test}: " + "; ".join(of))
    return L + [""]


def _shares(counts):
    """The share of each CPU in the wakes of several runs, all added up."""
    wakes = collections.Counter()
    for x in counts:
        wakes.update(x)
    every = sum(wakes.values())
    show = lambda n: "under 0.1%" if n < 0.0005 * every else "over 99.9%" if 0.9995 * every < n < every else f"{100 * n / every:.1f}%"
    return ", ".join(f"CPU {cpu} {show(n)}" for cpu, n in sorted(wakes.items()))


def _wake_cpus(name, runs):
    """What the runs of one line of wake that count, {block: run}, say of the CPUs of the notifier."""
    if not runs:
        return "none of its runs counts"
    none = "not recorded" if name in COMMITS else "missing"      # the five builds of an earlier commit are from before the count
    said = {b: none if (x := r.get("wakes", "missing")) == "missing" else x for b, r in sorted(runs.items())}
    counts = [x for x in said.values() if isinstance(x, dict)]
    if not counts and len(set(said.values())) == 1:
        return next(iter(said.values()))
    odd = "".join(f"; {word_} in block {', '.join(map(str, bs))}" for word_ in ("damaged", none) if (bs := [b for b, x in said.items() if x == word_]))
    return (_shares(counts) or "no shares") + f" ({len(counts)} of {len(runs)} runs{odd})"


def _state(got, state):
    """Facts to read beside the figures. No word is made from them."""
    L = ["## Where the notifier of wake ran, and the state of the hosts", "",
         "The share of the wakes sent from each CPU, over the runs that count, warm-up included. A build from before the count has none: not recorded.", ""]
    L += [f"- host-{h}, {when} pass, {name}: {_wake_cpus(name, got.runs[h, when, name, 'wake'])}" for h in sorted(got.seen) for when in PASSES for name in TRIALS if (h, when, name, "wake") in got.runs]
    if state:
        L += ["", "CPUs 1, 2 and 3 in the quiet pass, and what its tuning left. idle_states_missing is written only for a host that shows no idle states.", ""]
        L += [f"- host-{h}, {name}: {said}" for h, files in state.items() for name, said in files.items()]
    return L + [""]


def report(got, feeds=None, failed=(), lost=None, cut=(), thrown=None, state=None):
    L = ["# P1: rt2 against five runtimes, and three changes before and after", "",
         "One build of rt2 was measured. A change to the harness alone moved rt2 by up to 4.6% in one run on shared machines and not in a later one, so a word that rests on a gap of about that size is about this build.", ""]
    for h, model in MODELS.items():
        L.append(f"- host-{h}, {model}: " + (f"CALLED LOST, nothing of it is used: {lost[f'host-{h}']}" if f"host-{h}" in (lost or {}) else "no records" if h not in got.seen else
                                              "LOST: it does not see the planted wait in timer1ms, or has too few blocks in the quiet pass" if not got.seen[h]["timer1ms"] else
                                              "sees the planted wait" if got.seen[h]["wake"] else "LOST FOR wake ALONE: it sees the planted wait in timer1ms and not in wake"))
        if f"host-{h}" in (thrown or {}):
            L.append(f"  - when it was called lost, {thrown[f'host-{h}']}")
    L += [f"- host-{h} {when}: the sweep ended itself, and {n} planned runs were never made" for h, when, n in cut]
    L += [f"- left out, failed: host-{h} {when} {name}/{test}, block {b}" for h, when, name, test, b in failed]
    blocks = collections.defaultdict(list)
    for *run, b in got.dropped_runs:
        blocks[tuple(run)].append(b)
    L += [f"- left out: host-{h} {when} {name}/{test}, {SLEPT[name in SLEEPERS]}: block {', '.join(map(str, bs))}" for (h, when, name, test), bs in blocks.items()] + [""]
    for where in SETS:
        L += _set_report(got, where, set(failed))
    ours = collections.Counter(w for c, w in got.changes["Intel"].items() if (c.row, c.other) == CHANGES["229"])
    none, all_ = ours["no result"], sum(ours.values())
    said = ("DROPPED: a cell is worse on the Intel hosts." if dropped(got) else f"Not judged: none of its {all_} cells has a result on the Intel hosts." if none == all_ else
            f"Not dropped: no cell that has a result is worse on the Intel hosts, and {none} of {all_} have none." if none else "Not dropped: no cell is worse on the Intel hosts.")
    L += ["## What #229 does", "", said + f" Its 16 cells there: {', '.join(f'{n} {w}' for w, n in sorted(ours.items()))}.", ""]
    L += ["## The second seed", ""] + ([f"- {c.row} / {c.other}, timer1ms p99.9, {c.when} pass, host-{h}: {a}, and {b} with seed {SEEDS[1]}. The first stands." for c, h, a, b in got.unstable] or ["No word of the pooled p99.9 differs."]) + [""]
    return "\n".join(L + _printed(got, feeds or {}) + _state(got, state))


def main(args):
    records_only, files, said, rest = "--records-only" in args, [], [], iter(a for a in args if a != "--records-only")
    for a in rest:
        if a == "--lost":
            said.append(re.fullmatch(r"(host-[0-9]+)=\s*(\S.*)", next(rest, "")))
        else:
            files.append(a)
    if not files or None in said or records_only and said or any(a.startswith("-") for a in files):
        print(__doc__, file=sys.stderr)
        return 2
    if records_only:
        text, complete = check_records(files)
        print(text)
        return 0 if complete else 2
    lost = {m[1]: plain(m[2]) for m in said}
    if len(lost) < len(said):
        refuse([f"--lost {h}: called lost twice" for h, n in collections.Counter(m[1] for m in said).items() if n > 1])
    judged, thrown = whole_launch(files, lost)
    index, data, feeds = read(judged)
    print(report(score(data), feeds, index.failed, lost, index.cut, thrown, host_state(judged)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

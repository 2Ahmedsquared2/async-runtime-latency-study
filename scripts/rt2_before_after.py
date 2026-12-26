#!/usr/bin/env python3
"""Two versions of rt2, before and after its fixes, timed on the same hosts: is the new one slower?

Usage: rt2_before_after.py [--rehearsal] LATENCY_RUN TPUT_RUN                                   A24
       rt2_before_after.py [--rehearsal] --amendment A27 --first ANSWER WAKE_RUN                A27, before anything else is launched
       rt2_before_after.py [--rehearsal] --amendment A27 WAKE_RUN OTHER_LATENCY_RUN TPUT_RUN    A27, the whole round
A24 (the default) and A27 are two runs of the same round: other commits, and in A27 24 repeats of wake, in a launch of its own. The rules are the
same. --first judges that launch as the whole round will, corrected for the same 71 cells, and writes ANSWER, a new file that round2_launch.sh asks
for: "go on", or "stop" when the round is decided (over a limit, or a cell or the data without a result). Going on says nothing about the version.
Each is the folder of a collected run (round2_launch.sh collect), with host-<i>/DONE and host-<i>/phase2.tgz (latency) or phase1.tgz
(throughput). The archives are read as they are; nothing is unpacked to disk.

First the data is checked. Any fault there (a version, host, repeat or point that is missing, a short measurement, a record of another
commit, binary or setting, versions that were not mixed on a host) ends in NO RESULT, and no figure is printed.
Then, for each cell: the runs of a repeat are paired, because they ran close together; the figure is the median of after / before, for each
host and over all hosts, with its 95% bootstrap interval (resampled within hosts) and the same interval corrected for all cells of the stage
that can be called a slowdown (Bonferroni: 71 and 18). For the peak (mst1ms) lower is slower; for all others higher is slower.
A slowdown is a cell where all of these hold: over 2%, the corrected interval excludes 1, larger than the difference of the A/A twin
where there is one, and every host on the same side. "faster" is the same the other way round.
Four cells are too noisy to show that there is no slowdown (ONE_WAY). They count when the rule calls them a slowdown; otherwise they are "not
judged", and their twin takes no result away.
"could see": the smallest slowdown that this rule finds four times in five, from the spread of this run; never under 2%.
"left open": the largest slowdown that the corrected interval does not exclude. Times are kept in whole steps (1 ns up to 2047 ns), so it is one
step more than the interval says, and "could see" is a whole number of steps.

The last line is NO SLOWDOWN, SLOWDOWN <cells> or NO RESULT <why>. Unless nothing may be published it gives the figures of the cells that were
not judged. Exit code: 0 for the first two, 1 for NO RESULT, 2 for a wrong call. With --first: GO ON (0), or STOP and the line that ends the round
(3 over a limit, 1 without a result).
--rehearsal takes any number of hosts and repeats and any measuring time, and "-" for a launch that was not run. It is never a result."""
import argparse, collections, csv, functools, gzip, io, json, math, os, re, statistics, sys, tarfile, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from round2_verdict import LATE_NS, no_result, number
from tput_verdict import NEVER, check_record, reread

# What the registration page names: the two commits, the tests of the latency stage with other repeats than its 12, and the tests of each of its launches.
Round = collections.namedtuple("Round", "commits more launches")
AMENDMENTS = {
    "A24": Round({"before": "8c8cde509d3de4ac7f505274a06b114e4f01c8b9", "after": "1f58bf1f477089da2b80eb07c912f00220896111"}, {},
                 (("spawn", "wake", "timer1ms", "echo64", "t2o-steady", "t2o-burst"),)),
    # the same two as in scripts/before_after_build.sh and in the table of A27
    "A27": Round({"before": "8c8cde509d3de4ac7f505274a06b114e4f01c8b9", "after": "651e47476fb3d801a3ea7bbe63f6edbe854849d1"}, {"wake": 24},
                 (("wake",), ("spawn", "timer1ms", "echo64", "t2o-steady", "t2o-burst")))}
DIRECT, EPOLL, PARK = {"pin_core": 3}, {"pin_core": 3, "direct_sockets": 0}, {"idle": "park", "pin_core": 3}
TWIN = {"direct": ("after-direct-aa", "after-direct")}   # one binary twice: what two equal versions differ by in this run
PASSES = ("aws-unpinned", "aws-pinned")                  # the ordinary pass, and the quiet one after the reboot
MEASURE_S = {"spawn": 10, "wake": 10, "timer1ms": 30, "echo64": 10, "t2o-steady": 10, "t2o-burst": 10}
MIN_COUNT = 1000                                         # fewer samples have no p99
POINT_MS = 4000                                          # how long a point of the throughput stage is measured, after half a second of warm-up
COMMON = ("idle", "ladder1", "ladder2", "ladder3")       # points at a rate that is the same for both versions
SHARE = "no verdict: its rate is a share of each run's own peak, so the versions get different loads"
UNSCORED = {**dict.fromkeys(("c25", "c50", "c75", "c90", "burst"), SHARE), "ladder4": "no verdict: too close to the peak, the spread is too large"}
NOISY = {("aws-unpinned", "t2o-steady", "p99", "park"): "no verdict: the spread between runs is about as large as the figure"}
# Judged for a slowdown only: a large one is found here, one near the limits is not (A24, point 4, has the shares).
ONE_WAY = {("aws-unpinned", "wake", *k): "not judged: " + why for k, why in {
    ("p50", "direct"): "in A22 8 of 90 runs were near 190 ns and the others at 733 to 935 ns, so a slowdown near 5% is not found",
    ("p99", "direct"): "in A22 the runs were spread by 25%, so a slowdown near 10% is not found, and the two copies can be over 5% apart",
    ("p50", "epoll"): "not measured in A22 in this pass, taken to be as noisy as direct; it has no second copy",
    ("p99", "epoll"): "not measured in A22 in this pass, taken to be as noisy as direct (25%); it has no second copy"}.items()}
Stage = collections.namedtuple("Stage", "name archive hosts reps trials pairs tests")
LATENCY = Stage("latency", "phase2.tgz", 3, 12, {"before-direct": DIRECT, "after-direct": DIRECT, "after-direct-aa": DIRECT, "before-epoll": EPOLL,
                "after-epoll": EPOLL, "before-park": PARK, "after-park": PARK}, ("direct", "epoll", "park"), tuple(MEASURE_S))
TPUT = Stage("throughput", "phase1.tgz", 2, 20, {"before-spin": DIRECT, "after-spin": DIRECT, "before-park": PARK, "after-park": PARK}, ("spin", "park"), ("echo64r",))
MIXED = (0.2, 0.8)         # before has to be the first of its pair in this share of the pairs of a host
LATENCY_CELLS = len(PASSES) * len(LATENCY.tests) * 2 * len(LATENCY.pairs) - len(NOISY)   # 71, also when one launch of the stage is judged alone
MIXED_PAIRS = 20           # with fewer, a good shuffle misses that share too often; only a rehearsal has so few, the stages have 216 (A27: 72 and 180) and 40
FLOOR = 0.02               # two copies of one binary differed by about this much in earlier runs
TWIN_LIMIT = 1.05
STOP = {"p50": 0.05, "mst1ms": 0.05, "p99": 0.10}   # above it the new version is not published
ALPHA, POWER = 0.05, 0.80


class Unreadable(Exception):
    pass


# --- reading and checking

def archive(path):
    """The files of an archive as {path under results/<round>/: bytes}, in memory."""
    try:
        with open(path, "rb") as f:
            data = gzip.decompress(f.read())   # to the end of the stream, which checks its checksum
        out, rounds = {}, set()
        with tarfile.open(fileobj=io.BytesIO(data)) as t:
            for m in t:
                parts = m.name.split("/")
                if m.isreg() and parts[0] == "results" and len(parts) > 2:
                    rounds.add(parts[1])
                    out["/".join(parts[2:])] = t.extractfile(m).read()
    except (OSError, EOFError, zlib.error, tarfile.TarError) as e:
        raise Unreadable(f"{os.path.basename(path)} cannot be read: {type(e).__name__}") from e
    if len(rounds) != 1:
        raise Unreadable(f"{os.path.basename(path)} holds {len(rounds)} result folders, not 1")
    return out


def text(files, name):
    if name not in files:
        raise Unreadable(f"{name} is missing")
    return files[name].decode()


def plain(message):
    """A message may quote a record: whatever is not a plain printable character is written as its escape."""
    return "".join(c if " " <= c <= "~" else ascii(c)[1:-1] for c in message)


def same(x):
    return json.dumps(x, sort_keys=True)   # as text: 1 and true are not the same setting


def settings(line):
    """ENV=VAL;ENV2=VAL2 in a form that can be compared."""
    out = dict(kv.split("=", 1) for kv in line.split(";") if kv)
    return {k: same(json.loads(v)) if k == "ARL_KNOBS" else v for k, v in out.items()}


def binaries(files, commits):
    """{version: (path, sha256)} from the lines path|commit|sha256 that the build wrote."""
    lines = [ln.split("|") for ln in text(files, "binaries.txt").splitlines() if ln]
    if len(lines) != 2 or any(len(x) != 3 for x in lines) or {x[1] for x in lines} != set(commits.values()):
        raise Unreadable("binaries.txt does not name the two registered commits, once each")
    got = {v: next((p, sha) for p, commit, sha in lines if commit == c) for v, c in commits.items()}
    if not all(re.fullmatch("[0-9a-f]{64}", sha) for _, sha in got.values()):
        raise Unreadable("binaries.txt has a line without a sha256")
    if got["before"][1] == got["after"][1] or got["before"][0] == got["after"][0]:
        raise Unreadable("before and after are the same binary")
    return got


def check_origin(at, trial, commit, sha, commits, built, say):
    version = trial.split("-")[0]
    if commit != commits[version]:
        say(f"{at}: {trial}: a record of commit {commit or 'unknown'}, not of {commits[version]}")
    if sha != built[version][1]:
        say(f"{at}: {trial}: a record of another binary than the one built for {version}")


def check_order(at, stage, reps, lines, ran, built, say):
    """ran: (trial, test, repeat) of each row, in the order of the file. Every run once, in the shuffled order, repeat after repeat, versions mixed.
    reps: how many repeats each test has."""
    extra = {} if stage is TPUT else {"ARL_T2O_CPU": "2"}
    order = []
    for ln in lines:
        trial, path, runtime, env, test, rep = ln.split("|")
        order.append((trial, test, int(rep)))
        if trial in stage.trials and (runtime != "rt2" or settings(env) != {"ARL_KNOBS": same(stage.trials[trial]), **extra}):
            say(f"{at}: {trial}: the order file has other settings than registered")
        if trial in stage.trials and path != built[trial.split("-")[0]][0]:
            say(f"{at}: {trial}: the order file names another binary, {path}")
    want = {(t, w, r) for t in stage.trials for w in stage.tests for r in range(1, reps[w] + 1)}
    for t in stage.trials:
        if not any(x[0] == t for x in ran):
            say(f"{at}: no run of {t}")
    if gone := want - set(ran):
        say(f"{at}: {len(gone)} of {len(want)} runs missing")
    if more := set(ran) - want:
        say(f"{at}: {len(more)} runs that are not registered, such as {'/'.join(map(str, min(more)))}")
    if len(set(ran)) != len(ran):
        say(f"{at}: a run is there more than once")
    if ran != order:
        say(f"{at}: the rows are in another order than the order file")
    if [r for *_, r in ran] != sorted(r for *_, r in ran):
        say(f"{at}: the repeats were not run as blocks")
    place = {x: n for n, x in enumerate(ran)}
    pairs = [(r, place[f"before-{p}", w, r] < place[f"after-{p}", w, r]) for p in stage.pairs for w in stage.tests for r in range(1, reps[w] + 1)
             if (f"before-{p}", w, r) in place and (f"after-{p}", w, r) in place]
    # only wake of A27 has repeats after those of its stage: all of them one way round would leave the share of the whole within the limits
    for where, some in (("", pairs), (f" in the repeats after {stage.reps}", [x for x in pairs if x[0] > stage.reps])):
        share = sum(first for _, first in some) / len(some) if some else 0
        if len(some) >= MIXED_PAIRS and not MIXED[0] <= share <= MIXED[1]:
            say(f"{at}: the versions were not mixed{where}: before ran first in {share:.0%} of the pairs")


def positive(x):
    x = float(x)
    if not (x > 0 and math.isfinite(x)):
        raise ValueError(f"{x} is not a time or a rate")
    return x


def latency_host(stage, at, i, files, reps, commits, built, rehearsal, say):
    """{(pass, trial, test): {repeat: (p50, p99, how late the ticks were sent)}}"""
    rows = list(csv.DictReader(io.StringIO(text(files, "index.csv"))))
    out = collections.defaultdict(dict)
    if other := {r["label"] for r in rows} - set(PASSES):
        say(f"{at}: rows of an unknown pass, {', '.join(sorted(other))}")
    for label in PASSES:
        here, mine = f"{at} {label}", [r for r in rows if r["label"] == label]
        check_order(here, stage, reps, text(files, f"order-{label}-seed{i + 1}.txt").splitlines(), [(r["trial"], r["workload"], int(r["rep"])) for r in mine], built, say)
        for r in mine:
            trial, test, rep = r["trial"], r["workload"], int(r["rep"])
            if trial not in stage.trials or test not in stage.tests:
                continue   # named by check_order
            check_origin(here, trial, r["commit"], r["bin_sha256"], commits, built, say)
            if r["seed"] != str(i + 1):
                say(f"{here}: rows of seed {r['seed']}, not {i + 1}")
            if r["runtime"] != "rt2" or settings(r["settings"]) != {"ARL_KNOBS": same(LATENCY.trials[trial]), "ARL_T2O_CPU": "2"}:
                say(f"{here}: {trial}: other settings than registered")
            if not rehearsal and float(r["measure_s"]) != MEASURE_S[test]:
                say(f"{here}: {test} measured for {r['measure_s']} s, not {MEASURE_S[test]}")
            if not rehearsal and int(r["count"]) < MIN_COUNT:
                say(f"{here}: {trial}/{test}: a run of {r['count']} samples, under {MIN_COUNT}")
            name = f"{label}/{trial}/{test}/rep{rep}.json"
            raw = json.loads(files.get(name, b"null")) or {}
            if [raw.get(k) for k in ("runtime", "workload", "p50", "p99", "count")] != ["rt2", test, *(int(r[k]) for k in ("p50_ns", "p99_ns", "count"))] or \
                    same(raw.get("knobs")) != same(LATENCY.trials[trial]):
                say(f"{here}: {trial}/{test}: a raw record is missing or does not agree with its row")
            out[label, trial, test][rep] = positive(r["p50_ns"]), positive(r["p99_ns"]), number(raw, "t2o_send_lag_p99_ns")
    return out


def tput_host(stage, at, i, files, reps, commits, built, rehearsal, say):
    """{trial: {repeat: record}}, with the points as {name: point}"""
    rows = [json.loads(ln) for ln in text(files, f"host-{i}.jsonl").splitlines() if ln.strip()]
    out = collections.defaultdict(dict)
    for r in rows:
        check_record(r)
        if type(r.get("rep")) is not int:
            raise ValueError("a record without its repeat")
    check_order(at, TPUT, reps, text(files, f"order-tput-seed{i + 1}.txt").splitlines(), [(r["trial"], r["workload"], r["rep"]) for r in rows], built, say)
    for r in rows:
        trial = r["trial"]
        if trial not in TPUT.trials:
            continue   # named by check_order
        check_origin(at, trial, r.get("commit"), r.get("bin_sha256"), commits, built, say)
        if r["runtime"] != "rt2" or same(r.get("knobs")) != same(TPUT.trials[trial]):
            say(f"{at}: {trial}: other settings than registered")
        if not r["steps"]:
            say(f"{at}: {trial}: a search with no steps")
        elif r["mst1ms"] and not any(s["passed"] and s["offered_rate"] == r["mst1ms"] for s in r["steps"]):
            say(f"{at}: {trial}: its peak is not the rate of a step that passed")
        reread(r)   # rule A18: which late sends were the server's doing
        r["points"] = {p["name"]: p for p in r["points"]}
        for name in (*COMMON, *UNSCORED):
            if name not in r["points"]:
                say(f"{at}: {trial}: no point {name}")
            else:
                positive(r["points"][name]["p50"]), positive(r["points"][name]["p99"])
        for p in (r["points"][name] for name in COMMON if name in r["points"] and not rehearsal):
            if (p.get("wall_ms") or 0) < POINT_MS:
                say(f"{at}: {trial}: {p['name']} was measured for {p.get('wall_ms')} ms, under {POINT_MS}")
            if (p.get("echoes") or 0) < MIN_COUNT and max(p["p50"], p["p99"]) < NEVER:
                say(f"{at}: {trial}: {p['name']} has {p.get('echoes')} echoes, under {MIN_COUNT}")
        out[trial][r["rep"]] = r
    return out


def repeats(stage, more, order):
    """{test: how many repeats it has}: the registered numbers, or in a rehearsal (order: the lines of its order file) what was planned there."""
    most = {False: stage.reps, True: 0}
    if order is not None:
        planned = [ln.split("|")[4:6] for ln in order]
        most = {own: max((int(rep) for test, rep in planned if (test in more) == own), default=0) for own in (False, True)}
    return {w: (more[w] if order is None else most[True]) if w in more else most[False] for w in stage.tests}


def read_stage(stage, run, rehearsal, amendment, say):
    """(the data of every host of a run, each checked; the run id; the checkout), "unknown" for one that the hosts do not agree on. What is wrong goes to say()."""
    commits, more, _ = AMENDMENTS[amendment]
    try:
        found = sorted((d for d in os.listdir(run) if re.fullmatch("host-[0-9]+", d)), key=lambda d: int(d[5:]))
    except OSError as e:
        say(f"{stage.name}: the folder of the run cannot be read: {e.strerror}")
        return [], "unknown", "unknown"
    hosts, checkouts, launches = [], set(), set()
    if not found or not rehearsal and len(found) != stage.hosts:
        say(f"{stage.name}: {len(found)} hosts, not {stage.hosts}")
    if found != [f"host-{i}" for i in range(len(found))]:
        say(f"{stage.name}: a host is missing between {found[0]} and {found[-1]}")
    for d in found:
        i, at = int(d[5:]), f"{stage.name} {d}"
        try:
            with open(os.path.join(run, d, "DONE")) as f:
                done = f.read().splitlines()
            files = archive(os.path.join(run, d, stage.archive))
            if done[:1] != ["exit=0"]:
                say(f"{at}: the host ended with {done[0] if done else 'an empty DONE'}")
            for ln in dict.fromkeys(done + text(files, "status.txt").splitlines()):
                if ln.startswith("FAILED"):
                    say(f"{at}: {ln}")
            env = dict(ln.split("=", 1) for ln in text(files, "env.txt").splitlines() if "=" in ln)
            checkouts.add(env.get("sha"))
            launches.add(env.get("run_id"))
            if amendment != "A24" and not env.get("run_id"):   # the hosts of A24 did not write it
                say(f"{at}: its env.txt does not name its launch")
            if env.get("host_index") != str(i):
                say(f"{at}: its env.txt says host_index={env.get('host_index')}")
            tag = "tput" if stage is TPUT else PASSES[0]
            if f"order-{tag}-seed{i + 1}.txt" not in files:
                raise Unreadable(f"no order file of seed {i + 1}")
            reps = repeats(stage, more, text(files, f"order-{tag}-seed{i + 1}.txt").splitlines() if rehearsal else None)
            hosts.append((tput_host if stage is TPUT else latency_host)(stage, at, i, files, reps, commits, binaries(files, commits), rehearsal, say))
        except Unreadable as e:
            say(f"{at}: {e}")
        except OSError as e:
            say(f"{at}: DONE cannot be read: {e.strerror}")
        except (ValueError, KeyError, IndexError, TypeError, AttributeError, csv.Error) as e:   # ValueError: also bad JSON and bad UTF-8
            say(f"{at}: malformed data: {type(e).__name__}: {str(e)[:120]}")
    if len(checkouts) > 1:
        say(f"{stage.name}: the hosts ran different checkouts")
    if len(launches) > 1:
        say(f"{stage.name}: the hosts are of {len(launches)} different launches")
    if stage is TPUT:
        for name in COMMON:
            if len({r["points"][name]["offered"] for h in hosts for runs in h.values() for r in runs.values() if name in r["points"]}) > 1:
                say(f"{stage.name}: {name} was not the same rate in all runs")
    one = lambda found, form: next(iter(found)) if len(found) == 1 and re.fullmatch(form, str(next(iter(found)))) else "unknown"
    return hosts, one(launches, "art2-[a-z0-9]+-[0-9]+-[0-9]+"), one(checkouts, "[0-9a-f]{40}")


# --- the arithmetic. All in ln(after / before), turned so that above 0 is slower.

def above(share, limit):
    """Exactly the limit is not above it. As floats 55 / 50 - 1 is a little over 0.1, and no two recorded times are this close to a limit without being on it."""
    return share - limit > 1e-9


class Cell:
    """groups: for each host its list of differences, one a repeat. twin: the same for the A/A twin. void: why it has no result.
    unscored: why it never has a verdict. one_way: why it has one only when it is a slowdown. step: see step(), 0 for a rate.
    short: the runs that were short of their rate and count, for the words only."""
    def __init__(self, where, figure, pair, groups, twin=None, void="", unscored="", one_way="", step=0.0, short=""):
        self.where, self.figure, self.pair, self.groups, self.twin, self.void, self.unscored = where, figure, pair, groups, twin, void, unscored
        self.one_way, self.step, self.short, self.name = one_way, step, short, f"{where}/{figure}/{pair}"

    def ratio(self, x):
        return math.exp(-x if self.figure == "mst1ms" else x)

    def cost(self, x):
        """As a share: 0.03 is 3% slower, which is a ratio of 1.03, and for the peak one of 0.97."""
        return 1 - self.ratio(x) if self.figure == "mst1ms" else self.ratio(x) - 1


def step(ns):
    """The next time that can be recorded after this one, as ln of the ratio. The histograms keep three figures: 1 ns up to 2047, then 2, 4, 8 and so on."""
    return math.log1p(max(1, 2 ** (int(ns).bit_length() - 11)) / ns)


@functools.lru_cache(maxsize=None)
def at_least(ns, ks, t):
    """How likely a resample has t or more values among the lowest k of each host (n of them there): a sum of binomials."""
    dist = [1.0]
    for n, k in zip(ns, ks):
        p = k / n
        one = [math.comb(n, j) * p ** j * (1 - p) ** (n - j) for j in range(n + 1)]
        new = [0.0] * (len(dist) + n)
        for a, x in enumerate(dist):
            for b, y in enumerate(one):
                new[a + b] += x * y
        dist = new
    return sum(dist[t:])


def interval(groups, alpha):
    """The percentile interval of the bootstrapped median over all hosts, resampled within hosts, computed exactly instead of drawn.
    With an even number of values the median lies between the two in the middle; the low end uses the lower one and the high end the upper one."""
    values, ns = sorted({x for g in groups for x in g}), tuple(map(len, groups))
    total = sum(ns)
    below = [tuple(sum(x <= v for x in g) for g in groups) for v in values]
    lo = next(v for v, ks in zip(values, below) if at_least(ns, ks, (total + 1) // 2) > alpha / 2)
    hi = next((v for v, ks in zip(values, below) if at_least(ns, ks, total // 2 + 1) >= 1 - alpha / 2), values[-1])
    return lo, hi


def judge(c, cells):
    """The figures and the verdict of a cell, corrected for the scored cells of its stage."""
    flat = [x for g in c.groups for x in g]
    mid, sides = statistics.median(flat), [statistics.median(g) for g in c.groups]
    (lo, hi), (clo, chi) = interval(c.groups, ALPHA), interval(c.groups, ALPHA / cells)
    twin = abs(statistics.median(x for g in c.twin for x in g)) if c.twin else 0.0
    within = math.sqrt(sum((x - statistics.fmean(g)) ** 2 for g in c.groups for x in g) / max(1, len(flat) - len(c.groups)))
    se = math.sqrt(math.pi / 2) * within / math.sqrt(len(flat))   # of a median
    z = statistics.NormalDist().inv_cdf
    floor = -math.log(1 - FLOOR) if c.figure == "mst1ms" else math.log(1 + FLOOR)
    see = max(floor, twin, z(1 - ALPHA / cells / 2) * se) + z(POWER) * se
    if c.step:   # the first whole number of steps above it
        one = math.expm1(c.step)
        see = math.log1p(one * (math.floor(math.expm1(see) / one + 1e-9) + 1))
    void = c.void or (f"the twin differs by {math.exp(twin) - 1:.1%}" if above(math.exp(twin), TWIN_LIMIT) and not c.one_way else "")
    if c.unscored:
        verdict = "no verdict"
    elif void:
        verdict = "no result"
    elif above(c.cost(mid), FLOOR) and clo > 0 and mid > twin and min(sides) > 0:
        verdict = "slowdown"
    elif c.one_way:
        verdict = "not judged"
    elif above(-c.cost(mid), FLOOR) and chi < 0 and -mid > twin and max(sides) < 0:
        verdict = "faster"
    else:
        verdict = "no change"
    return {"mid": mid, "sides": sides, "ci": (lo, hi), "corrected": (clo, chi), "twin": twin if c.twin else None, "see": see, "open": max(0.0, chi) + c.step, "void": void, "verdict": verdict}


def unmet(c, j):
    """The parts of the rule that a change beyond the noise does not meet. Empty for one within the noise, and for one that meets them all."""
    (lo, hi), mid = j["corrected"], j["mid"]
    if lo <= 0 <= hi:
        return ""
    failed = {f"under {FLOOR:.0%}": not above(abs(c.cost(mid)), FLOOR), "not above the A/A difference": j["twin"] is not None and abs(mid) <= j["twin"],
              "hosts disagree": min(j["sides"]) <= 0 <= max(j["sides"])}
    return ", ".join(k for k, v in failed.items() if v)


def why_not(c, j):
    """The words for "no change"."""
    return f"no change by the rule: {why}" if (why := unmet(c, j)) else "no change beyond noise"


# --- the cells

def paired(hosts, a, b, get, reps):
    return [[math.log(get(h[a][r]) / get(h[b][r])) for r in reps(h[a])] for h in hosts]


def step_of(hosts, before, get):
    return step(statistics.median(get(r) for h in hosts for r in h[before].values()))


def latency_cells(hosts, tests):
    """hosts and tests are those of one launch, so a run is only ever compared with runs of its own host and launch."""
    out = []
    for label in PASSES:
        for test in tests:
            for k, figure in enumerate(("p50", "p99")):
                for pair in LATENCY.pairs:
                    get = lambda run: run[k]
                    diff = lambda a, b: paired(hosts, (label, a, test), (label, b, test), get, sorted)
                    trials = [f"before-{pair}", f"after-{pair}", *TWIN.get(pair, ())[:1]]
                    void = ""
                    if test.startswith("t2o"):
                        late = [(t, w) for t in trials for h in hosts if (w := no_result([x[2] for x in h[label, t, test].values()]))]
                        void = f"{late[0][0]}: {late[0][1]} (limit {LATE_NS // 1000} us)" if late else ""
                    out.append(Cell(f"{label}/{test}", figure, pair, diff(f"after-{pair}", f"before-{pair}"), diff(*TWIN[pair]) if pair in TWIN else None, void,
                                    NOISY.get((label, test, figure, pair), ""), ONE_WAY.get((label, test, figure, pair), ""), step_of(hosts, (label, f"before-{pair}", test), get)))
    return out


def tput_cells(hosts):
    out = []
    for pair in TPUT.pairs:
        a, b = f"after-{pair}", f"before-{pair}"
        runs = [(t, r) for h in hosts for t in (b, a) for r in h[t].values()]
        bound = [t for t, r in runs if r["mst_capped"] or r["gen_limited"]]
        none = [t for t, r in runs if not r["mst1ms"]]   # no rate passed: taken as 1 a second, so that there is a ratio to print
        peak = paired(hosts, b, a, lambda r: r["mst1ms"] or 1, sorted)   # b over a: a lower peak is slower
        void = f"no rate passed in {len(none)} runs of {' and '.join(sorted(set(none)))}" if none else \
               f"the peak is only a lower bound in {len(bound)} runs of {' and '.join(sorted(set(bound)))}" if bound else ""
        out.append(Cell("echo64r/peak", "mst1ms", pair, peak, void=void))
        for name in (*COMMON, *UNSCORED):
            slow = collections.Counter(t for t, r in runs if name in COMMON and r["points"][name]["achieved"] < 0.99 * r["points"][name]["offered"])
            short = ", ".join(f"{slow[t]} of {sum(x == t for x, _ in runs)} runs of {t}" for t in (b, a) if slow[t])
            for figure in ("p50", "p99"):
                get = lambda r: r["points"][name][figure]
                late = sum(not r["points"][name]["valid"] for _, r in runs)
                lost = sum(r["points"][name]["lost"] for _, r in runs)   # the percentiles are over received echoes only
                behind = sorted({t for t, r in runs if get(r) >= NEVER})
                void = f"the server of {' and '.join(behind)} could not keep up" if behind else f"the point is invalid in {late} runs" if late else \
                       f"{lost:.0f} requests were lost" if lost else ""
                out.append(Cell(f"echo64r/{name}", figure, pair, paired(hosts, a, b, get, sorted), void=void, unscored=UNSCORED.get(name, ""), step=step_of(hosts, b, get), short=short))
    return out


# --- the report

def span(c, ends):
    lo, hi = sorted(map(c.ratio, ends))
    return f"[{lo:.3f} to {hi:.3f}]"


def up(x):
    """A share as a percentage that is never below it: X stands in a sentence that says "no slowdown larger than X"."""
    return f"{math.ceil(x * 1000 - 1e-6) / 10:.1f}%"


def short_runs(cells):
    """What follows the words on these cells when runs that were short of their rate are counted in them."""
    said = ", ".join(c.short for c in cells if c.short)
    return f"; short of its rate and counted: {said}" if said else ""


def table(stage, cells):
    """Print the cells of a stage; returns [(cell, its figures)] of the scored ones, and of the noisy ones that count one way or not at all."""
    scored, noisy = [], []
    n, both, one = max(len(c.groups) for c in cells), sum(not (c.unscored or c.one_way) for c in cells), sum(bool(c.one_way) for c in cells)
    correct = LATENCY_CELLS if stage is LATENCY else both + one
    print(f"\n## {stage.name}: after / before, {n} host{'s' if n != 1 else ''}, {both} scored cells{f' and {one} judged for a slowdown only' if one else ''}, intervals corrected for {correct}\n")
    head = ["pass" if stage is LATENCY else "test", "test" if stage is LATENCY else "point", "figure", "pair", *(f"host-{i}" for i in range(n)),
            "pooled", "corrected", "A/A", "could see", "left open", "verdict"]
    print("| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for c in cells:
        j = judge(c, correct)
        if c.one_way or c.unscored in NOISY.values():
            noisy.append((c, j))
        elif not c.unscored:
            scored.append((c, j))
        words = {"no result": f"NO RESULT: {j['void']}", "no change": why_not(c, j), "slowdown": f"SLOWDOWN {c.cost(j['mid']):+.1%}", "no verdict": c.unscored,
                 "not judged": c.one_way + (f"; here: {why}" if (why := unmet(c, j)) else ""),
                 "faster": f"faster by {-c.cost(j['mid']):.1%}: a difference, not a planned speed-up"}[j["verdict"]]
        if j["verdict"] != "no result":
            words += short_runs([c])
        print("| " + " | ".join([*c.where.split("/"), c.figure, c.pair, *(f"{c.ratio(m):.3f} {span(c, interval([g], ALPHA))}" for m, g in zip(j["sides"], c.groups)),
                                 f"{c.ratio(j['mid']):.3f} {span(c, j['ci'])}", span(c, j["corrected"]), "-" if j["twin"] is None else f"{math.exp(j['twin']) - 1:.1%}",
                                 f"{c.cost(j['see']):.1%}", up(c.cost(j["open"])), words]) + " |")
    return scored, noisy


def not_judged(noisy):
    """What has to stand beside every "no slowdown": the cells it does not speak of, each with after / before and its corrected interval."""
    left = [f"{c.name} {c.ratio(j['mid']):.3f} {span(c, j['corrected'])}" + (f" ({why})" if c.one_way and (why := unmet(c, j)) else "")
            for c, j in noisy if j["verdict"] != "slowdown"]
    return f"; not judged, too noisy: {', '.join(left)}" if left else ""


def slowdowns(pairs):
    return ", ".join(f"{c.name} {c.cost(j['mid']):+.1%}" for c, j in pairs if j["verdict"] == "slowdown")


def summary(scored, noisy, publish):
    """For each test and figure the worst scored cell and, when the result may be published, the sentence for it."""
    print("\n## What the run could see\n\nThe worst scored cell of each test. A slowdown under \"could see\" may be there and not be found. One above \"left open\" is outside the corrected 95% interval.\n")
    print("| test | figure | cells | could see | left open |\n|---|---|---|---|---|")
    groups = collections.defaultdict(list)
    for c, j in scored:
        if j["verdict"] != "no result":
            groups[c.where, c.figure].append((c, j))
    worst = lambda xs, k: max(c.cost(j[k]) for c, j in xs)
    for (where, figure), xs in groups.items():
        print(f"| {where} | {figure} | {len(xs)} | {worst(xs, 'see'):.1%} | {up(worst(xs, 'open'))} |")
    print("\n## What may be published\n")
    if not publish:
        print("Nothing from this run.")
        return
    for (where, figure), xs in groups.items():
        beside = [(c, j) for c, j in noisy if (c.where, c.figure) == (where, figure)]
        short = short_runs(c for c, _ in xs)
        if slow := slowdowns(xs + beside):
            print(f"- {where} {figure}: SLOWDOWN {slow}{short}")
        else:
            print(f"- {where} {figure} ({', '.join(c.pair for c, _ in xs)}): no slowdown larger than {up(worst(xs, 'open'))} was found{not_judged(beside)}{short}")


def last_line(scored, noisy):
    """(the last line, the exit code, whether anything may be published)"""
    gone, slow = [c.name for c, j in scored if j["verdict"] == "no result"], slowdowns(scored + noisy)
    if any(j["verdict"] == "slowdown" and above(c.cost(j["mid"]), STOP[c.figure]) for c, j in scored + noisy):
        return f"SLOWDOWN {slow}: over the limit, nothing is published{'; no result for ' + ', '.join(gone) if gone else ''}", 0, False
    if gone:   # such a cell can hide more than the limit, so a small slowdown elsewhere does not make the run publishable
        rest = f"SLOWDOWN {slow}: nothing is published" if slow else f"no slowdown in the other {len(scored) - len(gone)}{not_judged(noisy)}"
        return f"NO RESULT for {len(gone)} of {len(scored)} scored cells: {', '.join(gone)}; {rest}", 1, False
    if slow:
        return f"SLOWDOWN {slow}: published as a cost of the fixes{not_judged(noisy)}", 0, True
    see, left = ([c.cost(j[k]) for c, j in scored] for k in ("see", "open"))
    return f"NO SLOWDOWN in {len(scored)} scored cells. By cell it could see {min(see):.1%} to {max(see):.1%}, and slowdowns up to {up(max(left))} are left open{not_judged(noisy)}", 0, True


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("runs", metavar="RUN", nargs="+")
    ap.add_argument("--first", metavar="ANSWER", help="judge the launch that comes first in the round, alone, and write the answer to this new file")
    ap.add_argument("--rehearsal", action="store_true", help="a trial run with other numbers; never a result")
    ap.add_argument("--amendment", choices=AMENDMENTS, default="A24", help="the registration that the two runs belong to; data of another one is refused")
    a = ap.parse_args(argv)
    commits, _, launches = AMENDMENTS[a.amendment]
    split = len(launches) > 1
    parts = [LATENCY._replace(name=f"latency launch {n}" if split else "latency", tests=tests) for n, tests in enumerate(launches, 1)] + [TPUT]
    if a.first:
        if not split:
            ap.error(f"{a.amendment} has no launch that is judged first")
        if os.path.lexists(a.first):
            ap.error("the answer file is there already; an answer is never written over")
        parts = parts[:1]
    if len(a.runs) != len(parts):
        ap.error(f"{len(a.runs)} runs given, not {len(parts)}: {', '.join(p.name for p in parts)}")
    if empty := [v for v, c in commits.items() if not c.strip("0")]:
        print(f"NO RESULT: {a.amendment} does not name the commit of {empty[0]} yet")
        return 1
    given = [(s, run) for s, run in zip(parts, a.runs) if not (a.rehearsal and run == "-")]
    if not given:
        ap.error("no run given")
    wrong = collections.Counter()
    say = lambda message: wrong.update([plain(message)])
    data = [(s, *read_stage(s, run, a.rehearsal, a.amendment, say)) for s, run in given]

    def answer(word):
        """The file that scripts/round2_launch.sh wants before it launches the rest: which launch was judged, of which checkout, and the word."""
        if a.first:
            with open(a.first, "x") as f:
                f.write(f"answer={'rehearsal' if a.rehearsal else word}\nrun_id={data[0][2]}\ncommit={data[0][3]}\n")
    print(f"# rt2 before ({commits['before'][:8]}) and after ({commits['after'][:8]}) its fixes, on the same hosts")
    if wrong:
        answer("stop")
        print("\nThe data does not pass its checks, so nothing is scored:\n")
        for message, n in wrong.items():
            print(f"- {message}" + (f" ({n} times)" if n > 1 else ""))
        print(f"\nNO RESULT: {next(iter(wrong))}" + (f" (and {len(wrong) - 1} more)" if len(wrong) > 1 else ""))
        return 1
    if a.rehearsal:
        print("\nREHEARSAL: the number of hosts and repeats and the measuring time were not checked. This is not a result.")
    if split:
        print("\n`wake` ran on hosts of its own, in a launch before the others: host-0 of its rows is not host-0 of the other tests.")
    tables = [(LATENCY, [c for stage, hosts, *_ in data if stage is not TPUT for c in latency_cells(hosts, stage.tests)]),
              (TPUT, [c for stage, hosts, *_ in data if stage is TPUT for c in tput_cells(hosts)])]
    scored, noisy = [], []
    for stage, cells in tables:
        for all_stages, new in zip((scored, noisy), table(stage, cells) if cells else ()):
            all_stages += new
    line, code, publish = last_line(scored, noisy)
    if a.first:
        answer("go on" if publish else "stop")
        small = slowdowns(scored + noisy)
        line, code = (f"GO ON: {', '.join(data[0][0].tests)} does not decide the round. This is no claim about the version" +
                      (f"; SLOWDOWN {small}: within the limits" if small else ""), 0) if publish else (f"STOP: {line}", code or 3)
        publish = False   # nothing is published from one launch
    if fast := ", ".join(c.name for c, j in scored if j["verdict"] == "faster"):
        print(f"\nfaster: {fast}")
    summary(scored, noisy, publish and not a.rehearsal)
    print(f"\nNO RESULT: rehearsal; with registered data the last line would be: {line}" if a.rehearsal else f"\n{line}")
    return 1 if a.rehearsal else code


if __name__ == "__main__":
    sys.exit(main())

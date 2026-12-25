"""scripts/remote_wake_table.py on made-up records. By hand: a hop of 280 ns over one of 100 ns is 2.80x, and 100 over 80 is 1.25x."""
import json, os, subprocess, sys

import pytest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LAYOUTS = ("ring4", "pairs2", "pair1", "pair1-busy", "fanin")
LOADS = ("idle", "expected", "burst", "peak")
PARK = "rt2 idle=park"
# ns for a hop. At peak each makes 1e9 / hop hops a second, and pairs2 twice as many.
HOP = {"floor": 100, "tokio": 9000, "smol": 8500, "glommio": 20_000, "monoio": 10_000, "compio": 10_100, "rt2": 280, PARK: 8700}
NEAR = {"rt2": 104}      # within 1.1x of the floor in every cell
COMMIT = {(): "a" * 40, ("base",): "b" * 40, ("candidate",): "c" * 40}
SEEDS = {"host-0": 1, "host-1": 2, "host-2": 3}


def record(trial, layout, load, hop, **more):
    runtime, _, knob = trial.partition(" ")
    n = 2 if layout == "pair1" else 4
    takes = {"ring4": 4, "pairs2": 4, "fanin": 1}.get(layout, 2)      # the first so many runtimes take hops that count
    per_s = 1e9 / hop * (2 if layout == "pairs2" else 1) * 100
    count = int(per_s * 3)
    r = {"runtime": runtime, "workload": f"{layout}-{load}", "layout": layout, "load": load, "warmup_s": 0.5, "measure_s": 3.0,
         "knobs": dict([knob.split("=")]) if knob else {}, "cpus": [1, 2, 3, 4, 5][:n] + [5] if n == 2 else [1, 2, 3, 4, 5], "shared_core": False, "failed": None,
         "count": count, "p50": hop, "p99": 2 * hop, "hops_per_s": per_s, "wake_count": count, "wake_mean_ns": hop / 2, "wake_p50_ns": hop // 2, "wake_p99_ns": hop,
         "send_late_p99_ns": 300 if load in ("expected", "burst") else None, "clock_read_ns": 20.0,
         "nodes": [{"node": i, "hops": count // takes if i < takes else 0, "hop_p50_ns": hop if i < takes else 0} for i in range(n)]}
    return r | more


def write(folder, trials, hop, change, reps, spread, where):
    """hop: {trial, (trial, layout) or (trial, layout, load): ns}. The runs lie evenly around it, so it is their median.
    A run that failed has a record and no row in the index, as knob_sweep.sh leaves it. change may also give `text` for the whole file, `commit` and `seed`
    for the row of the run, and row=False for no row."""
    rows = []
    for t in trials:
        for layout in LAYOUTS:
            for load in LOADS:
                ns = next(d[k] for d in (hop, HOP) for k in ((t, layout, load), (t, layout), t) if k in d)
                for r in range(1, reps + 1):
                    more = change(*where, t, layout, load, r) if change else {}
                    if more is False:
                        continue
                    f = folder / "aws" / t.replace(" ", "-") / f"{layout}-{load}" / f"rep{r}.json"
                    f.parent.mkdir(parents=True, exist_ok=True)
                    rec = record(t, layout, load, ns * (1 + (r - (reps + 1) / 2) * spread))
                    more = dict(more or {})
                    row, commit, seed = more.pop("row", True), more.pop("commit", COMMIT[where[1:]]), more.pop("seed", SEEDS[where[0]])
                    # no two runs are the same to the last digit
                    f.write_text(more.pop("text", None) or json.dumps(rec | {"clock_read_ns": 20 + r / 100, "at": str(folder)} | more))
                    if row and more.get("failed") is None:
                        rows.append(f"aws,{t.replace(' ', '-')},{layout}-{load},{r},{commit},{seed}\n")
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "index.csv").write_text("label,trial,workload,rep,commit,seed\n" + "".join(rows))


def table(*args, runs=5, hosts=2):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/remote_wake_table.py"), "--runs", str(runs), "--hosts", str(hosts), *map(str, args)], capture_output=True, text=True)


def report(tmp_path, hop={}, change=None, hosts=("host-0", "host-1"), reps=5, only=tuple(HOP), spread=0.001, runs=None, planned=None):
    """change: called with (host, trial, layout, load, run from 1); gives fields of the record to replace, or False for no record.
    hop may be {host: {...}}. runs and planned: the planned runs and hosts, when they are not the ones written."""
    for h in hosts:
        write(tmp_path / h, only, hop.get(h, hop), change, reps, spread, (h,))
    return table(*(tmp_path / h for h in hosts), runs=runs or reps, hosts=planned or len(hosts))


def compare(tmp_path, what, candidate={}, change=None, hosts=("host-0", "host-1"), reps=5, spread=0.001, only=("floor", "rt2"), runs=None, planned=None):
    """The base is as in HOP. change: called with (host, build, trial, layout, load, run)."""
    for h in hosts:
        write(tmp_path / h / "base", only, {}, change, reps, spread, (h, "base"))
        write(tmp_path / h / "candidate", ("rt2",), candidate.get(h, candidate), change, reps, spread, (h, "candidate"))
    return table("--decide", what, *(tmp_path / h for h in hosts), runs=runs or reps, hosts=planned or len(hosts))


def said(r):
    """{"host-0": text, ..., "ALL": text}; the exit code goes with them."""
    got = dict(l.removeprefix("DECISION ").split(": ", 1) for l in r.stdout.splitlines() if l.startswith("DECISION "))
    assert "ALL" in got, r.stdout + r.stderr
    assert r.returncode == (1 if got["ALL"].startswith("NO RESULT") else 0), r.stdout + r.stderr
    return got


def all_say(r, starts):
    got = said(r)
    for k, v in got.items():
        assert v.startswith(starts), f"{k}: {v}"
    return got["host-0"]


def refused(r, says):
    assert r.returncode == 2 and says in r.stderr and "DECISION" not in r.stdout, r.stdout + r.stderr


# ---- stop 1 ----

def test_far_from_the_floor_goes_on(tmp_path):
    text = all_say(report(tmp_path), "GO ON")
    assert "ring4-idle 2.80x of the floor (2.79 to 2.81)" in text and "fanin-peak 2.80x" in text


def test_near_the_floor_everywhere_stops(tmp_path):
    assert "in all 16 ratios" in all_say(report(tmp_path, NEAR), "STOP")


@pytest.mark.parametrize("cell", [(a, b) for a in ("ring4", "pairs2", "fanin") for b in LOADS])
def test_one_cell_above_the_limit_goes_on(tmp_path, cell):
    """In pairs2 two cells of the pair are slower too: that is the other half of the rule, and only this load."""
    text = all_say(report(tmp_path, NEAR | {("rt2", *cell): 115}), "GO ON")
    assert f"{'-'.join(cell)} 1.15x of the floor" in text
    assert text.count("of the floor") == 1 and text.count("of pair1-busy") == (cell[0] == "pairs2"), text


@pytest.mark.parametrize("load", LOADS)
def test_a_pair_that_is_slower_beside_another_goes_on(tmp_path, load):
    """Within 1.1x of the floor in both layouts, and still 1.15x of itself alone."""
    text = all_say(report(tmp_path, NEAR | {("rt2", "pair1-busy", load): 90}), "GO ON")
    assert f"pairs2-{load} 1.16x of pair1-busy" in text and "of the floor" not in text


def test_an_interval_across_the_limit_does_not_stop(tmp_path):
    text = all_say(report(tmp_path, NEAR | {("rt2", "ring4", "idle"): 108}, spread=0.02), "GO ON")
    assert "ring4-idle 1.08x" in text


def test_only_rt2_that_never_parks_is_looked_at(tmp_path):
    all_say(report(tmp_path / "a", NEAR | {PARK: 90_000, "tokio": 90_000}), "STOP")
    never = lambda h, t, *_: {"knobs": {"idle": "never_park"}} if t == "rt2" else {}
    all_say(report(tmp_path / "b", NEAR, never), "STOP")


def test_the_pair_is_the_same_two_runtimes_in_both_layouts(tmp_path):
    """The other pair of pairs2 lies on other cores, and may be slower for that alone."""
    def far(h, t, layout, load, r):
        if layout != "pairs2" or t not in ("floor", "rt2"):
            return {}
        rec = record(t, layout, load, 100 if t == "floor" else 104)
        for n in rec["nodes"][2:]:
            n["hop_p50_ns"], n["hops"] = n["hop_p50_ns"] * 3, n["hops"] // 3
        return {"nodes": rec["nodes"]}
    all_say(report(tmp_path, NEAR, far), "STOP")


# ---- no result ----

LOST = "1 messages were lost, doubled or out of order"


@pytest.mark.parametrize("gone", HOP)
def test_a_missing_trial_is_no_result(tmp_path, gone):
    assert f"{gone} is missing in ring4-idle" in all_say(report(tmp_path, only=[t for t in HOP if t != gone]), "NO RESULT")


@pytest.mark.parametrize("trial, layout, load", [("rt2", "ring4", "peak"), ("smol", "pair1", "idle"), ("floor", "fanin", "burst")])
def test_a_trial_missing_in_one_cell(tmp_path, trial, layout, load):
    r = report(tmp_path, change=lambda h, *cell: (cell[:3] != (trial, layout, load)) and {})
    assert f"{trial} is missing in {layout}-{load}" in all_say(r, "NO RESULT")


def test_under_five_runs_is_no_result(tmp_path):
    r = report(tmp_path, change=lambda h, t, a, b, r: False if (t, a, b) == ("tokio", "fanin", "idle") and r > 4 else {})
    assert "tokio has 4 runs in fanin-idle" in all_say(r, "NO RESULT")


def test_three_runs_a_cell_is_no_result(tmp_path):
    all_say(report(tmp_path, reps=3), "NO RESULT")


def test_a_failed_run_of_another_runtime_is_left_out_and_shown(tmp_path):
    """No ratio uses tokio. It only has to be there, with 5 runs that count."""
    bad = lambda good: lambda h, t, a, b, r: {"failed": LOST, "p50": 1, "hops_per_s": 9e9} if (t, a, b) == ("tokio", "ring4", "idle") and r > good else {}
    r = report(tmp_path / "five", change=bad(5), reps=7, spread=0)
    assert "ring4-idle 2.80x of the floor" in all_say(r, "GO ON")
    assert r.stdout.count(f"FAILED tokio ring4-idle, 2 of 7 runs: {LOST}") == 2
    rows = r.stdout.splitlines()
    assert rows.count("| tokio | 5, 7, 7, 7 of 7, 7, 7, 7 | 9000 / 18000 (2 lost) | 9000 / 18000 | 9000 / 18000 | 9000 / 18000 | 11.111 |") == 2
    assert rows.count("| tokio | 4500 / 4500 / 9000 (2 lost) | 4500 / 4500 / 9000 | 4500 / 4500 / 9000 | 4500 / 4500 / 9000 |") == 2
    r = report(tmp_path / "four", change=bad(4), reps=7)
    assert "tokio has 4 runs in ring4-idle that count, 3 failed" in all_say(r, "NO RESULT")


def test_lost_runs_stand_beside_the_peak_and_the_pair(tmp_path):
    bad = lambda h, t, a, b, r: {"failed": LOST} if (t, a, b) == ("tokio", "pair1-busy", "peak") and r > 5 else {}
    rows = report(tmp_path, change=bad, reps=6, spread=0).stdout.splitlines()
    assert sum(l.startswith("| tokio | 6, 6, 6, 5 of 6, 6, 6, 6 | ") and l.endswith(" | 9000 / 18000 (1 lost) | 11.111 (1 lost) |") for l in rows) == 2
    assert rows.count("| tokio | 1.00, 1.00, 1.00, 1.00 (1 lost) | 1.00, 1.00, 1.00, 1.00 (1 lost) |") == 2


def test_too_few_hops_is_no_result(tmp_path):
    few = lambda n: lambda h, t, a, b, r: {"count": n} if (t, a, b, r) == ("glommio", "pair1", "expected", 2) else {}
    assert "glommio has a run with 9999 hops in pair1-expected" in all_say(report(tmp_path / "a", change=few(9_999)), "NO RESULT")
    all_say(report(tmp_path / "b", change=few(10_000)), "GO ON")


def test_a_late_sender_is_no_result(tmp_path):
    """The rule of tick to order: the median over the runs of its p99 lateness is above 10 us."""
    late = lambda ns, runs: lambda h, t, a, b, r: {"send_late_p99_ns": ns} if (t, a, b) == ("rt2", "fanin", "burst") and r <= runs else {}
    assert "sent late in fanin-burst of rt2" in all_say(report(tmp_path / "a", change=late(10_001, 3)), "NO RESULT")
    all_say(report(tmp_path / "b", change=late(10_001, 2)), "GO ON")
    all_say(report(tmp_path / "c", change=late(10_000, 5)), "GO ON")
    assert "no lateness in fanin-burst of rt2" in all_say(report(tmp_path / "d", change=late(None, 1)), "NO RESULT")


@pytest.mark.parametrize("load", LOADS)
@pytest.mark.parametrize("ns, ok", [(94, False), (96, True), (104, True), (106, False)])
def test_a_machine_that_couples_the_cores_is_no_result(tmp_path, load, ns, ok):
    r = report(tmp_path, {("floor", "pairs2", load): ns}, spread=0)
    if ok:
        all_say(r, "GO ON")
    else:
        text = all_say(r, "NO RESULT")
        assert f"the floor's own pairs2-{load} is {ns / 100:.2f}x of pair1-busy" in text, text


def test_hosts_that_disagree_are_no_result_and_are_not_pooled(tmp_path):
    got = said(report(tmp_path, {"host-0": NEAR, "host-1": {}}))
    assert got["host-0"].startswith("STOP") and got["host-1"].startswith("GO ON")
    assert got["ALL"].startswith("NO RESULT: the hosts disagree")


def test_one_host_is_no_result(tmp_path):
    got = said(report(tmp_path, hosts=("host-0",)))
    assert got["host-0"].startswith("GO ON") and got["ALL"].startswith("NO RESULT: one host")


def test_one_host_without_a_result_leaves_all_without(tmp_path):
    got = said(report(tmp_path, change=lambda h, t, a, b, r: (h, t) != ("host-1", "smol") and {}))
    assert got["host-0"].startswith("GO ON") and got["host-1"].startswith("NO RESULT") and got["ALL"] == "NO RESULT: a host has none"


@pytest.mark.parametrize("other", [{"warmup_s": 1.0}, {"measure_s": 2.0}, {"cpus": [1, 2, 3, 6, 5]}, {"cpus": [2, 1, 3, 4, 5]}, {"cpus": [1, 2, 3, 4, 6]}])
def test_different_arguments_are_no_result(tmp_path, other):
    r = report(tmp_path, change=lambda h, t, a, b, r: other if (t, a, b, r) == ("rt2", "ring4", "peak", 2) else {})
    assert "different arguments" in all_say(r, "NO RESULT")


# ---- what is refused ----

@pytest.mark.parametrize("shared", [True, None])
def test_two_runtimes_on_one_core_are_refused(tmp_path, shared):
    """One run of all is enough, and one that failed too."""
    for i, failed in enumerate((None, "x")):
        r = report(tmp_path / str(i), change=lambda h, *cell: {"shared_core": shared, "failed": failed} if (h, *cell) == ("host-1", "smol", "pair1", "idle", 3) else {})
        refused(r, "shared_core")
        assert "rep3.json" in r.stderr


def test_wrong_input_is_refused(tmp_path):
    report(tmp_path, only=("tokio",), reps=1)
    host, other = tmp_path / "host-0", tmp_path / "host-1"
    refused(table(), "Usage")
    refused(table("--decide"), "Usage")
    refused(table("--decide", "speed", host), "Usage")
    refused(table(host, host), "host-0 is given twice")
    refused(table(tmp_path / "no-such"), "no record in")
    refused(table("--decide", "padding", host), "no record in")
    one, copy = host / "aws" / "tokio" /"ring4-idle" / "rep1.json", other / "aws" / "tokio" / "copy.json"
    copy.write_text(one.read_text())
    refused(table(host, other), "are the same record")
    good = json.loads(one.read_text())
    no_failed = {k: v for k, v in good.items() if k != "failed"}
    for text in ["{", "[]", *map(json.dumps, ({"runtime": "tokio"}, no_failed, good | {"layout": "pair2"}, good | {"load": "busy"}, good | {"runtime": "async-std"},
                                              good | {"knobs": {"idle": "park"}}, good | {"nodes": []}))]:
        copy.write_text(text)
        refused(table(host, other), "copy.json is not a record of remote_wake")


# ---- the tables ----

def test_every_trial_is_in_the_tables(tmp_path):
    r = report(tmp_path, {("rt2", "pair1"): 140})
    rows = r.stdout.splitlines()
    # hop p50 / p99 for each load, then hops a second at peak, in millions
    assert rows.count("| rt2 | 5, 5, 5, 5 of 5, 5, 5, 5 | 280 / 560 | 280 / 560 | 280 / 560 | 280 / 560 | 357.143 |") == 3 * 2      # ring4, pair1-busy, fanin
    assert rows.count("| rt2 | 140 / 140 / 280 | 140 / 140 / 280 | 140 / 140 / 280 | 140 / 140 / 280 |") == 4 * 2      # the wake call
    assert rows.count("| rt2 | 1.00, 1.00, 1.00, 1.00 | 2.00, 2.00, 2.00, 2.00 |") == 2      # what the neighbours cost
    for t in HOP:
        assert sum(l.startswith(f"| {t} | ") for l in rows) == 11 * 2, t


# ---- the decision between two builds ----

@pytest.mark.parametrize("what, layout", [("padding", "ring4"), ("padding", "pairs2"), ("lifetime", "fanin")])
@pytest.mark.parametrize("load", LOADS)
def test_one_faster_cell_is_kept(tmp_path, what, layout, load):
    text = all_say(compare(tmp_path, what, {("rt2", layout, load): 224}), "KEPT")
    assert f"{layout}-{load} 1.25x" in text


@pytest.mark.parametrize("what, layout", [("padding", "fanin"), ("lifetime", "ring4"), ("lifetime", "pairs2"), ("padding", "pair1")])
def test_a_layout_that_does_not_decide_keeps_nothing(tmp_path, what, layout):
    all_say(compare(tmp_path, what, {("rt2", layout): 140}), "NOT KEPT")


def test_under_the_limit_is_not_kept(tmp_path):
    all_say(compare(tmp_path / "a", "padding", {"rt2": 260}), "NOT KEPT")
    all_say(compare(tmp_path / "b", "padding", {"rt2": 280 / 1.1001}, spread=0), "KEPT")
    all_say(compare(tmp_path / "c", "padding", {"rt2": 280 / 1.0999}, spread=0), "NOT KEPT")


def test_an_interval_that_holds_one_is_open(tmp_path):
    text = all_say(compare(tmp_path, "lifetime", {("rt2", "fanin", "idle"): 250}, spread=0.1), "OPEN")
    assert "fanin-idle 1.12x" in text


@pytest.mark.parametrize("what, gain", [("padding", "ring4"), ("lifetime", "fanin")])
@pytest.mark.parametrize("cell", [("ring4", "burst"), ("pairs2", "idle"), ("pairs2", "peak"), ("fanin", "expected")])
def test_a_cell_worse_by_five_percent_is_never_kept(tmp_path, what, gain, cell):
    text = all_say(compare(tmp_path, what, {("rt2", gain): 200, ("rt2", *cell): 300}), "OPEN")
    assert f"; worse: {'-'.join(cell)} 0.93x" in text and "cost:" not in text


@pytest.mark.parametrize("cell", [("ring4", "burst"), ("pairs2", "peak"), ("fanin", "idle")])
def test_a_cell_worse_by_less_is_a_cost_and_blocks_nothing(tmp_path, cell):
    text = all_say(compare(tmp_path, "padding", {("rt2", "ring4"): 200, ("rt2", *cell): 290}), "KEPT")
    assert f"; cost: {'-'.join(cell)} 0.97x" in text and "worse:" not in text


def test_worse_begins_at_five_percent(tmp_path):
    """Five percent more time for a hop than in the base."""
    at = lambda x: {("rt2", "ring4"): 200, ("rt2", "fanin", "idle"): 280 * x}
    assert "worse: fanin-idle 0.95x" in all_say(compare(tmp_path / "a", "padding", at(1.0501), spread=0), "OPEN")
    assert "cost: fanin-idle 0.95x" in all_say(compare(tmp_path / "b", "padding", at(1.0499), spread=0), "KEPT")


def test_worse_needs_the_whole_interval(tmp_path):
    """7% slower at the median, in runs that lie 20% apart: neither worse nor a cost."""
    text = all_say(compare(tmp_path, "padding", {("rt2", "ring4"): 140, ("rt2", "fanin", "idle"): 300}, spread=0.1), "KEPT")
    assert "worse:" not in text and "cost:" not in text


def test_worse_and_cost_are_named_apart(tmp_path):
    text = all_say(compare(tmp_path, "padding", {("rt2", "ring4"): 200, ("rt2", "fanin", "idle"): 300, ("rt2", "fanin", "peak"): 290}), "OPEN")
    assert "; worse: fanin-idle 0.93x" in text and "; cost: fanin-peak 0.97x" in text


def test_a_slower_build_is_not_kept(tmp_path):
    all_say(compare(tmp_path, "padding", {"rt2": 400}), "NOT KEPT")


def test_two_builds_have_the_same_rules_for_no_result(tmp_path):
    at = lambda *want: lambda h, *cell: cell[: len(want)] == want
    for i, (change, says) in enumerate([
        (lambda *c: not at("candidate", "rt2", "fanin", "idle")(*c) and {}, "rt2 of candidate is missing in fanin-idle"),
        (lambda *c: not at("base", "floor", "pairs2", "peak")(*c) and {}, "floor of base is missing in pairs2-peak"),
        (lambda *c: False if at("base", "rt2", "ring4", "idle")(*c) and c[-1] > 4 else {}, "rt2 of base has 4 runs in ring4-idle"),
        (lambda *c: {"failed": "x"} if at("candidate", "rt2", "ring4", "idle")(*c) and c[-1] > 4 else {}, "rt2 of candidate has 4 runs in ring4-idle that count, 1 failed"),
        (lambda *c: {"count": 9_999} if at("candidate", "rt2", "ring4", "idle")(*c) else {}, "9999 hops"),
        (lambda *c: {"send_late_p99_ns": 10_001} if at("candidate", "rt2", "ring4", "burst")(*c) else {}, "sent late"),
        (lambda *c: {"measure_s": 4.0} if at("candidate")(*c) else {}, "different arguments"),
        (lambda *c: {"p50": 1, "nodes": record("floor", "pairs2", "idle", 110)["nodes"]} if at("base", "floor", "pairs2", "idle")(*c) else {}, "floor's own pairs2-idle is 1.10x"),
    ]):
        assert says in all_say(compare(tmp_path / str(i), "padding", {"rt2": 200}, change), "NO RESULT"), says
    refused(compare(tmp_path / "s", "padding", change=lambda *c: {"shared_core": True} if at("candidate")(*c) else {}), "shared_core")


def test_two_builds_on_hosts_that_disagree(tmp_path):
    got = said(compare(tmp_path / "a", "padding", {"host-0": {"rt2": 200}, "host-1": {}}))
    assert got["host-0"].startswith("KEPT") and got["host-1"].startswith("NOT KEPT") and got["ALL"].startswith("NO RESULT: the hosts disagree")
    assert said(compare(tmp_path / "b", "padding", {"rt2": 200}, hosts=("host-0",)))["ALL"].startswith("NO RESULT: one host")


# ---- no decision with lost data ----

# What can become of a run, and what is said of it.
GONE = {
    "failed": ({"failed": LOST}, f"1 failed ({LOST})"),
    "no record": (False, "1 left no record"),
    "cut off": ({"text": '{"runtime": "rt2", '}, "1 failed (its record cannot be read)"),
    "empty": ({"text": " "}, "1 failed (its record cannot be read)"),
    "did not end": ({"row": False}, "1 failed (it is not in index.csv, so the program did not end well)"),
}


@pytest.mark.parametrize("what", ["padding", "lifetime"])
@pytest.mark.parametrize("how", GONE)
def test_one_lost_run_of_twenty_is_never_kept(tmp_path, what, how):
    """The candidate is twice as fast, and one of its runs is gone on one host."""
    change, says = GONE[how]
    got = said(compare(tmp_path, what, {"rt2": 140}, lambda *c: change if c == ("host-1", "candidate", "rt2", "fanin", "burst", 20) else {}, reps=20))
    assert got["host-0"].startswith("KEPT") and got["ALL"] == "NO RESULT: a host has none"
    assert got["host-1"].startswith(f"NO RESULT: rt2 of candidate has 19 runs in fanin-burst that count, {says}, of 20 planned"), got["host-1"]


@pytest.mark.parametrize("build, trial, layout", [(b, "rt2", a) for b in ("base", "candidate") for a in ("ring4", "pairs2", "fanin")] + [("base", "floor", a) for a in ("pairs2", "pair1-busy")])
@pytest.mark.parametrize("load", LOADS)
def test_every_cell_that_decides_between_builds_needs_all_its_runs(tmp_path, build, trial, layout, load):
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: {"failed": LOST} if c[:4] == (build, trial, layout, load) and c[4] < 3 else {}, reps=7)
    assert f"{trial} of {build} has 5 runs in {layout}-{load} that count, 2 failed" in all_say(r, "NO RESULT")


@pytest.mark.parametrize("trial", ["floor", "rt2"])
@pytest.mark.parametrize("layout", ["ring4", "pairs2", "pair1-busy", "fanin"])
@pytest.mark.parametrize("load", LOADS)
def test_every_cell_of_stop_1_needs_all_its_runs(tmp_path, trial, layout, load):
    r = report(tmp_path, NEAR, lambda h, *c: c != (trial, layout, load, 6) and {}, reps=6)
    assert f"{trial} has 5 runs in {layout}-{load} that count, 1 left no record, of 6 planned" in all_say(r, "NO RESULT")


def test_a_lost_wake_is_said_to_be_a_fault_of_the_build(tmp_path):
    fault = "a lost wake or message is a fault of this build, not noise"
    at = lambda *cell: lambda h, *c: {"failed": LOST} if c == (*cell, "idle", 1) else {}
    assert fault in all_say(compare(tmp_path / "a", "padding", change=at("candidate", "rt2", "fanin"), reps=6), "NO RESULT")
    assert fault not in all_say(compare(tmp_path / "b", "padding", change=at("base", "floor", "pairs2"), reps=6), "NO RESULT")


def test_all_lost_runs_are_named(tmp_path):
    """Twelve cells. The list of other reasons is cut at ten."""
    text = all_say(compare(tmp_path, "padding", change=lambda h, *c: {"failed": LOST} if c[:2] == ("candidate", "rt2") and c[4] == 1 else {}, reps=6), "NO RESULT")
    for cell in [f"{a}-{b}" for a in ("ring4", "pairs2", "fanin") for b in LOADS]:
        assert f"rt2 of candidate has 5 runs in {cell} that count, 1 failed" in text


def test_short_runs_are_counted(tmp_path):
    text = all_say(compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: {"count": 9_000 + c[4]} if c[:4] == ("candidate", "rt2", "ring4", "idle") and c[4] < 3 else {}), "NO RESULT")
    assert "rt2 of candidate has a run with 9001 hops in ring4-idle, under 10000: 2 of 5 runs are short" in text


def test_a_lost_run_that_no_decision_uses_stands_beside_its_figure(tmp_path):
    gone = {("candidate", "rt2", "pair1", "idle", 6): {"failed": LOST}, ("base", "floor", "fanin", "peak", 6): False}
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: gone.get(c, {}), reps=6, spread=0)
    all_say(r, "KEPT")
    assert r.stdout.count(f"FAILED rt2 of candidate pair1-idle, 1 of 6 runs: {LOST}\n") == 2
    assert r.stdout.count("FAILED floor of base fanin-peak, 1 of 6 runs: no record\n") == 2
    assert "| 140 / 280 (1 lost) |" in r.stdout and "| 1000.000 (1 lost) |" in r.stdout


# ---- what was planned ----

def test_the_planned_runs_and_hosts_must_be_given(tmp_path):
    report(tmp_path)
    script = [sys.executable, os.path.join(ROOT, "scripts/remote_wake_table.py")]
    for args in ("", "--runs 5", "--hosts 2", "--runs 0 --hosts 2", "--runs 5 --hosts x", "--run 5 --hosts 2"):
        refused(subprocess.run([*script, *args.split(), tmp_path / "host-0", tmp_path / "host-1"], capture_output=True, text=True), "Usage")


def test_a_run_that_is_missing_everywhere_is_seen(tmp_path):
    """Nothing in the folders shows that a sixth run was planned."""
    assert "rt2 of candidate has 5 runs in ring4-idle that count, 1 left no record, of 6 planned" in all_say(compare(tmp_path / "a", "padding", {"rt2": 140}, runs=6), "NO RESULT")
    all_say(report(tmp_path / "b", NEAR, runs=6), "NO RESULT")


def test_more_runs_than_planned_are_no_result(tmp_path):
    assert "rt2 of candidate has 7 runs in ring4-idle, more than the 6 planned" in all_say(compare(tmp_path / "a", "padding", {"rt2": 140}, reps=7, runs=6), "NO RESULT")
    assert "rt2 has 7 runs in ring4-idle, more than the 6 planned" in all_say(report(tmp_path / "b", NEAR, reps=7, runs=6), "NO RESULT")


@pytest.mark.parametrize("hosts, planned", [(("host-0", "host-1"), 3), (("host-0", "host-1", "host-2"), 2), (("host-0",), 2)])
def test_another_number_of_hosts_than_planned_is_no_result(tmp_path, hosts, planned):
    got = said(compare(tmp_path, "padding", {"rt2": 140}, hosts=hosts, planned=planned))
    assert got["host-0"].startswith("KEPT") and f"hosts: {len(hosts)}, planned: {planned}" in got["ALL"] and got["ALL"].startswith("NO RESULT")


# ---- which runs belong together ----

def test_two_hosts_with_one_seed_are_refused(tmp_path):
    refused(compare(tmp_path / "a", "padding", change=lambda *c: {"seed": 7}), "host-0 and host-1 have the same seed, 7")
    # in one build is enough
    refused(compare(tmp_path / "b", "padding", change=lambda *c: {"seed": 1} if c[:2] == ("host-1", "candidate") else {}), "host-0 and host-1 have the same seed, 1")
    refused(report(tmp_path / "c", change=lambda *c: {"seed": 7}), "host-0 and host-1 have the same seed, 7")


def test_a_repeat_in_the_folder_of_the_first_runs_is_refused(tmp_path):
    """It has a seed of its own. Without this, its runs could stand in for those that were lost the first time."""
    refused(compare(tmp_path, "padding", change=lambda *c: {"seed": 9} if c[:2] == ("host-0", "candidate") and c[-1] == 5 else {}), "more than one seed: 1, 9")


def test_mixed_commits_in_one_build_are_refused(tmp_path):
    other = lambda *cell: lambda *c: {"commit": "d" * 40} if c[:len(cell)] == cell else {}
    refused(compare(tmp_path / "a", "padding", change=other("host-1", "candidate", "rt2", "pair1", "idle", 3)), "more than one commit in candidate")
    refused(compare(tmp_path / "b", "padding", change=other("host-1", "base")), "more than one commit in base")
    refused(report(tmp_path / "c", change=other("host-1")), "more than one commit")
    r = compare(tmp_path / "d", "padding", {"rt2": 140})
    all_say(r, "KEPT")
    for h in ("host-0", "host-1"):
        for build in ("base", "candidate"):
            assert f"{h} {build}: commit {COMMIT[build,]}, seed {SEEDS[h]}\n" in r.stdout


@pytest.mark.parametrize("commit", ["unknown", "a" * 40 + "-dirty", ""])
def test_a_commit_that_is_not_known_is_refused(tmp_path, commit):
    refused(report(tmp_path, change=lambda *c: {"commit": commit}), "is not a commit")


def test_an_index_that_cannot_be_read_is_refused(tmp_path):
    report(tmp_path)
    folders = tmp_path / "host-0", tmp_path / "host-1"
    path = folders[1] / "index.csv"
    good = path.read_text()
    for text, says in ((good.replace("seed", "sed"), "is not an index"), (good + "aws,rt2,ring4", "is not an index"), (good + good.splitlines()[1], "is there twice")):
        path.write_text(text)
        refused(table(*folders), says)
    path.unlink()
    refused(table(*folders), "no index.csv in")

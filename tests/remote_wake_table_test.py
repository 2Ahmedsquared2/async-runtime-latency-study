"""scripts/remote_wake_table.py on made-up records. By hand: a hop of 280 ns over one of 100 ns is 2.80x, and 100 over 80 is 1.25x."""
import json, os, shutil, subprocess, sys

import pytest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import remote_wake_table  # noqa: E402

LAYOUTS = ("ring4", "pairs2", "pair1", "pair1-busy", "fanin")
LOADS = ("idle", "expected", "burst", "peak")
PARK = "rt2 idle=park"
# ns for a hop. At peak each makes 1e9 / hop hops a second, and pairs2 twice as many.
HOP = {"floor": 100, "tokio": 9000, "smol": 8500, "glommio": 20_000, "monoio": 10_000, "compio": 10_100, "rt2": 280, PARK: 8700}
NEAR = {"rt2": 104}      # within 1.1x of the floor in every cell
COMMIT = {(): "a" * 40, ("base",): "b" * 40, ("candidate",): "c" * 40}
SEEDS = {"host-0": 1, "host-1": 2, "host-2": 3}
SHA = {(): "1" * 64, ("base",): "2" * 64, ("candidate",): "3" * 64}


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
    A run that failed has a record, a line in the status file and no row in the index, as knob_sweep.sh leaves it. change may also give `text` for the whole
    file, `commit`, `seed` and `sha` for the row of the run, and row=False for no row. False leaves only the line in the status file, and "nothing" not even that."""
    rows, failed = [], []
    for t in trials:
        for layout in LAYOUTS:
            for load in LOADS:
                ns = next(d[k] for d in (hop, HOP) for k in ((t, layout, load), (t, layout), t) if k in d)
                for r in range(1, reps + 1):
                    more = change(*where, t, layout, load, r) if change else {}
                    if more == "nothing":
                        continue
                    if more is False:
                        failed.append(f"FAILED {t.replace(' ', '-')}/{layout}-{load}/rep{r} (stopped after 63.5s)\n")
                        continue
                    f = folder / "aws" / t.replace(" ", "-") / f"{layout}-{load}" / f"rep{r}.json"
                    f.parent.mkdir(parents=True, exist_ok=True)
                    rec = record(t, layout, load, ns * (1 + (r - (reps + 1) / 2) * spread))
                    more = dict(more or {})
                    row, commit, seed = more.pop("row", True), more.pop("commit", COMMIT[where[1:]]), more.pop("seed", SEEDS[where[0]])
                    sha = more.pop("sha", SHA[where[1:]])
                    # no two runs are the same to the last digit
                    f.write_text(more.pop("text", None) or json.dumps(rec | {"clock_read_ns": 20 + r / 100, "at": str(folder)} | more))
                    if row and more.get("failed") is None:
                        rows.append(f"aws,{t.replace(' ', '-')},{layout}-{load},{r},{commit},{seed},{sha}\n")
                    else:
                        failed.append(f"FAILED {t.replace(' ', '-')}/{layout}-{load}/rep{r}\n")
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "index.csv").write_text("label,trial,workload,rep,commit,seed,bin_sha256\n" + "".join(rows))
    (folder / "status-aws.txt").write_text("".join(failed))


def table(*args, runs=5, hosts=2):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/remote_wake_table.py"), "--runs", str(runs), "--hosts", str(hosts), *map(str, args)], capture_output=True, text=True)


def report(tmp_path, hop={}, change=None, hosts=("host-0", "host-1"), reps=5, only=tuple(HOP), spread=0.001, runs=None, planned=None):
    """change: called with (host, trial, layout, load, run from 1); gives fields of the record to replace, or False for no record.
    hop may be {host: {...}}. runs and planned: the planned runs and hosts, when they are not the ones written."""
    for h in hosts:
        write(tmp_path / h, only, hop.get(h, hop), change, reps, spread, (h,))
    return table(*(tmp_path / h for h in hosts), runs=runs or reps, hosts=planned or len(hosts))


def compare(tmp_path, what, candidate={}, change=None, hosts=("host-0", "host-1"), reps=5, spread=0.001, runs=None, planned=None):
    """The base is as in HOP. change: called with (host, build, trial, layout, load, run)."""
    for h in hosts:
        write(tmp_path / h / "base", ("floor", "rt2", PARK), {}, change, reps, spread, (h, "base"))
        write(tmp_path / h / "candidate", ("rt2", PARK), candidate.get(h, candidate), change, reps, spread, (h, "candidate"))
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
    assert r.stdout.count(f'FAILED tokio ring4-idle, 2 of 7 runs: "{LOST}"\n') == 2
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
    one, two, copy = host / "aws/tokio/ring4-idle/rep1.json", other / "aws/tokio/ring4-idle/rep2.json", other / "aws/tokio/rep3.json"
    good = json.loads(one.read_text())
    # with other white space and in another order it is still the same run
    for same in (one.read_text(), json.dumps(good, indent=1), json.dumps(dict(reversed(good.items())))):
        two.write_text(same)
        refused(table(host, other), "are the same record")
    two.unlink()
    no_failed = {k: v for k, v in good.items() if k != "failed"}
    for text in ["{", "[]", *map(json.dumps, ({"runtime": "tokio"}, no_failed, good | {"layout": "pair2"}, good | {"load": "busy"}, good | {"runtime": "async-std"},
                                              good | {"knobs": {"idle": "park"}}, good | {"nodes": []}))]:
        copy.write_text(text)
        refused(table(host, other), "rep3.json is not a record of remote_wake")
    copy.unlink()
    # a file that is no record, also by a path that is short
    for name in ("notes.json", "rep1.json", "aws/tokio/ring4-idle/rep0.json", "aws/tokio/ring4-idle/copy.json"):
        (other / name).write_text("{}")
        r = subprocess.run([sys.executable, os.path.abspath(os.path.join(ROOT, "scripts/remote_wake_table.py")), "--runs", "5", "--hosts", "2", "host-0", "host-1"],
                           capture_output=True, text=True, cwd=tmp_path)
        refused(r, f"{name} is not a record of remote_wake")
        (other / name).unlink()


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
    "failed": ({"failed": LOST}, f'1 failed ("{LOST}")'),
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
    gone = {("base", "rt2", "pair1", "idle", 6): {"failed": LOST}, ("base", PARK, "pair1", "idle", 6): False, ("base", "floor", "fanin", "peak", 6): False}
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: gone.get(c, {}), reps=6, spread=0)
    all_say(r, "KEPT")
    assert r.stdout.count(f'FAILED rt2 of base pair1-idle, 1 of 6 runs: "{LOST}"\n') == 2
    assert r.stdout.count("FAILED rt2 idle=park of base pair1-idle, 1 of 6 runs: no record\n") == 2
    assert r.stdout.count("FAILED floor of base fanin-peak, 1 of 6 runs: no record\n") == 2
    assert "| 280 / 560 (1 lost) |" in r.stdout and "| 1000.000 (1 lost) |" in r.stdout


@pytest.mark.parametrize("how", [False, "nothing"])
def test_the_first_question_shows_a_cell_and_a_trial_without_any_record(tmp_path, how):
    r = report(tmp_path, change=lambda h, t, a, b, n: how if t == "tokio" or (t, a, b) == (PARK, "ring4", "idle") else {}, spread=0)
    text = all_say(r, "NO RESULT")
    assert "tokio is missing in ring4-idle" in text and f"{PARK} is missing in ring4-idle: none of the 5 runs planned" in text
    assert r.stdout.count(f"FAILED {PARK} ring4-idle, 5 of 5 runs: no record\n") == 2
    assert r.stdout.count("FAILED tokio in every layout and load, 5 of 5 runs of each: no record\n") == 2
    rows = r.stdout.splitlines()
    assert sum(l.startswith(f"| {PARK} | 0, 5, 5, 5 of 5, 5, 5, 5 | - (5 lost) | 8700 / 17400 |") for l in rows) == 2
    assert rows.count("| tokio | 0, 0, 0, 0 of 5, 5, 5, 5 | - (5 lost) | - (5 lost) | - (5 lost) | - (5 lost) | - (5 lost) |") == 5 * 2


# What is lost, and what the page says of it for `--decide padding` with a candidate that is twice as fast. Written down before the first run of this test.
#   In a cell that decides: NO RESULT, whoever lost it. Elsewhere: OPEN when it is rt2 of the candidate, parked or not, and KEPT otherwise.
PLACES = {      # of a run and of a cell, and of a trial
    ("candidate", "deciding"): (("candidate", "rt2", "fanin-burst"), ("candidate", "rt2"), "NO RESULT"),
    ("candidate", "not deciding"): (("candidate", "rt2", "pair1-idle"), ("candidate", PARK), "OPEN"),
    ("base", "deciding"): (("base", "rt2", "fanin-burst"), ("base", "rt2"), "NO RESULT"),
    ("base", "not deciding"): (("base", "rt2", "pair1-idle"), ("base", PARK), "KEPT"),
    ("control", "deciding"): (("base", "floor", "pairs2-peak"), ("base", "floor"), "NO RESULT"),
    ("control", "not deciding"): (("base", "floor", "fanin-peak"), ("candidate", "floor"), "KEPT"),
}


@pytest.fixture(scope="module")
def good_hosts(tmp_path_factory):
    at = tmp_path_factory.mktemp("good")
    for h in ("host-0", "host-1"):
        for build, hop in (("base", {}), ("candidate", {"rt2": 140})):
            write(at / h / build, ("floor", "rt2", PARK), hop, None, 5, 0.001, (h, build))
    all_say(table("--decide", "padding", at / "host-0", at / "host-1"), "KEPT")
    return at


@pytest.mark.parametrize("place", PLACES, ids=" ".join)
@pytest.mark.parametrize("how", ["no record", "fault", "FAILED line", "nothing"])
@pytest.mark.parametrize("much", ["run", "cell", "trial"])
def test_what_is_lost_and_what_is_said_of_it(good_hosts, tmp_path, much, how, place):
    cell, whole, wanted = PLACES[place]
    build, trial = (whole if much == "trial" else cell)[:2]
    at = {f"{a}-{b}" for a in LAYOUTS for b in LOADS} if much == "trial" else {cell[2]}
    # the files are links to the good ones, so each is replaced and never written to
    shutil.copytree(good_hosts / "host-1", tmp_path / "host-1", copy_function=os.link)
    folder, name = tmp_path / "host-1" / build, trial.replace(" ", "-")
    gone = [(wl, n) for wl in sorted(at) for n in range(1, 2 if much == "run" else 6)]
    for wl, n in gone:
        f = folder / "aws" / name / wl / f"rep{n}.json"
        text = f.read_text()
        f.unlink()
        if how == "fault":
            f.write_text(json.dumps(json.loads(text) | {"failed": LOST}))
    index, status = folder / "index.csv", folder / "status-aws.txt"
    rows = index.read_text().splitlines(True)
    index.unlink(), status.unlink()
    index.write_text("".join(r for r in rows if how == "no record" or not any(r.startswith(f"aws,{name},{wl},{n},") for wl, n in gone)))
    status.write_text("".join(f"FAILED {name}/{wl}/rep{n}\n" for wl, n in gone) if how in ("fault", "FAILED line") else "")

    r = table("--decide", "padding", good_hosts / "host-0", tmp_path / "host-1")
    got = said(r)
    assert got["host-0"].startswith("KEPT") and got["host-1"].startswith(wanted), got["host-1"]
    assert got["ALL"].startswith("KEPT" if wanted == "KEPT" else "NO RESULT")
    n, wl = len(gone) // len(at), min(at)
    if how != "fault" and much == "trial" and (build, trial) in (("base", PARK), ("candidate", "floor")):      # not used by this comparison
        notes = [l.split(": ", 2)[2].split(", ") for l in r.stdout.splitlines() if l.startswith(f"NOTE {build}: not run, or all lost, and not used here: ")]
        assert len(notes) == 2 and trial in notes[1] and f"FAILED {trial} of {build}" not in r.stdout
    elif how != "fault" and much == "trial":
        assert r.stdout.count(f"FAILED {trial} of {build} in every layout and load, 5 of 5 runs of each: no record\n") == 1
    else:
        why = json.dumps(LOST) if how == "fault" else "no record"
        assert all(r.stdout.count(f"FAILED {trial} of {build} {x}, {n} of 5 runs: {why}\n") == 1 for x in at), r.stdout
    if wanted == "OPEN":
        assert (f"{trial} {wl}, {n} run" if how == "fault" else f"; lost in candidate: {trial} {wl}, {n} of 5 runs") in got["host-1"]
        assert all(got["host-1"].count(f"{trial} {x}, ") == 1 for x in at)      # as a fault or as lost, not as both
    if n == 5:
        tables = r.stdout.split(f"host-1 {build}: commit")[1].split("host-1 candidate: commit")[0]
        assert any(l.startswith(f"| {trial} | ") and "- (5 lost)" in l for l in tables.splitlines()), tables


def test_a_trial_of_the_candidate_that_was_never_run_is_not_kept(tmp_path):
    """rt2 that parks is in neither the records nor the status file, on both hosts."""
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, b, t, *_: "nothing" if (b, t) == ("candidate", PARK) else {})
    assert f"; lost in candidate: {PARK} fanin-burst, 5 of 5 runs, " in all_say(r, "OPEN")


def test_a_short_run_of_the_candidate_is_a_lost_one_in_every_cell(tmp_path):
    few = lambda build: lambda h, *c: {"count": 9_999} if c == (build, PARK, "pair1", "idle", 2) else {}
    assert f"; lost in candidate: {PARK} pair1-idle, 1 of 5 runs" in all_say(compare(tmp_path / "a", "padding", {"rt2": 140}, few("candidate")), "OPEN")
    all_say(compare(tmp_path / "b", "padding", {"rt2": 140}, few("base")), "KEPT")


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


def test_a_run_number_above_the_plan_is_refused(tmp_path):
    """Also with as many runs as planned: a seventh in the place of a lost third would hide the loss."""
    refused(compare(tmp_path / "a", "padding", {"rt2": 140}, reps=7, runs=6), "rep7.json is a run above the 6 planned")
    refused(compare(tmp_path / "b", "padding", {"rt2": 140}, lambda h, *c: False if c[-1] == 3 else {}, reps=7, runs=6), "rep7.json is a run above the 6 planned")
    refused(report(tmp_path / "c", NEAR, lambda *c: False if c[-1] == 7 else {}, reps=7, runs=6), "rep7 is a run above the 6 planned")


def test_more_runs_than_planned_are_no_result(tmp_path):
    """Copies of the runs in another folder, which the index does not have."""
    report(tmp_path, NEAR)
    for h in ("host-0", "host-1"):
        shutil.copytree(tmp_path / h / "aws", tmp_path / h / "again")
        for f in (tmp_path / h / "again").rglob("*.json"):
            f.write_text(json.dumps(json.loads(f.read_text()) | {"at": str(f)}))
    assert "rt2 has 10 runs in ring4-idle, more than the 5 planned" in all_say(table(tmp_path / "host-0", tmp_path / "host-1"), "NO RESULT")


@pytest.mark.parametrize("how, says", [("label", "more than one label: again, aws"), ("folder", "more than one index.csv"), ("trial", "is not a record of remote_wake"),
                                       ("cell", "holds a run of rt2 in ring4-idle")])
def test_a_lost_run_that_was_made_again_elsewhere_in_the_folder_is_refused(tmp_path, how, says):
    """Run 1 of a cell that decides is lost, and another with the same seed stands beside it: under a second label, in a second sweep, as a trial of another name, or in the folder of another trial."""
    lost = lambda h, *c: False if (h, *c) == ("host-1", "candidate", "rt2", "ring4", "idle", 1) else {}
    assert said(compare(tmp_path, "padding", {"rt2": 140}, lost))["host-1"].startswith("NO RESULT")
    folder, wl = tmp_path / "host-1/candidate", "ring4-idle/rep1.json"
    head, row = (folder / "index.csv").read_text().splitlines(True)[0], f"rt2,ring4-idle,1,{COMMIT['candidate',]},{SEEDS['host-1']},{SHA['candidate',]}\n"
    more, at = folder, {"label": "again/rt2", "folder": "second/aws/rt2", "trial": "aws/rt2-idle=never_park", "cell": "aws/tokio"}[how]
    if how == "folder":
        more = folder / "second"
        more.mkdir()
        (more / "index.csv").write_text(head + "aws," + row)
        (more / "status-aws.txt").write_text("")
    elif how == "label":
        (folder / "status-again.txt").write_text("")
        with open(folder / "index.csv", "a") as f:
            f.write("again," + row)
    (folder / at / "ring4-idle").mkdir(parents=True)
    (folder / at / wl).write_text(json.dumps(record("rt2", "ring4", "idle", 140) | {"at": "again"}))
    refused(table("--decide", "padding", tmp_path / "host-0", tmp_path / "host-1"), says)


def test_a_line_for_a_run_that_nobody_planned_is_refused(tmp_path):
    """Of the status file and of the index. Without a record it would be read and forgotten."""
    compare(tmp_path, "padding", {"rt2": 140})
    folder, hosts = tmp_path / "host-1/candidate", (tmp_path / "host-0", tmp_path / "host-1")
    for run in ("rt2-parked/ring4-idle/rep1", "rt2/ring4-busy/rep1"):
        (folder / "status-aws.txt").write_text(f"FAILED {run}\n")
        refused(table("--decide", "padding", *hosts), f"{run} is not a run of remote_wake")
    (folder / "status-aws.txt").write_text("")
    good = (folder / "index.csv").read_text()
    for run, says in (("rt2-parked,ring4-idle,1", "is not a run of remote_wake"), ("rt2,ring4-idle,x", "is not a run of remote_wake"), ("rt2,ring4-idle,6", "is a run above the 5 planned")):
        (folder / "index.csv").write_text(good + f"aws,{run},{COMMIT['candidate',]},{SEEDS['host-1']},{SHA['candidate',]}\n")
        refused(table("--decide", "padding", *hosts), says)


@pytest.mark.parametrize("name", ["status-aws.txt", "status.txt", "status-again.txt"])
def test_a_run_that_failed_and_was_repeated_in_its_place_is_refused(tmp_path, name):
    compare(tmp_path, "padding", {"rt2": 140})
    hosts, status = (tmp_path / "host-0", tmp_path / "host-1"), tmp_path / "host-1/candidate/status-aws.txt"
    status.unlink()
    refused(table("--decide", "padding", *hosts), "no status file")
    for line in ("FAILED rt2/ring4-idle/rep3", "FAILED rt2/pair1-idle/rep3 (stopped after 63.5s)"):
        status.with_name(name).write_text(f"exit=0 phase=results\n{line}\n")
        refused(table("--decide", "padding", *hosts), "failed and is in index.csv")
    status.with_name(name).write_text("FAILED something else\n")
    refused(table("--decide", "padding", *hosts), "is not a status file of knob_sweep.sh")
    status.with_name(name).write_text("exit=0 phase=results\n")
    all_say(table("--decide", "padding", *hosts), "KEPT")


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
            assert f"{h} {build}: commit {COMMIT[build,]}, binary {SHA[build,]}, seed {SEEDS[h]}\n" in r.stdout


def test_two_builds_that_are_one_are_refused(tmp_path):
    """One checkout, or one binary, measured twice. The candidate is faster, so without this it would be KEPT."""
    refused(compare(tmp_path / "a", "padding", {"rt2": 140}, lambda *c: {"commit": "a" * 40}), "base and candidate have the same commit")
    refused(compare(tmp_path / "b", "padding", {"rt2": 140}, lambda *c: {"sha": "1" * 64}), "base and candidate have the same binary")
    # on one host is enough
    one = lambda *c: {"sha": SHA["base",]} if c[:2] == ("host-1", "candidate") else {}
    refused(compare(tmp_path / "c", "padding", {"rt2": 140}, one), "base and candidate have the same binary")


def test_two_binaries_in_one_build_are_refused(tmp_path):
    other = lambda *cell: lambda *c: {"sha": "4" * 64} if c[:len(cell)] == cell else {}
    refused(compare(tmp_path / "a", "padding", change=other("host-1", "candidate", "rt2", "pair1", "idle", 3)), "more than one binary")
    refused(report(tmp_path / "b", change=other("host-1", "smol")), "more than one binary")
    # each host may have built its own
    r = report(tmp_path / "c", change=other("host-1"))
    all_say(r, "GO ON")
    assert f"host-1: commit {COMMIT[()]}, binary {'4' * 64}, seed 2\n" in r.stdout


@pytest.mark.parametrize("row, says", [({"sha": "unknown"}, "is not a sha256"), ({"sha": ""}, "is not a sha256"), ({"seed": '"1\nDECISION ALL: STOP"'}, "is not a seed")])
def test_an_index_with_another_hash_or_seed_is_refused(tmp_path, row, says):
    refused(report(tmp_path, change=lambda *c: row), says)


# ---- figures that are none ----

BAD = {"nan": float("nan"), "infinite": float("inf"), "zero": 0, "negative": -5, "true": True, "text": "280", "null": None, "400 digits": 10 ** 400}


@pytest.mark.parametrize("field", ["p50", "p99", "count", "hops_per_s", "measure_s", "wake_p50_ns", "clock_read_ns"])
@pytest.mark.parametrize("bad", BAD)
def test_a_figure_that_is_none_is_no_record(field, bad):
    good = record("rt2", "ring4", "idle", 280)
    assert remote_wake_table.record(json.dumps(good))
    with pytest.raises(remote_wake_table.NO_RECORD):
        remote_wake_table.record(json.dumps(good | {field: BAD[bad]}))


@pytest.mark.parametrize("change", [{"warmup_s": -1}, {"warmup_s": float("nan")}, {"send_late_p99_ns": "late"}, {"send_late_p99_ns": float("nan")}, {"failed": ["x"]}, {"failed": ""},
                                    {"cpus": 5}, {"cpus": [1, 2, "3"]}, {"shared_core": 0}, {"count": 1e6}, {"nodes": 4}, {"nodes": [{"hops": 1, "hop_p50_ns": float("nan")}] * 4},
                                    {"nodes": [{"hops": 0, "hop_p50_ns": 0}] * 4}])
def test_a_record_with_another_type_in_it_is_no_record(change):
    good = record("rt2", "pairs2", "burst", 280)
    assert remote_wake_table.record(json.dumps(good))
    with pytest.raises(remote_wake_table.NO_RECORD):
        remote_wake_table.record(json.dumps(good | change))


@pytest.mark.parametrize("change", [{"p50": float("nan")}, {"p50": 0}, {"p50": 10 ** 400}, {"text": "[" * 1_000_000}, {"text": "[]"}], ids=["nan", "zero", "large", "deep", "list"])
def test_a_run_with_no_record_in_its_file_is_lost(tmp_path, change):
    """One run of a cell that decides. Before, a NaN or a zero could give KEPT, and the other three ended in a traceback or were refused."""
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: change if c == ("candidate", "rt2", "ring4", "idle", 2) else {})
    assert "rt2 of candidate has 4 runs in ring4-idle that count, 1 failed (its record cannot be read)" in all_say(r, "NO RESULT")


def test_what_a_record_says_stays_in_its_line(tmp_path):
    trick = "x\nDECISION ALL: STOP: the same on every host"
    r = report(tmp_path, change=lambda h, t, a, b, n: {"failed": trick} if (a, b, n) == ("ring4", "idle", 1) else {})
    all_say(r, "NO RESULT")
    assert sum(l.startswith("DECISION ALL") for l in r.stdout.splitlines()) == 1 and json.dumps(trick) in r.stdout


def test_hosts_with_other_times_are_no_result(tmp_path):
    for i, times in enumerate(({"measure_s": 0.3}, {"warmup_s": 0.1})):
        got = said(compare(tmp_path / str(i), "padding", {"rt2": 140}, lambda *c: times if c[0] == "host-1" else {}))
        assert got["host-0"].startswith("KEPT") and got["host-1"].startswith("KEPT") and got["ALL"] == "NO RESULT: the hosts have different times"
    # each host has CPUs of its own
    all_say(compare(tmp_path / "c", "padding", {"rt2": 140}, lambda h, b, t, a, *_: {"cpus": [6, 7, 8] if a == "pair1" else [6, 7, 9, 10, 8]} if h == "host-1" else {}), "KEPT")


# ---- a fault of the candidate, wherever it was run ----

@pytest.mark.parametrize("trial, layout", [("rt2", "pair1-busy"), ("rt2", "pair1"), (PARK, "ring4"), (PARK, "pair1")])
def test_a_fault_of_the_candidate_in_any_cell_prevents_kept(tmp_path, trial, layout):
    """One run on one host. As the program leaves it when a runtime panicked: no figures."""
    bare = {"failed": "rt2: a runtime panicked", "nodes": [], "p50": None, "p99": 0, "count": 0, "hops_per_s": None, "wake_mean_ns": None}
    at = lambda h, *c: bare if (h, *c) == ("host-1", "candidate", trial, layout, "peak", 6) else {}
    for h in ("host-0", "host-1"):
        write(tmp_path / h / "base", ("floor", "rt2"), {}, None, 6, 0.001, (h, "base"))
        write(tmp_path / h / "candidate", ("rt2", PARK), {"rt2": 140}, at, 6, 0.001, (h, "candidate"))
    got = said(table("--decide", "padding", tmp_path / "host-0", tmp_path / "host-1", runs=6))
    assert got["host-0"].startswith("KEPT") and got["ALL"].startswith("NO RESULT: the hosts disagree")
    assert got["host-1"].startswith("OPEN") and f"; fault of candidate: {trial} {layout}-peak, 1 run" in got["host-1"]


def test_a_loss_of_the_base_or_the_control_elsewhere_does_not_block(tmp_path):
    gone = {("base", "rt2", "pair1", "idle", 6): {"failed": LOST}, ("base", "floor", "pair1", "idle", 6): {"failed": LOST}, ("base", PARK, "ring4", "idle", 6): {"text": " ", "row": False},
            ("base", "rt2", "pair1", "peak", 6): {"row": False}, ("base", "rt2", "pair1", "burst", 6): False}
    text = all_say(compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: gone.get(c, {}), reps=6), "KEPT")
    assert "fault" not in text and "lost" not in text


@pytest.mark.parametrize("trial, layout", [("rt2", "pair1-busy"), ("rt2", "pair1"), (PARK, "ring4"), (PARK, "pair1")])
@pytest.mark.parametrize("how", ["no record", "cut off", "did not end"])
def test_a_run_of_the_candidate_that_nobody_can_say_anything_of_prevents_kept(tmp_path, trial, layout, how):
    """A crash or a hang leaves no record, and what ended the run is not known."""
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: GONE[how][0] if c == ("candidate", trial, layout, "peak", 6) else {}, reps=6)
    text = all_say(r, "OPEN")
    assert text.endswith(f"; lost in candidate: {trial} {layout}-peak, 1 of 6 runs"), text


def test_a_lost_run_of_the_candidate_leaves_not_kept_as_it_is(tmp_path):
    r = compare(tmp_path, "padding", {}, lambda h, *c: False if c == ("candidate", "rt2", "pair1", "idle", 6) else {}, reps=6)
    assert "; lost in candidate: rt2 pair1-idle, 1 of 6 runs" in all_say(r, "NOT KEPT")


def test_a_fault_leaves_not_kept_as_it_is(tmp_path):
    r = compare(tmp_path, "padding", {}, lambda h, *c: {"failed": LOST} if c == ("candidate", "rt2", "pair1", "idle", 6) else {}, reps=6)
    assert "; fault of candidate: rt2 pair1-idle, 1 run" in all_say(r, "NOT KEPT")


# ---- how sure an answer is ----

def test_not_kept_needs_the_whole_interval_under_the_limit(tmp_path):
    """1.08x that may as well be 1.2x: the runs could not tell."""
    text = all_say(compare(tmp_path / "a", "padding", {("rt2", "ring4", "idle"): 260}, spread=0.05), "OPEN")
    assert "ring4-idle 1.08x" in text
    # surely faster, and still not by 1.1x: 280 over 258, in runs from 1.05x to 1.12x
    some = lambda h, *c: {"p50": 258 + 4 * (c[4] - 3)} if c[:4] == ("candidate", "rt2", "ring4", "idle") else {}
    assert "ring4-idle 1.09x (1.05 to 1.12)" in all_say(compare(tmp_path / "c", "padding", {}, some), "OPEN")
    # a layout that does not decide is not asked
    wide = lambda h, *c: {"p50": 260 * (1 + (c[4] - 3) * 0.05)} if c[:4] == ("candidate", "rt2", "fanin", "idle") else {}
    all_say(compare(tmp_path / "b", "padding", {}, wide), "NOT KEPT")


def test_kept_needs_one_cell_that_all_hosts_have_in_common(tmp_path):
    apart = {"host-0": {("rt2", "ring4", "idle"): 200}, "host-1": {("rt2", "pairs2", "peak"): 200}}
    got = said(compare(tmp_path / "a", "padding", apart))
    assert got["host-0"].startswith("KEPT") and got["host-1"].startswith("KEPT")
    assert got["ALL"] == "NO RESULT: the hosts disagree: each keeps the change for another cell"
    apart["host-1"]["rt2", "ring4", "idle"] = 200
    all_say(compare(tmp_path / "b", "padding", apart), "KEPT")


def test_the_clock_and_the_tail_are_notes(tmp_path):
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, b, t, *c: {"p99": 1120} if (b, t, *c[:2]) == ("candidate", "rt2", "ring4", "idle") else {})
    all_say(r, "KEPT")
    for h in ("host-0", "host-1"):
        for b in ("base", "candidate"):
            assert f"NOTE {h} {b}: one read of the clock costs 20.0 ns\n" in r.stdout
        assert f"NOTE {h}: hop p99, base over candidate, decides nothing: ring4-idle 0.50x, ring4-expected 2.00x, " in r.stdout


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


# ---- what is printed of lost runs, and refusals on one line ----

def test_a_short_run_is_shown_as_lost(tmp_path):
    """Of the base in a cell that no ratio uses: the answer stays KEPT, and the run is named."""
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, *c: {"count": 9_999} if c == ("base", "rt2", "pair1", "idle", 2) else {}, spread=0)
    all_say(r, "KEPT")
    assert r.stdout.count("FAILED rt2 of base pair1-idle, 1 of 5 runs: under 10000 hops\n") == 2
    assert "| 280 / 560 (1 lost) |" in r.stdout


def test_a_short_run_is_counted_once_in_the_answer(tmp_path):
    short = lambda h, *c: {"count": 9_999} if c[:4] == ("rt2", "ring4", "idle", 2) else {}
    text = all_say(report(tmp_path, change=short), "NO RESULT")
    assert text.count("rt2 has ") == 1 and "failed" not in text


def test_trials_that_two_builds_do_not_need_stand_in_one_line(tmp_path):
    r = compare(tmp_path, "padding", {"rt2": 140})
    all_say(r, "KEPT")
    assert "FAILED" not in r.stdout
    for build, trials in (("base", "tokio, smol, glommio, monoio, compio"), ("candidate", "floor, tokio, smol, glommio, monoio, compio")):
        assert r.stdout.count(f"NOTE {build}: not run, or all lost, and not used here: {trials}\n") == 2


@pytest.mark.parametrize("build, trial", [("candidate", PARK), ("base", "rt2")])
def test_a_used_trial_that_was_never_run_is_a_failure_and_no_note(tmp_path, build, trial):
    r = compare(tmp_path, "padding", {"rt2": 140}, lambda h, b, t, *_: "nothing" if (b, t) == (build, trial) else {})
    assert r.stdout.count(f"FAILED {trial} of {build} in every layout and load, 5 of 5 runs of each: no record\n") == 2


@pytest.mark.parametrize("where", ["status", "index"])
def test_a_run_number_of_many_digits_is_refused(tmp_path, where):
    report(tmp_path)
    at, rep = tmp_path / "host-1", "1" * 5000
    with open(at / ("status-aws.txt" if where == "status" else "index.csv"), "a") as f:
        f.write(f"FAILED rt2/ring4-idle/rep{rep}\n" if where == "status" else f"aws,rt2,ring4-idle,{rep},{COMMIT[()]},2,{SHA[()]}\n")
    r = table(tmp_path / "host-0", at)
    refused(r, "is not a run of remote_wake")
    assert "Traceback" not in r.stderr


@pytest.mark.parametrize("line", ['"x\nDECISION ALL: KEPT: the same on every host",rt2,ring4-idle,1', 'aws,"x\nDECISION ALL: KEPT: the same on every host",ring4-idle,1', "aws,\x1b[31mrt2,ring4-idle,1"])
def test_a_refusal_is_one_line_and_prints_no_control_character(tmp_path, line):
    report(tmp_path)
    with open(tmp_path / "host-1/index.csv", "a") as f:
        f.write(f"{line},{COMMIT[()]},2,{SHA[()]}\n")
    r = table(tmp_path / "host-0", tmp_path / "host-1")
    assert r.returncode == 2 and not r.stdout and len(r.stderr.splitlines()) == 1 and "\x1b" not in r.stderr, r.stderr

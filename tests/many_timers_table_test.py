"""scripts/many_timers_table.py on made-up records. By hand: 210 ns for rt2 over 200 ns for the best of the others is 1.05x."""
import itertools, json, os, subprocess, sys

import pytest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
COST = {"tokio": 200, "smol": 300, "glommio": 400, "monoio": 260, "compio": 500, "rt2": 210}
EARLY = "9980 timeouts fired early, by up to 510000000 ns"
PARK = "rt2 idle=park"
SIZES = (100, 1000, 10_000)


def record(trial, timers, order, cost, **more):
    runtime, _, knob = trial.partition(" ")
    knobs = dict([knob.split("=")]) if knob else {}
    r = {"runtime": runtime, "workload": f"timers-{timers}-{order}", "timers": timers, "order": order, "warmup_s": 1.0, "measure_s": 10.0,
         "knobs": {"pin_core": 2, **knobs}, "sender_cpu": 3, "failed": EARLY if runtime == "compio" else None, "rearm_ns": cost,
         "flood_timed_ns": None if cost is None else cost + 300.0, "flood_control_ns": 300.0, "flood_messages": 4_000_000, "count": 80_000, "p50": 40_000, "p99": 90_000,
         "delay_control_count": 80_000, "delay_control_p50_ns": 30_000, "delay_control_p99_ns": 80_000, "send_late_p99_ns": 300,
         "inside_timed_max_ns": 50_000, "inside_control_max_ns": 20_000}
    return r | more


def write(tmp_path, cost={}, change=None, hosts=("host-0",), reps=7, only=tuple(COST), sizes=(10_000,), spread=0.001):
    """cost: {trial or (trial, timers) or (host, trial, order): ns, or one figure for each run}. The runs lie evenly around it, so it is their median.
    change: called with (host, trial, timers, order, run from 1); gives fields of the record to replace, or False for no record."""
    for h in hosts:
        for t in only:
            for n in sizes:
                for o in ("usual", "mixed"):
                    c = cost.get((h, t, o), cost.get((t, n), cost.get(t, COST.get(t, 210))))
                    for r in range(1, reps + 1):
                        ns = c[r - 1] if isinstance(c, (list, tuple)) else c * (1 + (r - (reps + 1) / 2) * spread)
                        more = change(h, t, n, o, r) if change else {}
                        if more is False:
                            continue
                        f = tmp_path / h / t.replace(" ", "-") / f"timers-{n}-{o}" / f"rep{r}.json"
                        f.parent.mkdir(parents=True, exist_ok=True)
                        f.write_text(json.dumps(record(t, n, o, ns, clock_read_ns=20 + r / 100 + hosts.index(h), **(more or {}))))      # no two runs are the same to the last digit


def report(tmp_path, *args, hosts=("host-0",), reps=7, planned=None, **more):
    """Write the records and score them. planned: (runs, hosts), when it is not what is there."""
    write(tmp_path, *args, hosts=hosts, reps=reps, **more)
    runs, n_hosts = planned or (reps, len(hosts))
    return table("--runs", runs, "--hosts", n_hosts, *(tmp_path / h for h in hosts))


def table(*args):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/many_timers_table.py"), *map(str, args)], capture_output=True, text=True)


def decisions(r):
    """{"host-0, usual": text, ..., "ALL": text}; the exit code goes with them."""
    got = dict(l.removeprefix("DECISION ").split(": ", 1) for l in r.stdout.splitlines() if l.startswith("DECISION "))
    assert "ALL" in got, r.stdout + r.stderr
    assert r.returncode == (1 if got["ALL"].startswith("NO RESULT") else 0), r.stdout + r.stderr
    return got


def one(r, starts):
    """The same decision for both orders of one host, and for all."""
    got = decisions(r)
    assert set(got) == {"host-0, usual", "host-0, mixed", "ALL"}, got
    for k, v in got.items():
        assert v.startswith(starts), f"{k}: {v}"
    return got["host-0, usual"]


def at_ten_thousand(trial, **more):
    return lambda h, t, n, o, r: more if t == trial and n == 10_000 else {}


# ---- the three answers ----

def test_within_the_limit_is_no_wheel(tmp_path):
    said = one(report(tmp_path), "NO WHEEL")
    assert "rt2 210.0 ns is 1.05x of tokio 200.0 ns" in said and "95% interval 1.0" in said


def test_above_the_limit_is_not_within(tmp_path):
    assert "1.20x of tokio" in one(report(tmp_path, {"rt2": 240}), "NOT WITHIN 1.1")


def test_an_interval_on_both_sides_is_open(tmp_path):
    for rt2, x in ((218, "1.09"), (222, "1.11")):
        assert f"{x}x of tokio" in one(report(tmp_path / x, {"rt2": rt2}, spread=0.01), "OPEN")


def test_exactly_the_limit_is_within(tmp_path):
    one(report(tmp_path, {"rt2": 220}, spread=0), "NO WHEEL")


def test_rt2_as_the_best_is_no_wheel(tmp_path):
    assert "0.50x of tokio" in one(report(tmp_path, {"rt2": 100}), "NO WHEEL")


def test_the_interval_picks_the_best_anew_each_time(tmp_path):
    """Two low runs of eleven move the median of one runtime in under 1% of the resamples, and the lowest of five medians in over 2.5%."""
    runs = [150] * 2 + [200] * 9
    five = {t: runs for t in COST if t != "rt2"}
    ok = lambda h, t, n, o, r: {"failed": None}
    one(report(tmp_path / "five", five | {"rt2": 215}, ok, reps=11, spread=0), "OPEN")
    one(report(tmp_path / "one", {"tokio": runs, "rt2": 215}, ok, reps=11, spread=0), "NO WHEEL")


def test_only_the_cost_at_ten_thousand_decides(tmp_path):
    r = report(tmp_path, {("rt2", 100): 900, ("rt2", 1000): 900}, lambda h, t, n, o, r: {"p99": 9_000_000, "p50": 5_000_000, "flood_timed_ns": 9000.0} if t == "rt2" else {}, sizes=SIZES)
    one(r, "NO WHEEL")


def test_rt2_that_parks_does_not_decide(tmp_path):
    one(report(tmp_path / "a", {PARK: 20}, only=(*COST, PARK)), "NO WHEEL")
    one(report(tmp_path / "b", {PARK: 9000}, only=(*COST, PARK)), "NO WHEEL")
    assert "rt2 is missing" in one(report(tmp_path / "c", only=[t for t in (*COST, PARK) if t != "rt2"]), "NO RESULT")


# ---- no result ----

@pytest.mark.parametrize("gone", COST)
def test_a_missing_runtime_is_no_result(tmp_path, gone):
    assert f"{gone} is missing" in one(report(tmp_path, only=[t for t in COST if t != gone]), "NO RESULT")


def test_a_runtime_missing_at_ten_thousand_only(tmp_path):
    assert "monoio is missing" in one(report(tmp_path, change=lambda h, t, n, o, r: (t, n) != ("monoio", 10_000) and {}, sizes=SIZES), "NO RESULT")


@pytest.mark.parametrize("few", ["tokio", "compio", "rt2"])
def test_under_five_runs_is_no_result(tmp_path, few):
    """Also when no more were planned."""
    four = report(tmp_path / "4", change=lambda h, t, n, o, r: False if t == few and r > 4 else {})
    assert f"{few} has 4 runs" in one(four, "NO RESULT")
    assert f"{few} has 4 runs, under 5" in one(report(tmp_path / "all-4", reps=4), "NO RESULT")
    one(report(tmp_path / "5", reps=5), "NO WHEEL")


@pytest.mark.parametrize("short, left", [("rt2", 5), ("rt2", 19), ("tokio", 5), ("tokio", 19), ("smol", 19), ("compio", 19)])
def test_runs_that_left_no_record_are_no_result(tmp_path, short, left):
    """20 runs were planned. compio's runs fail, and a failed run is there too."""
    said = one(report(tmp_path, change=lambda h, t, n, o, r: False if t == short and r > left else {}, reps=20), "NO RESULT")
    assert f"{short} has {left} runs of the 20 planned" in said and said.count("planned") == 1, said


def test_a_run_missing_in_one_order_of_one_host(tmp_path):
    got = decisions(report(tmp_path, change=lambda h, t, n, o, r: (h, t, o, r) != ("host-1", "monoio", "mixed", 2) and {}, hosts=("host-0", "host-1")))
    assert {k for k, v in got.items() if v.startswith("NO RESULT")} == {"host-1, mixed", "ALL"}, got
    assert "monoio has 6 runs of the 7 planned" in got["host-1, mixed"]


def test_more_runs_than_planned_are_no_result(tmp_path):
    """The first runs and their repeat in one folder."""
    assert "tokio has 20 runs of the 10 planned" in one(report(tmp_path, reps=20, planned=(10, 1)), "NO RESULT")


@pytest.mark.parametrize("planned", [1, 3])
def test_another_number_of_hosts_than_planned_is_no_result(tmp_path, planned):
    got = decisions(report(tmp_path, hosts=("host-0", "host-1"), planned=(7, planned)))
    assert f"2 hosts of the {planned} planned" in got["ALL"] and got["ALL"].startswith("NO RESULT"), got


def test_only_the_runs_that_decide_must_be_complete(tmp_path):
    one(report(tmp_path, change=lambda h, t, n, o, r: False if r > 5 and (n < 10_000 or t == PARK) else {}, only=(*COST, PARK), sizes=SIZES), "NO WHEEL")


@pytest.mark.parametrize("what, least", [("count", 10_000), ("delay_control_count", 10_000), ("flood_messages", 100_000)])
def test_too_few_messages_is_no_result(tmp_path, what, least):
    """In one run of seven."""
    short = lambda x: lambda h, t, n, o, r: {what: x} if t == "smol" and r == 3 else {}
    assert f"smol has a run with {what} {least - 1}" in one(report(tmp_path / "a", change=short(least - 1)), "NO RESULT")
    one(report(tmp_path / "b", change=short(least)), "NO WHEEL")


@pytest.mark.parametrize("other", [{"warmup_s": 2.0}, {"measure_s": 9.0}, {"sender_cpu": None}, {"knobs": {"pin_core": 1}}, {"knobs": {}}])
def test_different_arguments_are_no_result(tmp_path, other):
    """Of one runtime against the others, and of one run against the rest of its runtime."""
    assert "different arguments" in one(report(tmp_path / "a", change=lambda h, t, n, o, r: other if t == "monoio" else {}), "NO RESULT")
    assert "different arguments" in one(report(tmp_path / "b", change=lambda h, t, n, o, r: other if t == "rt2" and r == 2 else {}), "NO RESULT")


def test_hosts_with_different_times_are_no_result(tmp_path):
    """The CPUs may differ from host to host."""
    two = ("host-0", "host-1")
    for i, other in enumerate(({"measure_s": 9.0}, {"warmup_s": 2.0})):
        got = decisions(report(tmp_path / str(i), change=lambda h, t, n, o, r: other if h == "host-1" else {}, hosts=two))
        assert got["ALL"].startswith("NO RESULT") and "the hosts were measured for different times" in got["ALL"], got
    got = decisions(report(tmp_path / "cpus", change=lambda h, t, n, o, r: {"sender_cpu": 7, "knobs": {"pin_core": 6}} if h == "host-1" else {}, hosts=two))
    assert got["ALL"].startswith("NO WHEEL"), got


@pytest.mark.parametrize("free", [{"sender_cpu": None}, {"knobs": {}}])
def test_a_thread_without_its_own_cpu_is_no_result(tmp_path, free):
    """In all runs alike, so no two of them differ."""
    assert "without pin_core or ARL_TIMERS_CPU" in one(report(tmp_path, change=lambda h, t, n, o, r: free), "NO RESULT")


def test_a_cost_at_or_below_zero_is_no_result(tmp_path):
    for i, ns in enumerate((0, -3.5)):
        r = report(tmp_path / str(i), change=lambda h, t, n, o, r: {"rearm_ns": ns} if t == "smol" and r == 1 else {})
        assert "smol has a run with a cost of" in one(r, "NO RESULT")


# ---- runs that failed ----

def test_a_failed_run_does_not_count(tmp_path):
    bad = lambda trial, good: lambda h, t, n, o, r: {"failed": "tasks were woken for nothing 3 times", "rearm_ns": 1.0} if t == trial and r > good else {}
    said = one(report(tmp_path / "a", {"tokio": 200}, bad("tokio", 5), spread=0), "NO WHEEL")
    assert "1.05x of tokio 200.0 ns" in said and "failed runs not counted: tokio 2" in said


def test_a_run_that_was_stopped_early_does_not_spoil_the_good_ones(tmp_path):
    """It has no cost and no paced messages."""
    stopped = {"failed": "the messages did not end", "rearm_ns": None, "flood_messages": 0, "count": 0, "delay_control_count": 0}
    said = one(report(tmp_path, change=lambda h, t, n, o, r: stopped if t == "tokio" and r > 5 else {}), "NO WHEEL")
    assert "failed runs not counted: tokio 2" in said


@pytest.mark.parametrize("bad", [1, 15, 20])
def test_a_failed_run_of_rt2_is_no_result(tmp_path, bad):
    """However many are left. An rt2 that loses timeouts is not one whose heap is good enough."""
    lost = "9999 of 10000 timeouts fired"
    said = one(report(tmp_path, change=lambda h, t, n, o, r: {"failed": lost} if t == "rt2" and r <= bad else {}, reps=20), "NO RESULT")
    assert f"rt2 has {bad} failed runs of 20 ({lost})" in said, said


def test_a_failed_run_of_rt2_counts_only_where_it_decides(tmp_path):
    fail = lambda which: lambda h, t, n, o, r: {"failed": "x"} if which(t, n) and r == 1 else {}
    for i, which in enumerate((lambda t, n: t == "rt2" and n < 10_000, lambda t, n: t == PARK)):
        one(report(tmp_path / str(i), change=fail(which), only=(*COST, PARK), sizes=SIZES), "NO WHEEL")


def test_compio_fails_and_would_change_nothing(tmp_path):
    for i, (rt2, compio, want) in enumerate([(210, 500, "NO WHEEL"), (210, 199, "NO WHEEL"), (240, 150, "NOT WITHIN 1.1")]):
        said = one(report(tmp_path / str(i), {"rt2": rt2, "compio": compio}), want)
        assert "of tokio 200.0 ns" in said and "compio does not count, its runs failed" in said and "same answer with it" in said, said


def test_compio_fails_and_would_change_the_answer(tmp_path):
    said = one(report(tmp_path, {"compio": 150}), "OPEN")
    assert "NO WHEEL without compio, whose runs failed" in said and "NOT WITHIN 1.1 with it" in said and "compio 150.0 ns" in said, said


def test_compio_that_does_not_fail_counts_like_the_others(tmp_path):
    said = one(report(tmp_path, {"compio": 150}, lambda h, t, n, o, r: {"failed": None}), "NOT WITHIN 1.1")
    assert "1.40x of compio 150.0 ns" in said and "failed" not in said


def test_failed_runs_with_no_cost_are_no_result(tmp_path):
    r = report(tmp_path, change=at_ten_thousand("compio", rearm_ns=None, flood_timed_ns=None, flood_control_ns=None))
    assert "compio has a run with a cost of none" in one(r, "NO RESULT")


# ---- each host and each order by itself ----

def test_hosts_and_orders_are_not_pooled(tmp_path):
    got = decisions(report(tmp_path, {("host-1", "rt2", "mixed"): 300}, hosts=("host-0", "host-1")))
    assert {k: v.split(":")[0] for k, v in got.items()} == {
        "host-0, usual": "NO WHEEL", "host-0, mixed": "NO WHEEL", "host-1, usual": "NO WHEEL", "host-1, mixed": "NOT WITHIN 1.1", "ALL": "OPEN"}


def test_one_without_a_result_leaves_all_without(tmp_path):
    got = decisions(report(tmp_path, change=lambda h, t, n, o, r: (t, o) != ("smol", "mixed") and {}))
    assert got["host-0, usual"].startswith("NO WHEEL") and got["host-0, mixed"].startswith("NO RESULT") and got["ALL"].startswith("NO RESULT")


def test_an_order_that_was_not_run_is_no_result(tmp_path):
    got = decisions(report(tmp_path, change=lambda h, t, n, o, r: o == "usual" and {}))
    assert got["host-0, mixed"].startswith("NO RESULT") and got["ALL"].startswith("NO RESULT")


# ---- the tables ----

def test_three_sizes_side_by_side(tmp_path):
    r = report(tmp_path, {("tokio", 100): 110, ("tokio", 1000): 150, PARK: 230}, lambda h, t, n, o, r: {"failed": "x"} if t == "smol" and n == 1000 and r == 1 else {}, only=(*COST, PARK), sizes=SIZES)
    rows = r.stdout.splitlines()
    assert "| trial | runs that count, of all | 100 | 1,000 | 10,000 |" in rows
    assert rows.count("| tokio | 7 of 7, 7 of 7, 7 of 7 | 110.0 | 150.0 | 200.0 |") == 2      # both orders
    assert rows.count("| rt2 idle=park | 7 of 7, 7 of 7, 7 of 7 | 230.0 | 230.0 | 230.0 |") == 2
    assert rows.count("| compio | 0 of 7, 0 of 7, 0 of 7 | 500.0 FAILED | 500.0 FAILED | 500.0 FAILED |") == 2
    assert sum(l.startswith("| smol | 7 of 7, 6 of 7, 7 of 7 | 300.0 | 300.") for l in rows) == 2
    # p50, p99 and the p99 of connections without a timeout, us
    assert rows.count("| tokio | 40.0 / 90.0 / 80.0 | 40.0 / 90.0 / 80.0 | 40.0 / 90.0 / 80.0 |") == 2


def test_the_longest_time_inside_a_poll(tmp_path):
    """The largest of all runs that count, with a timeout and without. A median would hide the one run with a stall."""
    def change(h, t, n, o, r):
        if t == "rt2" and n == 10_000 and r in (3, 5):
            return {"inside_timed_max_ns": 100_000 * r, "inside_control_max_ns": 7_000 * r}
        return {"inside_timed_max_ns": 9_000_000, "failed": "x"} if t == "smol" and r == 1 else {}
    rows = report(tmp_path, change=change, sizes=SIZES).stdout.splitlines()
    assert rows.count("| rt2 | 50.0 / 20.0 | 50.0 / 20.0 | 500.0 / 35.0 |") == 2
    assert rows.count("| smol | 50.0 / 20.0 | 50.0 / 20.0 | 50.0 / 20.0 |") == 2
    assert sum("longest time inside a poll" in l for l in rows if l.startswith("## ")) == 2


def test_a_size_that_was_not_run_is_shown_and_does_not_stop_the_decision(tmp_path):
    r = report(tmp_path, sizes=(100, 10_000))
    one(r, "NO WHEEL")
    assert "| tokio | 7 of 7, 0 of 0, 7 of 7 | 200.0 | - | 200.0 |" in r.stdout


def test_a_late_sender_takes_the_delay_and_not_the_cost(tmp_path):
    """90 us at p99 and 80 us without a timeout: the limit is 10 us. With 800 us and more it is a tenth of the lower one."""
    row = lambda r: next(l for l in r.stdout.splitlines() if l.startswith("| tokio | ") and (l.count("/") == 2 or "SENT LATE" in l))
    late = lambda n_late, more: lambda h, t, n, o, r: {k: v(r) if callable(v) else v for k, v in more.items()} if t == "tokio" and (r <= n_late or "p99" in more) else {}
    ok, none = "40.0 / 90.0 / 80.0", "NO RESULT: SENT LATE"
    for i, (n_late, fields, want) in enumerate([
        (10, {"send_late_p99_ns": 10_000}, ok),
        (10, {"send_late_p99_ns": 10_001}, none),
        (2, {"send_late_p99_ns": 10_001}, none),      # over a tenth of the runs
        (1, {"send_late_p99_ns": 10_001}, ok),        # a tenth
        # and that run is in no figure: the median of 102 to 110 is 106, with 101 it would be 105.5
        (1, {"send_late_p99_ns": lambda r: 10_001 if r == 1 else 300, "p99": lambda r: 100_000 + 1000 * r}, "40.0 / 106.0 / 80.0"),
        (10, {"send_late_p99_ns": 80_000, "p99": 900_000, "delay_control_p99_ns": 800_000}, "40.0 / 900.0 / 800.0"),
        (10, {"send_late_p99_ns": 80_001, "p99": 900_000, "delay_control_p99_ns": 800_000}, none),
    ]):
        r = report(tmp_path / str(i), change=late(n_late, fields), reps=10)
        assert row(r) == f"| tokio | - | - | {want} |", fields
        one(r, "NO WHEEL")


# ---- what is no input ----

def refused(r, says):
    assert r.returncode == 2 and says in r.stderr and "Traceback" not in r.stderr and "DECISION" not in r.stdout, r.stdout + r.stderr


def test_wrong_input_is_refused(tmp_path):
    write(tmp_path, only=("tokio",), reps=1)
    host, plan = tmp_path / "host-0", ("--runs", 1, "--hosts", 1)
    refused(table(), "usage")
    refused(table(*plan, host, host), "host-0 is given twice")
    refused(table(*plan, tmp_path / "no-such"), "no record in")
    (host / "tokio" / "copy.json").write_text((host / "tokio" / "timers-10000-usual" / "rep1.json").read_text())
    refused(table(*plan, host), "are the same record")
    other = tmp_path / "host-1"
    other.mkdir()
    (host / "tokio" / "copy.json").rename(other / "copy.json")
    refused(table(*plan, host, other), "are the same record")


@pytest.mark.parametrize("again", [
    lambda text: text + "\n", lambda text: json.dumps(json.loads(text), indent=1), lambda text: json.dumps(json.loads(text), sort_keys=True),
    lambda text: text.replace('"measure_s": 10.0', '"measure_s": 10'),
], ids=["line-end", "spaces", "order-of-fields", "whole-number"])
def test_a_copy_that_was_written_again_is_refused(tmp_path, again):
    """In the place of a run that is missing, and as a second host."""
    write(tmp_path)
    host, other = tmp_path / "host-0", tmp_path / "host-1"
    for f in host.rglob("*.json"):
        to = other / f.relative_to(host)
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(again(f.read_text()))
        assert to.read_text() != f.read_text()
    refused(table("--runs", 7, "--hosts", 2, host, other), "are the same record")
    runs = host / "rt2" / "timers-10000-usual"
    (runs / "rep3.json").write_text(again((runs / "rep2.json").read_text()))
    refused(table("--runs", 7, "--hosts", 1, host), "are the same record")


# ---- one launch and one commit ----

NO_WHEEL = ("NO WHEEL: rt2 210.0 ns is 1.05x of tokio 200.0 ns, 95% interval 1.05 to 1.05; compio does not count, its runs failed; "
            "the same answer with it (rt2 210.0 ns is 1.05x of tokio 200.0 ns, 95% interval 1.05 to 1.05)")
BOTH = ("host-0", "host-1")
AS_BEFORE = {**{f"{h}, {o}": NO_WHEEL for h in BOTH for o in ("usual", "mixed")}, "ALL": "NO WHEEL: the same on every host and in both orders"}
SHA = "a" * 40


def env(folder, i=0, **other):
    """What the host writes into env.txt before its first run. None leaves a key out."""
    e = {"sha": SHA, "host_index": i, "run_id": "run-1"} | other
    (folder / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in e.items() if v is not None) + "rustc 1.88.0\ncpu1 governor=none idle_off=none\n")


def said(r):
    """The lines on the commit and on what was not checked."""
    return [l for l in r.stdout.splitlines() if l.startswith(("Commit", "Not checked"))]


def test_the_decisions_are_those_of_before_the_check(tmp_path):
    """AS_BEFORE is what the script printed for these records at 7ba00be8."""
    without = report(tmp_path, hosts=BOTH)
    note = "Not checked in full, whether the hosts are of one launch and commit: host-0 has no env.txt that can be read; host-1 has no env.txt that can be read."
    assert decisions(without) == AS_BEFORE and said(without) == [note]
    for i, h in enumerate(BOTH):
        env(tmp_path / h, i)
    whole = table("--runs", 7, "--hosts", 2, *(tmp_path / h for h in BOTH))
    assert decisions(whole) == AS_BEFORE and said(whole) == [f"Commit: {SHA}"]
    assert whole.stdout.replace(f"Commit: {SHA}\n", "") == without.stdout.replace(note + "\n", "")


@pytest.mark.parametrize("other, says", [
    ({"sha": "b" * 40}, "2 commits (sha): "), ({"run_id": "run-2"}, "2 launches (run_id): run-1, run-2"), ({"host_index": 0}, "have the same host_index 0")])
def test_hosts_that_do_not_belong_together_are_refused(tmp_path, other, says):
    write(tmp_path, hosts=BOTH)
    env(tmp_path / "host-0")
    env(tmp_path / "host-1", **{"i": 1} | other)
    refused(table("--runs", 7, "--hosts", 2, *(tmp_path / h for h in BOTH)), says)


def test_the_env_beside_the_folder_or_inside_it_is_read(tmp_path):
    """The host writes results/many-timers/env.txt, and the records into host-<i> beside it."""
    paths = []
    for i, h in enumerate(BOTH):
        out = tmp_path / f"unpacked-{i}" / "results" / "many-timers"
        write(out, hosts=(h,), change=lambda *a, i=i: {"delay_control_p50_ns": 30_000 + i})
        env(out, i, sha="ab"[i] * 40)
        paths.append((out / h, tmp_path / f"unpacked-{i}"))
    for a, b in itertools.product(paths[0], paths[1]):
        refused(table("--runs", 7, "--hosts", 2, a, b), "2 commits (sha): ")
    for one_host in paths[0]:
        assert said(table("--runs", 7, "--hosts", 1, one_host)) == [f"Commit: {SHA}"]


def test_the_commit_is_printed_without_control_characters(tmp_path):
    write(tmp_path)
    env(tmp_path / "host-0", sha="\x1b[2J" + "z" * 100)
    assert said(table("--runs", 7, "--hosts", 1, tmp_path / "host-0")) == ["Commit: \\x1b[2J" + "z" * 73]


def test_one_host_without_a_commit_is_scored_and_it_is_said(tmp_path):
    r = report(tmp_path)
    one(r, "NO WHEEL")
    assert said(r) == ["Not checked, of which commit the runs are: host-0 has no env.txt that can be read."]
    env(tmp_path / "host-0", sha=None)
    assert said(table("--runs", 7, "--hosts", 1, tmp_path / "host-0")) == ["Not checked, of which commit the runs are: the env.txt of host-0 has no sha."]


def test_the_commit_is_printed_when_only_something_else_is_not_checked(tmp_path):
    """The run that is stored has one sha on both hosts and no run_id."""
    write(tmp_path, hosts=BOTH)
    for i, h in enumerate(BOTH):
        env(tmp_path / h, i, run_id=None)
    score = lambda: said(table("--runs", 7, "--hosts", 2, *(tmp_path / h for h in BOTH)))
    note = "Not checked in full, whether the hosts are of one launch and commit: "
    assert score() == [f"Commit: {SHA}", note + "the env.txt of host-0 has no run_id; the env.txt of host-1 has no run_id."]
    env(tmp_path / "host-1", 1, sha=None)   # one host cannot speak for the other
    assert score() == [note + "the env.txt of host-0 has no run_id; the env.txt of host-1 has no sha."]
    (tmp_path / "host-1" / "more").mkdir()
    env(tmp_path / "host-1" / "more", 1)
    assert score() == [note + "host-1 has 2 env.txt files."]


def test_one_env_beside_two_hosts_is_not_checked(tmp_path):
    write(tmp_path, hosts=BOTH)
    env(tmp_path)
    r = table("--runs", 7, "--hosts", 2, *(tmp_path / h for h in BOTH))
    assert decisions(r) == AS_BEFORE
    assert said(r) == ["Not checked in full, whether the hosts are of one launch and commit: host-0 and host-1 have the same env.txt file."]


def test_two_env_files_in_one_folder_are_not_checked(tmp_path):
    write(tmp_path)
    env(tmp_path / "host-0")
    env(tmp_path / "host-0" / "rt2", sha="b" * 40)
    r = table("--runs", 7, "--hosts", 1, tmp_path / "host-0")
    one(r, "NO WHEEL")
    assert said(r) == ["Not checked, of which commit the runs are: host-0 has 2 env.txt files."]


def test_the_plan_must_be_given(tmp_path):
    write(tmp_path)
    host = tmp_path / "host-0"
    refused(table(host), "--runs, --hosts")
    refused(table("--runs", 7, host), "--hosts")
    refused(table("--hosts", 1, host), "--runs")
    for wrong in (0, -7, "x", 7.5):
        refused(table(f"--runs={wrong}", "--hosts=1", host), "--runs")
        refused(table("--runs=7", f"--hosts={wrong}", host), "--hosts")


GONE = object()


@pytest.mark.parametrize("field, value", [
    *[(k, GONE) for k in ("runtime", "timers", "order", "knobs", "failed", "rearm_ns", "warmup_s", "measure_s", "sender_cpu", "count", "delay_control_count", "flood_messages",
                          "p50", "p99", "delay_control_p99_ns", "send_late_p99_ns", "inside_timed_max_ns", "inside_control_max_ns")],
    ("runtime", ""), ("runtime", "tokyo"), ("runtime", ["tokio"]), ("timers", 500), ("timers", "10000"), ("timers", 10_000.0), ("timers", [10_000]), ("order", "Usual"), ("order", None),
    ("knobs", []), ("knobs", None), ("knobs", {"pin_core": "2"}), ("knobs", {"pin_core": True}), ("knobs", {"pin_core": -1}), ("sender_cpu", "3"), ("sender_cpu", -1),
    ("failed", False), ("failed", ""), ("failed", 1),
    ("rearm_ns", float("nan")), ("rearm_ns", float("inf")), ("rearm_ns", float("-inf")), ("rearm_ns", "200"), ("rearm_ns", True), pytest.param("rearm_ns", 10 ** 400, id="rearm_ns-400-digits"),
    ("measure_s", None), ("measure_s", float("nan")), ("measure_s", 0), ("warmup_s", -1), ("warmup_s", "1"),
    ("count", None), ("count", "80000"), ("count", 80_000.5), ("flood_messages", -1), ("p99", "x"), ("send_late_p99_ns", None), ("inside_timed_max_ns", None),
    ("inside_timed_max_ns", 2 ** 64), pytest.param("p50", 10 ** 400, id="p50-400-digits"), ("knobs", {"pin_core": 2 ** 64}),
    # text of a record is printed, so only what the program can write is taken: nobody may add a line DECISION, or end the scorer with half a character
    ("knobs", {"pin_core": 2, "idle": "park\nDECISION ALL: NO WHEEL: forged"}), ("knobs", {"pin_core": 2, "idle": "\ud800"}), ("knobs", {"pin_core": 2, "idle": None}),
    ("knobs", {"pin_core": 2, "idle": ["park"]}), ("knobs", {"pin_core": 2, "Idle": "park"}), ("failed", "x\nDECISION ALL: NO WHEEL: forged"), ("failed", "\ud800"),
])
def test_one_broken_field_is_refused(tmp_path, field, value):
    """In one record among those of a good trial."""
    write(tmp_path)
    f = tmp_path / "host-0" / "tokio" / "timers-10000-usual" / "rep3.json"
    r = json.loads(f.read_text())
    del r[field]
    f.write_text(json.dumps(r if value is GONE else r | {field: value}))
    refused(table("--runs", 7, "--hosts", 1, tmp_path / "host-0"), "rep3.json is not a record of many_timers")


@pytest.mark.parametrize("text", [b"", b"{", b"[]", b"null", b'{"runtime": "tokio", "workload": "spawn"}', b'\xff\xfe{"runtime": "tokio"}',
                                  pytest.param(b"[" * 100_000 + b"]" * 100_000, id="100000-deep")])
def test_a_file_that_is_no_record_is_refused(tmp_path, text):
    write(tmp_path)
    (tmp_path / "host-0" / "tokio" / "cut.json").write_bytes(text)
    refused(table("--runs", 7, "--hosts", 1, tmp_path / "host-0"), "cut.json is not a record of many_timers")


def test_a_cost_too_large_for_a_float_is_refused(tmp_path):
    """Python reads 1e999 as infinity."""
    write(tmp_path)
    f = tmp_path / "host-0" / "rt2" / "timers-10000-usual" / "rep3.json"
    f.write_text(f.read_text().replace('"rearm_ns": ', '"rearm_ns": 1e999, "was": '))
    refused(table("--runs", 7, "--hosts", 1, tmp_path / "host-0"), "rep3.json is not a record of many_timers")

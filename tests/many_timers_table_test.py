"""scripts/many_timers_table.py on made-up records. By hand: 210 ns for rt2 over 200 ns for the best of the others is 1.05x."""
import json, os, subprocess, sys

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
         "delay_control_count": 80_000, "delay_control_p50_ns": 30_000, "delay_control_p99_ns": 80_000, "send_late_p99_ns": 300}
    return r | more


def report(tmp_path, cost={}, change=None, hosts=("host-0",), reps=7, only=tuple(COST), sizes=(10_000,), spread=0.001):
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
    return table(*(tmp_path / h for h in hosts))


def table(*folders):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/many_timers_table.py"), *map(str, folders)], capture_output=True, text=True)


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
    four = report(tmp_path / "4", change=lambda h, t, n, o, r: False if t == few and r > 4 else {})
    assert f"{few} has 4 runs" in one(four, "NO RESULT")
    one(report(tmp_path / "5", change=lambda h, t, n, o, r: False if t == few and r > 5 else {}), "NO WHEEL")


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


def test_a_cost_at_or_below_zero_is_no_result(tmp_path):
    for i, ns in enumerate((0, -3.5)):
        r = report(tmp_path / str(i), change=lambda h, t, n, o, r: {"rearm_ns": ns} if t == "smol" and r == 1 else {})
        assert "smol has a run with a cost of" in one(r, "NO RESULT")


# ---- runs that failed ----

def test_a_failed_run_does_not_count(tmp_path):
    bad = lambda trial, good: lambda h, t, n, o, r: {"failed": "tasks were woken for nothing 3 times", "rearm_ns": 1.0} if t == trial and r > good else {}
    said = one(report(tmp_path / "a", {"tokio": 200}, bad("tokio", 5), spread=0), "NO WHEEL")
    assert "1.05x of tokio 200.0 ns" in said and "failed runs not counted: tokio 2" in said
    assert "rt2 has 4 runs that count, 3 failed" in one(report(tmp_path / "b", change=bad("rt2", 4)), "NO RESULT")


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


def test_a_size_that_was_not_run_is_shown_and_does_not_stop_the_decision(tmp_path):
    r = report(tmp_path, sizes=(100, 10_000))
    one(r, "NO WHEEL")
    assert "| tokio | 7 of 7, 0 of 0, 7 of 7 | 200.0 | - | 200.0 |" in r.stdout


def test_a_late_sender_takes_the_delay_and_not_the_cost(tmp_path):
    """90 us at p99 and 80 us without a timeout: the limit is 10 us. With 800 us and more it is a tenth of the lower one."""
    row = lambda r: next(l for l in r.stdout.splitlines() if l.startswith("| tokio | ") and ("/" in l or "SENT LATE" in l))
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
    assert r.returncode not in (0, 1) and says in r.stderr and "DECISION" not in r.stdout, r.stdout + r.stderr


def test_wrong_input_is_refused(tmp_path):
    report(tmp_path, only=("tokio",), reps=1)
    host = tmp_path / "host-0"
    refused(table(), "Usage")
    refused(table(host, host), "host-0 is given twice")
    refused(table(tmp_path / "no-such"), "no record in")
    (host / "tokio" / "copy.json").write_text((host / "tokio" / "timers-10000-usual" / "rep1.json").read_text())
    refused(table(host), "are the same record")
    other = tmp_path / "host-1"
    other.mkdir()
    (host / "tokio" / "copy.json").rename(other / "copy.json")
    refused(table(host, other), "are the same record")
    for i, text in enumerate(["{", "[]", '{"runtime": "tokio", "workload": "spawn"}']):
        (host / "tokio" / "copy.json").write_text(text)
        refused(table(host), "copy.json is not a record of many_timers")

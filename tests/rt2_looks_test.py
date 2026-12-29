"""The rule of scripts/rt2_looks/measure.py for "got worse". The measuring itself needs Linux, valgrind and a build, and runs by hand."""
import importlib.util
import json
from pathlib import Path

import pytest

PATH = Path(__file__).resolve().parents[1] / "scripts/rt2_looks/measure.py"
spec = importlib.util.spec_from_file_location("rt2_looks", PATH)
measure = importlib.util.module_from_spec(spec)
spec.loader.exec_module(measure)


def machines(*pairs):
    """Per machine the median of again / base and of head / base, from three repetitions."""
    return {f"m{i}": {"base": {1: 100, 2: 100, 3: 100}, "again": {r: 100 * n for r in (1, 2, 3)}, "head": {r: 100 * c for r in (1, 2, 3)}}
            for i, (n, c) in enumerate(pairs)}


def test_a_loss_above_the_margin_on_three_of_four_machines_is_worse():
    got = measure.judge(machines((1.01, 1.03), (0.98, 1.03), (1.0, 1.03), (1.0, 0.9)))
    assert got["word"] == "WORSE" and round(got["margin"], 6) == 0.02


def test_on_two_of_four_it_is_not():
    assert measure.judge(machines((1.01, 1.03), (0.98, 1.03), (1.0, 1.01), (1.0, 1.01)))["word"] == "same"


def test_the_margin_is_the_largest_of_all_machines_and_counts_both_ways():
    assert measure.judge(machines((1.0, 1.03), (1.0, 1.03), (1.0, 1.03), (0.96, 1.03)))["word"] == "same"


def test_a_gain_is_better_by_the_same_rule():
    assert measure.judge(machines(*[(1.01, 0.97)] * 4))["word"] == "BETTER"


def test_a_gain_smaller_than_the_margin_is_no_gain():
    assert measure.judge(machines(*[(1.03, 0.98)] * 4))["word"] == "same"


def test_pairs_are_made_within_a_repetition_and_a_machine_counts_with_their_median():
    # The ratios are 1.3, 1.05 and 1.1. The ratio of the medians would be 1.05, and the mean of the ratios 1.15.
    m = {"base": {1: 100, 2: 200, 3: 300}, "again": {1: 100, 2: 200, 3: 300}, "head": {1: 130, 2: 210, 3: 330}}
    assert [round(x, 6) for x in measure.judge({"m1": m})["change"].values()] == [1.1]


def test_more_replies_are_better_not_worse():
    lines = [f'x RESULT {json.dumps({"machine": f"m{m}", "cell": "echo spin peak", "setup": s, "rep": 1, "replies": n, "p50": 5, "p99": 9, "p999": 9, "late": 0})}'
             for m in range(4) for s, n in (("base", 100), ("again", 100), ("head", 150))]
    out = measure.table(measure.timed(lines))
    assert any("echo spin peak" in x and "replies" in x and "BETTER" in x for x in out)


def test_a_missing_setup_is_not_judged_as_the_same():
    m = machines((1.0, 1.0))
    del m["m0"]["head"]
    assert measure.judge(m)["word"] == "NO PAIRS"


def test_fewer_machines_than_asked_for_are_not_judged():
    lines = [f'RESULT {json.dumps({"machine": "m1", "cell": "look 0", "setup": s, "rep": 1, "p50": 5, "p99": 9})}' for s in ("base", "again", "head")]
    assert any("NO PAIRS" in x for x in measure.table(measure.timed(lines), machines=4))


@pytest.mark.parametrize("setup", measure.SETUPS)
@pytest.mark.parametrize("more_is_better", [False, True])
def test_a_figure_of_0_gets_no_verdict(setup, more_is_better):
    # A look or a reply that took no time was not measured. Half the time everywhere would be BETTER, or WORSE for replies.
    m = machines(*[(1.0, 0.5)] * 4)
    m["m2"][setup][3] = 0
    got = measure.judge(m, more_is_better)
    assert got["word"] == f"NO VERDICT, 0 in m2 {setup}" and got["change"]["m2"] is None and got["change"]["m1"] is not None


def plans(reps=2, machines=4):
    """The first line of `time` on each machine."""
    return [f'2026 PLAN {json.dumps({"machine": f"m{m}", "reps": reps})}' for m in range(machines)]


def whole(reps=2, without=(), machines=4):
    """The log of four machines on which every run was good, but for those of `without`: (machine, cell, setup, repetition)."""
    cells = [f"look {n}" for n in measure.LOOKS] + [f"echo {mode} {load}" for mode in ("spin", "park") for load in measure.LOADS]
    return plans(reps, machines) + [
        f'2026 RESULT {json.dumps({"machine": f"m{m}", "cell": c, "setup": s, "rep": r, "replies": 100, "p50": 5, "p99": 9, "p999": 9, "late": 0})}'
        for m in range(machines) for r in range(1, reps + 1) for c in cells for s in measure.SETUPS if (f"m{m}", c, s, r) not in without]


def command(tmp_path, capsys, lines):
    (tmp_path / "log").write_text("\n".join(lines))
    status = measure.main(["table", "4", str(tmp_path / "log")])
    return status, capsys.readouterr().out


def test_p99_of_a_look_and_p999_of_echo_are_not_judged():
    def judged(cell):
        return [(x[len(cell):].split()[0], "not judged" not in x) for x in measure.table(measure.timed(whole())) if x.startswith(cell + " ")]
    assert judged("look 0") == [("p50", True), ("p99", False)]
    assert judged("echo spin peak") == [("p50", True), ("p99", True), ("replies", True), ("p999", False)]


def test_a_whole_log_ends_with_0(tmp_path, capsys):
    status, out = command(tmp_path, capsys, whole())
    assert status == 0 and "MISSING" not in out and "FAILED" not in out and "NOT CHECKED" not in out


def test_logs_that_all_stop_at_the_same_repetition_end_with_1(tmp_path, capsys):
    status, out = command(tmp_path, capsys, [x for x in whole(reps=3) if '"rep": 3' not in x])
    assert status == 1 and "MISSING m0 look 0 base: 2 of 3 repetitions" in out and out.count("MISSING") == 4 * 12 * 3


def test_a_machine_that_only_said_its_plan_is_named(tmp_path, capsys):
    status, out = command(tmp_path, capsys, [x for x in whole() if "PLAN" in x or '"m2"' not in x])
    assert status == 1 and "MISSING m2 look 0 base: 0 of 2 repetitions" in out and out.count("MISSING") == 12 * 3


def test_a_plan_of_0_repetitions_ends_with_1(tmp_path, capsys):
    status, out = command(tmp_path, capsys, plans(reps=0))
    assert status == 1 and [x for x in out.splitlines() if "MISSING" in x] == [f"MISSING m{m}: no run at all, planned 0" for m in range(4)]


def test_the_largest_plan_counts_for_every_machine(tmp_path, capsys):
    # m3 was started with 1 repetition and the others with 2. It made all of its own, and has half the pairs of the others.
    lines = plans(reps=2, machines=3) + ['PLAN {"machine": "m3", "reps": 1}'] + [
        x for x in whole() if "PLAN" not in x and not ('"m3"' in x and '"rep": 2' in x)]
    status, out = command(tmp_path, capsys, lines)
    assert status == 1 and "MISSING m3 look 0 base: 1 of 2 repetitions" in out and out.count("MISSING") == 12 * 3
    # Nobody made the largest plan: every machine is short.
    status, out = command(tmp_path, capsys, [x.replace('"reps": 2', '"reps": 3') if '"m0"' in x else x for x in whole()])
    assert status == 1 and "MISSING m1 look 0 base: 2 of 3 repetitions" in out and out.count("MISSING") == 4 * 12 * 3


def test_a_control_character_in_a_log_does_not_reach_the_terminal(tmp_path, capsys):
    status, out = command(tmp_path, capsys, [*whole(), 'PLAN {"machine": "\\u001b[2J", "reps": 1}', "FAILED m1 look 8 head 2: it's \x1b[2J \"C:\\x\""])
    assert status == 1 and "\x1b" not in out
    assert "MISSING \\x1b[2J look 0 base: 0 of 2 repetitions" in out and "FAILED m1 look 8 head 2: it's \\x1b[2J \"C:\\x\"" in out


def test_older_logs_without_a_plan_are_read_and_the_table_says_what_it_did_not_check(tmp_path, capsys):
    old = [x for x in whole() if "PLAN" not in x]
    status, out = command(tmp_path, capsys, old)
    assert status == 0 and "MISSING" not in out
    assert out.splitlines()[-1] == "NOT CHECKED: whether m0, m1, m2, m3 made every planned repetition; there is no line PLAN, and the highest seen is 2"
    # A gap among those that were seen is still found.
    assert command(tmp_path, capsys, [x for x in old if not ('"m1"' in x and '"rep": 2' in x)])[0] == 1


def test_time_says_its_plan_before_the_first_run(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(measure, "cpus", lambda: (0, 1))
    assert measure.time(tmp_path, 1, "m0") == 1   # no programs here, so every run fails
    lines = capsys.readouterr().out.splitlines()
    first = next(i for i, x in enumerate(lines) if "FAILED" in x)
    assert measure.planned(lines[:first]) == {"m0": 1}


def test_a_failed_run_is_named_and_ends_with_1(tmp_path, capsys):
    # The line that `time` prints, as a job's log has it.
    status, out = command(tmp_path, capsys, [*whole(), "2026 FAILED m1 look 8 head 2: no such file"])
    assert status == 1 and "FAILED m1 look 8 head 2: no such file" in out


def test_a_run_that_left_no_line_is_named_and_ends_with_1(tmp_path, capsys):
    status, out = command(tmp_path, capsys, whole(without=[("m1", "look 8", "head", 2)]))
    assert status == 1 and "MISSING m1 look 8 head: 1 of 2 repetitions" in out and out.count("MISSING") == 1


def test_a_cell_in_which_every_run_failed_is_named(tmp_path, capsys):
    status, out = command(tmp_path, capsys, [x for x in whole() if "echo park burst" not in x])
    assert status == 1 and "MISSING m3 echo park burst again: 0 of 2 repetitions" in out and out.count("MISSING") == 12


def test_a_machine_that_is_not_in_the_logs_is_named(tmp_path, capsys):
    status, out = command(tmp_path, capsys, [x for x in whole() if '"m2"' not in x])
    assert status == 1 and "MISSING: 3 machines in the logs, not 4" in out


def test_a_machine_too_many_ends_with_1(tmp_path, capsys):
    status, out = command(tmp_path, capsys, whole(machines=5))
    assert status == 1 and "MISSING: 5 machines in the logs, not 4" in out and out.count("MISSING") == 1


def test_the_lines_are_parsed_once(tmp_path, monkeypatch, capsys):
    calls, timed = [], measure.timed
    monkeypatch.setattr(measure, "timed", lambda lines: calls.append(1) or timed(lines))
    assert command(tmp_path, capsys, whole())[0] == 0 and calls == [1]

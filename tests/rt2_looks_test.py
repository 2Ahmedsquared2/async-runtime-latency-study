"""The rule of scripts/rt2_looks/measure.py for "got worse". The measuring itself needs Linux, valgrind and a build, and runs by hand."""
import importlib.util
import json
from pathlib import Path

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


def test_pairs_are_made_within_a_repetition():
    m = {"base": {1: 100, 2: 200, 3: 300}, "again": {1: 100, 2: 200, 3: 300}, "head": {1: 110, 2: 220, 3: 330}}
    assert [round(x, 6) for x in measure.judge({"m1": m})["change"].values()] == [1.1]


def test_more_replies_are_better_not_worse():
    lines = [f'x RESULT {json.dumps({"machine": f"m{m}", "cell": "echo spin peak", "setup": s, "rep": 1, "replies": n, "p50": 5, "p99": 9, "p999": 9, "late": 0})}'
             for m in range(4) for s, n in (("base", 100), ("again", 100), ("head", 150))]
    out = measure.table(lines)
    assert any("echo spin peak" in x and "replies" in x and "BETTER" in x for x in out)


def test_a_missing_setup_is_not_judged_as_the_same():
    m = machines((1.0, 1.0))
    del m["m0"]["head"]
    assert measure.judge(m)["word"] == "NO PAIRS"


def test_fewer_machines_than_asked_for_are_not_judged():
    lines = [f'RESULT {json.dumps({"machine": "m1", "cell": "look 0", "setup": s, "rep": 1, "p50": 5, "p99": 9})}' for s in ("base", "again", "head")]
    assert any("NO PAIRS" in x for x in measure.table(lines, machines=4))

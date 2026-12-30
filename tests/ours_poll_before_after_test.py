"""The table of scripts/ours_poll_before_after.py on made-up runs. Nothing is built or measured here."""
import os, sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import ours_poll_before_after as script

NOISE = [(i * 8 % 21 - 10) / 10 for i in range(21)]  # -1.0 to 1.0, each step once


def runs(after, control=0.0):
    before = [(50 + n, 90 + n) for n in NOISE]
    move = lambda by: [(a + by - n / 5, b + by - n / 5) for (a, b), n in zip(before, NOISE)]
    return {"peak": {"before": before, "control": move(control), "after": move(after)}}


@pytest.mark.parametrize("after, control, want", [
    (5, 0, "slower"),
    (-5, 0, "faster"),
    (0, 0, "no difference seen"),
    (5, 5, "no difference seen"),  # the control moved as much: that is the machine
    (-5, -5, "no difference seen"),
])
def test_verdict(after, control, want):
    lines = script.table(runs(after, control)).splitlines()[2:]
    assert [line.split("|")[2].strip() for line in lines] == ["p50", "p99"]
    assert [line.split("|")[-2].strip() for line in lines] == [want, want]


def test_the_row_shows_both_medians_and_the_difference():
    row = script.table(runs(5)).splitlines()[2]
    assert row.startswith("| peak | p50 | 50.00 | 55.00 | +5.00 [")


def test_a_missing_run_is_an_error():
    r = runs(0)
    r["peak"]["after"].pop()
    with pytest.raises(SystemExit, match="missing"):
        script.table(r)

"""The arithmetic of scripts/spawn_counts/count.py. The counting itself needs valgrind and a build, and runs by hand."""
import importlib.util
from pathlib import Path

import pytest

PATH = Path(__file__).resolve().parents[1] / "scripts/spawn_counts/count.py"
spec = importlib.util.spec_from_file_location("spawn_counts", PATH)
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)


def test_totals_are_read_by_name_and_zeros_left_out_at_the_end_count_as_zero():
    text = "version: 1\nevents: Ir Dr Dw Bc Bcm\nfn=(1) main\n0 7 1\nsummary: 900 30 20\n"
    assert count.totals(text) == {"Ir": 900, "Dr": 30, "Dw": 20, "Bc": 0, "Bcm": 0}
    assert count.totals("events: Ir\ntotals: 5\n") == {"Ir": 5}


def test_a_file_without_totals_is_an_error():
    with pytest.raises(ValueError):
        count.totals("events: Ir\n")


def test_start_and_end_cancel_out():
    assert count.per_sample(({"Ir": 1000 + 100 * 7}, 100), ({"Ir": 1000 + 300 * 7}, 300)) == {"Ir": 7.0}


def test_too_few_samples_are_an_error():
    with pytest.raises(ValueError):
        count.per_sample(({"Ir": 1}, 100), ({"Ir": 2}, 120))


def test_a_limit_is_broken_by_more_and_by_no_count():
    rows = {"spawn": {"Ir": 502.6}, "detached": {"Ir": 402.4}}
    assert count.over({"awaited": 502.6, "detached": 402.4}, rows) == []
    assert count.over({"awaited": 502.5}, rows) == ["awaited: 502.6, at most 502.5"]
    assert count.over({"kept": 400.0}, rows) == ["kept: no count, at most 400.0"]

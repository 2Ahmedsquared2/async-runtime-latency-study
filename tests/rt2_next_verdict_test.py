"""docs/rt2-next-registration.md: the rules of the round in code. Every rule is shown to say yes and to say no.

A cell is a list of block ratios per host. For a change it is change / main, so above 1 is worse. For a pair it is rt2 / rival, so below 1
means that rt2's order left sooner."""
import json, os, subprocess, sys
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import rt2_next_verdict as v

TWO = lambda a, b: {"host-0": list(a), "host-1": list(b)}
FAMILY = 51


def test_the_counts_are_the_exact_binomial_ones():
    # 20 blocks over two hosts, 33 pairs, both directions: 18 of 20 (211 of 2^20), and not 17 (1,351 of 2^20)
    assert v.needed(20, 0.05 / 33 / 2) == 18
    # two blocks lost: 16 of 18 (172 of 2^18)
    assert v.needed(18, 0.05 / 33 / 2) == 16
    # the bound of a cell that must stay within its limit, one side, 2.5%: 15 of 20 (21,700 of 2^20), 9 of 10
    assert v.needed(20, 0.025) == 15 and v.needed(10, 0.025) == 9
    # too few blocks for any count to do
    assert v.needed(8, 0.0005) is None


def test_worse_needs_the_count_every_host_and_more_than_the_two_copies():
    worse = TWO([1.08] * 10, [1.07] * 9 + [0.99])
    assert v.judge(worse, limit=0.10, family=FAMILY)["word"] == "worse"
    # three blocks the other way: 17 of 20 is not enough for 51 cells
    assert v.judge(TWO([1.08] * 8 + [0.99] * 2, [1.07] * 9 + [0.99]), limit=0.10, family=FAMILY)["word"] != "worse"
    # one host points the other way, though 31 blocks of 34 are above, more than the count asks for
    split = {"host-0": [1.08] * 30, "host-1": [0.97, 0.97, 0.97, 1.08]}
    assert v.needed(34, 0.05 / FAMILY / 2) <= 31 and v.judge(split, limit=0.10, family=FAMILY, least=4)["word"] != "worse"
    assert v.judge({"host-0": [1.08] * 30, "host-1": [1.08] * 4}, limit=0.10, family=FAMILY, least=4)["word"] == "worse"
    # 4% slower in every block is called, unless the two copies of one binary differ by as much: then it is within the limit and no more
    small = TWO([1.04] * 10, [1.035] * 10)
    assert v.judge(small, limit=0.10, family=FAMILY)["word"] == "worse" and v.judge(small, limit=0.10, family=FAMILY, floor=0.04)["word"] == "within"
    # 1.5% slower in every block is under the 2% that counts
    assert v.judge(TWO([1.015] * 10, [1.015] * 10), limit=0.10, family=FAMILY)["word"] == "within"


def test_better_is_the_same_rule_the_other_way():
    assert v.judge(TWO([0.72] * 10, [0.70] * 10), limit=0.10, family=FAMILY)["word"] == "better"
    assert v.judge(TWO([0.72] * 10, [0.70] * 10), limit=0.10, family=FAMILY, floor=0.30)["word"] == "within"
    assert v.judge(TWO([0.72] * 7 + [1.01] * 3, [0.70] * 10), limit=0.10, family=FAMILY)["word"] == "within"


def test_within_the_limit_is_shown_and_not_supposed():
    # no slowdown is called, but 6 of 20 blocks are over the limit: it cannot be told
    noisy = TWO([0.95, 1.20, 0.90, 1.15, 1.00, 0.98, 1.02, 1.01, 0.99, 1.14], [1.00, 1.13, 0.97, 1.16, 0.99, 1.01, 1.02, 1.00, 1.12, 0.98])
    assert v.judge(noisy, limit=0.10, family=FAMILY)["word"] == "open"
    # the same blocks against the limit of wake: 2 of 20 are over 15%
    assert v.judge(noisy, limit=0.15, family=FAMILY)["word"] == "within"
    # 15 of 20 are needed: 5 over the limit pass, 6 do not
    at = lambda over: TWO([1.20] * over + [1.0] * (10 - over), [1.0] * 10)
    assert v.judge(at(5), limit=0.10, family=FAMILY)["word"] == "within" and v.judge(at(6), limit=0.10, family=FAMILY)["word"] == "open"
    # a host whose median is over the limit, with enough blocks under it in all
    lop = {"host-0": [1.0] * 16, "host-1": [1.2, 1.2, 1.2, 1.0]}
    assert v.judge(lop, limit=0.10, family=FAMILY, least=4)["word"] == "open"


def test_a_cell_that_counts_in_one_direction_is_never_called_fine():
    assert v.judge(TWO([1.0] * 10, [1.0] * 10), limit=None, family=FAMILY)["word"] == "not judged"
    assert v.judge(TWO([1.3] * 10, [1.3] * 10), limit=None, family=FAMILY)["word"] == "worse"
    assert v.judge(TWO([0.7] * 10, [0.7] * 10), limit=None, family=FAMILY)["word"] == "not judged"


def test_no_result_for_one_host_few_blocks_or_copies_that_differ():
    assert v.judge({"host-0": [1.0] * 10}, limit=0.10, family=FAMILY)["word"] == "no result"
    assert v.judge(TWO([1.0] * 10, [1.0] * 7), limit=0.10, family=FAMILY)["word"] == "no result"
    assert v.floor(TWO([1.06] * 10, [1.07] * 10)) is None
    assert v.judge(TWO([1.0] * 10, [1.0] * 10), limit=0.10, family=FAMILY, floor=None)["word"] == "no result"
    assert v.floor(TWO([1.03] * 10, [0.99] * 10)) == pytest.approx(0.03)
    assert v.floor(TWO([0.96] * 10, [1.00] * 10)) == pytest.approx(0.04)


def cells(**words):
    base = {"spawn p50": "within", "wake p99": "within", "echo64 p50": "within", "order-calm p99": "within", "peak": "within",
            "wake p50, ordinary, spinning": "not judged", "32x200 order p99": "better"}
    base.update({k.replace("_", " "): w for k, w in words.items()})
    return base


def test_keep_drop_or_no_verdict():
    target = ["32x200 order p99"]
    assert v.change(cells(), target)[0] == "KEEP"
    # one cell worse is enough, whatever the gain
    out = v.change(cells(echo64_p50="worse"), target)
    assert out[0] == "DROP" and "echo64 p50" in out[1] and "worse" in out[1]
    # a slowdown in a cell that counts in one direction drops it too
    assert v.change({**cells(), "wake p50, ordinary, spinning": "worse"}, target)[0] == "DROP"
    # no gain where the change was meant to help: no reason to keep it
    out = v.change({**cells(), "32x200 order p99": "within"}, target)
    assert out[0] == "DROP" and "no gain" in out[1]
    assert v.change({**cells(), "32x200 order p99": "open"}, target)[0] == "DROP"
    # the gain is there, but a cell cannot be told from a slowdown at its limit, or has no result
    out = v.change(cells(wake_p99="open"), target)
    assert out[0] == "NO VERDICT" and "wake p99" in out[1]
    assert v.change(cells(peak="no result"), target)[0] == "NO VERDICT"
    assert v.change({**cells(), "32x200 order p99": "no result"}, target)[0] == "NO VERDICT"
    # a run that cannot see the planted fault decides nothing, also not a drop
    assert v.change(cells(echo64_p50="worse"), target, valid=False)[0] == "NO VERDICT"
    # a target that is not among the cells is a fault of the caller
    with pytest.raises(KeyError):
        v.change(cells(), ["no such cell"])


def test_the_planted_fault_must_be_seen_in_each_of_its_cells():
    seen = {"order-calm p50": "worse", "order-calm p99": "worse", "order-alone-10 p50": "worse", "order-alone-10 p99": "worse"}
    assert v.planted_seen(seen, list(seen))
    assert not v.planted_seen({**seen, "order-calm p99": "open"}, list(seen))
    assert not v.planted_seen({k: w for k, w in seen.items() if k != "order-calm p50"}, list(seen))


def test_ahead_behind_even_and_open():
    f = {"host-0": 0.02, "host-1": 0.03}
    assert v.pair(TWO([0.70] * 10, [0.72] * 10), family=33, floors=f)["word"] == "ahead"
    assert v.pair(TWO([1.40] * 10, [1.38] * 10), family=33, floors=f)["word"] == "behind"
    assert v.pair(TWO([1.03, 0.97] * 5, [1.02, 0.99] * 5), family=33, floors=f)["word"] == "even"
    # 4% sooner in every block: more than even can show a lead, less than ahead needs
    assert v.pair(TWO([0.96] * 10, [0.96] * 10), family=33, floors=f)["word"] == "even"
    # 7% sooner, but the two copies of one binary differ by 8% on one host
    assert v.pair(TWO([0.93] * 10, [0.93] * 10), family=33, floors={"host-0": 0.02, "host-1": 0.08})["word"] == "even"
    # 12% sooner on one host and level on the other: neither
    assert v.pair(TWO([0.88] * 10, [1.00] * 10), family=33, floors=f)["word"] == "open"
    # three blocks against it
    assert v.pair(TWO([0.70] * 7 + [1.0] * 3, [0.72] * 10), family=33, floors=f)["word"] == "open"
    assert v.pair(TWO([0.70] * 10, [0.72] * 10), family=33, floors={"host-0": None, "host-1": 0.03})["word"] == "no result"
    assert v.pair({"host-0": [0.7] * 10}, family=33, floors=f)["word"] == "no result"


def test_what_may_be_said_of_a_rival():
    assert v.said({"8x10": "ahead", "64x10": "ahead", "32x200": "ahead"}) == "ahead in every flood"
    assert v.said({"8x10": "even", "64x10": "ahead", "32x200": "ahead"}) == "at least even in every flood; ahead in 64x10, 32x200"
    assert v.said({"8x10": "even", "64x10": "open", "32x200": "behind"}) == "no sentence over the floods; behind in 32x200; open in 64x10; even in 8x10"
    assert v.said({"8x10": "no result", "64x10": "ahead", "32x200": "ahead"}) == "no sentence over the floods; no result in 8x10; ahead in 64x10, 32x200"


def test_the_command_reads_cells_and_prints_the_verdict(tmp_path):
    cell = lambda a, b, **more: {"hosts": TWO(a, b), **more}
    twin = TWO([1.01, 0.99] * 5, [1.0] * 10)
    doc = {"changes": {"c1": {"family": 3, "targets": ["32x200 order p99"], "planted": ["planted"], "cells": {
        "32x200 order p99": cell([0.7] * 10, [0.72] * 10, limit=0.10, twin=twin),
        "echo64 p50": cell([1.0] * 10, [1.01] * 10, limit=0.05, twin=twin),
        "planted": cell([1.12] * 10, [1.11] * 10, limit=0.10, twin=twin, plant=True)}}},
        "pairs": {"family": 33, "cells": {"tokio-buffered 32x200 p99": cell([0.7] * 10, [0.72] * 10, twins=[twin])}}}
    p = tmp_path / "cells.json"
    p.write_text(json.dumps(doc))
    run = lambda: subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "rt2_next_verdict.py"), str(p)], capture_output=True, text=True)
    out = run()
    assert out.returncode == 0, out.stderr
    assert "c1: KEEP" in out.stdout and "tokio-buffered 32x200 p99: ahead" in out.stdout and "planted: worse" in out.stdout
    # the planted cell is no cell of the change: it only says whether the run can see
    doc["changes"]["c1"]["cells"]["planted"]["hosts"] = TWO([1.0] * 10, [1.0] * 10)
    p.write_text(json.dumps(doc))
    out = run()
    assert "c1: NO VERDICT" in out.stdout and "planted fault was not seen" in out.stdout

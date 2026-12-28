"""docs/rt2-next-registration.md: the rules of the round in code. Every rule is shown to say yes and to say no.

A cell is a list of block ratios per host. For a change it is change / main, so above 1 is worse. For a pair it is rt2 / rival, so below 1
means that rt2's order left sooner."""
import json, os, re, subprocess, sys
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import rt2_next_verdict as v

TWO = lambda a, b: {"host-0": list(a), "host-1": list(b)}
SAME = TWO([1.0] * 10, [1.0] * 10)
FAMILY = 53
TRIALS = v.trials()
with open(os.path.join(ROOT, "docs", "rt2-next-registration.md")) as f:
    PAGE = f.read()


def test_the_counts_are_the_exact_binomial_ones():
    # 20 blocks over two hosts, both directions: 18 of 20 (211 of 2^20) for 53 cells and for 38 pairs, and not 17 (1,351 of 2^20)
    assert v.needed(20, 0.05 / 53 / 2) == 18 and v.needed(20, 0.05 / 38 / 2) == 18
    # two blocks lost: 16 of 18 (172 of 2^18)
    assert v.needed(18, 0.05 / 38 / 2) == 16
    # the bound of a cell that must stay within its limit, one side, 2.5%: 15 of 20 (21,700 of 2^20), 9 of 10
    assert v.needed(20, 0.025) == 15 and v.needed(10, 0.025) == 9
    # the planted fault, two cells on one host: 9 of 10 (11 of 1,024), 9 of 9 (8 of 9 is 10 of 512), 8 of 8
    assert v.needed(10, 0.05 / 2 / 2) == 9 and v.needed(9, 0.05 / 2 / 2) == 9 and v.needed(8, 0.05 / 2 / 2) == 8
    # too few blocks for any count to do
    assert v.needed(8, 0.0005) is None


def test_worse_needs_the_count_every_host_and_more_than_the_two_copies():
    worse = TWO([1.08] * 10, [1.07] * 9 + [0.99])
    assert v.judge(worse, limit=0.10, family=FAMILY)["word"] == "worse"
    # three blocks the other way: 17 of 20 is not enough for 53 cells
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
    assert v.judge(TWO([0.94] * 10, [0.94] * 10), limit=0.10, family=FAMILY, floor=0.08)["word"] == "within"
    assert v.judge(TWO([0.72] * 7 + [1.01] * 3, [0.70] * 10), limit=0.10, family=FAMILY)["word"] == "within"


def test_no_gain_is_shown_and_not_supposed():
    no_gain = lambda a, b: v.judge(TWO(a, b), limit=0.10, family=FAMILY)["no_gain"]
    # 15 of 20 blocks at or above 1/1.02 show it, and 14 do not
    assert no_gain([1.0] * 8 + [0.9] * 2, [1.0] * 7 + [0.9] * 3) is True
    assert no_gain([1.0] * 7 + [0.9] * 3, [1.0] * 7 + [0.9] * 3) is False
    # the count is there, and one host's median is not
    assert no_gain([1.0] * 10, [1.0] * 5 + [0.9] * 5) is False
    # exactly at the margin is no gain, a gain of 4% in every block is one, also where the copies differ by more
    assert no_gain([1 / v.CALL] * 10, [1 / v.CALL] * 10) is True
    small = v.judge(TWO([0.96] * 10, [0.96] * 10), limit=0.10, family=FAMILY, floor=0.05)
    assert small["word"] == "within" and small["no_gain"] is False
    # a gain in 16 blocks of 20: neither better nor "no gain"
    half = v.judge(TWO([0.8] * 8 + [1.0] * 2, [0.8] * 8 + [1.0] * 2), limit=0.10, family=FAMILY)
    assert half["word"] != "better" and half["no_gain"] is False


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
    # two copies that are further apart than the limit: nothing is shown to be within it
    assert v.judge(SAME, limit=0.05, family=FAMILY, floor=0.05)["word"] == "within" and v.judge(SAME, limit=0.05, family=FAMILY, floor=0.06)["word"] == "open"


def test_a_cell_that_counts_in_one_direction_is_never_called_fine():
    assert v.judge(TWO([1.0] * 10, [1.0] * 10), limit=None, family=FAMILY)["word"] == "not judged"
    assert v.judge(TWO([1.3] * 10, [1.3] * 10), limit=None, family=FAMILY)["word"] == "worse"
    assert v.judge(TWO([0.7] * 10, [0.7] * 10), limit=None, family=FAMILY)["word"] == "not judged"


def test_no_result_for_one_host_or_few_blocks():
    assert v.judge({"host-0": [1.0] * 10}, limit=0.10, family=FAMILY)["word"] == "no result"
    assert v.judge(TWO([1.0] * 10, [1.0] * 7), limit=0.10, family=FAMILY)["word"] == "no result"
    assert v.judge(SAME, limit=0.10, family=FAMILY, floor=None)["word"] == "no result"
    assert v.judge({}, limit=0.10, family=FAMILY)["word"] == "no result"


def test_the_floor_is_missing_only_when_the_rule_calls_the_two_copies_different():
    assert v.floor(TWO([1.03] * 10, [0.99] * 10), FAMILY) == pytest.approx(0.03)
    assert v.floor(TWO([0.96] * 10, [1.00] * 10), FAMILY) == pytest.approx(0.04)
    # slower on both hosts in every block, and the same the other way: these are two different things, not two copies
    assert v.floor(TWO([1.06] * 10, [1.07] * 10), FAMILY) is None and v.floor(TWO([0.94] * 10, [0.93] * 10), FAMILY) is None
    # a small lasting difference is one too
    assert v.floor(TWO([1.03] * 10, [1.03] * 10), FAMILY) is None
    # wide and to both sides: a floor of 8%, which hides every change under it, and still a floor
    wide = TWO([1.2, 0.9, 1.08, 1.08, 0.9, 1.08, 1.2, 0.9, 1.08, 1.08], [0.9, 1.1] * 5)
    assert v.floor(wide, FAMILY) == pytest.approx(0.08)
    # one host, or a host with 7 blocks, is no copy at all
    assert v.floor({"host-0": [1.0] * 10}, FAMILY) is None and v.floor(TWO([1.0] * 10, [1.0] * 7), FAMILY) is None
    assert v.floor(None, FAMILY) is None and v.floor({}, FAMILY) is None


def test_a_cell_with_several_copies_takes_the_worst_of_them():
    near, far = TWO([1.01] * 10, [1.0] * 10), TWO([0.97] * 10, [1.0] * 10)
    assert v.floors([near, far], FAMILY) == pytest.approx({"host-0": 0.03, "host-1": 0.0})
    # one copy is missing, or is no copy: no floor, whatever the other says
    assert v.floors([near, None], FAMILY) is None and v.floors([near, TWO([1.06] * 10, [1.07] * 10)], FAMILY) is None and v.floors([], FAMILY) is None
    # the copies ran on other hosts
    assert v.floors([near, {"host-0": [1.0] * 10, "host-2": [1.0] * 10}], FAMILY) is None


def cells(**words):
    base = {"spawn p50": "within", "wake p99": "within", "echo64 p50": "within", "order-calm p99": "within", "peak": "within",
            "wake p50, ordinary, spinning": "not judged", "32x200 order p99": "better", "32x200 feeds p99": "better"}
    base.update({k.replace("_", " "): w for k, w in words.items()})
    return {c: {"word": w, "no_gain": False} for c, w in base.items()}


GOAL, GUARD = ["32x200 order p99", "32x200 feeds p99"], ["echo64 p50", "peak"]


def test_keep_drop_or_no_verdict():
    say = lambda c, **more: v.change(c, GOAL, GUARD, **more)
    assert say(cells())[0] == "KEEP"
    # one cell worse is enough, whatever the gain, also one that is no guard or counts in one direction only
    out = say(cells(spawn_p50="worse"))
    assert out[0] == "DROP" and "spawn p50" in out[1] and "worse" in out[1]
    assert say({**cells(), "wake p50, ordinary, spinning": {"word": "worse", "no_gain": True}})[0] == "DROP"
    # shown to have no gain in one of the two cells it was built for
    out = say({**cells(), GOAL[0]: {"word": "within", "no_gain": True}})
    assert out[0] == "DROP" and "no gain" in out[1] and GOAL[0] in out[1] and GOAL[1] not in out[1]
    # a gain that is merely not shown drops nothing and keeps nothing
    for word in ("open", "within"):
        out = say({**cells(), GOAL[0]: {"word": word, "no_gain": False}})
        assert out[0] == "NO VERDICT" and GOAL[0] in out[1]
    assert say({**cells(), GOAL[0]: {"word": "no result", "no_gain": False}})[0] == "NO VERDICT"
    # a guard has to be shown within its limit, or better
    for word in ("open", "no result"):
        out = say(cells(peak=word))
        assert out[0] == "NO VERDICT" and "peak" in out[1]
    assert say(cells(peak="better"))[0] == "KEEP"
    # any other cell can only be worse: open or without a result it stops nothing, and it is named
    out = say({**cells(wake_p99="open"), "order-calm p99": {"word": "no result", "no_gain": False}})
    assert out[0] == "KEEP" and "wake p99" in out[1] and "order-calm p99" in out[1]
    # a run that cannot see the planted fault decides nothing, also not a drop
    assert say(cells(echo64_p50="worse"), valid=False)[0] == "NO VERDICT"
    # a target or a guard that is not among the cells is a fault of the caller
    with pytest.raises(KeyError):
        v.change(cells(), ["no such cell"], GUARD)
    with pytest.raises(KeyError):
        v.change(cells(), GOAL, ["no such cell"])


def test_the_planted_fault_is_seen_on_one_host_by_itself():
    calm = [1.01, 0.99] * 5
    assert v.planted_seen([1.10] * 9 + [0.99], calm) and not v.planted_seen([1.10] * 8 + [0.99] * 2, calm)
    # 9 blocks need all 9, and 7 are too few
    assert v.planted_seen([1.10] * 9, calm) and not v.planted_seen([1.10] * 8 + [0.99], calm) and not v.planted_seen([1.10] * 7, calm)
    # sooner is not seen, 2% is not either, and neither is a wait that is no larger than what the two copies differ by
    assert not v.planted_seen([0.90] * 10, calm) and not v.planted_seen([1.02] * 10, calm)
    apart = [1.12] * 6 + [0.95] * 4
    assert not v.planted_seen([1.10] * 10, apart) and v.planted_seen([1.15] * 10, apart)
    # two copies that the same rule calls different, or none
    assert not v.planted_seen([1.30] * 10, [1.05] * 10) and not v.planted_seen([1.30] * 10, [])


def test_ahead_behind_even_and_open():
    f = {"host-0": 0.02, "host-1": 0.03}
    word = lambda a, b, floors=f: v.pair(TWO(a, b), family=38, floors=floors)["word"]
    assert word([0.70] * 10, [0.72] * 10) == "ahead"
    assert word([1.40] * 10, [1.38] * 10) == "behind"
    assert word([1.03, 0.97] * 5, [1.02, 0.99] * 5) == "even"
    # 4% sooner in every block: more than even can show a lead, less than ahead needs
    assert word([0.96] * 10, [0.96] * 10) == "even"
    # 7% later or sooner in every block is not even, though every block is within 10%
    assert word([1.07] * 10, [1.0] * 10) == "open" and word([0.93] * 10, [0.93] * 10, {"host-0": 0.02, "host-1": 0.08}) == "open"
    # a median of exactly 5% is still even
    assert word([1.05] * 10, [1.0] * 10) == "even" and word([1.0] * 10, [1 / 1.05] * 10) == "even"
    # level, but the two copies of one binary are 6% apart on one host
    assert word([1.0] * 10, [1.0] * 10, {"host-0": 0.02, "host-1": 0.06}) == "open"
    # 12% sooner on one host and level on the other: neither
    assert word([0.88] * 10, [1.00] * 10) == "open"
    # three blocks against it
    assert word([0.70] * 7 + [1.0] * 3, [0.72] * 10) == "open"
    assert word([0.70] * 10, [0.72] * 10, None) == "no result"
    assert word([0.70] * 10, [0.72] * 10, {"host-0": 0.02}) == "no result"
    assert v.pair({"host-0": [0.7] * 10}, family=38, floors=f)["word"] == "no result"


def test_each_side_of_a_margin_by_itself():
    # better: 31 blocks of 34 are below, which is more than the count asks for, and one host points the other way
    split = {"host-0": [0.9] * 30, "host-1": [1.03, 1.03, 1.03, 0.9]}
    assert v.judge(split, limit=0.10, family=FAMILY, least=4)["word"] != "better"
    assert v.judge({"host-0": [0.9] * 30, "host-1": [0.9] * 4}, limit=0.10, family=FAMILY, least=4)["word"] == "better"
    # as far from 1 as the copies is not further
    worse = TWO([1.05] * 10, [1.05] * 10)
    assert v.judge(worse, limit=0.10, family=FAMILY, floor=1.05 - 1)["word"] == "within" and v.judge(worse, limit=0.10, family=FAMILY, floor=0.049)["word"] == "worse"
    # within: 27 blocks of 40 for a chance of 2.5%. 26 would do for 5%
    at = lambda under: {"host-0": [1.0] * 14 + [1.2] * 6, "host-1": [1.0] * (under - 14) + [1.2] * (34 - under)}
    assert v.judge(at(27), limit=0.10, family=18)["word"] == "within" and v.judge(at(26), limit=0.10, family=18)["word"] == "open"
    # eight blocks on each host are enough
    eight = TWO([1.0] * 8, [1.0] * 8)
    assert v.judge(eight, limit=0.10, family=FAMILY)["word"] == "within" and v.floor(eight, FAMILY) == 0


def test_behind_and_even_need_all_that_ahead_needs():
    f = {"host-0": 0.02, "host-1": 0.03}
    # behind: the copies are 12% apart on one host, and the lag there is 10%
    late = TWO([1.10] * 10, [1.10] * 10)
    assert v.pair(late, family=38, floors=f)["word"] == "behind" and v.pair(late, family=38, floors={**f, "host-1": 0.12})["word"] == "open"
    # behind: 31 blocks of 34 are above, and one host's median is level
    split = {"host-0": [1.4] * 30, "host-1": [1.0, 1.0, 1.0, 1.4]}
    assert v.pair(split, family=38, floors=f, least=4)["word"] == "open"
    assert v.pair({"host-0": [1.4] * 30, "host-1": [1.4] * 4}, family=38, floors=f, least=4)["word"] == "behind"
    # even: 15 level blocks of 20, and the other five on one side only, 13 to 15% away
    side = lambda r: TWO([1.0] * 7 + [r] * 3, [1.0] * 8 + [r] * 2)
    assert v.pair(side(1.0), family=38, floors=f)["word"] == "even"
    assert v.pair(side(1.15), family=38, floors=f)["word"] == "open" and v.pair(side(0.87), family=38, floors=f)["word"] == "open"


def test_worse_anywhere_comes_before_a_target_without_a_result():
    lost = {GOAL[0]: {"word": "no result", "no_gain": False}}
    assert v.change({**cells(spawn_p50="worse"), **lost}, GOAL, GUARD)[0] == "DROP"
    # and a target without a result before one that is shown to have no gain
    assert v.change({**cells(), **lost, GOAL[1]: {"word": "within", "no_gain": True}}, GOAL, GUARD)[0] == "NO VERDICT"


# --- the page, the trials file and the rules say the same

def table():
    """{row of the trials file: (binary, runtime, settings, the other variables)}"""
    with open(os.path.join(ROOT, "configs", "rt2", "next-order.trials")) as f:
        rows = [ln.split("|") for ln in f.read().splitlines() if ln and not ln.startswith("#")]
    out = {}
    for name, binary, runtime, env in rows:
        given = dict(e.split("=", 1) for e in env.split(";"))
        assert name not in out, name
        out[name] = (binary, runtime, json.loads(given.pop("ARL_KNOBS")), given)
    return out


def test_every_row_runs_the_binary_and_the_settings_of_its_name():
    first = {"urgent": "biased", "turn": True}
    forms = {"": {}, "-s1": {}, "-base": {}, "-first": first, "-biased": {"urgent": "biased"}, "-park": {"idle": "park"}, "-noahead": {"read_ahead": False},
             "-s1-planted": {"plant_order_ns": 1000}, "-planted-small": {"plant_order_ns": 300}, "-planted-small-10": {"plant_order_ns": 300},
             "-buffered": {"buffered": True}, "-buffered-first": {"buffered": True, **first}, "-buffered-first-ev1": {"buffered": True, **first, "event_interval": 1}}
    seen = set()
    for name, row in table().items():
        who, form = re.fullmatch(r"(plain-held|[a-z0-9]+)(.*?)(?:-aa)?", name).groups()
        build = f"-{who}" if who in ("c0", "c1", "c2") else ""
        want = (f"target/release{build}/order_burst", "rt2" if build else who, {"pin_core": 3, **forms[form]}, {"ARL_ORDER_CPUS": "2,4"})
        assert row == want, name
        seen.add(who)
    assert seen == {"plain", "plain-held", "tokio", "smol", "glommio", "monoio", "compio", "rt2", "c0", "c1", "c2"}


def test_a_row_and_the_one_it_is_set_against_differ_in_one_thing():
    rows, (_, _, against) = table(), TRIALS
    for row, other in against:
        (b1, r1, s1, e1), (b2, r2, s2, e2) = rows[row], rows[other]
        assert e1 == e2, row
        if row.endswith("-aa"):
            assert rows[row] == rows[other], row
        elif "planted" in row:
            assert (b1, r1, {k: x for k, x in s1.items() if k != "plant_order_ns"}) == (b2, r2, s2) and s1["plant_order_ns"] > 0, row
        elif row == "c0-base":
            assert b1 != b2 and (r1, s1) == (r2, s2), row
        else:   # a rival, which has to be told to read ahead and how often to look at its sockets
            assert b1 == b2 and r1 == "rt2" != r2 and s2["buffered"] is True and s2.get("event_interval", 1) == 1, row
            assert {k: x for k, x in s1.items() if k != "idle"} == {k: x for k, x in s2.items() if k not in ("buffered", "event_interval")}, row
    # the rows of a change are those of main in another binary, and no two versions share one
    for name in ("c1", "c2"):
        for cell, c in v.registered(name, TRIALS).items():
            row, other = cell.split(" ")[0].split("/")
            if c["launch"] == "order":
                assert rows[row][0] == f"target/release-{name}/order_burst" and rows[other][0] == "target/release/order_burst" and rows[row][1:] == rows[other][1:], row


def test_the_page_has_the_margins_and_the_counts_of_the_rules():
    pct = lambda x: f"{round(x * 100)}%"
    call, ahead, p50, p99, wake = pct(v.CALL - 1), pct(v.AHEAD - 1), pct(v._limit("p50")), pct(v._limit("p99")), pct(v._limit("p50", True))
    assert v._limit("peak") == v._limit("p50") and v._limit("p99", True) == v._limit("p50", True) and v._limit("feeds p99") == v._limit("p99")
    for said in (f"| **worse** | enough blocks are more than {call} worse (the count above), every host's median is more than {call} worse, and",
                 f"The limit is **{p50} for a p50 and for the peak, {p99} for a p99, and {wake} for both figures of `wake`**.",
                 f"a host with fewer than {v.LEAST} valid blocks, or no floor |", f"with two hosts and at least {v.LEAST} blocks on each",
                 f"at or above 1 / {v.CALL:.2f}, and so is every host's median",
                 f"| **ahead** | enough blocks are more than {ahead} sooner, and on every host the median is more than {ahead} sooner and further from 1 than both copies differ by there |",
                 f"| **even** | enough blocks are under {v.EVEN:.2f} and enough are over 1 / {v.EVEN:.2f}, and on every host the median is within {ahead} either way and so are both copies |",
                 f"{v.needed(10, 0.05 / 2 / 2)} of 10 blocks and the median more than {call} worse"):
        assert said in PAGE, said
    # the table of the families, every count worked out again
    blocks = {launch: hosts * n for launch, (hosts, n) in v.LAUNCHES.items()}
    family = {(name, c["launch"]): c["family"] for name in ("c1", "c2") for c in v.registered(name, TRIALS).values()}
    pairs = {f: len(c) for f, c in v.registered_pairs("rt2", TRIALS).items()}
    k = lambda launch, m: v.needed(blocks[launch], 0.05 / m / 2)
    within = lambda launch: v.needed(blocks[launch], 0.025)
    assert k("order", family["c1", "order"]) == k("order", family["c2", "order"]) and pairs["p50"] == pairs["p99"]
    lat, tput = family["c1", "latency"], family["c1", "throughput"]
    for row in (f"| a change, order launch | {family['c1', 'order']} cells for `c1` and {family['c2', 'order']} for `c2` | {blocks['order']} | {k('order', family['c1', 'order'])} | {within('order')} |",
                f"| a change, latency launch | {lat} cells | {blocks['latency']}, `wake` {blocks['wake']} | {k('latency', lat)}, `wake` {k('wake', lat)} | {within('latency')}, `wake` {within('wake')} |",
                f"| a change, throughput launch | {tput} cells | {blocks['throughput']} | {k('throughput', tput)} | {within('throughput')} |",
                f"and the same for its p99 | {pairs['p99']} pairs each | {blocks['order']} | {k('order', pairs['p99'])} | {k('order', pairs['p99'])} |",
                f"the feeds' delay | {pairs['feeds p99']} pairs | {blocks['order']} | {k('order', pairs['feeds p99'])} | {k('order', pairs['feeds p99'])} |",
                f"| the planted fault, on each host by itself | {len(v.PLANTED)} cells | {v.LAUNCHES['order'][1]} | {v.needed(10, 0.05 / 2 / 2)} | |"):
        assert row in PAGE, row
    # the hosts and the blocks of each launch, and the limit of each guard
    row = {ln.split(" | ")[0][2:]: ln.split(" | ") for ln in PAGE.splitlines() if re.match(r"\| (order|latency|throughput) \| \d x ", ln)}
    n = {launch: (int(r[1].split(" x ")[0]), r[3]) for launch, r in row.items()}
    want = {launch: (hosts, str(b)) for launch, (hosts, b) in v.LAUNCHES.items() if launch != "wake"}
    want["latency"] = (3, f"{v.LAUNCHES['latency'][1]}, `wake` {v.LAUNCHES['wake'][1]}")
    assert n == want and v.LAUNCHES["wake"][0] == 3
    for name in ("c1", "c2"):
        for g in v.GUARDS[name]:
            line = [ln for ln in PAGE.splitlines() if ln.startswith(f"| `{g.replace(name, 'cX')}`") and re.search(r"\| \d+% \| \d+% \|", ln)]
            assert len(line) == 1 and f"| {pct(v.registered(name, TRIALS)[g]['limit'])} |" == re.search(r"\| \d+% \|", line[0]).group(), g


def test_the_cells_of_a_change_come_from_the_trials_file():
    for name, order in (("c1", 53), ("c2", 36)):
        reg = v.registered(name, TRIALS)
        launches = [c["launch"] for c in reg.values()]
        assert {x: launches.count(x) for x in set(launches)} == {"order": order, "latency": 47, "throughput": 18}
        assert all(c["family"] == launches.count(c["launch"]) for c in reg.values())
        assert set(v.TARGETS[name]) | set(v.GUARDS[name]) <= set(reg) and not set(v.TARGETS[name]) & set(v.GUARDS[name])
        assert len(v.GUARDS[name]) == 12 and all(reg[c]["limit"] for c in v.GUARDS[name])
    c1, c2 = v.registered("c1", TRIALS), v.registered("c2", TRIALS)
    # asked first by its own select, and the control of the biggest flood, count like every other cell
    assert "c1-biased/rt2-biased order-burst-32x200 p99" in c1 and "c2-base/rt2-base order-alone-32x200 p99" in c2
    # a row that may sleep runs in the quiet workload alone, and a control has no feeds' delay
    assert [c for c in c1 if c.startswith("c1-park/rt2-park")] == ["c1-park/rt2-park order-calm p50", "c1-park/rt2-park order-calm p99"]
    assert "c1-base/rt2-base order-burst-8x10 feeds p99" in c1 and "c1-base/rt2-base order-alone-10 feeds p99" not in c1
    # the limits: 5% for a p50 and the peak, 10% for a p99, 15% for wake, one direction for spinning wake in the ordinary pass
    limits = {"c1-base/rt2-base order-calm p50": 0.05, "c1-spin/main-spin peak": 0.05, "c1-base/rt2-base order-calm p99": 0.10, "c1-direct/main-direct quiet wake p50": 0.15,
              "c1-park/main-park ordinary wake p99": 0.15, "c1-direct/main-direct ordinary wake p50": None, "c1-direct/main-direct ordinary wake p99": None}
    assert {c: c1[c]["limit"] for c in limits} == limits
    assert "c1-park/main-park ordinary t2o-steady p99" not in c1   # printed without a word


def test_the_pairs_come_from_the_trials_file():
    pairs = v.registered_pairs("rt2", TRIALS)
    assert {f: len(c) for f, c in pairs.items()} == {"p50": 38, "p99": 38, "feeds p99": 15}
    assert "rt2-first/compio-buffered-first-ev1 order-burst-32x200" in pairs["p99"] and "rt2-park/smol-buffered order-calm" in pairs["p50"]
    # glommio's asked-first row is printed only, and the feeds' delay has a word with a task per feed only
    assert not any("glommio-buffered-first" in c for f in pairs.values() for c in f) and all(c.startswith("rt2-base/") for c in pairs["feeds p99"])
    assert {f: len(c) for f, c in v.registered_pairs("c1", TRIALS).items()} == {"p50": 38, "p99": 38, "feeds p99": 15}


def test_the_page_names_every_target_guard_and_count():
    for name in ("c1", "c2"):
        for cell in v.TARGETS[name] + v.GUARDS[name]:
            assert f"`{cell.replace(name, 'cX')}`" in PAGE, cell
    rows, only, _ = TRIALS
    runs = sum(len(only.get(r, v.WORKLOADS)) for r in rows)
    assert (len(rows), len(v.STAGE_1 & set(rows)), runs) == (34, 5, 208)
    for said in (f"{len(rows)} trials, 7 workloads", f"{runs * 10:,} runs", "53 cells for `c1` and 36 for `c2`", "47 cells", "18 cells", "38 pairs", "15 for the feeds' delay"):
        assert said in PAGE, said
    # every row of the file stands on the page, a rival's -first rows by the name before it
    assert not [r for r in rows if f"`{r}`" not in PAGE and f"`{re.sub('-first$', '', r)}`" not in PAGE]


# --- the command

def document():
    """A round in which change 1 gains where it was built to, change 2 gains nothing, and rt2 is ahead of every rival."""
    make = lambda name, gain: {c: {"hosts": gain if c in v.TARGETS[name] else SAME, "twins": {"aa": SAME, "c0": SAME}} for c in v.registered(name, TRIALS)}
    lead = {"hosts": TWO([0.7] * 10, [0.72] * 10), "twins": {"rt2-base-aa": SAME, "tokio-buffered-aa": SAME}}
    return {"controls_ok": True, "planted": {c: {"hosts": TWO([1.12] * 10, [1.11] * 10), "copy": SAME} for c in v.PLANTED},
            "changes": {"c1": make("c1", TWO([0.7] * 10, [0.72] * 10)), "c2": make("c2", SAME)},
            "pairs": {"rt2": {f: dict.fromkeys(cs, lead) for f, cs in v.registered_pairs("rt2", TRIALS).items()}}}


@pytest.fixture
def run(tmp_path):
    def go(doc):
        p = tmp_path / "cells.json"
        p.write_text(json.dumps(doc))
        return subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "rt2_next_verdict.py"), str(p)], capture_output=True, text=True)
    return go


def test_the_command_reads_cells_and_prints_the_verdict(run):
    out = run(document())
    assert out.returncode == 0, out.stderr
    assert "c1: KEEP" in out.stdout and "c2: DROP: no gain" in out.stdout and "rt2-base/tokio-buffered order-burst-32x200 p99: ahead" in out.stdout


def test_the_command_decides_nothing_when_the_launch_cannot_see(run):
    doc = document()
    doc["planted"][v.PLANTED[0]]["hosts"]["host-1"] = [1.0] * 10   # seen on one host only
    out = run(doc)
    assert "c1: NO VERDICT" in out.stdout and "c2: NO VERDICT" in out.stdout and "planted fault was not seen" in out.stdout and ": ahead" not in out.stdout
    for broken in ({"controls_ok": False}, {"controls_ok": None}, {"planted": {}}):
        out = run({**document(), **broken})
        assert "c1: NO VERDICT" in out.stdout and ": ahead" not in out.stdout


def test_a_cell_or_a_copy_that_is_missing_is_no_result_and_an_unknown_cell_is_refused(run):
    doc, guard = document(), v.GUARDS["c1"][0]
    del doc["changes"]["c1"][guard]
    out = run(doc)
    assert f"{guard}: no result" in out.stdout and "c1: NO VERDICT" in out.stdout
    # the build that does nothing is a copy like the other: without it, or when the rule calls it different from main, there is no floor
    for c0 in (None, TWO([1.06] * 10, [1.07] * 10)):
        doc = document()
        doc["changes"]["c1"][guard]["twins"] = {"aa": SAME, "c0": c0}
        assert "c1: NO VERDICT" in run(doc).stdout
    doc = document()
    doc["changes"]["c1"]["c1-base/rt2-base order-calm p95"] = {"hosts": SAME, "twins": {}}
    out = run(doc)
    assert out.returncode != 0 and "not registered" in out.stderr
    doc = document()
    doc["pairs"]["rt2"]["p99"]["rt2-first/glommio-buffered-first order-burst-32x200"] = {"hosts": SAME, "twins": {}}
    out = run(doc)
    assert out.returncode != 0 and "not registered" in out.stderr


def test_pairs_of_a_change_are_judged_only_when_it_stays(run):
    doc = document()
    for name in ("c1", "c2"):
        doc["pairs"][name] = {f: {c.replace("rt2-", name + "-", 1): d for c, d in cs.items()} for f, cs in doc["pairs"]["rt2"].items()}
    out = run(doc).stdout
    assert "c1-base/tokio-buffered order-burst-32x200 p99: ahead" in out and "c2-base/tokio-buffered" not in out


# What the command refuses: an error, another exit code than 0, and not one line of a verdict. Each case changes one thing in a good document.

def every_block(doc, to):
    """Both cells that change 1 was built for and every pair, with `to` as each of their ratios."""
    for cell in [doc["changes"]["c1"][c] for c in v.TARGETS["c1"]] + [c for cs in doc["pairs"]["rt2"].values() for c in cs.values()]:
        cell["hosts"] = TWO([to] * 10, [to] * 10)


def one_block(doc, to):
    doc["changes"]["c1"]["c1-base/rt2-base order-calm p50"]["hosts"]["host-1"][3] = to


def guards(doc, part, blocks):
    for g in v.GUARDS["c1"]:
        cell = doc["changes"]["c1"][g]
        if part == "hosts":
            cell["hosts"] = TWO(blocks, blocks)
        else:
            cell["twins"][part] = TWO(blocks, blocks)


def twice(doc):
    for cells in [doc["changes"]["c1"], *doc["pairs"]["rt2"].values()]:
        for cell in cells.values():
            cell["hosts"] = {h: rs * 2 for h, rs in cell["hosts"].items()}


def rename(cell, part, hosts):
    cell[part] = {hosts.get(h, h): rs for h, rs in cell[part].items()}


def of(doc, cell):
    return doc["changes"]["c1"][cell]


NAN, INF = float("nan"), float("inf")
ORDER, WAKE, SPAWN, PEAK = ("c1-base/rt2-base order-calm p50", "c1-direct/main-direct quiet wake p50", "c1-direct/main-direct quiet spawn p50", "c1-spin/main-spin peak")
BAD = {
    # no ratio of two times
    "0 in the targets and the pairs": lambda d: every_block(d, 0),
    "-1 in the targets and the pairs": lambda d: every_block(d, -1),
    "-Infinity in the targets and the pairs": lambda d: every_block(d, -INF),
    "NaN beside 7 good blocks in every guard": lambda d: guards(d, "hosts", [1.0] * 7 + [NAN]),
    "NaN in 5 of 20 blocks of every guard": lambda d: guards(d, "hosts", [1.0] * 7 + [NAN] * 3),
    "a copy of NaN": lambda d: guards(d, "c0", [NAN] * 10),
    **{f"one block is {x!r}": lambda d, x=x: one_block(d, x) for x in (0, 0.0, -0.5, INF, NAN, True, None, "1.0", [1.0])},
    "one block is larger than a float can be": lambda d: one_block(d, 10 ** 400),
    "a planted block of 0": lambda d: d["planted"][v.PLANTED[0]]["hosts"]["host-0"].__setitem__(0, 0),
    "a block of a planted copy of 0": lambda d: d["planted"][v.PLANTED[1]]["copy"]["host-0"].__setitem__(0, 0),
    "a block of a pair's copy of 0": lambda d: d["pairs"]["rt2"]["p99"]["rt2-base/tokio-buffered order-burst-32x200"]["twins"]["tokio-buffered-aa"]["host-0"].__setitem__(0, 0),
    # more than the launch has
    "every block twice": twice,
    "11 blocks in the order launch": lambda d: of(d, ORDER)["hosts"]["host-0"].append(1.0),
    "11 blocks of a copy": lambda d: of(d, ORDER)["twins"]["c0"]["host-0"].append(1.0),
    "11 planted blocks": lambda d: d["planted"][v.PLANTED[0]]["hosts"]["host-0"].append(1.12),
    "11 blocks in a pair": lambda d: d["pairs"]["rt2"]["p50"]["rt2-base/tokio-buffered order-burst-32x200"]["hosts"]["host-0"].append(0.7),
    "13 blocks in the latency launch": lambda d: of(d, SPAWN).update(hosts=TWO([1.0] * 13, [1.0] * 12)),
    "25 blocks of wake": lambda d: of(d, WAKE).update(hosts=TWO([1.0] * 25, [1.0] * 24)),
    "21 blocks in the throughput launch": lambda d: of(d, PEAK).update(hosts=TWO([1.0] * 21, [1.0] * 20)),
    "a third host in the order launch": lambda d: of(d, ORDER)["hosts"].update({"host-2": [1.0] * 10}),
    "a third host in the throughput launch": lambda d: of(d, PEAK)["hosts"].update({"host-2": [1.0] * 10}),
    "a fourth host in the latency launch": lambda d: of(d, SPAWN)["hosts"].update({"host-2": [1.0] * 10, "host-3": [1.0] * 10}),
    "a fourth host of wake": lambda d: of(d, WAKE)["hosts"].update({"host-2": [1.0] * 10, "host-3": [1.0] * 10}),
    # a host that the launch does not have
    "the wait was planted on other hosts": lambda d: [rename(c, part, {"host-0": "x0", "host-1": "x1"}) for c in d["planted"].values() for part in ("hosts", "copy")],
    "the wait was planted on one of the hosts": lambda d: [c[part].pop("host-1") for c in d["planted"].values() for part in ("hosts", "copy")],
    "a cell from another host": lambda d: rename(of(d, ORDER), "hosts", {"host-1": "host-9"}),
    "a copy from another host": lambda d: rename(of(d, PEAK)["twins"], "c0", {"host-1": "host-9"}),
    "a planted copy from another host": lambda d: rename(d["planted"][v.PLANTED[0]], "copy", {"host-1": "host-9"}),
    "a pair from another host": lambda d: rename(d["pairs"]["rt2"]["p99"]["rt2-base/tokio-buffered order-burst-32x200"], "hosts", {"host-1": "host-9"}),
    # names that nobody registered, also in what is judged last
    "a cell": lambda d: d["changes"]["c2"].update({"c2-base/rt2-base order-calm p95": {"hosts": SAME, "twins": {}}}),
    "a pair": lambda d: d["pairs"]["rt2"]["p99"].update({"rt2-first/glommio-buffered-first order-burst-32x200": {"hosts": SAME, "twins": {}}}),
    "a figure": lambda d: d["pairs"]["rt2"].update({"p95": {}}),
    "a change": lambda d: d["changes"].update({"c3": {}}),
    "the pairs of a change": lambda d: d["pairs"].update({"c3": {}}),
    "a planted cell": lambda d: d["planted"].update({"rt2-s1-planted/rt2-s1 order-calm p99": {"hosts": SAME, "copy": SAME}}),
    "a copy": lambda d: of(d, ORDER)["twins"].update({"bb": SAME}),
    "a part of the document": lambda d: d.update({"change": {}}),
    # another form
    "blocks that are no list": lambda d: of(d, ORDER)["hosts"].update({"host-0": 1.0}),
    "a cell that is a list": lambda d: d["changes"]["c1"].update({ORDER: [1.0] * 10}),
    "an empty document": lambda d: d.clear(),
}


def refused(out):
    assert out.returncode != 0 and out.stdout == "" and out.stderr.startswith("error: ") and "Traceback" not in out.stderr, (out.returncode, out.stdout[:300], out.stderr[-600:])


@pytest.mark.parametrize("case", BAD)
def test_the_command_refuses(run, case):
    doc = json.loads(json.dumps(document()))
    BAD[case](doc)
    refused(run(doc))


def test_the_command_refuses_a_file_that_is_no_document_of_its_kind(run, tmp_path):
    def text(t):
        (tmp_path / "raw.json").write_text(t)
        return subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "rt2_next_verdict.py"), str(tmp_path / "raw.json")], capture_output=True, text=True)
    good = json.dumps(document())
    assert text(good).returncode == 0
    # a key that stands twice: Python's json would take the last one
    twice = good[:-1] + ', "changes": ' + json.dumps(document()["changes"]) + "}"
    assert json.loads(twice) == json.loads(good)
    refused(text(twice))
    for t in ("", "[]", "{}", "null", "1", good[:-1], good.replace("0.72", "1e999", 1), good.replace("0.72", "Infinity", 1)):
        refused(text(t))


def test_what_was_lost_stays_a_shorter_list(run):
    """Fewer blocks or hosts than registered is no fault of the file. Seven blocks or one host are no result, eight are one."""
    doc = document()
    doc["changes"]["c1"][ORDER] = {"hosts": TWO([1.0] * 10, [1.0] * 7), "twins": {"aa": SAME, "c0": SAME}}
    doc["changes"]["c1"][SPAWN] = {"hosts": {"host-0": [1.0] * 10}, "twins": {"aa": SAME, "c0": SAME}}
    doc["changes"]["c1"][PEAK] = {"hosts": TWO([1.0] * 8, [1.0] * 8), "twins": {"aa": SAME, "c0": SAME}}
    asleep = "c1-park/main-park quiet wake p50"   # no guard, as the first two
    doc["changes"]["c1"][asleep] = {"hosts": TWO([1.0] * 10, []), "twins": {"aa": SAME, "c0": SAME}}
    # all that the launches have is taken: 24 blocks of wake, 12 of the other tests on three hosts, 20 of the throughput
    full = lambda n, hosts: {f"host-{i}": [1.0] * n for i in range(hosts)}
    for cell, n, hosts in (("c1-direct/main-direct quiet wake p99", 24, 3), ("c1-direct/main-direct quiet spawn p99", 12, 3), ("c1-spin/main-spin idle p50", 20, 2)):
        doc["changes"]["c1"][cell] = {"hosts": full(n, hosts), "twins": {"aa": full(n, hosts), "c0": full(n, hosts)}}
    out = run(doc)
    assert out.returncode == 0, out.stderr
    for cell, word in ((ORDER, "no result"), (SPAWN, "no result"), (asleep, "no result"), (PEAK, "within"), ("c1-direct/main-direct quiet wake p99", "within"),
                       ("c1-direct/main-direct quiet spawn p99", "within"), ("c1-spin/main-spin idle p50", "within")):
        assert f"c1: {cell}: {word} " in out.stdout, cell
    assert "c1: KEEP" in out.stdout
    # wake runs on hosts of its own, which may have other names than those of the other tests
    doc = json.loads(json.dumps(document()))
    for c, cell in [x for cells in doc["changes"].values() for x in cells.items()]:
        if " wake " in c:
            cell["hosts"] = {"wake-" + h: rs for h, rs in cell["hosts"].items()}
            cell["twins"] = {t: {"wake-" + h: rs for h, rs in hosts.items()} for t, hosts in cell["twins"].items()}
    assert "c1: KEEP" in run(doc).stdout


def test_a_change_that_is_not_in_the_data_is_named(run):
    doc = document()
    del doc["changes"]["c2"]
    out = run(doc)
    assert out.returncode == 0 and "c1: KEEP" in out.stdout and "c2: left out: it is not in the data" in out.stdout
    assert "it is not in the data" not in run(document()).stdout


def test_the_pairs_of_rt2_that_are_not_in_the_data_are_named(run):
    says = "rt2: its pairs are left out: they are not in the data"
    without, empty, other = document(), document(), document()
    del without["pairs"]
    empty["pairs"] = {}
    other["pairs"] = {"c1": {}}
    for doc in (without, empty, other):
        out = run(doc)
        assert out.returncode == 0 and "c1: KEEP" in out.stdout and out.stdout.splitlines().count(says) == 1, out.stdout[-600:]
    # with rt2 there and nothing in it, each pair has its own line
    doc = {**document(), "pairs": {"rt2": {}}}
    pairs = sum(len(cs) for cs in v.registered_pairs("rt2", TRIALS).values())
    lines = [ln for ln in run(doc).stdout.splitlines() if ln.startswith("rt2-")]
    assert len(lines) == pairs and all(": no result " in ln for ln in lines) and says not in run(doc).stdout


def test_the_pairs_of_a_change_that_stays_and_are_not_in_the_data_are_named(run):
    """Its word stays, since the pairs have no part in it, and none of its pairs gets one."""
    says = "its pairs are left out: they are not in the data"
    out = run(document())
    assert out.returncode == 0 and "c1: KEEP" in out.stdout and "c2: DROP" in out.stdout
    assert [ln for ln in out.stdout.splitlines() if says in ln] == [f"c1: {says}"]   # c2 does not stay, so nobody looks for its pairs
    assert not [ln for ln in out.stdout.splitlines() if ln.startswith("c1-")]
    # with c1 there and nothing in it, each pair has its own line
    doc = document()
    doc["pairs"]["c1"] = {}
    out = run(doc).stdout
    assert says not in out and "c1-base/tokio-buffered order-burst-32x200 p99: no result" in out
    # a launch that cannot see keeps no change
    assert says not in run({**document(), "controls_ok": False}).stdout


def test_the_controls_passed_only_when_the_data_say_true(run):
    doc = document()
    del doc["controls_ok"]
    for bad in (doc, *({**document(), "controls_ok": x} for x in ("true", "false", 1, [True]))):
        out = run(bad)
        assert out.returncode == 0 and "c1: NO VERDICT" in out.stdout and "a control failed" in out.stdout and "KEEP" not in out.stdout, bad.get("controls_ok")


def test_a_planted_cell_without_its_copy_is_not_seen(run):
    for cell in v.PLANTED:
        for lose in (lambda d: d.pop("copy"), lambda d: d.update(copy=None), lambda d: d.update(copy={"host-0": [1.0] * 10})):
            doc = json.loads(json.dumps(document()))
            lose(doc["planted"][cell])
            out = run(doc)
            assert out.returncode == 0 and "c1: NO VERDICT" in out.stdout and f"the planted fault was not seen: {cell}" in out.stdout, cell


def test_a_host_that_the_whole_order_launch_lost_after_the_planted_wait_is_no_error(run):
    doc = json.loads(json.dumps(document()))
    for name, cells in doc["changes"].items():
        for c, d in cells.items():
            if v.registered(name, TRIALS)[c]["launch"] == "order":
                for hosts in (d["hosts"], *d["twins"].values()):
                    del hosts["host-1"]
    for cells in doc["pairs"]["rt2"].values():
        for d in cells.values():
            for hosts in (d["hosts"], *d["twins"].values()):
                hosts.pop("host-1", None)
    out = run(doc)
    assert out.returncode == 0, out.stderr
    assert f"c1: {ORDER}: no result " in out.stdout and f"c1: {PEAK}: within " in out.stdout and "c1: NO VERDICT: no result where it was meant to help" in out.stdout
    assert "rt2-base/tokio-buffered order-burst-32x200 p99: no result " in out.stdout


def test_a_ratio_may_be_written_as_a_whole_number(run):
    doc = document()
    doc["changes"]["c1"][ORDER] = {"hosts": TWO([1] * 10, [1] * 10), "twins": {"aa": TWO([1] * 10, [1] * 10), "c0": SAME}}
    out = run(doc)
    assert out.returncode == 0 and out.stdout == run(document()).stdout, out.stderr


# The rules through the command: whole documents in which one rule alone decides the word.

def say(run, doc, start):
    """The one line of the command that starts with `start`, without it."""
    out = run(doc)
    assert out.returncode == 0, out.stderr
    lines = [ln[len(start):] for ln in out.stdout.splitlines() if ln.startswith(start)]
    assert len(lines) == 1, (start, lines)
    return lines[0]


def test_the_command_corrects_for_the_number_of_cells(run):
    # 16 blocks of 20: enough for one cell (15), not for 53 or for 38 pairs (18)
    sixteen = lambda r: TWO([r] * 8 + [1.0] * 2, [r] * 8 + [1.0] * 2)
    doc = document()
    for t in v.TARGETS["c1"]:
        doc["changes"]["c1"][t]["hosts"] = sixteen(0.8)
    assert say(run, doc, "c1: NO VERDICT: ").startswith("a gain is neither shown nor ruled out")
    doc = document()
    doc["changes"]["c1"]["c1-biased/rt2-biased order-burst-32x200 p99"]["hosts"] = sixteen(1.05)
    assert "c1-biased/rt2-biased order-burst-32x200 p99" not in say(run, doc, "c1: KEEP: ")
    doc, cell = document(), "rt2-base/tokio-buffered order-burst-32x200"
    doc["pairs"]["rt2"]["p99"][cell] = {**doc["pairs"]["rt2"]["p99"][cell], "hosts": sixteen(0.9)}
    assert say(run, doc, cell + " p99: ").startswith("open")
    # and the same for the copies: 4% apart in 16 blocks of 20 they are still copies, with a floor of 4%
    doc = document()
    doc["changes"]["c1"][ORDER] = {"hosts": SAME, "twins": {"aa": SAME, "c0": sixteen(1.04)}}
    assert say(run, doc, f"c1: {ORDER}: ").startswith("within")
    doc["pairs"]["rt2"]["p99"][cell] = {**doc["pairs"]["rt2"]["p99"][cell], "twins": {"rt2-base-aa": SAME, "tokio-buffered-aa": sixteen(1.04)}}
    assert say(run, doc, cell + " p99: ").startswith("ahead")


def test_the_command_takes_the_copies_of_the_same_hosts_and_the_larger_floor(run):
    # three hosts in the latency launch, and a copy that ran on two of them
    three = {f"host-{i}": [1.0] * 12 for i in range(3)}
    doc = document()
    doc["changes"]["c1"][SPAWN] = {"hosts": three, "twins": {"aa": three, "c0": three}}
    assert say(run, doc, f"c1: {SPAWN}: ").startswith("within")
    doc["changes"]["c1"][SPAWN] = {"hosts": three, "twins": {"aa": SAME, "c0": SAME}}
    assert say(run, doc, f"c1: {SPAWN}: ").startswith("no result")
    # the copies are 6% apart on one host and level on the other: 5% worse everywhere is not further than that
    doc = document()
    doc["changes"]["c1"][ORDER] = {"hosts": TWO([1.05] * 10, [1.05] * 10), "twins": {"aa": SAME, "c0": TWO([1.0] * 10, [1.06] * 10)}}
    assert say(run, doc, f"c1: {ORDER}: ").startswith("open")
    doc["changes"]["c1"][ORDER]["twins"]["c0"] = SAME
    assert say(run, doc, f"c1: {ORDER}: ").startswith("worse")


def test_the_command_needs_both_copies_for_a_pair(run):
    cell = "rt2-base/tokio-buffered order-burst-32x200"
    for copy in v.COPIES["pair"]:
        doc = json.loads(json.dumps(document()))
        del doc["pairs"]["rt2"]["p99"][cell]["twins"][copy]
        assert say(run, doc, cell + " p99: ").startswith("no result"), copy


def test_change_1_has_to_gain_in_both_of_its_cells(run):
    for lost in v.TARGETS["c1"]:
        doc = document()
        doc["changes"]["c1"][lost]["hosts"] = SAME
        assert say(run, doc, "c1: DROP: ") == "no gain in " + lost
    assert v.TARGETS == {"c1": ["c1-base/rt2-base order-burst-32x200 p99", "c1-base/rt2-base order-burst-32x200 feeds p99"], "c2": ["c2-spin/main-spin peak"]}


def test_wake_alone_can_drop_a_change_and_only_after_an_order_launch_that_can_see(run):
    slow = {c: {"hosts": TWO([1.4] * 24, [1.4] * 24), "twins": {"aa": SAME, "c0": SAME}} for c in v.registered("c1", TRIALS) if " wake " in c}
    planted = document()["planted"]
    assert say(run, {"controls_ok": True, "planted": planted, "changes": {"c1": slow}}, "c1: DROP: ").startswith("worse in ")
    unseen = lambda cell: {**planted, cell: {"hosts": SAME, "copy": SAME}}
    one_host = {c: {part: {"host-0": d[part]["host-0"]} for part in d} for c, d in planted.items()}
    # no order launch, one planted cell that was not seen, whichever of the two, and one host alone that saw both
    for seen in ({}, *map(unseen, v.PLANTED), one_host):
        assert say(run, {"controls_ok": True, "planted": seen, "changes": {"c1": slow}}, "c1: NO VERDICT: ").startswith("the run decides nothing")

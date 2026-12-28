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


def test_what_may_be_said_of_a_rival():
    assert v.said({"8x10": "ahead", "64x10": "ahead", "32x200": "ahead"}) == "ahead in every flood"
    assert v.said({"8x10": "even", "64x10": "ahead", "32x200": "ahead"}) == "at least even in every flood; ahead in 64x10, 32x200"
    assert v.said({"8x10": "even", "64x10": "open", "32x200": "behind"}) == "no sentence over the floods; behind in 32x200; open in 64x10; even in 8x10"
    assert v.said({"8x10": "no result", "64x10": "ahead", "32x200": "ahead"}) == "no sentence over the floods; no result in 8x10; ahead in 64x10, 32x200"


# --- the page, the trials file and the rules say the same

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

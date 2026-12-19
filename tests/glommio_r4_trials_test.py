"""configs/screening-next/glommio-r4.trials: glommio round 4 (docs/feedback-rounds.md, 'Round 3 to 4').
Round 3 scored pin3-spin10, pin3-spin5 and pin3-spin32 at 0.861 each, a three-way tie (worse host of the geometric mean of the four
unrounded p99 ratios, as finetune_trials.evaluate computes it), so nothing is combined and pin3-spin10 stays the middle by name order. Round 4 measures it again and tries the log-halfway values of 5 and 10 (7.07,
rounded: 7) and of 10 and 32 (17.9, rounded: 18), pin_core staying 3, each against the base."""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import SCRIPT, cli, rows, write, v
import finetune_trials

ROOT = os.path.join(os.path.dirname(SCRIPT), "..")
TF = os.path.join(ROOT, "configs", "screening-next", "glommio-r4.trials")
PASSES = os.path.join(ROOT, "configs", "screening-next", "passes")
BIN = "target/release/async-runtime-latency"


def trials():
    return {f[0]: f[1:] for f in (l.strip().split("|") for l in open(TF) if l.strip() and not l.startswith("#"))}


def test_the_four_trials_and_their_settings():
    t = trials()
    assert list(t) == ["glommio-base", "glommio-pin3-spin10", "glommio-pin3-spin7", "glommio-pin3-spin18"]
    knobs = {n: json.loads(f[2][len("ARL_KNOBS="):]) for n, f in t.items()}
    assert knobs == {"glommio-base": {}, "glommio-pin3-spin10": {"pin_core": 3, "spin_before_park_us": 10},
                     "glommio-pin3-spin7": {"pin_core": 3, "spin_before_park_us": 7},
                     "glommio-pin3-spin18": {"pin_core": 3, "spin_before_park_us": 18}}
    for f in t.values(): assert f[:2] == [BIN, "glommio-knob"]


def test_the_new_spin_values_are_the_rule_s_neighbours_of_the_round_3_best():
    spin, pin = ("knob", "spin_before_park_us"), ("knob", "pin_core")
    want = {x for k, x in finetune_trials.neighbours("glommio-knob", {spin: "10", pin: "3"}, {spin: {5, 10, 32, 100, 1000}}) if k == spin}
    assert want == {7, 18}
    got = {json.loads(f[2][len("ARL_KNOBS="):]).get("spin_before_park_us") for f in trials().values()}
    assert got - {None, 10} == want


def test_each_setup_is_contrasted_with_the_base_and_scored(tmp_path):
    t = trials()
    assert sorted(v.explicit(open(TF).read().splitlines())) == sorted((n, "glommio-base") for n in t if n != "glommio-base")
    f = write(str(tmp_path), "i.csv", [x[:3] + [t[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in t])])
    o = cli([f], TF)
    assert o.returncode == 0, o.stderr
    for n in t:
        if n != "glommio-base": assert f"| L | {n} | glommio-base |" in o.stdout, n


def test_the_passes_file_does_not_rerun_glommio_rounds_2_to_4():
    """glommio rounds 2, 3 and 4 ran or are running; the passes file now belongs to amendment A9 (tests/a9_trials_test.py) and must not hold them again."""
    labels = [l.split("|")[0] for l in open(PASSES) if l.strip() and not l.startswith("#")]
    for old in ("aws-glommio-r2", "aws-glommio-r3", "aws-glommio-r4", "aws-aa"): assert old not in labels, old
    assert not any(x.startswith("aws-glommio-r") for x in labels), labels   # A10 Round A has its own glommio passes (aws-glommio-a10a*)

"""configs/screening-next/glommio-r4.trials: glommio round 4 (docs/feedback-rounds.md, 'Round 3 to 4').
Round 3 scored pin3-spin10 0.861, pin3-spin5 0.861 and pin3-spin32 0.862 (worse host of the geometric mean of the four p99 ratios), so
nothing is combined and pin3-spin10 stays the middle. Round 4 measures it again and tries the log-halfway values of 5 and 10 (7.07,
rounded: 7) and of 10 and 32 (17.9, rounded: 18), pin_core staying 3, each against the base."""
import json, math, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import SCRIPT, cli, rows, write, v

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


def test_the_new_values_are_the_halfway_points_rounded():
    assert round(math.sqrt(5 * 10)) == 7
    assert round(math.sqrt(10 * 32)) == 18


def test_each_setup_is_contrasted_with_the_base_and_scored(tmp_path):
    t = trials()
    assert sorted(v.explicit(open(TF).read().splitlines())) == sorted((n, "glommio-base") for n in t if n != "glommio-base")
    f = write(str(tmp_path), "i.csv", [x[:3] + [t[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in t])])
    o = cli([f], TF)
    assert o.returncode == 0, o.stderr
    for n in t:
        if n != "glommio-base": assert f"| L | {n} | glommio-base |" in o.stdout, n


def test_the_passes_file_runs_only_round_4():
    lines = [l.strip() for l in open(PASSES) if l.strip() and not l.startswith("#")]
    assert lines == ["aws-glommio-r4|configs/screening-next/glommio-r4.trials|spawn wake timer1ms echo64|TRIAL_GRACE_S=15"]

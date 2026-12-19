"""configs/screening-next/glommio-r3.trials: glommio round 3 (docs/feedback-rounds.md, 'Round 2 to 3').
The best setup of round 2 is pin3-spin10 (spin_before_park_us 10, pin_core 3). Round 3 measures it again and tries one value below
(half: 5) and one above (log-halfway of 10 and 100, rounded up: 32), pin_core staying 3, each against the base."""
import json, os, sys
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import SCRIPT, cli, rows, write, v

ROOT = os.path.join(os.path.dirname(SCRIPT), "..")
TF = os.path.join(ROOT, "configs", "screening-next", "glommio-r3.trials")
PASSES = os.path.join(ROOT, "configs", "screening-next", "passes")
BIN = "target/release/async-runtime-latency"


def trials():
    return {f[0]: f[1:] for f in (l.strip().split("|") for l in open(TF) if l.strip() and not l.startswith("#"))}


def test_the_four_trials_and_their_settings():
    t = trials()
    assert list(t) == ["glommio-base", "glommio-pin3-spin10", "glommio-pin3-spin5", "glommio-pin3-spin32"]
    knobs = {n: json.loads(f[2][len("ARL_KNOBS="):]) for n, f in t.items()}
    assert knobs == {"glommio-base": {}, "glommio-pin3-spin10": {"pin_core": 3, "spin_before_park_us": 10},
                     "glommio-pin3-spin5": {"pin_core": 3, "spin_before_park_us": 5},
                     "glommio-pin3-spin32": {"pin_core": 3, "spin_before_park_us": 32}}
    for f in t.values(): assert f[:2] == [BIN, "glommio-knob"]


def test_each_setup_is_contrasted_with_the_base_and_scored(tmp_path):
    t = trials()
    assert sorted(v.explicit(open(TF).read().splitlines())) == sorted((n, "glommio-base") for n in t if n != "glommio-base")
    f = write(str(tmp_path), "i.csv", [x[:3] + [t[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in t])])
    o = cli([f], TF)
    assert o.returncode == 0, o.stderr
    for n in t:
        if n != "glommio-base": assert f"| L | {n} | glommio-base |" in o.stdout, n


def test_the_passes_file_no_longer_runs_round_2_or_3():
    """Round 3 ran (art2-rnext-1797639637-9013); the passes file now holds round 4 only (tests/glommio_r4_trials_test.py)."""
    lines = [l.strip() for l in open(PASSES) if l.strip() and not l.startswith("#")]
    labels = [l.split("|")[0] for l in lines]
    assert "aws-glommio-r3" not in labels and "aws-glommio-r2" not in labels and "aws-aa" not in labels
    assert not any("glommio-r3.trials" in l or "glommio-r2.trials" in l for l in lines)
    assert os.path.exists(TF)  # the round 3 trials file stays as the record

"""scripts/floor_table.py: what the two hosts of TPUT_STAGE=floor say. Every expected figure is worked out by hand from the numbers in `host`."""
import json
import pathlib
import subprocess
import sys

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
RATES = {"rt2-base": 300000, "null-et": 330000, "null-batch": 480000, "rt2-park": 290000, "tokio-base": 280000}


def host(d, rates=RATES, runs=20, outside=20, unknown=2, limited=(), valid=True, reps=3):
    """One host folder: `runs` runs a trial, and a profile of 100 busy samples with `outside` of them in the runtime."""
    (d / "floor").mkdir(parents=True)
    with open(d / "host-0.jsonl", "w") as f:
        for t, m in rates.items():
            for i in range(runs):
                f.write(json.dumps({"trial": t, "mst1ms": m + (i - (runs - 1) / 2) * 10, "mst_capped": False, "gen_limited": t in limited}) + "\n")
    for rate, out in ((137073, 90), (252000, outside)):
        for r in range(1, reps + 1):
            p = d / "floor" / f"profile-{rate}-{r}"
            p.mkdir()
            rows = {"kernel send": 100 - out - unknown, "runtime": out - 3, "program": 2, "other user code": 1, "unknown": unknown}
            (p / "shares.json").write_text(json.dumps({"rt2-park": {"rows": rows, "busy": 100, "idle": 50, "valid": valid}}))
    with open(d / "floor" / "counts.jsonl", "w") as f:
        for r in (1, 2):
            f.write(json.dumps({"part": 90, "rep": r, "run": {"trial": "rt2-park", "valid": r == 1, "calls": {"waiting": [30, 10, 5, 0, 5]}}}) + "\n")
    return d


def run(*a):
    return subprocess.run([sys.executable, str(ROOT / "scripts/floor_table.py"), *map(str, a)], capture_output=True, text=True)


def report(tmp_path, one=None, two=None):
    r = run("report", host(tmp_path / "a", **(one or {})), host(tmp_path / "b", **(two if two is not None else one or {})))
    assert r.returncode == 0, r.stderr
    return r.stdout


def rules(text):
    """The answers of the last four lines, in order."""
    return [l.rsplit(": ", 1)[1] for l in text.split("## The rules")[1].splitlines() if l.startswith("- ")]


def test_medians_are_what_the_host_script_reads(tmp_path):
    r = run("medians", host(tmp_path / "a") / "host-0.jsonl")
    assert r.stdout.splitlines() == [f"{t} {m}" for t, m in RATES.items()]


def test_the_tables(tmp_path):
    text = report(tmp_path)
    assert "| null-et | 330,000 | 20 | 1.10 | 330,000 | 20 | 1.10 |" in text
    assert "| 0 | 252,000 | rt2-park | 20.0 to 20.0 (22.0 to 22.0) | 3 |" in text
    # two repetitions of 50 reads: 60 found one, 20 two, 10 three, 10 five; (60 + 40 + 30 + 50) / 100 = 1.8
    assert "| 1 | rt2-park | 90% | 60.0 | 20.0 | 10.0 | 10.0 | 1.80 | 1 of 2 |" in text


def test_the_claim_stands_when_neither_rule_is_met(tmp_path):
    # 330 / 300 = 1.10, 22% with unknown, 480 / 330 = 1.45. The 90% at the lower rate decides nothing.
    assert rules(report(tmp_path)) == ["no", "no", "stands", "no"]


def test_a_faster_plain_server_refutes_the_claim(tmp_path):
    assert rules(report(tmp_path, {"rates": RATES | {"null-et": 360000}})) == ["yes", "no", "refuted", "no"]


def test_a_large_share_outside_the_kernel_refutes_the_claim(tmp_path):
    assert rules(report(tmp_path, {"outside": 26})) == ["no", "yes", "refuted", "no"]


def test_samples_without_a_name_leave_it_open(tmp_path):
    assert rules(report(tmp_path, {"outside": 20, "unknown": 6}))[1:3] == ["open", "open"]


def test_hosts_that_disagree_leave_it_open(tmp_path):
    assert rules(report(tmp_path, {}, {"rates": RATES | {"null-et": 400000, "null-batch": 700000}})) == ["open", "no", "open", "open"]


def test_joined_writes(tmp_path):
    assert rules(report(tmp_path, {"rates": RATES | {"null-batch": 495000}}))[3] == "yes"


@pytest.mark.parametrize("change", [{"runs": 19}, {"limited": ("rt2-base",)}])
def test_no_ratio_without_twenty_runs_and_a_real_base(tmp_path, change):
    assert rules(report(tmp_path, change))[0] == "NO RESULT"


def test_a_lower_bound_can_say_yes_and_never_no(tmp_path):
    assert rules(report(tmp_path, {"limited": ("null-et",)}))[0] == "open"


def test_a_lower_bound_over_the_limit_says_yes(tmp_path):
    assert rules(report(tmp_path, {"limited": ("null-et",), "rates": RATES | {"null-et": 360000}}))[0] == "yes"


@pytest.mark.parametrize("change", [{"valid": False}, {"reps": 2}])
def test_no_share_from_a_late_generator_or_too_few_repetitions(tmp_path, change):
    assert rules(report(tmp_path, change))[1:3] == ["NO RESULT", "NO RESULT"]


def test_a_missing_profile_folder_is_an_error(tmp_path):
    d = host(tmp_path / "a")
    (d / "floor" / "counts.jsonl").unlink()
    r = run("report", d, d)
    assert r.returncode != 0 and "counts.jsonl" in r.stderr

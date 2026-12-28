"""The table of scripts/burst_before_after.py on made-up runs of the group `basics`: three figures, two repetitions."""
import json, os, subprocess, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SETUPS = ("before", "again", "after")


def table(tmp_path, spawn_mean, without=()):
    """spawn_mean: {setup: one figure in ns for each repetition}. All other figures are 1,000 ns."""
    for workload in ("spawn", "wake", "timer1ms", "echo64"):
        for setup in SETUPS:
            for i in (0, 1):
                r = {"p50": 1000, "p99": 1000, "mean": spawn_mean[setup][i] if workload == "spawn" else 1000}
                if (workload, setup, i + 1) not in without:
                    (tmp_path / f"basics.{workload}.{setup}.{i + 1}.json").write_text(json.dumps(r))
    env = {**os.environ, "OUT": str(tmp_path), "MACHINE": "7", "REPS": "2"}
    p = subprocess.run([sys.executable, "scripts/burst_before_after.py", "table"], cwd=ROOT, env=env, capture_output=True, text=True)
    assert p.returncode == 0, p.stderr
    return p.stdout


def test_a_change_beyond_the_old_build_against_itself_is_worse_or_better(tmp_path):
    old = {"before": (1000, 2000), "again": (1010, 1980)}   # 1.01 and 0.99 of itself
    for after, word in (((1030, 2060), "WORSE"), ((1005, 2010), "within"), ((970, 1940), "BETTER")):
        out = table(tmp_path, {**old, "after": after})
        assert f"FIGURE m7 spawn mean: after/before {after[0] / 1000:.3f} " in out
        assert f"again/before 1.000 (0.990-1.010) {word}\n" in out


def test_runs_are_compared_within_a_repetition_and_missing_ones_are_counted(tmp_path):
    out = table(tmp_path, {"before": (1000, 2000), "again": (1000, 2000), "after": (1000, 4000)}, without={("spawn", "after", 1)})
    assert "FIGURE m7 spawn mean: after/before 2.000 (2.000-2.000)" in out
    assert "MISSING m7 1 runs" in out
    assert "NOT MEASURED m7 bursts" in out and "NOT MEASURED m7 tput" in out

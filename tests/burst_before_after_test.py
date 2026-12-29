"""scripts/burst_before_after.py on made-up runs: its table, which program each setup starts, and what becomes of a run that fails.
The programs here are shell scripts."""
import importlib.util, json, os, shutil, subprocess, sys
from pathlib import Path

import pytest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SETUPS = ("before", "again", "after")


def print_table(tmp_path, reps=2):
    env = {**os.environ, "OUT": str(tmp_path), "MACHINE": "7", "REPS": str(reps), "TPUT_REPS": str(reps)}
    p = subprocess.run([sys.executable, "scripts/burst_before_after.py", "table"], cwd=ROOT, env=env, capture_output=True, text=True)
    assert p.returncode == 0, p.stderr
    return p.stdout


def table(tmp_path, spawn_mean, without=(), reps=2):
    """spawn_mean: {setup: one figure in ns for each repetition}. All other figures are 1,000 ns."""
    for workload in ("spawn", "wake", "timer1ms", "echo64"):
        for setup in SETUPS:
            for i in range(reps):
                r = {"p50": 1000, "p99": 1000, "mean": spawn_mean[setup][i] if workload == "spawn" else 1000}
                if (workload, setup, i + 1) not in without:
                    (tmp_path / f"basics.{workload}.{setup}.{i + 1}.json").write_text(json.dumps(r))
    return print_table(tmp_path, reps)


def test_a_change_beyond_the_old_build_against_itself_is_worse_or_better(tmp_path):
    old = {"before": (1000, 2000), "again": (1010, 1980)}   # 1.01 and 0.99 of itself
    for after, word in (((1030, 2060), "WORSE"), ((1005, 2010), "within"), ((970, 1940), "BETTER")):
        out = table(tmp_path, {**old, "after": after})
        assert f"FIGURE m7 spawn mean: after/before {after[0] / 1000:.3f} " in out
        assert f"again/before 1.000 (0.990-1.010) {word}\n" in out


def test_more_messages_per_second_is_better_and_fewer_is_worse(tmp_path):
    for after, word in ((1.03, "BETTER"), (1.0, "within"), (0.97, "WORSE")):
        for setup, by in (("before", (1, 1)), ("again", (1.01, 0.99)), ("after", (after, after))):
            for i in (0, 1):
                r = {"mst1ms": 400_000 * by[i], "closed_ops_s": 500_000, "mst_capped": False, "gen_limited": False}
                (tmp_path / f"tput.echo64r.{setup}.{i + 1}.json").write_text(json.dumps(r))
        out = print_table(tmp_path)
        assert f"most at p99 1 ms: after/before {after:.3f} ({after:.3f}-{after:.3f}) again/before 1.000 (0.990-1.010) {word}\n" in out


def test_an_old_figure_of_0_gets_no_verdict_and_the_other_figures_do(tmp_path):
    # The search for the most messages starts at 0, and stays there when no rate passes.
    for setup in SETUPS:
        for i in (1, 2):
            r = {"mst1ms": 0 if (setup, i) == ("before", 2) else 400_000, "closed_ops_s": 500_000, "mst_capped": False, "gen_limited": False}
            (tmp_path / f"tput.echo64r.{setup}.{i}.json").write_text(json.dumps(r))
    out = print_table(tmp_path)
    assert "FIGURE m7 echo64r most at p99 1 ms: no verdict, before is 0 in repetition 2\n" in out
    assert "FIGURE m7 echo64r closed loop: after/before 1.000 " in out and "MISSING m7 0 runs" in out


@pytest.mark.parametrize("setup", SETUPS)
def test_a_time_of_0_gets_no_verdict_whichever_side_has_it(tmp_path, setup):
    out = table(tmp_path, {s: (1000, 0 if s == setup else 1000) for s in SETUPS})
    assert f"FIGURE m7 spawn mean: no verdict, {setup} is 0 in repetition 2\n" in out
    assert "FIGURE m7 spawn p50: after/before 1.000 " in out


def test_a_new_commit_that_reaches_no_rate_is_worse(tmp_path):
    # More is better here, and 0 is what the search says when no rate passes.
    for setup in SETUPS:
        for i in (1, 2):
            r = {"mst1ms": 0 if setup == "after" else 400_000, "closed_ops_s": 500_000, "mst_capped": False, "gen_limited": False}
            (tmp_path / f"tput.echo64r.{setup}.{i}.json").write_text(json.dumps(r))
    assert "FIGURE m7 echo64r most at p99 1 ms: after/before 0.000 (0.000-0.000) again/before 1.000 (1.000-1.000) WORSE\n" in print_table(tmp_path)


def test_results_beyond_the_repetitions_asked_for_are_said(tmp_path):
    flat = {s: (1000,) * 12 for s in SETUPS}
    assert "NOT READ" not in table(tmp_path, flat, reps=12)
    out = print_table(tmp_path, reps=8)
    assert [x for x in out.splitlines() if "NOT READ" in x] == [
        "NOT READ m7 basics: 48 results of repetitions above 8, the highest is 12. Set REPS to what was measured"]


def test_few_pairs_are_said_once_for_each_workload(tmp_path):
    flat = {s: (1000,) * 5 for s in SETUPS}
    assert "FEW PAIRS" not in table(tmp_path, flat, reps=5)
    (tmp_path / "basics.wake.after.4.json").unlink()
    out = print_table(tmp_path, reps=5)
    assert [x for x in out.splitlines() if "FEW PAIRS" in x] == [
        "FEW PAIRS m7 wake: after/before 4, again/before 5, planned 5. The range of again/before is narrower with few, so WORSE and BETTER come easier"]
    # As many as planned, and still few.
    assert "FEW PAIRS m7 spawn: after/before 4, again/before 4, planned 4." in print_table(tmp_path, reps=4)


def test_runs_are_compared_within_a_repetition_and_missing_ones_are_counted(tmp_path):
    out = table(tmp_path, {"before": (1000, 2000), "again": (1000, 2000), "after": (1000, 4000)}, without={("spawn", "after", 1)})
    assert "FIGURE m7 spawn mean: after/before 2.000 (2.000-2.000)" in out
    assert "MISSING m7 1 runs" in out
    assert "NOT MEASURED m7 bursts" in out and "NOT MEASURED m7 tput" in out


def test_spawn_is_printed_in_ns_and_the_others_in_us(tmp_path):
    out = table(tmp_path, {"before": (32.1, 32.1), "again": (32.1, 32.1), "after": (33.34, 33.34)})
    assert "TABLE m7 spawn in ns, " in out and "TABLE m7 wake in us, " in out
    assert "  mean: before 32.10 (32.10-32.10); again 32.10 (32.10-32.10); after 33.34 (33.34-33.34)\n" in out
    assert "  mean: before 1.00 (1.00-1.00); again" in out


@pytest.fixture
def script(tmp_path, monkeypatch):
    """The script as a module, in an empty folder, with one repetition and without a look at this machine's CPUs."""
    spec = importlib.util.spec_from_file_location("burst_before_after", os.path.join(ROOT, "scripts", "burst_before_after.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    monkeypatch.chdir(tmp_path)
    Path("out").mkdir()
    monkeypatch.setattr(module, "OUT", Path("out"))
    monkeypatch.setattr(module, "REPS", 1)
    monkeypatch.setattr(module, "TPUT_REPS", 1)
    monkeypatch.setattr(module, "cpus", lambda: (0, 1, 2))
    return module


def programs(**bodies):
    """target/burst-bin/async-runtime-latency.<side> as shell scripts. Those of the basics get the file for their result as $5."""
    Path("target/burst-bin").mkdir(parents=True, exist_ok=True)
    for side, body in bodies.items():
        f = Path(f"target/burst-bin/async-runtime-latency.{side}")
        f.write_text(f"#!/bin/sh\n{body}\n")
        f.chmod(0o755)


def basics(p50):
    return f"""echo '{{"p50": {p50}, "p99": 1, "mean": 1}}' > "$5" """


def test_again_is_the_old_program_and_after_the_new_one(script, capsys):
    programs(before=basics(1), after=basics(2))
    script.runs("basics")
    out = capsys.readouterr().out
    assert "RUN m0 after spawn 1 in ns: p50 2.00 " in out and "RUN m0 after wake 1 in us: p50 0.00 " in out
    ran = {s: json.loads(Path(f"out/basics.spawn.{s}.1.json").read_text())["p50"] for s in SETUPS}
    assert ran == {"before": 1, "again": 1, "after": 2}


def test_turns_are_in_ns_and_stand_beside_tokio(script, monkeypatch, capsys):
    monkeypatch.setattr(script, "TURN_REPS", 2)
    Path("target/burst-bin").mkdir(parents=True)
    for side, ns in (("before", 20), ("after", 30)):
        f = Path(f"target/burst-bin/task_turns.{side}")
        f.write_text(f"""#!/bin/sh\nns={ns}; [ "$1" = rt2 ] || ns=40\necho "{{\\"ns_per_turn\\": $ns, \\"args\\": \\"$1 $2 $3\\"}}" > "$4"\n""")
        f.chmod(0o755)
    assert script.main(["turns"]) == 0
    out = capsys.readouterr().out
    assert out.count("RUN m0 ") == 6 * 4 * 2
    assert "RUN m0 tokio ping-pong-beside 2 in ns: a turn 40.00 ok" in out
    assert [line.split(":")[0] for line in out.splitlines() if "rt2 handover" in line or "tokio handover" in line] == [
        "HANDOVER m0 before", "HANDOVER m0 after", "HANDOVER m0 tokio"]
    script.table()
    out = capsys.readouterr().out
    assert "FIGURE m0 yield-1 a turn: after/before 1.500 (1.500-1.500) again/before 1.000 (1.000-1.000) WORSE | " \
           "before/tokio 0.500 (0.500-0.500) after/tokio 0.750 (0.750-0.750)\n" in out


TPUT = """echo '{"mst1ms": 1, "closed_ops_s": 1, "mst_capped": false, "gen_limited": false}'"""


def results():
    return sorted(f.name for f in Path("out").iterdir())


def test_a_run_stopped_at_the_time_limit_leaves_no_result(script, monkeypatch, capsys):
    run = subprocess.run
    monkeypatch.setattr(subprocess, "run", lambda *a, **k: run(*a, **{**k, "timeout": 2}))
    monkeypatch.setitem(script.PLAN, "basics", [("spawn", "before", "rt2", {}), ("spawn", "after", "rt2", {})])
    programs(before=basics(1), after=basics(2) + "\nexec sleep 30")
    script.runs("basics")
    assert results() == ["basics.spawn.before.1.json"]
    assert "after spawn 1: over " in capsys.readouterr().out


def test_every_run_is_started_with_a_limit_of_90_s(script, monkeypatch):
    limits, run = [], subprocess.run
    monkeypatch.setattr(subprocess, "run", lambda *a, **k: limits.append(k.get("timeout")) or run(*a, **k))
    programs(before=TPUT, after=TPUT)
    script.runs("tput")
    assert limits == [90] * 3


def test_a_program_that_writes_its_file_and_then_fails_leaves_no_result(script, capsys):
    programs(before=basics(1), after=basics(2) + "\nexit 3")
    script.runs("basics")
    assert len(results()) == 8 and not any(".after." in name for name in results())
    assert capsys.readouterr().out.count("exit 3") == 4


def test_the_result_of_an_older_run_does_not_stand_in_for_one_that_wrote_nothing(script, capsys):
    programs(before=basics(1), after=basics(2))
    assert script.runs("basics") == 0
    programs(after="exit 0")
    assert script.runs("basics") == 4
    assert len(results()) == 8 and not any(".after." in name for name in results())


@pytest.mark.parametrize("bad", ["", "echo", "echo not json", "echo '{}'", "echo '[]'", "exit 3"])
def test_a_throughput_run_without_figures_fails_and_the_others_still_run(script, capsys, bad):
    programs(before=TPUT, after=bad)
    script.runs("tput")
    assert results() == ["tput.echo64r.again.1.json", "tput.echo64r.before.1.json"]
    assert capsys.readouterr().out.count("FAILED") == 1


def test_a_run_that_ends_well_but_writes_no_file_fails(script, capsys):
    programs(before=basics(1), after="exit 0")
    script.runs("basics")
    assert len(results()) == 8
    assert capsys.readouterr().out.count("FAILED") == 4


def test_a_failed_run_makes_the_exit_code_1(script):
    programs(before=TPUT, after="exit 3")
    assert script.main(["tput"]) == 1
    Path("target/burst-bin/async-runtime-latency.after").write_text(f"#!/bin/sh\n{TPUT}\n")
    assert script.main(["tput"]) == 0


@pytest.fixture
def build(tmp_path):
    """`build` in a repo of one commit, with the results and a program of an earlier comparison. -> its output, the results left, the programs left"""
    repo, out, stubs = tmp_path / "repo", tmp_path / "out", tmp_path / "stubs"
    for folder in (repo / "scripts", repo / "src" / "bin", out, stubs):
        folder.mkdir(parents=True)
    for name in ("burst_before_after.sh", "burst_before_after.py"):
        shutil.copy(os.path.join(ROOT, "scripts", name), repo / "scripts")
    (repo / "src" / "bin" / "task_turns.rs").write_text("")
    git = ["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
    for args in (["init", "-q"], ["add", "."], ["commit", "-q", "-m", "one"]):
        subprocess.run([*git, *args], check=True)
    # The two builds have to differ. Without lscpu's lines `build` ends in an error after it has built, on every machine alike.
    write = 'mkdir -p "$CARGO_TARGET_DIR/release"; for p in order_burst async-runtime-latency task_turns; do echo $$ > "$CARGO_TARGET_DIR/release/$p"; done'
    for name, body in (("cargo", write), ("sha256sum", "exit 0"), ("lscpu", "exit 0")):
        (stubs / name).write_text(f"#!/bin/sh\n{body}\n")
        (stubs / name).chmod(0o755)
    for name in ("basics.spawn.before.1.json", "bursts.order-calm.after.3.json", "tput.echo64r.again.2.json", "notes.txt"):
        (out / name).write_text("{}")
    old = repo / "target/burst-bin/from-an-earlier-build"
    old.parent.mkdir(parents=True)
    old.write_text("")
    env = {**os.environ, "OUT": str(out), "PATH": f"{stubs}:{os.environ['PATH']}"}

    def run(before, after):
        p = subprocess.run(["bash", "scripts/burst_before_after.sh", "build", before, after], cwd=repo, env=env, capture_output=True, text=True)
        return p, sorted(f.name for f in out.iterdir()), old.exists()

    return run


def test_build_removes_the_results_and_the_programs_of_an_earlier_comparison(build):
    p, left, old_program = build("HEAD", "HEAD")
    assert "BUILT after HEAD" in p.stdout, p.stderr
    assert left == ["notes.txt"] and not old_program


@pytest.mark.parametrize("commits", [("no-such-commit", "HEAD"), ("HEAD", "no-such-commit")])
def test_build_with_a_commit_that_is_not_there_removes_nothing(build, commits):
    p, left, old_program = build(*commits)
    assert p.returncode == 64 and "no such commit: no-such-commit" in p.stderr
    assert len(left) == 4 and old_program and "BUILT" not in p.stdout

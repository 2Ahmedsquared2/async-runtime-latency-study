"""configs/rt2/p1.trials (scripts/rt2_trials.py, stage p1) and the scorer of P1 (scripts/p1_verdict.py) name the same run.

Wanted. The 45 lines of docs/p1-registration.md in its order: 27 in all four tests, 15 with an "# only:" line for one or two of them, 3 for the order cell.
The generator and the scorer each hold the lines themselves, so a change of one alone fails here."""
import os, subprocess, sys
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "rt2_trials.py")
FILE = os.path.join(ROOT, "configs", "rt2", "p1.trials")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import p1_verdict, rt2_trials

FOUR = ("spawn", "wake", "timer1ms", "echo64")


def lines(path=FILE):
    with open(path) as f:
        return f.read().splitlines()


def marked(kind, path=FILE):
    """[(name, rest)] of the lines "# <kind>: name|rest"."""
    return [tuple(ln.removeprefix(f"# {kind}: ").split("|")) for ln in lines(path) if ln.startswith(f"# {kind}: ")]


def trials(path=FILE):
    """[(name, (binary, runtime, settings, tests))] in the order of the file."""
    only = {name: tuple(tests.split(",")) for name, tests in marked("only", path)}
    rows = [ln.split("|") for ln in lines(path) if ln and ln[0] != "#"]
    assert all(len(r) == 4 for r in rows)
    return [(name, (binary, runtime, settings, only.get(name, FOUR))) for name, binary, runtime, settings in rows]


def test_the_file_and_the_scorer_have_the_same_trials():
    """Names, commands, settings and tests, in one order."""
    got = trials()
    assert len(got) == len(dict(got)) == 45
    assert got == [(name, tuple(t)) for name, t in p1_verdict.TRIALS.items()]


def test_the_only_lines():
    only = marked("only")
    assert len(only) == len(dict(only)) and set(dict(only)) <= set(dict(trials()))      # one line a trial, and only trials of the file
    for name, tests in only:
        tests = tests.split(",")
        assert tests == ["order-burst-32x200"] or tests == [t for t in FOUR if t in tests] != list(FOUR), name
    assert dict(only)["rt2-noahead"] == "wake,echo64" and dict(only)["monoio-spin-op"] == "wake,timer1ms" and dict(only)["monoio-spin-null-defer"] == "wake"


def test_the_pairs_are_those_that_the_scorer_reads():
    v = p1_verdict
    want = {(c.row, c.other) for c in v.f_cells() + v.pooled_cells() + v.c_cells() + v.control_cells()} | set(v.COPIES)
    want |= {("rt2-planted", "rt2-base"), ("rt2-at229", "rt2-base"), ("biased-at229", "biased-pre229"), ("biased-at229-aa", "biased-at229")}
    got = marked("contrast")
    assert len(got) == len(set(got)) and set(got) == want
    on = {name: set(t[3]) for name, t in trials()}
    assert all(on[a] & on[b] for a, b in got)


def test_the_awake_lines_agree_with_the_sleep_bounds():
    v, said = p1_verdict, marked("awake")
    assert [name for name, _ in said] == [name for name, _ in trials()]
    for name, text in said:
        if name in v.AT_TIMES or name == "rt2-prewake":
            assert text.startswith("at times: "), name
        else:
            assert text.startswith("never: " if name in v.SLEEPERS else "always: "), name
    assert "not in timer1ms" in dict(said)["compio-spin"] and sum("not in timer1ms" in text for _, text in said) == 1


def test_a_line_that_was_measured_before_is_that_line():
    now = dict(trials())
    for name, t in trials(os.path.join(ROOT, "configs", "rt2", "rivals.trials")):
        assert now[name][:3] == t[:3], name
    assert now["tokio-final"][:3] == dict(trials(os.path.join(ROOT, "configs", "rt2", "latency.trials")))["tokio-final"][:3]


def cli(*args):
    return subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True)


def test_the_check():
    assert "p1" in rt2_trials.STAGES
    for args in (("check", "p1"), ("check",)):
        out = cli(*args)
        assert out.returncode == 0, out.stderr
    assert cli("check", "p2").returncode == 1


@pytest.mark.parametrize("old, new", [('"defer_taskrun":true}', '"coop_taskrun":true}'), ("target/release-rt2-at223/", "target/release-rt2-pre223/"), ("# only: monoio-spin-null-defer|wake", "# only: monoio-spin-null-defer|timer1ms"),
                                      ("# contrast: rt2-park|monoio-final-defer\n", ""), ("rt2-planted|", "rt2-planted-small|")])
def test_a_changed_file_is_refused(tmp_path, old, new):
    with open(FILE) as f:
        text = f.read()
    assert old in text
    (tmp_path / "p1.trials").write_text(text.replace(old, new))
    out = cli("check", "p1", str(tmp_path / "p1.trials"))
    assert out.returncode == 1 and "not what rt2_trials.py make writes" in out.stderr

"""configs/rt2/helpers.trials and its -aa file: smol as shipped, and its tuned setup with smol's own threads on the pinned core or off it
(scripts/rt2_trials.py, stage helpers).

Wanted. The five trials of TRIALS below, in that order, in every test of the stage, and three pairs. The -aa file: the two setups, each with its twin.
The lines are written out here, because the generator's own check cannot see a mistake in the generator."""
import os, re, subprocess, sys
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "rt2_trials.py")
BIN = "target/release/async-runtime-latency"
OLD = "ARL_SMOL_PIN_CORE=3;ARL_SMOL_NODELAY=0;ARL_SMOL_HELPERS=same"
NEW = "ARL_SMOL_PIN_CORE=3;ARL_SMOL_NODELAY=0;ARL_SMOL_HELPERS=away"
TRIALS = {"smol-base": "", "smol-old": OLD, "smol-old-aa": OLD, "smol-new": NEW, "smol-new-aa": NEW}
FILES = ("helpers.trials", "helpers-aa.trials")


def read(name):
    with open(os.path.join(ROOT, "configs", "rt2", name)) as f:
        return f.read()


def rows(text): return [l for l in text.splitlines() if l and not l.startswith("#")]
def pairs(text): return [tuple(m) for m in re.findall(r"^# contrast: ([^|\s]+)\|([^|\s]+)$", text, re.M)]
def line(t): return f"{t}|{BIN}|smol|{TRIALS[t]}"


def test_the_trials_are_these_five_lines_in_this_order():
    assert rows(read("helpers.trials")) == [line(t) for t in TRIALS]


def test_the_pairs_are_these_three():
    assert pairs(read("helpers.trials")) == [("smol-new", "smol-old"), ("smol-new", "smol-base"), ("smol-old", "smol-base")]


def test_the_aa_file_has_the_two_setups_with_their_twins():
    s = read("helpers-aa.trials")
    assert rows(s) == [line(t) for t in TRIALS if t != "smol-base"]
    assert pairs(s) == [("smol-old-aa", "smol-old"), ("smol-new-aa", "smol-new")]


def test_the_two_setups_differ_in_one_word_of_the_same_length():
    """The length of the environment alone can move a result (A27)."""
    env = {l.split("|")[0]: l.split("|")[3] for l in rows(read("helpers.trials"))}
    assert env["smol-old"].replace("HELPERS=same", "HELPERS=away") == env["smol-new"] != env["smol-old"]
    assert len(env["smol-old"]) == len(env["smol-new"])


@pytest.mark.parametrize("name", FILES)
def test_the_head_names_the_amendment_and_says_what_is_true_here(name):
    s = read(name)
    assert s.startswith("# Amendment A29, stage helpers: ")
    assert "TCP_NODELAY is on" not in s and "only:" not in s


def test_the_head_says_what_the_switch_does_and_that_nodelay_is_off():
    head = "\n".join(l for l in read("helpers.trials").splitlines() if l.startswith("# ") and "contrast:" not in l)
    assert "ARL_SMOL_HELPERS" in head and "core 3" in head and "TCP_NODELAY is off" in head


def check(*a): return subprocess.run([sys.executable, SCRIPT, "check", "helpers", *map(str, a)], capture_output=True, text=True)


def test_the_committed_files_are_what_make_writes():
    p = check(); assert p.returncode == 0, p.stderr


@pytest.mark.parametrize("changed", FILES)
@pytest.mark.parametrize("old, new", [("HELPERS=same", "HELPERS=away"), (";ARL_SMOL_NODELAY=0", ""), ("# contrast: ", "# contrasts: ")])
def test_check_refuses_a_changed_file(tmp_path, changed, old, new):
    for name in FILES: (tmp_path / name).write_text(read(name))
    first = tmp_path / FILES[0]
    assert check(first).returncode == 0
    s = read(changed); assert old in s
    (tmp_path / changed).write_text(s.replace(old, new, 1))
    p = check(first); assert p.returncode == 1 and f"{changed} is not what" in p.stderr

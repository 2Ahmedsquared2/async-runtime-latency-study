"""configs/rt2/rivals.trials and its -aa file: rt2 beside every rival at its best known setting (scripts/rt2_trials.py, stage rivals).

Wanted. 27 trials in the order of TRIALS below, 22 of them in all four tests and five in timer1ms alone, each of those with its "# only:" line. 59 pairs.
The lines are written out here, because the generator's own check cannot see a mistake in the generator. A line that was measured before is that line."""
import json, os, re, subprocess, sys
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "rt2_trials.py")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import rt2_trials

BIN = "target/release/async-runtime-latency"
WORKER = '"flavor":"multi_thread","worker_threads":1,"driven":true'
CT = '"flavor":"current_thread","pin_core":3'
SPIN = ',"spinner_us":"forever"'
TFD = ',"timer":"timerfd"'
COMPIO = '"event_interval":256,"pin_core":3'
MONOIO = '"timer":"timerfd","pin_core":3,"coop_taskrun":true'
TRIALS = {
    "tokio-base": ("tokio-knob", 'ARL_KNOBS={"flavor":"multi_thread"}'),
    "tokio-aa": ("tokio-knob", 'ARL_KNOBS={"flavor":"multi_thread"}'),
    "tokio-worker": ("tokio-knob", "ARL_KNOBS={" + WORKER + "}"),
    "tokio-awake": ("tokio-knob", "ARL_KNOBS={" + WORKER + SPIN + "}"),
    "tokio-awake-pin": ("tokio-knob", "ARL_KNOBS={" + WORKER + SPIN + ',"pin_core":3}'),
    "tokio-ct": ("tokio-knob", "ARL_KNOBS={" + CT + "}"),
    "tokio-ct-awake": ("tokio-knob", "ARL_KNOBS={" + CT + SPIN + "}"),
    "smol-pin": ("smol", "ARL_SMOL_PIN_CORE=3"),
    "smol-local": ("smol", 'ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true}'),
    "smol-spin": ("smol", 'ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true,"awake":"turn"}'),
    "smol-spin-helper": ("smol", 'ARL_SMOL_PIN_CORE=3;ARL_KNOBS={"local_executor":true,"awake":"helper"}'),
    "glommio-final": ("glommio-knob", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":7}'),
    "glommio-awake": ("glommio-knob", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}'),
    "monoio-final": ("monoio-knob", "ARL_KNOBS={" + MONOIO + "}"),
    "compio-final": ("compio-knob", "ARL_KNOBS={" + COMPIO + "}"),
    "compio-spin": ("compio-knob", "ARL_KNOBS={" + COMPIO + ',"awake":"turn"}'),
    "compio-spin-op": ("compio-knob", "ARL_KNOBS={" + COMPIO + ',"awake":"op"}'),
    "rt2-base": ("rt2", 'ARL_KNOBS={"pin_core":3}'),
    "rt2-aa": ("rt2", 'ARL_KNOBS={"pin_core":3}'),
    "rt2-noahead": ("rt2", 'ARL_KNOBS={"pin_core":3,"read_ahead":false}'),
    "rt2-park": ("rt2", 'ARL_KNOBS={"idle":"park","pin_core":3}'),
    "rt2-park-noahead": ("rt2", 'ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}'),
    "tokio-worker-tfd": ("tokio-knob", "ARL_KNOBS={" + WORKER + TFD + "}"),
    "tokio-awake-tfd": ("tokio-knob", "ARL_KNOBS={" + WORKER + SPIN + TFD + "}"),
    "tokio-awake-pin-tfd": ("tokio-knob", "ARL_KNOBS={" + WORKER + SPIN + ',"pin_core":3' + TFD + "}"),
    "tokio-ct-awake-tfd": ("tokio-knob", "ARL_KNOBS={" + CT + SPIN + TFD + "}"),
    "monoio-awake": ("monoio-knob", "ARL_KNOBS={" + MONOIO + ',"spinner_us":1000}'),
}
TIMER = ["tokio-worker-tfd", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "monoio-awake"]
AWAKE = {"tokio-awake", "tokio-awake-pin", "tokio-ct-awake", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "smol-spin", "smol-spin-helper", "glommio-awake", "compio-spin", "compio-spin-op",
         "monoio-awake", "rt2-base", "rt2-aa", "rt2-noahead"}
SLEEPING = {"tokio-worker", "tokio-ct", "tokio-worker-tfd", "smol-pin", "smol-local", "glommio-final", "monoio-final", "compio-final"}   # the tuned ones that may sleep
OTHERS = {t for t in TRIALS if not t.startswith("rt2-")} - {"tokio-aa"}
PAIRS = {("rt2-base", x) for x in OTHERS} | {("rt2-park", x) for x in SLEEPING | {"rt2-base"}} | {("rt2-noahead", x) for x in OTHERS} | {("rt2-park-noahead", x) for x in SLEEPING}


def read(path):
    with open(os.path.join(ROOT, path)) as f:
        return f.read()


def rows(text): return [l for l in text.splitlines() if l and not l.startswith("#")]
def pairs(text): return [tuple(m) for m in re.findall(r"^# contrast: ([^|\s]+)\|([^|\s]+)$", text, re.M)]


@pytest.fixture(scope="module")
def text(): return read("configs/rt2/rivals.trials")


def test_the_trials_are_these_27_lines_in_this_order(text):
    assert len(TRIALS) == 27 and rows(text) == [f"{t}|{BIN}|{rt}|{env}" for t, (rt, env) in TRIALS.items()]


def test_a_line_that_was_measured_before_is_the_same_line(text):
    here = set(rows(text)); before = rows(read("configs/rt2/latency.trials")); names = {l.split("|")[0] for l in before}
    shared = {l for l in here if l.split("|")[0] in names}
    assert shared <= set(before) and len(shared) == 14
    spin = next(l for l in rows(read("configs/screening-next/monoio-a10a-spin.trials")) if l.startswith("monoio-final-spin1000|"))
    assert next(l for l in here if l.startswith("monoio-awake|")) == "monoio-awake|" + spin.split("|", 1)[1]


def test_a_tfd_trial_is_its_base_with_the_timerfd_and_nothing_else():
    knobs = lambda t: json.loads(TRIALS[t][1].removeprefix("ARL_KNOBS="))
    for t in TIMER[:4]:
        assert knobs(t) == knobs(t.removesuffix("-tfd")) | {"timer": "timerfd"}, t


def test_five_trials_have_a_scope_and_it_is_timer1ms(text):
    assert [l for l in text.splitlines() if "only:" in l] == [f"# only: {t}|timer1ms" for t in TIMER]


def test_every_trial_says_whether_it_stays_awake(text):
    said = dict(re.findall(r"^# awake: ([^|]+)\|(.*)$", text, re.M))
    assert list(said) == list(TRIALS)
    # the scorer reads the first word
    assert {t for t, s in said.items() if s.startswith("always")} == AWAKE
    assert [t for t, s in said.items() if s.startswith("at times")] == ["glommio-final"]
    assert all(s.startswith("never") for t, s in said.items() if t not in AWAKE | {"glommio-final"})
    assert "1 ms" in said["monoio-awake"] and "every turn" in said["smol-spin"] and said["smol-spin"] == said["compio-spin"]
    assert "helper thread" in said["smol-spin-helper"] and "every turn" not in said["smol-spin-helper"] and "operation" in said["compio-spin-op"]


def test_two_ways_to_stay_awake_differ_in_that_setting_alone():
    for one, other, way in (("smol-spin", "smol-spin-helper", "helper"), ("compio-spin", "compio-spin-op", "op")):
        assert TRIALS[one][0] == TRIALS[other][0] and TRIALS[one][1].replace('"awake":"turn"', f'"awake":"{way}"') == TRIALS[other][1] != TRIALS[one][1]


def test_the_pairs_are_these_59(text):
    got = pairs(text)
    assert len(got) == len(set(got)) == 59 and set(got) == PAIRS
    assert [sum(a == t for a, _ in got) for t in ("rt2-base", "rt2-park", "rt2-noahead", "rt2-park-noahead")] == [21, 9, 21, 8]


def test_no_trial_of_another_runtime_is_without_its_pairs(text):
    """From the file alone, so that a trial which is added later without a pair is seen too."""
    said = dict(re.findall(r"^# awake: ([^|]+)\|(.*)$", text, re.M)); got = set(pairs(text))
    for t in (l.split("|")[0] for l in rows(text)):
        if t.startswith("rt2-") or t == "tokio-aa": continue
        assert ("rt2-base", t) in got and ("rt2-noahead", t) in got, t
        parked = not said[t].startswith("always") and t != "tokio-base"
        assert (("rt2-park", t) in got, ("rt2-park-noahead", t) in got) == (parked, parked), t


def test_the_head_names_the_amendment_and_the_pinned_trials(text):
    head = [l for l in text.splitlines() if l.startswith("# ") and not re.match(r"# (awake|only|contrast):", l)]
    assert head[0].startswith("# Amendment A25, stage rivals: ") and "A22" not in "".join(head)
    assert any("current_thread" in l and "core 3" in l for l in head)
    assert not any("no always-awake trial" in l for l in head)   # monoio has one here


def test_the_aa_file_has_the_two_twins_and_no_scope():
    s = read("configs/rt2/rivals-aa.trials"); twins = ("tokio-base", "tokio-aa", "rt2-base", "rt2-aa")
    assert s.startswith("# Amendment A25, stage rivals: ") and "only:" not in s and "awake:" not in s
    assert rows(s) == [f"{t}|{BIN}|{TRIALS[t][0]}|{TRIALS[t][1]}" for t in twins]
    assert pairs(s) == [("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base")]


def test_the_committed_files_are_what_make_writes(tmp_path):
    check = lambda *a: subprocess.run([sys.executable, SCRIPT, "check", "rivals", *map(str, a)], capture_output=True, text=True)
    p = check(); assert p.returncode == 0, p.stderr
    (tmp_path / "rivals-aa.trials").write_text(read("configs/rt2/rivals-aa.trials"))
    for old, new in (("# only: monoio-awake|timer1ms\n", ""), ('"awake":"turn"', '"spinner_us":"forever"')):
        s = read("configs/rt2/rivals.trials"); assert old in s
        (tmp_path / "rivals.trials").write_text(s.replace(old, new, 1))
        p = check(tmp_path / "rivals.trials"); assert p.returncode == 1 and "is not what" in p.stderr


def test_make_writes_every_file_that_is_committed():
    """The other stages too, byte for byte: all but p1 have been measured."""
    assert set(rt2_trials.STAGES) == {"latency", "t2o", "tput", "main", "tput-main", "rivals", "helpers", "p1"}
    for stage in rt2_trials.STAGES:
        for path, s in rt2_trials.files(stage).items(): assert read(path) == s, path


def test_a_scope_of_a_trial_that_is_not_there_is_not_written():
    with pytest.raises(SystemExit, match="gone"):
        rt2_trials.text(["x"], [("a", "smol", "")], (), only=("gone",))

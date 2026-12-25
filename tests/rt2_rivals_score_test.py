"""A25: rt2 beside every rival at its best known setting, read over both passes.

Wanted. A trial of rt2 is AHEAD of a runtime in a test only when it is ranked BETTER on all three hosts in both passes over every trial of that runtime there.
Ranked WORSE in one pass is BEHIND, with the pass named. A missing host, pass, cell, pair or floor, and a lead that cannot be claimed, is NO RESULT and never LEVEL.
All the rest is LEVEL. A trial with a line "# only: <trial>|<workload>" is in no pair elsewhere: no row, and nothing added to the Holm family."""
import json, os, re, subprocess, sys
import pytest
sys.path.insert(0, os.path.dirname(__file__))
import a7_columns_test as a7
from round2_verdict_test import H, SCRIPT, runs, write
import round2_verdict as v

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ANALYSIS = os.path.join(ROOT, "scripts", "round2_analysis.py")
TABLE = os.path.join(ROOT, "scripts", "rt2_table.py")
WLS = ("spawn", "wake", "timer1ms", "echo64")
ORD, QUIET = "aws-unpinned", "aws-pinned"
FIVE = ("tokio", "smol", "glommio", "monoio", "compio")
# the 24 trials of the stage: who is pinned to core 3, who stays awake, and who runs timer1ms only
AWAKE = ("tokio-awake", "tokio-awake-pin", "tokio-ct-awake", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "smol-awake", "glommio-awake", "monoio-awake", "rt2-base", "rt2-aa", "rt2-noahead")
LOOSE = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-worker-tfd", "tokio-awake-tfd")
TIMER = ("tokio-worker-tfd", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "monoio-awake", "smol-awake")
ALL = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct", "tokio-ct-awake", "smol-pin", "smol-local", "glommio-final", "glommio-awake",
       "monoio-final", "compio-final", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead", *TIMER)
OTHERS = [t for t in ALL if not t.startswith("rt2-") and t != "tokio-aa"]
SLEEPING = [t for t in OTHERS if t not in AWAKE and t != "tokio-base"]
PAIRS = ([("rt2-base", b) for b in OTHERS] + [("rt2-park", b) for b in (*SLEEPING, "rt2-base")] + [("rt2-noahead", b) for b in OTHERS] + [("rt2-park-noahead", b) for b in SLEEPING])


def lines(trials=ALL, pairs=PAIRS, only=TIMER):
    out = [f"# awake: {t}|{'always: x' if t in AWAKE else 'at times: x' if t == 'glommio-final' else 'never: x'}" for t in trials]
    out += [f"# only: {t}|timer1ms" for t in only if t in trials]
    out += [f"{t}|b|{t.split('-')[0]}|" + ("" if t in LOOSE else 'ARL_KNOBS={"pin_core":3}') for t in trials]
    return out + [f"# contrast: {a}|{b}" for a, b in pairs if a in trials and b in trials]


@pytest.fixture
def a25(monkeypatch):
    """The module as --a25 sets it, and as it was afterwards."""
    monkeypatch.setattr(v, "RULES", dict(v.RULES)); monkeypatch.setattr(v, "A7_TWIN", dict(v.A7_TWIN)); monkeypatch.setattr(v, "A22_READING", dict(v.A22_READING))
    v.use_a25()
    return v


# ---- the summary over both passes, from readings made by hand ----
def scored(change=(), hosts=3):
    """{host: part of a7_prepare}: every pair BETTER in both passes. change: {(pass, A, B, workload): reading, or (reading, verdict of host-1 without a figure)}."""
    out = {f"host-{h}": {"res": [], "cells": {}, "hosts": {}} for h in range(hosts)}
    for lb in (ORD, QUIET):
        for a, b in PAIRS:
            for w in WLS:
                if w != "timer1ms" and b in TIMER: continue
                k = (lb, a, b, w); says = dict(change).get(k, "ranked BETTER"); gone = None
                if says is None: continue
                if isinstance(says, tuple): says, gone = says
                for h, e in out.items():
                    r = {"key": k, "ratio": 0.5, "p_holm": 0.001, "verdict": "BETTER"}
                    if gone and h == "host-1": r.update(ratio=None, p_holm=None, verdict=gone)
                    e["res"].append(r); e["cells"][k] = ("1.05", "yes", "no rank" if says == "no rank" and h == "host-1" else "-"); e["hosts"][k] = says
    return out


def cells(text, who, wl, rt):
    """[outcome, why] of one runtime in one test."""
    part = text.split(f"### {who}\n")[1].split("\n### ")[0]
    hit = [l for l in part.splitlines() if l.startswith(f"| {wl} | {rt} |")]
    assert len(hit) == 1, (who, wl, rt, part)
    return [c.strip() for c in hit[0].strip("|").split("|")][2:]


def summary(change=(), hosts=3, n=3, ls=None): return "\n".join(v.a25_summary(scored(change, hosts), ls or lines(), WLS, n))


def test_ahead_needs_every_trial_in_both_passes(a25):
    bar = {(p, a, "smol-awake", "timer1ms"): v.not_given(a, "smol-awake", "timer1ms") for p in (ORD, QUIET) for a in ("rt2-base", "rt2-noahead")}
    s = summary(bar)
    for wl in WLS:
        for rt in FIVE:
            want = "NO RESULT" if (wl, rt) == ("timer1ms", "smol") else "AHEAD"
            assert cells(s, "rt2-base", wl, rt)[0] == want, (wl, rt)
            assert cells(s, "rt2-park", wl, rt)[0] == "AHEAD", (wl, rt)
        assert cells(s, "rt2-base", wl, "all five")[0] == ("NO RESULT" if wl == "timer1ms" else "AHEAD") and cells(s, "rt2-park", wl, "all five")[0] == "AHEAD"
    assert "smol-awake" in cells(s, "rt2-base", "timer1ms", "smol")[1] and "200 turns" in cells(s, "rt2-base", "timer1ms", "smol")[1]


@pytest.mark.parametrize("says,want", [("not separated", "LEVEL"), ("tie", "LEVEL"), ("hosts disagree", "LEVEL"), ("ranked WORSE", "BEHIND"), ("no rank", "NO RESULT"),
                                       ("incomplete run", "NO RESULT"), ("fewer than 3 hosts", "NO RESULT"), (None, "NO RESULT"),
                                       (("not separated", "INSUFFICIENT DATA"), "NO RESULT"), (("not separated", "NOT RUN"), "NO RESULT"), (("not separated", "INSUFFICIENT POWER"), "NO RESULT")])
@pytest.mark.parametrize("lb,name", [(ORD, "ordinary"), (QUIET, "quiet")])
def test_one_reading_in_one_pass_over_one_trial_decides(a25, says, want, lb, name):
    s = summary({(lb, "rt2-base", "tokio-ct", "wake"): says})
    got, why = cells(s, "rt2-base", "wake", "tokio")
    assert got == want and re.search(rf"tokio-ct: [^;]*{name} pass {want}", why), why
    assert cells(s, "rt2-base", "wake", "all five")[0] == want and "tokio" in cells(s, "rt2-base", "wake", "all five")[1]
    for wl, rt in (("wake", "smol"), ("spawn", "tokio")): assert cells(s, "rt2-base", wl, rt)[0] == "AHEAD"
    assert cells(s, "rt2-park", "wake", "tokio")[0] == "AHEAD"   # a trial of rt2 speaks for itself alone


def test_a_loss_comes_before_a_missing_result_and_that_before_level(a25):
    key = lambda lb, b: (lb, "rt2-base", b, "echo64")
    assert cells(summary({key(ORD, "tokio-ct"): "ranked WORSE", key(QUIET, "tokio-ct"): "no rank"}), "rt2-base", "echo64", "tokio")[0] == "BEHIND"
    assert cells(summary({key(ORD, "tokio-ct"): "tie", key(QUIET, "tokio-worker"): "no rank"}), "rt2-base", "echo64", "tokio")[0] == "NO RESULT"
    s = summary({key(ORD, "tokio-ct"): "tie", key(ORD, "smol-pin"): "ranked WORSE"})
    assert cells(s, "rt2-base", "echo64", "tokio")[0] == "LEVEL" and cells(s, "rt2-base", "echo64", "all five")[0] == "BEHIND"


def test_a_lead_that_the_read_buffer_can_explain_is_never_ahead(a25):
    held = "not ahead: the lead cannot be told from the read buffer, because rt2-noahead is not ranked over tokio-ct"
    k = lambda a: (ORD, a, "tokio-ct", "echo64")
    assert cells(summary({k("rt2-base"): held, k("rt2-noahead"): "tie"}), "rt2-base", "echo64", "tokio")[0] == "LEVEL"
    assert cells(summary({k("rt2-base"): held, k("rt2-noahead"): ("not separated", "INSUFFICIENT DATA")}), "rt2-base", "echo64", "tokio")[0] == "NO RESULT"
    assert cells(summary({k("rt2-base"): held, k("rt2-noahead"): None}), "rt2-base", "echo64", "tokio")[0] == "NO RESULT"


def test_the_trials_asked_for_are_those_of_the_file_and_not_those_of_the_pairs(a25):
    """A pair that nobody wrote down, a runtime without a trial and a run without its three hosts are no result."""
    s = summary({(lb, "rt2-park", "tokio-ct", w): None for lb in (ORD, QUIET) for w in WLS})
    assert cells(s, "rt2-park", "spawn", "tokio")[0] == "NO RESULT" and "tokio-ct" in cells(s, "rt2-park", "spawn", "tokio")[1]
    s = summary(ls=lines([t for t in ALL if not t.startswith("compio")]))
    assert cells(s, "rt2-base", "wake", "compio")[0] == cells(s, "rt2-base", "wake", "all five")[0] == "NO RESULT"
    assert cells(summary({(ORD, "rt2-base", "tokio-ct", "wake"): "tie"}, hosts=2, n=2), "rt2-base", "wake", "tokio")[0] == "NO RESULT"
    with pytest.raises(SystemExit): summary(ls=[l for l in lines() if not l.startswith("# awake: tokio-ct|")])


def test_a_lead_over_sleeping_trials_only_says_so(a25):
    s = summary(); note = "no trial of it stays awake"
    for wl in WLS:
        for rt in FIVE:
            awake = rt in ("tokio", "glommio") or (wl == "timer1ms" and rt in ("smol", "monoio"))
            assert (note in cells(s, "rt2-base", wl, rt)[1]) is not awake, (wl, rt)
            assert note not in cells(s, "rt2-park", wl, rt)[1]


# ---- the whole script ----
SMALL = ("tokio-base", "tokio-aa", "tokio-ct", "tokio-worker-tfd", "smol-pin", "smol-awake", "glommio-awake", "monoio-final", "compio-final", "rt2-base", "rt2-aa", "rt2-noahead")
FAST = {"rt2-base": 0.5, "rt2-aa": 0.5, "rt2-noahead": 0.5}


def host_run(tmp, wls=("wake",), p99=None, gone=(), commit=lambda lb: "c", extra=("--a25",), script=SCRIPT, trials=SMALL, only=TIMER, more=(), aa=False):
    """p99: {trial or (trial, pass): factor}. gone: {(host, pass, trial)} without a run. more: (trial, workload) that ran outside its scope."""
    fs, p99 = [], FAST | (p99 or {})
    for h in range(3):
        d = os.path.join(str(tmp), f"host-{h}"); os.makedirs(d, exist_ok=True); rows = []
        for lb in (ORD, QUIET):
            for t in trials:
                for w in wls:
                    if (h, lb, t) in gone or (t in TIMER and w != "timer1ms" and (t, w) not in more): continue
                    for i, x in enumerate(runs(p99.get((t, lb), p99.get(t, 1.0)), 8)): rows.append(["v1", lb, t, "r", w, i, "", 1, x, 1, 1, "h", commit(lb), f"{lb}/{t}/{w}/rep{i}.json", 10])
        fs.append(write(d, "index.csv", rows, H + ["measure_s"]))
    tf = os.path.join(str(tmp), "rivals.trials")
    with open(tf, "w") as f: f.write("\n".join(lines(trials, (("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base")) if aa else PAIRS, only)) + "\n")
    args = [] if script == TABLE else ["--workloads", " ".join(wls)] + (["--labels", f"{ORD} {QUIET}"] if script == SCRIPT else [])
    return subprocess.run([sys.executable, script, *fs, "--trials", tf, *args, *(extra if script != ANALYSIS else ())], capture_output=True, text=True)


def ok(r): assert r.returncode == 0, r.stderr; return r.stdout


def test_the_report_has_the_summary_before_the_tables_and_no_word_of_a22_that_is_wrong_here(tmp_path):
    o = ok(host_run(tmp_path, ("timer1ms",)))
    assert o.count("\n## Both passes") == 1 and o.index("\n## Both passes") < o.index("\n## host-0")
    assert [cells(o, "rt2-base", "timer1ms", rt)[0] for rt in (*FIVE, "all five")] == ["AHEAD", "NO RESULT", "AHEAD", "AHEAD", "AHEAD", "NO RESULT"]
    assert "current_thread" not in o and "every trial of tokio" not in o and "busypoll" not in o
    t = ok(host_run(tmp_path, ("timer1ms",), script=TABLE))
    assert t.startswith("# A25: ") and "current_thread" not in t and "busypoll" not in t and t.count("\nNot given: ") == 1 and o.count("\nNot given: ") == 3


def test_a_loss_in_one_pass_goes_through_the_whole_script(tmp_path):
    o = ok(host_run(tmp_path, p99={("tokio-ct", QUIET): 0.2}))
    got, why = cells(o, "rt2-base", "wake", "tokio")
    assert got == "BEHIND" and "quiet pass BEHIND" in why and "ordinary pass AHEAD" in why, why


def test_a_missing_cell_a_missing_pass_and_a_missing_twin_are_no_result(tmp_path):
    level = {t: 1.0 for t in FAST}   # so level is the answer that a mistake would give
    one = lambda gone: cells(ok(host_run(tmp_path, gone=gone, p99=level)), "rt2-base", "wake", "tokio")
    assert one(())[0] == "LEVEL"
    assert one({(1, ORD, "tokio-ct")})[0] == "NO RESULT"
    assert one({(h, QUIET, t) for h in range(3) for t in SMALL})[0] == "NO RESULT"
    assert one({(1, ORD, "rt2-aa")})[0] == "NO RESULT"


def test_scope_no_row_no_place_in_the_holm_family_and_no_not_run(tmp_path):
    o = ok(host_run(tmp_path, ("wake", "timer1ms")))
    n = {w: len([1 for a, b in PAIRS if a in SMALL and b in SMALL and (w == "timer1ms" or b not in TIMER)]) for w in ("wake", "timer1ms")}
    assert n == {"wake": 12, "timer1ms": 16}
    row = [l for l in o.splitlines() if re.match(rf"\| ({ORD}|{QUIET}) \|", l)]
    assert len(row) == 6 * sum(n.values()) and all(f"({sum(n.values())})" in l for l in row), row[0]
    assert "NOT RUN" not in o and "| 8/0 |" not in o and not [l for l in row if "| wake |" in l and ("-tfd" in l or "smol-awake" in l)]
    for script in (ANALYSIS, TABLE):
        t = ok(host_run(tmp_path, ("wake", "timer1ms"), script=script))
        assert "NOT RUN" not in t and "| 0 | - |" not in t and "smol-awake" in t, script
    without = ok(host_run(tmp_path, ("wake", "timer1ms"), only=()))   # the same runs without the scope lines
    assert "| 8/0 |" in without


def test_scope_lines_that_say_nothing_are_refused():
    ls = lines(SMALL)
    assert v.scope(ls) == {"tokio-worker-tfd": "timer1ms", "smol-awake": "timer1ms"} and v.scope(lines(SMALL, only=())) == {}
    for bad in ("# only: nobody|timer1ms", "# only: tokio-ct|timer1m", "# only: tokio-ct", "#only: tokio-ct|timer1ms", "# only: smol-awake|wake"):
        with pytest.raises(SystemExit): v.scope([*ls, bad])


def test_a_run_outside_its_scope_a_second_commit_and_the_wrong_flag_stop_the_report(tmp_path):
    r = host_run(tmp_path, more=(("smol-awake", "wake"),)); assert r.returncode and "smol-awake" in r.stderr and "timer1ms" in r.stderr
    r = host_run(tmp_path, commit=lambda lb: lb); assert r.returncode and "one commit" in r.stderr
    r = host_run(tmp_path, commit=lambda lb: lb, extra=("--a25", "--allow-mixed-commits")); assert r.returncode and "one commit" in r.stderr
    r = host_run(tmp_path, extra=("--a22",)); assert r.returncode and "--a25" in r.stderr


def test_the_aa_report_has_no_summary(tmp_path):
    o = ok(host_run(tmp_path, trials=("tokio-base", "tokio-aa", "rt2-base", "rt2-aa"), aa=True))
    assert "Both passes" not in o and o.count("A/A stable") == 24   # two pairs, two passes, three hosts, two columns


# ---- the page ----
def test_the_page_and_the_scorer_have_the_same_lists():
    with open(os.path.join(ROOT, "docs", "round3-registration.md")) as f: page = f.read()
    part = page.split("\n## Amendment A25")[1].split("\n## ")[0]
    rows = re.findall(r"^\| ((?:`[a-z0-9-]+`(?:, )?)+) \| `([a-z-]+)` \| ([^|]+?) \| ([^|]+?) \|$", part, re.M)
    read = [(tuple(re.findall("`([^`]+)`", w)), who, what) for w, who, what, _ in rows]
    assert read == [*v.A25_NOT_GIVEN, *v.A25_ASLEEP] and [r[3] for r in rows] == ["cannot be claimed"] * len(v.A25_NOT_GIVEN) + ["over sleeping trials only"] * len(v.A25_ASLEEP)
    for t in ALL: assert f"`{t}`" in part, t
    assert page.index("\n## Amendment A24") < page.index("\n## Amendment A25") < page.index("\n## How the article departs")


def test_a25_leaves_the_lists_of_a22_alone():
    assert v.RULES["rows"] is v.NOT_GIVEN and len(v.NOT_GIVEN) == 4 and "busypoll" in v.A22_READING["latency"]
    assert v.not_given("rt2-base", "tokio-worker", "timer1ms") and v.not_given("rt2-base", "smol-pin", "spawn")
    assert set(w for ws, _, _ in v.A25_NOT_GIVEN + v.A25_ASLEEP for w in ws) <= set(WLS)

"""A25: rt2 beside every rival at its best known setting, read over both passes.

Wanted. A trial of rt2 is AHEAD of a runtime in a test only when it is ranked BETTER on all three hosts in both passes over every trial of that runtime there.
Ranked WORSE in one pass is BEHIND, with the pass named. A missing host, pass, cell, pair or floor, and a lead that cannot be claimed, is NO RESULT and never LEVEL.
All the rest is LEVEL. A trial with a line "# only: <trial>|<workload>" is in no pair elsewhere: no row, and nothing added to the Holm family."""
import os, random, re, subprocess, sys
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
STAGE = os.path.join(ROOT, "configs", "rt2", "rivals.trials")
# the 27 trials of the stage: who is pinned to core 3, who stays awake, and who runs timer1ms only. test_the_lists_here_are_those_of_the_committed_file compares them
AWAKE = ("tokio-awake", "tokio-awake-pin", "tokio-ct-awake", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "smol-spin", "smol-spin-helper", "glommio-awake", "monoio-awake",
         "compio-spin", "compio-spin-op", "rt2-base", "rt2-aa", "rt2-noahead")
LOOSE = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-worker-tfd", "tokio-awake-tfd")
TIMER = ("tokio-worker-tfd", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "monoio-awake")
ALL = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct", "tokio-ct-awake", "smol-pin", "smol-local", "smol-spin", "smol-spin-helper", "glommio-final", "glommio-awake",
       "monoio-final", "compio-final", "compio-spin", "compio-spin-op", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead", *TIMER)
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


def committed():
    with open(STAGE) as f: return f.read().splitlines()


def test_the_lists_here_are_those_of_the_committed_file():
    ls = committed(); trials = [l.split("|") for l in ls if l and not l.startswith("#")]; names = [t[0] for t in trials]
    assert sorted(names) == sorted(ALL) == sorted([*v.A25_EVERYWHERE, *v.A25_TIMER]) and len(set(ALL)) == 27
    assert {l[len("# awake: "):].split("|")[0] for l in ls if re.match(r"# awake: [^|]+\|always", l)} == set(AWAKE)
    assert v.scope(ls) == {t: "timer1ms" for t in TIMER} == {t: "timer1ms" for t in v.A25_TIMER}
    assert {t[0] for t in trials if '"pin_core":3' not in t[3] and "PIN_CORE=3" not in t[3]} == set(LOOSE)
    assert sorted(v.explicit(ls)) == sorted(PAIRS) and len(PAIRS) == 59


def test_fifteen_runs_can_rank_a_pair_of_the_whole_family():
    """The smallest p that the test can give, times the 200 comparisons of a pass on a host, is still below 0.05."""
    ls = committed(); pairs = v.explicit(ls); x, y = runs(0.5, 15), runs(1.0, 15)
    fam = v.family({}, [ORD], pairs, WLS, v.scope(ls)); assert len(fam) == 200
    p = v.perm_p(x, y, random.Random(1)); assert p == 1 / (v.NPERM + 1)
    assert v.min_p(15, 15) < v.ALPHA / 200 and v.holm([p] + [1.0] * 199)[0] < v.ALPHA / 4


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
    s = summary()
    for wl in WLS:
        for rt in (*FIVE, "all five"):
            assert cells(s, "rt2-base", wl, rt)[0] == cells(s, "rt2-park", wl, rt)[0] == "AHEAD", (wl, rt)


@pytest.mark.parametrize("trial", [t for t in ALL if t in OTHERS])
def test_every_trial_of_a_runtime_can_take_the_lead_away_in_either_pass(a25, trial):
    rt = trial.split("-")[0]
    for wl in WLS:
        if wl != "timer1ms" and trial in TIMER: continue
        for lb in (ORD, QUIET):
            s = summary({(lb, "rt2-base", trial, wl): "not separated"})
            assert [cells(s, "rt2-base", wl, r)[0] for r in (*FIVE, "all five")] == ["LEVEL" if r in (rt, "all five") else "AHEAD" for r in (*FIVE, "all five")], (wl, lb)


def test_no_lead_is_barred_now_and_a_bar_would_still_work(a25):
    assert v.A25_NOT_GIVEN == () and not any(v.not_given("rt2-base", b, w) for b in OTHERS for w in WLS)
    v.RULES["rows"] = ((("timer1ms",), "smol-spin", "a made-up setting"),)
    s = summary({(p, a, "smol-spin", "timer1ms"): v.not_given(a, "smol-spin", "timer1ms") for p in (ORD, QUIET) for a in ("rt2-base", "rt2-noahead")})
    assert [cells(s, "rt2-base", "timer1ms", rt)[0] for rt in (*FIVE, "all five")] == ["AHEAD", "NO RESULT", "AHEAD", "AHEAD", "AHEAD", "NO RESULT"]
    assert "smol-spin: " in cells(s, "rt2-base", "timer1ms", "smol")[1] and "a made-up setting" in cells(s, "rt2-base", "timer1ms", "smol")[1]
    assert "cannot be claimed, smol-spin in timer1ms: a made-up setting" in v.a22_not_given(WLS)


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
            awake = rt != "monoio" or wl == "timer1ms"
            assert (note in cells(s, "rt2-base", wl, rt)[1]) is not awake, (wl, rt)
            assert note not in cells(s, "rt2-park", wl, rt)[1]


# ---- the whole script ----
SMALL = ("tokio-base", "tokio-aa", "tokio-ct", "tokio-worker-tfd", "smol-pin", "monoio-awake", "glommio-awake", "monoio-final", "compio-final", "rt2-base", "rt2-aa", "rt2-noahead")
TWINS = ("tokio-base", "tokio-aa", "rt2-base", "rt2-aa")
FAST = {t: 0.5 for t in ALL if t.startswith("rt2-")}
# The scorer holds the 27 names itself. For speed most tests score a stage of 12: this runs the script with those as the registered ones. argv: folder, everywhere, timer1ms only, bootstraps, arguments
AS_IF = ("import sys; sys.path.insert(0, sys.argv[1]); import round2_verdict as v; "
         "v.A25_EVERYWHERE, v.A25_TIMER, v.NBOOT = tuple(sys.argv[2].split()), tuple(sys.argv[3].split()), int(sys.argv[4]); v.main(sys.argv[5:])")


def host_run(tmp, wls=("wake",), p99=None, gone=(), commit=lambda lb: "c", extra=("--a25",), script=SCRIPT, trials=SMALL, only=TIMER, more=(), aa=False, ran=None, planned=None, real=False, edit=lambda ls: ls, boot=v.NBOOT, env=lambda h: f"sha=c\nhost_index={h}\nrun_id=art2-rrt2-1-1\n", kept={}, sha=None):
    """p99: {trial, (trial, pass) or (trial, pass, host): factor}. gone: {(host, pass, trial)} without a run. more: (trial, workload) that ran outside its scope.
    ran and planned: the trials with rows and those in the order files of the sweep, when they are not those of the trials file. edit: changes the lines of that file. real: the registered names as they are.
    env: the text of env.txt of a host, None for a host without that file. kept: {(host, pass, trial) or (host, pass, trial, workload): good runs of the 8 planned}. sha: (host, pass, trial) to the sha256 of the binary."""
    fs, p99, ran = [], FAST | (p99 or {}), trials if ran is None else ran
    for h in range(3):
        d = os.path.join(str(tmp), f"host-{h}"); os.makedirs(d, exist_ok=True); rows = []
        for lb in (ORD, QUIET):
            for t in ran:
                for w in wls:
                    if (h, lb, t) in gone or (t in TIMER and w != "timer1ms" and (t, w) not in more): continue
                    for i, x in enumerate(runs(p99.get((t, lb, h), p99.get((t, lb), p99.get(t, 1.0))), 8)[:kept.get((h, lb, t, w), kept.get((h, lb, t), 8))]):
                        rows.append(["v1", lb, t, "r", w, i, "", 1, x, 1, 1, "h", commit(lb), f"{lb}/{t}/{w}/rep{i}.json", 10] + ([sha(h, lb, t)] if sha else []))
            with open(os.path.join(d, f"order-{lb}-seed1.txt"), "w") as f: f.writelines(f"{t}|b|r||{w}|{i}\n" for t in (ran if planned is None else planned) for w in WLS if t not in TIMER or w == "timer1ms" for i in range(8))
        fs.append(write(d, "index.csv", rows, H + ["measure_s"] + (["bin_sha256"] if sha else [])))
        if env(h) is not None:
            with open(os.path.join(d, "env.txt"), "w") as f: f.write(env(h))
    tf = os.path.join(str(tmp), "rivals.trials")
    with open(tf, "w") as f: f.write("\n".join(edit(lines(TWINS if aa else trials, (("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base")) if aa else PAIRS, only))) + "\n")
    args = [] if script == TABLE else ["--workloads", " ".join(wls)] + (["--labels", f"{ORD} {QUIET}"] if script == SCRIPT else [])
    first = [script] if real or script != SCRIPT else ["-c", AS_IF, os.path.dirname(SCRIPT), " ".join(t for t in trials if t not in only), " ".join(t for t in trials if t in only), str(boot)]
    return subprocess.run([sys.executable, *first, *fs, "--trials", tf, *args, *(extra if script != ANALYSIS else ())], capture_output=True, text=True)


def ok(r): assert r.returncode == 0, r.stderr; return r.stdout


def test_the_report_has_the_summary_before_the_tables_and_no_word_of_a22_that_is_wrong_here(tmp_path):
    for wl, given in (("timer1ms", 0), ("wake", 1)):   # in timer1ms every runtime has an awake trial and no lead is barred, so nothing is "not given" there
        o = ok(host_run(tmp_path, (wl,)))
        assert o.count("\n## Both passes") == 1 and o.index("\n## Both passes") < o.index("\n## host-0")
        assert [cells(o, "rt2-base", wl, rt)[0] for rt in (*FIVE, "all five")] == ["AHEAD"] * 6
        assert "current_thread" not in o and "every trial of tokio" not in o and "busypoll" not in o
        t = ok(host_run(tmp_path, (wl,), script=TABLE))
        assert t.startswith("# A25: ") and "current_thread" not in t and "busypoll" not in t and t.count("\nNot given: ") == given and o.count("\nNot given: ") == 3 * given


def test_a_trial_that_failed_as_a_whole_is_no_result_and_not_a_lead(tmp_path):
    """All 27 trials in all four tests. The sweep planned smol-spin-helper, and it has no good run on any host in either pass."""
    o = ok(host_run(tmp_path, WLS, trials=ALL, gone={(h, lb, "smol-spin-helper") for h in range(3) for lb in (ORD, QUIET)}, boot=100))
    for wl in WLS:
        assert [cells(o, "rt2-base", wl, rt)[0] for rt in (*FIVE, "all five")] == ["AHEAD", "NO RESULT", "AHEAD", "AHEAD", "AHEAD", "NO RESULT"], wl
        why = cells(o, "rt2-base", wl, "smol")[1]
        assert "smol-spin-helper: ordinary pass NO RESULT" in why and "quiet pass NO RESULT" in why and "smol-spin:" not in why, why
        assert [cells(o, "rt2-park", wl, rt)[0] for rt in (*FIVE, "all five")] == ["AHEAD"] * 6, wl   # it is in no pair with a trial that stays awake


def test_two_hosts_of_three_are_not_enough(tmp_path):
    got, why = cells(ok(host_run(tmp_path, p99={("tokio-ct", QUIET, 2): 0.5})), "rt2-base", "wake", "tokio")
    assert got == "LEVEL" and "quiet pass LEVEL" in why and "ordinary pass AHEAD" in why, why


# ---- cells with fewer good runs than planned ----
def summary_rows(o): return [l for l in o.split("\n## Both passes")[1].split("\n## host-0")[0].splitlines() if l.startswith("| ")]


def test_a_cell_with_fewer_good_runs_than_planned_is_named_in_the_why_and_no_outcome_changes(tmp_path):
    kept = {(1, QUIET, "rt2-base"): 5, (0, ORD, "tokio-ct"): 6, (2, ORD, "tokio-ct"): 7, (0, QUIET, "tokio-aa"): 7}
    o = ok(host_run(tmp_path, ("wake", "echo64"), kept=kept))
    for wl in ("wake", "echo64"):
        why = {rt: cells(o, "rt2-base", wl, rt)[1] for rt in (*FIVE, "all five")}
        assert why["tokio"].endswith("; fewer good runs than planned: rt2-base 5 of 8 (host-1, quiet pass), tokio-ct 6 of 8 (host-0, ordinary pass) and 7 of 8 (host-2, ordinary pass), "
                                     "tokio-aa 7 of 8 (host-0, quiet pass)"), why["tokio"]
        assert why["smol"].endswith("; fewer good runs than planned: rt2-base 5 of 8 (host-1, quiet pass), tokio-aa 7 of 8 (host-0, quiet pass)"), why["smol"]   # tokio-aa is half of a noise floor
        assert "tokio-ct" not in why["smol"] and why["all five"] == "ahead of each of them; some of their trials have fewer good runs than planned, see the rows above"
        assert "tokio-ct 6 of 8" in cells(o, "rt2-park", wl, "tokio")[1]
    whole = ok(host_run(tmp_path, ("wake", "echo64")))
    assert "fewer good runs" not in whole
    outcome = lambda t: [l.split("|")[1:4] for l in summary_rows(t)]
    assert outcome(o) == outcome(whole) and len(outcome(o)) == 2 * (2 * 6 + 1)


def test_a_test_without_a_short_cell_does_not_get_the_remark_of_the_one_before_it(tmp_path):
    """Short in wake alone. The row over all five runtimes says so there, and not in echo64, which comes after it."""
    o = ok(host_run(tmp_path, ("wake", "echo64"), kept={(1, QUIET, "tokio-ct", "wake"): 5}))
    assert [cells(o, "rt2-base", w, "all five")[1] for w in ("wake", "echo64")] == [
        "ahead of each of them; some of their trials have fewer good runs than planned, see the rows above", "ahead of each of them"]
    assert "tokio-ct 5 of 8" in cells(o, "rt2-base", "wake", "tokio")[1] and "fewer good runs" not in cells(o, "rt2-base", "echo64", "tokio")[1]


def test_the_read_ahead_twin_is_named_where_its_runs_count(tmp_path):
    o = ok(host_run(tmp_path, ("wake", "echo64"), kept={(1, ORD, "rt2-noahead"): 6}))
    assert "rt2-noahead 6 of 8 (host-1, ordinary pass)" in cells(o, "rt2-base", "echo64", "smol")[1]
    assert "fewer good runs" not in cells(o, "rt2-base", "wake", "smol")[1] + cells(o, "rt2-park", "echo64", "smol")[1]


def test_the_p50_of_every_smol_spin_run_is_listed_by_host_pass_and_round(tmp_path):
    row = lambda lb, t, w, rep, p50: ["v1", lb, t, "r", w, rep, "", p50, 9, 9, 1, "h", "c", "f"]
    f = write(str(tmp_path), "index.csv", [row(ORD, "smol-spin", "spawn", 10, 130), row(ORD, "smol-spin", "spawn", 2, 2245), row(QUIET, "smol-spin", "spawn", 1, 2405),
                                           row(ORD, "smol-spin", "wake", 1, 777), row(ORD, "smol-spin-helper", "spawn", 1, 888)])
    spawn, wake = "\n".join(v.a25_spin_p50({f: "host-1"})).split("### smol-spin in ")[1:]
    listed = lambda text: [l for l in text.splitlines() if l.startswith("- ")]
    assert spawn.startswith("spawn: ") and listed(spawn) == ["- host-1, ordinary pass: 2245 (round 2), 130 (round 10)", "- host-1, quiet pass: 2405 (round 1)"]
    assert wake.startswith("wake: ") and listed(wake) == ["- host-1, ordinary pass: 777 (round 1)"]
    assert "888" not in spawn + wake
    assert v.a25_spin_p50({write(str(tmp_path), "none.csv", [row(ORD, "smol-pin", "spawn", 1, 5)]): "host-1"}) == []


def test_a_run_that_is_in_the_index_of_both_phases_is_listed_once(tmp_path):
    """The index of phase 2 also has the rows of phase 1, and the report is given both."""
    row = lambda lb, rep, p50: ["v1", lb, "smol-spin", "r", "spawn", rep, "", p50, 9, 9, 1, "h", "c", "f"]
    first = [row(ORD, 1, 2245), row(ORD, 2, 2245)]
    fs = {write(str(tmp_path), "phase1.csv", first): "host-1", write(str(tmp_path), "phase2.csv", [*first, row(QUIET, 1, 2405)]): "host-1"}
    assert [l for l in v.a25_spin_p50(fs) if l.startswith("- ")] == ["- host-1, ordinary pass: 2245 (round 1), 2245 (round 2)", "- host-1, quiet pass: 2405 (round 1)"]


def test_the_p50_list_of_smol_spin_is_in_the_report_and_changes_no_outcome(tmp_path):
    o = ok(host_run(tmp_path, ("spawn",), trials=(*SMALL, "smol-spin")))
    listed = o.split("\n## Both passes")[1].split("\n## host-0")[0].split("### smol-spin in spawn")[1]
    assert listed.count("- host-") == 6 and "- host-2, quiet pass: 1 (round 0), 1 (round 1)" in listed
    w = ok(host_run(tmp_path, ("wake",), trials=(*SMALL, "smol-spin")))
    assert "### smol-spin in wake" in w and "### smol-spin in spawn" not in w
    assert "### smol-spin" not in ok(host_run(tmp_path, ("echo64",), trials=(*SMALL, "smol-spin")))
    assert len(summary_rows(o)) == 2 * (6 + 1)


@pytest.mark.parametrize("says", ["ranked BETTER", "ranked WORSE", "tie", "no rank", None])
def test_naming_the_runs_that_are_missing_changes_no_outcome(a25, says):
    ext = scored({(ORD, "rt2-base", "tokio-ct", "wake"): says, (QUIET, "rt2-park", "smol-pin", "echo64"): says})
    outcome = lambda short: [l.split("|")[1:4] for l in v.a25_summary(ext, lines(), WLS, 3, short) if l.startswith("| ")]
    every = {(t, w): ["1 of 15 (host-0, quiet pass)"] for t in ALL for w in WLS}
    assert outcome(every) == outcome({}) and len(outcome({})) == 2 * (4 * 6 + 1)


def test_without_a_list_of_planned_runs_the_registered_number_counts(tmp_path, a25):
    f = write(str(tmp_path), "index.csv", [])
    assert v.a25_short({f: "host-0"}, {"host-0": {(ORD, "tokio-ct", "wake"): [1.0] * 14, (ORD, "tokio-base", "wake"): [1.0] * 15}}) == {("tokio-ct", "wake"): ["14 of 15 (host-0, ordinary pass)"]}


# ---- one binary ----
@pytest.mark.parametrize("aa", (False, True))
@pytest.mark.parametrize("other", (lambda h, lb, t: h == 1 and t.startswith("rt2-"), lambda h, lb, t: h == 1 and lb == QUIET))
def test_two_binaries_on_a_host_get_no_decision(tmp_path, other, aa):
    """The commit is the same in every row, so only the sha256 of the binary tells them apart."""
    r = host_run(tmp_path, aa=aa, sha=lambda *k: ("b" if other(*k) else "a") * 64, extra=("--a25", "--out", str(tmp_path / "report")))
    assert r.returncode == 2 and r.stdout == "" and re.search("host-1.* 2 binaries.*No decision", r.stderr), (r.returncode, r.stderr)
    assert not (tmp_path / "report").exists()


def test_a_binary_of_its_own_on_each_host_and_records_without_the_column_are_taken(tmp_path):
    ok(host_run(tmp_path, sha=lambda h, lb, t: str(h) * 64)); ok(host_run(tmp_path))
    r = host_run(tmp_path, sha=lambda h, lb, t: "" if t == "tokio-ct" else "a" * 64); assert r.returncode == 2 and "2 binaries" in r.stderr   # one row that does not say


# ---- the registered names ----
def less(*out): return tuple(t for t in ALL if t not in out)


@pytest.mark.parametrize("name,how", [
    ("smol-spin", {"trials": less("smol-spin"), "ran": ALL}),                                            # out of the trials file, its runs are there
    ("smol-spin", {"trials": less("smol-spin"), "ran": less("smol-spin")}),                              # out of both, as when it is taken out before the launch
    ("smol-spin", {"edit": lambda ls: ["# " + l if l.startswith("smol-spin|") else l for l in ls if not re.match(r"# contrast: .*\|smol-spin$", l)]}),
    ("smol-spin", {"ran": less("smol-spin")}),                                                           # in the file, and the sweep never planned it
    ("tokio-final", {"trials": (*ALL, "tokio-final"), "ran": ALL}),
    ("tokio-final", {"ran": (*ALL, "tokio-final")}),
    ("tokio-final", {"planned": (*ALL, "tokio-final")}),
    ("tokio-ct", {"edit": lambda ls: [*ls, "tokio-ct|b|tokio|"]}),                                       # twice
    ("tokio-ct", {"edit": lambda ls: [*ls, "# only: tokio-ct|timer1ms"]}),                               # not asked for in three tests
    ("monoio-awake", {"edit": lambda ls: [l for l in ls if l != "# only: monoio-awake|timer1ms"]}),
    ("tokio-ct", {"trials": TWINS, "ran": ALL}),                                                         # the four of the A/A file, with a pair that asks for a verdict
    ("tokio-ct", {"aa": True, "ran": less("tokio-ct")}),
])
def test_names_that_are_not_the_registered_27_get_no_decision(tmp_path, name, how):
    r = host_run(tmp_path, ("timer1ms",), real=True, **({"trials": ALL} | how), extra=("--a25", "--out", str(tmp_path / "report")))
    assert r.returncode == 2 and r.stdout == "" and re.search(rf"(^|[ ,]){name}($|[ ,.])", r.stderr, re.M), (r.returncode, r.stderr)
    assert not (tmp_path / "report").exists()


LAUNCH = "run_id=art2-rrt2-1-1\n"


@pytest.mark.parametrize("aa", (False, True))
@pytest.mark.parametrize("env,says", [
    (lambda h: f"host_index={h}\nrun_id=art2-rrt2-{1 + (h == 2)}-1\n", "2 launches: art2-rrt2-1-1, art2-rrt2-2-1"),
    (lambda h: f"host_index={h}\n" + (LAUNCH if h != 1 else ""), "host-1.*does not name its launch"),
    (lambda h: f"host_index={h}\n" + (LAUNCH if h != 1 else "run_id=\n"), "host-1.*does not name its launch"),
    (lambda h: f"host_index={h}\n" + LAUNCH if h != 1 else None, "host-1.*no env.txt"),
    (lambda h: f"host_index={h if h != 1 else 2}\n" + LAUNCH, "host-1.*host_index=2"),
    (lambda h: (f"host_index={h}\n" if h != 1 else "") + LAUNCH, "host-1.*no host_index"),
])
def test_hosts_that_are_not_of_one_launch_get_no_decision(tmp_path, env, says, aa):
    """A25, point 5: runs of two launches are not pooled. The host writes the id of its launch and its own number into env.txt before its first run."""
    r = host_run(tmp_path, aa=aa, env=env, extra=("--a25", "--out", str(tmp_path / "report")))
    assert r.returncode == 2 and r.stdout == "" and re.search(says, r.stderr), (r.returncode, r.stderr)
    assert not (tmp_path / "report").exists()


def test_a_trial_without_a_row_needs_the_order_file_to_show_that_it_was_planned(tmp_path):
    gone = {(1, ORD, "tokio-ct")}   # in timer1ms every other trial has rows
    assert host_run(tmp_path, ("timer1ms",), gone=gone).returncode == 0
    r = host_run(tmp_path, ("timer1ms",), gone=gone, planned=()); assert r.returncode == 2 and "tokio-ct" in r.stderr and "host-1" in r.stderr and r.stdout == ""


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
    assert "NOT RUN" not in o and "| 8/0 |" not in o and not [l for l in row if "| wake |" in l and ("-tfd" in l or "monoio-awake" in l)]
    for script in (ANALYSIS, TABLE):
        t = ok(host_run(tmp_path, ("wake", "timer1ms"), script=script))
        assert "NOT RUN" not in t and "| 0 | - |" not in t and "monoio-awake" in t, script
    without = ok(host_run(tmp_path, ("wake", "timer1ms"), only=()))   # the same runs without the scope lines
    assert "| 8/0 |" in without


def test_scope_lines_that_say_nothing_are_refused():
    ls = lines(SMALL)
    assert v.scope(ls) == {"tokio-worker-tfd": "timer1ms", "monoio-awake": "timer1ms"} and v.scope(lines(SMALL, only=())) == {}
    for bad in ("# only: nobody|timer1ms", "# only: tokio-ct|timer1m", "# only: tokio-ct", "#only: tokio-ct|timer1ms", "# only: monoio-awake|wake"):
        with pytest.raises(SystemExit): v.scope([*ls, bad])


def test_a_run_outside_its_scope_a_second_commit_and_the_wrong_flag_stop_the_report(tmp_path):
    r = host_run(tmp_path, more=(("monoio-awake", "wake"),)); assert r.returncode and "monoio-awake" in r.stderr and "timer1ms" in r.stderr
    r = host_run(tmp_path, commit=lambda lb: lb); assert r.returncode and "one commit" in r.stderr
    r = host_run(tmp_path, commit=lambda lb: lb, extra=("--a25", "--allow-mixed-commits")); assert r.returncode and "one commit" in r.stderr
    r = host_run(tmp_path, extra=("--a22",)); assert r.returncode and "--a25" in r.stderr


def test_the_aa_report_has_no_summary(tmp_path):
    o = ok(host_run(tmp_path, aa=True))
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

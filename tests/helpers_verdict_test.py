"""scripts/helpers_verdict.py: does the gain of smol's tuning in spawn and wake survive when its helper threads stay off the pinned core?

Wanted, worked out by hand from made-up records. Every trial has 30 runs with the same small jitter (at most 1% up or down), so a ratio of two medians is the
ratio of the two levels below, and its interval is at most 2% wide on each side. The levels, in ns, are shipped 1000, old 700 and new 700 unless a test says otherwise:
  new over old 1.00, new over shipped 0.70 on all three hosts                -> same and a win -> confirmed
  one host of three outside 5% (p50) or 10% (p99), by effect or by spread    -> not same       -> corrected
  one host of three where new is not BETTER than shipped                     -> no win         -> dropped
  a host, pass, test or trial missing, or a trial with fewer than 25 runs    -> no result for every claim, and no figure is printed"""
import csv, os, random, subprocess, sys, tarfile
import pytest
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "helpers_verdict.py")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import helpers_verdict as hv
import round2_verdict as v

HEADER = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed".split(",")
SAME, AWAY = ("ARL_SMOL_PIN_CORE=3;ARL_SMOL_NODELAY=0;ARL_SMOL_HELPERS=" + x for x in ("same", "away"))
TRIALS = {"smol-base": "", "smol-old": SAME, "smol-old-aa": SAME, "smol-new": AWAY, "smol-new-aa": AWAY}
LEVEL = {"smol-base": 1000.0, "smol-old": 700.0, "smol-old-aa": 700.0, "smol-new": 700.0, "smol-new-aa": 700.0}
HOSTS, TESTS = ("host-0", "host-1", "host-2"), ("spawn", "wake", "echo64")
ORDINARY, QUIET = "aws-unpinned", "aws-pinned"
NEW, OLD = ("smol-new", "smol-new-aa"), ("smol-old", "smol-old-aa")

ROUND1 = "round 1, ordinary pass: wake and spawn"
ROUND2 = "round 2, both passes: wake and spawn, and the echo that stayed"
FINAL = "final comparison, quiet pass: wake and spawn"
GAIN = {w: f"latency gains, quiet pass: {w}" for w in ("wake", "spawn")}
BAR = {w: f"p99 after tuning, quiet pass: {w}" for w in ("wake", "spawn", "echo64")}
COUNT = "how many gains are in spawn and wake, quiet pass: smol's two"
PLACE = "staying in one place, quiet pass: wake"
ALL = {ROUND1, ROUND2, FINAL, *GAIN.values(), *BAR.values(), COUNT, PLACE}


@pytest.fixture(autouse=True)
def quick(monkeypatch):
    """Fewer resamples than the scorer has; the levels here are far from every limit. The one test of the command line has them all."""
    monkeypatch.setattr(v, "NPERM", 199); monkeypatch.setattr(v, "NBOOT", 200)


def jitter(rep): return 1 + 0.01 * ((rep * 7) % 30 - 14.5) / 14.5


def records(change=(), reps=30):
    """Rows as the sweep writes them. change: [((host, pass, test, trial, figure), level)], each a value, a set or tuple of values, or None for all;
    level is a number, or a function of the repeat."""
    out = []
    for h in HOSTS:
        for lb in (ORDINARY, QUIET):
            for w in TESTS:
                for t, s in TRIALS.items():
                    lv = {"p50_ns": LEVEL[t], "p99_ns": 2 * LEVEL[t]}
                    for where, to in change:
                        *cell, fig = where
                        if all(a is None or a == b or (isinstance(a, tuple) and b in a) for a, b in zip(cell, (h, lb, w, t))):
                            for f in (fig,) if fig else lv: lv[f] = to
                    for r in range(1, reps + 1):
                        x = {f: (n(r) if callable(n) else n) * jitter(r) for f, n in lv.items()}
                        out.append(dict(zip(HEADER, ["rt2-helpers", lb, t, "smol", w, r, s, x["p50_ns"], x["p99_ns"], 9999, 100000, "x86", "c" * 40,
                                                     f"{lb}/{t}/{w}/rep{r}.json", 10, "b" * 64, 1, r, int(h[-1]) + 1])) | {"at": h})
    return out


def save(d, rows, run="run-1"):
    """The layout of an unpacked run: phase1 has the ordinary pass, phase2 repeats it and adds the quiet one. run: the launch in env.txt, or {host: launch}."""
    files = []
    for h in sorted({r["at"] for r in rows}):
        for phase, only in (("phase1", True), ("phase2", False)):
            p = d / "unpacked" / h / phase / "results" / "rt2-helpers"; p.mkdir(parents=True)
            with open(p / "index.csv", "w", newline="") as f:
                w = csv.DictWriter(f, HEADER, extrasaction="ignore"); w.writeheader(); w.writerows(r for r in rows if r["at"] == h and (r["label"] == ORDINARY or not only))
            (p / "env.txt").write_text(f"run_id={run if isinstance(run, str) else run[h]}\nhost_index={h[-1]}\n")
            files.append(str(p / "index.csv"))
    return files


def score(d, rows, **kw):
    """(exit code, {claim: outcome}, the text)"""
    code, text = hv.report(save(d, rows, **kw))
    out = dict(l.strip("| ").split(" | ")[:2] for l in text.split("## Outcomes")[1].split("\n## ")[0].splitlines() if l.startswith("| ") and not l.startswith("| claim"))
    return code, out, text


def line(text, *cells):
    """The one row of a table that begins with these cells."""
    hit = [l for l in text.splitlines() if l.startswith("| " + " | ".join(cells) + " |")]
    assert len(hit) == 1, (cells, text)
    return hit[0]


def without(rows, **what): return [r for r in rows if any(r[k] != x for k, x in what.items())]


# ---- the three outcomes ----
def test_same_and_win_confirms_every_claim(tmp_path):
    code, out, text = score(tmp_path, records())
    assert code == 0 and set(out) == ALL and set(out.values()) == {"confirmed"}
    assert "This run's figures" not in text   # the old figures stay, so none of this run is offered beside them


def test_no_gain_in_the_echo_drops_nothing(tmp_path):
    """The echo is claimed to have stayed, so it needs the same figures and no win."""
    _, out, text = score(tmp_path, records([((None, None, "echo64", None, None), 1000.0)]))
    assert set(out.values()) == {"confirmed"} and line(text, "quiet", "echo64", "yes", "no")


@pytest.mark.parametrize("fig, level, same", [("p50_ns", 1.07, False), ("p50_ns", 1.02, True), ("p50_ns", 0.93, False), ("p99_ns", 1.07, True), ("p99_ns", 1.15, False), ("p99_ns", 0.85, False)])
def test_the_limits_are_5_percent_for_p50_and_10_for_p99(tmp_path, fig, level, same):
    at = LEVEL["smol-old"] * level * (1 if fig == "p50_ns" else 2)
    _, out, _ = score(tmp_path, records([((None, QUIET, "wake", NEW, fig), at)]))
    want = "confirmed" if same else "corrected"
    assert {out[c] for c in (ROUND2, FINAL, GAIN["wake"], BAR["wake"])} == {want}
    assert {out[c] for c in (ROUND1, GAIN["spawn"], BAR["spawn"], BAR["echo64"], COUNT, PLACE)} == {"confirmed"}


def test_same_needs_all_three_hosts(tmp_path):
    _, out, _ = score(tmp_path, records([(("host-1", QUIET, "spawn", NEW, "p50_ns"), 770.0)]))
    assert out[FINAL] == out[GAIN["spawn"]] == out[BAR["spawn"]] == "corrected" and out[GAIN["wake"]] == "confirmed"


def test_win_needs_all_three_hosts(tmp_path):
    """New and old are both 2% under shipped on one host: still the same figures, but no win there."""
    _, out, _ = score(tmp_path, records([(("host-2", QUIET, "wake", NEW + OLD, "p99_ns"), 1960.0)]))
    assert {c for c in ALL if out[c] == "dropped"} == {ROUND2, FINAL, GAIN["wake"], BAR["wake"], COUNT, PLACE}
    assert {out[c] for c in (ROUND1, GAIN["spawn"], BAR["spawn"], BAR["echo64"])} == {"confirmed"}


def test_the_win_is_that_of_new_and_not_of_old(tmp_path):
    _, out, _ = score(tmp_path, records([((None, None, ("wake", "spawn"), NEW, None), 1000.0), ((None, None, ("wake", "spawn"), NEW, "p99_ns"), 2000.0)]))
    assert {c for c in ALL if out[c] == "confirmed"} == {BAR["echo64"]} and out[FINAL] == "dropped"


def test_a_gain_under_10_percent_is_no_win(tmp_path):
    _, out, _ = score(tmp_path, records([((None, None, None, NEW + OLD, "p99_ns"), 1860.0)]))
    assert out[PLACE] == out[ROUND1] == "dropped"


def test_a_gain_that_may_be_under_10_percent_is_no_win(tmp_path):
    """New is about 9% under shipped, and 10% is inside its interval: significant, but not BETTER."""
    wide = lambda r: 1815.0 * (1 + 0.004 * ((r * 11) % 30 - 14.5))
    _, out, text = score(tmp_path, records([((None, QUIET, "wake", NEW + OLD, "p99_ns"), wide)]))
    for h in HOSTS: assert "| SIGNIFICANT, BELOW MARGIN |" in line(text, "quiet", "wake", h)
    assert out[PLACE] == out[GAIN["wake"]] == "dropped" and out[GAIN["spawn"]] == "confirmed"


def test_no_win_in_spawn_changes_the_count_and_not_the_place(tmp_path):
    _, out, _ = score(tmp_path, records([((None, QUIET, "spawn", NEW + OLD, "p99_ns"), 2000.0)]))
    assert out[COUNT] == "dropped" and out[PLACE] == "confirmed"


def test_the_holm_family_is_the_three_tests_of_a_pass_on_a_host(tmp_path, monkeypatch):
    asked, real = [], hv.verdicts
    monkeypatch.setattr(hv, "verdicts", lambda pairs: asked.append(list(pairs)) or real(pairs))
    score(tmp_path, records())
    families = {}
    for key in asked[0]: families.setdefault(key[0], set()).add(key[-1])   # round2_verdict.py corrects over the keys with the same first part
    assert len(asked) == 1 and len(families) == 6 and all(tests == set(TESTS) for tests in families.values())


def test_new_is_over_old_and_not_old_over_new(tmp_path):
    """Every run alike: 951 over 1000 is 0.951 and inside 5%; the other way round it is 1.052 and outside."""
    change = [((None, QUIET, "wake", side, "p50_ns"), lambda r, x=x: x / jitter(r)) for side, x in ((OLD, 1000), (NEW, 951))]
    _, out, text = score(tmp_path, records(change))
    assert out[GAIN["wake"]] == "confirmed" and "| 0.951 [0.951, 0.951] |" in line(text, "quiet", "wake", "host-0")


def test_ratios_and_intervals_of_each_host_are_printed(tmp_path):
    _, _, text = score(tmp_path, records([(("host-1", QUIET, "wake", NEW, "p50_ns"), 840.0), (("host-1", QUIET, "wake", NEW, "p99_ns"), 1050.0)]))
    row = [c.strip() for c in line(text, "quiet", "wake", "host-1").strip("|").split("|")]
    assert [c.split(" ")[0] for c in row[3:6]] == ["1.200", "0.750", "0.525"]   # new/old p50, new/old p99, new/shipped p99
    for c in row[3:6]:
        r, (lo, hi) = float(c.split(" ")[0]), map(float, c.split("[")[1].rstrip("]").split(", "))
        assert lo <= r <= hi and hi - lo < 0.05
    assert row[6] == "BETTER"


# ---- the twins ----
@pytest.mark.parametrize("twin", ["smol-new", "smol-new-aa", "smol-old", "smol-old-aa"])
def test_a_side_is_pooled_with_its_twin(tmp_path, twin):
    """One of the four is 30% off and the other of its pair is not: the pool has two groups, its median lies anywhere between them, so the two sides are not the same."""
    _, out, _ = score(tmp_path, records([((None, QUIET, "wake", twin, "p50_ns"), 910.0)]))
    assert out[GAIN["wake"]] == "corrected"


def test_the_win_needs_the_twin_too(tmp_path):
    _, out, _ = score(tmp_path, records([((None, QUIET, "wake", "smol-new-aa", "p99_ns"), 2600.0)]))
    assert out[PLACE] == "dropped"


def test_the_floor_is_that_of_the_twins_and_changes_no_outcome(tmp_path):
    _, _, text = score(tmp_path, records([(("host-0", QUIET, "wake", "smol-old-aa", "p99_ns"), 1540.0)]))
    row = [c.strip() for c in line(text, "quiet", "wake", "host-0").strip("|").split("|")]
    old, new = row[8].split(" / "), row[7].split(" / ")
    assert 1.10 <= float(old[1]) < 1.12 and all(1 <= float(x) < 1.02 for x in (old[0], *new))


# ---- the passes ----
@pytest.mark.parametrize("bad, corrected", [(ORDINARY, {ROUND1, ROUND2}), (QUIET, {ROUND2, FINAL, *GAIN.values(), BAR["wake"], BAR["spawn"]})])
def test_a_claim_is_judged_on_its_own_pass(tmp_path, bad, corrected):
    _, out, _ = score(tmp_path, records([((None, bad, ("wake", "spawn"), NEW, "p50_ns"), 840.0)]))
    assert {c for c in ALL if out[c] == "corrected"} == corrected and set(out.values()) == {"corrected", "confirmed"}


@pytest.mark.parametrize("bad, corrected", [(ORDINARY, {ROUND2}), (QUIET, {ROUND2, BAR["echo64"]})])
def test_another_echo_corrects_round_2_and_its_bar(tmp_path, bad, corrected):
    _, out, _ = score(tmp_path, records([((None, bad, "echo64", NEW, "p50_ns"), 840.0)]))
    assert {c for c in ALL if out[c] == "corrected"} == corrected


def test_a_claim_without_figures_rests_on_the_win_alone(tmp_path):
    _, out, _ = score(tmp_path, records([((None, QUIET, ("wake", "spawn"), NEW, None), 500.0)]))
    assert out[COUNT] == out[PLACE] == "confirmed" and out[FINAL] == "corrected"


# ---- an effect and a spread, and the limits ----
def test_an_effect_and_too_much_spread_have_one_outcome(tmp_path):
    """Two groups of runs in both sides, equal medians: no effect, but the interval is wide."""
    spread = lambda r: 560.0 if r % 2 else 840.0
    _, a, _ = score(tmp_path / "a", records([((None, QUIET, "wake", NEW, "p50_ns"), 770.0)]))
    _, b, _ = score(tmp_path / "b", records([((None, QUIET, "wake", NEW + OLD, "p50_ns"), spread)]))
    assert a == b and a[FINAL] == "corrected"


@pytest.mark.parametrize("ci, limit, yes", [((0.96, 1.04), 0.05, True), ((0.95, 1.0), 0.05, False), ((1.0, 1.05), 0.05, False), ((0.90, 1.0), 0.10, False), ((1.0, 1.10), 0.10, False),
                                            ((0.9501, 1.0499), 0.05, True), ((0.94, 1.0), 0.05, False), ((1.0, 1.06), 0.05, False), ((1.0, 1050 / 1000 - 1e-15), 0.05, False)])
def test_an_interval_that_touches_the_limit_is_not_inside(ci, limit, yes):
    assert hv.inside(ci, limit) is yes


# ---- what a corrected claim gets ----
def test_a_corrected_claim_gets_both_figures_of_this_run_from_host_0(tmp_path):
    """Round 1 and round 2 have no win in the ordinary pass and are dropped, so no figure of that pass is asked for, and none of the echo."""
    change = [((None, ORDINARY, "wake", NEW, "p99_ns"), 2000.0), ((None, QUIET, "wake", NEW, "p99_ns"), 1000.0), (("host-0", QUIET, "wake", "smol-base", "p99_ns"), 3000.0), (("host-0", QUIET, "wake", NEW, "p99_ns"), 1100.0),
              ((None, QUIET, "wake", NEW, "p50_ns"), 600.0)]
    _, out, text = score(tmp_path, records(change))
    assert out[FINAL] == "corrected" and out[ROUND1] == out[ROUND2] == "dropped"
    figures = text.split("## This run's figures")[1]
    shipped, new = line(figures, "quiet", "wake", "as shipped"), line(figures, "quiet", "wake", "new")
    assert shipped.startswith("| quiet | wake | as shipped | 1.00 | 3.00 |") and new.startswith("| quiet | wake | new | 0.60 | 1.10 |")
    assert "| ordinary |" not in figures and "| quiet | echo64 |" not in figures


def test_two_groups_of_runs_can_be_seen(tmp_path):
    _, _, text = score(tmp_path, records([(("host-0", QUIET, "wake", NEW, "p99_ns"), lambda r: 600.0 if r % 2 else 1000.0)]))
    runs = [float(x) for x in line(text.split("## This run's figures")[1], "quiet", "wake", "new").strip("| ").split(" | ")[-1].split()]
    assert len(runs) == 60 and runs == sorted(runs) and runs[29] < 0.62 and runs[30] > 0.98


# ---- no result ----
@pytest.mark.parametrize("gone, named", [(dict(at="host-1"), "host-1"), (dict(label=QUIET), "quiet"), (dict(at="host-2", label=ORDINARY), "ordinary"), (dict(trial="smol-old-aa"), "smol-old-aa"),
                                         (dict(trial="smol-base", workload="wake", at="host-0", label=QUIET), "smol-base"), (dict(workload="echo64"), "echo64")])
def test_anything_missing_is_no_result(tmp_path, gone, named):
    code, out, text = score(tmp_path, without(records(), **gone))
    assert code == 1 and set(out) == ALL and set(out.values()) == {"no result"} and named in text and "0 good runs" in text
    assert "BETTER" not in text and "## Same and win" not in text   # no figure of a run that has to be done again


@pytest.mark.parametrize("left, code", [(24, 1), (25, 0)])
def test_a_trial_needs_25_good_runs(tmp_path, left, code):
    cell = dict(at="host-1", label=ORDINARY, trial="smol-new", workload="spawn")
    rows = [r for r in records() if r["rep"] <= left or any(r[k] != x for k, x in cell.items())]
    got, out, text = score(tmp_path, rows)
    assert got == code and set(out.values()) == {"no result" if code else "confirmed"} and ("24 good runs" in text) == bool(code)


# ---- records that are not those of one run ----
def edit(rows, change, **where):
    for r in rows:
        if all(r[k] == x for k, x in where.items()): r.update(change)
    return rows


@pytest.mark.parametrize("change, where, says", [
    (dict(commit="d" * 40), dict(at="host-1"), "commit"), (dict(bin_sha256="d" * 64), dict(trial="smol-new"), "binar"),
    (dict(settings=AWAY), dict(trial="smol-old"), "settings"), (dict(settings=SAME), dict(trial="smol-base"), "settings"),
    (dict(trial="smol-pin"), dict(trial="smol-new"), "smol-pin"), (dict(workload="timer1ms"), dict(workload="echo64"), "timer1ms"), (dict(label="aws-other"), dict(label=QUIET), "aws-other"),
    (dict(p50_ns=0), dict(rep=3), "p50_ns"), (dict(p99_ns="nan"), dict(rep=3), "p99_ns"), (dict(p50_ns=""), dict(rep=3), "p50_ns"), (dict(rep=4), dict(rep=3), "twice")])
def test_records_of_something_else_are_refused(tmp_path, change, where, says):
    with pytest.raises(SystemExit) as e: hv.report(save(tmp_path, edit(records(reps=6), change, **where)))
    assert says in str(e.value)


def test_two_launches_are_never_pooled(tmp_path):
    with pytest.raises(SystemExit) as e: hv.report(save(tmp_path, records(reps=6), run={"host-0": "run-1", "host-1": "run-1", "host-2": "run-2"}))
    assert "launch" in str(e.value)


def test_a_folder_of_another_host_is_refused(tmp_path):
    files = save(tmp_path, records(reps=6))
    with open(os.path.join(os.path.dirname(files[-1]), "env.txt"), "w") as f: f.write("run_id=run-1\nhost_index=0\n")
    with pytest.raises(SystemExit) as e: hv.report(files)
    assert "host-2" in str(e.value)


# ---- the command ----
def test_the_command_scores_a_full_run(tmp_path):
    files, out = save(tmp_path, records()), tmp_path / "report"
    go = lambda: subprocess.run([sys.executable, SCRIPT, *files, "--out", str(out)], capture_output=True, text=True, timeout=300)
    r = go()
    assert r.returncode == 0, r.stderr
    assert r.stdout.count("| confirmed |") == len(ALL) and (out / "HELPERS.md").read_text() == r.stdout


def test_the_same_records_give_the_same_text(tmp_path):
    files = save(tmp_path, records([((None, None, None, NEW, None), lambda r: 700 + 5 * (r % 4))]))
    assert hv.report(files) == hv.report(random.Random(1).sample(files, len(files)))


@pytest.mark.parametrize("args", [[], ["--out"], ["--trials", "x", "index.csv"]])
def test_a_wrong_call_ends_with_2(args):
    r = subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True, timeout=60)
    assert r.returncode == 2 and r.stdout == ""


# ---- through round2_all.sh, from the archives that the hosts sent ----
def collected(d, rows, **kw):
    """A run folder as `round2_launch.sh collect` leaves it: host-<i>/phase<n>.tgz and the number of hosts that were launched."""
    save(d / "made", rows, **kw)
    run = d / "run"; run.mkdir()
    for phase in sorted((d / "made" / "unpacked").glob("host-*/phase*")):
        host = run / phase.parent.name; host.mkdir(exist_ok=True)
        with tarfile.open(host / f"{phase.name}.tgz", "w:gz") as z: z.add(phase / "results", "results")
    (run / "hosts_launched").write_text("3\n")
    return run


def round2_all(run):
    return subprocess.run(["bash", "scripts/round2_all.sh", str(run)], cwd=ROOT, capture_output=True, text=True, timeout=300, env={**os.environ, "CONFIRM_LAUNCH": "no"})


def reports(run): return sorted(str(p.relative_to(run)) for p in run.glob("report*/**/*"))


def test_round2_all_scores_the_stage_with_this_scorer_alone(tmp_path):
    """No VERDICTS.md, RT2.md or report-aa of the other rt2 stages: they judge by another rule."""
    run = collected(tmp_path, records()); r = round2_all(run)
    assert r.returncode == 0, r.stderr
    assert reports(run) == ["report/HELPERS.md"]
    text = (run / "report" / "HELPERS.md").read_text()
    assert text.count("| confirmed |") == len(ALL) and text in r.stdout


def test_round2_all_ends_with_1_on_no_result_and_writes_it_down(tmp_path):
    run = collected(tmp_path, without(records(), trial="smol-old-aa", workload="wake", at="host-1", label=QUIET)); r = round2_all(run)
    assert r.returncode == 1 and reports(run) == ["report/HELPERS.md"]
    assert "NO RESULT: 1 of 90 cells" in (run / "report" / "HELPERS.md").read_text()


def test_round2_all_ends_with_1_on_refused_records(tmp_path):
    run = collected(tmp_path, records(reps=6), run={"host-0": "run-1", "host-1": "run-1", "host-2": "run-2"}); r = round2_all(run)
    assert r.returncode == 1 and "more than one launch" in r.stderr and reports(run) == []


def test_round2_all_gives_no_outcome_when_a_launched_host_sent_nothing(tmp_path):
    run = collected(tmp_path, without(records(reps=6), at="host-2")); r = round2_all(run)
    assert r.returncode == 1 and "error: host-2: launched" in r.stderr and reports(run) == []

"""Amendment A7 (docs/round3-registration.md), how the comparison is read: a noise floor from the same-run A/A twins, ties, and a
"hosts disagree" case across the hosts. The columns come only with --a7; without it the report is the frozen one."""
import json, os, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import H, SCRIPT, runs, write

# The twins are noisy (spread NOISY) and their bases are not, so the A/A ratio is near 1.000 and the twin's spread sets the floor.
NOISY = 0.5
TRIALS = """compio-base|b|compio|
compio-final|b|compio|X=1
compio-aa|b|compio|
smol-base|b|smol|
smol-aa|b|smol|
monoio-base|b|monoio|
# contrast: compio-final|compio-base
# contrast: compio-final|smol-base
# contrast: compio-base|smol-base
"""
AA_TRIALS = """compio-base|b|compio|
compio-aa|b|compio|
smol-base|b|smol|
smol-aa|b|smol|
# contrast: compio-aa|compio-base
# contrast: smol-aa|smol-base
"""


def csv_rows(final, compio_aa=1.0, noise=NOISY, smol_aa=1.0):
    """final: multiplier of compio-final against compio-base on this host. compio_aa, smol_aa: multipliers of the twins."""
    out = []
    spec = [("compio-base", 1.0, 0.01), ("compio-aa", compio_aa, noise), ("smol-base", 1.0, 0.01), ("smol-aa", smol_aa, noise),
            ("compio-final", final, 0.01), ("monoio-base", 1.0, 0.01)]
    for t, m, j in spec:
        xs = runs(m, 10, j)
        if t.endswith("-aa"): xs = xs[::-1]
        out += [["v1", "L", t, "r", "spawn", i, "", 1, x, 1, 1, "h", "c", "f"] for i, x in enumerate(xs)]
    return out


def run(tmp, finals, trials=TRIALS, compio_aa=(1.0, 1.0, 1.0), extra=("--a7",), name="main", smol_aa=(1.0, 1.0, 1.0)):
    fs = []
    for i, m in enumerate(finals):
        d = os.path.join(tmp, name, f"host-{i}"); os.makedirs(d, exist_ok=True)
        fs.append(write(d, "index.csv", csv_rows(m, compio_aa[i], smol_aa=smol_aa[i])))
    tf = os.path.join(tmp, name + ".trials"); open(tf, "w").write(trials)
    return subprocess.run([sys.executable, SCRIPT, *fs, "--trials", tf, "--workloads", "spawn", *extra], capture_output=True, text=True, cwd=tempfile.gettempdir())


def row(out, knob, base, host):
    """The cells of the table row of one pair on one host."""
    part = out.split(f"## host-{host}")[1].split("\n## host-")[0]
    hit = [l for l in part.splitlines() if l.startswith(f"| L | {knob} | {base} |")]
    assert len(hit) == 1, (knob, base, host, part)
    return [c.strip() for c in hit[0].strip("|").split("|")]


def test_a_difference_inside_the_floor_is_a_tie_and_no_win(tmp_path):
    o = run(str(tmp_path), (0.8, 0.8, 0.8)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-5] == "BETTER", c                       # the frozen verdict still says BETTER, on its own terms
        assert float(c[-4]) > 1.25, c                     # the floor from the compio twin is wider than the 1.25 gap
        assert c[-3] == "no" and c[-2] == "tie" and c[-1] == "tie", c


def test_a_difference_beyond_the_floor_on_all_hosts_is_ranked(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 0.3)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-5] == "BETTER" and c[-3] == "yes" and c[-2] == "-" and c[-1] == "ranked BETTER", c


def test_three_hosts_where_one_disagrees(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 1.0)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-1] == "hosts disagree", c
    # host-2 shows the pair as no difference and not as a win
    assert row(o.stdout, "compio-final", "compio-base", 2)[-3] == "no"


def test_hosts_that_are_neither_all_tied_nor_all_ranked_are_not_separated(tmp_path):
    o = run(str(tmp_path), (0.3, 1.0, 1.0)); assert o.returncode == 0, o.stderr
    assert row(o.stdout, "compio-final", "compio-base", 0)[-1] == "not separated"


def test_a_pair_across_groups_uses_the_larger_floor(tmp_path):
    # the smol twin is far noisier than the compio twin's: a pair of compio and smol is held to the larger of the two floors
    o = run(str(tmp_path), (0.8, 0.8, 0.8)); assert o.returncode == 0, o.stderr
    one = float(row(o.stdout, "compio-final", "compio-base", 0)[-4]); across = float(row(o.stdout, "compio-final", "smol-base", 0)[-4])
    assert across >= one, (across, one)


def test_the_aa_rows_themselves(tmp_path):
    o = run(str(tmp_path), (1.0, 1.0, 1.0), trials=AA_TRIALS, name="aa"); assert o.returncode == 0, o.stderr
    for h in range(3):
        for rt in ("compio", "smol"):
            c = row(o.stdout, f"{rt}-aa", f"{rt}-base", h)
            assert c[-2] == "A/A stable" and float(c[-4]) >= 1.0 and c[-3] == "-", c


def test_a_failed_aa_ranks_nothing_on_that_host(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 0.3), compio_aa=(1.0, 1.0, 3.0)); assert o.returncode == 0, o.stderr
    # that twin (3.0 times its base, spread 0.5) is not stable on host-2: the cell ranks no pair there, and so nowhere
    assert row(o.stdout, "compio-final", "compio-base", 2)[-2] == "no rank", o.stdout
    assert row(o.stdout, "compio-final", "compio-base", 0)[-1] == "no rank"
    a = run(str(tmp_path), (1.0, 1.0, 1.0), trials=AA_TRIALS, compio_aa=(1.0, 1.0, 3.0), name="aa")
    assert row(a.stdout, "compio-aa", "compio-base", 2)[-2] == "A/A failed", a.stdout
    assert row(a.stdout, "compio-aa", "compio-base", 0)[-2] == "A/A stable"


def test_a_failed_smol_twin_blocks_a_compio_pair_on_that_host(tmp_path):
    # the cell is (host, pass, workload): a smol-twin failure blocks a compio-group pair on that host too
    o = run(str(tmp_path), (0.3, 0.3, 0.3), smol_aa=(1.0, 1.0, 3.0)); assert o.returncode == 0, o.stderr
    c = row(o.stdout, "compio-final", "compio-base", 2)
    assert c[-2] == "no rank" and c[-4] == row(o.stdout, "compio-final", "compio-base", 0)[-4] and float(c[-4]) > 1, c
    assert row(o.stdout, "compio-final", "compio-base", 0)[-1] == "no rank"
    a = run(str(tmp_path), (1.0, 1.0, 1.0), trials=AA_TRIALS, smol_aa=(1.0, 1.0, 3.0), name="aa")
    assert a.returncode == 0, a.stderr
    assert row(a.stdout, "smol-aa", "smol-base", 2)[-2] == "A/A failed", a.stdout
    assert row(a.stdout, "compio-aa", "compio-base", 2)[-2] == "A/A stable"


def test_fewer_than_three_hosts_never_ranks(tmp_path):
    one = run(str(tmp_path), (0.3,), name="one"); two = run(str(tmp_path), (0.3, 0.3), name="two")
    assert one.returncode == 0 and two.returncode == 0, (one.stderr, two.stderr)
    for o in (one, two):
        lines = [l for l in o.stdout.splitlines() if l.startswith("| L |")]
        assert lines and all("ranked" not in l for l in lines), o.stdout
    assert row(two.stdout, "compio-final", "compio-base", 0)[-1] == "fewer than 3 hosts"
    one_row = [l for l in one.stdout.splitlines() if l.startswith("| L | compio-final | compio-base |")]
    assert len(one_row) == 1 and one_row[0].strip("|").split("|")[-1].strip() == "fewer than 3 hosts", one.stdout


def test_a_vanishing_aa_ratio_is_no_rank_not_an_error(tmp_path):
    # p99 values the parser accepts: the twin is 5e-324 and its base is 1e300, so the A/A ratio underflows to 0
    rows = []
    for t, x in (("compio-base", 1e300), ("compio-aa", 5e-324), ("smol-base", 1000.0), ("smol-aa", 1000.0),
                 ("compio-final", 1000.0), ("monoio-base", 1000.0)):
        rows += [["v1", "L", t, "r", "spawn", i, "", 1, x, 1, 1, "h", "c", "f"] for i in range(10)]
    fs = []
    for i in range(3):
        d = os.path.join(str(tmp_path), "z", f"host-{i}"); os.makedirs(d)
        fs.append(write(d, "index.csv", rows))
    tf = os.path.join(str(tmp_path), "z.trials"); open(tf, "w").write(TRIALS)
    o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", tf, "--workloads", "spawn", "--a7"], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    assert "ZeroDivisionError" not in (o.stderr + o.stdout)
    hit = [l for l in o.stdout.splitlines() if l.startswith("| L | compio-final | compio-base |")]
    assert len(hit) == 3 and all("no rank" in l for l in hit), o.stdout


def test_a_vanishing_pair_ratio_is_no_rank_not_an_error(tmp_path):
    # the twins match, so a floor exists; the pair itself is 5e-324 against 1e300 and must not divide by zero
    rows = []
    for t, x in (("compio-base", 1e300), ("compio-aa", 1e300), ("smol-base", 1000.0), ("smol-aa", 1000.0),
                 ("compio-final", 5e-324), ("monoio-base", 1000.0)):
        rows += [["v1", "L", t, "r", "spawn", i, "", 1, x, 1, 1, "h", "c", "f"] for i in range(10)]
    fs = []
    for i in range(3):
        d = os.path.join(str(tmp_path), "p", f"host-{i}"); os.makedirs(d)
        fs.append(write(d, "index.csv", rows))
    tf = os.path.join(str(tmp_path), "p.trials"); open(tf, "w").write(TRIALS)
    o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", tf, "--workloads", "spawn", "--a7"], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    hit = [l for l in o.stdout.splitlines() if l.startswith("| L | compio-final | compio-base |")]
    assert len(hit) == 3 and all("no rank" in l for l in hit), o.stdout


def test_a_missing_twin_gives_no_floor_and_no_rank(tmp_path):
    t = "\n".join(l for l in TRIALS.splitlines() if "-aa" not in l) + "\n"
    d = os.path.join(str(tmp_path), "m", "host-0"); os.makedirs(d)
    f = write(d, "index.csv", [r for r in csv_rows(0.3) if not r[2].endswith("-aa")]); open(str(tmp_path) + "/t", "w").write(t)
    o = subprocess.run([sys.executable, SCRIPT, f, "--trials", str(tmp_path) + "/t", "--workloads", "spawn", "--a7"], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    line = [l for l in o.stdout.splitlines() if l.startswith("| L | compio-final | compio-base |")][0]
    assert line.split("|")[-3].strip() == "no rank", line


def test_without_the_flag_the_report_is_the_frozen_one(tmp_path):
    a = run(str(tmp_path), (0.8, 0.8, 0.8), extra=()); b = run(str(tmp_path), (0.8, 0.8, 0.8))
    assert a.returncode == 0 and "floor" not in a.stdout and "hosts disagree" not in a.stdout
    assert all(l.count("|") == 10 for l in a.stdout.splitlines() if l.startswith("| L |")), a.stdout
    assert b.stdout.count("floor") > 0


# ---- A22: the same columns with --a22, floors from the twins of tokio and rt2 ----
def a22_run(tmp, twin_spread, trials=("rt2-park|rt2-base", "rt2-base|smol-base"), drop=()):
    """Three hosts, rt2-park at 0.8 of every other trial. twin_spread: {runtime: spread of its twin}."""
    fs, names = [], [t for t in ("tokio-base", "tokio-aa", "smol-base", "rt2-base", "rt2-aa", "rt2-park") if t not in drop]
    for i in range(3):
        d = os.path.join(tmp, "a22", f"host-{i}"); os.makedirs(d, exist_ok=True)
        rows = []
        for t in names:
            xs = runs(0.8 if t == "rt2-park" else 1.0, 10, twin_spread[t[:-3]] if t.endswith("-aa") else 0.01)
            rows += [["v1", "L", t, "r", "spawn", k, "", 1, x, 1, 1, "h", "c", "f"] for k, x in enumerate(xs[::-1] if t.endswith("-aa") else xs)]
        fs.append(write(d, "index.csv", rows))
    tf = os.path.join(tmp, "a22.trials")
    with open(tf, "w") as f: f.write("".join(f"{t}|b|{t.split('-')[0]}|\n" for t in ("tokio-base", "smol-base", "rt2-base", "rt2-park")) + "".join(f"# contrast: {c}\n" for c in trials))
    o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", tf, "--workloads", "spawn", "--a22"], capture_output=True, text=True, cwd=tempfile.gettempdir())
    assert o.returncode == 0, o.stderr
    return o.stdout


def test_a22_holds_every_pair_to_the_larger_of_the_two_twins(tmp_path):
    """A22 point 5: one floor for a host, pass and workload. The pair of rt2 with itself is no exception."""
    for noisy, calm in (("tokio", "rt2"), ("rt2", "tokio")):
        o = a22_run(str(tmp_path), {noisy: 0.5, calm: 0.01})
        for h in range(3):
            own, other = row(o, "rt2-park", "rt2-base", h), row(o, "rt2-base", "smol-base", h)
            assert own[-4] == other[-4] and float(own[-4]) > 1.25, (noisy, own, other)
            assert own[-5] == "BETTER" and own[-2] == "tie" and own[-1] == "tie", (noisy, own)
    own = row(a22_run(str(tmp_path), {"tokio": 0.01, "rt2": 0.01}), "rt2-park", "rt2-base", 0)
    assert own[-1] == "ranked BETTER", own


def test_a22_ranks_nothing_without_both_twins(tmp_path):
    for gone in ("tokio-aa", "rt2-aa"):
        o = a22_run(str(tmp_path), {"tokio": 0.01, "rt2": 0.01}, drop=(gone,))
        assert row(o, "rt2-park", "rt2-base", 0)[-2:] == ["no rank", "no rank"], (gone, o)


def test_a22_says_in_the_report_which_floor_it_used(tmp_path):
    assert "larger one of the two A/A twins, tokio and rt2" in a22_run(str(tmp_path), {"tokio": 0.01, "rt2": 0.01})


# ---- A22 point 3: a tick-to-order trial whose exchange was late has no result, so none of its pairs has a verdict there ----
TABLE = os.path.join(os.path.dirname(SCRIPT), "rt2_table.py")
A22_TRIALS = ("tokio-base", "tokio-aa", "smol-base", "rt2-base", "rt2-aa", "rt2-park", "rt2-park-noahead")
MAIN, AA = ("rt2-park|rt2-base", "rt2-park|smol-base", "rt2-park-noahead|smol-base"), ("tokio-aa|tokio-base", "rt2-aa|rt2-base")


def late_run(tmp, lag, pairs=MAIN, wls=("t2o-steady",), script=SCRIPT):
    """What the script prints for three hosts, rt2-park and rt2-park-noahead at 0.8 of every other trial, all beyond the floor, with the raw file of each run beside the index.
    lag: {(host, trial): p99 lateness in ns, a list of one per run, or None for a raw file without it}; 900 ns where it says nothing. A key may end in a workload."""
    fs = []
    for i in range(3):
        d = os.path.join(str(tmp), f"host-{i}"); rows = []
        for t in A22_TRIALS:
            for w in wls:
                ns = lag.get((i, t, w), lag.get((i, t), 900)); ns = ns if isinstance(ns, list) else [ns] * 10
                os.makedirs(os.path.join(d, "L", t, w), exist_ok=True)
                for k, x in enumerate(runs(0.8 if t.startswith("rt2-park") else 1.0)):
                    at = f"L/{t}/{w}/rep{k}.json"
                    with open(os.path.join(d, at), "w") as f: json.dump({"count": 14000} | ({} if ns[k] is None else {"t2o_send_lag_p99_ns": ns[k]}), f)
                    rows.append(["v1", "L", t, "r", w, k, "", 1, x, 1, 14000, "h", "c", "results/r/" + at, 10])
        fs.append(write(d, "index.csv", rows, H + ["measure_s"]))
    tf = os.path.join(str(tmp), "late.trials")
    with open(tf, "w") as f: f.write("".join(f"{t}|b|{t.split('-')[0]}|\n# awake: {t}|never\n" for t in A22_TRIALS) + "".join(f"# contrast: {c}\n" for c in pairs))
    more = ["--workloads", " ".join(wls), "--a22"] if script == SCRIPT else []
    o = subprocess.run([sys.executable, script, *fs, "--trials", tf, *more], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    return o.stdout


def test_a_pair_with_a_late_trial_on_one_host_has_no_verdict_there_and_is_not_ranked(tmp_path):
    good = late_run(tmp_path, {})
    for h in range(3): assert row(good, "rt2-park", "smol-base", h)[-1] == "ranked BETTER", good
    for t, pair in (("smol-base", ("rt2-park", "smol-base")), ("rt2-park", ("rt2-park", "rt2-base"))):   # late on either side of the pair
        o = late_run(tmp_path, {(1, t): 12000})
        c = row(o, *pair, 1)
        assert c[4:9] == ["10/10", "-", "-", "-", f"NO RESULT: {t}, ticks sent late"] and c[-3:] == ["-", "no rank", "no rank"], c
        for h in (0, 2):
            c = row(o, *pair, h); assert c[:-1] == row(good, *pair, h)[:-1] and c[-1] == "no rank", c


def test_a_late_trial_does_not_change_the_row_of_another_pair(tmp_path):
    """A22 point 5: Holm goes over all pairs, so a pair without a result does not make it easier for the others."""
    good, o = late_run(tmp_path, {}), late_run(tmp_path, {(1, "smol-base"): 12000})
    for h in range(3): assert row(o, "rt2-park", "rt2-base", h) == row(good, "rt2-park", "rt2-base", h)


def test_exactly_10_us_is_not_late_and_the_median_over_the_runs_decides(tmp_path):
    good = late_run(tmp_path, {})
    for ns in (9999, 10000, [10000] * 9 + [90000], [9000] * 6 + [90000] * 4, [9999] * 5 + [10001] * 5):
        assert late_run(tmp_path, {(1, "smol-base"): ns}) == good, ns
    for ns in (10001, [9000] * 4 + [10001] * 6):
        assert row(late_run(tmp_path, {(1, "smol-base"): ns}), "rt2-park", "smol-base", 1)[8].startswith("NO RESULT"), ns


def test_a_run_without_its_lateness_leaves_the_trial_without_a_result(tmp_path):
    c = row(late_run(tmp_path, {(1, "smol-base"): [900] * 9 + [None]}), "rt2-park", "smol-base", 1)
    assert c[8] == "NO RESULT: smol-base, lateness not recorded" and c[-1] == "no rank", c


def test_a_late_twin_or_its_base_gives_no_floor_so_nothing_is_ranked_on_that_host(tmp_path):
    for t in ("tokio-aa", "tokio-base"):
        o = late_run(tmp_path, {(1, t): 12000})
        for pair in (("rt2-park", "rt2-base"), ("rt2-park", "smol-base")):
            c = row(o, *pair, 1); assert c[8] == "BETTER" and c[-4:] == ["-", "-", "no rank", "no rank"], c
            assert row(o, *pair, 0)[-1] == "no rank"
        o = late_run(tmp_path, {(1, t): 12000}, AA)
        c = row(o, "tokio-aa", "tokio-base", 1); assert c[8] == f"NO RESULT: {t}, ticks sent late" and c[-4:] == ["-", "-", "no floor", "no rank"], c
        assert row(o, "tokio-aa", "tokio-base", 0)[-2:] == ["A/A stable", "no rank"] and row(o, "rt2-aa", "rt2-base", 1)[-1] == "A/A stable", o


def test_both_reports_name_the_same_trials_without_a_result(tmp_path):
    """Per host and workload: late in the burst says nothing about the steady ticks."""
    wls, lag = ("t2o-burst", "t2o-steady"), {(1, "smol-base", "t2o-burst"): 12000, (2, "smol-base", "t2o-steady"): 10000}
    got = []
    for text in (late_run(tmp_path, lag, wls=wls), late_run(tmp_path, lag, wls=wls, script=TABLE)):
        host = wl = ""; bad = set()
        for l in text.splitlines():
            if l.startswith("## "): host, _, wl = (l[3:] + ", , ").split(", ")[:3]
            elif l.startswith("| ") and "NO RESULT" in l: bad.add((host, wl or l.split(" | ")[3], "smol-base" in l))
        got.append(bad)
    assert got == [{("host-1", "t2o-burst", True)}] * 2, got


def test_the_latency_stage_ignores_the_lateness(tmp_path):
    good = late_run(tmp_path, {}, wls=("echo64",))
    assert "ranked BETTER" in good and "NO RESULT" not in good and "point 3" not in good
    for ns in (12000, None): assert late_run(tmp_path, {(1, t): ns for t in A22_TRIALS}, wls=("echo64",)) == good


def drop(index, trial, left, workload=""):
    """Take the rows of a trial out of an index.csv but for the first few, in one workload or in all."""
    with open(index) as f: head, *body = f.readlines()
    mine = [l for l in body if l.split(",")[2] == trial and workload in l.split(",")[4]]
    with open(index, "w") as f: f.writelines([head, *(l for l in body if l not in mine[left:])])


def test_a_noise_floor_from_fewer_runs_is_named(tmp_path):
    """No pair of the trials file has the twin, and the reading of every pair rests on it."""
    o = run(str(tmp_path), (0.3, 0.3, 0.3)); assert o.returncode == 0 and "WARNING" not in o.stdout, o.stderr
    drop(tmp_path / "main" / "host-1" / "index.csv", "compio-aa", 6)
    fs = [str(tmp_path / "main" / f"host-{i}" / "index.csv") for i in range(3)]
    o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", str(tmp_path / "main.trials"), "--workloads", "spawn", "--a7"], capture_output=True, text=True).stdout
    assert [l.split(". ")[1] for l in o.splitlines() if l.startswith("WARNING: L: ")] == ["spawn: compio-aa 6"], o


def test_the_table_of_all_trials_names_the_cells_with_fewer_runs(tmp_path):
    whole = late_run(tmp_path, {}, script=TABLE); assert "WARNING" not in whole
    drop(tmp_path / "host-1" / "index.csv", "smol-base", 6); drop(tmp_path / "host-1" / "index.csv", "rt2-park", 0)
    fs = [str(tmp_path / f"host-{i}" / "index.csv") for i in range(3)]
    o = subprocess.run([sys.executable, TABLE, *fs, "--trials", str(tmp_path / "late.trials")], capture_output=True, text=True); assert o.returncode == 0, o.stderr
    zero, one, two = o.stdout.split("## host-")[1:]; (line,) = [l for l in one.splitlines() if "WARNING" in l]
    assert "WARNING" not in zero + two and line.startswith("WARNING: fewer runs than the fullest row, which has 10. t2o-steady: smol-base 6, rt2-park 0."), o.stdout
    rows = lambda text: [l for l in text.splitlines() if l.startswith("| ") and "smol-base" not in l and "| rt2-park |" not in l]
    assert rows(o.stdout) == rows(whole)


def test_a_trial_that_a_line_keeps_out_of_a_workload_is_not_missing_there(tmp_path):
    late_run(tmp_path, {}, wls=("t2o-steady", "echo64"), script=TABLE)
    fs = [str(tmp_path / f"host-{i}" / "index.csv") for i in range(3)]
    for f in fs: drop(f, "rt2-park", 0, "t2o-steady")
    warned = lambda: subprocess.run([sys.executable, TABLE, *fs, "--trials", str(tmp_path / "late.trials")], capture_output=True, text=True, check=True).stdout.count("t2o-steady: rt2-park 0.")
    assert warned() == 3
    with open(tmp_path / "late.trials", "a") as f: f.write("# only: rt2-park|echo64\n")
    assert warned() == 0


def test_an_earlier_round_prints_the_same_bytes_as_before_the_lateness_rule(tmp_path):
    """The two files are what the script printed at 61905440, before it knew the rule. The runs here carry a late field all the same."""
    tmp = str(tmp_path / "comparison")   # the title comes from the folder of the trials file
    for name, extra in (("a7", ("--a7",)), ("plain", ())):
        run(tmp, (0.3, 0.8, 1.0), extra=extra, name=name)   # writes the index files
        fs = [os.path.join(tmp, name, f"host-{i}", "index.csv") for i in range(3)]
        for i, f in enumerate(fs):
            rows = [r[:-1] + [f"results/r/L/{r[2]}/spawn/rep{r[5]}.json"] for r in csv_rows((0.3, 0.8, 1.0)[i])]; write(os.path.dirname(f), "index.csv", rows)
            for r in rows:
                at = os.path.join(os.path.dirname(f), *r[-1].split("/")[-4:]); os.makedirs(os.path.dirname(at), exist_ok=True)
                with open(at, "w") as fh: json.dump({"t2o_send_lag_p99_ns": 90000}, fh)
        o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", os.path.join(tmp, name + ".trials"), "--workloads", "spawn", *extra], capture_output=True, text=True)
        with open(os.path.join(os.path.dirname(__file__), "fixtures", "round2_verdict", f"before_lateness_{name}.md")) as fh: assert o.stdout == fh.read(), name

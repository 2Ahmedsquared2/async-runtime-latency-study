"""Tests for the pre-registered round-2 confirmatory verdict (docs/round2-preregistration.md)."""
import os, sys, math, subprocess, csv, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import round2_verdict as v
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SCRIPT = os.path.join(ROOT, "scripts", "round2_verdict.py")

T = ["tokio-base|b|tokio-knob|", "tokio-mimalloc|b|tokio-knob|", "smol-base|b|smol|", "smol-mimalloc|b|smol|",
     "# NOT RUN (x): nic-busypoll|b|tokio-knob|X=1", "monoio-base|b|monoio-knob|"]
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def runs(m, n=10, jitter=0.01):
    return [1000.0 * m * (1 + jitter * ((i * 7) % 10 - 4.5) / 4.5) for i in range(n)]


def cli(csvs, tf, *extra):
    return subprocess.run(["python3", SCRIPT, *csvs, "--trials", tf, "--workloads", "spawn", *extra], capture_output=True, text=True, cwd=tempfile.gettempdir())


def write(d, name, rows, header=H):
    with open(d + "/" + name, "w", newline="") as h:
        w = csv.writer(h); w.writerow(header); w.writerows(rows)
    return d + "/" + name


def rows(lb="L", commit="c", fl="f", ts=(("a-base", 1.0), ("x", 0.7))):
    return [["v1", lb, t, "r", "spawn", r, "", 1, x, 1, 1, "h", commit, fl] for t, m in ts for r, x in enumerate(runs(m))]


FAM = {("L", "k1", "spawn"): (runs(0.7), runs(1.0)), ("L", "k2", "spawn"): (runs(1.3), runs(1.0)),
       ("L", "k3", "spawn"): (runs(1.0), runs(1.0)), ("L", "k4", "spawn"): (runs(0.97), runs(1.0)),
       ("L", "k5", "spawn"): (runs(0.5, 3), runs(1.0, 3))}


def test_holm_worked_example_is_monotone_and_capped():
    # Holm: classic worked example, adjusted p is monotone and capped at 1
    adj = v.holm([0.01, 0.04, 0.03, 0.005])
    assert [round(x, 6) for x in adj] == [0.03, 0.06, 0.06, 0.02], adj
    assert v.holm([0.9, 0.8]) == [1.0, 1.0], v.holm([0.9, 0.8])


def test_contrasts_use_own_runtime_base():
    # Own-runtime base: nic-busypoll (tokio-knob) compares against tokio-base, not a global baseline
    pairs, notrun = v.contrasts(T)
    assert ("tokio-mimalloc", "tokio-base") in pairs and ("smol-mimalloc", "smol-base") in pairs, pairs
    assert ("nic-busypoll", "tokio-base") in notrun and len(pairs) == 2, (pairs, notrun)


def test_verdict_classes():
    # 1) clear 30% p99 improvement -> BETTER; 2) 30% worse -> WORSE; 3) identical -> NO PRACTICAL DIFFERENCE
    # 4) 3% shift: significant but inside the 10% margin -> never BETTER
    # 5) too few runs -> INSUFFICIENT
    res = {r["key"]: r for r in v.verdicts(FAM, seed=1)}
    assert res[("L", "k1", "spawn")]["verdict"] == "BETTER", res[("L", "k1", "spawn")]
    assert res[("L", "k2", "spawn")]["verdict"] == "WORSE"
    assert res[("L", "k3", "spawn")]["verdict"] == "NO PRACTICAL DIFFERENCE", res[("L", "k3", "spawn")]
    assert res[("L", "k4", "spawn")]["verdict"] == "NO PRACTICAL DIFFERENCE", res[("L", "k4", "spawn")]
    assert res[("L", "k5", "spawn")]["verdict"] == "INSUFFICIENT DATA"
    # family size = contrasts with enough data (k5 excluded), Holm applied over it
    assert all(r["m"] == 4 for r in res.values() if r["verdict"] != "INSUFFICIENT DATA")
    assert abs(res[("L", "k1", "spawn")]["ratio"] - 0.7) < 0.02


def test_noisy_gain_is_inconclusive():
    # Noisy 30% gain on n=10 with huge spread -> INCONCLUSIVE, not BETTER
    noisy = {("L", "n", "spawn"): ([1000 * x for x in (0.2, 1.6, 0.3, 1.5, 0.4, 1.4, 0.2, 1.3, 0.3, 0.9)], runs(1.0))}
    assert v.verdicts(noisy, seed=1)[0]["verdict"] == "INCONCLUSIVE", v.verdicts(noisy, seed=1)


def test_verdicts_are_deterministic():
    assert v.verdicts(FAM, seed=1) == v.verdicts(FAM, seed=1)


def test_cli_end_to_end_not_run_rows_placeholder_and_labels_not_pooled(tmp_path):
    # CLI end to end: NOT RUN rows, placeholder note when empty, labels never pooled
    d = str(tmp_path); tf = d + "/trials"; open(tf, "w").write("\n".join(T) + "\n")
    with open(d + "/i.csv", "w", newline="") as h:
        w = csv.writer(h); w.writerow(H)
        for lb in ("aws-pinned", "aws-unpinned"):
            for t, m in (("tokio-base", 1.0), ("tokio-mimalloc", 0.7)):
                for r, x in enumerate(runs(m)): w.writerow(["v1", lb, t, "tokio-knob", "spawn", r, "", 1, x, 1, 200000, "h", "c", "f"])
    o = subprocess.run(["python3", SCRIPT, d + "/i.csv", "--trials", tf, "--workloads", "spawn"], capture_output=True, text=True, cwd=tempfile.gettempdir())
    assert o.returncode == 0, o.stderr
    out = o.stdout
    assert "| aws-pinned | tokio-mimalloc | tokio-base | spawn |" in out and "BETTER" in out, out
    assert "| aws-unpinned | tokio-mimalloc | tokio-base | spawn |" in out, out
    assert "nic-busypoll" in out and "NOT RUN" in out, out
    assert "| aws-pinned | smol-mimalloc | smol-base | spawn | 0/0 | - | - | - | NOT RUN |" in out, out
    e = subprocess.run(["python3", SCRIPT, "--trials", tf], capture_output=True, text=True, cwd=tempfile.gettempdir()).stdout
    assert "PLACEHOLDER" in e, e


def test_missing_or_duplicate_base_for_active_knob_exits_nonzero(tmp_path):
    # Missing base / duplicate base for an active knob -> exit non-zero (Data Science #2)
    d = str(tmp_path)
    p2, _ = v.contrasts(["a-base|b|ra|", "x|b|ra|", "b-base|b|rb|", "x|b|rb|"])
    assert ("x", "a-base") in p2 and ("x", "b-base") in p2, p2
    for bad_t in ("a-base|b|ra|\nx|b|ra|\ny|b|rc|\n", "a-base|b|ra|\na2-base|b|ra|\nx|b|ra|\n"):
        tf2 = d + "/t2"; open(tf2, "w").write(bad_t)
        o = cli([], tf2); assert o.returncode != 0 and "base" in o.stderr, (bad_t, o.returncode, o.stderr)


def test_bad_p99_or_missing_column_exits_with_file_and_line(tmp_path):
    # Bad p99 (0, blank, non-numeric) or missing column -> exit with file:line (Data Science #3)
    d = str(tmp_path)
    tf3 = d + "/t3"; open(tf3, "w").write("a-base|b|ra|\nx|b|ra|\n")
    for badv in ("0", "", "abc", "-5"):
        f = write(d, "b.csv", rows() + [["v1", "L", "x", "r", "spawn", 99, "", 1, badv, 1, 1, "h", "c", "f"]])
        o = cli([f], tf3); assert o.returncode != 0 and "b.csv:22" in o.stderr and "Traceback" not in o.stderr, (badv, o.stderr)
    f = write(d, "m.csv", [r[:8] + r[9:] for r in rows()], [c for c in H if c != "p99_ns"])
    o = cli([f], tf3); assert o.returncode != 0 and "p99_ns" in o.stderr and "Traceback" not in o.stderr, o.stderr


def test_dedupe_key_and_mixed_commits(tmp_path):
    # Dedupe key = (label, trial, workload, rep) (Data Science #1)
    d = str(tmp_path)
    tf3 = d + "/t3"; open(tf3, "w").write("a-base|b|ra|\nx|b|ra|\n")
    f1 = write(d, "d1.csv", rows(fl="f1")); f2 = write(d, "d2.csv", rows(fl="f1"))
    o = cli([f1, f2], tf3); assert o.returncode == 0 and "| 10/10 |" in o.stdout, o.stdout + o.stderr  # exact duplicates dropped
    f2 = write(d, "d2.csv", rows(fl="f2")); o = cli([f1, f2], tf3)
    assert o.returncode != 0 and "duplicate" in o.stderr, o.stderr  # same key, different file -> conflict
    f2 = write(d, "d2.csv", rows(commit="c2", ts=(("a-base", 1.0),)) [:0] + [["v1", "L", "a-base", "r", "spawn", 50, "", 1, 1000, 1, 1, "h", "c2", "f1"]])
    o = cli([f1, f2], tf3); assert o.returncode != 0 and "commit" in o.stderr, o.stderr
    assert cli([f1, f2, "--allow-mixed-commits"], tf3).returncode == 0


def test_zero_run_arm_is_not_run_and_missing_label_warns(tmp_path):
    # Zero-run knob arm -> NOT RUN; expected label with no rows -> all cells + warning (Data Science #4, #6)
    d = str(tmp_path)
    tf3 = d + "/t3"; open(tf3, "w").write("a-base|b|ra|\nx|b|ra|\n")
    f = write(d, "z.csv", rows(ts=(("a-base", 1.0),)))
    o = cli([f], tf3, "--labels", "L aws-pinned"); assert o.returncode == 0, o.stderr
    assert "| L | x | a-base | spawn | 0/10 |" in o.stdout and "NOT RUN" in o.stdout, o.stdout
    assert "| aws-pinned | x | a-base | spawn |" in o.stdout and "aws-pinned" in o.stderr, o.stderr


def test_real_trials_file_knobs():
    # Real trials file: 8 active knobs on own base (incl. the four io_uring setup knobs), 2 NOT RUN
    act, nr = v.contrasts(open(os.path.join(ROOT, "configs/round2/trials")).read().splitlines())
    assert sorted(act) == [("compio-sqpoll", "compio-base"), ("monoio-coop-taskrun", "monoio-base"), ("monoio-defer-taskrun", "monoio-base"),
        ("monoio-legacy", "monoio-base"), ("monoio-sqpoll", "monoio-base"), ("smol-mimalloc", "smol-base"), ("tokio-mimalloc", "tokio-base"), ("uring-regbuf", "uring-base")], act
    assert sorted(nr) == [("monoio-timer-fix", "monoio-base"), ("nic-busypoll", "tokio-base")], nr


def test_holm_m_per_label():
    # Holm m per label: two labels with different testable counts
    fm = {("A", "k1", "w"): (runs(0.7), runs(1.0)), ("A", "k2", "w"): (runs(0.7), runs(1.0)), ("B", "k1", "w"): (runs(0.7), runs(1.0))}
    assert {r["key"][0]: r["m"] for r in v.verdicts(fm, seed=1)} == {"A": 2, "B": 1}


def test_effect_scale_exact_p_and_insufficient_power():
    # Math review: effect on one scale; exact p; INSUFFICIENT POWER at small n
    assert abs(v._eff([100]*5+[400]*5, [100]*10) - 2.0) < 1e-9
    assert abs(v.min_p(10, 10) - 2/184756) < 1e-15
    pw = {r["key"]: r for r in v.verdicts({("P", "s", "spawn"): (runs(0.5, 5), runs(1.0, 5)), ("P", "t", "spawn"): (runs(0.5), runs(1.0)),
          **{("P", f"x{i}", "spawn"): (runs(1.0), runs(1.0)) for i in range(10)}}, seed=1)}
    assert pw[("P", "s", "spawn")]["verdict"] == "INSUFFICIENT POWER", pw[("P", "s", "spawn")]
    assert pw[("P", "t", "spawn")]["verdict"] == "BETTER" and pw[("P", "t", "spawn")]["m"] == 11


def test_flag_before_csv_reads_csv_and_bad_option_exits(tmp_path):
    # Data Science fix A: flag before CSV still reads the CSV; unknown option and no CSV exit
    f = os.path.join(str(tmp_path), "a.csv")
    with open(f, "w", newline="") as h:
        w = csv.writer(h); w.writerow(["label", "trial", "workload", "rep", "p99_ns", "commit"])
        for i, x in enumerate(runs(1.0)): w.writerow(["L", "tokio-base", "spawn", i, x, "c"]); w.writerow(["L", "tokio-mimalloc", "spawn", i, x, "c"])
    o = subprocess.run([sys.executable, SCRIPT, "--allow-mixed-commits", f], capture_output=True, text=True, cwd=ROOT)
    assert o.returncode == 0 and "| L | tokio-mimalloc |" in o.stdout, o.stdout[-500:]
    assert subprocess.run([sys.executable, SCRIPT, "--bogus", f], capture_output=True, cwd=ROOT).returncode != 0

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


PLAIN = "a-base|b|ra|\na-all|b|ra|X=1;Y=1\na-all-no-x|b|ra|Y=1\nb-base|b|rb|\nb-all|b|rb|Z=1\n"
LINKS = "# contrast: a-all|a-base\n# contrast: a-all-no-x|a-all\n# contrast: a-all|b-all\n"
MEANS = (("a-base", 1.0), ("a-all", 0.7), ("a-all-no-x", 1.0), ("b-base", 1.0), ("b-all", 1.0))


def made_up(d, hosts, trials, rnd="round3"):
    """A made-up run of `hosts` hosts and a trials file in configs/<rnd>; returns what the script prints."""
    os.makedirs(f"{d}/{rnd}", exist_ok=True); tf = f"{d}/{rnd}/trials"; open(tf, "w").write(trials); fs = []
    for i in range(hosts):
        h = f"{d}/run/host-{i}" if hosts > 1 else d
        os.makedirs(h, exist_ok=True); fs.append(write(h, "index.csv", rows(ts=MEANS)))
    return cli(fs, tf)


def cells(out): return [tuple(x.strip() for x in l.strip("|").split("|")) for l in out.splitlines() if l.startswith("| L |")]


def test_explicit_contrasts_are_the_only_tests(tmp_path):
    # "# contrast: A|B" lines: exactly those pairs, A against B, also across runtimes; b-all against b-base is not tested
    o = made_up(str(tmp_path), 1, PLAIN + LINKS); assert o.returncode == 0, o.stderr
    got = {(c[1], c[2]): c for c in cells(o.stdout)}
    assert {k: c[-1] for k, c in got.items()} == {("a-all", "a-base"): "BETTER", ("a-all-no-x", "a-all"): "WORSE", ("a-all", "b-all"): "BETTER"}, o.stdout
    assert all(c[7].endswith("(3)") for c in got.values()), o.stdout                          # Holm over the three contrasts of the label
    assert "explicit contrasts from the trials file" in o.stdout and "its own runtime base" not in o.stdout, o.stdout
    assert o.stdout.startswith("# Round-3 verdicts") and "pre-registered" not in o.stdout, o.stdout


def test_explicit_contrasts_per_host(tmp_path):
    o = made_up(str(tmp_path), 2, PLAIN + LINKS); assert o.returncode == 0, o.stderr
    head, *hosts = o.stdout.split("\n## host-"); assert len(hosts) == 2 and all(len(cells(h)) == 3 for h in hosts), o.stdout
    assert head.startswith("# Round-3 verdicts per host: 2 hosts, exploratory\n") and "xplicit contrasts from the trials file" in head, head


def test_explicit_contrasts_take_the_round_from_the_folder(tmp_path):
    for rnd, title in (("round4", "# Round-4 verdicts"), ("comparison", "# Comparison verdicts")):
        o = made_up(str(tmp_path), 1, PLAIN + LINKS, rnd); assert o.stdout.startswith(title), o.stdout + o.stderr


def test_explicit_contrasts_do_not_need_one_base_per_runtime(tmp_path):
    o = made_up(str(tmp_path), 1, "a-base|b|ra|\na2-base|b|ra|\na-all|b|ra|X=1\n# contrast: a-all|a-base\n")
    assert o.returncode == 0 and len(cells(o.stdout)) == 1, o.stdout + o.stderr


def test_broken_explicit_contrast_is_an_error(tmp_path):
    for bad, why in (("# contrast: a-all|nope", "nope"), ("# NOT RUN (x): a-off|b|ra|X=2\n# contrast: a-off|a-base", "a-off"),
                     ("# contrast: a-all", "a-all"), ("# contrast:a-all|a-base", "contrast:"), ("# contrast: a-all|a-base|b-all", "b-all"),
                     ("# contrast: a-all|a-all", "itself"), ("# contrast: a-all|a-base\n# contrast: a-all|a-base", "twice")):
        o = made_up(str(tmp_path), 1, PLAIN + bad + "\n")
        assert o.returncode != 0 and why in o.stderr and "Traceback" not in o.stderr, (bad, o.stdout, o.stderr)


def test_without_contrast_lines_the_report_is_the_same_bytes_as_before(tmp_path):
    # The fixture is what the script printed at d8766f4, before it knew contrast lines
    d = os.path.join(ROOT, "tests", "fixtures", "round2_verdict")
    for hosts in (1, 2):
        o = made_up(str(tmp_path / str(hosts)), hosts, PLAIN, "round2"); assert o.returncode == 0, o.stderr
        with open(f"{d}/no_contrasts_{hosts}_host.md") as fh: assert o.stdout == fh.read()


def test_every_round_has_its_own_title_without_contrast_lines_too(tmp_path):
    import round2_analysis as an
    for rnd, title in (("round1", "Round-1"), ("round2", "Round-2"), ("round3", "Round-3"), ("round4", "Round-4"), ("comparison", "Comparison"), ("other", "Round-2")):
        o = made_up(str(tmp_path / rnd / "2"), 2, PLAIN, rnd); assert o.stdout.startswith(f"# {title} verdicts per host: 2 hosts, exploratory\n"), o.stdout + o.stderr
        o = made_up(str(tmp_path / rnd / "1"), 1, PLAIN, rnd).stdout.splitlines()[0]
        # One host: rounds 1 and 2 print the frozen heading; a later round is not what was pre-registered there
        assert o == (f"# {title} verdicts" if title[-1] not in "12" else "# Round-2 confirmatory verdicts (pre-registered: docs/round2-preregistration.md)"), o
        assert an.round_name(f"configs/{rnd}/trials") == title


def short_run(tmp, short, trials=PLAIN, wls="spawn", hosts=1):
    """What the script prints for hosts with 10 runs of every trial in spawn. short: {(host, trial): the runs that are left of it, the fastest ones}."""
    fs = []; os.makedirs(tmp / "round3", exist_ok=True); tf = tmp / "round3" / "trials"; tf.write_text(trials)
    for i in range(hosts):
        d = tmp / "run" / f"host-{i}"; os.makedirs(d, exist_ok=True); by = {}
        for r in sorted(rows(ts=MEANS), key=lambda r: r[8]): by.setdefault(r[2], []).append(r)
        fs.append(write(str(d), "index.csv", [r for t, rs in by.items() for r in rs[:short.get((i, t), 10)]]))
    o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", str(tf), "--workloads", wls], capture_output=True, text=True); assert o.returncode == 0, o.stderr
    return o.stdout


def warned(text): return [l for l in text.splitlines() if "WARNING:" in l]


def unknown(text): return [l for l in text.splitlines() if l.startswith("Not checked")]


def test_cells_with_fewer_runs_than_the_others_are_named_over_the_table(tmp_path):
    o = short_run(tmp_path, {(0, "a-all"): 6, (0, "b-all"): 0}, wls="spawn wake"); (line,), (other,) = warned(o), unknown(o)
    assert line.startswith("WARNING: L: fewer runs than the fullest cell, which has 10. spawn: a-all 6, b-all 0. ") and line.endswith("Holm is over 2 of 6 pairs."), line
    assert other.startswith("Not checked, whether runs of L are missing: no host has one of wake: every trial. ") and "Holm" not in other, other
    at = o.split("\n").index; assert at(line) + 2 == at(other) == at(next(l for l in o.split("\n") if l.startswith("| label |"))) - 2, o
    line, = warned(short_run(tmp_path, {(0, "a-all"): 9})); assert ". spawn: a-all 9. " in line and "Holm" not in line, line


def test_a_warning_changes_no_row_of_the_report(tmp_path):
    # The fixture is what the script printed for these runs before it knew the warning
    o = short_run(tmp_path, {(0, "a-all"): 6, (0, "b-all"): 0}, wls="spawn wake"); (line,), (other,) = warned(o), unknown(o)
    with open(os.path.join(ROOT, "tests", "fixtures", "round2_verdict", "uneven_runs.md")) as fh: assert o.replace(line + "\n\n", "").replace(other + "\n\n", "") == fh.read()


def test_a_cell_that_no_host_has_is_not_called_missing(tmp_path):
    """b-all runs in spawn. In wake it may never have been planned, or both hosts lost it: the input does not tell. Where one host has it, the other lost it."""
    tf = tmp_path / "trials"; tf.write_text(PLAIN); every = rows(ts=MEANS); every += [r[:4] + ["wake"] + r[5:] for r in every]
    def said(*gone):
        fs = []
        for i in range(2):
            d = tmp_path / f"host-{i}"; os.makedirs(d, exist_ok=True); fs.append(write(str(d), "index.csv", [r for r in every if (i, r[2], r[4]) not in gone]))
        o = subprocess.run([sys.executable, SCRIPT, *fs, "--trials", str(tf), "--workloads", "spawn wake"], capture_output=True, text=True); assert o.returncode == 0, o.stderr
        return [(warned(t), unknown(t)) for t in o.stdout.split("\n## host-")[1:]]
    assert said() == [([], []), ([], [])]
    line = ("Not checked, whether runs of L are missing: no host has one of wake: b-all. The input does not say whether these cells were never planned or lost all their runs, "
            "which could be the slow ones. Holm is over 5 of 6 pairs.")
    assert said((0, "b-all", "wake"), (1, "b-all", "wake")) == [([], [line])] * 2
    (one, other), whole = said((0, "b-all", "wake")); assert whole == ([], []) and other == [] and ". wake: b-all 0. " in one[0], one
    none = [(0, t, w) for t, _ in MEANS for w in ("spawn", "wake")]   # a host whose index has no row
    (one, other), whole = said(*none); assert whole == ([], []) and one == ["WARNING: L: no runs here, and there are some elsewhere in the input."] and other == [], one


def test_the_warning_is_per_host_and_leaves_out_what_was_never_planned(tmp_path):
    assert not warned(short_run(tmp_path, {}, hosts=2))
    zero, one = short_run(tmp_path, {(1, "a-base"): 5}, hosts=2).split("\n## host-1")
    assert not warned(zero) and [". spawn: a-base 5. " in l for l in warned(one)] == [True], one
    only = PLAIN + "# only: b-all|wake\n"   # b-all runs in wake alone, so its cell in spawn is not a missing one
    assert not warned(short_run(tmp_path, {(0, "b-all"): 0}, only)) and warned(short_run(tmp_path, {(0, "b-all"): 0}))

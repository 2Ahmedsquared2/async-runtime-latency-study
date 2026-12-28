"""Throughput scorer (scripts/tput_verdict.py): A12/A13 labels from TputRecord lines of one host."""
import contextlib, functools, importlib.util, io, itertools, json, os, re, subprocess, sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "tput_verdict.py")
FIX = os.path.join(ROOT, "tests", "fixtures", "tput")


def run(*args):
    """The T1 fixtures hold tokio and smol only, so they get their own trials file; the other stages read the real one."""
    if not {"--t0", "--cal", "--nagle", "--rounds", "--rt2", "--options", "--trials"} & set(args):
        args = (*args, "--trials", fixture("t1.trials"))
    return subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True, cwd=ROOT)


def fixture(name):
    return os.path.join(FIX, name)


def test_script_imports_round2_stats():
    src = open(SCRIPT).read()
    assert "from round2_verdict import" in src or "import round2_verdict" in src, src[:400]
    for name in ("holm", "perm_p", "boot_ci"):
        assert name in src, name


def test_twins_give_no_verdict():
    o = run(fixture("twins.jsonl"))
    assert o.returncode == 0, o.stderr
    text = o.stdout
    assert "floor" in text.lower(), text
    # The twin against its base sets the floor and is not a claim.
    twin_lines = [ln for ln in text.splitlines() if "tokio-aa" in ln and "tokio-base" in ln]
    assert twin_lines, text
    for ln in twin_lines:
        assert "win" not in ln.lower() or "twin" in ln.lower() or "floor" in ln.lower(), ln
        assert "could not tell" not in ln, ln


def test_factor_2_3_with_interval_below_2_prints_measured_factor():
    o = run(fixture("factor_2_3.jsonl"))
    assert o.returncode == 0, o.stderr
    text = o.stdout
    assert "2.30x" in text, text
    # One host never prints the registered "2x" claim, whatever its low end: that needs both hosts.
    claim_lines = [ln for ln in text.splitlines() if "tokio-final" in ln and "tokio-base" in ln]
    assert claim_lines, text
    joined = "\n".join(claim_lines)
    assert "2.30x" in joined, joined
    assert " 2x" not in joined and not joined.strip().endswith("2x"), joined


def test_dropped_run_is_counted():
    o = run(fixture("dropped.jsonl"))
    assert o.returncode == 0, o.stderr
    text = o.stdout.lower()
    assert "dropped" in text, o.stdout
    assert "1" in text, o.stdout


def test_a_null_server_near_the_runtimes_is_information_not_a_veto():
    o = run(fixture("headroom_fail.jsonl"))
    assert o.returncode == 0, o.stderr
    assert "not a result" not in o.stdout and "| tokio-final over tokio-base |" in o.stdout, o.stdout
    assert re.search(r"Null server: [\d,]+ ops/s, 0\.65 times the fastest runtime \(tokio-final, [\d,]+ ops/s\); information only", o.stdout), o.stdout


def test_a_host_without_null_runs_is_still_scored(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", lambda r: r.update(gen_invalid=r["trial"] == "null"))).stdout
    assert "Null server: no usable runs" in o and "tokio-final ahead" in o, o


def test_malformed_line_names_the_line_without_traceback():
    o = run(fixture("malformed.jsonl"))
    assert o.returncode != 0, o.stdout
    err = o.stderr + o.stdout
    assert "Traceback" not in err, err
    assert "2" in err, err
    assert "malformed" in err.lower() or "line" in err.lower() or ":2" in err, err


def test_fixed_seed_repeats_the_same_output():
    a = run(fixture("t1_host0.jsonl"))
    b = run(fixture("t1_host0.jsonl"))
    assert a.returncode == 0, a.stderr
    assert a.stdout == b.stdout
    assert a.stdout, a.stderr


def test_t0_prints_ladder_and_no_verdict():
    o = run(fixture("t0.jsonl"), "--t0")
    assert o.returncode == 0, o.stderr
    text = o.stdout
    # lowest base MST is tokio at about 8000; ladder is 25, 50, 75, 90% of that
    for pct in ("25", "50", "75", "90"):
        assert pct in text, text
    assert "2000" in text or "2,000" in text or "1999" in text or "2001" in text, text
    low = text.lower()
    assert "could not tell" not in low, text
    assert re.search(r"\bwin\b", low) is None, text


def test_t1_prints_curve_ladder_coarse_mst100us_and_holm():
    o = run(fixture("t1_host0.jsonl"))
    assert o.returncode == 0, o.stderr
    text = o.stdout
    low = text.lower()
    assert "p50" in low and "p75" in low and "p99" in low, text
    assert "cpu" in low, text
    assert "coarse" in low, text
    assert "mst100" in low.replace(" ", ""), text
    assert "holm" in low, text
    assert "echo64r" in low, text


def test_two_hosts_keep_a_win_only_when_both_agree():
    one = run(fixture("t1_host0.jsonl"))
    two = run(fixture("t1_host0.jsonl"), fixture("t1_host1.jsonl"))
    assert one.returncode == 0, one.stderr
    assert two.returncode == 0, two.stderr
    # Hosts are never pooled: both host reports stay visible.
    assert "host-0" in two.stdout or "host 0" in two.stdout.lower() or "t1_host0" in two.stdout, two.stdout
    assert "host-1" in two.stdout or "host 1" in two.stdout.lower() or "t1_host1" in two.stdout, two.stdout
    # tokio-final wins on host-0 and not on host-1, so the combined reading is not a win.
    comb = two.stdout.lower()
    assert "could not tell" in comb or "disagree" in comb, two.stdout


def test_format_factor_rule():
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import tput_verdict as t
    assert t.format_factor(2.3, 1.9) == "2.30x"
    assert t.format_factor(2.3, 1.999) == "2.30x"
    assert t.format_factor(2.3, 2.0) == '2.30x ("2x")'
    assert t.format_factor(3.456, 3.1) == '3.46x ("2x")'
    assert t.format_factor(1.2, 1.1) == "1.20x"


copies = itertools.count(1)


def as_another_host(rows):
    """Two hosts share no record, so each copy of a fixture gets its own closed_ops_s, which the scorer does not read."""
    k = next(copies)
    for r in rows:
        r["closed_ops_s"] += k / 1000
    return rows


def rewrite(tmp_path, name, change, src="t1_host0.jsonl"):
    rows = as_another_host([json.loads(ln) for ln in open(fixture(src))])
    for r in rows:
        change(r)
    p = tmp_path / name
    p.write_text("".join(json.dumps(r) + "\n" for r in rows))
    return str(p)


def trials_of(tmp_path, path):
    """A trials file that says what the records of a host file say, for tests that change their settings."""
    rows = {r["trial"].replace("-aa", "-twin"): r for r in map(json.loads, open(path))}
    p = tmp_path / "own.trials"
    p.write_text("".join(f"{t}|b|{r['runtime']}|ARL_KNOBS={json.dumps(r['knobs'])}\n" for t, r in rows.items()))
    return "--trials", str(p)


def pair_line(text, a, b):
    """The line of that pair in the both-hosts table, which is printed last."""
    return [ln for ln in text.splitlines() if f"| {a} over {b} |" in ln][-1]


def test_twin_name_of_the_trials_file_sets_the_floor(tmp_path):
    def twin(r):
        r["trial"] = r["trial"].replace("-aa", "-twin")
    a = run(fixture("t1_host0.jsonl")).stdout
    b = run(rewrite(tmp_path, "h.jsonl", twin)).stdout
    assert "tokio-twin over tokio-base" in b and "Floor used: none" not in b, b
    assert pair_line(a, "tokio-final", "tokio-base").endswith("tokio-final ahead |"), a
    assert pair_line(b, "tokio-final", "tokio-base").endswith("tokio-final ahead |"), b


def test_no_twin_means_no_claim(tmp_path):
    p = rewrite(tmp_path, "h.jsonl", lambda r: r.update(trial=r["trial"].replace("smol-aa", "smol-other")))
    o = run(p).stdout
    assert "Floor used: none" in o, o
    assert " ahead" not in o, o


def test_two_agreeing_hosts_give_the_win(tmp_path):
    o = run(fixture("t1_host0.jsonl"), rewrite(tmp_path, "h1.jsonl", lambda r: None)).stdout
    assert "tokio-final: win, " in pair_line(o, "tokio-final", "tokio-base"), o
    assert "could not tell" in pair_line(o, "tokio-base", "smol-base") or "smol-base: small win" in pair_line(o, "tokio-base", "smol-base"), o


def test_more_server_cpu_is_scaling_not_a_win(tmp_path):
    def burn(r):
        if r["trial"] == "tokio-final":
            for p in r["points"]:
                p["server_cpu_ms"] *= 2
    o = run(rewrite(tmp_path, "h0.jsonl", burn), rewrite(tmp_path, "h1.jsonl", burn)).stdout
    line = pair_line(o, "tokio-final", "tokio-base")
    assert "scaling, not a speed-up" in line and "win" not in line, line


def test_the_slower_side_is_named_when_the_final_loses(tmp_path):
    def slow(r):
        if r["trial"] == "tokio-final":
            r["mst1ms"] /= 5
    o = run(rewrite(tmp_path, "h0.jsonl", slow), rewrite(tmp_path, "h1.jsonl", slow)).stdout
    assert "tokio-base: win" in pair_line(o, "tokio-final", "tokio-base"), o


def test_run_where_no_rate_passed_is_named_not_a_crash(tmp_path):
    seen = []

    def zero(r):
        if r["trial"] == "smol-final" and not seen:
            seen.append(1)
            r["mst1ms"] = 0.0
    o = run(rewrite(tmp_path, "h.jsonl", zero))
    assert o.returncode == 0, o.stderr
    assert "No rate passed in at least one run, so not tested: smol-final" in o.stdout, o.stdout


def test_same_file_twice_is_refused():
    o = run(fixture("t1_host0.jsonl"), fixture("t1_host0.jsonl"))
    assert o.returncode != 0 and "same file" in o.stderr, o.stderr


NEVER = 18446744073709551615


def lose(name, p99, lost=7):
    """Change for rewrite(): tokio-base loses requests at that point in every run."""
    def change(r):
        if r["trial"] == "tokio-base":
            for p in r["points"]:
                if p["name"] == name:
                    p.update(p50=p99, p75=p99, p99=p99, lost=lost)
    return change


def point_line(text, trial, name):
    return next(ln for ln in text.splitlines() if ln.startswith(f"| {trial} | {name} |"))


def test_lost_requests_are_printed_and_the_latency_is_marked_a_lower_bound(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", lose("c50", 50_000))).stdout
    line = point_line(o, "tokio-base", "c50")
    assert "| 70 in 10 of 10 runs |" in line and line.count(">= 50.0") == 3, line
    clean = point_line(o, "tokio-base", "c25")
    assert "| 0 |" in clean and ">=" not in clean, clean


def test_a_point_the_server_never_kept_up_with_prints_no_latency(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", lose("c50", NEVER)))
    assert o.returncode == 0, o.stderr
    line = point_line(o.stdout, "tokio-base", "c50")
    assert line.count("| no figure ") == 3 and "18446744073709" not in o.stdout.replace(",", ""), line


def test_a_point_with_lost_requests_does_not_count_for_mst100us(tmp_path):
    def coarse(p):
        return next(ln for ln in run(p).stdout.splitlines() if ln.startswith("- tokio-base: "))
    assert "- tokio-base: 5,000 ops/s" in coarse(fixture("t1_host0.jsonl"))
    lost = rewrite(tmp_path, "h.jsonl", lambda r: (lose("c50", 50_000)(r), lose("ladder2", 50_000)(r)))
    assert "- tokio-base: 2,500 ops/s" in coarse(lost)


def test_lost_mst_capped_and_gen_limited_are_required(tmp_path):
    for name, drop in (("lost", lambda r: [p.pop("lost") for p in r["points"]]), ("mst_capped", lambda r: r.pop("mst_capped")),
                       ("gen_limited", lambda r: r.pop("gen_limited"))):
        o = run(rewrite(tmp_path, "h.jsonl", drop))
        assert o.returncode != 0 and f"missing {name}" in o.stderr, o.stderr


def cap(trial, runs=10, field="mst_capped"):
    """Change for rewrite(): the first runs of that trial have a lower bound for MST1ms."""
    seen = []

    def change(r):
        if r["trial"] == trial and len(seen) < runs:
            seen.append(1)
            r[field] = True
    return change


def test_a_pair_with_a_capped_run_is_not_a_win(tmp_path):
    # smol-final is capped in one run and tokio-final over it was a win.
    clean = run(fixture("t1_host0.jsonl"), rewrite(tmp_path, "h0.jsonl", lambda r: None)).stdout
    assert "tokio-final: win" in pair_line(clean, "tokio-final", "smol-final"), clean
    o = run(rewrite(tmp_path, "h1.jsonl", cap("smol-final", 1)), rewrite(tmp_path, "h2.jsonl", lambda r: None)).stdout
    assert "Capped runs (every step of the search range passed, so MST1ms is only a lower bound): smol-final 1 of 10" in o, o
    lines = [ln for ln in o.splitlines() if ln.startswith("| tokio-final over smol-final |")]
    assert "could not tell (capped runs: smol-final)" in lines[0], lines
    assert "could not tell (capped runs: smol-final)" in lines[-1] and "win" not in lines[-1], lines
    assert "tokio-final: win" in pair_line(o, "tokio-final", "tokio-base"), o


def test_generator_limited_runs_are_read_like_capped_ones(tmp_path):
    gen = "gen_limited"
    o = run(rewrite(tmp_path, "h1.jsonl", cap("smol-final", 1, gen)), rewrite(tmp_path, "h2.jsonl", cap("smol-final", 2))).stdout
    assert "Generator-limited runs (the load generator ended the search, so MST1ms is only a lower bound): smol-final 1 of 10" in o, o
    lines = [ln for ln in o.splitlines() if ln.startswith("| tokio-final over smol-final |")]
    assert "could not tell (generator-limited runs: smol-final)" in lines[0], lines
    assert "could not tell (capped runs: smol-final)" in lines[1], lines
    assert "could not tell (capped runs: smol-final; generator-limited runs: smol-final)" in lines[-1], lines
    assert "tokio-final: win" in pair_line(o, "tokio-final", "tokio-base"), o
    o = run(rewrite(tmp_path, "h.jsonl", cap("smol-aa", 1, gen))).stdout
    assert "Twin floor, smol-aa over smol-base: generator-limited runs, so the floor may be too low" in o, o
    assert "Floor used: none" in o and " ahead |" not in o, o


def test_a_capped_trial_in_the_null_ratio_is_named_and_voids_nothing(tmp_path):
    for trial in ("null", "tokio-final", "smol-base"):
        o = run(rewrite(tmp_path, "h.jsonl", cap(trial))).stdout
        assert f"The ratio is not exact: capped runs: {trial}" in o and "not a result" not in o, o
    assert "The ratio is not exact" not in run(fixture("t1_host0.jsonl")).stdout


def test_capped_twin_is_named_beside_the_floor(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", cap("smol-aa", 1))).stdout
    assert "Twin floor, smol-aa over smol-base: capped runs, so the floor may be too low" in o, o


def test_t0_prints_no_ladder_when_any_base_has_a_lower_bound(tmp_path):
    # tokio-base is the lowest; monoio-base, the highest, may be anywhere above its figure, so the rule takes all five.
    for trial in ("tokio-base", "monoio-base"):
        for field, kind in (("mst_capped", "capped"), ("gen_limited", "generator-limited")):
            o = run(rewrite(tmp_path, "h.jsonl", cap(trial, 1, field), "t0.jsonl"), "--t0").stdout
            assert f"No ladder: the lowest base is uncertain ({kind} runs: {trial})" in o and "echo64r|" not in o, o
    for trial in ("null", "tokio-aa"):
        assert "echo64r|" in run(rewrite(tmp_path, "h.jsonl", cap(trial), "t0.jsonl"), "--t0").stdout


def test_cpu_of_the_highest_passed_step_stands_beside_the_mst(tmp_path):
    def steps(r):
        if r["trial"] == "tokio-base":
            low = {**r["steps"][0], "offered_rate": 4000, "server_cpu_ms": 1111, "gen_cpu_ms": 555, "ops_per_cpu_s": 7000.0}
            best = {**low, "offered_rate": 8000, "server_cpu_ms": 2222, "gen_cpu_ms": 1333, "ops_per_cpu_s": 9000.0}
            fail = {**low, "offered_rate": 9000, "passed": False, "server_cpu_ms": 2999}
            r["steps"] = [low, best, fail]
        if r["trial"] == "smol-base":
            r["steps"][0]["passed"] = False
    for src, mode in (("t0.jsonl", ["--t0"]), ("t1_host0.jsonl", [])):
        o = run(rewrite(tmp_path, "h.jsonl", steps, src), *mode)
        assert o.returncode == 0, o.stderr
        rows = [ln for ln in o.stdout.splitlines() if ln.startswith("| tokio-base |") or ln.startswith("| smol-base |")]
        assert rows[0].endswith("| 2,222 | 1,333 | 9,000 |"), rows[0]
        assert next(ln for ln in rows if "smol" in ln).endswith("| - | - | - |"), rows


def test_step_cpu_is_required(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", lambda r: r["steps"][0].pop("server_cpu_ms"), "t0.jsonl"), "--t0")
    assert o.returncode != 0 and "missing server_cpu_ms" in o.stderr, o.stderr


def test_a_trial_with_missing_runs_is_named(tmp_path):
    rows = open(fixture("t1_host0.jsonl")).read().splitlines(True)
    gone = [ln for ln in rows if '"trial":"smol-final"' in ln][:2]
    p = tmp_path / "h.jsonl"
    p.write_text("".join(ln for ln in rows if ln not in gone))
    want = "Missing runs (10 expected a trial): "
    assert want + "smol-final 8" in run(str(p)).stdout
    assert "Missing runs" not in run(fixture("t1_host0.jsonl")).stdout
    # A dropped run left a record, so it is not missing.
    assert "Missing runs" not in run(rewrite(tmp_path, "g.jsonl", lambda r: r.update(gen_invalid=r["trial"] == "smol-final"))).stdout


def test_a_capped_twin_leaves_no_floor_and_no_claim(tmp_path):
    o = run(rewrite(tmp_path, "h.jsonl", cap("smol-aa", 1))).stdout
    assert "Floor used: none" in o and " ahead |" not in o, o


def test_mst100us_needs_the_achieved_rate_too(tmp_path):
    def short(r):
        if r["trial"] == "tokio-base":
            for p in r["points"]:
                p["p99"], p["achieved"] = 50_000, 0.98 * p["offered"]
    o = run(rewrite(tmp_path, "h.jsonl", short)).stdout
    assert "- tokio-base: no point passed" in o, o


def cal_file(tmp_path, change=lambda r: r, name="cal.jsonl"):
    """One run of each T0 trial on both workloads, twins named as in configs/throughput. change returns None to leave a run out."""
    rows, seen = [json.loads(ln) for ln in open(fixture("t0.jsonl"))], set()
    first = [r for r in rows if not (r["trial"] in seen or seen.add(r["trial"]))]
    out = [change({**r, "workload": w, "trial": r["trial"].replace("-aa", "-twin")}) for w in ("echo64r", "echo4kr") for r in first]
    p = tmp_path / name
    p.write_text("".join(json.dumps(r) + "\n" for r in out if r))
    return str(p)


def flag(field, *trials, workload="echo4kr"):
    return lambda r: {**r, field: True} if r["trial"] in trials and r["workload"] == workload else r


def cal(path):
    o = run(path, "--cal")
    assert o.returncode == 0, o.stderr
    return o.stdout


def test_calibration_passes_and_sets_nothing(tmp_path):
    o = cal(cal_file(tmp_path))
    assert "echo64r: PASS" in o and "echo4kr: PASS" in o and "Calibration: PASS" in o and "FAIL" not in o, o
    assert "| tokio-base | 8,000 | 2,400 | 1,500 | 9,950 | ok |" in o, o
    assert not re.search(r"ladder|floor|\bwin\b|could not tell", o, re.I) and "echo64r|" not in o, o


def test_calibration_allows_one_limited_base_and_not_two(tmp_path):
    o = cal(cal_file(tmp_path, flag("gen_limited", "smol-base")))
    assert "echo4kr: PASS" in o and "Calibration: PASS" in o and "| 1,500 | 12,438 | generator-limited |" in o, o
    o = cal(cal_file(tmp_path, lambda r: flag("mst_capped", "tokio-base")(flag("gen_limited", "smol-base")(r))))
    assert "echo64r: PASS" in o and "Calibration: FAIL" in o, o
    assert "echo4kr: FAIL: 3 of the 5 bases are usable, needs 4 (tokio-base: capped, smol-base: generator-limited)" in o, o


def test_calibration_needs_the_null_server_and_not_the_twins(tmp_path):
    o = cal(cal_file(tmp_path, flag("mst_capped", "null")))
    assert "echo4kr: FAIL: null: capped" in o and "Calibration: FAIL" in o, o
    o = cal(cal_file(tmp_path, lambda r: flag("mst_capped", "smol-twin")(flag("gen_limited", "smol-twin")(r))))
    assert "Calibration: PASS" in o and "| capped, generator-limited |" in o, o


def test_calibration_reports_what_is_missing(tmp_path):
    o = cal(cal_file(tmp_path, lambda r: None if r["trial"] in ("null", "tokio-twin") and r["workload"] == "echo4kr" else r))
    assert "echo4kr: FAIL: null: missing" in o and "| null | - | - | - | - | missing |" in o and "| tokio-twin | - | - | - | - | missing |" in o, o
    o = cal(cal_file(tmp_path, lambda r: r if r["workload"] == "echo64r" else None))
    assert "echo64r: PASS" in o and "echo4kr: FAIL: null: missing; 0 of the 5 bases" in o and "Calibration: FAIL" in o, o


def test_calibration_run_where_no_rate_passed_is_not_usable(tmp_path):
    def zero(*trials):
        return lambda r: {**r, "mst1ms": 0.0} if r["trial"] in trials and r["workload"] == "echo4kr" else r
    o = cal(cal_file(tmp_path, zero("null")))
    assert "echo64r: PASS" in o and "echo4kr: FAIL: null: no rate passed" in o and "Calibration: FAIL" in o, o
    o = cal(cal_file(tmp_path, zero("smol-base")))
    assert "| no rate passed |" in o and "Calibration: PASS" in o, o
    o = cal(cal_file(tmp_path, zero("smol-base", "tokio-base")))
    assert "echo4kr: FAIL: 3 of the 5 bases are usable, needs 4 (tokio-base: no rate passed, smol-base: no rate passed)" in o, o
    o = cal(cal_file(tmp_path, lambda r: flag("gen_limited", "null")(zero("null")(r))))
    assert "echo4kr: FAIL: null: generator-limited, no rate passed" in o, o


def test_calibration_takes_one_host_and_not_t0():
    assert run(fixture("t0.jsonl"), fixture("t1_host0.jsonl"), "--cal").returncode == 2
    assert run(fixture("t0.jsonl"), "--cal", "--t0").returncode == 2


def test_the_order_of_the_lines_changes_nothing(tmp_path):
    # Each host runs its trials in its own shuffled order, so the order in the file must not name or turn round a pair.
    import random
    def report(name, src, seed):
        rows = as_another_host([json.loads(ln) for ln in open(fixture(src))])
        if seed:
            random.Random(seed).shuffle(rows)
        p = tmp_path / name
        p.write_text("".join(json.dumps(r) + "\n" for r in rows))
        return str(p)
    def both(seed):
        return run(report("h0.jsonl", "t1_host0.jsonl", None), report("h1.jsonl", "t1_host0.jsonl", seed)).stdout
    plain = both(None)
    assert "| tokio-final over smol-final |" in plain and "tokio-final: win" in pair_line(plain, "tokio-final", "smol-final"), plain
    for seed in (1, 2, 3):
        assert both(seed) == plain


def without(tmp_path, *trials, src="t1_host0.jsonl", runs=99, name="h.jsonl"):
    """The fixture with no lines of those trials, and at most that many of each other one."""
    left, out = {}, []
    for r in as_another_host([json.loads(ln) for ln in open(fixture(src))]):
        t = r["trial"]
        left[t] = left.get(t, 0) + 1
        if t not in trials and left[t] <= runs:
            out.append(json.dumps(r) + "\n")
    p = tmp_path / name
    p.write_text("".join(out))
    return str(p)


def test_an_absent_base_or_twin_is_named_and_leaves_no_floor(tmp_path):
    for gone, named in ((("smol-base", "smol-aa"), "smol-base 0, smol-twin 0"), (("smol-aa",), "smol-twin 0"), (("smol-base",), "smol-base 0")):
        o = run(without(tmp_path, *gone)).stdout
        assert f"Missing runs (10 expected a trial): {named}\n" in o, o
        assert "Floor used: none" in o and " ahead" not in o, o
    o = run(without(tmp_path, "smol-final")).stdout
    assert "Missing runs (10 expected a trial): smol-final 0\n" in o and "tokio-final ahead" in o, o


def test_pairs_that_a_missing_trial_takes_out_of_the_correction_are_counted(tmp_path):
    warned = lambda text: [ln for ln in text.splitlines() if "WARNING:" in ln]
    assert not warned(run(fixture("t1_host0.jsonl")).stdout)
    for path, m in ((without(tmp_path, "smol-final"), 2), (without(tmp_path, "smol-base", name="b.jsonl"), 2), (without(tmp_path, runs=4, name="c.jsonl"), 0)):
        o = run(path).stdout
        who = "smol-final" if m and "h.jsonl" in path else "smol-base" if m else "tokio-base, tokio-final, smol-base, smol-final"
        assert warned(o) == [f"WARNING: no result for pairs with {who}, so the correction is over {m} of the 4 pairs. Fewer pairs make a win easier."], o
    # The runs are all there, but one that passed no rate leaves its trial untested, and that takes the pairs out just the same.
    first = []
    zero = lambda r: (first.append(r), r.update(mst1ms=0)) if r["trial"] == "smol-final" and not first else None
    o = run(rewrite(tmp_path, "z.jsonl", zero)).stdout
    assert "Holm over 2 tests" in o and len(first) == 1, o
    assert warned(o) == ["WARNING: no result for pairs with smol-final, so the correction is over 2 of the 4 pairs. Fewer pairs make a win easier."], o


def test_the_warning_about_missing_pairs_changes_no_row(tmp_path):
    # The fixture is what the script printed for these runs before it knew the warning
    o = run(without(tmp_path, "smol-final")).stdout
    with open(fixture("t1_missing_trial.md")) as fh:
        assert re.sub(r"WARNING: .*\n\n", "", o) == fh.read()


def test_trials_all_short_by_the_same_number_are_named(tmp_path):
    o = run(without(tmp_path, runs=8)).stdout
    assert "Missing runs (10 expected a trial): tokio-base 8, tokio-aa 8, tokio-final 8, smol-base 8, smol-aa 8, smol-final 8, null 8" in o, o
    o = run(without(tmp_path, runs=4, src="t0.jsonl"), "--t0").stdout
    assert "Missing runs (5 expected a trial): tokio-base 4, " in o and "null 4" in o, o


def test_the_expected_trials_come_from_the_registered_files(tmp_path):
    trials = os.path.join(ROOT, "configs", "throughput", "t1.trials")
    h = rewrite(tmp_path, "h.jsonl", lambda r: r.update(knobs=settings("t1").get(r["trial"], {})))
    default = subprocess.run([sys.executable, SCRIPT, h], capture_output=True, text=True, cwd=str(tmp_path)).stdout
    assert default == run(h, "--trials", trials).stdout
    assert "monoio-base 0, monoio-twin 0, monoio-final 0" in default and "mini-knob 0" in default and "Floor used: none" in default, default
    assert "Missing runs" not in run(fixture("t0.jsonl"), "--t0").stdout
    o = run(without(tmp_path, "compio-base", "compio-aa", src="t0.jsonl"), "--t0").stdout
    assert "compio-base 0, compio-twin 0" in o and "Floor used: none" in o, o


def test_an_unreadable_trials_file_is_an_error():
    o = run(fixture("t1_host0.jsonl"), "--trials", "nowhere")
    assert o.returncode == 1 and "nowhere" in o.stderr and "Traceback" not in o.stderr, o.stderr


def test_a_win_prints_the_measured_factor_and_2x_beside_it(tmp_path):
    def times(k):
        return lambda r: r.update(mst1ms=r["mst1ms"] * k) if r["trial"] == "tokio-final" else None
    # tokio-final is about 2.3 times tokio-base in the fixture.
    for k, shape in ((1.5, r"tokio-final: win, 3\.\d\dx \(\"2x\"\) \|$"), (0.8, r"tokio-final: win, 1\.\d\dx \|$")):
        o = run(rewrite(tmp_path, "h0.jsonl", times(k)), rewrite(tmp_path, "h1.jsonl", times(k))).stdout
        assert re.search(shape, pair_line(o, "tokio-final", "tokio-base")), pair_line(o, "tokio-final", "tokio-base")
        assert '"2x"' not in o.split("# Both hosts")[0], o


def test_an_untested_pair_says_why(tmp_path):
    seen = []

    def zero(r):
        if r["trial"] == "smol-final" and not seen:
            seen.append(1)
            r["mst1ms"] = 0.0
    o = run(fixture("t1_host0.jsonl"), rewrite(tmp_path, "h.jsonl", zero)).stdout
    lines = [ln for ln in o.splitlines() if ln.startswith("| tokio-final over smol-final |")]
    assert lines[1].endswith("| could not tell (no rate passed in 1 of 10 runs of smol-final) |"), lines
    assert lines[2].endswith("| could not tell (host 1: no rate passed in 1 of 10 runs of smol-final) |"), lines
    assert "too few" not in o, o

    o = run(rewrite(tmp_path, "h.jsonl", lambda r: r["trial"] == "smol-aa" and r.update(gen_invalid=True))).stdout
    assert "Twin floor, smol-aa over smol-base: not tested (smol-aa has 0 usable runs, needs 5)" in o, o
    o = run(without(tmp_path, runs=4, name="few.jsonl"), without(tmp_path, "smol-final", name="none.jsonl")).stdout
    lines = [ln for ln in o.splitlines() if ln.startswith("| tokio-final over smol-final |")]
    assert lines[0].endswith("| could not tell (tokio-final has 4 usable runs, needs 5; smol-final has 4 usable runs, needs 5) |"), lines
    assert "host 1: no records of smol-final" in lines[-1], lines


def test_blocked_time_and_receiver_load_are_required_in_a_step(tmp_path):
    for k in ("blocked_ms", "recv_busy"):
        o = run(rewrite(tmp_path, "h.jsonl", lambda r: r["steps"][0].pop(k), "t0.jsonl"), "--t0")
        assert o.returncode != 0 and f"missing {k}" in o.stderr, o.stderr


def test_calibration_prints_blocked_time_at_the_lowest_step_that_did_not_pass(tmp_path):
    def steps(r):
        if r["trial"] == "smol-base":
            s = r["steps"][0]
            r = {**r, "steps": [{**s, "offered_rate": rate, "passed": ok, "blocked_ms": b, "recv_busy": busy}
                                for rate, ok, b, busy in ((15000, False, 2900, .9), (10000, True, 3, .5), (11000, False, 1234, .614), (12000, False, 2000, .7))]}
        return r
    o = cal(cal_file(tmp_path, steps))
    assert "| reading | blocked ms | receiver busy |" in o and "at the lowest step that did not pass" in o, o
    assert "| ok | 1,234 | 0.61 |" in next(ln for ln in o.splitlines() if ln.startswith("| smol-base |")), o
    assert "| ok | - | - |" in next(ln for ln in o.splitlines() if ln.startswith("| tokio-base |")), o   # every step passed
    o = cal(cal_file(tmp_path, lambda r: None if r["trial"] == "null" else r))
    assert "| null | - | - | - | - | missing | - | - |" in o, o


def test_a_pair_with_tcp_nodelay_off_on_one_side_says_so(tmp_path):
    def off(*trials):
        return lambda r: r.update(knobs={"pin_core": 3, "nodelay": r["trial"] not in trials}) if r["trial"].endswith("-final") else None
    note = "TCP_NODELAY is off in smol-final only, see its latency curve"
    hosts = [rewrite(tmp_path, f"h{i}.jsonl", off("smol-final"), f"t1_host{i}.jsonl") for i in (0, 1)]
    o = run(*hosts, *trials_of(tmp_path, hosts[0])).stdout
    pairs = [ln for ln in o.splitlines() if re.match(r"\| [a-z-]+ over [a-z-]+ \|", ln)]
    assert len(pairs) > 6 and all((note in ln) == ("smol-final" in ln) for ln in pairs), pairs
    b = rewrite(tmp_path, "b.jsonl", off("smol-final", "tokio-final"))
    both = run(b, *trials_of(tmp_path, b)).stdout
    assert "TCP_NODELAY" not in pair_line(both, "tokio-final", "smol-final"), both
    assert "TCP_NODELAY" not in run(fixture("t1_host0.jsonl")).stdout


def test_a_trial_of_rt2_that_does_not_read_ahead_is_a_setup_of_its_own(tmp_path):
    def knobs(value):
        return lambda r: r.update(knobs={"read_ahead": value}) if r["trial"] == "smol-final" else None
    note = "reading ahead is off in smol-final only"   # any trial stands for rt2 here
    off = rewrite(tmp_path, "off.jsonl", knobs(False))
    o = run(off, *trials_of(tmp_path, off)).stdout
    pairs = [ln for ln in o.splitlines() if re.match(r"\| [a-z-]+ over [a-z-]+ \|", ln)]
    assert len(pairs) >= 4 and all((note in ln) == ("smol-final" in ln) for ln in pairs), pairs
    assert "Reading ahead is off in smol-final:" in o, o
    on = rewrite(tmp_path, "on.jsonl", knobs(True))
    assert "eading ahead" not in run(on, *trials_of(tmp_path, on)).stdout, "the default needs no note"


def test_a_small_win_is_called_small(tmp_path):
    def times(k):
        return lambda r: r.update(mst1ms=r["mst1ms"] * k) if r["trial"] == "tokio-final" else None

    def read(k0, k1):
        o = run(rewrite(tmp_path, "h0.jsonl", times(k0)), rewrite(tmp_path, "h1.jsonl", times(k1))).stdout
        return pair_line(o, "tokio-final", "tokio-base")
    # tokio-final is about 2.43 times tokio-base in the fixture of host 0, which stands for both hosts here.
    assert "tokio-final: small win, 1.1" in read(0.48, 0.48), read(0.48, 0.48)
    assert "tokio-final: win, 1.2" in read(0.56, 0.56), read(0.56, 0.56)
    assert "tokio-final: small win, 1.1" in read(0.48, 0.9), "one host below the line is enough"


def test_the_small_line_follows_a_wide_twin_floor():
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import tput_verdict as t
    r = {"ratio": 1.4, "lo": 1.3, "hi": 1.5, "ahead": "a", "cpu": (100, 100), "limits": {}}
    assert t.reading(("a", "b"), [r, r], [], (1.05, 1.14)) == "a: win, 1.40x"
    assert t.reading(("a", "b"), [r, r], [], (1.05, 1.16)) == "a: small win, 1.40x"
    lose = {**r, "ratio": 1 / 1.4, "lo": 1 / 1.5, "hi": 1 / 1.15, "ahead": "b"}
    assert t.reading(("a", "b"), [lose, lose], [], (1.05, 1.05)) == "b: small win, 1.40x"


def both_flags(trial, runs=1):
    """Change for rewrite(): the first runs of that trial are generator-limited and dropped."""
    limited, dropped = cap(trial, runs, "gen_limited"), cap(trial, runs, "gen_invalid")
    return lambda r: (limited(r), dropped(r))


def test_a_limited_run_that_is_also_dropped_still_leaves_no_floor_and_no_claim(tmp_path):
    for trial in ("tokio-aa", "smol-base"):
        o = run(*(rewrite(tmp_path, f"h{i}.jsonl", both_flags(trial)) for i in (0, 1))).stdout
        assert f"Generator-limited runs (the load generator ended the search, so MST1ms is only a lower bound): {trial} 1 of 10" in o, o
        assert o.count("Floor used: none") == 2 and " ahead |" not in o and not re.search(r"\bwin,", o), o
    # A run that is only dropped costs no floor.
    assert "Floor used: 1." in run(rewrite(tmp_path, "h.jsonl", cap("tokio-aa", 1, "gen_invalid"))).stdout


def test_the_notes_of_a14_stand_beside_the_numbers(tmp_path):
    server, rate, lag = "the server's core was not idle, in steps of 10 ms", "under 0.04% at 1 ms and 3 s", "a slow server can end a search this way"
    for o in (run(fixture("t1_host0.jsonl")).stdout, run(fixture("t0.jsonl"), "--t0").stdout):
        assert server in o and rate in o and lag in o, o
    o = cal(cal_file(tmp_path))
    assert server in o and rate in o and "may be a slow server" in o, o
    h = rewrite(tmp_path, "h.jsonl", lambda r: r.update(knobs={"nodelay": r["trial"] != "smol-final"}))
    o = run(h, *trials_of(tmp_path, h)).stdout
    assert "TCP_NODELAY is off in smol-final: with an open loop" in o and "a gain of the setup, not of the runtime" in o, o


def cpu_of(trial, server, gen, ops):
    def change(r):
        if r["trial"] == trial:
            for p in r["points"]:
                p.update(server_cpu_ms=server, gen_cpu_ms=gen, ops_per_cpu_s=ops)
    return change


def test_pairs_have_all_three_cpu_figures(tmp_path):
    files = [rewrite(tmp_path, f"h{i}.jsonl", cpu_of("tokio-final", 90 + i, 61 + i, 7000 + i)) for i in (0, 1)]
    lines = [ln for ln in run(*files).stdout.splitlines() if ln.startswith("| tokio-final over tokio-base |")]
    assert "| 90 / 80 | 61 / 50 | 7,000 / 108,000 | tokio-final ahead |" in lines[0], lines
    assert "| 90 / 80; 91 / 80 | 61 / 50; 62 / 50 | 7,000 / 108,000; 7,001 / 108,000 | tokio-final: win" in lines[-1], lines


def test_mst100us_has_the_cpu_figures_of_its_point(tmp_path):
    def change(r):
        for p in r["points"]:
            if r["trial"] == "tokio-base" and p["name"] == "c50":
                p.update(server_cpu_ms=71, gen_cpu_ms=33, ops_per_cpu_s=1234.0)
    o = run(rewrite(tmp_path, "h.jsonl", change)).stdout
    assert "- tokio-base: 5,000 ops/s (server CPU 71 ms, generator CPU 33 ms, 1,234 ops per server CPU s)" in o, o


def test_p999_is_printed_where_it_is_recorded(tmp_path):
    seen = []

    def change(r):
        if r["trial"] == "tokio-base":
            seen.append(1)
            for p in r["points"]:
                if p["name"] == "c90" or p["name"] == "c75" and len(seen) <= 3:
                    p["p99.9"] = 777_000
    o = run(rewrite(tmp_path, "h.jsonl", change)).stdout
    assert "| p99 | p99.9 | server CPU ms |" in o, o
    assert "| 400.0 | 777.0 | 80 |" in point_line(o, "tokio-base", "c90"), o
    assert "| 120.0 | 777.0 (3 of 10 runs) | 80 |" in point_line(o, "tokio-base", "c75"), o
    assert "| 70.0 | - | 80 |" in point_line(o, "tokio-base", "c50"), o


def test_no_ladder_with_a_rate_of_0(tmp_path):
    def base(rate):
        return lambda r: r.update(mst1ms=rate) if r["trial"] == "monoio-base" else None
    for rate in (0, 1.9):   # a quarter of 1.9 rounds to 0
        o = run(rewrite(tmp_path, "h.jsonl", base(rate), "t0.jsonl"), "--t0")
        assert o.returncode == 0 and "No ladder: monoio-base has a median of" in o.stdout and "echo64r|" not in o.stdout, o.stdout
    assert "\necho64r|1,2,2,3\n" in run(rewrite(tmp_path, "h.jsonl", base(3), "t0.jsonl"), "--t0").stdout


def test_the_lines_another_script_reads_keep_their_form(tmp_path):
    o = run(fixture("t0.jsonl"), "--t0").stdout
    assert re.search(r"^Floor used: \d\.\d{3}$", o, re.M) and "lowest base (tokio-base, 8,000 ops/s)" in o and "\necho64r|2000,4000,6000,7200\n" in o, o
    assert cal(cal_file(tmp_path)).splitlines()[-1] == "Calibration: PASS"


def test_a_copy_of_the_first_host_is_refused(tmp_path):
    lines, other = (open(fixture(f"t1_host{i}.jsonl")).read().splitlines(True) for i in (0, 1))
    p = tmp_path / "h1.jsonl"
    spaced = json.dumps(json.loads(lines[4]), indent=None, separators=(" , ", " : ")) + "\n"
    for text, where in (("".join(lines), 1), ("".join([*other[:6], lines[4]]), 7), ("".join([*other[:2], spaced]), 3)):
        p.write_text(text)
        for mode in ([], ["--t0"]):
            o = run(fixture("t1_host0.jsonl"), str(p), *mode)
            first = 1 if where == 1 else 5
            assert o.returncode == 1 and o.stdout == "", o.stdout
            assert f"{p}:{where}: the same record as {fixture('t1_host0.jsonl')}:{first};" in o.stderr, o.stderr


def test_a_repeated_record_is_refused(tmp_path):
    lines = open(fixture("t0.jsonl")).read().splitlines(True)
    p = tmp_path / "h.jsonl"
    p.write_text("".join([*lines, lines[2]]))
    for mode in ("--t0", "--cal"):
        o = run(str(p), mode)
        assert o.returncode == 1 and f"{p}:56: the same record as {p}:3;" in o.stderr, o.stderr


def rounds_of(path, change=lambda trial, rep: rep):
    """The round (rep) in each record of a host file, counted for each trial; change gives another one, or None for none."""
    rows, count = [json.loads(ln) for ln in open(path)], {}
    for r in rows:
        t = r["trial"]
        count[t] = count.get(t, 0) + 1
        if (rep := change(t, count[t])) is not None:
            r["rep"] = rep
    with open(path, "w") as f:
        f.writelines(json.dumps(r) + "\n" for r in rows)
    return path


def unchecked(text):
    return [ln for ln in text.splitlines() if ln.startswith("Not checked")]


def test_two_records_of_one_round_are_refused(tmp_path):
    """Round 7 of a trial is missing and round 3 is there twice, with other figures: 10 records of 9 runs."""
    twice = lambda t, rep: 3 if (t, rep) == ("tokio-final", 7) else rep
    p = rounds_of(rewrite(tmp_path, "h.jsonl", lambda r: None), twice)
    lines = [n for n, ln in enumerate(open(p), 1) if json.loads(ln)["trial"] == "tokio-final"]
    for mode in ([], ["--t0"], ["--cal"]):
        o = run(p, *mode, "--trials", fixture("t1.trials"))
        assert o.returncode == 1 and o.stdout == "" and f"{p}:{lines[6]}: a second record of round 3 of tokio-final on echo64r, after line {lines[2]}" in o.stderr, o


def test_a_round_is_one_run_of_a_trial_on_a_workload_and_a_host(tmp_path):
    a, b = (rounds_of(rewrite(tmp_path, f"h{i}.jsonl", lambda r: None, f"t1_host{i}.jsonl")) for i in (0, 1))
    rows = [json.loads(ln) for ln in open(a)]
    with open(a, "a") as f:
        f.writelines(json.dumps(r | {"workload": "echo4kr"}) + "\n" for r in rows)
    o = run(a, b)
    assert o.returncode == 0, o.stderr
    assert [x.split(":")[0] for x in unchecked(o.stdout)] == ["Not checked in full, whether the hosts are of one launch and commit"]


def test_records_without_a_round_are_scored_and_it_is_said(tmp_path):
    says = "Not checked, whether a run stands twice with other figures: {} of the {} records do not name their round (rep)."
    n = len(open(fixture("t1_host0.jsonl")).readlines())
    assert unchecked(run(fixture("t1_host0.jsonl")).stdout) == [says.format(n, n)]
    for rep in (None, "3", 3.0, True):   # what is no whole number is no round
        p = rounds_of(rewrite(tmp_path, "h.jsonl", lambda r: None), lambda t, i: rep if t == "tokio-final" and i < 3 else i)
        assert unchecked(run(p).stdout) == [says.format(2, n)], rep
    assert len(unchecked(run(fixture("t0.jsonl"), "--t0").stdout)) == len(unchecked(cal(cal_file(tmp_path)))) == 1


def write_env(folder, i, env):
    (folder / "env.txt").unlink(missing_ok=True)
    if env is not None:
        env = {"sha": "a" * 40, "host_index": i, "run_id": "run-1"} | env
        (folder / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in env.items() if v is not None) + "rustc 1.88.0\n")


def launched(tmp_path, *envs, make=lambda tmp_path, i: rounds_of(rewrite(tmp_path, f"h{i}.jsonl", lambda r: None, f"t1_host{i}.jsonl"))):
    """The two hosts, each in a folder of its own. envs: what is another in its env.txt, or None for no file."""
    paths = []
    for i, env in enumerate(envs):
        d = tmp_path / f"host-{i}"
        d.mkdir(exist_ok=True)
        paths.append(make(d, i))
        write_env(d, i, env)
    return paths


BAD_LAUNCH = [({"run_id": "run-2"}, "2 launches (run_id): run-1, run-2"), ({"sha": "b" * 40}, "2 commits (sha): "),
              ({"host_index": 0}, "host 0 and host 1 have the same host_index 0")]


def test_two_files_that_are_not_of_one_launch_are_refused(tmp_path):
    for env, says in BAD_LAUNCH:
        a, b = launched(tmp_path, {}, env)
        o = run(a, b)
        assert o.returncode == 1 and o.stdout == "" and o.stderr.startswith("error: ") and says in o.stderr, o
        assert run(a).returncode == run(b).returncode == 0   # each alone is a host like any other
        assert run(a, b, "--t0", "--trials", fixture("t1.trials")).returncode == 0   # two reports, and nothing is read together


def test_every_stage_with_two_hosts_checks_the_launch(tmp_path):
    for stage, make in (("nagle", nagle_file), ("rounds", rounds_file), ("options", options_file)):
        a, b = launched(tmp_path, {}, {"sha": "b" * 40}, make=lambda d, i: make(d, f"h{i}.jsonl"))
        o = fast(a, b, "--" + stage)
        assert o.returncode == 1 and o.stdout == "" and "2 commits (sha): " in o.stderr, (stage, o)


def test_the_launch_changes_no_line_of_the_report(tmp_path):
    a, b = launched(tmp_path, {}, {})
    whole = run(a, b)
    assert whole.returncode == 0 and unchecked(whole.stdout) == [], whole.stderr
    for env, says in ((None, "host 1 has no env.txt that can be read"), ({"run_id": None}, "the env.txt of host 1 has no run_id")):
        write_env(tmp_path / "host-1", 1, env)
        note = f"Not checked in full, whether the hosts are of one launch and commit: {says}."
        o = run(a, b)
        assert o.returncode == 0 and unchecked(o.stdout) == [note] and o.stdout.replace(note + "\n\n", "") == whole.stdout, o.stdout


def test_two_files_beside_one_env_are_not_checked(tmp_path):
    a, b = launched(tmp_path, {}, None)
    os.rename(b, tmp_path / "host-0" / "h1.jsonl")
    o = run(a, str(tmp_path / "host-0" / "h1.jsonl"))
    assert o.returncode == 0 and unchecked(o.stdout) == ["Not checked in full, whether the hosts are of one launch and commit: host 0 and host 1 have the same env.txt file."]


def test_numbers_that_are_none_are_refused_with_the_line(tmp_path):
    bad = (float("nan"), float("inf"), float("-inf"), -1, True, None, "5", [1], 10 ** 400)
    spots = [(None, "mst1ms", bad)] + [(None, k, (None, 0, "no")) for k in ("mst_capped", "gen_limited", "gen_invalid")]
    spots += [("steps", k, (bad[0], None)) for k in ("offered_rate", "achieved_rate", "server_cpu_ms", "gen_cpu_ms", "ops_per_cpu_s", "blocked_ms", "recv_busy")]
    spots += [("points", k, (bad[0], None)) for k in ("offered", "achieved", "p50", "p75", "p99", "lost", "server_cpu_ms", "gen_cpu_ms", "ops_per_cpu_s")]
    spots += [("steps", "passed", (None, 1)), ("points", "valid", (None, 1)), ("points", "p99.9", (bad[0], "x")), ("points", "name", (3,))]
    spots += [(None, "steps", (None, [3])), (None, "points", ({}, "x")), (None, "workload", (None, [1])), (None, "knobs", ([1], {"nodelay": 0}))]
    good = open(fixture("t1_host0.jsonl")).readline()
    p = tmp_path / "h.jsonl"
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import pytest, tput_verdict as t
    for part, key, values in spots:
        for v in values:
            r = json.loads(good)
            (r[part][0] if part else r)[key] = v
            p.write_text(good + json.dumps(r) + "\n")
            with pytest.raises(SystemExit) as e:
                t.read(str(p), {})
            assert f"{p}:2: malformed line: {key} is " in str(e.value), (key, v, e.value)
    p.write_text(good + "[]\n")
    o = run(str(p))
    assert o.returncode == 1 and f"{p}:2: malformed line: not an object" in o.stderr and "Traceback" not in o.stderr, o.stderr


def test_a_trial_name_with_other_characters_is_refused(tmp_path):
    for name in ("../../escape", "tokio base", "Tokio-base", "tokio|base", "tokio-base\n", ""):
        o = run(rewrite(tmp_path, "h.jsonl", lambda r: r.update(trial=name)))
        assert o.returncode == 1 and "h.jsonl:1: malformed line: trial is " in o.stderr and "Traceback" not in o.stderr, o.stderr


def twenty(tmp_path, name, short=()):
    """The fixture of host 0 with 20 runs a trial, and 10 of the trials in short."""
    a, b = ([json.loads(ln) for ln in open(rewrite(tmp_path, "x.jsonl", lambda r: None))] for _ in (0, 1))
    p = tmp_path / name
    p.write_text("".join(json.dumps(r) + "\n" for r in [*a, *(r for r in b if r["trial"] not in short)]))
    return str(p)


def test_runs_20_sets_the_missing_runs_and_the_minimum_for_a_win(tmp_path):
    o = run(fixture("t1_host0.jsonl"), "--runs", "20").stdout
    assert "Missing runs (20 expected a trial): tokio-base 10, " in o and "Floor used: 1." in o and " ahead" not in o, o
    assert run(fixture("t1_host0.jsonl"), "--runs", "10").stdout == run(fixture("t1_host0.jsonl")).stdout
    full = run(twenty(tmp_path, "a.jsonl"), "--runs", "20").stdout
    assert "Missing runs" not in full and "tokio-final ahead" in full, full
    # Also without the option: 10 runs are too few beside trials with 20.
    for option in (["--runs", "20"], []):
        o = run(twenty(tmp_path, "b.jsonl", ("tokio-final",)), *option).stdout
        assert "Missing runs (20 expected a trial): tokio-final 10\n" in o and "tokio-final ahead" not in o and "smol-base ahead" in o, o


def test_runs_takes_10_or_20_and_only_for_t1():
    assert run(fixture("t1_host0.jsonl"), "--runs", "15").returncode == 2
    for mode in ("--t0", "--cal"):
        o = run(fixture("t0.jsonl"), mode, "--runs", "20")
        assert o.returncode == 2 and "--runs is for T1" in o.stderr, o.stderr


def test_a_step_that_timed_out_has_no_blocked_time(tmp_path):
    def last(blocked, achieved):
        return lambda r: {**r, "steps": [*r["steps"], {**r["steps"][0], "offered_rate": 20000, "achieved_rate": achieved, "passed": False,
                                                      "blocked_ms": blocked, "lag_p99": blocked, "recv_busy": .7}]} if r["trial"] == "smol-base" else r

    def line(path):
        return next(ln for ln in cal(path).splitlines() if ln.startswith("| smol-base |"))
    for blocked in (None, 0):
        assert line(cal_file(tmp_path, last(blocked, 0))).endswith("| ok | not known (1 of 1 timed out) | 0.70 |")
    assert line(cal_file(tmp_path, last(0, 900))).endswith("| ok | 0 | 0.70 |")
    # Three runs, one of which timed out: the median is over the other two.
    rows = [ln for b, a in ((None, 0), (100, 900), (300, 900)) for ln in open(cal_file(tmp_path, last(b, a)))]
    p = tmp_path / "three.jsonl"
    p.write_text("".join(dict.fromkeys(rows)))
    assert line(str(p)).endswith("| ok | 200 (1 of 3 timed out) | 0.70 |")
    # Null only where the step timed out, and T1 and T0 read such a file too.
    o = run(cal_file(tmp_path, last(None, 900)), "--cal")
    assert o.returncode == 1 and "blocked_ms is null" in o.stderr, o.stderr
    c = cal_file(tmp_path, last(None, 0))
    for mode in (trials_of(tmp_path, c), ["--t0"]):
        assert run(c, *mode).returncode == 0


# A step the server could not follow (A18): every condition holds. The figures are close to those of a calibration step.
BEHIND = {"lag_p99": 14_426_000, "blocked_ms": 3_878, "recv_busy": 0.48, "server_cpu_ms": 3_881, "wall_ms": 3_900}
NOT_BEHIND = [{"lag_p99": 4_000_000_000}, {"recv_busy": 0.81}, {"server_cpu_ms": 3_600}, {"achieved": 0.995}, {"blocked_ms": 0},
              {"wall_ms": None}, {"blocked_ms": None}, {"lag_p99": None}]


def late(trial, **other):
    """The lowest step that did not pass, of each run of one trial, was late; the binary marks the run."""
    fig = {**BEHIND, "achieved": 0.888, **other}

    def change(r):
        if r["trial"] == trial:
            r = {**r, "gen_limited": True, "steps": [dict(s) for s in r["steps"]]}
            s = max(r["steps"], key=lambda s: s["offered_rate"])   # the fixture's runs passed every step; this one did not
            s["passed"] = False
            s.update({k: v for k, v in fig.items() if k != "achieved"}, achieved_rate=fig["achieved"] * s["offered_rate"])
            if fig["blocked_ms"] is None:
                s["achieved_rate"] = 0
        return r
    return change


def test_a_late_step_of_a_server_that_did_not_read_is_no_generator_limit(tmp_path):
    out = cal(cal_file(tmp_path, late("monoio-base")))
    row = [ln for ln in out.splitlines() if ln.startswith("| monoio-base")][0]
    assert "| ok |" in row and "(A18, so MST1ms is measured and not a lower bound): monoio-base 1" in out, out


def test_each_condition_of_a18_is_needed(tmp_path):
    for other in NOT_BEHIND:
        out = cal(cal_file(tmp_path, late("monoio-base", **other)))
        row = [ln for ln in out.splitlines() if ln.startswith("| monoio-base")][0]
        assert "generator-limited" in row and "A18, so" not in out, (other, row)


def test_a18_needs_the_wall_time_so_an_older_record_keeps_its_mark(tmp_path):
    def old(r):
        r = late("monoio-base")(r)
        for s in r["steps"]:
            s.pop("wall_ms", None)
        return r
    assert "generator-limited" in cal(cal_file(tmp_path, old))


def test_a_late_curve_point_of_a_slow_server_is_kept_and_a_late_generator_drops_the_run(tmp_path):
    def point(**other):
        fig = {**BEHIND, "achieved": 0.888, **other}

        def change(r):
            if r["trial"] == "tokio-final":
                p = [p for p in r["points"] if p["name"] == "c90"][0]
                p.update(fig, achieved=fig["achieved"] * p["offered"], valid=False, p99=77_000_000)
                r["gen_invalid"], r["dropped"] = True, 1
            return r
        return change
    good = run(rewrite(tmp_path, "good.jsonl", point())).stdout
    assert "a late curve or ladder point is kept with its latency): tokio-final" in good, good
    assert "Dropped runs (generator lag over its limit): 0" in good and "77000.0" in good, good
    for other in NOT_BEHIND:
        if other == {"blocked_ms": None}:
            continue   # a point that timed out is valid already
        bad = run(rewrite(tmp_path, "bad.jsonl", point(**other))).stdout
        assert "Dropped runs (generator lag over its limit): 0" not in bad and "A18, so" not in bad, other


def test_no_ladder_from_fewer_than_five_runs_of_a_base(tmp_path):
    """A17 point 3: the median of the 5 T0 runs. The slowest runs are the ones most likely to be missing, and that would raise the ladder."""
    def short(how):
        left = [1]

        def change(r):
            if r["trial"] == "tokio-base" and left[0]:
                left[0] = 0
                r.update(how)
        return change
    o = run(rewrite(tmp_path, "h.jsonl", short({"gen_invalid": True}), "t0.jsonl"), "--t0").stdout
    assert "No ladder: it needs 5 usable runs of each base (tokio-base 4)." in o and "echo64r|" not in o, o
    assert "\necho64r|" in run(rewrite(tmp_path, "h.jsonl", short({}), "t0.jsonl"), "--t0").stdout


def test_a18_names_the_runs_by_their_line(tmp_path):
    p = cal_file(tmp_path, late("monoio-base"))
    lines = [n for n, ln in enumerate(open(p), 1) if json.loads(ln)["trial"] == "monoio-base"]
    out = cal(p)
    assert len(lines) == 2 and all(f"monoio-base 1 (line {n})" in out for n in lines), out


def test_a18_does_not_take_a_wall_time_of_0(tmp_path):
    out = cal(cal_file(tmp_path, late("monoio-base", wall_ms=0, server_cpu_ms=0)))
    assert "A18, so" not in out and "generator-limited" in out, out


def test_curve_points_of_a_run_where_no_rate_passed_are_left_out(tmp_path):
    """Their rate is a share of an MST1ms of 0, so the binary runs them at 1 request a second: fast answers that say nothing."""
    left = [1]

    def change(r):
        if r["trial"] == "tokio-base" and left[0]:
            left[0] = 0
            r["mst1ms"] = 0
            for p in r["points"]:
                p.update(p99=1_000_000_000)
    o = run(rewrite(tmp_path, "h.jsonl", change)).stdout
    assert "Left out, because no rate passed in the run: the points c25 to c90 and burst of tokio-base in 1 of 10 runs" in o, o
    before = run(fixture("t1_host0.jsonl")).stdout
    row = lambda text, name: [ln for ln in text.splitlines() if ln.startswith(f"| tokio-base | {name} |")]
    assert row(o, "ladder1") and row(o, "idle")
    # With every run at 0 there is no such point at all, and MST100us comes from idle and the ladder.
    o = run(rewrite(tmp_path, "h.jsonl", lambda r: r.update(mst1ms=0) if r["trial"] == "tokio-base" else None)).stdout
    assert row(before, "c90") and not row(o, "c90") and not row(o, "burst") and row(o, "idle") and row(o, "ladder4"), o


# ---- A20: stage nagle ----
NAGLE = {"smol-base": 1.0, "smol-twin": 1.0, "smol-nagle": 2.4, "smol-pin": 1.0, "smol-final": 2.4, "tokio-base": 1.0, "tokio-twin": 1.0,
         "tokio-nagle": 1.0, "glommio-base": 1.0, "glommio-twin": 1.0, "glommio-nagle": 1.0}


def settings(stage):
    """{trial: the ARL_KNOBS of its line in the trials file}."""
    lines = [ln.split("|") for ln in open(os.path.join(ROOT, "configs", "throughput", f"{stage}.trials")).read().splitlines() if ln and ln[0] != "#"]
    return {ln[0]: json.loads(ln[3].removeprefix("ARL_KNOBS=")) if ln[3].startswith("ARL_KNOBS=") else {} for ln in lines}


def nagle_file(tmp_path, name, factors=NAGLE, segs=lambda trial, point: 1.4 if trial in ("smol-nagle", "smol-final") else 2.0, change=lambda r, i: None):
    """20 runs of each trial, from one fixture record; segs gives the data segments per echo."""
    base = json.loads(open(fixture("t1_host0.jsonl")).readline())
    host = int(name[1])
    lines = []
    for t, f in factors.items():
        for i in range(20):
            r = json.loads(json.dumps(base))
            wobble = 1 + 0.001 * ((i * 7 + 3 * host + len(t)) % 11 - 5)
            r.update(trial=t, runtime=t.split("-")[0], mst1ms=100_000 * f * wobble + i / 1000 + host / 7, knobs=SETTINGS.get(t))
            r["points"].append(dict(r["points"][-1], name="burst-common", p99=50_000, offered=500_000, achieved=500_000))
            for p in r["points"]:
                p.update(echoes=1000, data_segs=round(1000 * segs(t, p["name"]) * wobble), all_segs=2500)
            change(r, i)
            lines.append(json.dumps(r) + "\n")
    p = tmp_path / name
    p.write_text("".join(lines))
    return str(p)


def test_nagle_prints_the_ten_registered_pairs_and_no_other(tmp_path):
    o = run(nagle_file(tmp_path, "h0.jsonl"), nagle_file(tmp_path, "h1.jsonl"), "--nagle")
    assert o.returncode == 0, o.stderr
    both = o.stdout.split("# Both hosts")[1].split("Are echoes merged?")[0]
    pairs = re.findall(r"^\| (\S+) over (\S+) \|", both, re.M)
    assert sorted(pairs) == sorted([("smol-nagle", "smol-base"), ("tokio-nagle", "tokio-base"), ("glommio-nagle", "glommio-base"), ("smol-pin", "smol-base"),
        ("smol-final", "smol-base"), ("smol-final", "smol-nagle"), ("smol-final", "smol-pin"), ("smol-nagle", "tokio-nagle"), ("smol-nagle", "glommio-nagle"),
        ("tokio-nagle", "glommio-nagle")]), pairs
    assert "Holm over 10 tests" in o.stdout and "Null server" not in o.stdout
    assert "smol-nagle: win, 2.4" in pair_line(both, "smol-nagle", "smol-base")
    assert "TCP_NODELAY is off in smol-nagle only" in pair_line(both, "smol-nagle", "smol-base")
    for a, b in (("tokio-nagle", "tokio-base"), ("smol-pin", "smol-base"), ("smol-final", "smol-nagle")):
        assert "could not tell" in pair_line(both, a, b), both


def test_nagle_needs_20_runs_and_every_twin(tmp_path):
    drop = nagle_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(gen_invalid=r["trial"] == "smol-nagle" and i == 0))
    o = run(drop, nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    assert "could not tell" in pair_line(o.split("Are echoes merged?")[0], "smol-nagle", "smol-base"), o
    fewer = {t: f for t, f in NAGLE.items() if t != "tokio-twin"}
    o = run(nagle_file(tmp_path, "h0.jsonl", fewer), nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    assert "Floor used: none" in o and "could not tell" in pair_line(o.split("Are echoes merged?")[0], "smol-nagle", "smol-base"), o
    # A trial that is not there is named, and the rest is still scored.
    fewer = {t: f for t, f in NAGLE.items() if t != "smol-pin"}
    o = run(nagle_file(tmp_path, "h0.jsonl", fewer), nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    assert "no records of smol-pin" in pair_line(o, "smol-pin", "smol-base") and "Missing runs (20 expected a trial): smol-pin 0" in o, o


def merging(text, pair, point):
    return next(ln for ln in text.split("Are echoes merged?")[1].splitlines() if ln.startswith(f"| {pair} | {point} |"))


def test_merging_is_shown_only_when_both_hosts_have_fewer_segments(tmp_path):
    a, b = nagle_file(tmp_path, "h0.jsonl"), nagle_file(tmp_path, "h1.jsonl")
    o = run(a, b, "--nagle").stdout
    for n in (1, 2, 3, 4):
        assert merging(o, "smol-nagle over smol-base", f"ladder{n}").endswith("shown: fewer segments on both hosts |"), o
        assert merging(o, "tokio-nagle over tokio-base", f"ladder{n}").endswith("| not shown |"), o
    assert re.search(r"^\| smol-nagle \| burst-common \| 20 \| 500,000 \| 1\.4\d\d \| 1\.\d+ to 1\.\d+ \| 2\.500 \|$", o, re.M), o
    # One host is not enough, and overlapping intervals are not either.
    o = run(a, nagle_file(tmp_path, "h1.jsonl", segs=lambda t, p: 2.0), "--nagle").stdout
    assert merging(o, "smol-nagle over smol-base", "ladder4").endswith("| not shown |"), o


def test_merging_in_bursts_is_a_second_reading_beside_the_one_at_the_ladder_rates(tmp_path):
    """A21. The rule is the same, and neither reading changes the other."""
    only = lambda points: lambda t, p: 1.5 if t == "smol-nagle" and p in points else 2.0
    files = lambda segs0, segs1: run(nagle_file(tmp_path, "h0.jsonl", segs=segs0), nagle_file(tmp_path, "h1.jsonl", segs=segs1), "--nagle").stdout
    pair, ladder, burst = "smol-nagle over smol-base", ("ladder1", "ladder2", "ladder3", "ladder4"), ("burst-common",)
    o = files(only(burst), only(burst))
    assert merging(o, pair, "burst-common").endswith("| shown in bursts: fewer segments on both hosts |"), o
    assert all(merging(o, pair, n).endswith("| not shown |") for n in ladder), o
    assert merging(o, "tokio-nagle over tokio-base", "burst-common").endswith("| not shown in bursts |"), o
    assert o.index("Are echoes merged?") < o.index("Are echoes merged in bursts?") and "says nothing about steady load" in o, o
    o = files(only(ladder), only(ladder))
    assert merging(o, pair, "burst-common").endswith("| not shown in bursts |") and merging(o, pair, "ladder4").endswith("| shown: fewer segments on both hosts |"), o
    o = files(only(burst), only(()))   # one host is not enough
    assert merging(o, pair, "burst-common").endswith("| not shown in bursts |"), o
    o = files(only(("c90", "burst")), only(("c90", "burst")))   # there the loads differ, so neither point gets a reading
    assert "shown: fewer" not in o and "shown in bursts: fewer" not in o, o


def test_points_without_counts_are_not_read_as_zero(tmp_path):
    def none(r, i):
        for p in r["points"]:
            p.update(data_segs=None, all_segs=None)
    o = run(nagle_file(tmp_path, "h0.jsonl", change=none), nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    assert merging(o, "smol-nagle over smol-base", "ladder1").endswith("| not tested |") and merging(o, "smol-nagle over smol-base", "burst-common").endswith("| not tested |") and "not counted" in o, o


def test_the_common_burst_is_no_mst100us_point(tmp_path):
    """Its p99 is under 100 us and its rate is the highest here, but a burst is not a steady rate."""
    o = run(nagle_file(tmp_path, "h0.jsonl"), "--nagle").stdout
    assert "| smol-base | burst-common | 500,000 |" in o and "- smol-base: 500,000 ops/s" not in o, o


def test_nagle_takes_no_runs_option():
    o = run(fixture("t1_host0.jsonl"), "--nagle", "--runs", "10")
    assert o.returncode == 2 and "--runs is for T1" in o.stderr, o.stderr


def both_files(tmp_path, factors=NAGLE, **how):
    return run(nagle_file(tmp_path, "h0.jsonl", factors, **how), nagle_file(tmp_path, "h1.jsonl", factors, **how), "--nagle").stdout


def claim(text, a, b):
    """The line of a pair in the table over both hosts."""
    return pair_line(text.split("# Both hosts")[1].split("Are echoes merged?")[0], a, b)


def timed_out(trial, point, runs):
    """That point of the first runs of a trial as the binary records it when the step timed out: nothing achieved, all lost, no counts."""
    def change(r, i):
        for p in r["points"]:
            if r["trial"] == trial and p["name"] == point and i < runs:
                p.update(achieved=0, lost=1000, p50=2 ** 64 - 1, p75=2 ** 64 - 1, p99=2 ** 64 - 1, blocked_ms=None, lag_p99=None, echoes=0, data_segs=None, all_segs=None)
    return change


def test_the_merging_tables_say_how_many_runs_have_a_count(tmp_path):
    pair = "smol-nagle over smol-base"
    o = both_files(tmp_path)
    for point in ("ladder4", "burst-common"):
        assert "| 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 |" in merging(o, pair, point), o
    assert "timed out" not in o and "fewer runs than" not in o, o
    # The rule for "shown" stays (A20, point 6), so 5 runs are enough for it, and the line says that it rests on 5 and why.
    for trial, cells in (("smol-base", "20 of 20 / 5 of 20 (15 timed out)"), ("smol-nagle", "5 of 20 (15 timed out) / 20 of 20")):
        for point, word in (("ladder4", "shown"), ("burst-common", "shown in bursts")):
            o = both_files(tmp_path, change=timed_out(trial, point, 15))
            ln = merging(o, pair, point)
            assert f"| {cells}; {cells} |" in ln and ln.endswith(f"| {word}: fewer segments on both hosts, on fewer runs than the 20 registered |"), ln
            assert "the runs where the server was furthest behind are not in these medians" in o, o
            assert "of 20 (" not in merging(o, pair, "ladder1") and "fewer runs than" not in merging(o, pair, "ladder1"), o
    ln = merging(both_files(tmp_path, change=timed_out("tokio-base", "ladder4", 1)), "tokio-nagle over tokio-base", "ladder4")
    assert "19 of 20 (1 timed out)" in ln and ln.endswith("| not shown, on fewer runs than the 20 registered |"), ln


def test_a_missing_count_has_the_reason_that_the_records_give(tmp_path):
    """Only a step that timed out is called that; one host short is said for that host."""
    def change(r, i):
        if r["trial"] == "smol-base" and i < 3:
            r["gen_invalid"] = True
        if r["trial"] == "smol-base" and i == 3:
            next(p for p in r["points"] if p["name"] == "ladder4").update(data_segs=None, all_segs=None)
        if r["trial"] == "smol-base" and i in (4, 5):
            timed_out("smol-base", "ladder4", 20)(r, i)
    o = run(nagle_file(tmp_path, "h0.jsonl", change=change), nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    assert "| 20 of 20 / 14 of 20 (2 timed out, 3 dropped, 1 without a count); 20 of 20 / 20 of 20 |" in merging(o, "smol-nagle over smol-base", "ladder4"), o
    fewer = {t: f for t, f in NAGLE.items() if t != "smol-nagle"}
    o = run(nagle_file(tmp_path, "h0.jsonl", fewer), nagle_file(tmp_path, "h1.jsonl"), "--nagle").stdout
    ln = merging(o, "smol-nagle over smol-base", "ladder4")
    assert "| 0 of 20 (20 with no record) / 20 of 20; 20 of 20 / 20 of 20 |" in ln and ln.endswith("| not tested |"), ln


def test_segments_need_five_runs_with_a_count(tmp_path):
    pair = "smol-nagle over smol-base"
    for point in ("ladder4", "burst-common"):
        ln = merging(both_files(tmp_path, change=timed_out("smol-nagle", point, 16)), pair, point)
        assert "4 of 20 (16 timed out)" in ln and ln.endswith("| not tested |"), ln


def test_merging_compares_the_intervals_and_not_the_medians(tmp_path):
    """On both hosts the median of the trial is the lower one, and its interval reaches into that of its base."""
    def change(r, i):
        for p in r["points"]:
            if r["trial"] in ("smol-nagle", "smol-base"):
                p["data_segs"] = (1960 if r["trial"] == "smol-nagle" else 2000) + 20 * (i - 10)
    o = both_files(tmp_path, change=change)
    for point, says in (("ladder4", "| not shown |"), ("burst-common", "| not shown in bursts |")):
        ln = merging(o, "smol-nagle over smol-base", point)
        spreads = [tuple(map(float, x)) for x in re.findall(r"([\d.]+) \(([\d.]+) to ([\d.]+)\)", ln)]
        assert len(spreads) == 4, ln
        for (low, _, end), (high, start, _) in (spreads[:2], spreads[2:]):
            assert low < high and end > start, ln   # the case is the one named above
        assert ln.endswith(says), ln


def test_nagle_with_19_runs_of_every_trial_has_no_win(tmp_path):
    """A launch cut short for all trials alike: no trial has more runs than another, so only the registered number shows it."""
    assert "smol-nagle: win" in claim(both_files(tmp_path), "smol-nagle", "smol-base")
    o = both_files(tmp_path, change=lambda r, i: r.update(gen_invalid=i == 0))
    assert "win" not in claim(o, "smol-nagle", "smol-base") and "could not tell" in claim(o, "smol-nagle", "smol-base"), o


def test_a_win_needs_the_low_end_above_5_percent(tmp_path):
    for factor, says in ((1.03, "could not tell"), (1.08, "smol-nagle: small win")):
        o = both_files(tmp_path, NAGLE | {"smol-nagle": factor})
        floors = [float(x) for x in re.findall(r"^Floor used: ([\d.]+)$", o, re.M)]
        assert len(floors) == 2 and max(floors) < 1.02, o   # so the floor does not decide here
        assert says in claim(o, "smol-nagle", "smol-base"), o


def test_a_win_needs_the_low_end_above_the_twin_floor(tmp_path):
    for twin, says in ((1.15, "could not tell"), (1.0, "smol-nagle: small win")):   # the floor of the noisiest runtime counts for all
        o = both_files(tmp_path, NAGLE | {"smol-nagle": 1.10, "tokio-twin": twin})
        assert says in claim(o, "smol-nagle", "smol-base"), o


def burst_p99(us, lost=()):
    def change(r, i):
        r["points"][-1].update(p99=round(us.get(r["trial"], 50) * 1000), lost=7 if r["trial"] in lost else 0)
    return change


def test_the_p99_at_the_common_burst_stands_beside_every_gain(tmp_path):
    """A20, point 7: a higher one is named."""
    o = both_files(tmp_path, change=burst_p99({"smol-nagle": 210}))
    text = "p99 at burst-common 210.0 us, smol-base 50.0 us: HIGHER"
    ln = claim(o, "smol-nagle", "smol-base")
    assert "smol-nagle: win" in ln and f"; host 0: {text}; host 1: {text} |" in ln, ln
    for host in o.split("# Both hosts")[0].split("# Throughput, host file")[1:]:
        assert f"smol-nagle ahead; TCP_NODELAY is off in smol-nagle only, see its latency curve; {text} |" in pair_line(host[host.index("Pairs, Holm"):], "smol-nagle", "smol-base"), host
    # Every gain has it, and one that is not higher says so. Where the second of a pair gains, the figures are named from its side.
    assert claim(o, "smol-final", "smol-pin").count("p99 at burst-common 50.0 us, smol-pin 50.0 us: not higher") == 2, o
    o = both_files(tmp_path, NAGLE | {"smol-nagle": 1.0, "glommio-nagle": 2.4}, change=burst_p99({"glommio-nagle": 80}))
    assert claim(o, "smol-nagle", "glommio-nagle").count("p99 at burst-common 80.0 us, smol-nagle 50.0 us: HIGHER") == 2, o
    # No gain, nothing to stand beside.
    assert "could not tell" in claim(o, "smol-pin", "smol-base") and "p99" not in claim(o, "smol-pin", "smol-base"), o


def test_the_p99_beside_a_gain_with_lost_requests_or_no_figure(tmp_path):
    """With requests lost the p99 is a lower bound: enough to say that the gainer's is higher, not that it is not."""
    line = lambda **how: claim(both_files(tmp_path, **how), "smol-nagle", "smol-base")
    assert ">= 210.0 us, smol-base 50.0 us: HIGHER" in line(change=burst_p99({"smol-nagle": 210}, ["smol-nagle"]))
    assert ">= 40.0 us, smol-base 50.0 us: cannot say" in line(change=burst_p99({"smol-nagle": 40}, ["smol-nagle"]))
    assert "210.0 us, smol-base >= 50.0 us: cannot say" in line(change=burst_p99({"smol-nagle": 210}, ["smol-base"]))
    assert "40.0 us, smol-base >= 50.0 us: not higher" in line(change=burst_p99({"smol-nagle": 40}, ["smol-base"]))
    assert "p99 at burst-common no figure, smol-base 50.0 us: HIGHER" in line(change=timed_out("smol-nagle", "burst-common", 20))
    gone = line(change=lambda r, i: r["points"].pop() if r["trial"] == "smol-base" else None)
    assert "smol-nagle: win" in gone and "p99 at burst-common 50.0 us, smol-base not measured: cannot say" in gone, gone


def test_the_p99_beside_a_gain_says_how_many_runs_it_rests_on(tmp_path):
    """Only where they are fewer than the 20 registered, for each trial by itself."""
    def without(trial, runs):
        return lambda r, i: r["points"].pop() if r["trial"] == trial and i < runs else None
    line = lambda **how: claim(both_files(tmp_path, **how), "smol-nagle", "smol-base")
    assert "p99 at burst-common 50.0 us (2 of 20 runs), smol-base 50.0 us: not higher" in line(change=without("smol-nagle", 18))
    assert "p99 at burst-common 50.0 us, smol-base 50.0 us (19 of 20 runs): not higher" in line(change=without("smol-base", 1))
    assert "of 20 runs" not in line()
    # A run whose step timed out has a point, with every request lost: it counts.
    assert "of 20 runs" not in line(change=timed_out("smol-nagle", "burst-common", 3))


def test_the_registered_number_of_runs_is_not_the_largest_count_of_a_trial(tmp_path):
    """One record too many of smol-pin changes no text about the other trials."""
    def extra(name, **how):
        path = nagle_file(tmp_path, name, **how)
        more = next(r for ln in open(path).read().splitlines() if (r := json.loads(ln))["trial"] == "smol-pin")
        more["mst1ms"] += 1   # a run of its own: the same record twice is refused
        with open(path, "a") as f:
            f.write(json.dumps(more) + "\n")
        return path
    o = run(extra("h0.jsonl"), extra("h1.jsonl"), "--nagle").stdout
    ln = merging(o, "smol-nagle over smol-base", "ladder4")
    assert "| 20 of 20 / 20 of 20; 20 of 20 / 20 of 20 |" in ln and ln.endswith("| shown: fewer segments on both hosts |"), ln
    assert "of 21 runs" not in o and "21 registered" not in o, o
    short = timed_out("smol-base", "ladder4", 1)
    o = run(extra("h0.jsonl", change=short), extra("h1.jsonl", change=short), "--nagle").stdout
    assert merging(o, "smol-nagle over smol-base", "ladder4").endswith("on fewer runs than the 20 registered |"), o


def test_the_joint_report_has_the_p99_of_each_host(tmp_path):
    files = [nagle_file(tmp_path, f"h{h}.jsonl", change=burst_p99({"smol-nagle": us})) for h, us in ((0, 210), (1, 40))]
    ln = claim(run(*files, "--nagle").stdout, "smol-nagle", "smol-base")
    assert "; host 0: p99 at burst-common 210.0 us, smol-base 50.0 us: HIGHER; host 1: p99 at burst-common 40.0 us, smol-base 50.0 us: not higher |" in ln, ln


# ---- A23: stage rounds ----
ROUNDS = {**{f"{r}-{k}": 1.0 for r in ("tokio", "smol", "monoio", "glommio", "compio") for k in ("base", "twin")},
          **dict.fromkeys(("tokio-ct", "tokio-workers4", "tokio-ei255", "tokio-gqi127", "smol-threads4", "monoio-legacy", "monoio-sqpoll", "monoio-defer", "monoio-entries4096",
                           "glommio-preempt1ms", "glommio-spin10", "glommio-spin32", "compio-ei1", "compio-ei512", "compio-ei153"), 1.0),
          "tokio-ct": 1.3, "compio-ei1": 0.5}


SETTINGS = settings("nagle") | settings("rounds") | settings("rt2")


def rounds_file(tmp_path, name, factors=ROUNDS, change=lambda r, i: None):
    """As T0 records: the search and no curve."""
    return nagle_file(tmp_path, name, factors, change=lambda r, i: (r.update(points=[]), change(r, i)))


def test_rounds_pairs_are_those_of_the_trials_file_each_over_its_own_base(tmp_path):
    o = run(rounds_file(tmp_path, "h0.jsonl"), rounds_file(tmp_path, "h1.jsonl"), "--rounds")
    assert o.returncode == 0, o.stderr
    both = o.stdout.split("# Both hosts")[1]
    lines = [ln.split("|")[0] for ln in open(os.path.join(ROOT, "configs", "throughput", "rounds.trials")) if ln[0] not in "#\n"]
    want = [(t, t.split("-")[0] + "-base") for t in lines if not t.endswith(("-base", "-twin"))]
    assert len(want) == 15 and sorted(re.findall(r"^\| (\S+) over (\S+) \|", both, re.M)) == sorted(want), both
    assert "Holm over 15 tests" in o.stdout and "Missing runs" not in o.stdout
    assert "tokio-ct: win, 1.3" in pair_line(both, "tokio-ct", "tokio-base")
    assert "compio-base: win, 2.0" in pair_line(both, "compio-ei1", "compio-base")   # the setting is slower
    assert "could not tell" in pair_line(both, "glommio-spin10", "glommio-base")


def test_rounds_prints_nothing_that_needs_a_curve_and_reads_cpu_at_the_best_step(tmp_path):
    o = run(rounds_file(tmp_path, "h0.jsonl"), rounds_file(tmp_path, "h1.jsonl"), "--rounds").stdout
    for no in ("Curve and ladder", "TCP segments", "Are echoes merged", "burst-common", "c90", "Null server", "not compared"):
        assert no not in o, no
    assert "CPU figures at the highest step passed" in o
    # over 1.25 times the server CPU is scaling here too
    more = lambda r, i: [s.update(server_cpu_ms=2 * s["server_cpu_ms"]) for s in r["steps"]] if r["trial"] == "tokio-ct" else None
    o = run(rounds_file(tmp_path, "h0.jsonl", change=more), rounds_file(tmp_path, "h1.jsonl", change=more), "--rounds").stdout
    assert "scaling, not a speed-up" in pair_line(o.split("# Both hosts")[1], "tokio-ct", "tokio-base"), o


def test_rounds_needs_20_runs_and_every_twin(tmp_path):
    short = lambda r, i: r.update(gen_invalid=r["trial"] == "tokio-ct" and i == 0)
    o = run(rounds_file(tmp_path, "h0.jsonl", change=short), rounds_file(tmp_path, "h1.jsonl"), "--rounds").stdout
    assert "could not tell" in pair_line(o.split("# Both hosts")[1], "tokio-ct", "tokio-base"), o
    fewer = {t: f for t, f in ROUNDS.items() if t != "glommio-twin"}
    o = run(rounds_file(tmp_path, "h0.jsonl", fewer), rounds_file(tmp_path, "h1.jsonl"), "--rounds").stdout
    assert "Floor used: none" in o and "could not tell" in pair_line(o.split("# Both hosts")[1], "tokio-ct", "tokio-base"), o


def rounds_both(tmp_path, **how):
    return run(rounds_file(tmp_path, "h0.jsonl", **how), rounds_file(tmp_path, "h1.jsonl", **how), "--rounds")


def test_rounds_with_19_runs_of_every_trial_has_no_win(tmp_path):
    """A launch cut short for all trials alike: no trial has more runs than another, so only the registered number shows it."""
    line = lambda o: pair_line(o.split("# Both hosts")[1], "tokio-ct", "tokio-base")
    assert "tokio-ct: win" in line(rounds_both(tmp_path).stdout)
    o = rounds_both(tmp_path, change=lambda r, i: r.update(gen_invalid=i == 0)).stdout
    assert "win" not in line(o) and "could not tell" in line(o), o


def test_rounds_reads_cpu_at_the_highest_step_passed(tmp_path):
    """Not at the last step passed, which can be a lower one, and not at a higher step that did not pass."""
    def change(r, i):
        if r["trial"] == "tokio-ct":
            top = max((s for s in r["steps"] if s["passed"]), key=lambda s: s["offered_rate"])
            r["steps"] = [dict(top, server_cpu_ms=777), dict(top, offered_rate=2 * top["offered_rate"], passed=False, server_cpu_ms=999),
                          dict(top, offered_rate=top["offered_rate"] / 2, server_cpu_ms=333)]
    ln = pair_line(rounds_both(tmp_path, change=change).stdout.split("# Both hosts")[1], "tokio-ct", "tokio-base")
    assert ln.split(" | ")[3].count("777 / ") == 2 and "999" not in ln and "333" not in ln, ln


def test_a_run_with_other_settings_than_its_trial_is_refused(tmp_path):
    def wrong(trial, **what):
        return lambda r, i: r.update(what) if r["trial"] == trial and i == 3 else None
    for trial, what in (("compio-ei512", {"knobs": {"event_interval": 153}}), ("monoio-sqpoll", {"knobs": {}}), ("compio-base", {"knobs": {"event_interval": 1}}),
                        ("smol-threads4", {"runtime": "tokio"}), ("monoio-defer", {"knobs": {"defer_taskrun": 1}})):
        o = run(rounds_file(tmp_path, "h0.jsonl", change=wrong(trial, **what)), "--rounds")
        assert o.returncode == 1 and o.stdout == "" and re.search(rf"h0\.jsonl:\d+: {trial} ran with ", o.stderr) and "Traceback" not in o.stderr, (trial, o.stderr)
    o = run(nagle_file(tmp_path, "h0.jsonl", change=wrong("smol-pin", knobs={})), "--nagle")
    assert o.returncode == 1 and "smol-pin ran with " in o.stderr, o.stderr


def test_a_setting_that_no_record_holds_is_named_in_the_report(tmp_path):
    text = "Not recorded by the binary, so not checked against the trials file: smol-threads4 (SMOL_THREADS=4)"
    o = rounds_both(tmp_path).stdout
    assert o.count("Not recorded") == o.count(text) == 2, o   # once a host
    o = run(rounds_file(tmp_path, "h0.jsonl", change=lambda r, i: r.pop("knobs") if r["trial"] == "compio-ei1" else None), "--rounds").stdout
    assert "smol-threads4 (SMOL_THREADS=4)" in o and "compio-ei1 (ARL_KNOBS in 20 runs)" in o, o
    assert "Not recorded" not in both_files(tmp_path)


def test_rounds_takes_no_other_number_of_runs(tmp_path):
    o = run(rounds_file(tmp_path, "h0.jsonl"), "--rounds", "--runs", "10")
    assert o.returncode == 2 and "--runs is for T1" in o.stderr


# ---- A22: stage rt2 ----
def rt2_trials():
    return [ln.split("|")[0] for ln in open(os.path.join(ROOT, "configs", "throughput", "rt2.trials")) if ln[0] not in "#\n"]


def rt2_file(tmp_path, name, factors=(), change=lambda r, i: None):
    """As T1 records: with the curve, without the burst of A20."""
    f = {**dict.fromkeys(rt2_trials(), 1.0), **dict(factors)}
    return nagle_file(tmp_path, name, f, change=lambda r, i: (r.update(points=[p for p in r["points"] if p["name"] != "burst-common"]), change(r, i)))


def test_rt2_pairs_and_a_floor_from_its_two_twins(tmp_path):
    fast = {"rt2-base": 1.3, "rt2-twin": 1.3, "rt2-noahead": 1.3, "smol-pin": 1.6}
    o = run(rt2_file(tmp_path, "h0.jsonl", fast), rt2_file(tmp_path, "h1.jsonl", fast), "--rt2")
    assert o.returncode == 0, o.stderr
    both = o.stdout.split("# Both hosts")[1]
    pairs = re.findall(r"^\| (\S+) over (\S+) \|", both, re.M)
    assert len(pairs) == len(set(pairs)) == 26 and {t for p in pairs for t in p} == set(rt2_trials()) - {"tokio-twin", "rt2-twin"}, pairs
    assert "Holm over 26 tests" in o.stdout and "Missing runs" not in o.stdout and "Floor used: none" not in o.stdout
    assert re.findall(r"Twin floor, (\S+) over", o.stdout) == ["tokio-twin", "rt2-twin"] * 2
    assert "rt2-base: win, 1.3" in pair_line(both, "rt2-base", "glommio-awake")
    assert "smol-pin: " in pair_line(both, "rt2-base", "smol-pin")   # a loss is printed as the other one's win
    assert "could not tell" in pair_line(both, "rt2-park", "tokio-base")
    assert "Curve and ladder" in o.stdout
    for no in ("TCP segments", "Are echoes merged", "burst-common", "Null server"):
        assert no not in o.stdout, no


def test_every_trial_of_a22_has_tcp_nodelay_on():
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import rt2_trials as t
    for stage in ("latency", "t2o", "tput"):
        assert t.main(["check", stage]) == 0
        for text in t.files(stage).values():
            assert "TCP_NODELAY is on in every trial" in text and "NODELAY=0" not in text and "nodelay" not in text, stage
    for env in ("ARL_SMOL_NODELAY=0", 'ARL_KNOBS={"nodelay":false}'):
        try:
            t.text(["head"], [("smol-x", "smol", env)], ())
        except SystemExit as e:
            assert "TCP_NODELAY is off in smol-x" in str(e)
        else:
            raise AssertionError(env)


def test_rt2_makes_no_claim_without_a_twin_or_with_a_base_missing(tmp_path):
    for gone in ("rt2-twin", "tokio-twin", "compio-base"):
        f = {t: 1.0 for t in rt2_trials() if t != gone} | {"rt2-base": 1.3}
        change = lambda r, i: r.update(points=[p for p in r["points"] if p["name"] != "burst-common"])
        hosts = [nagle_file(tmp_path, f"h{h}-{gone}.jsonl", f, change=change) for h in (0, 1)]
        o = run(*hosts, "--rt2").stdout
        assert "Floor used: none" in o and "could not tell" in pair_line(o.split("# Both hosts")[1], "rt2-base", "tokio-base"), gone


def test_rt2_with_half_of_the_registered_runs_has_no_win(tmp_path):
    """All trials alike stop after 10 runs, as on a host that was cut off, so no trial is shorter than another one."""
    halves = []
    for h in (0, 1):
        lines = open(rt2_file(tmp_path, f"h{h}.jsonl", {"rt2-base": 1.3, "rt2-twin": 1.3, "rt2-noahead": 1.3})).read().splitlines(keepends=True)
        p = tmp_path / f"half{h}.jsonl"
        p.write_text("".join(ln for i, ln in enumerate(lines) if i % 20 < 10))
        halves.append(str(p))
    o = run(*halves, "--rt2").stdout
    assert "Missing runs (20 expected a trial): tokio-base 10, " in o and "could not tell" in pair_line(o.split("# Both hosts")[1], "rt2-base", "tokio-base"), o


def test_rt2_ahead_on_one_host_only_is_no_win(tmp_path):
    """rt2-noahead is as fast as rt2-base, so the read-ahead rule of A22 point 5 holds nothing back and only the second host stands in the way."""
    fast = {"rt2-base": 1.3, "rt2-twin": 1.3, "rt2-noahead": 1.3}
    for h, (one, two) in enumerate(((fast, {}), ({}, fast))):
        o = run(rt2_file(tmp_path, "h0.jsonl", one), rt2_file(tmp_path, "h1.jsonl", two), "--rt2").stdout
        assert "could not tell" in pair_line(o.split("# Both hosts")[1], "rt2-base", "tokio-base"), o
        ahead = pair_line(o.split("# Both hosts")[0].split("# Throughput, host file ")[h + 1], "rt2-base", "tokio-base")
        assert "| rt2-base ahead" in ahead and "not ahead" not in ahead, ahead   # on the fast host the lead counts


# ---- A26: stage options ----
def lines_of(stage):
    """{trial: (server, settings)} of a trials file."""
    rows = [ln.strip().split("|") for ln in open(os.path.join(ROOT, "configs", "throughput", f"{stage}.trials")) if ln[0] not in "#\n"]
    return {r[0]: (r[2], settings(stage)[r[0]]) for r in rows}


OPTIONS = lines_of("options")
RIVALS = ("smol", "tokio", "glommio", "monoio", "compio")
OFF = {r: "smol-final" if r == "smol" else f"{r}-nagle" for r in RIVALS}   # the rival's trial with TCP_NODELAY off
JOINED = {r: "tokio-joined" if r == "tokio" else f"{r}-buffered" for r in RIVALS}   # and the one with joined writes
WON = {"rt2-nagle": 1.3, "rt2-nagle-noahead": 1.3}   # a lead over every rival trial that is left at 1.0
POINTS = ("ladder1", "ladder2", "ladder3", "burst-common")
UNCLAIMED = "; no claim over smol, whose connections run without a LocalExecutor (A22, point 5)"   # only beside a lead of rt2


def options_file(tmp_path, name, factors=(), change=lambda r, i: None, gone=()):
    def as_run(r, i):
        runtime, knobs = OPTIONS[r["trial"]]
        r.update(runtime=runtime, knobs=knobs, rep=i + 1)   # the host adds the round to each line of this stage
        change(r, i)
    return nagle_file(tmp_path, name, {**{t: 1.0 for t in OPTIONS if t not in gone}, **dict(factors)}, change=as_run)


def kept(f, key, copy=lambda x: x):
    """f, worked out once for the same input. Its random numbers start from a seed in the input, so the answer is the same each time."""
    known = {}
    def call(*args):
        k = key(*args)
        if k not in known:
            known[k] = f(*args)
        return copy(known[k])
    return call


@functools.cache
def scorer():
    """The scorer in this process. A report of A26 has 60 pairs, 25 s of permutations, and most of them are the same in every test."""
    spec = importlib.util.spec_from_file_location("tput_verdict_kept", SCRIPT)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    m.boot_ci = kept(m.boot_ci, lambda a, b, rng: (tuple(a), tuple(b), rng.getstate()))   # compare() needs its random numbers for nothing after this
    m.compare = kept(m.compare, lambda a, b, key: (tuple(a), tuple(b), key), copy=lambda c: c and dict(c))
    m.interval = kept(m.interval, lambda x, key: (tuple(x), key))
    return m


def fast(*args):
    """As run(), through scorer()."""
    out, err, code, argv = io.StringIO(), io.StringIO(), 0, sys.argv
    sys.argv = [SCRIPT, *args]
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            scorer().main()
    except SystemExit as e:
        code = e.code if isinstance(e.code, int) else 1
        err.write("" if isinstance(e.code, int) else str(e.code))
    finally:
        sys.argv = argv
    return subprocess.CompletedProcess(args, code, out.getvalue(), err.getvalue())


def options(tmp_path, one=(), two=None, change=lambda r, i: None, gone=()):
    """The report over two hosts; `two` gives the second host other factors than the first."""
    o = fast(options_file(tmp_path, "h0.jsonl", one, change, gone), options_file(tmp_path, "h1.jsonl", one if two is None else two, change, gone), "--options")
    assert o.returncode == 0, o.stderr
    return o.stdout


def part(text, title):
    """{the words of the first cell: all cells} of one table of A26, without its heading."""
    rows = [ln for ln in text.split(f"### {title}")[1].split("###")[0].splitlines() if ln.startswith("| ")][1:]
    return {tuple(ln.split("|")[1].split()): [c.strip() for c in ln.split("|")[1:-1]] for ln in rows}


def like(text, a, b):
    return part(text, "Like against like")[a, "over", b][-1]


def best(text, rival):
    return part(text, "Best against best")[(rival,)][-1]


def near_smol(text, option):
    return part(text, "Competitive with smol")[option, "over", {"rt2-nagle": "smol-final", "rt2-buffered": "smol-buffered"}[option]][-1]


def cost(text, option):
    return next(ln for ln in text.split("### Cost")[1].splitlines() if ln.startswith(f"- {option}: ")).removeprefix(f"- {option}: ")


def test_options_trials_give_every_rival_what_rt2_gets():
    assert set(OPTIONS) == {"rt2-base", "rt2-twin", "rt2-nagle", "rt2-nagle-noahead", "rt2-buffered", "smol-final-twin", *OFF.values(), *JOINED.values()}
    assert len(OPTIONS) == 16
    for r, off, joined in (*((r, OFF[r], JOINED[r]) for r in RIVALS), ("rt2", "rt2-nagle", "rt2-buffered")):
        (server, a), (buffered, b) = OPTIONS[off], OPTIONS[joined]
        assert (server, buffered) == (r, joined) and a == {**b, "nodelay": False} and "nodelay" not in b, r
    assert OPTIONS["rt2-nagle-noahead"] == ("rt2", {**OPTIONS["rt2-nagle"][1], "read_ahead": False})
    assert OPTIONS["rt2-twin"] == OPTIONS["rt2-base"] == ("rt2", {"pin_core": 3}) and OPTIONS["smol-final-twin"] == OPTIONS["smol-final"] == lines_of("nagle")["smol-final"]
    # Each rival's best throughput so far: tokio and monoio from A23, compio's final of T1, glommio as in A20.
    assert OPTIONS["tokio-joined"][1] == lines_of("rounds")["tokio-ei255"][1] and OPTIONS["monoio-buffered"][1] == lines_of("rounds")["monoio-legacy"][1]
    assert OPTIONS["compio-buffered"][1] == {"event_interval": 256, "pin_core": 3} and OPTIONS["glommio-nagle"] == lines_of("nagle")["glommio-nagle"]


def test_options_page_launcher_and_host_name_the_same_run():
    """The page is read here, so a number that is changed in one place only fails."""
    page = open(os.path.join(ROOT, "docs", "round3-registration.md")).read().split("## Amendment A26:")[1].split("\n## ")[0]
    trials, features = re.search(r"\*\*Trials\*\*, (\d+), stage `options`, one binary with the features `([^`]+)`", page).groups()
    workload, hosts, kind, runs = re.search(r"\*\*Runs\.\*\* `(\w+)`, (\d) x (\S+), (\d+) runs a trial", page).groups()
    low, high, limit = re.search(r"estimate is \$([\d.]+) to \$([\d.]+), the limit \$(\d+)", page).groups()
    env = {k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "TMPDIR")}
    env.update(ROUND="tput", TPUT_STAGE="options", WORKLOADS=workload, AWS_ENV_FILE=os.devnull)
    p = subprocess.run(["bash", "scripts/round2_launch.sh", "plan"], cwd=ROOT, env=env, capture_output=True, text=True)
    assert p.returncode == 0 and not p.stderr, p.stderr
    for text in (f" type={kind} hosts={hosts} ", f" cap=${limit} total ", f" runs/cell={runs}\n", f" trials={trials} ", f' workloads="{workload}" '):
        assert text in p.stdout, (text, p.stdout)
    assert float(low) <= float(re.search(r"est_cost_usd=([\d.]+)", p.stdout)[1]) <= float(high), p.stdout
    host = open(os.path.join(ROOT, "scripts", "round2_user_data.sh")).read()
    assert re.findall(r"= tput:options \]; then (.*)", host) == [f"cargo build --release --locked --features {features}"]
    rows = [ln.split("|") for ln in open(os.path.join(ROOT, "configs", "throughput", "options.trials")) if ln[0] not in "#\n"]
    assert {r[1] for r in rows} == {"target/release/async-runtime-latency"}


def test_options_pairs_and_a_floor_from_its_two_twins(tmp_path):
    o = options(tmp_path)
    both = o.split("# Both hosts")[1].split("### ")[0]
    pairs = re.findall(r"^\| (\S+) over (\S+) \|", both, re.M)
    rivals = [*OFF.values(), *JOINED.values()]
    assert sorted(pairs) == sorted(itertools.product(("rt2-nagle", "rt2-nagle-noahead", "rt2-buffered"), rivals)), pairs
    assert o.count("Holm over 30 tests") == 2 and "Missing runs" not in o and "Null server" not in o
    assert re.findall(r"Twin floor, (\S+ over \S+):", o) == ["rt2-twin over rt2-base", "smol-final-twin over smol-final"] * 2
    assert {best(o, r) for r in RIVALS} == {"level"} and "NO RESULT" not in o, o
    assert set(part(o, "Like against like")) == {(a, "over", b) for r in RIVALS for a, b in (("rt2-nagle", OFF[r]), ("rt2-buffered", JOINED[r]))}
    for text in ("exploratory", "tick to order"):
        assert text in o, text
    # The other tests of this stage run the scorer in this process with its statistics kept. It prints what the command prints.
    assert run(str(tmp_path / "h0.jsonl"), str(tmp_path / "h1.jsonl"), "--options").stdout == o


def test_a_lead_of_rt2_nagle_needs_the_control_without_read_ahead(tmp_path):
    o = options(tmp_path, WON)
    assert all(like(o, "rt2-nagle", OFF[r]) == "ahead" + UNCLAIMED * (r == "smol") for r in RIVALS), o
    o = options(tmp_path, {"rt2-nagle": 1.3})
    for r in RIVALS:
        assert like(o, "rt2-nagle", OFF[r]) == "level" and best(o, r) == "level", o
    for text in (o.split("# Both hosts")[0], o.split("### ")[0]):   # the reason stands in the table of each host and in that of both
        assert "not ahead: rt2-nagle-noahead does not have this lead" in pair_line(text, "rt2-nagle", "tokio-nagle"), text
    # On one host only is not enough, and the control is asked on each host.
    assert like(options(tmp_path, WON, {"rt2-nagle": 1.3}), "rt2-nagle", "smol-final") == "level"
    # The control is for rt2-nagle only: joined writes read ahead on every side, and a rival's lead needs no control.
    assert like(options(tmp_path, {"rt2-buffered": 1.3}), "rt2-buffered", "tokio-joined") == "ahead"
    assert like(options(tmp_path, {"tokio-nagle": 1.3, "rt2-nagle-noahead": 1.3}), "rt2-nagle", "tokio-nagle") == "behind"


def test_best_against_best_needs_one_named_option_ahead_of_both_on_both_hosts(tmp_path):
    o = options(tmp_path, WON)
    assert best(o, "smol") == "ahead: rt2-nagle over smol-final and smol-buffered" + UNCLAIMED and best(o, "compio") == "ahead: rt2-nagle over compio-nagle and compio-buffered", o
    assert best(options(tmp_path, {**WON, "rt2-buffered": 1.3}), "tokio") == "ahead: rt2-nagle and rt2-buffered, each over tokio-nagle and tokio-joined"
    # Ahead of its like alone is not ahead of both.
    o = options(tmp_path, {**WON, "rt2-buffered": 2.0, **dict.fromkeys(JOINED.values(), 1.5), "tokio-nagle": 2.0})
    assert like(o, "rt2-buffered", "tokio-joined") == "ahead" and best(o, "tokio") == "level", o
    assert best(o, "glommio") == "ahead: rt2-buffered over glommio-nagle and glommio-buffered", o
    # One option on the first host and the other on the second is not one named option.
    assert best(options(tmp_path, WON, {"rt2-buffered": 1.3}), "smol") == "level"
    assert best(options(tmp_path, WON, {}), "smol") == "level"


def test_best_against_best_behind(tmp_path):
    o = options(tmp_path, {"smol-final": 1.3, "smol-final-twin": 1.3})
    assert best(o, "smol") == "behind: smol-final over rt2-nagle and rt2-buffered" and like(o, "rt2-nagle", "smol-final") == "behind" and best(o, "tokio") == "level", o
    # Ahead of one option of rt2 is not ahead of both.
    o = options(tmp_path, {"tokio-joined": 1.5, "rt2-nagle": 1.5, "rt2-nagle-noahead": 1.5})
    assert like(o, "rt2-buffered", "tokio-joined") == "behind" and best(o, "tokio") == "level", o
    fast = {"smol-final": 1.3, "smol-final-twin": 1.3}
    assert best(options(tmp_path, fast, {}), "smol") == best(options(tmp_path, {}, fast), "smol") == "level"


def test_options_bar_is_5_percent_and_the_twin_floor(tmp_path):
    for lead, twins, says in ((1.03, {}, "level"), (1.10, {}, "ahead"), (1.10, {"rt2-twin": 1.15}, "level"), (1.10, {"smol-final-twin": 1.15}, "level")):
        fast = {"rt2-nagle": lead, "rt2-nagle-noahead": lead, "rt2-buffered": lead}
        o = options(tmp_path, {**fast, **twins})
        assert like(o, "rt2-nagle", "tokio-nagle") == like(o, "rt2-buffered", "tokio-joined") == says and best(o, "tokio").startswith(says), (lead, twins, o)
        slow = {**{t: 1 / lead for t in fast}, **twins}
        assert best(options(tmp_path, slow), "tokio").startswith(says.replace("ahead", "behind")), (lead, twins)


def test_a_missing_host_is_no_result(tmp_path):
    o = fast(options_file(tmp_path, "h0.jsonl", WON), "--options")
    assert o.returncode == 0 and "NO RESULT: A26 needs two hosts" in o.stdout and "### " not in o.stdout, o


def test_a_missing_trial_or_floor_is_no_result_and_never_level(tmp_path):
    for gone in OPTIONS:
        o = options(tmp_path, WON if gone not in WON else {}, gone=(gone,))
        for r in RIVALS:
            mine = gone.split("-")[0] in ("rt2", r) or gone.endswith("-twin") or gone == "smol-final"   # a floor and a trial of rt2 are needed by all
            assert best(o, r).startswith("NO RESULT") == mine, (gone, r, best(o, r))
        assert o.count("Holm over 30 tests") == 2, gone   # a pair that is missing makes the others no easier
    p = lambda o: pair_line(o.split("# Both hosts")[0], "rt2-nagle", "tokio-nagle").split("|")[4].strip()
    assert p(options(tmp_path, WON, gone=("compio-nagle", "compio-buffered"))) == p(options(tmp_path, WON)) == "0.0015"   # 30 times the smallest p of 20,000 shuffles
    assert "no records of compio-buffered" in best(options(tmp_path, gone=("compio-buffered",)), "compio")
    assert "no twin floor" in best(options(tmp_path, gone=("rt2-twin",)), "tokio")
    # A missing pair counts as a test here, so the warning about fewer pairs would be wrong.
    assert "so the correction is over" not in options(tmp_path, WON, gone=("compio-nagle", "compio-buffered"))
    # On one host only.
    o = fast(options_file(tmp_path, "h0.jsonl", WON), options_file(tmp_path, "h1.jsonl", WON, gone=("tokio-nagle",)), "--options").stdout
    assert best(o, "tokio").startswith("NO RESULT (host 1: ") and best(o, "smol").startswith("ahead"), o


def test_a_run_short_or_a_search_ended_by_the_generator_is_no_result(tmp_path):
    for what, why in (("gen_invalid", "19 of 20 usable runs"), ("gen_limited", "generator-limited runs: tokio-joined"), ("mst_capped", "capped runs: tokio-joined")):
        o = options(tmp_path, change=lambda r, i: r.update({what: r["trial"] == "tokio-joined" and i == 0}))
        assert best(o, "tokio").startswith("NO RESULT") and why in best(o, "tokio") and best(o, "smol") == "level", (what, o)
        assert like(o, "rt2-buffered", "tokio-joined").startswith("NO RESULT") and like(o, "rt2-nagle", "tokio-nagle") == "level", (what, o)
    o = options(tmp_path, WON, change=lambda r, i: r.update(gen_invalid=i == 0))   # every trial alike
    assert all(best(o, r).startswith("NO RESULT") for r in RIVALS), o


def ended(*trials, runs=6, times=1.0, field="gen_limited"):
    """The load generator ended the first searches of these trials, at `times` the rate."""
    def change(r, i):
        if r["trial"] in trials and i < runs:
            r.update({field: True, "mst1ms": r["mst1ms"] * times})
    return change


def test_a_bound_on_the_side_of_rt2_leaves_ahead_and_competitive_only(tmp_path):
    says = lambda f: options(tmp_path, {"rt2-buffered": f}, change=ended("rt2-buffered"))
    o = says(1.3)
    assert like(o, "rt2-buffered", "tokio-joined") == "ahead" and best(o, "tokio") == "ahead: rt2-buffered over tokio-nagle and tokio-joined", o
    assert near_smol(o, "rt2-buffered") == near_smol(says(0.96), "rt2-buffered") == "competitive"
    for f in (0.7, 0.9, 1.0):   # it would read behind, behind and level; the true rate can be higher
        o = says(f)
        assert like(o, "rt2-buffered", "tokio-joined") == "NO RESULT (host 0: generator-limited runs: rt2-buffered 6 of 20; host 1: generator-limited runs: rt2-buffered 6 of 20)", (f, o)
        assert all(best(o, r).startswith("NO RESULT") for r in RIVALS), (f, o)
        assert like(o, "rt2-nagle", "tokio-nagle") == "level", (f, o)   # a pair without a bound reads as before
    assert near_smol(says(0.8), "rt2-buffered").startswith("NO RESULT") and near_smol(says(0.8), "rt2-nagle") == "competitive"
    # A bound of the one option takes nothing from a lead of the other.
    assert best(options(tmp_path, WON, change=ended("rt2-buffered")), "tokio") == "ahead: rt2-nagle over tokio-nagle and tokio-joined"


def test_a_bound_on_the_side_of_the_rival_leaves_behind_and_not_competitive_only(tmp_path):
    says = lambda f, trial: options(tmp_path, {trial: f}, change=ended(trial))
    o = says(1.3, "tokio-joined")
    assert like(o, "rt2-buffered", "tokio-joined") == "behind" and best(o, "tokio") == "behind: tokio-joined over rt2-nagle and rt2-buffered", o
    for f in (0.7, 1.0):   # it would read ahead and level; the rival can be faster
        o = says(f, "tokio-joined")
        assert like(o, "rt2-buffered", "tokio-joined").startswith("NO RESULT (host 0: generator-limited runs: tokio-joined 6 of 20") and best(o, "tokio").startswith("NO RESULT"), (f, o)
        assert like(o, "rt2-buffered", "smol-buffered") == best(o, "smol") == "level", (f, o)
    assert near_smol(says(1.3, "smol-buffered"), "rt2-buffered") == "not competitive"
    assert near_smol(says(1.0, "smol-buffered"), "rt2-buffered").startswith("NO RESULT") and near_smol(says(0.7, "smol-buffered"), "rt2-buffered").startswith("NO RESULT")


def test_bounds_on_both_sides_are_no_result_whatever_the_figures_are(tmp_path):
    for f in (0.7, 1.0, 1.4):
        o = options(tmp_path, {"rt2-buffered": f}, change=ended("rt2-buffered", "smol-buffered"))
        assert like(o, "rt2-buffered", "smol-buffered").startswith("NO RESULT") and near_smol(o, "rt2-buffered").startswith("NO RESULT") and best(o, "smol").startswith("NO RESULT"), (f, o)
    # The one on the first host and the other on the second.
    split = [options_file(tmp_path, f"h{h}.jsonl", {"rt2-buffered": 1.4}, ended(t)) for h, t in enumerate(("rt2-buffered", "smol-buffered"))]
    o = fast(*split, "--options").stdout
    assert like(o, "rt2-buffered", "smol-buffered").startswith("NO RESULT") and near_smol(o, "rt2-buffered").startswith("NO RESULT"), o


def test_one_bound_on_one_host_is_enough(tmp_path):
    for h in (0, 1):
        for trial, f, lead in (("rt2-buffered", 1.0, 1.3), ("tokio-joined", 1.0, 0.7)):
            says = lambda f: fast(*(options_file(tmp_path, f"h{k}.jsonl", {"rt2-buffered": f}, ended(trial, runs=int(k == h))) for k in (0, 1)), "--options").stdout
            assert like(says(f), "rt2-buffered", "tokio-joined") == f"NO RESULT (host {h}: generator-limited runs: {trial} 1 of 20)"
            assert like(says(lead), "rt2-buffered", "tokio-joined") == ("ahead" if lead > 1 else "behind")


def test_a_bound_in_the_control_can_keep_a_lead_and_not_deny_it(tmp_path):
    limited = ended("rt2-nagle-noahead")
    assert like(options(tmp_path, WON, change=limited), "rt2-nagle", "tokio-nagle") == "ahead"
    o = options(tmp_path, {"rt2-nagle": 1.3}, change=limited)   # without the bound: level, because the control has no lead
    assert like(o, "rt2-nagle", "tokio-nagle").startswith("NO RESULT") and best(o, "tokio").startswith("NO RESULT"), o


def test_a_pair_with_a_bound_on_the_wrong_side_makes_no_other_pair_easier(tmp_path):
    p = lambda o, a, b: pair_line(o.split("# Both hosts")[0], a, b).split("|")[4].strip()
    for f, trials in ((0.7, ("rt2-buffered",)), (1.3, ("tokio-joined",)), (1.3, ("rt2-buffered", "tokio-joined"))):
        o = options(tmp_path, {"rt2-buffered": f}, change=ended(*trials))
        assert p(o, "rt2-buffered", "tokio-joined") == "1", (f, trials, o)
    assert p(options(tmp_path, {"rt2-buffered": 1.3}, change=ended("rt2-buffered")), "rt2-buffered", "tokio-joined") == "0.0015"
    # The p tests the mean of the logarithms and the interval is of the median, so a few very low bounds can pull the two apart: ahead by the
    # median, with a p of 0.05 because the mean is far below. Such a p is not evidence for a lead, so it is 1.
    m = scorer()
    rows = [json.loads(ln) for ln in open(options_file(tmp_path, "h0.jsonl", {"rt2-buffered": 1.3}, ended("rt2-buffered", runs=5, times=1e-6)))]
    for r in rows:
        r["a18"], r["line"] = [], 1
    cell = m.Cell("echo64r", rows, runs=20, fixed=m.OPTIONS_PAIRS)
    got = cell.score()["rt2-buffered", "tokio-joined"]
    assert got["lo"] > 1.05 and got["p"] == 1 and got["ahead"] is None, got
    # Whatever the p says, the side that a bound can only have helped does not lead.
    clear = {**got, "holm": 0.0, "lo": 0.5, "hi": 0.6}
    assert cell.ahead("rt2-buffered", "tokio-joined", clear) is None and cell.ahead("rt2-nagle", "tokio-nagle", clear) == "tokio-nagle"


def test_every_cell_says_how_many_searches_the_generator_ended(tmp_path):
    o = options(tmp_path, {"rt2-buffered": 1.3}, change=ended("rt2-buffered", "smol-buffered"))
    ours, theirs = "rt2-buffered 6 of 20 searches ended by the generator", "smol-buffered 6 of 20 searches ended by the generator"
    joined = lambda title, b: part(o, title)["rt2-buffered", "over", b][1:3]
    assert all(c.endswith(f"), at least: {ours}") for c in joined("Like against like", "tokio-joined")), o
    assert all(c.endswith(f"), not known which way: {ours}, {theirs}") for t in ("Like against like", "Competitive with smol") for c in joined(t, "smol-buffered")), o
    assert "searches ended" not in "".join(part(o, "Like against like")["rt2-nagle", "over", "tokio-nagle"])
    hosts, both = o.split("# Both hosts")[0], o.split("# Both hosts")[1].split("### ")[0]
    assert ours in pair_line(hosts, "rt2-buffered", "tokio-nagle") and pair_line(both, "rt2-buffered", "tokio-nagle").count(ours) == 2
    o = options(tmp_path, change=ended("smol-buffered"))
    assert all(c.endswith(f"), at most: {theirs}") for c in part(o, "Like against like")["rt2-buffered", "over", "smol-buffered"][1:3]), o


def test_a_factor_from_a_bound_is_at_least_that(tmp_path):
    def won(f, bounds):   # f: the factor on each host; bounds: the trials whose first searches the generator ended there
        o = fast(*(options_file(tmp_path, f"h{h}.jsonl", {"rt2-buffered": f[h]}, ended(*bounds[h])) for h in (0, 1)), "--options").stdout
        return pair_line(o.split("# Both hosts")[1].split("### ")[0], "rt2-buffered", "tokio-joined").split("|")[-2].strip()
    ours, theirs = ("rt2-buffered",), ("tokio-joined",)
    assert won((1.3, 1.3), (ours, ours)) == "rt2-buffered: win, at least 1.30x"
    assert won((0.7, 0.7), (theirs, theirs)) == "tokio-joined: win, at least 1.43x"
    # The factor is the smaller one of the two hosts, so only a bound on that host makes it one.
    assert won((1.3, 1.5), (ours, ())) == "rt2-buffered: win, at least 1.30x" and won((1.3, 1.5), ((), ours)) == won((1.3, 1.5), ((), ())) == "rt2-buffered: win, 1.30x"
    # With exactly the same factor on both hosts, the one without a bound has it as measured. Two made-up files never agree to the last digit.
    free = {"ratio": 1.3, "lo": 1.2, "hi": 1.4, "ahead": "a", "cpu": (100, 100), "limits": {}}
    bound = {**free, "limits": {"generator-limited": {"a": 6}}}
    assert [scorer().reading(("a", "b"), rs, [], (1.0, 1.0)) for rs in ([bound, bound], [bound, free], [free, bound])] == ["a: win, at least 1.30x", "a: win, 1.30x", "a: win, 1.30x"]


def test_a_lead_that_the_control_denies_is_named_before_the_bound_that_bars_level(tmp_path):
    bounds = "host 0: generator-limited runs: rt2-nagle 6 of 20; host 1: generator-limited runs: rt2-nagle 6 of 20"
    o = options(tmp_path, {"rt2-nagle": 1.3}, change=ended("rt2-nagle"))
    want = f"NO RESULT (not ahead: rt2-nagle-noahead does not have this lead on host 0 and host 1; not level: {bounds})"
    assert like(o, "rt2-nagle", "tokio-nagle") == best(o, "tokio") == want, o
    assert pair_line(o.split("# Both hosts")[1].split("### ")[0], "rt2-nagle", "tokio-nagle").split("|")[-2].strip() == want
    # denied on one host only, and a pair that has no lead to deny
    one = [options_file(tmp_path, f"h{h}.jsonl", {"rt2-nagle": 1.3, "rt2-nagle-noahead": f}, ended("rt2-nagle")) for h, f in enumerate((1.0, 1.3))]
    assert like(fast(*one, "--options").stdout, "rt2-nagle", "tokio-nagle") == want.replace(" on host 0 and host 1", " on host 0")
    assert like(options(tmp_path, change=ended("rt2-nagle")), "rt2-nagle", "tokio-nagle") == f"NO RESULT ({bounds})"
    # denied over one option of the rival and without a lead over the other: over both there is no lead to deny
    o = options(tmp_path, {"rt2-nagle": 1.3, "tokio-joined": 1.3}, change=ended("rt2-nagle"))
    assert like(o, "rt2-nagle", "tokio-nagle") == want and best(o, "tokio") == f"NO RESULT ({bounds})", o


def test_what_else_voids_a_run_still_voids_it_beside_a_bound(tmp_path):
    lead = {**WON, "rt2-buffered": 1.3}
    for trial in ("rt2-base", "rt2-twin", "smol-final", "smol-final-twin"):   # a floor from a bound can be too low, so there is none
        o = options(tmp_path, lead, change=ended(trial))
        assert all("no twin floor" in best(o, r) for r in RIVALS) and near_smol(o, "rt2-nagle").startswith("NO RESULT"), (trial, o)
    o = options(tmp_path, lead, change=ended("rt2-buffered", field="mst_capped"))
    assert like(o, "rt2-buffered", "tokio-joined").startswith("NO RESULT (host 0: capped runs")
    for text in (o.split("# Both hosts")[0], o.split("### ")[0]):   # nor is it a lead in the tables of the pairs
        assert "could not tell (capped runs: rt2-buffered)" in pair_line(text, "rt2-buffered", "tokio-joined"), text
    dropped = lambda r, i: (ended("rt2-buffered", runs=1)(r, i), ended("rt2-buffered", runs=1, field="gen_invalid")(r, i))
    assert "19 of 20 usable runs" in like(options(tmp_path, lead, change=dropped), "rt2-buffered", "tokio-joined")
    assert like(options(tmp_path, lead, change=ended("rt2-buffered", runs=1, times=0)), "rt2-buffered", "tokio-joined").startswith("NO RESULT")


def test_competitive_with_smol_is_the_median_ratio_on_both_hosts(tmp_path):
    for one, two, says in ((0.96, 0.96, "competitive"), (0.96, 0.94, "not competitive"), (0.94, 0.96, "not competitive"), (1.3, 1.3, "competitive")):
        o = options(tmp_path, {"rt2-nagle": one, "rt2-buffered": one}, {"rt2-nagle": two, "rt2-buffered": two})
        for option in ("rt2-nagle", "rt2-buffered"):
            assert near_smol(o, option) == says, (one, two, o)
            row = part(o, "Competitive with smol")[option, "over", {"rt2-nagle": "smol-final", "rt2-buffered": "smol-buffered"}[option]]
            assert all(re.fullmatch(r"\d\.\d{3} \(\d\.\d{3} to \d\.\d{3}\)", c) for c in row[1:3]) and abs(float(row[1][:5]) - one) < 0.005, row
    assert "without reading ahead" in part(options(tmp_path), "Competitive with smol")["rt2-nagle", "over", "smol-final"][3]
    for gone in ("smol-final", "smol-final-twin", "rt2-nagle"):
        assert near_smol(options(tmp_path, gone=(gone,)), "rt2-nagle").startswith("NO RESULT"), gone
    limited = options(tmp_path, change=lambda r, i: r.update(gen_limited=r["trial"] == "smol-buffered" and i == 0))
    assert near_smol(limited, "rt2-buffered").startswith("NO RESULT") and near_smol(limited, "rt2-nagle") == "competitive", limited


def at(trial, point, **what):
    """Multiply a latency, or set another field, at one point of every run of a trial."""
    def change(r, i):
        for p in r["points"]:
            if r["trial"] == trial and p["name"] == point:
                p.update({k: p[k] * v if k in ("p50", "p99") else v for k, v in what.items()})
    return change


def test_the_cost_of_an_option_stands_beside_rt2_base(tmp_path):
    clean = "no p99 worse than the latency floor"
    o = options(tmp_path)
    assert cost(o, "rt2-nagle") == cost(o, "rt2-buffered") == clean, o
    for option, other in (("rt2-nagle", "rt2-buffered"), ("rt2-buffered", "rt2-nagle")):
        for point in POINTS:
            o = options(tmp_path, change=at(option, point, p99=1.5))
            assert cost(o, option) == f"trades latency for rate (p99 at {point}, host 0; {point}, host 1)" and cost(o, other) == clean, o
        assert cost(options(tmp_path, change=at(option, "ladder4", p99=9)), option) == clean   # close to the peak, as in A24
        o = options(tmp_path, change=at(option, "ladder2", p50=3))   # a p50 is shown and decides nothing
        assert cost(o, option) == clean and "3.00" in o.split("### Cost")[1], o
    rows = [ln.split("|")[1:4] for ln in o.split("### Cost")[1].splitlines() if ln.startswith("| rt2-")]
    assert [[c.strip() for c in r] for r in rows] == [[t, p, q] for t in ("rt2-nagle", "rt2-buffered") for p in POINTS for q in ("p50", "p99")], rows


def test_the_latency_floor_is_of_that_point_and_host_and_not_of_the_rate(tmp_path):
    both = lambda *changes: lambda r, i: [c(r, i) for c in changes]
    worse = at("rt2-nagle", "ladder2", p99=1.5)
    says = lambda *more, **how: cost(options(tmp_path, change=both(worse, *more), **how), "rt2-nagle")
    assert says(at("rt2-twin", "ladder2", p99=1.6)).startswith("no p99 worse")
    assert says(at("rt2-twin", "ladder2", p99=1 / 1.6)).startswith("no p99 worse")   # the twins differ as much the other way round
    assert says(at("rt2-twin", "ladder1", p99=1.6)).startswith("trades") and says(at("rt2-twin", "ladder2", p50=1.6)).startswith("trades")
    assert says(one={"rt2-twin": 1.9}).startswith("trades")
    # One host is enough for the label: it is a cost, not a win.
    o = fast(options_file(tmp_path, "h0.jsonl"), options_file(tmp_path, "h1.jsonl", change=worse), "--options").stdout
    assert cost(o, "rt2-nagle") == "trades latency for rate (p99 at ladder2, host 1)", o


def test_a_cost_that_was_not_measured_is_no_result(tmp_path):
    says = lambda *a, **k: cost(options(tmp_path, change=at(*a, **k)), "rt2-nagle")
    for trial in ("rt2-nagle", "rt2-base", "rt2-twin"):
        assert says(trial, "ladder1", valid=False).startswith("NO RESULT (ladder1, host 0"), trial
    for gone in ("rt2-nagle", "rt2-twin", "rt2-base"):
        assert cost(options(tmp_path, gone=(gone,)), "rt2-nagle").startswith("NO RESULT"), gone
    one = lambda r, i: at("rt2-nagle", "ladder1", valid=False)(r, i) if i == 0 else None   # 19 of 20
    assert cost(options(tmp_path, change=one), "rt2-nagle").startswith("NO RESULT")
    # With requests lost a p99 is a lower bound: enough to call it worse, not to call it no worse. In the base or its twin it says nothing.
    assert says("rt2-nagle", "ladder1", lost=3).startswith("NO RESULT") and says("rt2-nagle", "ladder1", lost=3, p99=1.5).startswith("trades")
    assert says("rt2-base", "ladder1", lost=3).startswith("NO RESULT") and says("rt2-twin", "ladder1", lost=3).startswith("NO RESULT")
    # What was found is said also when another point has no result.
    def two(r, i):
        at("rt2-nagle", "ladder1", valid=False)(r, i), at("rt2-nagle", "ladder3", p99=2)(r, i)
    o = cost(options(tmp_path, change=two), "rt2-nagle")
    assert o == "trades latency for rate (p99 at ladder3, host 0; ladder3, host 1); no result at ladder1, host 0; ladder1, host 1", o


def test_options_takes_one_workload_and_no_runs_option(tmp_path):
    o = run(options_file(tmp_path, "h0.jsonl"), "--options", "--runs", "10")
    assert o.returncode == 2 and "--runs is for T1" in o.stderr
    o = run(options_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(workload="echo4kr")), "--options")
    assert o.returncode == 1 and "A26 is echo64r only" in o.stderr and o.stdout == "", o
    o = run(options_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(runtime="tokio") if r["trial"] == "tokio-joined" else None), "--options")
    assert o.returncode == 1 and "tokio-joined ran with " in o.stderr, o.stderr


def cut_host(tmp_path, h, full=20, more=0, status="exit=143 phase=results\n", factors=WON, change=lambda r, i: None, lose=()):
    """One host in a folder of its own: `full` whole rounds and the first `more` trials of the next one. lose: the (trial, round) without a record."""
    d = tmp_path / f"host-{h}"
    d.mkdir(exist_ok=True)
    path = options_file(d, f"h{h}.jsonl", factors, change)
    order = list(OPTIONS)
    rows = [r for r in map(json.loads, open(path)) if r["rep"] <= full or r["rep"] == full + 1 and order.index(r["trial"]) < more]
    with open(path, "w") as f:
        f.writelines(json.dumps(r) + "\n" for r in rows if (r["trial"], r["rep"]) not in lose)
    (d / "status.txt").write_text(status)
    return path


def scored(*paths):
    o = fast(*paths, "--options")
    assert o.returncode == 0, o.stderr
    return o.stdout


def test_a_floor_trial_needs_as_many_usable_runs_as_every_other_trial(tmp_path):
    for trial in ("rt2-base", "rt2-twin", "smol-final", "smol-final-twin"):
        for left in (5, 19):
            o = options(tmp_path, WON, change=lambda r, i: r.update(gen_invalid=r["trial"] == trial and i >= left))
            assert all(best(o, r).startswith("NO RESULT") and f"no twin floor ({trial} {left} of 20 usable runs)" in best(o, r) for r in RIVALS), (trial, left, o)
            assert near_smol(o, "rt2-nagle").startswith("NO RESULT") and near_smol(o, "rt2-buffered").startswith("NO RESULT"), (trial, left)
            assert "Floor used: none" in o and " win" not in o.split("# Both hosts")[1], (trial, left)


def test_a_host_cut_off_by_its_deadline_is_scored_on_the_rounds_that_all_trials_finished(tmp_path):
    whole = cut_host(tmp_path, 0, status="exit=0 phase=phase1\n")
    for full, more in ((19, 7), (18, 0), (18, 15), (19, 0)):
        o = scored(whole, cut_host(tmp_path, 1, full, more))
        assert best(o, "tokio") == "ahead: rt2-nagle over tokio-nagle and tokio-joined" and near_smol(o, "rt2-buffered") == "competitive", (full, more, o)
        assert o.count(f"cut off by its deadline: rounds 1 to {full} are scored, and {more} records of round {full + 1} are left out" if more else
                       f"cut off by its deadline: rounds 1 to {full} are scored") == 2, (full, more, o)   # in its own report and beside the reading of both
        assert "Missing runs" not in o and cost(o, "rt2-nagle") == "no p99 worse than the latency floor", (full, more, o)
        assert o.count("Host 1 was cut off") == 1 and "Host 0 was" not in o
    # What a cut round measured counts nowhere: neither a rate nor a mark of it.
    late = lambda r, i: r.update(gen_limited=True, mst_capped=True, mst1ms=1.0) if i == 19 and r["trial"] in ("rt2-base", "rt2-twin") else None
    o = scored(whole, cut_host(tmp_path, 1, 19, 7, change=late))
    assert best(o, "tokio").startswith("ahead") and "Capped runs" not in o, o


def test_a_host_cut_off_too_early_or_without_the_mark_of_the_deadline_has_no_result(tmp_path):
    whole = cut_host(tmp_path, 0, status="exit=0 phase=phase1\n")
    o = scored(whole, cut_host(tmp_path, 1, 17, 15))
    assert all(best(o, r).startswith("NO RESULT") for r in RIVALS) and "cut off by its deadline after 17 whole rounds, and A26 needs 18" in o, o
    for status in ("exit=0 phase=phase1\n", "exit=6 phase=start\n", "", "FAILED exit=143\n"):
        o = scored(whole, cut_host(tmp_path, 1, 19, 7, status))
        assert all(best(o, r).startswith("NO RESULT") for r in RIVALS) and "cut off" not in o, (status, o)
    # A host that was cut off after its last run, in the upload, has everything.
    o = scored(whole, cut_host(tmp_path, 1, 20))
    assert best(o, "tokio").startswith("ahead") and "cut off" not in o, o


def test_the_deadline_excuses_no_other_missing_run(tmp_path):
    whole = cut_host(tmp_path, 0, status="exit=0 phase=phase1\n")
    says = lambda **how: scored(whole, cut_host(tmp_path, 1, **how))
    failed = "FAILED tokio-joined/echo64r/rep{}\nexit=143 phase=results\n"
    # A run that failed in a round that was finished, named or not: its trial is a run short of the others.
    for rep, status in ((3, failed.format(3)), (3, "exit=143 phase=results\n"), (19, failed.format(19))):
        o = says(full=19, more=7, status=status, lose=(("tokio-joined", rep),))
        assert "18 of 19 usable runs" in best(o, "tokio") and best(o, "smol").startswith("ahead"), (rep, status, o)
    # The last round is finished when its other run failed, and then that failure counts.
    o = says(full=20, status=failed.format(20), lose=(("tokio-joined", 20),))
    assert "19 of 20 usable runs" in best(o, "tokio") and "cut off" not in o, o
    # The same failure in the round that the deadline cut is not scored, like the rest of that round.
    o = says(full=19, more=7, status="FAILED smol-buffered/echo64r/rep20\nexit=143 phase=results\n")
    assert best(o, "tokio").startswith("ahead") and "rounds 1 to 19 are scored" in o, o
    # A dropped run in a finished round is a run short too.
    o = says(full=19, change=lambda r, i: r.update(gen_invalid=r["trial"] == "tokio-joined" and i == 4))
    assert "18 of 19 usable runs" in best(o, "tokio"), o


def test_options_refuses_a_record_without_its_settings_or_its_round(tmp_path):
    for value in (None, "absent"):
        def bare(r, i):
            if r["trial"] == "rt2-nagle" and i == 2:
                r.pop("knobs") if value else r.update(knobs=None)
        o = run(options_file(tmp_path, "h0.jsonl", change=bare), "--options")
        assert o.returncode == 2 and o.stdout == "" and "rt2-nagle has no settings (knobs)" in o.stderr and "h0.jsonl:" in o.stderr, o
    for rep in (None, 0, 21, 1.0, True, "1"):
        o = fast(options_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(rep=rep) if r["trial"] == "rt2-nagle" and i == 2 else None), "--options")
        assert o.returncode == 2 and o.stdout == "" and "rt2-nagle has no round (rep) from 1 to 20" in o.stderr, (rep, o)
    o = fast(options_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(rep=1) if r["trial"] == "rt2-nagle" else None), "--options")
    assert o.returncode == 2 and "rt2-nagle has two records of round 1" in o.stderr, o
    # The other stages take such records, as before.
    assert fast(nagle_file(tmp_path, "h0.jsonl", change=lambda r, i: r.update(knobs=None)), "--nagle").returncode == 0


def test_a_lead_over_smol_is_marked_wherever_it_is_printed(tmp_path):
    o = options(tmp_path, {**WON, "rt2-buffered": 1.3})
    hosts, both = o.split("# Both hosts")[0], o.split("# Both hosts")[1].split("### ")[0]
    for text in (hosts, both):
        for a, b in itertools.product(("rt2-nagle", "rt2-nagle-noahead", "rt2-buffered"), (*OFF.values(), *JOINED.values())):
            assert (UNCLAIMED in pair_line(text, a, b)) == b.startswith("smol"), (a, b, pair_line(text, a, b))
    o = options(tmp_path, {"smol-final": 1.3, "smol-final-twin": 1.3})   # a lead of smol is a lead
    assert UNCLAIMED not in "".join(ln for ln in o.splitlines() if ln.startswith("|")), o


def test_the_cost_in_latency_stands_beside_every_rate_of_the_option(tmp_path):
    o = options(tmp_path, change=at("rt2-nagle", "ladder2", p99=1.5))
    both = o.split("# Both hosts")[1]
    for title in ("Like against like", "Competitive with smol"):
        for (a, *_), row in part(o, title).items():
            assert row[-2] == ("trades latency for rate" if a == "rt2-nagle" else "no p99 worse than the latency floor"), (title, row)
    for a, says in (("rt2-nagle", "trades latency for rate"), ("rt2-buffered", "no p99 worse than the latency floor"), ("rt2-nagle-noahead", "not judged for this trial")):
        assert pair_line(both, a, "tokio-nagle").split("|")[-3].strip() == says, (a, pair_line(both, a, "tokio-nagle"))
    assert o.split("# Both hosts")[0].count("On this host rt2-nagle trades latency for rate") == 2, o   # under the rates of each host
    assert "rt2-nagle trades latency for rate; rt2-buffered: no p99 worse than the latency floor" in part(o, "Best against best")[("tokio",)][1], o
    one = lambda r, i: at("rt2-buffered", "ladder1", valid=False)(r, i) if i == 0 else None
    assert part(options(tmp_path, change=one), "Like against like")["rt2-buffered", "over", "tokio-joined"][-2] == "NO RESULT for the cost in latency"


def test_a_lead_that_a_bound_in_the_control_leaves_open_is_no_result_in_every_table(tmp_path):
    o = options(tmp_path, {"rt2-nagle": 1.3}, change=ended("rt2-nagle-noahead"))
    hosts, both = o.split("# Both hosts")[0], o.split("# Both hosts")[1].split("### ")[0]
    for text in (hosts, both):
        line = pair_line(text, "rt2-nagle", "tokio-nagle")
        assert "NO RESULT (" in line and "generator-limited runs: rt2-nagle-noahead" in line and "does not have this lead" not in line, line
    o = options(tmp_path, {"rt2-nagle": 1.3})   # a control without a bound denies it, as before
    assert "not ahead: rt2-nagle-noahead does not have this lead" in pair_line(o.split("# Both hosts")[1].split("### ")[0], "rt2-nagle", "tokio-nagle"), o


def test_behind_and_competitive_can_stand_together_and_the_report_says_so(tmp_path):
    slow = {"rt2-nagle", "rt2-nagle-noahead"}   # hardly any spread, or the interval reaches over the bar
    o = options(tmp_path, change=lambda r, i: r.update(mst1ms=(95_050 if r["trial"] in slow else 100_000) + i / 1000))
    assert like(o, "rt2-nagle", "smol-final") == "behind" and near_smol(o, "rt2-nagle") == "competitive", o
    assert "can be behind and competitive at once" in o.split("### Competitive with smol")[1].split("| pair |")[0], o

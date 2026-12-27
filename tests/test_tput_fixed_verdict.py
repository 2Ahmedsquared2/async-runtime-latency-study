"""Scorer of joined writes at five fixed rates (scripts/tput_fixed_verdict.py). Every figure here is made up.

Golden answer, from the registered rules and not from the code: with every rival 30% slower than rt2-buffered, rt2 is ahead at all five rates and competitive
with smol; one fault in the records of one host changes the reading of the rates it touches, as each test says, and no other."""
import contextlib, functools, importlib.util, io, json, os, random, subprocess, sys

import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "tput_fixed_verdict.py")
RATES = (350_000, 500_000, 650_000, 800_000, 950_000)
PIN = {"pin_core": 3}
TRIALS = {
    "rt2-buffered": ("rt2-buffered", PIN), "rt2-buffered-twin": ("rt2-buffered", PIN),
    "smol-buffered": ("smol-buffered", PIN), "smol-buffered-twin": ("smol-buffered", PIN),
    "tokio-joined": ("tokio-joined", {"flavor": "multi_thread", "event_interval": 255}),
    "glommio-buffered": ("glommio-buffered", {}), "monoio-buffered": ("monoio-buffered", {"driver": "legacy"}),
    "compio-buffered": ("compio-buffered", {"event_interval": 256, "pin_core": 3}),
}
RIVALS = ("smol-buffered", "tokio-joined", "glommio-buffered", "monoio-buffered", "compio-buffered")
FLOOR_TRIALS = tuple(TRIALS)[:4]
SLOW = {t: 1.3 for t in TRIALS if not t.startswith("rt2")}   # every rival 30% slower than rt2
NEVER = 2 ** 64 - 1
OK, CUT = "exit=0 phase=phase1\n", "exit=143 phase=results\n"


@functools.cache
def scorer():
    """The scorer in this process, with fewer shuffles than a real report: 2,000 still give a p of 0.0125 after Holm over 25."""
    spec = importlib.util.spec_from_file_location("tput_fixed_verdict_kept", SCRIPT)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    real, known = m.compare, {}

    def compare(a, b, key):
        stats = sys.modules["round2_verdict"]
        k = (tuple(a), tuple(b), key)
        if k not in known:
            full = stats.NPERM, stats.NBOOT
            stats.NPERM, stats.NBOOT = 2000, 1000
            try:
                known[k] = real(a, b, key)
            finally:
                stats.NPERM, stats.NBOOT = full
        return known[k] and dict(known[k])
    m.compare = compare
    return m


def score(*args):
    out, err, code, argv = io.StringIO(), io.StringIO(), 0, sys.argv
    sys.argv = [SCRIPT, *map(str, args)]
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            scorer().main()
    except SystemExit as e:
        code = e.code if isinstance(e.code, int) else 0 if e.code is None else 1
        err.write(e.code if isinstance(e.code, str) else "")
    finally:
        sys.argv = argv
    return subprocess.CompletedProcess(args, code, out.getvalue(), err.getvalue())


def step(trial, rate, p99):
    """One line of ARL_TPUT_MODE=fixed, every field of src/tput/fixed.rs."""
    runtime, knobs = TRIALS[trial]
    return {"kind": "tput-fixed", "runtime": runtime, "workload": "echo64r", "trial": trial, "knobs": knobs, "server_cpu": 3, "gen_cpus": [1, 2, 4, 5, 6, 7],
            "offered": rate, "achieved": rate - 20.0, "echoes": rate * 9 // 2, "lost": 0, "p50": p99 // 2, "p99": p99, "lag_p99": 900, "valid": True,
            "recv_busy": 0.3, "server_cpu_ms": 4500, "wall_ms": 4570, "data_segs": rate, "calls": None, "ask_ns": None}


def host(tmp_path, h, factors=SLOW, change=lambda s, rep: None, full=20, more=0, lose=(), status=OK, env=None):
    """One host in a folder of its own. change(step, rep) plants a fault in the steps; it may give "drop" to leave one out.
    full, more: whole rounds, and the first trials of the next one. lose: the (trial, round) without a line."""
    d = tmp_path / f"host-{h}"
    d.mkdir(exist_ok=True)
    lines = []
    for rep in range(1, full + 2):
        for i, t in enumerate(TRIALS):
            if (t, rep) in lose or rep == full + 1 and i >= more:
                continue
            steps = []
            for rate in RATES:
                noise = random.Random(f"{h}|{t}|{rep}|{rate}").uniform(-0.01, 0.01)
                factor = factors.get(t, 1.0)
                s = step(t, rate, round(rate * (factor(rate) if callable(factor) else factor) * (1 + noise)))
                if change(s, rep) != "drop":
                    steps.append(s)
            lines.append(json.dumps({"rep": rep, "steps": steps}) + "\n")
    (d / f"host-{h}.jsonl").write_text("".join(lines))
    (d / "status.txt").write_text(status)
    env = {"sha": "a" * 40, "host_index": h, "run_id": "art2-rtput-1-1", **(env or {})}
    (d / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in env.items() if v is not None) + "rustc 1.88.0\n")
    return d / f"host-{h}.jsonl"


def report(tmp_path, **fault):
    """Host 0 is sound; the fault is on host 1 alone, so a rule that pools the hosts or reads only the first is seen."""
    base = {k: v for k, v in fault.items() if k == "factors"}
    o = score(host(tmp_path, 0, **base), host(tmp_path, 1, **fault))
    assert o.returncode == 0, o.stderr
    return o.stdout


def both(o):
    return o.split("# Both hosts")[1]


def row(o, rate, rival, title="### Pairs"):
    ln, = [ln for ln in both(o).split(title)[1].split("\n###")[0].splitlines() if ln.startswith(f"| {rate:,} | rt2-buffered over {rival} |")]
    return [c.strip() for c in ln.strip("|").split("|")]


def reading(o, rate, rival):
    return row(o, rate, rival)[-1]


def near(o, rate):
    return row(o, rate, "smol-buffered", "### Competitive with smol")[-1]


def joined_range(o):
    ln, = [ln for ln in both(o).splitlines() if ln.startswith("Over the joined range")]
    return ln.split(": ", 1)[1]


def at(rate, trial, /, **new):
    """A change that sets these fields in every round of one trial at one rate."""
    return lambda s, rep: s.update(new) if (s["trial"], s["offered"]) == (trial, rate) else None


def once(rate, trial, rounds, /, **new):
    return lambda s, rep: s.update(new) if (s["trial"], s["offered"]) == (trial, rate) and rep in rounds else None


def untouched(o, *rates):
    """The rates that the fault did not touch keep their sound reading."""
    for rate in RATES:
        if rate not in rates:
            assert all(reading(o, rate, r).startswith("ahead") for r in RIVALS) and near(o, rate) == "competitive", (rate, o)


def test_a_sound_run_ahead_at_every_rate_and_a_lead_over_smol_is_not_claimed(tmp_path):
    o = report(tmp_path)
    untouched(o)
    assert joined_range(o) == "competitive at all five rates"
    for rate in RATES:
        for rival in RIVALS:
            assert ("no claim over smol" in reading(o, rate, rival)) == (rival == "smol-buffered"), (rate, rival)
            assert reading(o, rate, rival) == "ahead" or rival == "smol-buffered"
    # Said on the page: the measure was chosen after records were read. And the hosts have a report each.
    assert "exploratory" in o and "The five rates and the measure were chosen after that" in o and o.count("# Host file") == 2
    # Not one rate alone was read, and the direction was known at both ends of the range.
    assert "from about 300,000 requests a second to over 1,000,000" in o and "the lower p99 at the lower rates and the higher one at the higher rates" in o


def test_behind_is_the_same_bar_the_other_way(tmp_path):
    o = report(tmp_path, factors={t: 1 / 1.3 for t in SLOW})
    assert all(reading(o, rate, r) == "behind" for rate in RATES for r in RIVALS), o
    assert all(near(o, rate) == "not competitive" for rate in RATES) and joined_range(o).startswith("not competitive")


def test_the_two_hosts_must_agree(tmp_path):
    o = score(host(tmp_path, 0), host(tmp_path, 1, factors={})).stdout
    assert all(reading(o, rate, r) == "level" for rate in RATES for r in RIVALS), o
    o = score(host(tmp_path, 0), host(tmp_path, 1, factors={t: 1 / 1.3 for t in SLOW})).stdout
    assert all(reading(o, rate, r).startswith("level") for rate in RATES for r in RIVALS), o   # pooled, these would meet in the middle too
    figures = row(o, 650_000, "tokio-joined")[2:4]
    assert 0.74 < float(figures[0].split()[0]) < 0.80 and 1.25 < float(figures[1].split()[0]) < 1.35, figures


def test_the_bar_is_5_percent_and_the_twin_floor(tmp_path):
    o = report(tmp_path, factors={**{t: 1.0 for t in SLOW}, "tokio-joined": 1.03})
    assert reading(o, 650_000, "tokio-joined") == "level", o   # Holm p is small here, the interval is not beyond 5%
    noisy = {**SLOW, "rt2-buffered-twin": 1.0, "smol-buffered-twin": 1.3 * 1.5}
    o = report(tmp_path, factors=noisy)
    assert all(reading(o, rate, r) == "level" for rate in RATES for r in RIVALS), o   # 30% is inside the floor of 50%
    o = report(tmp_path, factors={**SLOW, "rt2-buffered-twin": 1 / 1.5})   # a faster twin is as far from its base
    assert all(reading(o, rate, r) == "level" for rate in RATES for r in RIVALS), o


def spread(factors):
    """A change that gives a trial three speeds: 8 runs times the first number, 4 times the second, 8 times the third. The median run is the second, and a
    bootstrap of 20 runs often has its median at the first or the third, so the 95% interval reaches both."""
    def change(s, rep):
        if s["trial"] in factors:
            s["p99"] = round(s["p99"] * factors[s["trial"]][0 if rep <= 8 else 1 if rep <= 12 else 2])
    return change


def figures(cell):
    """ratio, low end, high end and p of a cell of the pair table."""
    ratio, rest = cell.split(" (", 1)
    ends, p = rest.split("), p ")
    return (float(ratio), *map(float, ends.split(" to ")), float(p.split(";")[0]))


@pytest.mark.parametrize("rates_of_rival, side", (((1.02, 1.10, 1.20), "ahead"), ((1 / 1.02, 1 / 1.10, 1 / 1.20), "behind")), ids=("ahead", "behind"))
def test_the_whole_interval_must_be_beyond_the_bar_and_not_only_the_median(tmp_path, rates_of_rival, side):
    # tokio-joined has no twin, so its wide noise leaves the floor alone and the bar at 5%.
    wide = spread({"tokio-joined": rates_of_rival})
    o = score(*(host(tmp_path, h, factors={}, change=wide) for h in (0, 1))).stdout
    for rate in RATES:
        for cell in row(o, rate, "tokio-joined")[2:4]:
            ratio, lo, hi, p = figures(cell)
            assert p < 0.05 and (ratio < 1 / 1.05 < hi if side == "ahead" else lo < 1.05 < ratio), cell   # what the records are made for
        assert reading(o, rate, "tokio-joined") == "level", (rate, row(o, rate, "tokio-joined"))


@pytest.mark.parametrize("base", ("rt2-buffered", "smol-buffered"))
@pytest.mark.parametrize("speeds", ((1.0, 1.0, 1.25), (1 / 1.25, 1.0, 1.0)), ids=("slower", "faster"))
def test_the_interval_of_a_twin_alone_lifts_the_floor_over_a_pair(tmp_path, base, speeds):
    # The median of the twin is that of its base. Only one end of its interval is far off, 25%, and the two pairs are 15% apart.
    factors = {"tokio-joined": 1.15, "monoio-buffered": 1 / 1.15}
    o = score(*(host(tmp_path, h, factors=factors) for h in (0, 1))).stdout
    assert all((reading(o, rate, "tokio-joined"), reading(o, rate, "monoio-buffered")) == ("ahead", "behind") for rate in RATES), o   # with a quiet twin
    o = score(*(host(tmp_path, h, factors=factors, change=spread({base + "-twin": speeds})) for h in (0, 1))).stdout
    for rate in RATES:
        assert (reading(o, rate, "tokio-joined"), reading(o, rate, "monoio-buffered")) == ("level", "level"), (rate, o)


def test_a_side_is_decided_by_the_p_after_holm():
    m = scorer()
    h = object.__new__(m.Host)
    h.floor = lambda rate: 1.0
    for ends, word in (({"ratio": 0.8, "lo": 0.78, "hi": 0.82}, "ahead"), ({"ratio": 1.25, "lo": 1.22, "hi": 1.28}, "behind")):
        for p, after_holm, says in ((0.004, 0.049, word), (0.004, 0.05, "level"), (0.004, 0.1, "level")):
            h.scores = {("tokio-joined", 650_000): {**ends, "p": p, "holm": after_holm}}
            assert h.side("tokio-joined", 650_000) == says, (p, after_holm, word)


def test_the_floor_is_of_its_own_rate_and_host(tmp_path):
    o = report(tmp_path, change=lambda s, rep: s.update(p99=s["p99"] * 2) if s["trial"] == "smol-buffered-twin" and s["offered"] == 500_000 else None)
    assert all(reading(o, 500_000, r) == "level" for r in RIVALS), o
    untouched(o, 500_000)


# ---- the validity rules: one planted fault each ----

def test_a_late_step_is_no_valid_run(tmp_path):
    for trial, touched in (("tokio-joined", ["tokio-joined"]), ("rt2-buffered", RIVALS)):
        # The flag of the binary and the figure say the same; each alone is enough. 50 us is not over 50 us.
        for new in ({"lag_p99": 50_001, "valid": False}, {"lag_p99": 50_001}, {"valid": False}):
            o = report(tmp_path, change=once(800_000, trial, {7}, **new))
            for r in RIVALS:
                assert reading(o, 800_000, r).startswith("NO RESULT") == (r in touched), (trial, new, r, o)
            assert f"host 1: {trial} 19 of 20 valid runs" in reading(o, 800_000, touched[0]), o
        untouched(o, 800_000)
    o = report(tmp_path, change=once(800_000, "tokio-joined", {7}, lag_p99=50_000))
    untouched(o)


def test_a_late_step_with_a_lost_request_is_late_and_not_the_servers(tmp_path):
    o = report(tmp_path, change=once(950_000, "tokio-joined", {3}, lag_p99=60_000, valid=False, lost=5))
    assert reading(o, 950_000, "tokio-joined").startswith("NO RESULT") and "does not hold" not in o.split("# Both hosts")[0].split("## 950,000")[2], o


@pytest.mark.parametrize("new", ({"lost": 1}, {"achieved": 0.98 * 800_000}, {"achieved": 0.98999 * 800_000}), ids=("lost", "short", "just-short"))
def test_a_lost_request_or_under_99_percent_is_worse_than_any_p99_and_valid(tmp_path, new):
    # tokio-joined would be the faster server by its p99, and does not hold the rate: rt2 is ahead, and nothing is missing.
    fast = {**SLOW, "tokio-joined": 0.5}
    o = score(*(host(tmp_path, h, factors=fast, change=at(800_000, "tokio-joined", **new)) for h in (0, 1))).stdout
    assert reading(o, 800_000, "tokio-joined") == "ahead" and reading(o, 650_000, "tokio-joined") == "behind", o
    assert "does not hold this rate in 20 of 20" in o
    # The same fault in rt2 and its twin: behind every rival there, however low its p99 is, and not competitive.
    ours = lambda s, rep: s.update(new) if s["trial"].startswith("rt2") and s["offered"] == 800_000 else None
    o = score(*(host(tmp_path, h, change=ours) for h in (0, 1))).stdout
    assert all(reading(o, 800_000, r) == "behind" for r in RIVALS), o
    assert near(o, 800_000).startswith("not competitive: rt2-buffered does not hold this rate") and joined_range(o).startswith("not competitive"), o
    untouched(o, 800_000)


def test_99_percent_achieved_holds_the_rate(tmp_path):
    o = report(tmp_path, change=at(800_000, "tokio-joined", achieved=0.99 * 800_000))
    assert "does not hold this rate" not in o
    untouched(o)


def test_one_run_that_does_not_hold_is_the_last_in_the_order_and_gives_that_side_no_lead(tmp_path):
    o = report(tmp_path, change=once(650_000, "rt2-buffered", {4}, lost=3))
    assert "does not hold this rate in 1 of 20" in o
    assert all(reading(o, 650_000, r) == "level" for r in RIVALS), o   # not "NO RESULT": the run is there
    assert near(o, 650_000) == "competitive"   # the median is of 19 good runs and one that is worse than all
    untouched(o, 650_000)


def test_a_step_whose_senders_never_finished_is_the_servers(tmp_path):
    """The binary writes no lag for it, a rate of 0 and the largest number it has as p99."""
    dead = dict(achieved=0.0, echoes=0, lost=3_600_000, p50=NEVER, p99=NEVER, lag_p99=None, valid=True)
    o = score(*(host(tmp_path, h, change=at(950_000, "glommio-buffered", **dead)) for h in (0, 1))).stdout
    assert reading(o, 950_000, "glommio-buffered") == "ahead" and "does not hold this rate in 20 of 20" in o, o
    bad = score(host(tmp_path, 0), host(tmp_path, 1, change=once(950_000, "glommio-buffered", {2}, lag_p99=None)))
    assert bad.returncode != 0 and "lag_p99" in bad.stderr and "host-1.jsonl:14" in bad.stderr, bad   # not known, in a step that ran


def test_two_servers_that_do_not_hold_a_rate_are_not_competitive(tmp_path):
    lost = lambda s, rep: s.update(lost=9) if s["offered"] == 950_000 and s["trial"].startswith(("rt2", "smol")) else None
    o = score(*(host(tmp_path, h, change=lost) for h in (0, 1))).stdout
    assert near(o, 950_000).startswith("not competitive") and "does not hold" in near(o, 950_000), o
    untouched(o, 950_000)


def test_19_valid_runs_are_no_result(tmp_path):
    drop = lambda s, rep: "drop" if (s["trial"], s["offered"], rep) == ("compio-buffered", 500_000, 20) else None
    for how in (dict(change=drop), dict(lose={("compio-buffered", 20)}, status="FAILED compio-buffered/echo64r/rep20\n" + OK)):
        o = report(tmp_path, **how)
        assert "host 1: compio-buffered 19 of 20 valid runs" in reading(o, 500_000, "compio-buffered"), o
        assert reading(o, 500_000, "compio-buffered").startswith("NO RESULT") and reading(o, 500_000, "tokio-joined") == "ahead"
    assert reading(o, 350_000, "compio-buffered").startswith("NO RESULT")   # the whole run is gone, so at every rate


def test_no_floor_no_result(tmp_path):
    for trial in FLOOR_TRIALS:
        for rounds in (set(range(1, 21)), {9}):   # the trial has no valid run at that rate, and it is one short
            o = report(tmp_path, change=once(500_000, trial, rounds, lag_p99=90_000, valid=False))
            assert all(reading(o, 500_000, r).startswith("NO RESULT") and f"no twin floor ({trial} " in reading(o, 500_000, r) and "host 0" not in reading(o, 500_000, r) for r in RIVALS), (trial, o)
            assert near(o, 500_000).startswith("NO RESULT") and joined_range(o).startswith("NO RESULT"), o
            untouched(o, 500_000)


def test_a_trial_that_is_absent_from_the_file(tmp_path):
    for twin in ("rt2-buffered-twin", "smol-buffered-twin"):
        o = report(tmp_path, lose={(twin, rep) for rep in range(1, 21)})
        assert all("no twin floor" in reading(o, rate, r) and reading(o, rate, r).startswith("NO RESULT") for rate in RATES for r in RIVALS), o
    o = report(tmp_path, lose={("monoio-buffered", rep) for rep in range(1, 21)})
    assert all(reading(o, rate, "monoio-buffered").startswith("NO RESULT") and reading(o, rate, "tokio-joined") == "ahead" for rate in RATES), o


def test_one_host_alone_has_no_result(tmp_path):
    o = score(host(tmp_path, 0))
    assert o.returncode == 0 and "NO RESULT: two hosts are needed, and this is one." in o.stdout
    assert "# Both hosts" not in o.stdout and "ahead" not in o.stdout.replace("Ahead", ""), o.stdout


def test_a_pair_that_is_missing_counts_in_holm_over_25(tmp_path):
    m = scorer()
    # 5 pairs of one rate with a raw p of 0.004: over 25 the smallest is 0.1, over the five that are there it is 0.02.
    tested = {("rival", i): {"p": 0.004} for i in range(5)}
    m.add_holm(tested)
    assert [round(c["holm"], 6) for c in tested.values()] == [0.1, 0.1, 0.1, 0.1, 0.1]
    full = {("rival", i): {"p": 0.004} if i else None for i in range(25)}
    m.add_holm(full)
    assert round(full["rival", 1]["holm"], 6) == 0.1 and full["rival", 0] is None
    # In a report: with four of the five rates gone on both hosts the p of the pairs that are left is still times 25, 24 and so on.
    only = lambda s, rep: None if s["offered"] == 650_000 else "drop"
    o = score(*(host(tmp_path, h, change=only) for h in (0, 1))).stdout
    raw = 1 / 2001
    assert f"p {25 * raw:.4f}" in row(o, 650_000, "smol-buffered")[2] and reading(o, 650_000, "tokio-joined") == "ahead", o
    assert reading(o, 350_000, "tokio-joined").startswith("NO RESULT") and joined_range(o).startswith("NO RESULT")


def test_two_groups_are_said_and_the_ratio_is_quoted_by_its_worse_end(tmp_path):
    # 4 of 20 runs of smol are 30% faster than the rest: the gap is far over 10% of the median.
    split = lambda n: lambda s, rep: s.update(p99=round(s["p99"] * 0.7)) if s["trial"] == "smol-buffered" and s["offered"] == 650_000 and rep <= n else None
    o = report(tmp_path, change=split(4))
    sound, hit = row(o, 650_000, "smol-buffered")[2:4]
    assert "two groups" not in sound and "smol-buffered ran in two groups" in hit, o
    high = hit.split(" to ")[1].split(")")[0]
    assert f"quoted as {high}" in hit and float(high) > float(hit.split()[0]), hit   # the high end: a higher p99 of rt2
    assert "two groups" not in "".join(row(o, 650_000, "tokio-joined") + row(o, 500_000, "smol-buffered"))
    assert "ran in two groups" in o.split("# Both hosts")[0].split("## 650,000")[2]   # beside its sorted values
    # Beside every ratio of rt2 when rt2 is the one.
    o = report(tmp_path, change=lambda s, rep: s.update(p99=round(s["p99"] * 0.7)) if s["trial"] == "rt2-buffered" and s["offered"] == 650_000 and rep <= 4 else None)
    assert all("rt2-buffered ran in two groups" in row(o, 650_000, r)[3] for r in RIVALS), o
    # Two runs on one side are no group.
    assert "two groups" not in both(report(tmp_path, change=split(2))).split("### Pairs")[1]


def test_the_rule_of_two_groups_at_its_limits():
    g = scorer().two_groups
    assert g([100] * 3 + [112] * 17) and g([100] * 17 + [111] * 3)
    assert not g([100] * 2 + [111] * 18) and not g([100] * 18 + [130] * 2)
    assert not g([100] * 17 + [110] * 3)   # exactly 10% of the median is not over 10%
    assert not g([100] * 10 + [105] * 7 + [112] * 3)
    assert not g([100] * 5 + [112] * 13 + [180] * 2)   # the largest gap has two runs beyond it, and only that gap is looked at
    assert not g([]) and not g([100]) and not g([100] * 20)
    assert g([111, 100] * 10)   # in any order


def test_competitive_is_the_median_ratio_on_both_hosts(tmp_path):
    exact = lambda ours: lambda s, rep: s.update(p99={"rt2-buffered": ours, "rt2-buffered-twin": ours}.get(s["trial"], 950_000) + rep % 2)
    two = lambda a, b: score(host(tmp_path, 0, change=exact(a)), host(tmp_path, 1, change=exact(b))).stdout
    assert joined_range(two(999_000, 999_000)) == "competitive at all five rates"
    for a, b in ((1_001_000, 999_000), (999_000, 1_001_000)):   # a mean over both hosts would pass
        o = two(a, b)
        assert all(near(o, rate) == "not competitive" for rate in RATES), (a, b, o)
    assert "1.053" in both(o)
    assert scorer().is_near(1 / 0.95) and not scorer().is_near(1 / 0.95 + 1e-6)


def test_the_joined_range_needs_all_five_rates(tmp_path):
    slow = {**{t: 1.0 for t in SLOW}, "rt2-buffered": lambda rate: 1.2 if rate == 950_000 else 1.0, "rt2-buffered-twin": lambda rate: 1.2 if rate == 950_000 else 1.0}
    o = report(tmp_path, factors=slow)
    assert [near(o, rate) for rate in RATES] == ["competitive"] * 4 + ["not competitive"] and joined_range(o) == "not competitive at 950,000", o


def test_a_host_cut_off_by_its_deadline_needs_18_whole_rounds(tmp_path):
    for full, more in ((18, 0), (18, 5), (19, 7)):
        o = report(tmp_path, full=full, more=more, status=CUT)
        untouched(o)
        assert f"Host 1 was cut off by its deadline: rounds 1 to {full} are scored" in both(o) and "Host 0 was" not in o, o
    o = report(tmp_path, full=17, more=5, status=CUT)
    assert all(reading(o, rate, r).startswith("NO RESULT") for rate in RATES for r in RIVALS) and "after 17 whole rounds" in both(o), o
    # Without the mark of the deadline 18 rounds are 18 of 20.
    o = report(tmp_path, full=18, status="STOPPED after round 18: no valid step of smol-buffered\nexit=6 phase=start\n")
    assert "18 of 20 valid runs" in reading(o, 350_000, "tokio-joined") and "cut off" not in o, o
    # A late step in one of the 18 whole rounds is a run short of the 18.
    o = report(tmp_path, full=18, status=CUT, change=once(650_000, "tokio-joined", {2}, lag_p99=70_000, valid=False))
    assert "tokio-joined 17 of 18 valid runs" in reading(o, 650_000, "tokio-joined"), o


def test_a_host_that_ended_itself_has_no_result_at_any_rate_and_the_report_says_so(tmp_path):
    lost = ", ".join(f"{rate} lost by rt2-buffered-twin in round 6" for rate in RATES)
    ended = f"LOST 350000: rt2-buffered-twin had no valid step at it in round 6\nSTOPPED after round 6: no rate left ({lost})\nexit=6 phase=start\n"
    for full in (6, 20):   # by the mark in its status file, however many rounds are in the host file
        o = report(tmp_path, full=full, status=ended)
        assert all("host 1: it ended itself after round 6" in reading(o, rate, r) and reading(o, rate, r).startswith("NO RESULT") for rate in RATES for r in RIVALS), o
        assert all(near(o, rate).startswith("NO RESULT") for rate in RATES) and joined_range(o).startswith("NO RESULT")
        assert o.count("ended itself after round 6 and has no result at any rate: no rate left (350000 lost by") == 2 and "host 0" not in reading(o, 350_000, "tokio-joined"), o
    # A rate that was lost while the others went on costs that rate alone.
    o = report(tmp_path, status="LOST 500000: smol-buffered had no valid step at it in round 9\n" + OK, change=once(500_000, "smol-buffered", {9}, lag_p99=60_000, valid=False))
    assert reading(o, 500_000, "tokio-joined").startswith("NO RESULT") and "ended itself" not in o
    untouched(o, 500_000)


@pytest.mark.parametrize("env, says", (({"run_id": "art2-rtput-2-2"}, "2 launches"), ({"sha": "b" * 40}, "2 commits"), ({"host_index": 0}, "host_index"),
                                       ({"run_id": None}, "run_id"), ({"sha": None}, "sha"), ({"host_index": None}, "host_index")))
def test_hosts_of_two_launches_or_two_commits_are_refused(tmp_path, env, says):
    o = score(host(tmp_path, 0), host(tmp_path, 1, env=env))
    assert o.returncode == 2 and o.stdout == "" and says in o.stderr, o


def test_a_host_without_its_env_file_is_refused(tmp_path):
    a, b = host(tmp_path, 0), host(tmp_path, 1)
    (b.parent / "env.txt").unlink()
    o = score(a, b)
    assert o.returncode == 2 and o.stdout == "" and "env.txt" in o.stderr, o


# ---- records that are not what the page registers ----

@pytest.mark.parametrize("change, says", (
    (once(650_000, "tokio-joined", {1}, knobs={"flavor": "multi_thread"}), "differ"),
    (lambda s, rep: s.update(knobs={}) if s["trial"] == "smol-buffered-twin" else None, "its line in the trials file"),
    (once(650_000, "tokio-joined", {1}, runtime="tokio"), "differ"),
    (once(650_000, "tokio-joined", {1}, trial="tokio-base"), "differ"),
    (lambda s, rep: s.update(trial="tokio-base") if s["trial"] == "tokio-joined" else None, "tokio-base"),
    (once(650_000, "tokio-joined", {1}, offered=700_000), "700,000"),
    (once(650_000, "tokio-joined", {1}, offered=500_000), "twice"),
    (lambda s, rep: s.update(workload="echo4kr"), "echo64r"),
    (once(650_000, "tokio-joined", {1}, kind="tput"), "kind"),
    (once(650_000, "tokio-joined", {1}, wall_ms=2570), "wall_ms"),
    (once(650_000, "tokio-joined", {1}, p99=None), "p99"),
    (once(650_000, "tokio-joined", {1}, p99=0), "p99"),
    (once(650_000, "tokio-joined", {1}, lost=-1), "lost"),
    (once(650_000, "tokio-joined", {1}, valid=1), "valid"),
    (lambda s, rep: s.pop("achieved") and None if rep == 1 else None, "achieved"),
))
def test_a_record_that_is_not_registered_is_refused(tmp_path, change, says):
    o = score(host(tmp_path, 0), host(tmp_path, 1, change=change))
    assert o.returncode != 0 and o.stdout == "" and says in o.stderr and "host-1.jsonl:" in o.stderr and "Traceback" not in o.stderr, o


def test_a_step_without_one_echo_does_not_hold_its_rate_and_refuses_no_file(tmp_path):
    """The program writes the p99 of an empty histogram, 0, when a server takes the requests and never answers. All of them are lost then."""
    silent = once(650_000, "tokio-joined", {1, 2}, p99=0, achieved=0.0, lost=2_925_000)
    o = score(host(tmp_path, 0), host(tmp_path, 1, change=silent))
    assert o.returncode == 0, o.stderr
    assert "does not hold this rate in 2 of 20" in o.stdout.split("# Host file")[2].split("## 650,000")[1].split("| tokio-joined |")[1].splitlines()[0], o.stdout
    # a server that stops after the warm-up answers that half second, and all 4 s that are measured are lost
    warm = once(650_000, "tokio-joined", {1, 2}, p99=0, achieved=0.0, echoes=325_000, lost=2_600_000)
    assert score(host(tmp_path, 0), host(tmp_path, 1, change=warm)).stdout == o.stdout
    late = once(650_000, "tokio-joined", {1, 2}, p99=0, achieved=0.0, lost=2_925_000, valid=False)
    assert "late senders in 2" in score(host(tmp_path, 0), host(tmp_path, 1, change=late)).stdout


@pytest.mark.parametrize("damage", [dict(achieved=300_000.0, lost=0), dict(valid=False, lost=0), dict(lost=1),
                                    dict(achieved=0.0, lost=0), dict(achieved=0.0, lost=1), dict(achieved=0.0, lost=2_599_999), dict(achieved=0.0, lost=1, lag_p99=None)])
def test_a_p99_of_0_beside_echoes_that_came_back_is_refused(tmp_path, damage):
    o = score(host(tmp_path, 0), host(tmp_path, 1, change=once(650_000, "tokio-joined", {1}, p99=0, **damage)))
    assert o.returncode != 0 and o.stdout == "" and "p99 is 0" in o.stderr, o


def test_rounds_and_copies(tmp_path):
    def rewritten(f):
        a, b = host(tmp_path, 0), host(tmp_path, 1)
        rows = [json.loads(ln) for ln in b.read_text().splitlines()]
        b.write_text("".join(json.dumps(r) + "\n" for r in f(rows, [json.loads(ln) for ln in a.read_text().splitlines()])))
        o = score(a, b)
        assert o.returncode != 0 and o.stdout == "", o
        return o.stderr
    for rep in (0, 21, None, True, "1", 1.0):
        assert "round (rep)" in rewritten(lambda rows, _: [{**rows[0], "rep": rep}, *rows[1:]]), rep
    assert "two records of round 1" in rewritten(lambda rows, _: [*rows[:8], {**rows[8], "rep": 1}, *rows[9:]])
    assert "the same record" in rewritten(lambda rows, _: [*rows[:-8], {**rows[0], "rep": 20}, *rows[-7:]])   # one run under two rounds
    assert "the same record" in rewritten(lambda rows, other: other)   # one host given as two
    assert "malformed" in rewritten(lambda rows, _: [[1], *rows]) and "steps" in rewritten(lambda rows, _: [{"rep": 1}, *rows[1:]])
    assert "steps" in rewritten(lambda rows, _: [{**rows[0], "steps": []}, *rows[1:]])
    o = score(host(tmp_path, 0), tmp_path / "host-0" / "host-0.jsonl")
    assert o.returncode == 2 and "same file" in o.stderr


# ---- the stored records of the search ----

def search_file(tmp_path, h, factors=SLOW, change=lambda r, i: None, trials=tuple(TRIALS)):
    """Search records (ARL_TPUT_MODE=full). The p99 is a straight line through the rates, so the answer at any rate is known."""
    path, rows = tmp_path / f"search-{h}.jsonl", []
    for i in range(20):
        for t in trials:
            if t.endswith("-twin"):
                continue
            runtime, knobs = TRIALS[t]
            slope = factors.get(t, 1.0) * (1 + random.Random(f"{h}|{t}|{i}").uniform(-0.01, 0.01))
            steps = [{"offered_rate": x, "achieved_rate": x - 1.0, "corrected_p99": round(x * slope), "lag_p99": 900, "lost": 0, "valid": True, "passed": x < 1e6,
                      "server_cpu_ms": 3500, "gen_cpu_ms": 9000, "ops_per_cpu_s": 1e5, "blocked_ms": 0, "recv_busy": 0.3, "wall_ms": 3570}
                     for x in (240_000.0 + i, 540_000.0 + i, 1_215_000.0 + i, 810_000.0 + i)]   # not in order, as after a bisection
            r = {"kind": "tput", "runtime": runtime, "workload": "echo64r", "trial": t, "knobs": knobs, "mst1ms": 9e5 + i, "mst_capped": False, "gen_limited": False,
                 "dropped": 0, "gen_invalid": False, "steps": steps, "points": [], "rep": i + 1}
            if change(r, i) != "drop":
                rows.append(json.dumps(r) + "\n")
    path.write_text("".join(rows))
    return path


def test_stored_records_are_read_at_one_rate_and_are_no_result(tmp_path):
    o = score("--stored", search_file(tmp_path, 0), search_file(tmp_path, 1, factors={t: 1.6 for t in SLOW}))
    assert o.returncode == 0, o.stderr
    assert o.stdout.startswith("NOT A RESULT OF THIS ROUND"), o.stdout[:200]
    cells = row(o.stdout, 650_000, "tokio-joined")
    assert abs(float(cells[2].split()[0]) - 1 / 1.3) < 0.01 and abs(float(cells[3].split()[0]) - 1 / 1.6) < 0.01, cells
    assert all("no twin floor" in reading(o.stdout, 650_000, r) and reading(o.stdout, 650_000, r).startswith("NO RESULT") for r in RIVALS)
    assert "350,000" not in o.stdout and "all five" not in o.stdout


def test_the_value_between_two_steps_is_on_the_line_between_them():
    f = scorer().between
    s = lambda rate, p99, **new: {"offered_rate": rate, "achieved_rate": rate, "corrected_p99": p99, "lag_p99": 5, "lost": 0, "valid": True, **new}
    steps = [s(900, 9_000), s(500, 1_000), s(700, 3_000), s(100, 50)]
    assert f(steps, 650) == 2_500 and f(steps, 700) == 3_000 and f(steps, 800) == 6_000
    assert f(steps, 901) == f(steps, 99) == "missing"
    assert f([s(500, 1_000), s(700, 3_000, lag_p99=50_001)], 650) == "late" and f([s(500, 1_000), s(700, 3_000, lost=1)], 650) == NEVER
    assert f([s(500, 1_000), s(700, 3_000, achieved_rate=690)], 650) == NEVER


def test_the_validity_rules_hold_on_stored_records_too(tmp_path):
    late = lambda r, i: [s.update(lag_p99=60_000, valid=False) for s in r["steps"] if s["offered_rate"] > 7e5] and None if r["trial"] == "tokio-joined" and i == 3 else None
    o = score("--stored", search_file(tmp_path, 0), search_file(tmp_path, 1, change=late)).stdout
    assert "host 1: tokio-joined 19 of 20 valid runs" in reading(o, 650_000, "tokio-joined"), o
    o = score("--stored", search_file(tmp_path, 0), search_file(tmp_path, 1, change=lambda r, i: "drop" if r["trial"] == "smol-buffered" and i == 3 else None)).stdout
    assert "host 1: smol-buffered 19 of 20 valid runs" in reading(o, 650_000, "smol-buffered"), o


def test_stored_records_and_records_of_the_round_are_not_mixed(tmp_path):
    a = score(search_file(tmp_path, 0), search_file(tmp_path, 1))
    b = score("--stored", host(tmp_path, 0), host(tmp_path, 1))
    assert a.returncode != 0 and b.returncode != 0 and a.stdout == "" and "Traceback" not in a.stderr + b.stderr and "malformed" in b.stderr, (a, b)
    assert score("--at", 500_000, host(tmp_path, 0)).returncode == 2   # the rates of the round are fixed


def test_the_real_command_with_all_its_shuffles(tmp_path):
    p = subprocess.run([sys.executable, SCRIPT, host(tmp_path, 0), host(tmp_path, 1)], capture_output=True, text=True, cwd=ROOT)
    assert p.returncode == 0 and p.stderr == "", p.stderr
    assert reading(p.stdout, 950_000, "compio-buffered") == "ahead" and joined_range(p.stdout) == "competitive at all five rates"

"""scripts/floor_table.py: what the two hosts of TPUT_STAGE=floor say. Every expected figure is worked out by hand from the numbers in `host`."""
import json
import pathlib
import shutil
import subprocess
import sys

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
RATES = {"rt2-base": 300000, "null-et": 330000, "null-batch": 480000, "rt2-park": 290000, "tokio-base": 280000}
STEP = {"offered": 1000, "achieved": 1000.0, "p99": 90000, "lost": 0, "valid": True}


def host(d, rates=RATES, runs=20, outside=20, unknown=2, limited=(), valid=True, reps=3, server_cpu_ms=100, step=STEP, second=None, profiled=(137073, 252000), high="rt2-park"):
    """One host folder: `runs` runs a trial, a profile of 100 busy samples of 1 ms with `outside` of them in the runtime, and two runs that
    counted. The second of those is late and found something else, or it is as `second` says."""
    (d / "floor").mkdir(parents=True)
    with open(d / "host-0.jsonl", "w") as f:
        for t, m in rates.items():
            for i in range(runs):
                f.write(json.dumps({"trial": t, "mst1ms": m and m + (i - (runs - 1) / 2) * 10, "mst_capped": False, "gen_limited": t in limited,
                                    "closed_ops_s": f"{d.name}, run {i}"}) + "\n")   # not read; the figures of two real runs are never all the same
    for rate, out in zip(profiled, (90, outside)):
        for r in range(1, reps + 1):
            p = d / "floor" / f"profile-{rate}-{r}"
            p.mkdir()
            rows = {"kernel send": 100 - out - unknown, "runtime": out - 3, "program": 2, "other user code": 1, "unknown": unknown}
            one = {"rows": rows, "busy": 100, "idle": 50, "sample_ms": 1, "server_cpu_ms": server_cpu_ms, **step, "valid": valid}
            (p / "shares.json").write_text(json.dumps({high if rate == 252000 else "rt2-park": one}))
    with open(d / "floor" / "counts.jsonl", "w") as f:
        for r, change, waiting in ((1, {}, [30, 10, 5, 0, 5]), (2, second or {"valid": False}, [0, 0, 0, 0, 50])):
            calls = {"waiting": waiting, "reads": 60, "epolls": 40, "asked": 30}
            one = {"trial": "rt2-park", "echoes": 100, "server_cpu_ms": 100, "ask_ns": 100000.0, "calls": calls, **STEP, **change}
            f.write(json.dumps({"part": 90, "rep": r, "run": one}) + "\n")
    return d


def run(*a):
    return subprocess.run([sys.executable, str(ROOT / "scripts/floor_table.py"), *map(str, a)], capture_output=True, text=True)


def report(tmp_path, one=None, two=None):
    r = run("report", host(tmp_path / "a", **(one or {})), host(tmp_path / "b", **(two if two is not None else one or {})))
    assert r.returncode == 0, r.stderr
    return r.stdout


def rules(text):
    """The answers of the last four lines, in order."""
    return [l.rsplit(": ", 1)[1] for l in text.split("## The rules")[1].splitlines() if l.startswith("- ")]


def test_medians_are_what_the_host_script_reads(tmp_path):
    r = run("medians", host(tmp_path / "a") / "host-0.jsonl")
    assert r.stdout.splitlines() == [f"{t} {m}" for t, m in RATES.items()]


def test_a_median_of_nothing_is_no_rate(tmp_path):
    r = run("medians", host(tmp_path / "a", rates=RATES | {"null-et": 0}) / "host-0.jsonl")
    assert r.stdout.splitlines() == [f"{t} {m}" for t, m in RATES.items() if t != "null-et"]


def test_the_tables(tmp_path):
    text = report(tmp_path)
    assert "| null-et | 330,000 | 20 | 1.10 | 330,000 | 20 | 1.10 |" in text
    assert "| 0 | 252,000 | rt2-park | 20.0 to 20.0 | 20.0 to 20.0 | 22.0 to 22.0 | 0.0 to 0.0 | 3 of 3 |" in text
    # the run that was not late, 50 reads: 30 found one, 10 two, 5 three, 5 five; (30 + 20 + 15 + 25) / 50 = 1.8. 60 reads and 40 waits for 100
    # echoes. The counter asked 30 times for 0.1 ms, 3 of the 100 ms.
    assert "| 1 | rt2-park | 90% | 60.0 | 20.0 | 10.0 | 10.0 | 1.80 | 0.60 | 0.40 | 3.0 | **1 of 3** |" in text
    assert "| 1 | rt2-park | 90% | 2 | 1.000 | 90 | 0 | **no** |" in text


@pytest.mark.parametrize("second, said", [
    ({"achieved": 989.0}, "0.989 | 90 | 0 | yes"), ({"p99": 1000001}, "1.000 | 1000 | 0 | yes"), ({"lost": 1}, "1.000 | 90 | 1 | yes"), ({"valid": False}, "1.000 | 90 | 0 | **no**")])
def test_a_run_that_did_not_hold_its_rate_is_kept_apart(tmp_path, second, said):
    text = report(tmp_path, {"second": second})
    assert "| 1.80 | 0.60 | 0.40 | 3.0 | **1 of 3** |" in text
    assert f"| 0 | rt2-park | 90% | 2 | {said} |" in text


def test_a_run_at_the_limits_holds(tmp_path):
    # with it, 100 reads: 30 one, 10 two, 5 three, 55 five, so (30 + 20 + 15 + 275) / 100 = 3.4
    assert "| 30.0 | 10.0 | 5.0 | 55.0 | 3.40 | 0.60 | 0.40 | 3.0 | **2 of 3** |" in report(tmp_path, {"second": {"achieved": 990.0, "p99": 1000000}})


def test_a_pair_without_a_count_has_a_line(tmp_path):
    part = report(tmp_path).split("## Messages that a read found")[1].split("\n## ")[0]
    # ten trials of configs/throughput/floor.trials at four rates on two hosts; each host has one pair
    assert part.count("| NO RESULT |") == 78
    assert "| 1 | tokio-buffered | 100% | NO RESULT |" in part


def test_a_trial_that_one_host_lacks_is_shown(tmp_path):
    text = report(tmp_path, {"rates": {t: m for t, m in RATES.items() if t != "null-et"}}, {})
    assert "| null-et | NO RESULT | 0 | - | 330,000 | 20 | 1.10 |" in text
    assert "| null | NO RESULT | 0 | - | NO RESULT | 0 | - |" in text


@pytest.mark.parametrize("zero", ["rt2-base", "null-et"])
def test_a_median_of_zero_is_no_result(tmp_path, zero):
    text = report(tmp_path, {"rates": RATES | {zero: 0}})
    assert f"| {zero} | NO RESULT | 20 | - |" in text
    assert rules(text)[0] == "NO RESULT"


def test_the_claim_stands_when_neither_rule_is_met(tmp_path):
    # 330 / 300 = 1.10, 22% with unknown, 480 / 330 = 1.45. The 90% at the lower rate decides nothing.
    assert rules(report(tmp_path)) == ["no", "no", "stands", "no"]


def test_the_plain_server_is_also_put_over_the_runtime_that_sleeps(tmp_path):
    # 330 / 290; the rule itself stays the one over rt2-base
    assert "null-et over rt2-park, which sleeps as null-et does: 1.14 and 1.14\n" in report(tmp_path)


def test_a_faster_plain_server_refutes_the_claim(tmp_path):
    assert rules(report(tmp_path, {"rates": RATES | {"null-et": 360000}})) == ["yes", "no", "refuted", "no"]


def test_a_large_share_outside_the_kernel_refutes_the_claim(tmp_path):
    assert rules(report(tmp_path, {"outside": 26})) == ["no", "yes", "refuted", "no"]


def test_samples_without_a_name_leave_it_open(tmp_path):
    assert rules(report(tmp_path, {"outside": 20, "unknown": 6}))[1:3] == ["open", "open"]


def test_a_share_over_the_limit_by_one_clock_only_leaves_it_open(tmp_path):
    # 26 of 100 ms by the samples, 26 of 125 by /proc/stat
    text = report(tmp_path, {"outside": 26, "server_cpu_ms": 125})
    assert "| 20.8 to 20.8 | 26.0 to 26.0 | 28.0 to 28.0 | 20.0 to 20.0 | 3 of 3 |" in text
    assert rules(text)[1:3] == ["open", "open"]


def test_a_share_under_the_limit_by_one_clock_only_leaves_it_open(tmp_path):
    # 24 of 100 ms by the samples, 24 of 80 by /proc/stat
    assert rules(report(tmp_path, {"outside": 24, "unknown": 0, "server_cpu_ms": 80}))[1:3] == ["open", "open"]


def test_both_clocks_over_the_limit_say_yes(tmp_path):
    # 30 of 100, 30 of 115 = 26.1
    assert rules(report(tmp_path, {"outside": 30, "server_cpu_ms": 115}))[1] == "yes"


@pytest.mark.parametrize("change", [{"high": "tokio-base"}, {"profiled": (137073,)}, {"profiled": (137073, 251999)}])
def test_another_rate_never_stands_in_for_the_right_one(tmp_path, change):
    # rt2-park is over 25% at the fixed rate, which the rule does not ask for. 90% of the 280,000 of tokio-base are 252,000, not 251,999.
    assert rules(report(tmp_path, change))[1:3] == ["NO RESULT", "NO RESULT"]


@pytest.mark.parametrize("outside, said", [(20, "no"), (40, "yes")])
def test_the_right_rate_decides_also_when_the_fixed_one_is_higher(tmp_path, outside, said):
    # 90% of 40,001 are 36,000. At 137,073 the fixture has 90% outside the kernel.
    change = {"rates": RATES | {"tokio-base": 40001}, "profiled": (137073, 36000), "outside": outside}
    assert rules(report(tmp_path, change))[1] == said


@pytest.mark.parametrize("lacks", ["rt2-park", "tokio-base"])
def test_no_right_rate_without_both_highest_rates(tmp_path, lacks):
    assert rules(report(tmp_path, {"rates": {t: m for t, m in RATES.items() if t != lacks}}))[1] == "NO RESULT"


def with_runs(d, trial, change):
    """Every run of the trial found its median, so that no change moves the 90% rate, and run number i, from 0, becomes change(i, run). None: it is gone."""
    path, seen, out = d / "host-0.jsonl", 0, []
    for r in map(json.loads, path.read_text().splitlines()):
        if r["trial"] == trial:
            r, seen = change(seen, r | {"mst1ms": RATES[trial]}), seen + 1
        if r:
            out.append(json.dumps(r) + "\n")
    path.write_text("".join(out))
    return d


@pytest.mark.parametrize("bad_host", [0, 1])
@pytest.mark.parametrize("outside, said", [(20, "no"), (40, "yes")])
@pytest.mark.parametrize("trial", ["rt2-park", "tokio-base"])
@pytest.mark.parametrize("change", [
    pytest.param(lambda i, r: r if i else None, id="19 runs"),
    pytest.param(lambda i, r: r | {"mst_capped": i == 7}, id="one capped"),
    pytest.param(lambda i, r: r | {"gen_limited": i == 7}, id="one with a late generator")])
def test_a_rate_that_is_not_known_decides_nothing(tmp_path, change, trial, outside, said, bad_host):
    dirs = [with_runs(host(tmp_path / str(i), outside=outside), trial, change if i == bad_host else lambda _, r: r) for i in (0, 1)]
    assert rules(run("report", *dirs).stdout)[1] == "NO RESULT"
    # the same two hosts with all 20 runs, none of them a lower bound
    dirs = [with_runs(host(tmp_path / f"good {i}", outside=outside), trial, lambda _, r: r) for i in (0, 1)]
    assert rules(run("report", *dirs).stdout)[1] == said


def test_a_lower_bound_of_another_trial_does_not_matter_to_the_share(tmp_path):
    assert rules(report(tmp_path, {"limited": ("rt2-base", "null-et", "null-batch")}))[1] == "no"


@pytest.mark.parametrize("low, missing", [(152304, 0), (152306, 2)])
def test_the_fixed_rate_can_be_the_right_one(tmp_path, low, missing):
    # 90% of 152,304 are 137,073 and of 152,306 are 137,075. Only the profile at 137,073 is there.
    text = report(tmp_path, {"rates": RATES | {"tokio-base": low}, "profiled": (137073,)})
    assert text.count("| 90% of the lower maximum | every trial | NO RESULT |") == missing
    assert rules(text)[1] == ("NO RESULT" if missing else "yes")


@pytest.mark.parametrize("lacks", [0, 1])
def test_each_host_has_a_90_percent_rate_of_its_own(tmp_path, lacks):
    # as above: the profile at 137,073 is the right one for one host and not for the other
    hosts = [{"rates": RATES | {"tokio-base": 152306 if i == lacks else 152304}, "profiled": (137073,)} for i in (0, 1)]
    text = report(tmp_path, *hosts)
    assert [l for l in text.splitlines() if "90% of the lower maximum | every trial" in l] == [
        f"| {lacks} | 90% of the lower maximum | every trial | NO RESULT | - | - | - | 0 of 3, 3 missing |"]
    assert rules(text)[1] == "NO RESULT"
    assert "is not known" not in text


def reasons(text):
    """The lines under the 25% rule that say why a host has no 90% rate."""
    return [l for l in text.splitlines() if l.startswith("  the 90% rate of host ")]


def test_the_25_percent_rule_says_why_a_rate_is_not_known(tmp_path):
    a = with_runs(host(tmp_path / "a"), "tokio-base", lambda i, r: r | {"mst_capped": i < 3})
    b = with_runs(host(tmp_path / "b"), "rt2-park", lambda i, r: r if i else None)
    text = run("report", a, b).stdout
    assert reasons(text) == ["  the 90% rate of host 0 is not known: 3 of the 20 runs of tokio-base are only a lower bound",
                             "  the 90% rate of host 1 is not known: rt2-park has 19 runs and not 20"]
    lines = text.splitlines()
    assert lines[lines.index(reasons(text)[0]) - 1].startswith("- rt2-park over 25% outside the kernel")


def test_every_reason_of_a_host_is_named(tmp_path):
    a = with_runs(host(tmp_path / "a", rates=RATES | {"tokio-base": 0}), "rt2-park", lambda i, r: r | {"gen_limited": True} if i > 1 else None)
    text = run("report", a, host(tmp_path / "b")).stdout
    assert reasons(text) == ["  the 90% rate of host 0 is not known: rt2-park has 18 runs and not 20, 18 of the 18 runs of rt2-park are only a lower bound, "
                             "the median of tokio-base is no rate"]


def test_two_known_rates_need_no_reason(tmp_path):
    assert reasons(report(tmp_path)) == []


def test_a_rate_that_is_not_known_is_not_called_missing(tmp_path):
    # 90% of 152,304 are 137,073, and that profile is there. But the 152,304 are only a lower bound.
    text = report(tmp_path, {"rates": RATES | {"tokio-base": 152304}, "profiled": (137073,), "limited": ("tokio-base",)})
    assert "missing" not in "".join(l for l in text.splitlines() if "90% of the lower maximum" in l)
    for i in (0, 1):
        assert f"| {i} | 90% of the lower maximum | every trial | NO RESULT | - | - | - | the rate is not known |" in text


@pytest.mark.parametrize("unknown", [0, 1])
def test_not_known_and_missing_stand_at_the_right_host(tmp_path, unknown):
    hosts = [{"rates": RATES | {"tokio-base": 152306}, "profiled": (137073,), "limited": ("tokio-base",) if i == unknown else ()} for i in (0, 1)]
    said = ["the rate is not known" if i == unknown else "0 of 3, 3 missing" for i in (0, 1)]
    assert [l for l in report(tmp_path, *hosts).splitlines() if "90% of the lower maximum | every trial" in l] == [
        f"| {i} | 90% of the lower maximum | every trial | NO RESULT | - | - | - | {said[i]} |" for i in (0, 1)]


def damage_profile(d, change):
    path = d / "floor" / "profile-252000-2" / "shares.json"
    path.write_text(json.dumps({"rt2-park": change(json.loads(path.read_text())["rt2-park"])}))
    return d


@pytest.mark.parametrize("bad", [float("inf"), float("nan"), -1])
@pytest.mark.parametrize("key", ["busy", "sample_ms", "server_cpu_ms", "offered", "achieved", "p99", "lost", "runtime", "unknown"])
def test_a_profile_with_a_figure_that_is_no_number_is_refused(tmp_path, key, bad):
    d = damage_profile(host(tmp_path / "a"), lambda s: s | ({key: bad} if key in s else {"rows": s["rows"] | {key: bad}}))
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode != 0 and "profile-252000-2" in r.stderr and "Traceback" not in r.stderr
    assert "| 0 | 252,000 | rt2-park | 20.0 to 20.0 | 20.0 to 20.0 | 22.0 to 22.0 | 0.0 to 0.0 | 2 of 3, 1 missing |" in r.stdout
    assert rules(r.stdout) == ["no", "NO RESULT", "NO RESULT", "no"]


def test_rates_whose_median_is_no_number_cost_only_the_searches_of_their_host(tmp_path):
    d = with_runs(host(tmp_path / "a"), "null-et", lambda i, r: r | {"mst1ms": 1e308})
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode != 0 and "host-0.jsonl" in r.stderr and "Traceback" not in r.stderr
    assert "| null-et | NO RESULT | 0 | - | 330,000 | 20 | 1.10 |" in r.stdout
    m = run("medians", d / "host-0.jsonl")
    assert m.returncode != 0 and not m.stdout and "Traceback" not in m.stderr


def test_a_trial_name_that_is_no_text_costs_only_the_searches_of_its_host(tmp_path):
    r = run("report", with_runs(host(tmp_path / "a"), "null-et", lambda i, r: r | {"trial": 7}), host(tmp_path / "b"))
    assert r.returncode != 0 and "host-0.jsonl" in r.stderr and "Traceback" not in r.stderr
    assert "| null-et | NO RESULT | 0 | - | 330,000 | 20 | 1.10 |" in r.stdout


@pytest.mark.parametrize("change", [{"echoes": "100"}, {"echoes": float("nan")}, {"server_cpu_ms": "100"}, {"trial": 7}])
def test_a_damaged_count_costs_only_its_line(tmp_path, change):
    r = run("report", host(tmp_path / "a", second=change), host(tmp_path / "b"))
    assert r.returncode != 0 and "counts.jsonl, line 2" in r.stderr and "Traceback" not in r.stderr
    assert "| 0 | rt2-park | 90% | 60.0 | 20.0 | 10.0 | 10.0 | 1.80 | 0.60 | 0.40 | 3.0 | **1 of 3** |" in r.stdout
    assert rules(r.stdout) == ["no", "no", "stands", "no"]


@pytest.mark.parametrize("bad", [float("inf"), float("-inf"), float("nan")])
@pytest.mark.parametrize("which", [range(20), [7]])
def test_a_highest_rate_that_is_no_number_costs_only_the_searches_of_its_host(tmp_path, bad, which):
    d = with_runs(host(tmp_path / "a", profiled=(137073,)), "rt2-park", lambda i, r: r | {"mst1ms": bad} if i in which else r)
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode != 0 and "host-0.jsonl" in r.stderr and "Traceback" not in r.stderr
    assert "| null-et | NO RESULT | 0 | - | 330,000 | 20 | 1.10 |" in r.stdout
    assert "| 1 | rt2-park | 90% | 60.0 |" in r.stdout
    assert rules(r.stdout) == ["NO RESULT"] * 4


def test_a_profile_that_is_not_there_has_a_line(tmp_path):
    assert "| 0 | 252,000 | rt2-park | NO RESULT |" in report(tmp_path, {"high": "tokio-base"})


@pytest.mark.parametrize("outside", [20, 26])
@pytest.mark.parametrize("miss", [{"achieved": 989.0}, {"p99": 1000001}, {"lost": 1}])
def test_a_profile_that_did_not_hold_its_rate_decides_nothing(tmp_path, miss, outside):
    text = report(tmp_path, {"outside": outside, "step": STEP | miss}, {"outside": outside})
    assert "| 0.0 to 0.0 | 3 of 3, 3 did not hold the rate |" in text
    assert rules(text)[1:3] == ["NO RESULT", "NO RESULT"]


def test_one_repetition_that_did_not_hold_is_enough(tmp_path):
    d = host(tmp_path / "a", outside=26)
    path = d / "floor" / "profile-252000-2" / "shares.json"
    path.write_text(json.dumps({"rt2-park": json.loads(path.read_text())["rt2-park"] | {"achieved": 900.0}}))
    text = run("report", d, host(tmp_path / "b", outside=26)).stdout
    assert "| 3 of 3, 1 did not hold the rate |" in text
    assert rules(text)[1:3] == ["NO RESULT", "NO RESULT"]


def test_a_profile_that_just_held_its_rate_decides(tmp_path):
    assert rules(report(tmp_path, {"outside": 26, "step": STEP | {"achieved": 990.0, "p99": 1000000}}))[1] == "yes"


def test_hosts_that_disagree_leave_it_open(tmp_path):
    assert rules(report(tmp_path, {}, {"rates": RATES | {"null-et": 400000, "null-batch": 700000}})) == ["open", "no", "open", "open"]


def test_joined_writes(tmp_path):
    assert rules(report(tmp_path, {"rates": RATES | {"null-batch": 495000}}))[3] == "yes"


@pytest.mark.parametrize("change", [{"runs": 19}, {"limited": ("rt2-base",)}])
def test_no_ratio_without_twenty_runs_and_a_real_base(tmp_path, change):
    assert rules(report(tmp_path, change))[0] == "NO RESULT"


def test_a_lower_bound_can_say_yes_and_never_no(tmp_path):
    assert rules(report(tmp_path, {"limited": ("null-et",)}))[0] == "open"


def test_a_lower_bound_over_the_limit_says_yes(tmp_path):
    assert rules(report(tmp_path, {"limited": ("null-et",), "rates": RATES | {"null-et": 360000}}))[0] == "yes"


@pytest.mark.parametrize("change", [{"valid": False}, {"reps": 2}])
def test_no_share_from_a_late_generator_or_too_few_repetitions(tmp_path, change):
    assert rules(report(tmp_path, change))[1:3] == ["NO RESULT", "NO RESULT"]


def test_what_failed_on_a_host_is_in_the_report(tmp_path):
    d = host(tmp_path / "a")
    (d / "floor" / "status.txt").write_text("FAILED profile 252000 1 null-et: perf record\n")
    assert "- host 1: FAILED profile 252000 1 null-et: perf record\n" in run("report", host(tmp_path / "b"), d).stdout


def test_missing_counts_are_an_error_after_the_other_tables(tmp_path):
    d = host(tmp_path / "a")
    (d / "floor" / "counts.jsonl").unlink()
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode != 0 and "counts.jsonl" in r.stderr
    assert "| null-et | 330,000 | 20 | 1.10 | 330,000 | 20 | 1.10 |" in r.stdout
    assert rules(r.stdout) == ["no", "no", "stands", "no"]


# ---- the same runs twice, and hosts that do not belong together ----

NO_ENV = "Not checked in full, whether the hosts are of one launch and commit: host 0 has no env.txt that can be read; host 1 has no env.txt that can be read.\n\n"
RULES = """ of docs/floor-profile.md

- null-et at 1.2 times rt2-base or more, on both hosts: no
  null-et over rt2-park, which sleeps as null-et does: 1.14 and 1.14
- rt2-park over 25% outside the kernel at 90% of the lower maximum, in every repetition on both hosts: no
- so "the kernel, and not rt2, limits the echo rate": stands
- null-batch at 1.5 times null-et or more, on both hosts (joined writes are worth building): no
"""


def with_env(d, **env):
    """What the host writes into env.txt before its first run. None leaves a key out."""
    env = {"sha": "a" * 40, "host_index": d.name, "run_id": "run-1"} | env
    (d / "env.txt").write_text("".join(f"{k}={v}\n" for k, v in env.items() if v is not None) + "rustc 1.88.0\n")
    return d


def two(tmp_path, **env):
    """Two sound hosts, and what is another in the env.txt of the second."""
    return with_env(host(tmp_path / "0")), with_env(host(tmp_path / "1"), **env)


def test_the_answers_are_those_of_before_the_checks(tmp_path):
    """RULES is what the script printed for these two hosts at 7ba00be8. An env.txt adds nothing to the report, and without one it has a line more."""
    dirs = host(tmp_path / "0"), host(tmp_path / "1")
    without = run("report", *dirs)
    assert (without.returncode, without.stderr) == (0, "") and without.stdout.split("## The rules")[1] == RULES
    whole = run("report", *map(with_env, dirs))
    assert (whole.returncode, whole.stderr) == (0, "") and without.stdout == NO_ENV + whole.stdout


@pytest.mark.parametrize("env, says", [
    ({"run_id": "run-2"}, "2 launches (run_id): run-1, run-2"), ({"sha": "b" * 40}, "2 commits (sha): "), ({"host_index": "0"}, "host 0 and host 1 have the same host_index 0")])
def test_hosts_that_do_not_belong_together_are_refused(tmp_path, env, says):
    r = run("report", *two(tmp_path, **env))
    assert r.returncode == 1 and says in r.stderr and r.stderr.startswith("error: ") and r.stdout == ""


def test_an_older_env_without_a_run_id_is_said_and_scored(tmp_path):
    r = run("report", *two(tmp_path, run_id=None))
    assert r.returncode == 0 and r.stdout.startswith("Not checked in full, whether the hosts are of one launch and commit: the env.txt of host 1 has no run_id.\n\n")
    assert r.stdout.split("## The rules")[1] == RULES


def test_one_folder_as_both_hosts_is_refused(tmp_path):
    d = host(tmp_path / "a")
    (tmp_path / "link").symlink_to(d)
    for other in (d, f"{d}/", tmp_path / "link"):
        r = run("report", d, other)
        assert r.returncode == 1 and "the same folder" in r.stderr and r.stdout == ""


def test_a_copy_of_a_host_counts_once(tmp_path):
    d = host(tmp_path / "a")
    shutil.copytree(d, tmp_path / "b")
    r = run("report", d, tmp_path / "b")
    assert r.returncode == 1 and f"{tmp_path / 'b' / 'host-0.jsonl'}: ValueError: line 1 is the same record as {d / 'host-0.jsonl'}, line 1" in r.stderr
    assert "| null-et | 330,000 | 20 | 1.10 | NO RESULT | 0 | - |" in r.stdout and rules(r.stdout) == ["NO RESULT"] * 4


@pytest.mark.parametrize("again", [lambda r: r, lambda r: r | {"rep": 9}, lambda r: dict(reversed(r.items()))], ids=["as it is", "another round", "another order"])
def test_ten_runs_written_twice_are_not_twenty(tmp_path, again):
    d = host(tmp_path / "a", runs=10)
    path = d / "host-0.jsonl"
    path.write_text(path.read_text() + "".join(json.dumps(again(json.loads(l))) + "\n" for l in path.read_text().splitlines()))
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode == 1 and "host-0.jsonl: ValueError: line 51 is the same record as " in r.stderr and "Traceback" not in r.stderr
    assert "| null-et | NO RESULT | 0 | - | 330,000 | 20 | 1.10 |" in r.stdout and rules(r.stdout) == ["NO RESULT"] * 4
    m = run("medians", path)
    assert m.returncode != 0 and not m.stdout and "the same record" in m.stderr


def test_medians_need_no_other_file(tmp_path):
    """scripts/floor_run.sh has only this script beside it on the host."""
    alone = tmp_path / "scripts" / "floor_table.py"
    alone.parent.mkdir()
    shutil.copy(ROOT / "scripts/floor_table.py", alone)
    r = subprocess.run([sys.executable, str(alone), "medians", str(host(tmp_path / "a") / "host-0.jsonl")], capture_output=True, text=True)
    assert (r.returncode, r.stderr) == (0, "") and r.stdout.splitlines() == [f"{t} {m}" for t, m in RATES.items()]


@pytest.mark.parametrize("change", [{}, {"echoes": 101}], ids=["the same", "other figures"])
def test_a_repetition_that_was_counted_twice_costs_its_second_line(tmp_path, change):
    d = host(tmp_path / "a")
    path = d / "floor" / "counts.jsonl"
    first = json.loads(path.read_text().splitlines()[0])
    path.write_text(path.read_text() + json.dumps(first | {"run": first["run"] | change}) + "\n")
    r = run("report", d, host(tmp_path / "b"))
    assert r.returncode == 1 and "counts.jsonl, line 3: ValueError: rt2-park at 90% has two counts of repetition 1" in r.stderr
    assert "| 0 | rt2-park | 90% | 60.0 | 20.0 | 10.0 | 10.0 | 1.80 | 0.60 | 0.40 | 3.0 | **1 of 3** |" in r.stdout
    assert rules(r.stdout) == ["no", "no", "stands", "no"]


def test_a_missing_host_is_no_result_and_an_error(tmp_path):
    r = run("report", host(tmp_path / "a"), tmp_path / "gone")
    assert r.returncode != 0 and "gone" in r.stderr
    assert "| null-et | 330,000 | 20 | 1.10 | NO RESULT | 0 | - |" in r.stdout
    assert "| 1 | rt2-park | 90% | NO RESULT |" in r.stdout
    assert rules(r.stdout) == ["NO RESULT"] * 4

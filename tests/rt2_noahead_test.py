"""A22, the addition of 2026-12-24: rt2-noahead and rt2-park-noahead, which are rt2-base and rt2-park without read_ahead, and the rule that needs them.

rt2 reads all that waits on a socket with one call, and the five other runtimes read one message per call. In both tick-to-order workloads rt2-base and
rt2-park are ahead of another runtime's trial only if their own trial without read_ahead is ranked ahead of it too. In throughput the same holds for
rt2-base, and rt2-park is never ahead of another runtime, because that stage has no parked rt2 without read_ahead."""
import json, os, re, subprocess, sys
import pytest
sys.path.insert(0, os.path.dirname(__file__))
import a7_columns_test as a7
import test_tput_verdict as tput
from round2_verdict_test import H, SCRIPT, runs, write

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import rt2_trials
FIXED = os.path.join(ROOT, "tests", "fixtures")
FIVE = ("tokio", "smol", "glommio", "monoio", "compio")
BUFFER = "not ahead: the lead cannot be told from the read buffer, because {} is not ranked over {}"
OPEN = "not ahead: the lead cannot be told from the read buffer, because {} over {} is not decided: {}"
NEVER = "not ahead: the lead over {} cannot be told from the read buffer, because rt2-park reads ahead and this stage has no parked rt2 without it"
READS = ("Reading: rt2-base and rt2-park read all that waits on a socket with one call (read_ahead, on by default); {} read one message "
         "per call in this harness. rt2-noahead is rt2-base without read_ahead")
READS_T2O = READS.format("tokio, smol, glommio, monoio, compio and the plain loop (busypoll)") + ", and rt2-park-noahead is rt2-park without it."
READS_TPUT = READS.format("tokio, smol, glommio, monoio and compio") + ". This stage has no parked rt2 without it."   # and no plain loop
COUNTS = " So a lead of rt2-base over another runtime counts only if rt2-noahead is ranked over the same trial too, and "
RULE_T2O = COUNTS + "a lead of rt2-park only if rt2-park-noahead is (A22, point 5)."
RULE_TPUT = COUNTS + "rt2-park is never called ahead of another runtime here (A22, point 5)."
PINNED = "Pinning: {} pinned to core 3; the five defaults (-base) are not pinned."
PINNED_TPUT = ("Pinning: rt2-base, rt2-noahead and rt2-park are pinned to core 3, and in this stage so is the server of every other trial, the five defaults (-base) included: "
               "the harness does it, and their lines in the trials file do not say so.")


# ---- the trials files ----
def committed(path):
    """({trial: [runtime, settings]}, [(A, B)]) of a committed trials file."""
    with open(os.path.join(ROOT, path)) as f: lines = f.read().splitlines()
    return {l.split("|")[0]: l.split("|")[2:4] for l in lines if l and l[0] != "#"}, [tuple(l[len("# contrast: "):].split("|")) for l in lines if l.startswith("# contrast: ")]


OFF = {"rt2-noahead": "rt2-base", "rt2-park-noahead": "rt2-park"}


def test_the_trials_without_read_ahead_differ_from_their_twins_in_that_alone_and_stand_where_a22_has_them():
    for stage, path, n, new in (("t2o", "configs/rt2/t2o.trials", 21, list(OFF)), ("tput", "configs/throughput/rt2.trials", 15, ["rt2-noahead"]), ("latency", "configs/rt2/latency.trials", 20, [])):
        assert rt2_trials.main(["check", stage]) == 0
        t, _ = committed(path); assert len(t) == n, (stage, len(t))
        assert [x for x in t if "read_ahead" in t[x][1]] == [x for x in t if "noahead" in x] == new, stage
        with open(os.path.join(ROOT, path)) as f: text = f.read()
        for x in new:
            (rt, env), (twin_rt, twin_env) = t[x], t[OFF[x]]
            assert rt == twin_rt == "rt2" and env == twin_env.replace('"pin_core":3', '"pin_core":3,"read_ahead":false') != twin_env, (stage, env)
            who = {"rt2-noahead": "always: the runtime itself, its default", "rt2-park-noahead": "never: sleeps when it has nothing to do"}[x]
            assert f"# awake: {x}|{who}\n" in text, stage


def test_each_of_them_has_every_partner_of_its_twin_that_is_not_rt2():
    import tput_verdict
    for name, pairs, n, new in (("t2o", committed("configs/rt2/t2o.trials")[1], 41, {"rt2-noahead": 14, "rt2-park-noahead": 6}), ("tput", list(tput_verdict.RT2_PAIRS), 26, {"rt2-noahead": 10}),
                                ("latency", committed("configs/rt2/latency.trials")[1], 22, {})):
        of = lambda who: {b for a, b in pairs if a == who}
        assert len(pairs) == len(set(pairs)) == n and {a for a, _ in pairs if "noahead" in a} == set(new), (name, len(pairs))
        assert not any("noahead" in b for _, b in pairs), name
        for x, k in new.items(): assert of(x) == of(OFF[x]) - {"rt2-base"} and len(of(x)) == k, (name, x)


def test_what_the_pinning_line_says_is_what_the_trials_files_say():
    for path in ("configs/rt2/latency.trials", "configs/rt2/t2o.trials", "configs/throughput/rt2.trials"):
        t, _ = committed(path)
        for x in ("rt2-base", "rt2-noahead", "rt2-park", "rt2-park-noahead"): assert x not in t or '"pin_core":3' in t[x][1], (path, x)
        for r in FIVE: assert "pin" not in t[f"{r}-base"][1].lower(), (path, r)
    # Throughput alone: the host gives every server core 3, so there the defaults are pinned too.
    with open(os.path.join(ROOT, "scripts", "round2_tput_run.sh")) as f: assert "ARL_TPUT_SERVER_CPU=3 " in f.read()
    with open(os.path.join(ROOT, "src", "tput", "mod.rs")) as f: assert "core: Some(server_cpu)," in f.read()


# ---- latency and tick to order ----
TRIALS = ("tokio-base", "tokio-aa", "tokio-final", "smol-base", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead")
PAIRS = ("rt2-base|tokio-final", "rt2-base|smol-base", "rt2-noahead|tokio-final", "rt2-noahead|smol-base", "rt2-park|tokio-final", "rt2-park-noahead|tokio-final", "rt2-park|rt2-base")
OLD_PAIRS = [p for p in PAIRS if "park-noahead" not in p]
FAST = {"rt2-base": 0.7, "rt2-aa": 0.7, "rt2-park": 0.5}


def host_run(tmp, p99, wl="t2o-burst", lag=(), pairs=PAIRS, script=SCRIPT, few=()):
    """What the script prints for three hosts. p99: {trial: factor, or one factor a host}. lag: {(host, trial): p99 lateness in ns}. few: {trial: its number of runs}."""
    fs, lag, few = [], dict(lag), dict(few)
    for h in range(3):
        d = os.path.join(str(tmp), f"host-{h}"); rows = []
        for t in TRIALS:
            f = p99.get(t, 1.0); f = f if isinstance(f, float) else f[h]
            os.makedirs(os.path.join(d, "L", t, wl), exist_ok=True)
            for k, x in enumerate(runs(f)[:few.get(t, 10)]):
                at = f"L/{t}/{wl}/rep{k}.json"
                with open(os.path.join(d, at), "w") as fh: json.dump({"count": 14000, "t2o_send_lag_p99_ns": lag.get((h, t), 900)}, fh)
                rows.append(["v1", "L", t, "r", wl, k, "", 1, x, 1, 14000, "h", "c", "results/r/" + at, 10])
        fs.append(write(d, "index.csv", rows, H + ["measure_s"]))
    os.makedirs(os.path.join(str(tmp), "a22"), exist_ok=True); tf = os.path.join(str(tmp), "a22", "x.trials")
    with open(tf, "w") as f: f.write("".join(f"{t}|b|{t.split('-')[0]}|\n# awake: {t}|never\n" for t in TRIALS) + "".join(f"# contrast: {c}\n" for c in pairs))
    o = subprocess.run([sys.executable, script, *fs, "--trials", tf, *(["--workloads", wl, "--a22"] if script == SCRIPT else [])], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    return o.stdout


def says(o, a, b):
    """The reading over all hosts, which is the same in the table of each host."""
    got = {a7.row(o, a, b, h)[-1] for h in range(3)}
    assert len(got) == 1, got
    return got.pop()


BOTH = pytest.mark.parametrize("wl", ["t2o-steady", "t2o-burst"])


@BOTH
def test_t2o_a_lead_that_the_twin_has_too_is_ranked(tmp_path, wl):
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.8, "rt2-park-noahead": 0.8}, wl)
    for a, b in (p.split("|") for p in PAIRS): assert says(o, a, b) == "ranked BETTER", (a, b)


@BOTH
def test_t2o_a_lead_that_the_twin_does_not_have_is_the_read_buffer(tmp_path, wl):
    """The twins tie, are slower, or are ahead on two hosts of three."""
    for f in (1.0, 1.2, (0.7, 0.7, 1.0)):
        o = host_run(tmp_path, FAST | {"rt2-noahead": f, "rt2-park-noahead": f}, wl)
        for a, twin, b in (("rt2-base", "rt2-noahead", "tokio-final"), ("rt2-base", "rt2-noahead", "smol-base"), ("rt2-park", "rt2-park-noahead", "tokio-final")):
            assert says(o, a, b) == BUFFER.format(twin, b), (f, a, b)
        assert says(o, "rt2-park", "rt2-base") == "ranked BETTER"   # rt2 with itself: both read ahead
        assert o.count("ranked BETTER") == 3, f


@BOTH
def test_t2o_each_setup_needs_its_own_twin(tmp_path, wl):
    """A trial that never sleeps does not vouch for a sleeping one, nor the other way round."""
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.7}, wl)
    assert says(o, "rt2-base", "tokio-final") == "ranked BETTER" and says(o, "rt2-park", "tokio-final") == BUFFER.format("rt2-park-noahead", "tokio-final")
    o = host_run(tmp_path, FAST | {"rt2-park-noahead": 0.7}, wl)
    assert says(o, "rt2-park", "tokio-final") == "ranked BETTER" and says(o, "rt2-base", "tokio-final") == BUFFER.format("rt2-noahead", "tokio-final")


def test_t2o_the_rule_is_asked_for_each_trial_by_itself(tmp_path):
    o = host_run(tmp_path, FAST | {"rt2-noahead": 1.0, "smol-base": 2.0})
    assert says(o, "rt2-base", "smol-base") == "ranked BETTER" and says(o, "rt2-base", "tokio-final") == BUFFER.format("rt2-noahead", "tokio-final")


def test_t2o_without_a_lead_there_is_nothing_to_explain(tmp_path):
    o = host_run(tmp_path, {"rt2-park": 0.7})
    assert says(o, "rt2-park", "tokio-final") == BUFFER.format("rt2-park-noahead", "tokio-final")
    assert says(o, "rt2-base", "tokio-final") == says(o, "rt2-noahead", "tokio-final") == "tie"
    o = host_run(tmp_path, {"rt2-base": 1.5, "rt2-aa": 1.5, "rt2-noahead": 1.0})
    assert says(o, "rt2-base", "tokio-final") == "ranked WORSE"   # a loss stays a loss


@BOTH
def test_t2o_no_result_of_the_twin_leaves_the_lead_open(tmp_path, wl):
    all_fast = FAST | {"rt2-noahead": 0.7, "rt2-park-noahead": 0.7}
    for a, twin, other in (("rt2-base", "rt2-noahead", "rt2-park"), ("rt2-park", "rt2-park-noahead", "rt2-base")):
        o = host_run(tmp_path, all_fast, wl, lag={(1, twin): 12000})
        assert says(o, twin, "tokio-final") == "no rank" and says(o, a, "tokio-final") == OPEN.format(twin, "tokio-final", f"host-1 NO RESULT: {twin}, ticks sent late")
        assert says(o, other, "tokio-final") == "ranked BETTER"


def test_t2o_a_pair_of_the_twin_that_was_not_tested_leaves_the_lead_open(tmp_path):
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.7}, few={"rt2-noahead": 4})
    assert says(o, "rt2-base", "tokio-final") == OPEN.format("rt2-noahead", "tokio-final", "host-0 INSUFFICIENT DATA; host-1 INSUFFICIENT DATA; host-2 INSUFFICIENT DATA")
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.7}, pairs=[p for p in PAIRS if "noahead" not in p])
    assert says(o, "rt2-base", "tokio-final") == OPEN.format("rt2-noahead", "tokio-final", "the pair is not in the trials file")


def test_t2o_without_a_floor_no_pair_is_ranked(tmp_path):
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.7, "rt2-park-noahead": 0.7}, lag={(1, "tokio-aa"): 12000})
    for p in PAIRS: assert says(o, *p.split("|")) == "no rank", p
    assert "there is no floor, and no pair is ranked there" in o


def old(name):
    with open(os.path.join(FIXED, name)) as f: return f.read()


def without_notes(o): return re.sub(r"^(Reading|Pinning): .*\n\n", "", o, flags=re.M)


def test_the_latency_stage_reads_as_before_the_rule(tmp_path):
    """The file is what the script printed at 647373ad for these runs, in which no trial without read_ahead has a lead. Only the line about the pin is new."""
    o = host_run(tmp_path, FAST, wl="echo64", pairs=OLD_PAIRS)
    assert "Reading: " not in o and without_notes(o) == old("round2_verdict/before_read_ahead_echo64.md")
    assert says(o, "rt2-base", "tokio-final") == "ranked BETTER"


# ---- the two lines ----
def test_the_two_lines_stand_over_every_table_of_the_two_host_stages(tmp_path):
    pinned = PINNED.format("rt2-base and rt2-noahead are")   # rt2-park has no default as partner in these stages
    for wl in ("t2o-steady", "t2o-burst"):
        o = host_run(tmp_path, FAST, wl)
        assert o.count(f"\n{READS_T2O}{RULE_T2O}\n") == o.count(f"\n{pinned}\n") == o.count("\n| label |") == 3, o
    t = host_run(tmp_path, FAST, script=a7.TABLE)
    assert t.count(f"\n{READS_T2O}\n") == t.count(f"\n{pinned}\n") == 1 and "counts only if" not in t, t   # this table makes no test
    for script, n in ((SCRIPT, 3), (a7.TABLE, 1)):
        o = host_run(tmp_path, FAST, wl="wake", pairs=("rt2-base|smol-base", "rt2-park|rt2-base"), script=script)
        assert "Reading:" not in o and o.count("\n" + PINNED.format("rt2-base is") + "\n") == n, o
        o = host_run(tmp_path, FAST, wl="wake", pairs=("rt2-base|tokio-final", "rt2-park|rt2-base"), script=script)
        assert "Pinning:" not in o, o


def test_the_two_lines_are_in_the_throughput_report_and_not_in_that_of_earlier_rounds(tmp_path):
    o = rt2_both(tmp_path, {})
    assert o.count(f"\n{READS_TPUT}{RULE_TPUT}\n") == o.count(f"\n{PINNED_TPUT}\n") == 3, o   # each host, and both together
    for how in ("t1", "nagle", "rounds"): assert not re.search("^(Reading|Pinning):", earlier(tmp_path, how), re.M), how


def test_the_page_on_tick_to_order_says_who_reads_ahead():
    with open(os.path.join(ROOT, "docs", "tick-to-order.md")) as f: text = " ".join(f.read().split())
    assert "`rt2` takes all that waits on a socket with one `readv`" in text and "compio and the plain loop (`busypoll`) read one message per call" in text and "`rt2-noahead` is `rt2-base` without it, and `rt2-park-noahead` is `rt2-park` without it" in text


# ---- throughput ----
def rt2_both(tmp, factors, change=lambda r, i, host: None, wl="echo64r", gone=()):
    hosts = []
    for h in (0, 1):
        path = tput.rt2_file(tmp, f"h{h}.jsonl", factors, change=lambda r, i, h=h: (r.update(workload=wl), change(r, i, h)))
        if gone:
            with open(path) as f: lines = [l for l in f if json.loads(l)["trial"] not in gone]
            with open(path, "w") as f: f.writelines(lines)
        hosts.append(path)
    o = tput.run(*hosts, "--rt2")
    assert o.returncode == 0, o.stderr
    return o.stdout


def reads(o, a, b): return tput.pair_line(o.split("# Both hosts")[1], a, b).strip("| ").split(" | ")[-1]


def on_host(o, h, a, b): return tput.pair_line(o.split("# Both hosts")[0].split("# Throughput, host file ")[h + 1], a, b).strip("| ").split(" | ")[-1]


QUICK = {"rt2-base": 1.4, "rt2-twin": 1.4, "rt2-park": 1.6}


@pytest.mark.parametrize("wl", ["echo64r", "echo4kr"])
def test_throughput_rt2_base_needs_noahead_and_rt2_park_never_counts(tmp_path, wl):
    for f in (1.3, 1.0, 0.8):
        o = rt2_both(tmp_path, QUICK | {"rt2-noahead": f}, wl=wl)
        assert "Holm over 26 tests" in o
        for where in (reads, *(lambda o, a, b, h=h: on_host(o, h, a, b) for h in (0, 1))):
            assert where(o, "rt2-park", "tokio-base") == NEVER.format("tokio-base"), f   # whatever rt2-noahead does
            if f != 1.3: assert where(o, "rt2-base", "tokio-base") == BUFFER.format("rt2-noahead", "tokio-base"), f
        if f == 1.3:
            assert reads(o, "rt2-base", "tokio-base").startswith("rt2-base: win, 1.4") and reads(o, "rt2-noahead", "tokio-base").startswith("rt2-noahead: win, 1.3")
            assert on_host(o, 0, "rt2-base", "tokio-base").startswith("rt2-base ahead")
        others = [l for l in o.splitlines() if re.match(r"\| rt2-(base|park) over (?!rt2-)", l)]
        assert len(others) == 3 * 15 and not any(re.search(r"rt2-park( ahead|: )" if f == 1.3 else r"rt2-(base|park)( ahead|: )", l) for l in others), others
        assert "1.6" in tput.pair_line(o, "rt2-park", "tokio-base")   # the ratio is printed all the same
        assert reads(o, "rt2-park", "rt2-base").startswith("rt2-park: ") and on_host(o, 0, "rt2-park", "rt2-base").startswith("rt2-park ahead")


def test_throughput_noahead_ahead_on_one_host_only_is_not_ranked(tmp_path):
    o = rt2_both(tmp_path, QUICK | {"rt2-noahead": 1.3}, change=lambda r, i, h: r.update(mst1ms=r["mst1ms"] / 1.3) if r["trial"] == "rt2-noahead" and h == 1 else None)
    assert on_host(o, 0, "rt2-base", "tokio-base").startswith("rt2-base ahead") and on_host(o, 1, "rt2-base", "tokio-base") == BUFFER.format("rt2-noahead", "tokio-base")
    assert reads(o, "rt2-base", "tokio-base") == BUFFER.format("rt2-noahead", "tokio-base")


def test_throughput_without_a_lead_rt2_park_reads_as_any_other(tmp_path):
    o = rt2_both(tmp_path, {"smol-pin": 1.5})
    assert reads(o, "rt2-park", "tokio-base") == "could not tell" and reads(o, "rt2-park", "smol-pin").startswith("smol-pin: win, 1.5")


def test_throughput_a_pair_of_noahead_that_is_not_decided_leaves_the_lead_open(tmp_path):
    fast = QUICK | {"rt2-noahead": 1.4}
    on1 = lambda what, runs=20: lambda r, i, h: r.update(what) if r["trial"] == "rt2-noahead" and h == 1 and i < runs else None
    for change, why in ((on1({"gen_limited": True}, 1), "generator-limited runs: rt2-noahead"), (on1({"mst_capped": True}), "capped runs: rt2-noahead"),
                        (on1({"gen_invalid": True}, 1), "19 of 20 usable runs"), (on1({"gen_invalid": True}), "rt2-noahead has 0 usable runs, needs 5")):
        o = rt2_both(tmp_path, fast, change=change)
        assert reads(o, "rt2-base", "tokio-base") == OPEN.format("rt2-noahead", "tokio-base", f"host 1: {why}"), why
        assert on_host(o, 1, "rt2-base", "tokio-base") == OPEN.format("rt2-noahead", "tokio-base", why), why
    o = rt2_both(tmp_path, fast, gone=("rt2-noahead",))
    assert reads(o, "rt2-base", "tokio-base") == OPEN.format("rt2-noahead", "tokio-base", "host 0: no records of rt2-noahead; host 1: no records of rt2-noahead")


def test_throughput_without_a_floor_and_a_loss_read_as_before(tmp_path):
    o = rt2_both(tmp_path, QUICK | {"rt2-noahead": 1.4}, gone=("rt2-twin",))
    assert "Floor used: none" in o and all(reads(o, a, "tokio-base") == "could not tell" for a in ("rt2-base", "rt2-noahead", "rt2-park"))
    o = rt2_both(tmp_path, {"tokio-base": 1.5, "tokio-twin": 1.5})
    assert reads(o, "rt2-base", "tokio-base").startswith("tokio-base: win, 1.5")


def test_throughput_a_pair_of_noahead_does_not_say_that_only_it_reads_message_by_message(tmp_path):
    """The five do so too, and the line over the table says it."""
    assert "reading ahead is off in" not in rt2_both(tmp_path, {})


def earlier(tmp_path, how):
    if how == "t1": args = [os.path.join(FIXED, "tput", f"t1_host{h}.jsonl") for h in (0, 1)]
    else: args = [*({"nagle": tput.nagle_file, "rounds": tput.rounds_file}[how](tmp_path, f"h{h}.jsonl") for h in (0, 1)), "--" + how]
    o = tput.run(*args)
    assert o.returncode == 0, o.stderr
    return o.stdout


@pytest.mark.parametrize("how", ["t1", "nagle", "rounds"])
def test_throughput_reports_of_earlier_rounds_are_as_before_the_rule(tmp_path, how):
    """The files are what the script printed at 647373ad."""
    assert earlier(tmp_path, how) == old(f"tput/before_read_ahead_{how}.md")

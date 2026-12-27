"""A22, the additions of 2026-12-24: rt2-noahead and rt2-park-noahead, which are rt2-base and rt2-park without read_ahead, and the rule that needs them;
and the leads that cannot be claimed because the other runtime was not given something that rt2 has.

rt2 reads all that waits on a socket with one call, and the five other runtimes read one message per call. In echo64 and in both tick-to-order workloads
rt2-base and rt2-park are ahead of another runtime's trial only if their own trial without read_ahead is ranked ahead of it too. In throughput the same holds
for rt2-base, and rt2-park is never ahead of another runtime, because that stage has no parked rt2 without read_ahead."""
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
COUNTS = "a lead of rt2-base over another runtime counts only if rt2-noahead is ranked over the same trial too, and "
CELL = ' A lead that does not count says "not ahead" in the verdict column and in the last one.'
RULE_T2O = " So " + COUNTS + "a lead of rt2-park only if rt2-park-noahead is (A22, point 5)." + CELL
RULE_ECHO = (" In echo64 no message waits behind another, but a read that comes back short tells rt2 that the socket is empty, and it saves the read that fails for tokio, smol and glommio. "
             "So in echo64 " + COUNTS + "a lead of rt2-park only if rt2-park-noahead is; spawn, wake and timer1ms read no socket and have no such rule (A22, point 5)." + CELL)
RULE_TPUT = " So " + COUNTS + "rt2-park is never called ahead of another runtime here (A22, point 5)."
PINNED = "Pinning: {} pinned to core 3; of the trials {} paired with, {} not pinned to a core by {} settings."
# what the five were not given: the texts of A22, as the rows print them
EXACT = "a timer that does not round (tokio rounds the deadline of a sleep up to the next whole millisecond of its driver's clock, and no trial of tokio has the harness's timerfd setting)"
LOCAL = "a LocalExecutor for the tasks it spawns (the child task in spawn, the echo server in echo64 and the connections in echo64r and echo4kr run on smol's own executor thread and not on the thread that spawns them)"
SMOL_TURNS = ("a way to stay awake that takes an event on every turn (with the harness's task smol polls the "
              "measured code once per 200 turns, so a socket, a timer or a wake that is ready waits up to 200 turns)")
COMPIO_TURNS = ("a way to stay awake other than the harness's task (with that task and event_interval 256 compio looks at sockets and timers once per 256 turns, and in spawn the p99 "
                "of its tuned setup was 4.17 and 4.23 us with the task against 0.26 us without it in the exploratory runs of A10; a wake from another thread it takes after every task)")
CT_ECHO = ("A lead of rt2 over tokio in echo64 is a lead over tokio's multi-thread scheduler and is reported as that: no trial has its current_thread flavor, which had the lowest p99 "
           "of tokio in echo64 in the exploratory runs of A10 (4.53 and 4.61 us against 5.17 and 5.39 for the setting of tokio-worker, two hosts).")


def gap(b, what): return f"not ahead: the lead over {b} cannot be claimed, because {b} was not given {what}"
PINNED_TPUT = ("Pinning: rt2-base, rt2-noahead and rt2-park are pinned to core 3, and in this stage so is the server of every other trial, the five defaults (-base) included: "
               "the harness does it, and their lines in the trials file do not say so.")


# ---- the trials files ----
def committed(path):
    """({trial: [runtime, settings]}, [(A, B)]) of a committed trials file."""
    with open(os.path.join(ROOT, path)) as f: lines = f.read().splitlines()
    return {l.split("|")[0]: l.split("|")[2:4] for l in lines if l and l[0] != "#"}, [tuple(l[len("# contrast: "):].split("|")) for l in lines if l.startswith("# contrast: ")]


OFF = {"rt2-noahead": "rt2-base", "rt2-park-noahead": "rt2-park"}


def test_the_trials_without_read_ahead_differ_from_their_twins_in_that_alone_and_stand_where_a22_has_them():
    for stage, path, n, new in (("t2o", "configs/rt2/t2o.trials", 21, list(OFF)), ("tput", "configs/throughput/rt2.trials", 15, ["rt2-noahead"]), ("latency", "configs/rt2/latency.trials", 22, list(OFF))):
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
                                ("latency", committed("configs/rt2/latency.trials")[1], 43, {"rt2-noahead": 15, "rt2-park-noahead": 6})):
        of = lambda who: {b for a, b in pairs if a == who}
        assert len(pairs) == len(set(pairs)) == n and {a for a, _ in pairs if "noahead" in a} == set(new), (name, len(pairs))
        assert not any("noahead" in b for _, b in pairs), name
        for x, k in new.items(): assert of(x) == of(OFF[x]) - {"rt2-base"} and len(of(x)) == k, (name, x)


def test_what_the_pinning_line_says_is_what_the_trials_files_say():
    for path in ("configs/rt2/latency.trials", "configs/rt2/t2o.trials", "configs/throughput/rt2.trials"):
        t, _ = committed(path)
        for x in ("rt2-base", "rt2-noahead", "rt2-park", "rt2-park-noahead"): assert x not in t or '"pin_core":3' in t[x][1], (path, x)
        for r in FIVE: assert "pin" not in t[f"{r}-base"][1].lower(), (path, r)
    import round2_verdict as v
    loose = "tokio-awake, tokio-worker, tokio-final, tokio-base, smol-base, glommio-base, monoio-base and compio-base are"   # tokio's tuned setups are not pinned either
    for stage in ("latency", "t2o"):
        with open(os.path.join(ROOT, f"configs/rt2/{stage}.trials")) as f: lines = f.read().splitlines()
        t, pairs = committed(f"configs/rt2/{stage}.trials")
        assert v.a22_pinned(pairs, lines) == PINNED.format("rt2-base, rt2-park, rt2-noahead and rt2-park-noahead are", "they are", loose, "their"), stage
        free = {x for x in t if not re.search(r'"pin_core":|_PIN_CORE=', t[x][1])}   # read here from the file, not by the function
        assert free == {"tokio-base", "tokio-aa", "tokio-final", "tokio-worker", "tokio-awake", "smol-base", "glommio-base", "monoio-base", "compio-base"}, (stage, free)
    assert v.a22_pinned([("rt2-park", "rt2-base"), ("rt2-base", "glommio-final")], lines) == ""   # nobody without a pin
    assert v.a22_pinned([("rt2-base", "smol-base")], lines) == PINNED.format("rt2-base is", "it is", "smol-base is", "its")
    # Throughput alone: the host gives every server core 3, so there the defaults are pinned too.
    with open(os.path.join(ROOT, "scripts", "round2_tput_run.sh")) as f: assert "ARL_TPUT_SERVER_CPU=3 " in f.read()
    with open(os.path.join(ROOT, "src", "tput", "mod.rs")) as f: assert "core: Some(server_cpu)," in f.read()


# ---- latency and tick to order ----
TRIALS = ("tokio-base", "tokio-aa", "tokio-final", "smol-base", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead")
SET = committed("configs/rt2/latency.trials")[0]   # their settings, for the line about the pin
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
    with open(tf, "w") as f: f.write("".join(f"{t}|b|{t.split('-')[0]}|{SET[t][1]}\n# awake: {t}|never\n" for t in TRIALS) + "".join(f"# contrast: {c}\n" for c in pairs))
    o = subprocess.run([sys.executable, script, *fs, "--trials", tf, *(["--workloads", wl, "--a22"] if script == SCRIPT else [])], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    return o.stdout


def says(o, a, b):
    """The reading over all hosts, which is the same in the table of each host."""
    got = {a7.row(o, a, b, h)[-1] for h in range(3)}
    assert len(got) == 1, got
    return got.pop()


BOTH = pytest.mark.parametrize("wl", ["t2o-steady", "t2o-burst"])
RULED = pytest.mark.parametrize("wl", ["t2o-steady", "t2o-burst", "echo64"])   # echo64: the latency stage, where smol has one more reason (below)


@RULED
def test_a_lead_that_the_twin_has_too_is_ranked(tmp_path, wl):
    o = host_run(tmp_path, FAST | {"rt2-noahead": 0.8, "rt2-park-noahead": 0.8}, wl)
    for a, b in (p.split("|") for p in PAIRS): assert says(o, a, b) == (gap(b, LOCAL) if (wl, b) == ("echo64", "smol-base") else "ranked BETTER"), (a, b)
    assert o.count(", not ahead (last column)") == (6 if wl == "echo64" else 0)   # echo64: rt2-base and rt2-noahead over smol-base, on three hosts


@RULED
def test_a_lead_that_the_twin_does_not_have_is_the_read_buffer(tmp_path, wl):
    """The twins tie, are slower, or are ahead on two hosts of three."""
    for f in (1.0, 1.2, (0.7, 0.7, 1.0)):
        o = host_run(tmp_path, FAST | {"rt2-noahead": f, "rt2-park-noahead": f}, wl)
        for a, twin, b in (("rt2-base", "rt2-noahead", "tokio-final"), ("rt2-base", "rt2-noahead", "smol-base"), ("rt2-park", "rt2-park-noahead", "tokio-final")):
            assert says(o, a, b) == (gap(b, LOCAL) if (wl, b) == ("echo64", "smol-base") else BUFFER.format(twin, b)), (f, a, b)
            # one cell copied alone must not read as a lead: the verdict column says it too, on every host
            for h in range(3): assert a7.row(o, a, b, h)[8] == "BETTER, not ahead (last column)", (f, a, b, h)
        assert says(o, "rt2-park", "rt2-base") == "ranked BETTER"   # rt2 with itself: both read ahead
        assert o.count("ranked BETTER") == 3 and o.count(", not ahead (last column)") == 9, f
        for h in range(3): assert a7.row(o, "rt2-park", "rt2-base", h)[8] == "BETTER"


@pytest.mark.parametrize("wl", ["spawn", "wake", "timer1ms"])
def test_the_workloads_that_read_no_socket_have_no_such_rule(tmp_path, wl):
    """Leads that the trials without read_ahead do not have. What stops a lead there is another list: what the five were not given."""
    o = host_run(tmp_path, FAST, wl)
    out = {"spawn": {"smol-base": LOCAL}, "timer1ms": {"tokio-final": EXACT}}.get(wl, {})
    for a, b in (("rt2-base", "tokio-final"), ("rt2-base", "smol-base"), ("rt2-park", "tokio-final"), ("rt2-park", "rt2-base")):
        assert says(o, a, b) == (gap(b, out[b]) if b in out else "ranked BETTER"), (a, b)
    assert "Reading:" not in o and "read buffer" not in o


@RULED
def test_each_setup_needs_its_own_twin(tmp_path, wl):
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


def without_notes(o): return re.sub(r"^(Reading|Pinning|Not given): .*\n\n", "", o, flags=re.M)


def test_echo64_has_the_numbers_of_before_the_rules_and_only_the_cells_of_a_lead_that_does_not_count_differ(tmp_path):
    """The file is what the script printed at 647373ad for these runs, in which no trial without read_ahead has a lead. echo64 has the rule since the second
    addition, so the leads of then do not count now. Every figure, test and floor is as it was."""
    o = host_run(tmp_path, FAST, wl="echo64", pairs=OLD_PAIRS)
    assert says(o, "rt2-base", "tokio-final") == BUFFER.format("rt2-noahead", "tokio-final") and says(o, "rt2-base", "smol-base") == gap("smol-base", LOCAL)
    assert says(o, "rt2-park", "tokio-final") == OPEN.format("rt2-park-noahead", "tokio-final", "the pair is not in the trials file")
    assert says(o, "rt2-park", "rt2-base") == "ranked BETTER"
    as_then, n = re.subn(r"\| BETTER, not ahead \(last column\) \|(.*)\| not ahead: [^|]* \|$", r"| BETTER |\1| ranked BETTER |", without_notes(o), flags=re.M)
    assert n == 9 and as_then == old("round2_verdict/before_read_ahead_echo64.md")


# ---- what the five were not given ----
ALL_FAST = FAST | {"rt2-noahead": 0.7, "rt2-park-noahead": 0.5}


def test_a_lead_over_a_trial_that_lacks_what_rt2_has_cannot_be_claimed(tmp_path):
    o = host_run(tmp_path, ALL_FAST, "timer1ms")
    for a in ("rt2-base", "rt2-noahead", "rt2-park", "rt2-park-noahead"):
        assert says(o, a, "tokio-final") == gap("tokio-final", EXACT), a
        for h in range(3):
            r = a7.row(o, a, "tokio-final", h)
            assert r[8] == "BETTER, not ahead (last column)" and re.fullmatch(r"0\.[0-9]{3} \[0\.[0-9]{3}, 0\.[0-9]{3}\]", r[5]), r   # the numbers are printed all the same
    assert says(o, "rt2-base", "smol-base") == says(o, "rt2-noahead", "smol-base") == says(o, "rt2-park", "rt2-base") == "ranked BETTER"
    for wl in ("spawn", "echo64"):
        o = host_run(tmp_path, ALL_FAST, wl)
        assert says(o, "rt2-base", "smol-base") == says(o, "rt2-noahead", "smol-base") == gap("smol-base", LOCAL), wl
        for a in ("rt2-base", "rt2-noahead", "rt2-park", "rt2-park-noahead"): assert says(o, a, "tokio-final") == "ranked BETTER", (wl, a)
    for wl in ("wake", "t2o-steady", "t2o-burst"):
        o = host_run(tmp_path, ALL_FAST, wl)
        assert "the lead over" not in o, wl   # the words of such a row
        for p in PAIRS: assert says(o, *p.split("|")) == "ranked BETTER", (wl, p)


def test_a_loss_and_a_tie_stay_what_they_are(tmp_path):
    o = host_run(tmp_path, {"rt2-base": 1.5, "rt2-aa": 1.5, "rt2-noahead": 1.5, "rt2-park": 1.5, "rt2-park-noahead": 1.5}, "timer1ms")
    assert says(o, "rt2-base", "tokio-final") == says(o, "rt2-park", "tokio-final") == "ranked WORSE" and "not ahead" not in o.split("\n| label |")[1]
    o = host_run(tmp_path, {}, "spawn")
    assert says(o, "rt2-base", "smol-base") == "tie" and "not ahead" not in o.split("\n| label |")[1]


def every_pair():
    """(workload, A, B) of all four launches, from the committed trials files and the throughput scorer."""
    import tput_verdict
    for stage, wls in (("latency", ("spawn", "wake", "timer1ms", "echo64")), ("t2o", ("t2o-steady", "t2o-burst"))):
        for a, b in committed(f"configs/rt2/{stage}.trials")[1]:
            for w in wls: yield w, a, b
    for a, b in tput_verdict.RT2_PAIRS:
        for w in ("echo64r", "echo4kr"): yield w, a, b


def test_the_list_stops_these_leads_and_no_other():
    import round2_verdict as v
    got = {(w, b): v.not_given(a, b, w) for w, a, b in every_pair() if v.not_given(a, b, w)}
    want = {("timer1ms", f"tokio-{x}"): EXACT for x in ("awake", "worker", "final", "base")}
    want |= {(w, f"smol-{x}"): LOCAL for w in ("spawn", "echo64") for x in ("awake", "pin", "base")} | {(w, f"smol-{x}"): LOCAL for w in ("echo64r", "echo4kr") for x in ("pin", "base")}
    want |= {(w, "smol-awake"): SMOL_TURNS for w in ("wake", "timer1ms", "t2o-steady", "t2o-burst")} | {(w, "compio-awake"): COMPIO_TURNS for w in ("spawn", "timer1ms", "echo64")}
    assert got == {k: gap(k[1], what) for k, what in want.items()}
    for w, a, b in every_pair():   # for every trial of rt2 that stands over the trial alike, and never for rt2 with itself
        assert bool(v.not_given(a, b, w)) == ((w, b) in want), (w, a, b)
    assert not v.not_given("tokio-final", "tokio-base", "timer1ms") and not v.not_given("rt2-park", "rt2-base", "spawn")
    assert not v.not_given("rt2-base", "compio-awake", "wake")   # compio takes a wake from another thread after every task: nothing is missing there


def test_the_page_and_the_scorers_have_the_same_list():
    """A22, "Not given to the five": every row of its table is a rule of the scorers, and every rule is a row."""
    import round2_verdict as v
    with open(os.path.join(ROOT, "docs", "round3-registration.md")) as f: page = f.read()
    part = page.split("**Not given to the five")[1].split("\n   - ")[0]
    rows = re.findall(r"^\s*\| ((?:`[a-z0-9-]+`(?:, )?)+) \| `([a-z-]+)`[^|]*\| ([^|]+?) \|$", part, re.M)
    assert len(rows) == len(v.NOT_GIVEN) == 4, rows
    assert {(tuple(re.findall("`([^`]+)`", w)), who, what) for w, who, what in rows} == set(v.NOT_GIVEN)
    for fact in ("current_thread", "allocat"): assert fact in part, fact   # more differences, stated beside the table as facts
    for figures in ("4.53 and 4.61 us against 5.17 and 5.39", "4.17 and 4.23 us with the task and 0.26 us without it"):
        assert figures in " ".join(part.split()), figures   # the figures of A10 that a report prints are those of the page


def test_the_line_about_what_was_not_given_stands_over_the_tables(tmp_path):
    import round2_verdict as v
    for wl, n in (("timer1ms", 3), ("spawn", 2), ("echo64", 3), ("wake", 1), ("t2o-burst", 1)):
        o = host_run(tmp_path, FAST, wl)
        line = [l for l in o.splitlines() if l.startswith("Not given: ")]
        assert len(line) == 3 and len(set(line)) == 1 and line[0] == v.a22_not_given([wl]) and line[0].count(f" in {wl}: ") == n, (wl, line[:1])
        assert host_run(tmp_path, FAST, wl, script=a7.TABLE).count("\n" + line[0] + "\n") == 1, wl
    assert v.a22_not_given(["timer1ms"]).startswith("Not given: a lead of rt2 over one of these trials cannot be claimed, because the trial was not given something that rt2 has: "
                                                    "every trial of tokio in timer1ms: " + EXACT + "; smol-awake in timer1ms: " + SMOL_TURNS + "; compio-awake in timer1ms: " + COMPIO_TURNS + " (A22, point 5).")
    assert v.a22_not_given(["nothing"]) == ""
    # no bar, but said over every table of echo64: tokio's current_thread, which no trial has, had the lowest p99 of tokio there in A10. Not over wake, where
    # tokio's default and tuned setup, which are trials, had a lower one.
    for wls in (["echo64"], ["spawn", "wake", "timer1ms", "echo64"]):
        assert v.a22_not_given(wls).endswith(" (A22, point 5). " + CT_ECHO), wls
    for wls in (["spawn"], ["wake"], ["timer1ms"], ["t2o-steady", "t2o-burst"], ["echo64r", "echo4kr"]):
        assert v.a22_not_given(wls).endswith(" (A22, point 5).") and "current_thread" not in v.a22_not_given(wls), wls


# ---- the two lines ----
def test_the_two_lines_stand_over_every_table_of_the_two_host_stages(tmp_path):
    pinned = PINNED.format("rt2-base, rt2-noahead, rt2-park and rt2-park-noahead are", "they are", "tokio-final and smol-base are", "their")
    for wl, rule in (("t2o-steady", RULE_T2O), ("t2o-burst", RULE_T2O), ("echo64", RULE_ECHO)):
        o = host_run(tmp_path, FAST, wl)
        assert o.count(f"\n{READS_T2O}{rule}\n") == o.count(f"\n{pinned}\n") == o.count("\n| label |") == 3, o
        t = host_run(tmp_path, FAST, wl, script=a7.TABLE)
        assert t.count(f"\n{READS_T2O}\n") == t.count(f"\n{pinned}\n") == 1 and "counts only if" not in t, t   # this table makes no test
    for script, n in ((SCRIPT, 3), (a7.TABLE, 1)):
        o = host_run(tmp_path, FAST, wl="wake", pairs=("rt2-base|smol-base", "rt2-park|rt2-base"), script=script)
        assert "Reading:" not in o and o.count("\n" + PINNED.format("rt2-base is", "it is", "smol-base is", "its") + "\n") == n, o
        o = host_run(tmp_path, FAST, wl="wake", pairs=("rt2-park|rt2-base",), script=script)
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


def test_throughput_a_lead_over_smol_cannot_be_claimed(tmp_path):
    o = rt2_both(tmp_path, QUICK | {"rt2-noahead": 1.3})
    for b in ("smol-pin", "smol-base"):
        for a in ("rt2-base", "rt2-noahead"):
            for where in (reads, *(lambda o, a, b, h=h: on_host(o, h, a, b) for h in (0, 1))): assert where(o, a, b) == gap(b, LOCAL), (a, b)
            assert re.search(r"\| 1\.[34]", tput.pair_line(o, a, b)), tput.pair_line(o, a, b)   # the ratio is printed all the same
    assert reads(o, "rt2-park", "smol-pin") == gap("smol-pin", LOCAL)
    assert reads(o, "rt2-base", "tokio-base").startswith("rt2-base: win, 1.4") and reads(o, "rt2-base", "monoio-final").startswith("rt2-base: win, 1.4")
    assert o.count("\nNot given: ") == 3 and "every trial of smol in echo64r, echo4kr: " + LOCAL in o
    o = rt2_both(tmp_path, {"smol-pin": 1.5, "smol-base": 1.5})   # a loss stays a loss
    assert reads(o, "rt2-base", "smol-pin").startswith("smol-pin: win, 1.5") and reads(o, "rt2-park", "smol-pin").startswith("smol-pin: win, 1.5")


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
    """The files are what the script printed at 647373ad. Since then it also says what it could not check in such old records: a line for each host, and one for both."""
    now = earlier(tmp_path, how).split("\n\n")
    said = [x for x in now if x.startswith("Not checked")]
    assert [x.split(",")[0] for x in said] == ["Not checked"] * 2 + ["Not checked in full"], said
    assert "\n\n".join(x for x in now if x not in said) == old(f"tput/before_read_ahead_{how}.md")

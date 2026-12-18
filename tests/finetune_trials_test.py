"""scripts/finetune_trials.py: the score of a setup, the next values to try, the files of rounds 3 and 4 (docs/feedback-rounds.md).
Every run here is made up, 7 runs per cell, and every expected answer was worked out by hand from the page. No measured number is in here.
FT_COPY=<dir> puts a changed copy of finetune_trials.py in front, to see that a planted fault turns a test red."""
import json, os, sys
import pytest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "scripts"))
if os.environ.get("FT_COPY"): sys.path.insert(0, os.environ["FT_COPY"])
import round2_verdict as v
import round3_trials as r3
import round4_trials as r4
import finetune_trials as ft
ROOT = os.path.realpath(os.path.join(HERE, ".."))
T1, T2 = ROOT + "/configs/round1/screening.trials", ROOT + "/configs/round2/trials"
UP, PIN = r4.PASSES
WLS = ("spawn", "wake", "timer1ms", "echo64")
REL = "target/release/async-runtime-latency"
KN = {"ARL_KNOBS": 1}


@pytest.fixture(autouse=True)
def quick(monkeypatch): monkeypatch.setattr(v, "NBOOT", 200)       # the interval of a made-up cell with equal runs is a point; fewer resamples change no answer


def tk(name, **kn): return f'{name}|{REL}|tokio-knob|ARL_KNOBS=' + json.dumps({"flavor": "multi_thread", **kn}, separators=(",", ":"))


TB = tk("tokio-base")
T3 = "\n".join([TB, tk("tokio-all", event_interval=7, global_queue_interval=127), tk("tokio-all-no-tokio-ei7", global_queue_interval=127),
                tk("tokio-all-no-tokio-gqi127", event_interval=7), "# contrast: tokio-all|tokio-base", "# contrast: tokio-all-no-tokio-ei7|tokio-all",
                "# contrast: tokio-all-no-tokio-gqi127|tokio-all"]) + "\n"


class R:
    """p99 of every cell as a ratio of 1e6 (the base): R().set(trial, ratio[, host=, label=, workload=]); a later set wins. A list is the 7 runs."""
    def __init__(self): self.rules = []
    def set(self, trial, ratio, host=None, label=None, workload=None): self.rules.append((trial, host, label, workload, ratio)); return self
    def __call__(self, h, lb, t, w):
        x = 1.0
        for tr, hh, ll, ww, ra in self.rules:
            if tr == t and hh in (None, h) and ll in (None, lb) and ww in (None, w): x = ra
        return [1e6 * y for y in x] if isinstance(x, list) else 1e6 * x


def write_run(d, n, text, p99, skip_host=None):
    """A collected and unpacked run, as read_run wants it; p99(host, label, trial, workload) is one number or the list of runs (7 when a number)."""
    trials = r3.parse(text, "t"); d.mkdir(parents=True, exist_ok=True); (d / "hosts_launched").write_text("2\n")
    for h in ("host-0", "host-1"):
        if h == skip_host: continue
        rows = []
        for p, lb in enumerate(r4.PASSES, 1):
            for t in trials.values():
                for w in r4.planned(t.rt):
                    x = p99(h, lb, t.name, w); x = x if isinstance(x, list) else [x] * 7
                    rows += [f"{lb},{t.name},{t.rt},{w},{i},{y!r},c" for i, y in enumerate(x, 1)]
            u = d / "unpacked" / h / f"phase{p}" / "results" / f"round{n}"; u.mkdir(parents=True)
            (u / "index.csv").write_text("label,trial,runtime,workload,rep,p99_ns,commit\n" + "\n".join(rows) + "\n"); (u / "status.txt").write_text("")
            (d / h).mkdir(exist_ok=True); (d / h / f"phase{p}.tgz").write_text("x")
    return trials


def results(tmp_path, text, p99, n=3, **kw):
    trials = write_run(tmp_path / f"r{n}", n, text, p99, **kw); return ft.evaluate(r4.read_run(tmp_path / f"r{n}", n, trials, []), trials), trials


def refused(fn, capsys, *why):
    with pytest.raises(SystemExit) as e: fn()
    assert e.value.code == 2
    err = capsys.readouterr().err
    for x in why: assert x in err, (x, err)


# --- the score ---
def test_the_score_of_a_setup_is_the_worst_of_host_and_pass_and_a_worse_cell_on_one_host_still_counts(tmp_path):
    # tokio-all: .8 everywhere, but host-1 pinned is (.5 .5 .5 4.0): geometric mean .5**.25 = .841, the worst of the four; 4.0 is WORSE on one host only.
    # no-ei7: .9 in every cell, in 5 of 7 runs; the other 2 runs are 10 times that, so the median counts, not the mean.
    # no-gqi: .6, except spawn unpinned 1.5 on both hosts: geometric mean (1.5 * .6**3)**.25 = .754 unpinned, .6 pinned: .754.
    r = R().set("tokio-all", .8)
    for w, x in zip(WLS, (.5, .5, .5, 4.0)): r.set("tokio-all", x, host="host-1", label=PIN, workload=w)
    r.set("tokio-all-no-tokio-ei7", [.9] * 5 + [9.0] * 2).set("tokio-all-no-tokio-gqi127", .6).set("tokio-all-no-tokio-gqi127", 1.5, label=UP, workload="spawn")
    res, trials = results(tmp_path, T3, r)
    assert (res["tokio-all"].score, res["tokio-all-no-tokio-ei7"].score, res["tokio-all-no-tokio-gqi127"].score) == (.841, .9, .754)
    assert res["tokio-all"].worse == [] and res["tokio-all-no-tokio-gqi127"].worse == [(UP, "spawn")]
    assert [x.name for x in ft.ranked(res, "tokio-knob", "tokio-base")] == ["tokio-all", "tokio-all-no-tokio-ei7", "tokio-base"]


def test_worse_in_one_cell_on_both_hosts_cannot_be_picked_but_two_different_cells_can(tmp_path):
    r = R().set("tokio-all", .7).set("tokio-all", 1.5, host="host-0", label=UP, workload="spawn").set("tokio-all", 1.5, host="host-1", label=UP, workload="wake")
    r.set("tokio-all-no-tokio-ei7", .7).set("tokio-all-no-tokio-ei7", 1.5, label=PIN, workload="echo64")
    res, _ = results(tmp_path, T3, r)
    assert res["tokio-all"].worse == [] and res["tokio-all-no-tokio-ei7"].worse == [(PIN, "echo64")]
    assert [x.name for x in ft.ranked(res, "tokio-knob", "tokio-base")][0] == "tokio-all"


def test_equal_scores_at_three_digits_take_fewer_settings_then_the_alphabet(tmp_path):
    # .8001 (2 settings), .8004 and .8004 (1 setting each) are all .800: the two with one setting first, ei7 before gqi127, then the one with two.
    r = R().set("tokio-all", .8001).set("tokio-all-no-tokio-ei7", .8004).set("tokio-all-no-tokio-gqi127", .8004)
    res, _ = results(tmp_path, T3, r)
    assert [x.name for x in ft.ranked(res, "tokio-knob", "tokio-base")] == ["tokio-all-no-tokio-ei7", "tokio-all-no-tokio-gqi127", "tokio-all", "tokio-base"][:3] + ["tokio-base"]
    assert {x.score for x in res.values()} == {.8}


def test_fewer_than_5_runs_in_a_cell_means_no_score_and_it_cannot_be_picked(tmp_path):
    r = R().set("tokio-all", .5).set("tokio-all-no-tokio-ei7", .9).set("tokio-all-no-tokio-ei7", [.5] * 4, host="host-1", label=PIN, workload="wake")
    res, _ = results(tmp_path, T3, r)
    assert res["tokio-all-no-tokio-ei7"].score is None
    assert "tokio-all-no-tokio-ei7" not in [x.name for x in ft.ranked(res, "tokio-knob", "tokio-base")]


def test_a_missing_host_is_refused(tmp_path, capsys):
    trials = write_run(tmp_path / "r3", 3, T3, R(), skip_host="host-1")
    refused(lambda: r4.read_run(tmp_path / "r3", 3, trials, []), capsys, "host-1")
    full = r4.read_run(write_run(tmp_path / "ok", 3, T3, R()) and tmp_path / "ok", 3, r3.parse(T3, "t"), [])
    refused(lambda: ft.evaluate({"host-0": full["host-0"]}, r3.parse(T3, "t")), capsys, "both hosts")


def test_the_defaults_count_as_a_setup_with_score_1_and_win_a_tie(tmp_path):
    for x, first in ((1.05, "tokio-base"), (1.0004, "tokio-base"), (.95, "tokio-all")):
        res, _ = results(tmp_path / str(x), T3, R().set("tokio-all", x).set("tokio-all-no-tokio-ei7", 1.3).set("tokio-all-no-tokio-gqi127", 1.3))
        assert ft.ranked(res, "tokio-knob", "tokio-base")[0].name == first


# --- the next values ---
def kd(a): return "env" if a.isupper() else "knob"
def n(rt, mid, tested): return [(k[1], x) for k, x in ft.neighbours(rt, {(kd(a), a): str(b) for a, b in mid.items()}, {(kd(a), a): set(b) for a, b in tested.items()})]


def test_a_new_value_lies_halfway_on_the_log_scale_and_rounds_half_up():
    assert n("tokio-knob", {"event_interval": 7}, {"event_interval": {1, 7, 255}}) == [("event_interval", 3), ("event_interval", 42)]   # sqrt 7 = 2.65, sqrt 1785 = 42.25
    assert n("tokio-knob", {"max_blocking_threads": 7}, {"max_blocking_threads": {7}}) == [("max_blocking_threads", 4), ("max_blocking_threads", 14)]   # 3.5 up, double


def test_at_the_edge_of_the_range_it_is_half_or_double_only_where_the_repo_shows_the_value_is_accepted():
    assert n("tokio-knob", {"event_interval": 255}, {"event_interval": {1, 7, 255}}) == [("event_interval", 42), ("event_interval", 510)]
    assert n("glommio-knob", {"ring_depth": 2048}, {"ring_depth": {32, 512, 2048}}) == [("ring_depth", 1024)]      # nothing in the repo says what the top is
    assert n("glommio-knob", {"ring_depth": 32}, {"ring_depth": {32, 512, 2048}}) == [("ring_depth", 128)]
    assert n("uring-fixed", {"entries": 4096}, {"entries": {64, 4096}}) == [("entries", 512)]                   # 4096 is the top of src/uring_fixed.rs, and a power of two


def test_compio_event_interval_has_an_upper_edge_like_tokios_because_the_adapter_passes_it_to_the_builder():
    # src/adapters.rs hands the number to compio's builder as a usize, the same evidence the table has for tokio's event_interval.
    assert n("compio-knob", {"event_interval": 256}, {"event_interval": {1, 8, 32, 256}}) == [("event_interval", 91), ("event_interval", 512)]
    assert n("compio-knob", {"event_interval": 256}, {"event_interval": {1, 8, 32, 256, 512}}) == [("event_interval", 91), ("event_interval", 362)]
    assert n("compio-knob", {"thread_pool_limit": 4}, {"thread_pool_limit": {1, 4}}) == [("thread_pool_limit", 2)]      # still no end shown: no value above the tested range


def test_a_value_already_tested_is_skipped_and_so_is_one_outside_the_range():
    assert n("tokio-knob", {"event_interval": 3}, {"event_interval": {2, 3, 255}}) == [("event_interval", 28)]      # sqrt 6 = 2.4 is 2, tested; sqrt 765 = 27.7
    assert n("tokio-knob", {"global_queue_interval": 1}, {"global_queue_interval": {1, 127}}) == [("global_queue_interval", 11)]      # half of 1 is 1: x itself
    assert n("smol", {"ARL_SMOL_RCVBUF": 2 ** 31 - 1}, {}) == [("ARL_SMOL_RCVBUF", 2 ** 30)]      # double would be above i32


def test_special_values_and_pin_core_stay_and_a_special_value_is_nobodys_neighbour():
    assert n("monoio-knob", {"sqpoll_idle_ms": 0}, {"sqpoll_idle_ms": {0, 1, 100}}) == []
    assert n("monoio-knob", {"sqpoll_idle_ms": 100}, {"sqpoll_idle_ms": {0, 1, 100}}) == [("sqpoll_idle_ms", 10), ("sqpoll_idle_ms", 200)]
    assert n("compio-knob", {"pin_core": 3}, {"pin_core": {1, 3}}) == []
    assert n("monoio-knob", {"pin_core": 3, "entries": 256}, {"pin_core": {1, 3}, "entries": {64, 256, 4096}}) == [("entries", 128), ("entries", 1024)]


def test_two_settings_that_cannot_be_combined_are_refused_also_with_a_new_value():
    known = r3.known([T1, T2]); base = r3.bases(known, "t")["monoio-knob"]
    assert ft.clash("monoio-knob", {("knob", "sqpoll_idle_ms"): "100", ("knob", "defer_taskrun"): "true"}, known)       # two trials of rounds 1 and 2
    why = ft.clash("monoio-knob", {("knob", "sqpoll_idle_ms"): "10", ("knob", "defer_taskrun"): "true"}, known)           # 10 was never run: found through the setting
    assert "monoio-sqpoll" in why and "monoio-defer" in why and base
    assert not ft.clash("monoio-knob", {("knob", "sqpoll_idle_ms"): "10", ("knob", "entries"): "64"}, known)


# --- the files ---
class Case:
    def __init__(self, tmp_path, capsys): self.d, self.cap, self.k = tmp_path, capsys, 0; (self.d / "t3").write_text(T3)
    def go(self, *a):
        self.k += 1; self.out, self.dec = self.d / f"out{self.k}", self.d / f"dec{self.k}.md"; self.cap.readouterr(); self.code = 0
        try: ft.main([*map(str, a), "--out", str(self.out), "--decisions", str(self.dec)])
        except SystemExit as e: self.code = e.code
        self.said = "".join(self.cap.readouterr()); self.text = self.out.read_text() if self.out.exists() else ""; self.why = self.dec.read_text() if self.dec.exists() else ""
        self.body = [l for l in self.text.splitlines() if l and (not l.startswith("#") or l.startswith("# contrast: "))]; return self
    def four(self, r):
        write_run(self.d / "r3", 3, T3, r); return self.go("make-round4", "--round3-run", self.d / "r3", "--round3-trials", self.d / "t3")
    def five(self, r, r3run=None):
        (self.d / "t4").write_text(self.text); write_run(self.d / "r4", 4, self.text, r)
        return self.go("make-round5", "--round3-trials", self.d / "t3", "--round4-trials", self.d / "t4", "--round4-run", self.d / "r4")


@pytest.fixture
def case(tmp_path, capsys): return Case(tmp_path, capsys)


R3 = lambda: R().set("tokio-all", .8).set("tokio-all-no-tokio-ei7", .9).set("tokio-all-no-tokio-gqi127", .95)
BODY4 = [tk("tokio-base"), tk("tokio-best", event_interval=7, global_queue_interval=127), tk("tokio-best-event-interval-3", event_interval=3, global_queue_interval=127),
         tk("tokio-best-event-interval-42", event_interval=42, global_queue_interval=127), tk("tokio-best-global-queue-interval-11", event_interval=7, global_queue_interval=11),
         tk("tokio-best-global-queue-interval-254", event_interval=7, global_queue_interval=254)]
CON4 = [f"# contrast: {l.split('|')[0]}|tokio-base" for l in BODY4[1:]]


def test_round_4_is_the_best_setup_again_and_its_neighbours_each_against_the_defaults(case):
    c = case.four(R3())
    assert c.code == 0, c.said
    assert c.body == BODY4 + CON4
    assert "| tokio-all | 0.800 | best |" in c.why and "| tokio-base | 1.000 | defaults |" in c.why and "| tokio-all-no-tokio-ei7 | 0.900 |" in c.why


def test_round_4_with_the_defaults_best_writes_the_decisions_and_no_trials_file(case):
    c = case.four(R().set("tokio-all", 1.05).set("tokio-all-no-tokio-ei7", 1.05).set("tokio-all-no-tokio-gqi127", 1.05))
    assert c.code == 0 and not c.text and "the defaults are best" in c.why and "stops" in c.why


def R4(): return (R().set("tokio-best", .85).set("tokio-best-event-interval-3", .80).set("tokio-best-event-interval-42", .82)
                  .set("tokio-best-global-queue-interval-11", .90).set("tokio-best-global-queue-interval-254", .84))


BODY5 = [tk("tokio-base"), tk("tokio-best", event_interval=3, global_queue_interval=127), tk("tokio-combined", event_interval=3, global_queue_interval=254),
         tk("tokio-combined-event-interval-2", event_interval=2, global_queue_interval=254), tk("tokio-combined-event-interval-5", event_interval=5, global_queue_interval=254),
         tk("tokio-combined-global-queue-interval-180", event_interval=3, global_queue_interval=180), tk("tokio-combined-global-queue-interval-508", event_interval=3, global_queue_interval=508)]


def test_round_5_has_the_combined_setup_round_3s_best_again_and_the_closer_neighbours(case):
    # best .85; ei3 .80 and ei42 .82 improve (ei3 is better), gqi254 .84 improves, gqi11 .90 does not. Combined: ei3 and gqi254.
    # Neighbours of the combined: ei 3 between 1 and 7 (sqrt 3 = 1.7 -> 2, sqrt 21 = 4.6 -> 5); gqi 254 between 127 and the top (sqrt 32258 = 179.6 -> 180, double 508).
    case.four(R3()); c = case.five(R4())
    assert c.code == 0, c.said
    assert c.body == BODY5 + [f"# contrast: {l.split('|')[0]}|tokio-base" for l in BODY5[1:]]
    assert "| tokio-best-event-interval-3 | 0.800 | best |" in c.why
    ft.main(["check", "round5", str(case.out), "--round3-trials", str(case.d / "t3"), "--round4-trials", str(case.d / "t4")])


def test_round_5_without_a_pickable_middle_takes_the_best_that_can_be_picked_and_combines_nothing(case):
    # tokio-best is WORSE on both hosts in one cell, so ei3 (.80) takes its place; gqi254 improved on the middle, and still nothing is combined.
    case.four(R3()); c = case.five(R4().set("tokio-best", 1.5, label=UP, workload="spawn"))
    want = [tk("tokio-base"), tk("tokio-best", event_interval=3, global_queue_interval=127), tk("tokio-best-event-interval-2", event_interval=2, global_queue_interval=127),
            tk("tokio-best-event-interval-5", event_interval=5, global_queue_interval=127), tk("tokio-best-global-queue-interval-37", event_interval=3, global_queue_interval=37),
            tk("tokio-best-global-queue-interval-180", event_interval=3, global_queue_interval=180)]
    assert c.code == 0 and c.body == want + [f"# contrast: {l.split('|')[0]}|tokio-base" for l in want[1:]], c.said
    assert "nothing is combined" in c.why


def test_the_same_inputs_give_the_same_files_twice(case):
    case.four(R3()); a = (case.text, case.why)
    case.go("make-round4", "--round3-run", case.d / "r3", "--round3-trials", case.d / "t3"); assert a[0] and (case.text, case.why) == a


def test_check_takes_what_the_script_made_and_refuses_the_rest(case, capsys):
    case.four(R3()); good = case.d / "good4"; good.write_text(case.text)
    base = ["check", "round4", good, "--round3-trials", case.d / "t3"]
    ft.main([*map(str, base)])
    for old, new, why in ((tk("tokio-best-event-interval-3", event_interval=3, global_queue_interval=127), tk("tokio-best-event-interval-3", event_interval=1, global_queue_interval=127), "already tested"),
                          (tk("tokio-best-event-interval-3", event_interval=3, global_queue_interval=127), tk("tokio-best-event-interval-3", event_interval=3, global_queue_interval=11), "one setting"),
                          ("# contrast: tokio-best|tokio-base", "", "contrasts")):
        bad = case.d / "bad"; bad.write_text(case.text.replace(old, new)); refused(lambda: ft.main([*map(str, ["check", "round4", bad, "--round3-trials", case.d / "t3"])]), capsys, why)


# --- the launcher: the real scripts in a git copy, with a stand-in for aws that writes down its calls ---
def test_a_launch_of_round_4_and_5_takes_only_what_the_script_writes(case, tmp_path):
    import shutil
    from round4_trials_test import Launcher
    c = case.four(R3()); out4, dec4 = c.out, c.dec; c = case.five(R4()); out5, dec5 = c.out, c.dec
    top = tmp_path / "git"; top.mkdir(); l = Launcher(top); l.put("round3", case.d / "t3"); l.put("round4", out4, dec4); l.put("round5", out5, dec5)
    env = {"4": {"ROUND3_RUN": f"{case.d}/r3"}, "5": {"ROUND4_RUN": f"{case.d}/r4"}}
    for rnd in ("4", "5"):
        code, calls, err = l.launch(rnd, **env[rnd]); assert code == 0 and calls.count("ec2 run-instances") == 2, err
    # an edit that check takes and the rule does not give: another neighbour value, one setting off the middle setup
    for rnd, old, new in (("4", '"event_interval":42', '"event_interval":40'), ("5", '"event_interval":5', '"event_interval":4')):
        f = l.repo / "configs" / f"round{rnd}" / "trials"; good = f.read_text(); f.write_text(good.replace(old, new)); assert f.read_text() != good
        more = ["--round4-trials", str(l.repo / "configs/round4/trials")] if rnd == "5" else []
        ft.main(["check", f"round{rnd}", str(f), "--round3-trials", str(l.repo / "configs/round3/trials"), *more])
        code, calls, err = l.launch(rnd, **env[rnd]); assert code == 1 and not calls and f"REFUSED: configs/round{rnd}/trials is not what scripts/finetune_trials.py make-round{rnd} writes from these reports" in err, err
        f.write_text(good)
    # the file of the other round, no finished run before it, a run that misses a host
    g4, g5 = l.repo / "configs/round4/trials", l.repo / "configs/round5/trials"; a, b = g4.read_text(), g5.read_text()
    g4.write_text(b); code, calls, err = l.launch("4", **env["4"]); assert code == 1 and not calls, err; g4.write_text(a)
    g5.write_text(a); code, calls, err = l.launch("5", **env["5"]); assert code == 1 and not calls, err; g5.write_text(b)
    for rnd, v in (("4", "ROUND3_RUN"), ("5", "ROUND4_RUN")):
        code, calls, err = l.launch(rnd, **{v: ""}); assert code == 1 and not calls and f"REFUSED: set {v}" in err, err
    for n, rnd in ((3, "4"), (4, "5")):
        shutil.rmtree(case.d / f"r{n}/unpacked/host-1"); code, calls, err = l.launch(rnd, **env[rnd]); assert code == 1 and not calls and "does not take these reports" in err, err


# --- the widened search: amendments A2 to A4 of docs/round3-registration.md (approved 2026-12-17, after round 1, before any result of round 2) ---
def lnk(name, rt, **kn): return f"{name}|{REL}|{rt}|ARL_KNOBS=" + json.dumps(kn, separators=(",", ":"))


def ex(rt, mid, tested=None):
    tested = ft.tested_values([r3.known([T1, T2])], rt) if tested is None else tested
    return [(k[1], x, tag) for tag, k, x in ft.extras(rt, {("knob", a): json.dumps(b) for a, b in mid.items()}, tested)]


def test_a2_a_tokio_class_change_sweeps_the_numbers_of_the_new_class_from_their_defaults():
    # defaults 61 and 31 (tokio docs); tested so far: event_interval 1, 7, 255 and global_queue_interval 1, 127; sqrt(7*61) = 20.7, sqrt(61*255) = 124.7, sqrt(31) = 5.6, sqrt(31*127) = 62.7
    assert ex("tokio-knob", {"flavor": "current_thread"}) == [("event_interval", "21", "event-interval-21"), ("event_interval", "125", "event-interval-125"),
                                                              ("global_queue_interval", "6", "global-queue-interval-6"), ("global_queue_interval", "63", "global-queue-interval-63")]
    assert ex("tokio-knob", {"flavor": "multi_thread"}) == [] and ex("tokio-knob", {"worker_threads": 2}) == []
    assert [t for _, _, t in ex("tokio-knob", {"flavor": "current_thread", "event_interval": 21})] == ["global-queue-interval-6", "global-queue-interval-63"]      # a number the setup holds is not swept again


def test_a3_a_setting_that_won_in_one_runtime_is_tried_on_the_best_setup_of_every_other_runtime_that_has_it():
    assert ex("compio-knob", {"event_interval": 256}) == [("pin_core", "3", "pin-core-3")]
    for rt in ("monoio-knob", "glommio-knob", "uring-fixed"): assert ("pin_core", "3", "pin-core-3") in ex(rt, {})
    assert ex("compio-knob", {"event_interval": 256, "pin_core": 1}) == [] and ex("compio-knob", {"pin_core": 3}) == []
    assert ex("tokio-knob", {}) == [] and ex("smol", {}) == []        # tokio's own pinning is "pinned"; smol is where pin_core 3 won


def test_a4_a_setting_significant_on_both_hosts_below_the_margin_and_worse_nowhere_is_carried_on_the_best_setup():
    assert ex("monoio-knob", {"timer": "timerfd"}) == [("defer_taskrun", "true", "defer-taskrun"), ("pin_core", "3", "pin-core-3")]
    assert ("defer_taskrun", "true", "defer-taskrun") not in ex("monoio-knob", {"defer_taskrun": True})


T3X = "\n".join([lnk("tokio-base", "tokio-knob", flavor="multi_thread"), lnk("tokio-all", "tokio-knob", flavor="current_thread"), "# contrast: tokio-all|tokio-base",
                 lnk("compio-base", "compio-knob"), lnk("compio-all", "compio-knob", event_interval=256), "# contrast: compio-all|compio-base",
                 lnk("monoio-base", "monoio-knob"), lnk("monoio-all", "monoio-knob", timer="timerfd"), "# contrast: monoio-all|monoio-base"]) + "\n"


def test_round_4_holds_the_widened_candidates_and_check_takes_them(tmp_path, capsys):
    t3 = tmp_path / "t3"; t3.write_text(T3X); write_run(tmp_path / "r3", 3, T3X, R().set("tokio-all", .5).set("compio-all", .8).set("monoio-all", .7))
    out, dec = tmp_path / "o", tmp_path / "d.md"
    ft.main(["make-round4", "--round3-run", str(tmp_path / "r3"), "--round3-trials", str(t3), "--out", str(out), "--decisions", str(dec)])
    names = [l.split("|")[0] for l in out.read_text().splitlines() if l and not l.startswith("#")]
    assert names == ["compio-base", "compio-best", "compio-best-event-interval-91", "compio-best-event-interval-512", "compio-best-pin-core-3",
                     "monoio-base", "monoio-best", "monoio-best-defer-taskrun", "monoio-best-pin-core-3",
                     "tokio-base", "tokio-best", "tokio-best-event-interval-21", "tokio-best-event-interval-125","tokio-best-global-queue-interval-6", "tokio-best-global-queue-interval-63"]
    ft.main(["check", "round4", str(out), "--round3-trials", str(t3)])
    bad = tmp_path / "bad"; bad.write_text(out.read_text().replace('"pin_core":3', '"pin_core":2'))
    refused(lambda: ft.main(["check", "round4", str(bad), "--round3-trials", str(t3)]), capsys, "pin_core")


def test_a4_is_a_side_trial_it_scores_best_and_is_still_not_kept_and_round_5_refuses_it_as_a_pick(tmp_path, capsys):
    t3 = tmp_path / "t3"; t3.write_text(T3X); write_run(tmp_path / "r3", 3, T3X, R().set("monoio-all", .7))
    t4, dec4 = tmp_path / "t4", tmp_path / "d4.md"
    ft.main(["make-round4", "--round3-run", str(tmp_path / "r3"), "--round3-trials", str(t3), "--out", str(t4), "--decisions", str(dec4)])
    assert "monoio-best-defer-taskrun" in t4.read_text()
    write_run(tmp_path / "r4", 4, t4.read_text(), R().set("monoio-best", .7).set("monoio-best-defer-taskrun", .5).set("monoio-best-pin-core-3", .9))
    out5, dec5 = tmp_path / "o5", tmp_path / "d5.md"
    ft.main(["make-round5", "--round3-trials", str(t3), "--round4-trials", str(t4), "--round4-run", str(tmp_path / "r4"), "--out", str(out5), "--decisions", str(dec5)])
    d = dec5.read_text()
    assert "monoio: monoio-best: no new value is left" in d and "keeps monoio-best" in d and "defer" not in d.split("monoio: ")[1].splitlines()[0]
    assert "| monoio-best-defer-taskrun | 0.500 | side trial, never kept |" in d and "| monoio-best | 0.700 | best |" in d
    assert not out5.exists() or "defer_taskrun" not in out5.read_text()
    bad = tmp_path / "bad5"
    bad.write_text("\n".join([lnk("monoio-base", "monoio-knob"), lnk("monoio-best", "monoio-knob", timer="timerfd", defer_taskrun=True),
                              "# contrast: monoio-best|monoio-base"]) + "\n")
    refused(lambda: ft.main(["check", "round5", str(bad), "--round3-trials", str(t3), "--round4-trials", str(t4)]), capsys, "monoio-best", "side trial")


# --- the comparison: the final setup of every runtime from the decisions of the rounds (docs/feedback-rounds.md) ---
# The files of rounds 1 to 5 are copied from configs/ (frozen trials, no measured number); the round 5 run is made up: compio-best .5, 153 .98, 362 .6.
STOP = {"glommio": "- glommio: defaults: the defaults are best, so glommio stops and keeps its defaults",
        "uring": "- uring: defaults: the defaults are best, so uring stops and keeps its defaults"}
BASELINE = {"compio": 'compio-base|target/release/async-runtime-latency|compio-knob|ARL_KNOBS={}', "glommio": 'glommio-base|target/release/async-runtime-latency|glommio-knob|ARL_KNOBS={}',
            "monoio": 'monoio-base|target/release/async-runtime-latency|monoio-knob|ARL_KNOBS={}', "smol": 'smol-base|target/release/async-runtime-latency|smol|',
            "tokio": 'tokio-base|target/release/async-runtime-latency|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}',
            "uring": 'uring-base|target/release/async-runtime-latency|uring-fixed|ARL_KNOBS={"registered":false}'}
BIN = "|target/release/async-runtime-latency|"
TWIN = {"compio": BASELINE["compio"].replace("compio-base", "compio-aa", 1), "smol": BASELINE["smol"].replace("smol-base", "smol-aa", 1)}
BODY_CMP = [BASELINE["compio"], "compio-final" + BIN + 'compio-knob|ARL_KNOBS={"event_interval":256,"pin_core":3}', TWIN["compio"], BASELINE["glommio"], BASELINE["monoio"],
            "monoio-final" + BIN + 'monoio-knob|ARL_KNOBS={"timer":"timerfd","pin_core":3}', BASELINE["smol"], "smol-final" + BIN + "smol|ARL_SMOL_PIN_CORE=3", TWIN["smol"], BASELINE["tokio"], BASELINE["uring"]]
BODY_AA = [BASELINE["compio"], TWIN["compio"], BASELINE["smol"], TWIN["smol"]]
CON_AA = ["# contrast: compio-aa|compio-base", "# contrast: smol-aa|smol-base"]
CON_CMP = [f"# contrast: {x}" for x in (
    "compio-final|glommio-base", "compio-final|monoio-final", "compio-final|smol-final", "compio-final|tokio-base", "glommio-base|monoio-final", "glommio-base|smol-final",
    "glommio-base|tokio-base", "monoio-final|smol-final", "monoio-final|tokio-base", "smol-final|tokio-base",
    "compio-base|glommio-base", "compio-base|monoio-base", "compio-base|smol-base", "compio-base|tokio-base", "glommio-base|monoio-base", "glommio-base|smol-base",
    "monoio-base|smol-base", "monoio-base|tokio-base", "smol-base|tokio-base", "compio-final|compio-base", "monoio-final|monoio-base", "smol-final|smol-base")]


class Cmp:
    def __init__(self, tmp_path, capsys, stops=("glommio", "uring"), r=None):
        import shutil
        self.d, self.cap, self.cfg = tmp_path, capsys, tmp_path / "configs"
        for n in ("round1", "round2", "round3", "round4", "round5"): shutil.copytree(os.path.join(ROOT, "configs", n), self.cfg / n)
        with open(self.cfg / "round4" / "decisions.md", "a") as fh: fh.write("\n".join(STOP[s] for s in stops) + "\n")
        write_run(tmp_path / "r5", 5, (self.cfg / "round5" / "trials").read_text(), r or R().set("compio-best", .5).set("compio-best-event-interval-153", .98).set("compio-best-event-interval-362", .6))
        self.out, self.dec = tmp_path / "cmp" / "trials", tmp_path / "cmp.md"
    def go(self, *more):
        self.cap.readouterr(); self.code = 0
        try: ft.main(["make-comparison", "--round5-run", str(self.d / "r5"), "--out", str(self.out), "--decisions", str(self.dec), "--configs", str(self.cfg), *more])
        except SystemExit as e: self.code = e.code
        c = self.cap.readouterr(); self.said, self.err = c.out, c.err; self.text = self.out.read_text() if self.out.exists() else ""
        self.body = [l for l in self.text.splitlines() if l and (not l.startswith("#") or l.startswith("# contrast: "))]
        self.aa_file = self.out.parent / "aa.trials"; self.aa = self.aa_file.read_text() if self.aa_file.exists() else ""
        self.aa_body = [l for l in self.aa.splitlines() if l and (not l.startswith("#") or l.startswith("# contrast: "))]; return self


def test_the_comparison_has_the_base_and_the_final_setup_of_every_runtime_and_the_registered_contrasts(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go()
    assert c.code == 0, c.err
    assert c.body == BODY_CMP + CON_CMP
    assert c.aa_body == BODY_AA + CON_AA      # the twins are scored outside the Holm family, in a file of their own
    why = c.dec.read_text()      # one line per runtime says which file decided it
    assert "- compio: round 5 run: compio-best, score 0.500" in why
    assert "- smol: round4/decisions.md: smol-all" in why and "- tokio: round4/decisions.md: its defaults" in why and "- monoio: round5/decisions.md: monoio-best-pin-core-3" in why
    ft.main(["check", "comparison", str(c.out)])


def test_a_runtime_with_no_stops_and_keeps_line_refuses_the_comparison_and_names_the_files_it_looked_in(tmp_path, capsys):
    c = Cmp(tmp_path, capsys, stops=("uring",)).go()
    assert c.code == 2 and "glommio" in c.err and all(f"round{n}/decisions.md" in c.err for n in (3, 4, 5)) and "no defaults are assumed" in c.err
    assert not c.out.exists() and not c.dec.exists()
    assert "compio-final" in c.said and "smol-final" in c.said      # the runtimes that are decided are shown


def test_raw_uring_is_refused_like_glommio_and_not_taken_at_its_defaults(tmp_path, capsys):
    c = Cmp(tmp_path, capsys, stops=("glommio",)).go()
    assert c.code == 2 and "uring" in c.err and "no defaults are assumed" in c.err and "glommio" not in c.err.split("no defaults")[0].split("uring")[-1]
    assert not c.out.exists() and not c.dec.exists()


def test_compio_stays_at_its_defaults_when_no_setup_of_round_5_beats_them(tmp_path, capsys):
    c = Cmp(tmp_path, capsys, r=R().set("compio-best", 1.2).set("compio-best-event-interval-153", 1.3).set("compio-best-event-interval-362", 1.1)).go()
    assert c.code == 0, c.err
    assert c.body == [l for l in BODY_CMP if not l.startswith("compio-final")] + [f"# contrast: {x}" for x in (
        "compio-base|glommio-base", "compio-base|monoio-final", "compio-base|smol-final", "compio-base|tokio-base", "glommio-base|monoio-final", "glommio-base|smol-final",
        "glommio-base|tokio-base", "monoio-final|smol-final", "monoio-final|tokio-base", "smol-final|tokio-base", "compio-base|monoio-base", "compio-base|smol-base",
        "glommio-base|monoio-base", "glommio-base|smol-base", "monoio-base|smol-base", "monoio-base|tokio-base", "smol-base|tokio-base", "monoio-final|monoio-base", "smol-final|smol-base")]
    assert "compio-final" not in c.text
    assert c.aa_body == BODY_AA + CON_AA and TWIN["compio"] in c.body


def test_a_trial_the_decisions_name_and_no_file_has_is_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys)
    p = c.cfg / "round4" / "decisions.md"; p.write_text(p.read_text().replace("keeps smol-all", "keeps smol-nowhere"))
    c.go(); assert c.code == 2 and "smol-nowhere" in c.err and not c.out.exists()


def test_the_comparison_never_overwrites_a_file(tmp_path, capsys):
    c = Cmp(tmp_path, capsys); c.out.parent.mkdir(); c.out.write_text("old\n")
    c.go(); assert c.code == 2 and "exists" in c.err and c.out.read_text() == "old\n" and not c.dec.exists()
    c.out.unlink(); c.dec.write_text("old\n"); c.go(); assert c.code == 2 and c.dec.read_text() == "old\n" and not c.out.exists()
    c.dec.unlink(); (c.out.parent / "aa.trials").write_text("old\n"); c.go()
    assert c.code == 2 and "aa.trials" in c.err and (c.out.parent / "aa.trials").read_text() == "old\n" and not c.out.exists() and not c.dec.exists()


@pytest.mark.parametrize("old, new", [
    ("# contrast: compio-base|glommio-base\n", ""), ("compio-base|glommio-base", "glommio-base|compio-base"), (BASELINE["glommio"] + "\n", ""),
    ("# contrast: smol-final|smol-base", "# contrast: smol-final|uring-base"), ("uring-base|" + REL, "uring-other|" + REL)])
def test_check_comparison_refuses_another_shape(tmp_path, capsys, old, new):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0 and old in c.text; f = tmp_path / "x"
    (tmp_path / "aa.trials").write_text(c.aa)
    f.write_text(c.text); ft.main(["check", "comparison", str(f)])
    f.write_text(c.text.replace(old, new))
    with pytest.raises(SystemExit) as e: ft.main(["check", "comparison", str(f)])
    assert e.value.code


def test_two_stops_and_keeps_lines_for_one_runtime_in_a_file_are_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys)
    p = c.cfg / "round4" / "decisions.md"; p.write_text(p.read_text() + "- smol: smol-all: again, so smol stops and keeps smol-all\n")
    c.go(); assert c.code == 2 and "smol" in c.err and "twice" in c.err and "round4/decisions.md" in c.err and not c.out.exists() and not c.dec.exists()


# --- the A/A twins (A7): compio-aa and smol-aa are copies of their bases under another name, scored outside the Holm family ---
def check_cmp(c, tmp, text=None, aa=None):
    """Run check comparison on the made file (or changed text) with the aa.trials beside it (or changed text; None = no file)."""
    d = tmp / "chk"; d.mkdir(exist_ok=True); f = d / "trials"; f.write_text(c.text if text is None else text)
    if aa is not None: (d / "aa.trials").write_text(aa)
    return ft.main(["check", "comparison", str(f)])


def refused_cmp(c, tmp, why, **kw):
    c.cap.readouterr()
    with pytest.raises(SystemExit) as e: check_cmp(c, tmp, **kw)
    assert e.value.code == 2 and why in c.cap.readouterr().err
    if (tmp / "chk" / "aa.trials").exists(): (tmp / "chk" / "aa.trials").unlink()


def test_the_twins_follow_their_base_and_final_lines_and_aa_trials_holds_the_two_pairs(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0, c.err
    names = [l.split("|")[0] for l in c.text.splitlines() if l and not l.startswith("#")]
    assert names[:3] == ["compio-base", "compio-final", "compio-aa"] and names.index("smol-aa") == names.index("smol-final") + 1
    assert not any("-aa|" in l and l.startswith("# contrast") for l in c.text.splitlines())
    check_cmp(c, tmp_path, aa=c.aa)


def test_check_comparison_accepts_a_comparison_without_final_lines_but_with_twins(tmp_path, capsys):
    c = Cmp(tmp_path, capsys, r=R().set("compio-best", 1.2).set("compio-best-event-interval-153", 1.3).set("compio-best-event-interval-362", 1.1)).go()
    assert c.code == 0, c.err; check_cmp(c, tmp_path, aa=c.aa)


def test_a_twin_that_differs_from_its_base_in_more_than_the_name_is_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0
    refused_cmp(c, tmp_path, "compio-aa", text=c.text.replace(TWIN["compio"], TWIN["compio"].replace("ARL_KNOBS={}", 'ARL_KNOBS={"pin_core":3}')), aa=c.aa)
    refused_cmp(c, tmp_path, "smol-aa", text=c.text.replace(TWIN["smol"], TWIN["smol"] + "ARL_X=1"), aa=c.aa)


def test_a_twin_of_another_runtime_or_a_missing_twin_is_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0
    tok = BASELINE["tokio"].replace("tokio-base", "tokio-aa", 1)
    refused_cmp(c, tmp_path, "tokio-aa", text=c.text.replace(BASELINE["tokio"] + "\n", BASELINE["tokio"] + "\n" + tok + "\n"), aa=c.aa)
    refused_cmp(c, tmp_path, "smol-aa", text=c.text.replace(TWIN["smol"] + "\n", ""), aa=c.aa)
    refused_cmp(c, tmp_path, "compio-aa", text=c.text.replace(TWIN["compio"] + "\n", ""), aa=c.aa)


def test_an_aa_contrast_in_the_main_file_is_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0
    refused_cmp(c, tmp_path, "compio-aa|compio-base", text=c.text + "# contrast: compio-aa|compio-base\n", aa=c.aa)


def test_a_missing_or_mismatched_aa_trials_is_refused(tmp_path, capsys):
    c = Cmp(tmp_path, capsys).go(); assert c.code == 0
    refused_cmp(c, tmp_path, "aa.trials")
    refused_cmp(c, tmp_path, "aa.trials", aa=c.aa.replace("# contrast: smol-aa|smol-base\n", ""))
    refused_cmp(c, tmp_path, "aa.trials", aa=c.aa.replace(TWIN["smol"], TWIN["smol"] + "ARL_X=1"))
    refused_cmp(c, tmp_path, "aa.trials", aa=c.aa.replace("compio-aa|compio-base", "compio-base|compio-aa"))
    refused_cmp(c, tmp_path, "aa.trials", aa="")

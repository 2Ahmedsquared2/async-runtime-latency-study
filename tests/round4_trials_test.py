"""scripts/round4_trials.py: what round 3 drops, which runtimes are valid, round 4's trials file and the comparison's (docs/round3-registration.md).
Every run here is made up and every expected answer was worked out by hand from the page. No measured number is in here."""
import math, os, shutil, subprocess, sys
import pytest
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import round2_verdict as v
import round3_trials as r3
import round4_trials as r4
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
T1, T2 = ROOT + "/configs/round1/screening.trials", ROOT + "/configs/round2/trials"
WLS, UP, PIN = ("spawn", "wake", "timer1ms", "echo64"), "aws-unpinned", "aws-pinned"
B, W, N = "BETTER", "WORSE", "NO PRACTICAL DIFFERENCE"
REL, MIM = "target/release/async-runtime-latency", "target/release-mimalloc/async-runtime-latency"
TB = f'tokio-base|{REL}|tokio-knob|ARL_KNOBS={{"flavor":"multi_thread"}}'
EI1, GQI1 = "tokio-all-no-tokio-ei1", "tokio-all-no-tokio-gqi1"


def two(word, a, b=None): return ((word, a), (word, a if b is None else b))


def run(d, n, trials, planted=None, failed=(), lost=(), step=None):
    """A collected and unpacked run. planted: {(knob, workload[, label]): (verdict, ratio) per host}; without a label it is the unpinned cell.
    failed: (host, label, trial, workload, rep) with a FAILED line; lost: the same without one. step: {(host, label, trial, workload): s}:
    the log p99 of the ten runs are s apart (0.01 when not given), so their interquartile range is 4.5 s."""
    planted, step = planted or {}, step or {}; labels = (UP,) if n == 1 else (UP, PIN); text = open(trials).read(); act, nr = v.contrasts(text.splitlines())
    L = [f"# Round-{n} verdicts per host: 2 hosts, exploratory", ""]
    for h in (0, 1):
        L += [f"## host-{h}", "", "| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |", "|---|---|---|---|---|---|---|---|---|"]
        for lb in labels:
            for k, b in act + nr:
                for w in WLS:
                    word, x = (planted.get((k, w, lb, b)) or planted.get((k, w, lb), planted.get((k, w), two(N, 1)) if lb == UP else two(N, 1)))[h]
                    none = word == "NOT RUN" or (k, b) in nr or k.startswith("uring") and w != "echo64"
                    L.append(f"| {lb} | {k} | {b} | {w} | 0/0 | - | - | - | NOT RUN |" if none else f"| {lb} | {k} | {b} | {w} | 10/10 | {x:.3f} [{x:.3f}, {x:.3f}] | 0.0000 | 0.0001 (9) | {word} |")
        rows, status = [], ""
        for p, lb in enumerate(labels, 1):
            for t in r3.parse(text, trials).values():
                for w in ("echo64",) if t.rt == "uring-fixed" else WLS:
                    for rep in range(1, 11):
                        if (h, lb, t.name, w, rep) in failed: status += f"FAILED {t.name}/{w}/rep{rep} (stopped after 71s)\n"
                        elif (h, lb, t.name, w, rep) not in lost: rows.append(f"{lb},{t.name},{t.rt},{w},{rep},{math.exp(10 + rep * step.get((h, lb, t.name, w), .01))!r},c")
            u = d / "unpacked" / f"host-{h}" / f"phase{p}" / "results" / f"round{n}"; u.mkdir(parents=True)
            (u / "index.csv").write_text("label,trial,runtime,workload,rep,p99_ns,commit\n" + "\n".join(rows) + "\n"); (u / "status.txt").write_text(status)
            (d / f"host-{h}").mkdir(exist_ok=True); (d / f"host-{h}" / f"phase{p}.tgz").write_text("x")
    (d / "report").mkdir(); (d / "report" / "VERDICTS.md").write_text("\n".join(L) + "\n"); (d / "hosts_launched").write_text("2\n")


ON1 = {("tokio-ei1", "wake"): two(B, .8), ("tokio-gqi1", "spawn"): two(B, .7), ("smol-quickack", "echo64"): two(B, .8), ("smol-nodelayoff", "spawn"): two(B, .8),
       ("compio-ei8", "spawn"): two(B, .8)}
DROP_EI1 = {(EI1, "wake"): two(B, .85)}


class Case:
    """Rounds 1 to 3 made up, round 3's trials file made by the real script. go() is one call of round4_trials.py."""
    def __init__(self, d, cap, one=None, rnd2=None, three=None, k2=None, k3=None):
        self.d, self.cap, self.n = d, cap, 0; self.t3, self.t4 = d / "t3", d / "t4"
        run(d / "r1", 1, T1, ON1 if one is None else one); run(d / "r2", 2, T2, rnd2, **k2 or {})
        r3.main(["make", "--round1-report", f"{d}/r1/report/VERDICTS.md", "--round1-trials", T1, "--round2-report", f"{d}/r2/report/VERDICTS.md", "--round2-trials", T2, "--out", str(self.t3)])
        if self.t3.exists(): run(d / "r3", 3, self.t3, DROP_EI1 if three is None else three, **k3 or {})

    def call(self, *a, out=None):
        """round4_trials.py with exactly these arguments, and a new --out and --decisions."""
        self.n += 1; self.out, self.dec = out or self.d / f"out{self.n}", self.d / f"dec{self.n}.md"; self.cap.readouterr(); self.code = 0
        try: r4.main([*map(str, a), "--out", str(self.out), "--decisions", str(self.dec)])
        except SystemExit as e: self.code = e.code
        self.said = "".join(self.cap.readouterr()); self.text = self.out.read_text() if self.out.exists() else ""
        self.body = [l for l in self.text.splitlines() if not l.startswith("#") or l.startswith("# contrast: ")]; self.why = self.dec.read_text() if self.dec.exists() else ""
        return self

    def go(self, verb, *extra, out=None):
        a = [verb, "--round1-run", f"{self.d}/r1", "--round2-run", f"{self.d}/r2", *extra]
        if self.t3.exists(): a += ["--round3-run", f"{self.d}/r3", "--round3-trials", str(self.t3)]
        return self.call(*a, out=out)

    def four(self, planted=None, **kw):
        """Round 4 made and measured; then the comparison."""
        assert self.go("make-round4", out=self.t4).code == 0, self.said
        run(self.d / "r4", 4, self.t4, planted, **kw); return self.go("make-comparison", "--round4-run", f"{self.d}/r4", "--round4-trials", str(self.t4))

    def refused(self, *why):
        assert self.code == 2 and not self.text and not self.why, (self.code, self.said)
        for x in why: assert x in self.said, (x, self.said)

    def row(self, knob): return next(l for l in self.why.splitlines() if l.startswith(f"| {knob} |"))
    def finals(self): return {l.split("|")[0] for l in self.body if "-final|" in l and not l.startswith("#")}


@pytest.fixture
def case(tmp_path, capsys): return lambda **kw: Case(tmp_path, capsys, **kw)


K = 'ARL_KNOBS={"flavor":"multi_thread",'
ROUND4 = [TB, f'tokio-final|{REL}|tokio-knob|{K}"global_queue_interval":1}}', f'tokio-all|{REL}|tokio-knob|{K}"event_interval":1,"global_queue_interval":1}}',
          "# contrast: tokio-final|tokio-base", "# contrast: tokio-final|tokio-all"]


def test_round_4_is_for_the_runtime_that_lost_a_setting_only(case):
    c = case().go("make-round4"); assert c.code == 0 and c.body == ROUND4, (c.said, c.text)
    assert "| dropped |" in c.row("tokio-ei1") and "wake aws-unpinned (0.850 and 0.850)" in c.row("tokio-ei1") and "| stays |" in c.row("tokio-gqi1"), c.why
    assert "| stays |" in c.row("smol-quickack") and "| stays |" in c.row("compio-ei8") and str(c.d) not in c.why + c.text
    r4.main(["check", "round4", str(c.out)])


def test_nothing_dropped_means_no_file_and_a_clear_line(case):
    c = case(three={}).go("make-round4"); assert c.code == 0 and not c.out.exists() and "no round 4: round 3 dropped no setting" in c.said and c.why


@pytest.mark.parametrize("cells, word", [
    ({(EI1, "wake"): ((B, .8), (N, 1))}, "stays"),                                                     # one host only
    ({(EI1, "wake", UP): ((B, .8), (N, 1)), (EI1, "wake", PIN): ((N, 1), (B, .8))}, "stays"),          # two cells, not the same one
    ({(EI1, "wake"): two(B, .8), (EI1, "spawn", PIN): two(W, 1.2)}, "stays, trade-off"),
    ({(EI1, "wake", PIN): two(B, .8), (EI1, "spawn"): ((W, 1.2), (N, 1))}, "dropped"),                 # WORSE on one host does not keep it
    ({(EI1, "wake"): two("INCONCLUSIVE", .8)}, "stays"), ({(EI1, "wake"): two(W, 1.3)}, "stays")])
def test_the_drop_rule(case, cells, word):
    c = case(three=cells).go("make-round4"); assert f"| {word} |" in c.row("tokio-ei1") and bool(c.text) == (word == "dropped"), c.why
    if "trade-off" in word: assert "wake aws-unpinned (0.800" in c.row("tokio-ei1") and "spawn aws-pinned (1.200" in c.row("tokio-ei1")
    if (EI1, "spawn") in cells: assert "WORSE on one host only in spawn aws-unpinned (1.200 and 1.000)" in c.row("tokio-ei1")


def test_every_setting_dropped_means_defaults_and_no_round_4(case):
    c = case(three={**DROP_EI1, (GQI1, "spawn"): two(B, .8)}); c.go("make-round4"); assert c.code == 0 and not c.text and "tokio: every setting dropped" in c.said
    assert c.go("make-comparison").finals() == {"smol-final", "compio-final"}, c.said


# 10 runs whose log p99 are s apart: quartiles at positions 2.25 and 6.75, so the spread is 4.5 s. Round 2 has s = .01: .045, limit .09.
def wide(n, s, h=1, lb=PIN): return {(h, lb, "tokio-base", w): s for w in WLS[:n]}


@pytest.mark.parametrize("k2, k3, holds", [
    ({}, {"step": wide(1, .021)}, True), ({}, {"step": wide(2, .021)}, False), ({}, {"step": wide(4, .019)}, True),        # 3 of 4; 2 of 4; under twice
    ({}, {"step": {**wide(1, .021), **wide(1, .021, 0, UP)}}, True),                                                          # one cell in each of two passes
    ({}, {"failed": [(0, UP, "tokio-all", "wake", 3)]}, True), ({}, {"failed": [(0, UP, "tokio-all", "wake", r) for r in (3, 4)]}, False),
    ({}, {"failed": [(0, UP, "tokio-all", "wake", 3), (0, PIN, "tokio-all", "wake", 3)]}, True),                           # one in each pass: two cells
    ({}, {"lost": [(1, PIN, "tokio-all", "wake", 3)]}, False),                                                                # a run with no row and no FAILED line
    ({"failed": [(1, UP, "tokio-mimalloc", "spawn", r) for r in (1, 2)]}, {}, False)])                                       # a trial that did not go on counts too
def test_conditions_1_and_2(case, k2, k3, holds):
    c = case(k2=k2, k3=k3).go("make-round4"); assert c.code == 0 and bool(c.text) == holds, (c.said, c.why)
    assert ("tokio: rounds 2 and 3 are valid" in c.why) == holds and "smol: rounds 2 and 3 are valid" in c.why
    if not holds: assert "tokio" in c.said and "DEFAULTS" in c.said; assert "tokio-final" not in c.go("make-comparison").finals()


def test_the_numbers_that_decided_are_written(case):
    c = case(k3={"step": wide(2, .03), "failed": [(0, UP, "tokio-all", "wake", 3)]}).go("make-round4")
    # tokio: 2 trials x 4 workloads x 10 x 2 in round 2, 4 trials in round 3
    assert "tokio round 2 host-0: 160 rows + 0 failed = 160, planned 160" in c.why and "tokio round 3 host-0: 319 rows + 1 failed = 320, planned 320" in c.why, c.why
    l = next(l for l in c.why.splitlines() if "tokio-base host-1 aws-pinned spawn" in l); a, b = [float(x) for x in r4.re.findall(r"0\.\d+", l)[:2]]
    assert math.isclose(a, .045) and math.isclose(b, .135) and "does not hold" in l and "host-1 aws-pinned: 2 of 4 cells hold, 3 needed" in c.why


def test_condition_2_of_the_raw_pair_is_echo64_and_under_5_runs_does_not_hold():
    rows = lambda n, s: {(UP, "uring-base", "echo64", r): math.exp(r * s) for r in range(n)}
    assert r4.spread(rows(10, .01), UP, "uring-base", "echo64") == pytest.approx(.045) and r4.spread(rows(4, .01), UP, "uring-base", "echo64") is None
    assert r4.planned("uring-fixed") == ("echo64",) and r4.needed("uring-fixed") == 1 and r4.needed("smol") == 3


def test_condition_3_all_worse_than_base_with_nothing_dropped(case):
    worse = {("smol-all", "wake", PIN): two(W, 1.3), ("tokio-all", "wake"): two(W, 1.3), **DROP_EI1, ("compio-all", "spawn"): ((W, 1.3), (N, 1))}
    c = case(three=worse).four()
    assert c.finals() == {"tokio-final", "compio-final"} and "the settings did not combine: smol-all" in c.why, c.said      # tokio dropped one, so round 4 judges it


CMP = """compio-base|glommio-base compio-base|monoio-base compio-base|smol-final compio-base|tokio-final glommio-base|monoio-base glommio-base|smol-final
glommio-base|tokio-final monoio-base|smol-final monoio-base|tokio-final smol-final|tokio-final
compio-base|smol-base compio-base|tokio-base glommio-base|smol-base glommio-base|tokio-base monoio-base|smol-base monoio-base|tokio-base smol-base|tokio-base
smol-final|smol-base tokio-final|tokio-base""".split()


def test_the_comparison(case):
    c = case(one={k: x for k, x in ON1.items() if k[0] != "compio-ei8"}).four(); assert c.code == 0, c.said
    assert [l.split("|")[0] for l in c.body if not l.startswith("#")] == ["compio-base", "glommio-base", "monoio-base", "smol-base", "smol-final", "tokio-base", "tokio-final", "uring-base"]
    assert f"smol-final|{REL}|smol|ARL_SMOL_NODELAY=0;ARL_SMOL_QUICKACK=1" in c.body and ROUND4[1] in c.body
    assert [l[12:] for l in c.body if l.startswith("# contrast: ")] == CMP                     # 10 pairs, 7 of defaults that are new, 2 against themselves
    for t in ("tokio: 14 in round 1, 1 in round 2", "compio: 14 in round 1, 1 in round 2", "smol: 15 in round 1, 1 in round 2", "monoio: 15 in round 1, 4 in round 2", "glommio: 15 in round 1, 0 in round 2"):
        assert f"candidate settings of {t}" in c.why, c.why
    assert "| compio-base | compio | defaults: tuning found nothing | one thread | system |" in c.why and "| smol-final | smol | tuned | between threads | system |" in c.why
    assert "| compio-base against glommio-base | inside a group: ranked |" in c.why and "| smol-final against tokio-final | inside a group: ranked |" in c.why
    assert "| compio-base against tokio-final | across the groups: not ranked |" in c.why
    r4.main(["check", "comparison", str(c.out)])


def test_a_tokio_on_one_thread_changes_group_and_mimalloc_is_said(case):
    c = case(one={("tokio-ct", "spawn"): two(B, .8)}, rnd2={("smol-mimalloc", "spawn"): two(B, .8)}, three={}).go("make-comparison"); assert c.code == 0, c.said
    assert "| tokio-final | tokio | tuned | one thread | system |" in c.why and "| tokio-base | tokio | defaults | between threads | system |" in c.why
    assert "| smol-final | smol | tuned | between threads | mimalloc |" in c.why and "| monoio-base against tokio-final | inside a group: ranked |" in c.why
    assert "| compio-base against tokio-final | inside a group: ranked, but not wake in aws-pinned |" in c.why and "| glommio-base against tokio-base | across the groups: not ranked |" in c.why


def test_round_4_can_send_a_final_to_the_defaults(case):
    c = case().four({("tokio-final", "spawn", PIN, "tokio-base"): two(W, 1.2)}); assert c.finals() == {"smol-final", "compio-final"} and "tokio" in c.said, c.said


@pytest.mark.parametrize("planted, kw, stays", [({("tokio-final", "spawn"): ((W, 1.2), (N, 1))}, {}, True), ({("tokio-final", "spawn", PIN, "tokio-all"): two(W, 1.2)}, {}, True),
    ({}, {"failed": [(0, PIN, "tokio-all", "wake", r) for r in (1, 2)]}, False)])
def test_round_4_one_host_or_all_do_not_count_and_condition_1_does(case, planted, kw, stays): assert ("tokio-final" in case().four(planted, **kw).finals()) == stays


def test_no_round_3_at_all_compares_defaults_only(case):
    c = case(one={}).go("make-comparison"); assert c.code == 0 and not c.finals() and sum(l.startswith("# contrast") for l in c.body) == 10, c.said
    c.go("make-round4"); assert c.code == 0 and not c.text and "no round 4" in c.said


def test_a_setting_that_never_ran_in_round_2_is_printed_loudly(case):
    none = {("monoio-legacy", w, lb): two("NOT RUN", 1) for w in WLS for lb in (UP, PIN)}; dead = [(h, lb, "monoio-legacy", w, r) for h in (0, 1) for lb in (UP, PIN) for w in WLS for r in range(1, 11)]
    c = case(one={("monoio-nodelayoff", "echo64"): two(B, .8)}, rnd2=none, three={}, k2={"failed": dead}).go("make-comparison")
    assert not c.finals() and "!!! monoio goes to its DEFAULTS" in c.said and "every run of monoio-legacy failed in round 2" in c.said and "!!! monoio" in c.why, c.said


def test_an_order_by_name_only_is_said(case):
    # sqpoll (round 2) passed in the pinned pass only and coop-taskrun too; sqpoll1 is of round 1, so only unpinned cells count: none for either
    c = case(one={("monoio-sqpoll1", "spawn"): two(B, .8)}, rnd2={("monoio-legacy", "spawn", PIN): two(B, .5), ("monoio-coop-taskrun", "wake", PIN): two(B, .8)}, three={}).go("make-comparison")
    assert "ordered by name only: monoio-coop-taskrun, monoio-legacy" in c.said and "ordered by name only" in c.why, c.said


def spoil(c, what):
    rep = c.d / "r3/report/VERDICTS.md"; t = rep.read_text()
    if what == "INCOMPLETE": rep.write_text(t.replace("exploratory", "exploratory; INCOMPLETE RUN, missing: host-1", 1))
    if what == "do not match": rep.write_text("\n".join(t.splitlines()[:-1]) + "\n")
    if what == "Round-3": rep.write_text(t.replace("Round-3", "Round-4", 1))
    if what == "partial-host-1": (c.d / "r3/partial-host-1").mkdir()
    if what == "phase2.tgz": (c.d / "r3/host-1/phase2.tgz").unlink()
    if what == "hosts_launched": (c.d / "r3/hosts_launched").write_text("3\n")
    if what == "not the file": c.t3.write_text(c.t3.read_text().replace("global_queue_interval\":1", "global_queue_interval\":127"))
    f = c.d / "r3/unpacked/host-1/phase2/results/round3/index.csv"
    if what == "p99_ns": f.write_text(f.read_text() + f"{PIN},tokio-all,tokio-knob,wake,11,nan,c\n")
    if what == "not planned": f.write_text(f.read_text() + f"{PIN},tokio-all,tokio-knob,wake,11,5,c\n")
    if what == "twice": f.write_text(f.read_text() + f"{PIN},tokio-all,tokio-knob,wake,1,5,c\n")
    if what == "does not go on": g = c.d / "r3/unpacked/host-1/phase1/results/round3/index.csv"; g.write_text(g.read_text().replace(",1,2", ",1,3", 1))
    if what == "status.txt": (c.d / "r3/unpacked/host-1/phase1/results/round3/status.txt").write_text("FAILED tokio-all/wake/rep1\n")


@pytest.mark.parametrize("what", ["INCOMPLETE", "do not match", "Round-3", "partial-host-1", "phase2.tgz", "hosts_launched", "not the file", "p99_ns", "not planned", "twice", "status.txt", "does not go on"])
def test_what_is_not_complete_is_refused(case, what):
    c = case(); spoil(c, what); c.go("make-round4"); c.refused(what); c.go("make-comparison"); c.refused()


def test_a_round_4_that_is_missing_or_not_asked_for_is_refused(case):
    c = case(); c.go("make-comparison"); c.refused("round 4", "tokio")
    c.four(); c.go("make-comparison", "--round4-run", f"{c.d}/r3", "--round4-trials", str(c.t3)); c.refused("round 4")
    (c.d / "r3/report/VERDICTS.md").write_text((c.d / "r3/report/VERDICTS.md").read_text().replace(B, N)); c.go("make-comparison", "--round4-run", f"{c.d}/r4", "--round4-trials", str(c.t4)); c.refused("no round 4")


def test_a_round_3_that_is_missing_or_not_asked_for_is_refused(case):
    c = case(); c.t3.unlink(); c.go("make-comparison"); c.refused("round 3 is needed")


def test_a_round_3_with_no_setting_is_refused(case): c = case(one={}); c.go("make-comparison", "--round3-run", f"{c.d}/r2"); c.refused("no setting went on to round 3")


def test_no_file_is_overwritten(case):
    c = case(); c.go("make-round4"); old, dec = c.out, c.dec; text = dec.read_text()
    c.go("make-round4", out=old); assert c.code == 2 and "exists" in c.said and not c.why and old.read_text() == c.text
    c.n = 0; c.out.unlink(); c.go("make-round4"); assert c.code == 2 and "exists" in c.said and dec.read_text() == text and not c.text


@pytest.mark.parametrize("kind, old, new", [
    ("round4", "# contrast: tokio-final|tokio-all\n", ""), ("round4", "tokio-final|tokio-all", "tokio-all|tokio-base"), ("round4", ROUND4[1] + "\n", ROUND4[1].replace("final", "other") + "\n"),
    ("round4", '"event_interval":1,', ""), ("round4", '"event_interval":1', '"event_interval":3'),
    ("comparison", "# contrast: compio-base|glommio-base\n", ""), ("comparison", "compio-base|glommio-base", "glommio-base|compio-base"), ("comparison", f"glommio-base|{REL}|glommio-knob|ARL_KNOBS={{}}\n", ""),
    ("comparison", "# contrast: smol-final|smol-base", "# contrast: smol-final|uring-base"), ("comparison", f"uring-base|{REL}", f"uring-other|{REL}")])
def test_check_refuses_another_shape(case, tmp_path, kind, old, new):
    c = case(); c.four() if kind == "comparison" else c.go("make-round4"); assert old in c.text; f = tmp_path / "x"
    f.write_text(c.text); r4.main(["check", kind, str(f)]); f.write_text(c.text.replace(old, new))
    with pytest.raises(SystemExit) as e: r4.main(["check", kind, str(f)])
    assert e.value.code


# --- a round that failed twice ("Which run counts" in the page) ---
def half(d, name, *lost):
    """A collected run in which the hosts in lost did not finish. It holds no result, because nobody may read one of it."""
    for h in (0, 1):
        p = d / name / (f"partial-host-{h}" if h in lost else f"host-{h}"); p.mkdir(parents=True)
        for f in ("DONE", "phase1.tgz", *(() if h in lost else ("phase2.tgz",))): (p / f).write_text("x")
    (d / name / "hosts_launched").write_text("2\n"); return str(d / name)


def given(c, *rounds):
    return [x for n in rounds for x in (f"--round{n}-run", f"{c.d}/r{n}", *((f"--round{n}-trials", getattr(c, f"t{n}")) if n > 2 else ()))]


def failed(n, *runs, opened=False): return ["--failed-round", n, *(x for r in runs for x in ("--failed-run", r)), *(["--result-opened"] if opened else [])]


@pytest.mark.parametrize("n", [1, 2, 3, 4])
def test_a_round_that_failed_twice_means_every_runtime_at_its_defaults(case, n):
    c = case(); a, b = half(c.d, "art2-a", 0), half(c.d, "art2-b", 0, 1); c.call("make-comparison", *given(c, *range(1, n)), *failed(n, a, b)); assert c.code == 0, c.said
    assert [l.split("|")[0] for l in c.body if not l.startswith("#")] == ["compio-base", "glommio-base", "monoio-base", "smol-base", "tokio-base", "uring-base"]
    assert sum(l.startswith("# contrast") for l in c.body) == 10
    for rt in ("compio", "glommio", "monoio", "smol", "tokio", "uring"): assert f"- {rt}: defaults: round {n} failed: no run of it finished on both hosts" in c.why, c.why
    assert "art2-a: host-0 did not finish" in c.why and "art2-b: host-0 did not finish, host-1 did not finish" in c.why and str(c.d) not in c.why + c.text
    r4.main(["check", "comparison", str(c.out)])


def test_one_failed_run_is_enough_only_when_a_result_of_it_was_opened(case):
    c = case(); a = half(c.d, "art2-a", 1); c.call("make-comparison", *given(c, 1, 2), *failed(3, a)); c.refused("launched again")
    c.call("make-comparison", *given(c, 1, 2), *failed(3, a, opened=True)); assert c.code == 0 and not c.finals() and "a result of art2-a was opened before it was launched again" in c.why, c.said


def test_a_failed_round_that_did_not_fail_is_refused(case):
    c = case(); a, b, whole = half(c.d, "a", 0), half(c.d, "b", 0), half(c.d, "whole"); ok = given(c, 1, 2)
    for args, why in [((*ok, *failed(3, a, whole)), "whole finished on both hosts"), ((*ok, *failed(3, whole, opened=True)), "whole finished on both hosts"), ((*ok, *failed(3, a, a)), "one run given twice"),
                      ((*ok, *failed(3, a, b, opened=True)), "--result-opened"), ((*ok, *failed(3)), "--failed-run"), ((*ok, "--failed-run", a), "--failed-round"), ((*ok, "--result-opened"), "--failed-round"),
                      ((*given(c, 1), *failed(3, a, b)), "--round2-run"), ((*given(c, 1, 2, 3), *failed(3, a, b)), "--round3-run"), ((*given(c, 1, 2), *failed(4, a, b)), "round 3 is needed"), (given(c, 1), "--round2-run")]:
        c.call("make-comparison", *args); c.refused(why)
    c.call("make-round4", *ok, *failed(3, a, b)); assert c.code == 2 and not c.text and not c.why


def test_a_round_that_was_not_needed_cannot_have_failed(case):
    c = case(three={}); a, b = half(c.d, "a", 0), half(c.d, "b", 0)
    c.call("make-comparison", *given(c, 1, 2, 3), *failed(4, a, b)); c.refused("there is no round 4")


def test_round_1_counts_with_one_pass(case):
    c = case(); a, b = half(c.d, "a", 0), half(c.d, "b"); (c.d / "b/host-0/phase2.tgz").unlink(); (c.d / "b/host-1/phase2.tgz").unlink()
    c.call("make-comparison", *failed(1, a, b)); c.refused("b finished on both hosts")
    c.call("make-comparison", *given(c, 1), *failed(2, a, b)); assert c.code == 0, c.said


# --- the launcher: the real scripts in a git copy, with a stand-in for aws that writes down its calls ---
class Launcher:
    def __init__(self, top):
        self.repo, self.log = top / "repo", top / "aws.log"; url = "https://github.com/2Ahmedsquared2/async-runtime-latency-study"
        for d in ("scripts", "configs"): shutil.copytree(f"{ROOT}/{d}", self.repo / d, ignore=shutil.ignore_patterns("__pycache__"))
        (self.repo / "docs").mkdir(); shutil.copy(f"{ROOT}/docs/round3-registration.md", self.repo / "docs"); (top / "bin").mkdir(); aws = top / "bin/aws"
        aws.write_text('#!/bin/sh\necho "$1 $2" >> "$AWS_LOG"\necho made-up\n'); aws.chmod(0o755)
        self.env = {k: os.environ[k] for k in ("HOME", "TMPDIR") if k in os.environ}
        self.env.update(PATH=f"{top}/bin{os.pathsep}{os.environ['PATH']}", AWS_LOG=str(self.log), AWS_ENV_FILE="/dev/null", AWS_ENDPOINT_URL="http://127.0.0.1:1", AWS_CONFIG_FILE="/dev/null",
                        AWS_SHARED_CREDENTIALS_FILE="/dev/null", AWS_EC2_METADATA_DISABLED="true", GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null", CONFIRM_LAUNCH="yes", AWS_REGION="r",
                        INSTANCE_PROFILE="p", RESULTS_BUCKET="b")
        self.git("init", "-q", "--bare", str(top / "origin.git")); self.git("init", "-q"); self.git("remote", "add", "origin", url); self.git("config", f"url.{top}/origin.git.insteadOf", url)

    def git(self, *a): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", *a], cwd=self.repo, env=self.env, check=True, capture_output=True)

    def put(self, folder, trials, decisions=None):
        (self.repo / "configs" / folder).mkdir(exist_ok=True); shutil.copy(trials, self.repo / "configs" / folder / "trials")
        if decisions: shutil.copy(decisions, self.repo / "configs" / folder / "decisions.md")

    def launch(self, rnd, **env):
        self.git("add", "."); self.git("commit", "-qm", "t", "--allow-empty"); self.git("push", "-q", "origin", "HEAD:refs/heads/made-up"); self.log.write_text("")
        p = subprocess.run(["bash", "scripts/round2_launch.sh", "launch"], cwd=self.repo, env={**self.env, "ROUND": rnd, **env}, capture_output=True, text=True)
        return p.returncode, self.log.read_text().splitlines(), p.stderr


def test_a_launch_of_round_4_and_of_the_comparison_takes_only_what_the_script_writes(case, tmp_path):
    c = case(); (tmp_path / "git").mkdir(); l = Launcher(tmp_path / "git"); l.put("round3", c.t3); runs = {f"ROUND{n}_RUN": f"{c.d}/r{n}" for n in (1, 2, 3)}
    c.four(); l.put("round4", c.t4, c.d / "dec1.md"); l.put("comparison", c.out, c.dec)
    # an edit that check takes and the rule does not give: round 4 without the other setting's run, the comparison with another setting of round 1
    for rnd, folder, name, env in (("4", "round4", "make-round4", runs), ("cmp", "comparison", "make-comparison", {**runs, "ROUND4_RUN": f"{c.d}/r4"})):
        code, calls, err = l.launch(rnd, **env); assert code == 0 and calls.count("ec2 run-instances") == 2, err
        f = l.repo / "configs" / folder / "trials"; good = f.read_text()
        f.write_text(good.replace(ROUND4[1], f'tokio-final|{REL}|tokio-knob|{K}"event_interval":1}}')); assert f.read_text() != good
        r4.main(["check", "round4" if rnd == "4" else "comparison", str(f)]); code, calls, err = l.launch(rnd, **env)
        assert code == 1 and not calls and f"REFUSED: configs/{folder}/trials is not what scripts/round4_trials.py {name} writes from these reports" in err, err
        f.write_text(good)
    index = c.d / "r3/unpacked/host-1/phase2/results/round3/index.csv"; text = index.read_text(); assert text.endswith(",c\n"); index.write_text(text[:-2] + "d\n")   # the same numbers in another file
    code, calls, err = l.launch("4", **runs); assert code == 1 and not calls and "configs/round4/trials is not what" in err, err


def test_a_launch_of_the_comparison_after_a_round_that_failed_twice(case, tmp_path):
    c = case(); (tmp_path / "git").mkdir(); l = Launcher(tmp_path / "git"); l.put("round3", c.t3); a, b = half(c.d, "art2-a", 0), half(c.d, "art2-b", 1)
    c.call("make-comparison", *given(c, 1, 2), *failed(3, a, b)); assert c.code == 0, c.said
    l.put("comparison", c.out, c.dec); env = {"ROUND1_RUN": f"{c.d}/r1", "ROUND2_RUN": f"{c.d}/r2"}
    code, calls, err = l.launch("cmp", **env, FAILED_ROUND="3", FAILED_RUNS=f"{a} {b}"); assert code == 0 and calls.count("ec2 run-instances") == 2, err
    code, calls, err = l.launch("cmp", **env); assert code == 1 and not calls and "round 3 is needed" in err, err

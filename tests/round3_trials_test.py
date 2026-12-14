"""scripts/round3_trials.py: the rule "Which settings go on to round 3" (docs/round2-second-run.md) applied to made-up reports.
No measured number is in here. The reports have every row of the real trials files; cells not planted are NO PRACTICAL DIFFERENCE."""
import json, math, os, random, re, subprocess, sys
import pytest
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import round2_verdict as v
import round3_trials as r3
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
T1, T2 = ROOT + "/configs/round1/screening.trials", ROOT + "/configs/round2/trials"
WLS = "spawn wake timer1ms echo64".split()
B, W, N = "BETTER", "WORSE", "NO PRACTICAL DIFFERENCE"
REL, MIM = "target/release/async-runtime-latency", "target/release-mimalloc/async-runtime-latency"


def report(path, trials, planted, labels, hosts=2, gone="", empty=()):
    """planted: {(knob, workload) or (knob, workload, label): ((verdict, ratio) on host-0, the same on host-1)}. empty: (host, label) without runs."""
    act, nr = v.contrasts(open(trials).read().splitlines())
    L = [f"# Round-x verdicts per host: {hosts} hosts, exploratory{gone}", ""]
    for h in range(hosts):
        L += [f"## host-{h}", "", "| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |", "|---|---|---|---|---|---|---|---|---|"]
        for lb in labels:
            for k, b in act:
                for w in WLS:
                    c = planted.get((k, w, lb), planted.get((k, w)) if lb == labels[0] else None)
                    verdict, x = c[h] if c else (N, 1.0)
                    L.append(f"| {lb} | {k} | {b} | {w} | 0/0 | - | - | - | NOT RUN |" if (h, lb) in empty else
                             f"| {lb} | {k} | {b} | {w} | 10/10 | {x:.3f} [{x - .01:.3f}, {x + .01:.3f}] | 0.0000 | 0.0001 (9) | {verdict} |")
            L += [f"| {lb} | {k} | {b} | {w} | 0/0 | - | - | - | NOT RUN |" for k, b in nr for w in WLS]
        L.append("")
    path.write_text("\n".join(L) + "\n"); return str(path)


class Made:
    def __init__(self, d, one=None, two=None, *extra, t1=T1, t2=T2, kw1={}, kw2={}):
        self.out, self.dec = d / "round3" / "trials", d / "decisions.md"
        a = ["make", "--round1-report", report(d / "r1.md", t1, one or {}, ["aws-unpinned"], **kw1), "--round1-trials", t1,
             "--round2-report", report(d / "r2.md", t2, two or {}, ["aws-pinned", "aws-unpinned"], **kw2), "--round2-trials", t2,
             "--out", str(self.out), "--decisions", str(self.dec), *extra]
        self.p = subprocess.run([sys.executable, ROOT + "/scripts/round3_trials.py", *a], capture_output=True, text=True)
        self.text = self.out.read_text() if self.out.exists() else ""
        self.lines = [l for l in self.text.splitlines() if l and not l.startswith("#")]
        self.env = {l.split("|")[0]: l.split("|")[3] for l in self.lines}
        self.links = re.findall(r"^# contrast: (.*)$", self.text, re.M)

    def refused(self, *why):
        assert self.p.returncode == 2 and not self.out.exists() and "Traceback" not in self.p.stderr, self.p
        for x in why: assert x in self.p.stderr, (x, self.p.stderr)

    def fate(self, knob): return re.search(rf"^# knob {re.escape(knob)}: (.*)$", self.text, re.M)[1]


def both(a, b=None): return ((B, a), (B, a if b is None else b))


GQI = {("tokio-gqi1", "spawn"): both(.70, .72)}


def test_one_winner_gives_base_and_all_only(tmp_path):
    m = Made(tmp_path, GQI); assert m.p.returncode == 0, m.p.stderr
    assert m.lines == [f'tokio-base|{REL}|tokio-knob|ARL_KNOBS={{"flavor":"multi_thread"}}',
                       f'tokio-all|{REL}|tokio-knob|ARL_KNOBS={{"flavor":"multi_thread","global_queue_interval":1}}']
    assert m.links == ["tokio-all|tokio-base"] and m.fate("tokio-gqi1").startswith("on"), m.text
    for rt in ("smol", "glommio", "monoio", "compio", "uring"): assert f"# {rt}: no setting passed, no round 3" in m.text
    assert "| tokio-gqi1 | round 1 | on |" in m.dec.read_text()
    assert re.search(r"^# round 1 report: sha256 [0-9a-f]{64}$", m.text, re.M) and re.search(r"commit [0-9a-f]{40}", m.text)
    assert str(tmp_path) not in m.text + m.dec.read_text()                                    # no path of this machine in a public file


def test_one_host_only_trade_off_and_contradiction_stay_out(tmp_path):
    m = Made(tmp_path, {**GQI, ("tokio-ei7", "wake"): ((B, .7), (N, 1)), ("tokio-keepalive", "wake"): ((B, .7), (N, 1)), ("tokio-keepalive", "spawn"): ((N, 1), (B, .7)),
                        ("compio-ei8", "spawn"): both(.7), ("compio-ei8", "echo64"): ((N, 1), (W, 1.3)), ("smol-quickack", "echo64"): ((B, .7), (W, 1.4))})
    assert list(m.env) == ["tokio-base", "tokio-all"], m.text
    assert m.fate("tokio-ei7").startswith("one host only") and m.fate("tokio-keepalive").startswith("one host only")
    assert m.fate("compio-ei8").startswith("trade-off") and "echo64" in m.fate("compio-ei8") and m.fate("smol-quickack").startswith("one host only")


def test_the_pass_is_part_of_the_cell(tmp_path):
    m = Made(tmp_path, GQI, {("compio-sqpoll", "spawn", "aws-pinned"): ((B, .7), (N, 1)), ("compio-sqpoll", "spawn", "aws-unpinned"): ((N, 1), (B, .7)),
                             ("monoio-sqpoll", "spawn", "aws-pinned"): both(.7), ("monoio-sqpoll", "wake", "aws-unpinned"): ((W, 1.2), (N, 1))})
    assert m.fate("compio-sqpoll").startswith("one host only") and m.fate("monoio-sqpoll").startswith("trade-off"), m.text


def test_a_knob_in_both_rounds_is_judged_on_round_2(tmp_path):
    m = Made(tmp_path, {**GQI, ("tokio-mimalloc", "spawn"): both(.5), ("monoio-legacy", "spawn"): ((W, 2), (W, 2))}, {("monoio-legacy", "spawn"): both(.8)})
    assert list(m.env) == ["tokio-base", "tokio-all", "monoio-base", "monoio-all"], m.text
    assert "| tokio-mimalloc | round 2 | default |" in m.dec.read_text()


def test_two_values_of_one_setting(tmp_path):
    cells = {("tokio-workers1", "spawn"): both(.8), ("tokio-workers1", "wake"): both(.8), ("tokio-workers2", "spawn"): both(.5)}
    m = Made(tmp_path, cells); assert '"worker_threads":1}' in m.env["tokio-all"] and "lost the tie to tokio-workers1" in m.fate("tokio-workers2"), m.text


def test_a_tie_is_decided_by_the_worst_cell_on_the_worse_host(tmp_path):
    # workers1 has the lowest single ratio; its worst cell on the worse host is .85, that of workers2 is .80
    cells = {("tokio-workers1", "spawn"): both(.40), ("tokio-workers1", "wake"): both(.60, .85), ("tokio-workers2", "spawn"): both(.80, .70), ("tokio-workers2", "wake"): both(.79)}
    m = Made(tmp_path, cells); assert '"worker_threads":2}' in m.env["tokio-all"], m.text
    assert "nterpretation" in m.text and "nterpretation" in m.dec.read_text()


def test_an_exact_tie_is_refused_and_drop_resolves_it(tmp_path):
    cells = {("tokio-workers1", "spawn"): both(.8), ("tokio-workers2", "spawn"): both(.8)}
    Made(tmp_path, cells).refused("tokio-workers1", "tokio-workers2", "--drop")
    m = Made(tmp_path, cells, None, "--drop", "tokio-workers1", "--drop-reason", "made up"); assert '"worker_threads":2}' in m.env["tokio-all"], m.p


def test_no_winner_writes_no_trials_file(tmp_path):
    m = Made(tmp_path); assert m.p.returncode == 0 and "no round 3" in m.p.stdout and not m.out.exists(), m.p
    assert "no round 3" in m.dec.read_text()


THREE = {**GQI, ("tokio-ei1", "wake"): both(.8), ("smol-quickack", "echo64"): both(.8)}


def test_three_winners_give_leave_one_out_lines(tmp_path):
    m = Made(tmp_path, THREE, {("tokio-mimalloc", "spawn"): both(.7)}); assert m.p.returncode == 0, m.p.stderr
    k = lambda **x: "ARL_KNOBS=" + json.dumps({"flavor": "multi_thread", **x}, separators=(",", ":"))
    ei, gqi = {"event_interval": 1}, {"global_queue_interval": 1}
    assert m.lines[:5] == [f"tokio-base|{REL}|tokio-knob|{k()}", f"tokio-all|{MIM}|tokio-knob|{k(**ei, **gqi)}", f"tokio-all-no-tokio-ei1|{MIM}|tokio-knob|{k(**gqi)}",
                           f"tokio-all-no-tokio-gqi1|{MIM}|tokio-knob|{k(**ei)}", f"tokio-all-no-tokio-mimalloc|{REL}|tokio-knob|{k(**ei, **gqi)}"], m.text
    assert m.lines[5:] == [f"smol-base|{REL}|smol|", f"smol-all|{REL}|smol|ARL_SMOL_QUICKACK=1"]
    assert m.links == ["tokio-all|tokio-base"] + [f"tokio-all-no-tokio-{x}|tokio-all" for x in ("ei1", "gqi1", "mimalloc")] + ["smol-all|smol-base"]
    act, nr = v.contrasts(m.text.splitlines()); assert len(act) == 5 and not nr
    for l in m.lines:
        assert l.count("|") == 3; [json.loads(e[10:]) for e in l.split("|")[3].split(";") if e.startswith("ARL_KNOBS=")]
    c = subprocess.run([sys.executable, "scripts/round3_trials.py", "check", str(m.out)], cwd=ROOT, capture_output=True, text=True); assert c.returncode == 0, c.stderr


def test_incompatible_pair_is_refused_and_drop_resolves_it(tmp_path):
    cells = {("tokio-pinned", "spawn"): both(.8), ("tokio-workers2", "spawn"): both(.8)}
    Made(tmp_path, cells).refused("tokio-pinned", "tokio-workers2", "fewer tokio workers", "--drop")
    Made(tmp_path, cells, None, "--drop", "tokio-pinned").refused("--drop-reason")
    Made(tmp_path, cells, None, "--drop", "tokio-ei1", "--drop-reason", "x").refused("tokio-ei1")
    m = Made(tmp_path, cells, None, "--drop", "tokio-pinned", "--drop-reason", "made up\n# contrast: x|y")
    assert m.p.returncode == 0 and "pinned" not in m.env["tokio-all"] and m.links == ["tokio-all|tokio-base"], (m.p, m.text)
    assert "by hand" in m.fate("tokio-pinned") and "made up" in m.fate("tokio-pinned") and "made up" in m.dec.read_text()


@pytest.mark.parametrize("old, new", [("monoio-coop", "monoio-coop-taskrun"), ("monoio-defer", "monoio-defer-taskrun")])
def test_the_same_change_under_two_names_is_judged_on_round_2(tmp_path, old, new):
    # Round 2 says WORSE, so the round-1 name does not go on either
    m = Made(tmp_path, {**GQI, (old, "spawn"): both(.8)}, {(new, "spawn"): ((W, 1.2), (N, 1))}); assert m.p.returncode == 0, m.p.stderr
    assert "monoio-all" not in m.env and m.fate(new).startswith("default") and old in m.fate(new), m.text
    assert new in m.fate(old) and not m.fate(old).startswith("on"), m.text
    dec = m.dec.read_text(); assert f"| {old} | round 2 | same knob as {new} |" in dec and f"| {new} | round 2 | default |" in dec, dec


def test_the_same_change_under_two_names_goes_on_once(tmp_path):
    # Round 2 says BETTER and round 1 WORSE: one setting goes on, under the name of round 2, and has no leave-one-out of its twin
    two = {("monoio-coop-taskrun", "spawn"): both(.8)}
    m = Made(tmp_path, {("monoio-coop", "spawn"): ((W, 1.3), (W, 1.3))}, two); assert list(m.env) == ["monoio-base", "monoio-all"], (m.p, m.text)
    (tmp_path / "b").mkdir(); m = Made(tmp_path / "b", {("monoio-coop", "spawn"): both(.8), ("monoio-nodelayoff", "echo64"): both(.8)}, two)
    assert list(m.env) == ["monoio-base", "monoio-all", "monoio-all-no-monoio-nodelayoff", "monoio-all-no-monoio-coop-taskrun"], (m.p, m.text)
    (tmp_path / "c").mkdir(); m = Made(tmp_path / "c", GQI, two, "--drop", "monoio-coop", "--drop-reason", "made up")       # either name takes it out
    assert "monoio-all" not in m.env and m.fate("monoio-coop-taskrun").startswith("dropped by hand"), (m.p, m.text)


def test_values_from_different_rounds_are_compared_on_the_unpinned_pass(tmp_path):
    # All cells: sqpoll has 3 against 2 of sqpoll1. Unpinned cells only: 1 against 2, so sqpoll1 goes on
    one = {("monoio-sqpoll1", "spawn"): both(.8), ("monoio-sqpoll1", "wake"): both(.8)}
    two = {("monoio-sqpoll", "spawn", "aws-unpinned"): both(.5), ("monoio-sqpoll", "spawn", "aws-pinned"): both(.5), ("monoio-sqpoll", "wake", "aws-pinned"): both(.5)}
    m = Made(tmp_path, one, two); assert '"sqpoll_idle_ms":1}' in m.env["monoio-all"], (m.p, m.text)
    assert m.fate("monoio-sqpoll").startswith("lost the tie to monoio-sqpoll1") and "unpinned pass" in m.fate("monoio-sqpoll") and "round3-registration.md" in m.text, m.text
    # A value that passed in the pinned pass only has no cell that counts
    (tmp_path / "b").mkdir(); m = Made(tmp_path / "b", {("monoio-sqpoll1", "spawn"): both(.8)}, {("monoio-sqpoll", w, "aws-pinned"): both(.5) for w in WLS})
    assert '"sqpoll_idle_ms":1}' in m.env["monoio-all"], (m.p, m.text)


def test_the_tie_rule_between_rounds_uses_the_unpinned_cells(tmp_path):
    # One unpinned cell each. sqpoll is .7 there and .89 in the pinned pass, which does not count against it
    m = Made(tmp_path, {("monoio-sqpoll1", "spawn"): both(.8)}, {("monoio-sqpoll", "spawn", "aws-unpinned"): both(.7), ("monoio-sqpoll", "spawn", "aws-pinned"): both(.89)})
    assert '"sqpoll_idle_ms":0}' in m.env["monoio-all"], (m.p, m.text)


def test_values_from_one_round_still_count_both_passes(tmp_path):
    k = lambda n, x: f'tokio-{n}|{REL}|tokio-knob|ARL_KNOBS={{"z":{x}}}'; base = f"tokio-base|{REL}|tokio-knob|ARL_KNOBS={{}}"
    (tmp_path / "t1").write_text(f"{base}\n{k('y', 9)}\n"); (tmp_path / "t2").write_text(f"{base}\n{k('p', 1)}\n{k('q', 2)}\n")
    two = {("tokio-p", "spawn", "aws-unpinned"): both(.5), ("tokio-q", "spawn", "aws-pinned"): both(.8), ("tokio-q", "wake", "aws-pinned"): both(.8)}
    Made(tmp_path, None, two, t1=str(tmp_path / "t1"), t2=str(tmp_path / "t2"))                      # only for its two reports: check refuses the made-up z
    fates, on = r3.judge(r3.known([tmp_path / "t1", tmp_path / "t2"]), {"round 1": r3.read_report(tmp_path / "r1.md", tmp_path / "t1", "1"), "round 2": r3.read_report(tmp_path / "r2.md", tmp_path / "t2", "2")})
    assert on == ["tokio-q"], fates


def bundles(d, *lines):
    for n, x in (("1", lines), ("2", [f"tokio-z|{REL}|tokio-knob|ARL_KNOBS={{\"z\":1}}"])): (d / f"t{n}").write_text("\n".join([f"tokio-base|{REL}|tokio-knob|ARL_KNOBS={{}}", *x]) + "\n")
    return {"t1": str(d / "t1"), "t2": str(d / "t2")}


def test_settings_that_cannot_be_merged_are_refused(tmp_path):
    on = {("tokio-x", "spawn"): both(.8), ("tokio-y", "spawn"): both(.8)}
    k = lambda b, e: f"|{b}|tokio-knob|ARL_KNOBS={e}"
    Made(tmp_path, on, **bundles(tmp_path, "tokio-x" + k(REL, '{"a":1,"b":1}'), "tokio-y" + k(REL, '{"a":2}'))).refused("tokio-x", "tokio-y", "different values")
    Made(tmp_path, on, **bundles(tmp_path, "tokio-x" + k(MIM, '{"a":1}'), "tokio-y" + k("target/other/bin", "{}"))).refused("tokio-x", "tokio-y", "different binaries")


def test_reports_that_cannot_carry_the_rule_are_refused(tmp_path):
    Made(tmp_path, GQI, kw1={"gone": "; INCOMPLETE RUN, missing: host-1"}).refused("round 1", "INCOMPLETE")
    Made(tmp_path, GQI, kw2={"hosts": 1}).refused("round 2", "two hosts")
    Made(tmp_path, GQI, kw2={"empty": [(1, "aws-unpinned")]}).refused("round 2", "host-1", "aws-unpinned")
    m = Made(tmp_path, GQI); rep = (tmp_path / "r1.md").read_text(); m.out.unlink()
    cut = tmp_path / "cut.md"; cut.write_text("\n".join(rep.splitlines()[:-20]) + "\n")
    p = subprocess.run([sys.executable, ROOT + "/scripts/round3_trials.py", "make", "--round1-report", str(cut), "--round1-trials", T1, "--round2-report", str(tmp_path / "r2.md"),
                        "--round2-trials", T2, "--out", str(m.out)], capture_output=True, text=True)
    assert p.returncode == 2 and "rows" in p.stderr and not m.out.exists(), p


def test_an_existing_trials_file_is_not_overwritten(tmp_path):
    m = Made(tmp_path, GQI); assert m.out.exists()
    n = Made(tmp_path); assert n.p.returncode == 2 and "exists" in n.p.stderr and n.text == m.text


def test_a_report_of_the_verdict_script_is_read(tmp_path):
    # End to end: made-up index files of two hosts through round2_verdict.py, so a change of its table breaks this test
    def index(rnd, trials, labels, gain):
        fs = []
        for h in (0, 1):
            d = tmp_path / rnd / f"host-{h}"; d.mkdir(parents=True); rng = random.Random(h); fs.append(str(d / "index.csv"))
            names = [l.split("|")[0] for l in open(trials) if re.match(r"(tokio|smol)-\w+\|", l)]
            rows = [f"{lb},{t},{w},{i},{10000 * gain.get((t, w), 1) * math.exp(rng.gauss(0, .01)):.0f},c" for lb in labels for t in names for w in WLS for i in range(10)]
            (d / "index.csv").write_text("label,trial,workload,rep,p99_ns,commit\n" + "\n".join(rows) + "\n")
        p = subprocess.run([sys.executable, ROOT + "/scripts/round2_verdict.py", *fs, "--trials", trials, "--out", str(tmp_path / rnd)], capture_output=True, text=True)
        assert p.returncode == 0, p.stderr; return str(tmp_path / rnd / "VERDICTS.md")
    cut = tmp_path / "t1"; cut.write_text("".join(l for l in open(T1) if re.match(r"tokio-(base|ei1|gqi1|nodelayoff)\|", l)))
    a = index("one", str(cut), ["aws-unpinned"], {("tokio-gqi1", "wake"): .7, ("tokio-ei1", "spawn"): .7, ("tokio-ei1", "echo64"): 1.4})
    b = index("two", T2, ["aws-pinned", "aws-unpinned"], {("smol-mimalloc", "spawn"): .7})
    known = r3.known([str(cut), T2]); fates, _ = r3.judge(known, {"round 1": r3.read_report(a, str(cut), "round 1"), "round 2": r3.read_report(b, T2, "round 2")})
    assert {k: f.word for k, f in fates.items() if f.word != "default"} == {"tokio-gqi1": "on", "tokio-ei1": "trade-off", "smol-mimalloc": "on"}


GOOD = f"""tokio-base|{REL}|tokio-knob|ARL_KNOBS={{"flavor":"multi_thread"}}
tokio-all|{MIM}|tokio-knob|ARL_KNOBS={{"flavor":"multi_thread","event_interval":1}}
# contrast: tokio-all|tokio-base
"""


@pytest.mark.parametrize("old, new, why", [
    ("", "", None),
    ("# contrast: tokio-all|tokio-base", "# contrast: tokio-all|tokio-nope", "tokio-nope"),
    ("# contrast: tokio-all|tokio-base\n", "", "no '# contrast"),
    ("# contrast", f"tokio-all|{REL}|tokio-knob|\n# contrast", "twice"),
    (MIM, "target/debug/async-runtime-latency", "binary"),
    ('"event_interval":1}', '"event_interval":1', "JSON"),
    ("tokio-all|" + MIM, "tokio-all", "4 fields"),
    ('"event_interval":1', '"event_interval":3', "event_interval"),
    ('"event_interval":1', '"worker_threads":2,"pinned":true', "tokio-pinned"),
    ('{"flavor":"multi_thread"}', '{}', "tokio-base"),
    ("tokio-base|" + REL, "tokio-other|" + REL, "-base")])
def test_check(tmp_path, old, new, why):
    f = tmp_path / "trials"; f.write_text(GOOD.replace(old, new, 1) if old else GOOD)
    p = subprocess.run([sys.executable, "scripts/round3_trials.py", "check", str(f)], cwd=ROOT, capture_output=True, text=True)
    assert (p.returncode == 0) == (why is None) and "Traceback" not in p.stderr, p
    if why: assert why in p.stderr, p.stderr


def test_the_committed_list_of_pairs_names_real_trials():
    k = r3.known([T1, T2]); pairs = r3.incompatible(k); assert pairs
    assert ("tokio-pinned", "tokio-workers2") in {p[:2] for p in pairs}

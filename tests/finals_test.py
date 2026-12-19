"""configs/screening-next/finals.md: the final setup of each runtime, one "stops and keeps" line, written by
`finetune_trials.py write-final` from a scored screening-next report and looked up first by make-comparison (plan step 4, A6, A7).
Every number here is made up."""
import os, re, shutil, sys
import pytest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from finetune_trials_test import Cmp, R, BODY_AA, CON_AA, BODY_CMP, ROOT, ft, STOP  # noqa: E402

RUN = "art2-rnext-1797700000-4242"
WL = ("spawn", "wake", "timer1ms", "echo64")


def shown(x, h, w):
    """The ratio cell: a float is printed to 3 digits; a str is used as written; a dict is (host, workload) -> either."""
    v = x.get((h, w), x.get(w)) if isinstance(x, dict) else x
    return v if isinstance(v, str) else f"{v:.3f} [0.5, 1.5]"


def report(tmp, scores, worse=(), hosts=("host-0", "host-1"), verdicts=None, labels=("aws-glommio-r4",), drop=(), alt=None):
    """A VERDICTS.md as round2_verdict.py prints it for two hosts: scores {trial: ratio in every cell}; worse: {(trial, workload)} that are WORSE on every host.
    verdicts overrides the word, labels are the pass labels, drop is {(trial, workload)} or {(trial, host, workload)} rows left out.
    alt is the scores of every label after the first, so a second pass can disagree."""
    verdicts = verdicts or {}
    t = "# Next verdicts per host: 2 hosts, exploratory\n"
    for h in hosts:
        t += f"\n## {h}\n\nMetric p99 per run.\n\n| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |\n|---|---|---|---|---|---|---|---|---|\n"
        for i, label in enumerate(labels):
            use = alt if i and alt is not None else scores
            for tr, x in use.items():
                for w in WL:
                    if (tr, w) in drop or (tr, h, w) in drop: continue
                    verd = verdicts.get((tr, h, w), verdicts.get((tr, w), "WORSE" if (tr, w) in worse else "BETTER"))
                    t += f"| {label} | {tr} | glommio-base | {w} | 30/30 | {shown(x, h, w)} | 0.0100 | 0.0300 (3) | {verd} |\n"
    p = tmp / "VERDICTS.md"; p.write_text(t); return p


def index_csv(rep, p99):
    """index.csv beside VERDICTS.md: p99 {(trial, host, workload): ns}, including the base, so the score can be the unrounded ratio."""
    lines = ["host,label,trial,workload,p99_ns"]
    for (tr, h, w), x in sorted(p99.items()): lines.append(f"{h},aws-glommio-r4,{tr},{w},{x}")
    (rep.parent / "index.csv").write_text("\n".join(lines) + "\n")


def refused(tmp, capsys, fn):
    with pytest.raises(SystemExit) as e: fn()
    err = capsys.readouterr().err
    assert e.value.code == 2 and err.strip(), err
    assert not (tmp / "configs" / "screening-next" / "finals.md").exists()
    return err


def write(tmp, rt, rep, finals, trials="glommio-r4.trials", run=RUN):
    ft.main(["write-final", "--runtime", rt, *(["--report", str(rep), "--trials", str(tmp / "configs" / "screening-next" / trials), "--run-id", run] if rep else []), "--finals", str(finals)])


class F(Cmp):
    def __init__(self, tmp, capsys, stops=("uring",), **kw):
        super().__init__(tmp, capsys, stops=stops, **kw)
        shutil.copytree(os.path.join(ROOT, "configs", "screening-next"), self.cfg / "screening-next")
        self.finals = self.cfg / "screening-next" / "finals.md"; self.finals.unlink(missing_ok=True)      # every test writes its own lines
    def glommio(self, **sc):
        write(self.d, "glommio", report(self.d, sc or {"glommio-pin3-spin10": .86, "glommio-pin3-spin7": .9, "glommio-pin3-spin18": .88}), self.finals)


def test_make_comparison_takes_glommios_and_the_raw_rings_finals_from_the_finals_file(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=()); c.glommio(); write(tmp_path, "uring", None, c.finals); c.go()
    assert c.code == 0, c.err
    gl = 'glommio-final|target/release/async-runtime-latency|glommio-knob|ARL_KNOBS={"pin_core":3,"spin_before_park_us":10}'    # spin is dropped unpinned, so both knobs
    assert gl in c.body and c.body.index(gl) == c.body.index(BODY_CMP[3]) + 1
    assert any(l.startswith("uring-base|") for l in c.body) and not any(l.startswith("uring-final") for l in c.body)
    assert "# contrast: glommio-final|glommio-base" in c.body and "# contrast: compio-final|glommio-final" in c.body
    assert "- glommio: screening-next/finals.md: glommio-pin3-spin10" in c.dec.read_text() and "- uring: screening-next/finals.md: its defaults" in c.dec.read_text()
    assert "- finals: sha256 " in c.dec.read_text() and "- trials of glommio-pin3-spin10: sha256 " in c.dec.read_text()      # the new files are hashed into decisions.md
    ft.main(["check", "comparison", str(c.out)])


def test_the_a7_twins_and_aa_trials_are_still_there(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=()); c.glommio(); write(tmp_path, "uring", None, c.finals); c.go()
    assert c.code == 0, c.err
    assert c.aa_body == BODY_AA + CON_AA
    assert [l for l in c.body if l.startswith(("compio-aa|", "smol-aa|"))] == [BODY_CMP[2], BODY_CMP[8]]
    assert not any("-aa|" in l and l.startswith("# contrast") for l in c.text.splitlines())


def test_the_uring_line_is_fixed_text_that_cites_a7(tmp_path, capsys):
    c = F(tmp_path, capsys); write(tmp_path, "uring", None, c.finals)
    t = c.finals.read_text(); assert "- uring: raw io_uring is the untuned floor (A7, Ahmed 2026-12-18), so uring stops and keeps its defaults" in t.splitlines()


def test_a_runtime_with_no_finals_line_falls_back_as_before(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=("glommio", "uring")); write(tmp_path, "uring", None, c.finals); c.go()    # a finals file with only uring: everything else as before
    assert c.code == 0, c.err
    assert c.body[:len(BODY_CMP)] == BODY_CMP and "round4/decisions.md: smol-all" in c.dec.read_text()
    assert not any(l.startswith("tokio-final") for l in c.body)      # tokio ends at its defaults: no final line


def test_a_runtime_with_no_line_anywhere_is_still_refused(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=()); write(tmp_path, "uring", None, c.finals); c.go()
    assert c.code == 2 and "glommio" in c.err and "no defaults are assumed" in c.err and not c.out.exists()


def test_the_finals_file_is_looked_up_first(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=("glommio", "uring")); c.finals.write_text("- smol: smol defaults, so smol stops and keeps its defaults\n"); c.go()
    assert c.code == 0, c.err
    assert not any(l.startswith("smol-final") for l in c.body) and "- smol: screening-next/finals.md: its defaults" in c.dec.read_text()


def test_a_finals_line_that_names_a_trial_no_file_has_is_refused(tmp_path, capsys):
    c = F(tmp_path, capsys, stops=("glommio", "uring")); c.finals.write_text("- glommio: so glommio stops and keeps glommio-nowhere\n"); c.go()
    assert c.code == 2 and "glommio-nowhere" in c.err and not c.out.exists()


def test_write_final_takes_the_best_score_and_the_line_names_the_run_and_the_files_read(tmp_path, capsys):
    c = F(tmp_path, capsys); c.glommio()
    line = [l for l in c.finals.read_text().splitlines() if l.startswith("- glommio:")]
    assert len(line) == 1 and "glommio stops and keeps glommio-pin3-spin10" in line[0] and RUN in line[0] and "score 0.860" in line[0]
    assert "ratios: rounded" in line[0]      # no index.csv beside the report, so the three-digit ratios are what was scored
    assert len(re.findall(r"sha256 [0-9a-f]{64}", line[0])) == 2      # the report and the trials file


def test_a_tie_takes_fewer_settings_then_the_name(tmp_path, capsys):
    c = F(tmp_path, capsys); c.glommio(**{"glommio-pin3-spin7": .86, "glommio-pin3-spin10": .86, "glommio-pin3-spin18": .86})
    assert "keeps glommio-pin3-spin10" in c.finals.read_text()


def test_the_defaults_win_when_nothing_scores_below_1(tmp_path, capsys):
    c = F(tmp_path, capsys); c.glommio(**{"glommio-pin3-spin10": 1.1, "glommio-pin3-spin7": 1.2, "glommio-pin3-spin18": 1.0})
    assert "glommio stops and keeps its defaults" in c.finals.read_text()


def test_a_trial_that_is_worse_in_a_cell_on_every_host_cannot_be_picked(tmp_path, capsys):
    c = F(tmp_path, capsys)
    write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin10": .5, "glommio-pin3-spin7": .9, "glommio-pin3-spin18": .95}, worse={("glommio-pin3-spin10", "wake")}), c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text()


def test_write_final_replaces_only_its_runtimes_line_and_never_by_hand_typing(tmp_path, capsys):
    c = F(tmp_path, capsys); write(tmp_path, "uring", None, c.finals); c.glommio(); before = c.finals.read_text()
    c.glommio(**{"glommio-pin3-spin10": .95, "glommio-pin3-spin7": .9, "glommio-pin3-spin18": .99}); after = c.finals.read_text()
    assert after.count("- glommio:") == 1 and "keeps glommio-pin3-spin7" in after and [l for l in before.splitlines() if l.startswith("- uring")] == [l for l in after.splitlines() if l.startswith("- uring")]


@pytest.mark.parametrize("rt, run, rep", [("glommio", RUN, False), ("glommio", "art2-x-1-1", True), ("nobody", RUN, True), ("tokio", RUN, True)])
def test_write_final_refuses_without_a_report_a_bad_run_id_an_unknown_runtime_or_a_report_without_the_runtime(tmp_path, capsys, rt, run, rep):
    c = F(tmp_path, capsys); r = report(tmp_path, {"glommio-pin3-spin10": .8}) if rep else None
    with pytest.raises(SystemExit) as e: write(tmp_path, rt, r, c.finals, run=run)
    assert e.value.code == 2 and not c.finals.exists()


def test_make_comparison_accepts_spin7_which_only_the_screening_next_trials_have_tested(tmp_path, capsys):
    # spin 7 is not in rounds 1 or 2; it is only in configs/screening-next/glommio-r4.trials. The comparison has to take it.
    c = F(tmp_path, capsys, stops=())
    c.glommio(**{"glommio-pin3-spin7": .5, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .9})
    write(tmp_path, "uring", None, c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text()
    c.go()
    assert c.code == 0, c.err
    gl = 'glommio-final|target/release/async-runtime-latency|glommio-knob|ARL_KNOBS={"pin_core":3,"spin_before_park_us":7}'
    assert gl in c.body and "12 trials, 24 contrasts" in c.said
    ft.main(["check", "comparison", str(c.out)])


def test_a_comma_verdict_keeps_the_trial(tmp_path, capsys):
    c = F(tmp_path, capsys)
    write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin7": .5, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .9},
                                      verdicts={("glommio-pin3-spin7", "host-1", "spawn"): "SIGNIFICANT, BELOW MARGIN"}), c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text()


def test_a_missing_cell_is_refused(tmp_path, capsys):
    c = F(tmp_path, capsys)
    err = refused(tmp_path, capsys, lambda: write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin7": .5, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .95},
                                                                              drop={("glommio-pin3-spin7", "wake")}), c.finals))
    assert "missing" in err and "glommio-pin3-spin7" in err


@pytest.mark.parametrize("bad", [0.0, "1.2.3"])
def test_a_ratio_that_is_not_finite_and_above_0_is_refused(tmp_path, capsys, bad):
    c = F(tmp_path, capsys)
    scores = {"glommio-pin3-spin7": bad, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .9}
    err = refused(tmp_path, capsys, lambda: write(tmp_path, "glommio", report(tmp_path, scores), c.finals))
    assert "above 0" in err


def test_a_report_with_no_numeric_cell_is_refused_and_not_called_the_defaults(tmp_path, capsys):
    c = F(tmp_path, capsys)
    err = refused(tmp_path, capsys, lambda: write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin7": "n/a", "glommio-pin3-spin10": "n/a", "glommio-pin3-spin18": "n/a"}), c.finals))
    assert "not numeric" in err and "its defaults" not in err


def test_worst_host_and_the_geometric_mean_pick_the_trial_the_other_two_rules_would_not(tmp_path, capsys):
    # Four cells differ, and the hosts differ. Worst-host geometric mean: spin7 (0.561).
    # The best host instead of the worst: spin18 (0.077). An arithmetic mean instead of a geometric one: spin10 (0.653 vs spin7's 0.773).
    cells = {
        "glommio-pin3-spin7": {("host-0", "spawn"): .50, ("host-0", "wake"): .55, ("host-0", "timer1ms"): .58, ("host-0", "echo64"): .62,
                               ("host-1", "spawn"): .12, ("host-1", "wake"): .22, ("host-1", "timer1ms"): .35, ("host-1", "echo64"): 2.40},
        "glommio-pin3-spin10": {("host-0", "spawn"): .61, ("host-0", "wake"): .63, ("host-0", "timer1ms"): .66, ("host-0", "echo64"): .68,
                                ("host-1", "spawn"): .60, ("host-1", "wake"): .64, ("host-1", "timer1ms"): .67, ("host-1", "echo64"): .70},
        "glommio-pin3-spin18": {("host-0", "spawn"): .05, ("host-0", "wake"): .07, ("host-0", "timer1ms"): .09, ("host-0", "echo64"): .11,
                                ("host-1", "spawn"): .91, ("host-1", "wake"): .93, ("host-1", "timer1ms"): .96, ("host-1", "echo64"): .99},
    }
    c = F(tmp_path, capsys); write(tmp_path, "glommio", report(tmp_path, cells), c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text() and "score 0.561" in c.finals.read_text()


def test_the_real_glommio_round4_report_picks_spin7_at_0_867(tmp_path, capsys):
    c = F(tmp_path, capsys)
    rep = os.path.join(ROOT, "tests", "fixtures", "glommio-r4", "VERDICTS.md")
    write(tmp_path, "glommio", rep, c.finals, run="art2-rnext-1797644667-51565")
    line = c.finals.read_text()
    assert "keeps glommio-pin3-spin7" in line and "score 0.867" in line and "ratios: rounded" in line


def test_index_csv_beside_the_report_scores_the_raw_p99s(tmp_path, capsys):
    # The printed ratios say spin10 (0.500) beats spin7 (0.900). The raw p99s say the opposite, 100/1000 against 800/1000.
    c = F(tmp_path, capsys)
    rep = report(tmp_path, {"glommio-pin3-spin10": .5, "glommio-pin3-spin7": .9, "glommio-pin3-spin18": .9})
    p99 = {}
    for h in ("host-0", "host-1"):
        for w in WL:
            p99["glommio-base", h, w] = 1000
            p99["glommio-pin3-spin7", h, w] = 100
            p99["glommio-pin3-spin10", h, w] = 800
            p99["glommio-pin3-spin18", h, w] = 800
    index_csv(rep, p99)
    write(tmp_path, "glommio", rep, c.finals)
    line = c.finals.read_text()
    assert "keeps glommio-pin3-spin7" in line and "score 0.100" in line and "ratios: rounded" not in line


def test_another_runtimes_pass_is_ignored_and_two_passes_of_this_runtime_are_refused(tmp_path, capsys):
    c = F(tmp_path, capsys)
    # aws-tokio-r3 reuses the trial names with the scores swapped. It is not glommio's pass, so spin7 still wins.
    write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin7": .5, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .95}, labels=("aws-glommio-r4", "aws-tokio-r3"),
                                      alt={"glommio-pin3-spin7": .9, "glommio-pin3-spin10": .5, "glommio-pin3-spin18": .95}), c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text()
    c.finals.unlink()
    err = refused(tmp_path, capsys, lambda: write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin7": .5, "glommio-pin3-spin10": .9, "glommio-pin3-spin18": .95},
                                                                              labels=("aws-glommio-r4", "aws-glommio-r3")), c.finals))
    assert "two passes" in err

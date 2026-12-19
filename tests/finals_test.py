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


def report(tmp, scores, worse=(), hosts=("host-0", "host-1")):
    """A VERDICTS.md as round2_verdict.py prints it for two hosts: scores {trial: ratio in every cell}; worse: {(trial, workload)} that are WORSE on every host."""
    t = "# Next verdicts per host: 2 hosts, exploratory\n"
    for h in hosts:
        t += f"\n## {h}\n\nMetric p99 per run.\n\n| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |\n|---|---|---|---|---|---|---|---|---|\n"
        for tr, x in scores.items():
            for w in WL: t += f"| aws-glommio-r4 | {tr} | glommio-base | {w} | 30/30 | {x:.3f} [0.5, 1.5] | 0.0100 | 0.0300 (3) | {'WORSE' if (tr, w) in worse else 'BETTER'} |\n"
    p = tmp / "VERDICTS.md"; p.write_text(t); return p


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
    assert len(re.findall(r"sha256 [0-9a-f]{64}", line[0])) == 2      # the report and the trials file


def test_a_tie_takes_fewer_settings_then_the_name(tmp_path, capsys):
    c = F(tmp_path, capsys); c.glommio(**{"glommio-pin3-spin7": .86, "glommio-pin3-spin10": .86, "glommio-pin3-spin18": .86})
    assert "keeps glommio-pin3-spin10" in c.finals.read_text()


def test_the_defaults_win_when_nothing_scores_below_1(tmp_path, capsys):
    c = F(tmp_path, capsys); c.glommio(**{"glommio-pin3-spin10": 1.1, "glommio-pin3-spin7": 1.2, "glommio-pin3-spin18": 1.0})
    assert "glommio stops and keeps its defaults" in c.finals.read_text()


def test_a_trial_that_is_worse_in_a_cell_on_every_host_cannot_be_picked(tmp_path, capsys):
    c = F(tmp_path, capsys)
    write(tmp_path, "glommio", report(tmp_path, {"glommio-pin3-spin10": .5, "glommio-pin3-spin7": .9}, worse={("glommio-pin3-spin10", "wake")}), c.finals)
    assert "keeps glommio-pin3-spin7" in c.finals.read_text()


def test_write_final_replaces_only_its_runtimes_line_and_never_by_hand_typing(tmp_path, capsys):
    c = F(tmp_path, capsys); write(tmp_path, "uring", None, c.finals); c.glommio(); before = c.finals.read_text()
    c.glommio(**{"glommio-pin3-spin10": .95, "glommio-pin3-spin7": .9}); after = c.finals.read_text()
    assert after.count("- glommio:") == 1 and "keeps glommio-pin3-spin7" in after and [l for l in before.splitlines() if l.startswith("- uring")] == [l for l in after.splitlines() if l.startswith("- uring")]


@pytest.mark.parametrize("rt, run, rep", [("glommio", RUN, False), ("glommio", "art2-x-1-1", True), ("nobody", RUN, True), ("tokio", RUN, True)])
def test_write_final_refuses_without_a_report_a_bad_run_id_an_unknown_runtime_or_a_report_without_the_runtime(tmp_path, capsys, rt, run, rep):
    c = F(tmp_path, capsys); r = report(tmp_path, {"glommio-pin3-spin10": .8}) if rep else None
    with pytest.raises(SystemExit) as e: write(tmp_path, rt, r, c.finals, run=run)
    assert e.value.code == 2 and not c.finals.exists()

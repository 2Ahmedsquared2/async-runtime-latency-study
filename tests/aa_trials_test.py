"""configs/screening-next/aa.trials: every -aa is its -base under a second name, and the verdict script scores each pair, none as 'against itself'."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import SCRIPT, cli, rows, write, v

TF = os.path.join(os.path.dirname(SCRIPT), "..", "configs", "screening-next", "aa.trials")


def test_aa_twins_have_the_settings_of_their_base_and_are_scored(tmp_path):
    by = {f[0]: f[1:] for f in (l.strip().split("|") for l in open(TF) if l.strip() and not l.startswith("#"))}
    rts = {n[:-5] for n in by if n.endswith("-base")}
    assert len(rts) == 5 and set(by) == {r + s for r in rts for s in ("-base", "-aa")}
    for r in rts: assert by[r + "-aa"] == by[r + "-base"], r
    f = write(str(tmp_path), "i.csv", [x[:3] + [by[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in by])])
    o = cli([f], TF)
    assert o.returncode == 0, o.stderr
    # The pairing itself: the file's contrasts are exactly each twin against its own base, and the table has that row for each.
    assert sorted(v.explicit(open(TF).read().splitlines())) == sorted((r + "-aa", r + "-base") for r in rts)
    for r in rts: assert f"| L | {r}-aa | {r}-base |" in o.stdout, r

"""Amendment A7 (docs/round3-registration.md), how the comparison is read: a noise floor from the same-run A/A twins, ties, and a
"hosts disagree" case across the hosts. The columns come only with --a7; without it the report is the frozen one."""
import os, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import H, SCRIPT, runs, write

# The twins are noisy (spread NOISY) and their bases are not, so the A/A ratio is near 1.000 and the twin's spread sets the floor.
NOISY = 0.5
TRIALS = """compio-base|b|compio|
compio-final|b|compio|X=1
compio-aa|b|compio|
smol-base|b|smol|
smol-aa|b|smol|
monoio-base|b|monoio|
# contrast: compio-final|compio-base
# contrast: compio-final|smol-base
# contrast: compio-base|smol-base
"""
AA_TRIALS = """compio-base|b|compio|
compio-aa|b|compio|
smol-base|b|smol|
smol-aa|b|smol|
# contrast: compio-aa|compio-base
# contrast: smol-aa|smol-base
"""


def csv_rows(final, compio_aa=1.0, noise=NOISY):
    """final: multiplier of compio-final against compio-base on this host. compio_aa: multiplier of the compio twin."""
    out = []
    spec = [("compio-base", 1.0, 0.01), ("compio-aa", compio_aa, noise), ("smol-base", 1.0, 0.01), ("smol-aa", 1.0, noise),
            ("compio-final", final, 0.01), ("monoio-base", 1.0, 0.01)]
    for t, m, j in spec:
        xs = runs(m, 10, j)
        if t.endswith("-aa"): xs = xs[::-1]
        out += [["v1", "L", t, "r", "spawn", i, "", 1, x, 1, 1, "h", "c", "f"] for i, x in enumerate(xs)]
    return out


def run(tmp, finals, trials=TRIALS, compio_aa=(1.0, 1.0, 1.0), extra=("--a7",), name="main"):
    fs = []
    for i, m in enumerate(finals):
        d = os.path.join(tmp, name, f"host-{i}"); os.makedirs(d, exist_ok=True)
        fs.append(write(d, "index.csv", csv_rows(m, compio_aa[i])))
    tf = os.path.join(tmp, name + ".trials"); open(tf, "w").write(trials)
    return subprocess.run([sys.executable, SCRIPT, *fs, "--trials", tf, "--workloads", "spawn", *extra], capture_output=True, text=True, cwd=tempfile.gettempdir())


def row(out, knob, base, host):
    """The cells of the table row of one pair on one host."""
    part = out.split(f"## host-{host}")[1].split("\n## host-")[0]
    hit = [l for l in part.splitlines() if l.startswith(f"| L | {knob} | {base} |")]
    assert len(hit) == 1, (knob, base, host, part)
    return [c.strip() for c in hit[0].strip("|").split("|")]


def test_a_difference_inside_the_floor_is_a_tie_and_no_win(tmp_path):
    o = run(str(tmp_path), (0.8, 0.8, 0.8)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-5] == "BETTER", c                       # the frozen verdict still says BETTER, on its own terms
        assert float(c[-4]) > 1.25, c                     # the floor from the compio twin is wider than the 1.25 gap
        assert c[-3] == "no" and c[-2] == "tie" and c[-1] == "tie", c


def test_a_difference_beyond_the_floor_on_all_hosts_is_ranked(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 0.3)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-5] == "BETTER" and c[-3] == "yes" and c[-2] == "-" and c[-1] == "ranked BETTER", c


def test_three_hosts_where_one_disagrees(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 1.0)); assert o.returncode == 0, o.stderr
    for h in range(3):
        c = row(o.stdout, "compio-final", "compio-base", h)
        assert c[-1] == "hosts disagree", c
    # host-2 shows the pair as no difference and not as a win
    assert row(o.stdout, "compio-final", "compio-base", 2)[-3] == "no"


def test_hosts_that_are_neither_all_tied_nor_all_ranked_are_not_separated(tmp_path):
    o = run(str(tmp_path), (0.3, 1.0, 1.0)); assert o.returncode == 0, o.stderr
    assert row(o.stdout, "compio-final", "compio-base", 0)[-1] == "not separated"


def test_a_pair_across_groups_uses_the_larger_floor(tmp_path):
    # the smol twin is far noisier than the compio twin's: a pair of compio and smol is held to the larger of the two floors
    o = run(str(tmp_path), (0.8, 0.8, 0.8)); assert o.returncode == 0, o.stderr
    one = float(row(o.stdout, "compio-final", "compio-base", 0)[-4]); across = float(row(o.stdout, "compio-final", "smol-base", 0)[-4])
    assert across >= one, (across, one)


def test_the_aa_rows_themselves(tmp_path):
    o = run(str(tmp_path), (1.0, 1.0, 1.0), trials=AA_TRIALS, name="aa"); assert o.returncode == 0, o.stderr
    for h in range(3):
        for rt in ("compio", "smol"):
            c = row(o.stdout, f"{rt}-aa", f"{rt}-base", h)
            assert c[-2] == "A/A stable" and float(c[-4]) >= 1.0 and c[-3] == "-", c


def test_a_failed_aa_ranks_nothing_on_that_host(tmp_path):
    o = run(str(tmp_path), (0.3, 0.3, 0.3), compio_aa=(1.0, 1.0, 3.0)); assert o.returncode == 0, o.stderr
    # that twin (3.0 times its base, spread 0.5) is not stable on host-2: pairs of the compio group rank nothing there, and so nowhere
    assert row(o.stdout, "compio-final", "compio-base", 2)[-2] == "no rank", o.stdout
    assert row(o.stdout, "compio-final", "compio-base", 0)[-1] == "no rank"
    a = run(str(tmp_path), (1.0, 1.0, 1.0), trials=AA_TRIALS, compio_aa=(1.0, 1.0, 3.0), name="aa")
    assert row(a.stdout, "compio-aa", "compio-base", 2)[-2] == "A/A failed", a.stdout
    assert row(a.stdout, "compio-aa", "compio-base", 0)[-2] == "A/A stable"


def test_a_missing_twin_gives_no_floor_and_no_rank(tmp_path):
    t = "\n".join(l for l in TRIALS.splitlines() if "-aa" not in l) + "\n"
    d = os.path.join(str(tmp_path), "m", "host-0"); os.makedirs(d)
    f = write(d, "index.csv", [r for r in csv_rows(0.3) if not r[2].endswith("-aa")]); open(str(tmp_path) + "/t", "w").write(t)
    o = subprocess.run([sys.executable, SCRIPT, f, "--trials", str(tmp_path) + "/t", "--workloads", "spawn", "--a7"], capture_output=True, text=True)
    assert o.returncode == 0, o.stderr
    line = [l for l in o.stdout.splitlines() if l.startswith("| L | compio-final | compio-base |")][0]
    assert line.split("|")[-3].strip() == "no rank", line


def test_without_the_flag_the_report_is_the_frozen_one(tmp_path):
    a = run(str(tmp_path), (0.8, 0.8, 0.8), extra=()); b = run(str(tmp_path), (0.8, 0.8, 0.8))
    assert a.returncode == 0 and "floor" not in a.stdout and "hosts disagree" not in a.stdout
    assert all(l.count("|") == 10 for l in a.stdout.splitlines() if l.startswith("| L |")), a.stdout
    assert b.stdout.count("floor") > 0

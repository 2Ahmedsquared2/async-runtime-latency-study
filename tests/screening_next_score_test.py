"""scripts/screening_next_score.py: a collected ROUND=next run (host-<i>/phase1.tgz) is scored per pass label, each label with its own
trials file and workloads from the passes file: the verdicts (round2_verdict.py) and the p50, p99, p99.9 and mean table (screening_next_summary.py).
Also round2_verdict.py --only-labels, which keeps the other labels' rows out of one label's table."""
import io, json, os, shutil, subprocess, sys, tarfile, csv
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import H, runs, write, SCRIPT as VERDICT

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCORE = os.path.join(ROOT, "scripts", "screening_next_score.py")
CFG = os.path.join(ROOT, "configs", "screening-next")
WLS = "spawn wake timer1ms echo64".split()
PASSES = ("aws-glommio-r2|configs/screening-next/glommio-r2.trials|spawn wake timer1ms echo64|TRIAL_GRACE_S=15\n"
          "aws-aa|configs/screening-next/aa.trials|spawn wake timer1ms echo64|\n")
# trial -> p99 multiplier against its own base: pin3 is 30% faster, every -aa and the other glommio trials are the base
MULT = {"glommio-pin3": 0.7}


def trials(name):
    return [l.split("|")[0] for l in open(os.path.join(CFG, name)) if l.strip() and not l.startswith("#")]


def index_rows(host):
    out = []
    for label, tf in (("aws-glommio-r2", "glommio-r2.trials"), ("aws-aa", "aa.trials")):
        for t in trials(tf):
            for w in WLS:
                for r, x in enumerate(runs(MULT.get(t, 1.0) * (1 + 0.01 * host), 6), 1):
                    out.append(["screening-next", label, t, t.split("-")[0] + "-knob", w, r, "", 1, x, 1, 200000, "h", "c", f"x/{label}/{t}/{w}/rep{r}.json"])
    return out


def make_run(d, hosts=2):
    """<d>/host-<i>/phase1.tgz as `round2_launch.sh collect` leaves it, one results/screening-next/index.csv inside."""
    for h in range(hosts):
        hd = os.path.join(d, f"host-{h}"); os.makedirs(hd)
        f = write(hd, "index.csv", index_rows(h), H)
        with tarfile.open(os.path.join(hd, "phase1.tgz"), "w:gz") as t:
            t.add(f, arcname="results/screening-next/index.csv")
        os.remove(f)
    open(os.path.join(d, "hosts_launched"), "w").write(str(hosts))


def make_root(d):
    """A repository root with the passes file and its trials files (the committed ones)."""
    c = os.path.join(d, "configs", "screening-next"); os.makedirs(c)
    open(os.path.join(c, "passes"), "w").write(PASSES)
    for n in ("glommio-r2.trials", "aa.trials"): shutil.copy(os.path.join(CFG, n), c)
    return os.path.join(c, "passes")


def score(run, passes, out):
    return subprocess.run([sys.executable, SCORE, run, "--passes", passes, "--out", out], capture_output=True, text=True)


def test_each_pass_label_is_scored_with_its_own_trials_file(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run)
    o = score(run, make_root(str(tmp_path / "root")), out)
    assert o.returncode == 0, o.stderr
    aa, gl = (open(f"{out}/{n}/VERDICTS.md").read() for n in ("aws-aa", "aws-glommio-r2"))
    # A/A: the five twins against their bases on both hosts, in the one label's table and in no other
    for r in ("tokio", "compio", "smol", "glommio", "monoio"): assert aa.count(f"| aws-aa | {r}-aa | {r}-base |") == 2 * len(WLS), r
    assert "aws-glommio-r2" not in aa and "BETTER" not in aa and "WORSE" not in aa
    # glommio round 2: the four contrasts of the trials file, 2 hosts x 4 workloads each; pin3 is clearly better, the base twins are not
    for t in ("pin3", "spin10", "pin3-spin10", "preempt10s"): assert gl.count(f"| aws-glommio-r2 | glommio-{t} | glommio-base |") == 2 * len(WLS), t
    assert "aws-aa" not in gl and gl.count("| glommio-pin3 | glommio-base | echo64 |") == 2
    assert "BETTER" in gl.split("glommio-pin3 | glommio-base | echo64")[1].splitlines()[0]
    assert "## host-0" in gl and "## host-1" in gl and "no combined verdict" in gl.lower()


def test_summary_has_both_labels_per_host(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run)
    assert score(run, make_root(str(tmp_path / "root")), out).returncode == 0
    s = open(f"{out}/SUMMARY.md").read()
    for h in ("index-host0.csv", "index-host1.csv"):
        assert f"| aws-glommio-r2 | {h} | glommio-knob | glommio-pin3 | echo64 | 6 |" in s, h
        assert f"| aws-aa | {h} | glommio-knob | glommio-aa | echo64 | 6 |" in s, h
    assert "| aws-aa | index-host0.csv | tokio-knob | tokio-aa | wake | 6 |" in s


def test_scoring_twice_gives_the_same_files(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run); p = make_root(str(tmp_path / "root"))
    assert score(run, p, out).returncode == 0
    a = {n: open(os.path.join(out, n)).read() for n in ("SUMMARY.md", "aws-aa/VERDICTS.md")}
    assert score(run, p, out).returncode == 0
    assert a == {n: open(os.path.join(out, n)).read() for n in a}


def test_a_pass_with_no_rows_is_named_and_the_rest_is_still_scored(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run); p = make_root(str(tmp_path / "root"))
    open(p, "a").write("aws-never-ran|configs/screening-next/aa.trials|spawn|\n")
    o = score(run, p, out)
    assert o.returncode == 0 and "aws-never-ran" in o.stderr and os.path.exists(f"{out}/aws-aa/VERDICTS.md")


def test_a_trials_file_that_is_missing_stops_before_scoring(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run); p = make_root(str(tmp_path / "root"))
    open(p, "a").write("aws-x|configs/screening-next/none.trials|spawn|\n")
    o = score(run, p, out)
    assert o.returncode != 0 and "none.trials" in o.stderr and not os.path.exists(out)


def test_only_labels_keeps_other_labels_out_and_the_numbers_the_same(tmp_path):
    from round2_verdict_test import rows
    tf = str(tmp_path / "t.trials"); open(tf, "w").write("a-base|b|r|\nx|b|r|\n")
    f = write(str(tmp_path), "i.csv", rows("L1") + rows("L2"))
    both = subprocess.run([sys.executable, VERDICT, f, "--trials", tf, "--workloads", "spawn"], capture_output=True, text=True).stdout
    one = subprocess.run([sys.executable, VERDICT, f, "--trials", tf, "--workloads", "spawn", "--only-labels", "L1"], capture_output=True, text=True).stdout
    assert "| L2 |" in both and "| L2 |" not in one
    assert [l for l in both.splitlines() if l.startswith("| L1 |")] == [l for l in one.splitlines() if l.startswith("| L1 |")]


def test_a_host_named_folder_above_the_run_does_not_pool_the_hosts(tmp_path):
    base = tmp_path / "host-9-old"; base.mkdir()
    run, out = str(base / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run)
    o = score(run, make_root(str(tmp_path / "root")), out)
    assert o.returncode == 0, o.stderr
    s = open(f"{out}/SUMMARY.md").read()
    for h in ("index-host0.csv", "index-host1.csv"): assert f"| aws-aa | {h} | glommio-knob | glommio-aa | echo64 | 6 |" in s, h
    assert "index-host9.csv" not in s


def test_an_index_line_without_a_comma_stops_with_a_plain_error(tmp_path):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); make_run(run)
    tgz = os.path.join(run, "host-0", "phase1.tgz"); name = "results/screening-next/index.csv"
    with tarfile.open(tgz) as t: body = t.extractfile(name).read()
    data = body + b"garbage\n"
    with tarfile.open(tgz, "w:gz") as t:
        ti = tarfile.TarInfo(name); ti.size = len(data); t.addfile(ti, io.BytesIO(data))
    o = score(run, make_root(str(tmp_path / "root")), out)
    assert o.returncode != 0 and "Traceback" not in o.stderr and "index.csv" in o.stderr


# CPU time beside every contrast (A10 "Costs printed with every win", A15): OUT/<label>/CPU.md, read from the raw run files.
def with_raw(d, cpu):
    """make_run, with the raw file of every run in the tarball. cpu(host, trial, workload, rep) -> the fields of that run's JSON, or None for no file."""
    make_run(d)
    for h in (0, 1):
        tgz = os.path.join(d, f"host-{h}", "phase1.tgz"); name = "results/screening-next/index.csv"
        with tarfile.open(tgz) as t: index = t.extractfile(name).read()
        with tarfile.open(tgz, "w:gz") as t:
            files = {name: index}
            for row in index_rows(h):
                body = cpu(h, row[2], row[4], row[5])
                if body is not None: files[f"results/screening-next/{row[1]}/{row[2]}/{row[4]}/rep{row[5]}.json"] = json.dumps(body).encode()
            for n, b in files.items():
                ti = tarfile.TarInfo(n); ti.size = len(b); t.addfile(ti, io.BytesIO(b))


def cpu_cells(text, host, knob, workload):
    part = text.split(f"## host-{host}\n")[1].split("\n## ")[0]
    row = [l for l in part.splitlines() if f"| {knob} | " in l and f" | {workload} | " in l]
    assert len(row) == 1, row
    return [c.strip() for c in row[0].strip("|").split("|")]


def scored_cpu(tmp_path, cpu, label="aws-glommio-r2"):
    run, out = str(tmp_path / "run"), str(tmp_path / "out"); os.mkdir(run); with_raw(run, cpu)
    o = score(run, make_root(str(tmp_path / "root")), out)
    assert o.returncode == 0, o.stderr
    return open(f"{out}/{label}/CPU.md").read(), open(f"{out}/{label}/VERDICTS.md").read()


def test_cpu_time_and_operations_stand_beside_every_contrast(tmp_path):
    # host-0, pin3: reps 1 to 6 use 210 to 260 ms for 4000 operations; every other run 100 ms for 1000. host-1 uses ten times as much.
    def cpu(h, t, w, r): return {"cpu_ms": (200 + 10 * r if t == "glommio-pin3" else 100) * (10 if h else 1), "count": 4000 if t == "glommio-pin3" else 1000}
    c, verdicts = scored_cpu(tmp_path, cpu)
    assert cpu_cells(c, 0, "glommio-pin3", "wake")[9:] == ["235.0", "100.0", "2.350", "4000", "1000"]        # medians, not means of hosts
    assert cpu_cells(c, 1, "glommio-pin3", "wake")[9:] == ["2350.0", "1000.0", "2.350", "4000", "1000"]
    assert cpu_cells(c, 0, "glommio-spin10", "echo64")[9:] == ["100.0", "100.0", "1.000", "1000", "1000"]
    rows = lambda text: [l for l in text.splitlines() if l.startswith("| aws-")]
    assert len(rows(verdicts)) == 32 and [" | ".join(l.split(" | ")[:9]) for l in rows(c)] == [l[:-2] for l in rows(verdicts)]    # every contrast, same order, same numbers


def test_a_run_without_cpu_ms_reads_not_recorded_and_never_0(tmp_path):
    def cpu(h, t, w, r):
        if t == "glommio-pin3" and w == "wake" and r == 2: return {"count": 7}                        # one run of six has no field
        if t == "glommio-pin3" and w == "spawn": return {"cpu_ms": 0, "count": 7}                      # 0 is the binary's "never charged"
        if t == "glommio-pin3" and w == "echo64": return None                                         # no raw file
        if t == "glommio-pin3" and w == "timer1ms": return {"cpu_ms": True, "count": "7"}             # not numbers
        if t == "glommio-pin3": return {"cpu_ms": 100, "count": 7}
        return {"cpu_ms": 100, "count": 1000}
    c, _ = scored_cpu(tmp_path, cpu)
    assert cpu_cells(c, 0, "glommio-pin3", "wake")[9:] == ["not recorded (1 of 6 runs)", "100.0", "-", "7", "1000"]
    assert cpu_cells(c, 0, "glommio-pin3", "spawn")[9:] == ["not recorded", "100.0", "-", "7", "1000"]
    for w in ("echo64", "timer1ms"): assert cpu_cells(c, 0, "glommio-pin3", w)[9:] == ["not recorded", "100.0", "-", "not recorded", "1000"], w


def test_the_cpu_page_changes_no_verdict_and_no_summary(tmp_path):
    a, b = tmp_path / "a", tmp_path / "b"; a.mkdir(); b.mkdir()
    _, low = scored_cpu(a, lambda h, t, w, r: {"cpu_ms": 1, "count": 1}); _, high = scored_cpu(b, lambda h, t, w, r: {"cpu_ms": 9000 + r, "count": 5})
    assert low == high and "cpu" not in low.lower()

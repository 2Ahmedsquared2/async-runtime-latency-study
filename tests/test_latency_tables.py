"""scripts/latency_tables.py: the decoder against committed raw files, the tables on made-up runs, and --percentiles of reproduce_tables.sh."""
import base64, glob, json, os, shutil, struct, subprocess, sys

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import latency_tables as lt


def encode(values, digits=3):
    """HdrHistogram V2 of the values, written from the format's definition: (base64 text, highest equivalent value of each value)."""
    counts, tops = {}, []
    for v in values:
        shift = max(0, v.bit_length() - 11)   # 2,048 counts in the first bucket at 3 digits
        i = v if not shift else 1024 * (shift + 1) + (v >> shift) - 1024
        counts[i] = counts.get(i, 0) + 1
        tops.append((((v >> shift) + 1) << shift) - 1)
    body, last = b"", -1
    for i in sorted(counts):
        for n in ([-(i - last - 1)] if i - last > 1 else []) + [counts[i]]:
            z = (n << 1) ^ (n >> 63) if n >= 0 else ((-n) << 1) - 1
            while z > 127:
                body += bytes([z & 127 | 128])
                z >>= 7
            body += bytes([z])
        last = i
    return base64.b64encode(struct.pack(">Iiiiqqd", lt.V2, len(body), 0, digits, 1, 10**10, 1.0) + body).decode(), tops


def record(values, cpu_ms=500):
    text, tops = encode(values)
    tops.sort()
    at = lambda q: tops[max(1, -(-len(tops) * q // 100)) - 1]
    return {"hist_base64_v2": text, "count": len(values), "max": tops[-1], "p50": at(50), "p75 of the test": at(75), "p99": at(99), "cpu_ms": cpu_ms}


def put(run, host, label, trial, workload, rep, r, phase="phase1"):
    d = os.path.join(run, host, phase, label, trial, workload)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, f"rep{rep}.json"), "w") as fh:
        json.dump(r, fh)


def test_decoder_gives_the_stored_percentiles_of_every_committed_file():
    files = [f for f in glob.glob(os.path.join(ROOT, "data/local/**/*.json"), recursive=True)]
    seen = 0
    for f in files:
        with open(f) as fh:
            r = json.load(fh)
        if isinstance(r, dict) and "hist_base64_v2" in r:
            p50, p75, p99 = lt.percentiles(r)   # raises when p50, p99 or the count do not fit
            assert p50 <= p75 <= p99
            seen += 1
    assert seen > 300


def test_p75_follows_the_rule_of_the_stored_percentiles():
    for values in ([5], [1, 2, 3, 4], list(range(1, 1001)), [900, 2047, 2048, 2049, 4095, 4096, 70_000, 1_234_567]):
        r = record(values)
        assert lt.percentiles(r) == [r["p50"], r["p75 of the test"], r["p99"]], values


def test_a_histogram_that_does_not_fit_its_file_is_refused():
    good = record(list(range(1, 500)))
    for change in ({"p99": 1}, {"p50": 1}, {"count": 7}, {"hist_base64_v2": base64.b64encode(b"\0" * 60).decode()}):
        with pytest.raises(ValueError):
            lt.percentiles(good | change)


def test_cpu_table_takes_each_run_once_and_the_median_of_the_ratios(tmp_path):
    run = str(tmp_path / "run")
    runs = [record([10] * n, cpu) for n, cpu in ((100, 1), (200, 4), (1000, 5))]
    for phase in ("phase1", "phase2"):   # the second phase repeats the first
        for k, r in enumerate(runs):
            put(run, "host-0", "aws-pinned", "a-base", "spawn", k, r, phase)
    head, *rows = lt.cpu_table(run)
    assert head[4:8] == ("runs", "cpu_ms_median", "ops_median", "cpu_us_per_op_median")
    assert rows == [("host-0", "aws-pinned", "a-base", "spawn", 3, 4, 200, 10.0, 10)]   # ratios 10, 20, 5: median 10, not 4 ms / 200


def test_cpu_table_refuses_a_run_without_cpu_time_and_two_versions_of_one_run(tmp_path):
    run = str(tmp_path / "run")
    put(run, "host-0", "l", "t", "wake", 0, record([1, 2]))
    put(run, "host-0", "l", "t", "wake", 0, record([1, 3]), "phase2")
    with pytest.raises(SystemExit, match="two different files"):
        lt.cpu_table(run)
    shutil.rmtree(run)
    put(run, "host-0", "l", "t", "wake", 0, record([1, 2], cpu_ms=0))
    with pytest.raises(SystemExit, match="without a CPU time"):
        lt.cpu_table(run)


@pytest.fixture
def repo(tmp_path):
    """A copy of the two scripts with a made-up pair, its raw files and its table."""
    for d in ("scripts", "configs/tables", "results/tables"):
        (tmp_path / "repo" / d).mkdir(parents=True)
    for f in ("latency_tables.py", "reproduce_tables.sh"):
        shutil.copy(os.path.join(ROOT, "scripts", f), tmp_path / "repo/scripts" / f)
    (tmp_path / "repo/configs/tables/base-final").write_text("# comment\nx|run-1|lab|x-base|x-new\n")
    for host in ("host-0", "host-1"):
        for w in lt.WORKLOADS:
            for k in range(3):
                put(str(tmp_path / "raw/run-1"), host, "lab", "x-base", w, k, record([2000 + k] * 10))
                put(str(tmp_path / "raw/run-1"), host, "lab", "x-new", w, k, record([1000 + k] * 10))
    return tmp_path


def reproduce(repo, *args):
    return subprocess.run(["bash", str(repo / "repo/scripts/reproduce_tables.sh"), *map(str, args)], capture_output=True, text=True, cwd=repo)


def test_percentile_table_and_its_reproduction(repo):
    out = subprocess.run([sys.executable, str(repo / "repo/scripts/latency_tables.py"), "percentiles", str(repo / "raw")], capture_output=True, text=True, check=True).stdout
    assert "| x | wake | h1 | 3/3 | 2.00 / 2.00 / 2.00 | 1.00 / 1.00 / 1.00 | 2.0x / 2.0x / 2.0x |" in out
    table = repo / "repo/results/tables/base-final-percentiles.md"
    table.write_text(out)
    p = reproduce(repo, "--percentiles", "raw")
    assert p.returncode == 0 and "REPRODUCED" in p.stdout, p.stderr
    table.write_text(out.replace("2.0x", "2.1x", 1))
    p = reproduce(repo, "--percentiles", "raw")
    assert p.returncode == 1 and "NOT THE SAME" in p.stderr and "REPRODUCED" not in p.stdout


def test_cells_with_fewer_runs_than_the_others_are_named(repo):
    raw = repo / "raw/run-1"
    table = lambda *args: subprocess.run([sys.executable, str(repo / "repo/scripts/latency_tables.py"), *map(str, args)], capture_output=True, text=True, check=True)
    whole, cpu = table("percentiles", repo / "raw").stdout, table("cpu", raw)
    assert "WARNING" not in whole and not cpu.stderr
    (raw / "host-1/phase1/lab/x-new/wake/rep1.json").unlink()
    o = table("percentiles", repo / "raw").stdout
    says = "WARNING: x: fewer runs than the fullest cell, which has 3: h1 x-new wake 2. The missing runs may be the slow ones.\n"
    assert o.endswith("|\n\n" + says) and "| x | wake | h1 | 3/2 |" in o, o
    rest = lambda text: [ln for ln in text.splitlines() if "| wake | h1 |" not in ln and ln != says.strip()]
    assert rest(o)[:-1] == rest(whole), o
    o = table("cpu", raw)   # the CSV is compared byte for byte with the published one, so the warning is not in it
    assert "WARNING" not in o.stdout and o.stderr == says.replace("x:", "lab:", 1).replace("h1", "host-1"), o.stderr
    shutil.rmtree(raw / "host-1/phase1/lab/x-new/wake")
    assert "host-1 x-new wake 0." in table("cpu", raw).stderr


def test_a_cell_that_no_host_has_is_not_called_missing(repo):
    """x-new may never have been planned in wake, or it was lost on both hosts: the run files do not tell."""
    raw = repo / "raw/run-1"
    for host in ("host-0", "host-1"):
        shutil.rmtree(raw / host / "phase1/lab/x-new/wake")
    warned = lambda: lt.cpu_warnings(lt.cpu_table(str(raw)))
    unknown = "Not checked, whether runs are missing: no host has one of x-new wake. The run files do not say whether these were never planned or are all lost."
    assert warned() == [unknown]
    (raw / "host-1/phase1/lab/x-new/spawn/rep1.json").unlink()
    first, second = warned()
    assert "which has 3: host-1 x-new spawn 2. " in first and second == unknown


def test_a_host_without_any_run_of_a_label_is_named(repo):
    raw = repo / "raw/run-1"
    shutil.copytree(raw / "host-0/phase1/lab", raw / "host-0/phase1/lab-2")
    line, = lt.cpu_warnings(lt.cpu_table(str(raw)))
    assert line.startswith("WARNING: lab-2: ") and "host-1 x-base spawn 0, " in line and "host-0" not in line


def test_a_trial_without_any_run_under_one_label_is_not_named(repo):
    """Two labels may have other trials by plan. Once one host has the trial under that label, the other hosts are held to it."""
    raw = repo / "raw/run-1"
    for host in ("host-0", "host-1"):
        shutil.copytree(raw / host / "phase1/lab", raw / host / "phase1/lab-2")
    for host in ("host-0", "host-1"):
        shutil.rmtree(raw / host / "phase1/lab-2/x-new")
    assert lt.cpu_warnings(lt.cpu_table(str(raw))) == []
    shutil.copytree(raw / "host-0/phase1/lab/x-new", raw / "host-0/phase1/lab-2/x-new")
    line, = lt.cpu_warnings(lt.cpu_table(str(raw)))
    assert line.startswith("WARNING: lab-2: ") and "host-1 x-new spawn 0, " in line


def test_a_search_run_that_is_not_there_is_named(repo):
    for args in (["--percentiles"], ["--percentiles", "repo"]):
        p = reproduce(repo, *args)
        assert p.returncode == 64 and p.stderr, args
    assert "run-1" in p.stderr
    put(str(repo / "raw/run-1"), "host-0", "lab", "x-new", "wake", 1, record([5, 6]) | {"p50": 1})
    p = reproduce(repo, "--percentiles", "raw")
    assert p.returncode == 1 and "x-new wake" in p.stderr


def test_the_published_percentile_table_is_complete():
    """Shape only: the raw files are not in this repository."""
    with open(os.path.join(ROOT, "results/tables/base-final-percentiles.md")) as fh:
        rows = [ln for ln in fh if ln.startswith("| ") and not ln.startswith("| runtime")]
    assert len(rows) == len(lt.pairs()) * len(lt.WORKLOADS) * 2 and all("| 10/10 |" in r for r in rows)

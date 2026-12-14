"""Tests for scripts/round2_analysis.py. Every output goes to pytest's tmp_path, never to results/."""
import csv
import os
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SCRIPT = os.path.join(ROOT, "scripts", "round2_analysis.py")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import round2_analysis as _a  # noqa: E402

H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def write_csv(path, rows):
    with open(path, "w", newline="") as h:
        w = csv.writer(h)
        w.writerow(H)
        for r in rows:
            w.writerow(r)


def analysis(args):
    return subprocess.run(["python3", SCRIPT, *args], capture_output=True, text=True, cwd=ROOT).stdout


def test_two_labels_read_ok_with_expected_p99(tmp_path):
    f = str(tmp_path / "i.csv")
    rows = []
    for lb, base in (("aws-unpinned", 10000), ("aws-pinned", 5000)):
        for r in range(10):
            rows.append(["v1", lb, "tokio-base", "tokio-knob", "spawn", r, "", base, base + r * 100, base * 2, 500000, "h", "c", "f"])
    write_csv(f, rows)
    o = analysis([f, "--reps", "10", "--workloads", "spawn"])
    a = [l for l in o.splitlines() if "| aws-unpinned |" in l and "tokio-base" in l][0]
    b = [l for l in o.splitlines() if "| aws-pinned |" in l and "tokio-base" in l][0]
    assert "ok" in a and "ok" in b and "10.4" in a and "5.5" in b, o


def test_dedupe_own_runtime_baseline_low_count_and_escaping(tmp_path):
    # dedupe, own-runtime baseline, low-count, escaping
    rows = [["v1", "a&b", t, "x", "spawn", r, "", 100, 1000 * m, 5000, 5000 if (t == "tokio-base" and r == 0) else 50000, "h", "c", "f"]
            for t, m in (("tokio-base", 1), ("smol-base", 9)) for r in range(5)]
    q = str(tmp_path / "i.csv")
    write_csv(q, rows)
    out = str(tmp_path / "o")
    o = analysis([q, q, "--workloads", "spawn", "--reps", "5", "--out", out])
    ln = [l for l in o.splitlines() if "| smol-base |" in l and "a&b" in l][0]
    assert "| ok |" in ln and "baseline" in ln, ln   # dup input counted once (n=5 not 10)
    tb = [l for l in o.splitlines() if "| tokio-base |" in l and "a&b" in l][0]
    assert "n/a (<100000" in tb, tb
    ET.parse(out + "/p99.svg")


def test_six_of_ten_runs_read_partial(tmp_path):
    rows = [["v1", "p", "tokio-base", "x", "spawn", r, "", 100, 1000, 5000, 50000, "h", "c", "f"] for r in range(6)]
    q = str(tmp_path / "i.csv")
    write_csv(q, rows)
    # Smoke run of the one-command wrapper; its report goes to tmp_path, not results/round2/.
    subprocess.run(["bash", "scripts/round2_all.sh", str(tmp_path / "all")], capture_output=True, text=True, cwd=ROOT,
                   env={**os.environ, "RUNS": "10"})
    o = analysis([q, "--workloads", "spawn", "--reps", "10"])
    assert "partial 6/10" in o, o


def test_host_info_warns_on_two_cpu_host():
    _h, _w = _a.host_info([{"host": "x86_64-2cpu-X"}])
    assert "2cpu" in _h and "WARNING" in _w
    _h, _w = _a.host_info([{"host": "x86_64-8cpu-X"}])
    assert _w == ""

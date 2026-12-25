"""One round of docs/remote-wake.md through scripts/knob_sweep.sh and then the scorer. A small program that takes CPUs as remote_wake does stands in for it, and
puts made-up records where the sweep wants them. tests/remote_wake.rs does the same with the real program, whose hops nobody can choose."""
import json, os, shutil, subprocess

import pytest
from remote_wake_table_test import HOP, LAYOUTS, LOADS, ROOT, record, said, table

# The CPU rule of remote_wake: pair1 takes three or five, the others five. The records are made with the CPUs that it then writes down.
FAKE = """#!/bin/sh
case "$2:$ARL_WAKE_CPUS" in
  pair1-busy-*:?,?,?,?,?) ;;
  pair1-busy-*) echo 'refused: 5 CPUs' >&2; exit 2 ;;
  pair1-*:?,?,? | *:?,?,?,?,?) ;;
  *) echo "refused: $2 with $ARL_WAKE_CPUS" >&2; exit 2 ;;
esac
cp "$RECORDS/$1$ARL_KNOBS/$2.json" "$5"
"""
GIT = "#!/bin/sh\n[ \"$1\" != rev-parse ] || echo " + "a" * 40 + "\n"      # a checkout with changes has no commit that the scorer takes


@pytest.fixture(scope="module")
def host(tmp_path_factory):
    """The folder of one host after a round of 160 runs, all of them with one list of CPUs."""
    if missing := [x for x in ("bash", "sha256sum", "nproc", "timeout") if not shutil.which(x)]:
        pytest.skip(f"not installed: {', '.join(missing)}")
    t = tmp_path_factory.mktemp("sweep")
    for name, text in (("remote_wake", FAKE), ("git", GIT)):
        (t / name).write_text(text)
        (t / name).chmod(0o755)
    lines = []
    for trial in HOP:
        runtime, _, knob = trial.partition(" ")
        knobs = json.dumps(dict([knob.split("=")]), separators=(",", ":")) if knob else ""
        lines.append(f"{trial.replace(' ', '-')}|{t}/remote_wake|{runtime}|" + f"ARL_KNOBS={knobs};" * bool(knob) + "ARL_WAKE_CPUS=1,2,3,4,5\n")
        at = t / "records" / (runtime + knobs)
        at.mkdir(parents=True)
        for layout in LAYOUTS:
            for load in LOADS:
                r = record(trial, layout, load, HOP[trial])
                (at / f"{layout}-{load}.json").write_text(json.dumps(r | {"p90": r["p50"], "p999": r["p99"]}))
    (t / "trials").write_text("".join(lines))
    ran = subprocess.run(["bash", os.path.join(ROOT, "scripts/knob_sweep.sh")], cwd=t, capture_output=True, text=True,
                         env=os.environ | {"PATH": f"{t}:{os.environ['PATH']}", "RECORDS": str(t / "records"), "TRIALS": str(t / "trials"), "RESULTS": str(t), "VERSION": "host",
                                           "LABEL": "aws", "REPS": "1", "WORKLOADS": " ".join(f"{a}-{b}" for a in LAYOUTS for b in LOADS), "WARMUP_S": "0.5", "MEASURE_S": "3"})
    assert ran.returncode == 0, ran.stderr
    return t / "host"


def test_one_list_of_cpus_serves_every_workload(host):
    assert (host / "status-aws.txt").read_text() == ""
    assert len((host / "index.csv").read_text().splitlines()) == 1 + 8 * 20


def test_the_scorer_reads_every_run_of_the_sweep(host):
    r = table(host, runs=1, hosts=1)
    text = said(r)["host"]
    # A line for each trial in each layout, with the runs that count at the four loads. One round is under the five runs that a decision needs.
    assert r.stdout.count(" | 1, 1, 1, 1 of 1, 1, 1, 1 | ") == 8 * 5, r.stdout
    assert text.startswith("NO RESULT: ") and "has 1 runs in ring4-idle, under 5" in text
    for wrong in ("different arguments", "missing", "failed", "left no record"):
        assert wrong not in text

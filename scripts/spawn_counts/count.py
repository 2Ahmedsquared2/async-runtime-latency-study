"""Instructions of one spawn and one timer of rt2, for several commits. Linux, with valgrind and a C compiler:

    python3 scripts/spawn_counts/count.py before=b7bd07f8 main=origin/main here=HEAD

With `--at-most awaited=513.7 --at-most detached=402.4` the status is 1 if the last commit named takes more. It takes a few minutes for each
commit. Only what is committed is counted: each commit is built in a clone of this checkout, always in the same folder.

Rows: spawn, timer1ms and timer100us are samples of the study's own program (spawn is also called awaited), with the sockets on epoll and
with parking too. detached: the handle is dropped at once. kept: a hundred handles are kept in a list and dropped before their tasks ran.
Each count is the difference between a long and a short run, divided by the samples between them, so start and end cancel out. clock.c
replaces the clock, so that a run does the same work each time. Everything is counted twice, and it is an error if the two differ
by more than a hundredth of an instruction.

These are instructions, not time. `mispredicted` comes from callgrind's simple model of a branch predictor, not from a processor. It moves
when code moves to another address, also when the instructions stay the same.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
COLUMNS = (("Ir", "instructions"), ("Dr", "loads"), ("Dw", "stores"), ("Bc", "branches"), ("Bcm", "mispredicted"))
SMALL = ("detached", "kept")
# row, workload, knobs, nanoseconds the clock moves at each reading, the two lengths in seconds
STUDY = (
    ("spawn", "spawn", {}, 50, (0.002, 0.012)),
    ("spawn epoll", "spawn", {"direct_sockets": 0}, 50, (0.002, 0.012)),
    ("spawn park", "spawn", {"idle": "park"}, 50, (0.002, 0.012)),
    ("timer1ms", "timer1ms", {}, 20_000, (0.5, 5.5)),
    ("timer100us", "timer100us", {}, 20_000, (0.5, 5.5)),
)


def totals(text):
    """The totals of a callgrind file, by the name of the event."""
    events = re.search(r"^events: (.*)$", text, re.M)
    total = re.search(r"^(?:summary|totals): (.*)$", text, re.M)
    if not events or not total:
        raise ValueError("no totals in the callgrind file")
    names, numbers = events[1].split(), [int(x) for x in total[1].split()]
    # callgrind leaves out zeros at the end
    return dict(zip(names, numbers + [0] * (len(names) - len(numbers))))


def per_sample(short, long):
    """Two pairs of totals and number of samples: what one sample costs."""
    (a, n), (b, m) = short, long
    if m - n < 50:
        raise ValueError(f"{n} and {m} samples are too close to each other")
    return {k: (b[k] - a[k]) / (m - n) for k in b}


def over(limits, rows):
    """The limits that the rows of one commit break. A row that is missing breaks its limit."""
    bad = []
    for row, limit in limits.items():
        got = rows.get("spawn" if row == "awaited" else row)
        if got is None or got["Ir"] > limit:
            bad.append(f"{row}: {'no count' if got is None else format(got['Ir'], '.1f')}, at most {limit}")
    return bad


def callgrind(command, **env):
    with tempfile.TemporaryDirectory() as t:
        valgrind = ["valgrind", "--tool=callgrind", "--branch-sim=yes", "--cache-sim=yes", f"--callgrind-out-file={t}/out"]
        p = subprocess.run([*valgrind, *map(str, command)], env={**os.environ, **env}, capture_output=True, text=True, timeout=1200)
        if p.returncode:
            raise RuntimeError(f"{command}: exit {p.returncode}\n{p.stderr[-3000:]}")
        return totals(Path(t, "out").read_text())


def build(pairs, work):
    """Every commit in the same folder, so that no path in the programs differs."""
    git = lambda *a, cwd: subprocess.run(["git", *a], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()
    top = git("rev-parse", "--show-toplevel", cwd=HERE)
    commits = [(n, git("rev-parse", f"{c}^{{commit}}", cwd=top)) for n, c in pairs]
    src = work / "src"
    git("clone", "-q", "--no-checkout", top, str(src), cwd=top)
    subprocess.run(["cc", "-shared", "-fPIC", "-O2", "-o", work / "clock.so", HERE / "clock.c"], check=True)
    for name, commit in commits:
        git("checkout", "-q", "--force", "--detach", commit, cwd=src)
        # The small programs come from here, so that a commit from before this script can be counted too.
        (src / "examples").mkdir(exist_ok=True)
        for small in SMALL:
            (src / "examples" / f"spawn_{small}.rs").write_bytes((HERE / f"{small}.rs").read_bytes())
        cargo = ["cargo", "build", "-q", "--release", "--locked", "--target-dir", work / "target"]
        subprocess.run([*cargo, "--bin", "async-runtime-latency", "--features", "mini-knob,rt2"], cwd=src, check=True)
        subprocess.run([*cargo, "--example", "spawn_detached", "--example", "spawn_kept", "--features", "rt2"], cwd=src, check=True)
        (work / name).mkdir()
        for made in ("async-runtime-latency", *(f"examples/spawn_{s}" for s in SMALL)):
            os.replace(work / "target/release" / made, work / name / Path(made).name)
        print(f"built {name}: {commit}", flush=True)
    return [name for name, _ in commits]


def count_small(work, name, row):
    program = work / name / f"spawn_{row}"
    return per_sample(*((callgrind([program, rounds]), rounds * 100) for rounds in (100, 1100)))


def count_study(work, name, row):
    _, workload, knobs, step, lengths = next(s for s in STUDY if s[0] == row)

    def one(seconds):
        with tempfile.TemporaryDirectory() as t:
            out = Path(t, "o.json")
            total = callgrind([work / name / "async-runtime-latency", "rt2", workload, "0.0001", seconds, out],
                              LD_PRELOAD=str(work / "clock.so"), CLOCK_STEP=str(step), ARL_KNOBS=json.dumps(knobs))
            return total, json.loads(out.read_text())["count"]

    return per_sample(*(one(s) for s in lengths))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("commits", nargs="+", metavar="name=commit")
    p.add_argument("--at-most", action="append", default=[], metavar="row=instructions")
    a = p.parse_args()
    limits = {k: float(v) for k, v in (x.split("=", 1) for x in a.at_most)}
    failed = False
    counted = {}
    with tempfile.TemporaryDirectory() as t:
        work = Path(t)
        names = build([x.split("=", 1) for x in a.commits], work)
        jobs = [(row, name) for row in (*(s[0] for s in STUDY), *SMALL) for name in names]

        def job(j):
            row, name = j
            how = count_small if row in SMALL else count_study
            try:
                first, second = how(work, name, row), how(work, name, row)
            except (RuntimeError, ValueError, subprocess.TimeoutExpired) as e:
                return j, None, f"FAILED {row} {name}: {e}"
            # A run now and then starts with a few instructions more or less, which is nothing once divided by the samples.
            if abs(first["Ir"] - second["Ir"]) > 0.01:
                return j, None, f"FAILED {row} {name}: {first['Ir']:.3f} instructions, then {second['Ir']:.3f}"
            return j, first, f"{row:12} {name:10} " + "  ".join(f"{label} {first[k]:.3f}" for k, label in COLUMNS)

        with ThreadPoolExecutor(os.cpu_count()) as pool:
            for (row, name), got, line in pool.map(job, jobs):
                print(line, flush=True)
                failed |= got is None
                if got:
                    counted.setdefault(name, {})[row] = got
    for line in over(limits, counted.get(names[-1], {})):
        print(f"TOO MANY {names[-1]} {line}")
        failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())

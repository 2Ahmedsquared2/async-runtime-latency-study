"""One look of rt2 at its sockets, and echo at four loads: two commits on one machine, and the first one built again for the noise.

    python3 scripts/rt2_looks/measure.py build <folder> <commit before> <commit after>
    python3 scripts/rt2_looks/measure.py count <folder>                  instructions; needs valgrind
    python3 scripts/rt2_looks/measure.py time <folder> <repetitions> <name of this machine>
    python3 scripts/rt2_looks/measure.py table <how many machines> <log>...

Linux only, with a C compiler and two cores of two CPUs. `count` and `time` print a line RESULT for each run; `table` reads those lines
from the logs of all machines. It names every run that failed or left no line, below the table, and then ends with 1. How many repetitions
there should be is in the line PLAN that `time` prints first. Older logs have none: the table then takes the most it sees, and says so.

Setups: `base` and `again` are the commit before, built twice; `head` is the commit after. Each repetition of `time` runs every setup once
in each cell, in an order shuffled anew. Everything is in epoll mode (`direct_sockets` 0), which rt2 uses above 8 sockets and when it parks.

Cells: look 0, 1, 8 and 64 are looks of a spinning runtime that find so many events (looks.rs). Echo is 64 bytes there and back
(echo.rs), with the server spinning or parked. idle: 2 connections, a message every 1 ms. expected: 16 connections, one of them gets a
message every 100 us. peak: 16 connections, the next message goes when the reply is in. burst: 100 connections, one message to each at
the same moment, every 3 ms.

What counts as worse, fixed before the first run. Ratios are taken within a repetition and turned so that above 1 is worse; a machine
counts with its median. The margin is the largest distance of again / base from 1 on any machine. A figure got worse if head / base is
above 1 by more than the margin on at least three quarters of the machines, and better the same way round. Otherwise no difference was
seen, and the margin says how small a one could have been. p99 of a look and p99.9 of echo are printed and not judged.

Instructions are worse if head takes over 0.5 more. They are user-space instructions on the processor that valgrind imitates, which has no
AVX-512, so the C library may take another memset there than on the machine itself. Loads are not counted this way, only looks.
"""
import json
import os
import random
import statistics
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "spawn_counts"))
from count import callgrind, per_sample  # noqa: E402

SETUPS = ("base", "again", "head")
LOOKS = (0, 1, 8, 64)
LOADS = ("idle", "expected", "peak", "burst")
ROUNDS = {0: 1500, 1: 20_000, 8: 8000, 64: 1500}
SECONDS = "1"
JUDGED = {"look": ("p50",), "echo": ("p50", "p99")}
SHOWN = {"look": ("p99",), "echo": ("p999",)}


def build(work, before, after):
    """Every setup in the same folder, one after the other, so that no path in the programs differs."""
    git = lambda *a, cwd: subprocess.run(["git", *a], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()
    top = git("rev-parse", "--show-toplevel", cwd=HERE)
    commits = [git("rev-parse", f"{c}^{{commit}}", cwd=top) for c in (before, after)]
    work.mkdir(parents=True)
    src = work / "src"
    git("clone", "-q", "--no-checkout", top, str(src), cwd=top)
    for name, source in (("clock", HERE.parent / "spawn_counts/clock.c"), ("epoll", HERE / "epoll.c")):
        subprocess.run(["cc", "-shared", "-fPIC", "-O2", "-o", work / f"{name}.so", source], check=True)
    for setup, commit in (("base", commits[0]), ("head", commits[1]), ("again", commits[0])):
        git("checkout", "-q", "--force", "--detach", commit, cwd=src)
        for program in ("looks", "echo"):
            (src / "examples" / f"rt2_{program}.rs").write_bytes((HERE / f"{program}.rs").read_bytes())
        # Without this cargo would keep what it built for the same commit before.
        subprocess.run(["cargo", "clean", "-q", "--release", "-p", "async-runtime-latency", "--target-dir", work / "target"], cwd=src, check=True)
        subprocess.run(["cargo", "build", "-q", "--release", "--locked", "--target-dir", work / "target", "--features", "rt2",
                        "--example", "rt2_looks", "--example", "rt2_echo"], cwd=src, check=True)
        (work / setup).mkdir()
        for program in ("rt2_looks", "rt2_echo"):
            os.replace(work / "target/release/examples" / program, work / setup / program)
        print(f"built {setup}: {commit}", flush=True)
    for program in ("rt2_looks", "rt2_echo"):
        made = {s: (work / s / program).read_bytes() for s in SETUPS}
        print(f"{program}: base and again are {'the same bytes' if made['base'] == made['again'] else 'different files'}")
        if made["base"] == made["head"]:
            raise SystemExit(f"{program}: base and head are the same program")


def preload(work, *names):
    return ":".join(str(work / f"{n}.so") for n in names)


def count(work):
    def one(setup, ready, rounds):
        with tempfile.TemporaryDirectory() as t:
            out = Path(t, "o.json")
            total = callgrind([work / setup / "rt2_looks", ready, rounds, "-", out], LD_PRELOAD=preload(work, "clock", "epoll"), CLOCK_STEP="50")
            return total, json.loads(out.read_text())

    # A count does not depend on what else the machine does, so they run side by side.
    jobs = [(setup, ready, rounds) for ready in LOOKS for setup in ("base", "head") for _ in range(2) for rounds in (100, 1100)]
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        counts = pool.map(lambda j: one(*j), jobs)
    bad = 0
    for ready in LOOKS:
        got = {}
        for setup in ("base", "head"):
            ways = []
            for _ in range(2):
                (a, x), (b, y) = next(counts), next(counts)
                looks ={n: round((c - x["looks"].get(n, 0)) / (y["samples"] - x["samples"]), 3) for n, c in y["looks"].items()}
                ways.append(per_sample((a, x["samples"]), (b, y["samples"])) | {"looks": looks})
            print(f"RESULT {json.dumps({'count': ready, 'setup': setup, 'instructions': [round(w['Ir'], 2) for w in ways], 'looks': [w['looks'] for w in ways]})}", flush=True)
            if abs(ways[0]["Ir"] - ways[1]["Ir"]) > 0.5:
                print(f"FAILED count {ready} {setup}: the two counts differ")
                bad = 1
            got[setup] = ways[0]["Ir"]
        more = got["head"] - got["base"]
        print(f"COUNT {ready} ready, {'a look' if ready == 0 else 'a round'}: {got['base']:.1f} -> {got['head']:.1f} ({more:+.1f}) {'WORSE' if more > 0.5 else 'not worse'}", flush=True)
    return bad


def cpus():
    """The CPU of the server and the CPU of the client, on two cores."""
    cores, may = {}, os.sched_getaffinity(0)
    for line in subprocess.run(["lscpu", "-p=CPU,CORE,SOCKET"], capture_output=True, text=True, check=True).stdout.splitlines():
        if not line.startswith("#"):
            cpu, core, socket = line.split(",")[:3]
            if int(cpu) in may:
                cores.setdefault((socket, core), []).append(int(cpu))
    if len(cores) < 2:
        raise SystemExit(f"one core only: {cores}")
    first, *_, last = cores.values()
    return last[0], first[0]


def time(work, reps, machine):
    server, client = cpus()
    print(f"machine {machine}: server on CPU {server}, client on CPU {client}", flush=True)
    print("PLAN " + json.dumps({"machine": machine, "reps": reps}), flush=True)
    cells = {f"look {n}": ("rt2_looks", [n, ROUNDS[n], server], {"LD_PRELOAD": preload(work, "epoll")}) for n in LOOKS}
    cells |= {f"echo {mode} {load}": ("rt2_echo", [mode, load, SECONDS, server, client], {}) for mode in ("spin", "park") for load in LOADS}
    bad, out = 0, work / "run.json"
    for rep in range(1, reps + 1):
        for cell, (program, args, env) in cells.items():
            for setup in random.sample(SETUPS, 3):
                out.unlink(missing_ok=True)
                command = [str(x) for x in (work / setup / program, *args, out)]
                try:
                    p = subprocess.run(command, env={**os.environ, **env}, capture_output=True, text=True, timeout=60)
                    if p.returncode:
                        raise RuntimeError(p.stderr[-400:])
                    print("RESULT " + json.dumps({"machine": machine, "cell": cell, "rep": rep, "setup": setup, **json.loads(out.read_text())}), flush=True)
                except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                    print(f"FAILED {machine} {cell} {setup} {rep}: {e}", flush=True)
                    bad = 1
    return bad


def judge(by_machine, more_is_better=False):
    """{machine: {setup: {repetition: figure}}} -> the medians of both ratios for each machine, the margin and the word.
    A figure of 0 was not measured: its machine gets no ratios, and the word says where it is."""
    zero = {k: [s for s, runs in m.items() if 0 in runs.values()] for k, m in by_machine.items()}

    def ratio(k, setup):
        base, other = by_machine[k].get("base", {}), by_machine[k].get(setup, {})
        pairs = [] if zero[k] else [base[r] / other[r] if more_is_better else other[r] / base[r] for r in base if r in other]
        return statistics.median(pairs) if pairs else None

    noise, change = {k: ratio(k, "again") for k in by_machine}, {k: ratio(k, "head") for k in by_machine}
    if where := [f"{k} {s}" for k, setups in zero.items() for s in setups]:
        return {"word": f"NO VERDICT, 0 in {', '.join(where)}", "margin": None, "noise": noise, "change": change}
    if not by_machine or None in (*noise.values(), *change.values()):
        return {"word": "NO PAIRS", "margin": None, "noise": noise, "change": change}
    margin, need = max(abs(n - 1) for n in noise.values()), 0.75 * len(change)
    worse, better = sum(c > 1 + margin for c in change.values()), sum(c < 1 - margin for c in change.values())
    return {"word": "WORSE" if worse >= need else "BETTER" if better >= need else "same", "margin": margin, "noise": noise, "change": change}


def timed(lines):
    """The runs of `time` in the logs. `count` prints lines RESULT too, without a machine."""
    return [r for x in lines if "RESULT {" in x and "machine" in (r := json.loads(x[x.index("RESULT {") + 7:]))]


def planned(lines):
    """{machine: how many repetitions `time` was going to make there}, for the logs that say so."""
    return {p["machine"]: p["reps"] for x in lines if "PLAN {" in x for p in [json.loads(x[x.index("PLAN {") + 5:])]}


def gaps(lines, results, machines):
    """What the logs lack: every run that says it failed, and every setup of a cell with fewer repetitions on a machine than were planned.
    And what could not be checked, because a log does not say its plan: then the most that any log has counts as the plan."""
    out, plan = [x[x.index("FAILED "):] for x in lines if "FAILED " in x], planned(lines)
    got = {name: {} for name in plan}
    for r in results:
        got.setdefault(r["machine"], {}).setdefault((r["cell"], r["setup"]), set()).add(r["rep"])
    if len(got) != machines:
        out.append(f"MISSING: {len(got)} machines in the logs, not {machines}")
    seen = max((r["rep"] for r in results), default=0)
    made = max(seen, *plan.values(), 0)
    cells = [f"look {n}" for n in LOOKS] + [f"echo {mode} {load}" for mode in ("spin", "park") for load in LOADS]
    out += [f"MISSING {name} {cell} {setup}: {n} of {made} repetitions" for name, m in sorted(got.items()) for cell in cells for setup in SETUPS
            if (n := len(m.get((cell, setup), ()))) < made]
    out += [f"MISSING {name}: no run at all, planned 0" for name in sorted(got) if not made]
    unsaid = [f"NOT CHECKED: whether {', '.join(silent)} made every planned repetition; there is no line PLAN, and the highest seen is {seen}"
              ] if (silent := sorted(got.keys() - plan.keys())) else []
    return out, unsaid


def shown(line):
    """A line for the terminal. It can hold anything that was in a log."""
    return "".join(c if " " <= c <= "~" else ascii(c)[1:-1] for c in line)


def table(results, machines=None):
    figures, late, runs = {}, {}, {}
    for r in results:
        cell, kind = r["cell"], r["cell"].split()[0]
        names = [(f, True) for f in JUDGED[kind]] + [("replies", True)] * cell.endswith("peak") + [(f, False) for f in SHOWN[kind]]
        for f, judged in names:
            figures.setdefault((cell, f, judged), {}).setdefault(r["machine"], {}).setdefault(r["setup"], {})[r["rep"]] = r[f]
        late[cell] = late.get(cell, 0) + r.get("late", 0)
        runs[r["machine"]] = runs.get(r["machine"], 0) + 1
    out = [f"runs: {runs}", f"sends that came late because the replies before took longer than the gap: { {k: v for k, v in late.items() if v} }"]
    percent = lambda d: " ".join("-" if x is None else f"{100 * (x - 1):+.1f}%" for _, x in sorted(d.items()))
    for (cell, f, judged), by_machine in figures.items():
        got = judge(by_machine, more_is_better=f == "replies")
        if machines and len(by_machine) != machines:
            got["word"] = "NO PAIRS"
        values = [[x for m in by_machine.values() for x in m.get(s, {}).values()] for s in ("base", "head")]
        middle = " -> ".join(f"{statistics.median(v):.0f}" if v else "-" for v in values)
        margin = "-" if got["margin"] is None else f"{100 * got['margin']:.1f}%"
        out.append(f"{cell:19} {f:8} {middle:18} head/base {percent(got['change']):32} again/base {percent(got['noise']):32} margin {margin:6} {got['word'] if judged else 'not judged: ' + got['word']}")
    return out


def main(a):
    what, *rest = a or [""]
    if what == "build" and len(rest) == 3:
        return build(Path(rest[0]).resolve(), *rest[1:])
    if what == "count" and len(rest) == 1:
        return count(Path(rest[0]).resolve())
    if what == "time" and len(rest) == 3:
        return time(Path(rest[0]).resolve(), int(rest[1]), rest[2])
    if what == "table" and len(rest) > 1:
        lines, machines = [line for f in rest[1:] for line in Path(f).read_text().splitlines()], int(rest[0])
        results = timed(lines)
        lacking, unsaid = gaps(lines, results, machines)
        print("\n".join(map(shown, table(results, machines) + lacking + unsaid)))
        return 1 if lacking else 0
    print(__doc__, file=sys.stderr)
    return 64


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

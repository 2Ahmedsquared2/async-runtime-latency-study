#!/usr/bin/env python3
"""rt2 at two commits against each other on one machine. Called by burst_before_after.sh, which builds the programs.

Usage: burst_before_after.py cpus | bursts | basics | tput | table
Env: MACHINE (a name for the output, 0), REPS (8), TPUT_REPS (5), OUT (target/burst-before-after)

Three setups of rt2: `before`, `again` (the program of `before` once more) and `after`; beside them tokio with a buffered reader.
Every repetition runs each setup once, in an order shuffled anew. Runs are compared within a repetition.

What counts as worse: on one machine, the median of after / before lies outside the lowest to highest of again / before, on the
slow side. A figure got worse if that holds on at least three of four machines. Better is the same the other way round. The range
of again / before is printed beside it: a loss smaller than that range cannot be seen here.
`table` leaves out a group that was not measured on this machine, and says so.
"""
import json, os, random, statistics, subprocess, sys
from pathlib import Path

OUT = Path(os.environ.get("OUT", "target/burst-before-after"))
TAG = "m" + os.environ.get("MACHINE", "0")
REPS, TPUT_REPS = int(os.environ.get("REPS", "8")), int(os.environ.get("TPUT_REPS", "5"))
RT2 = {"before": "before", "again": "before", "after": "after"}   # setup: whose program
BURSTS = ("order-burst-8x10", "order-burst-64x10", "order-burst-32x200")

# group: (workload, setup, runtime, settings beside pin_core)
PLAN = {
    "bursts": [(w, s, "rt2", {}) for w in (*BURSTS, "order-calm") for s in RT2]
    + [(w, "tokio-buffered", "tokio", {"buffered": True}) for w in (*BURSTS, "order-calm")]
    + [(w, s + "-biased", "rt2", {"urgent": "biased"}) for w in BURSTS[1:] for s in RT2],
    "basics": [(w, s, "rt2", {}) for w in ("spawn", "wake", "timer1ms", "echo64") for s in RT2],
    "tput": [("echo64r", s, "rt2", {}) for s in RT2],
}
SECONDS = {"bursts": 4, "basics": 3}
# name, field, unit: divide by, True if higher is better
FIGURES = {
    "bursts": [("order p99", "order_from_sent_p99_ns", 1000, False), ("order p50", "order_from_sent_p50_ns", 1000, False),
               ("feed p99", "order_feed_delay_p99_ns", 1000, False), ("feed p50", "order_feed_delay_p50_ns", 1000, False)],
    "basics": [("p50", "p50", 1000, False), ("p99", "p99", 1000, False), ("mean", "mean", 1000, False)],
    "tput": [("most at p99 1 ms", "mst1ms", 1000, True), ("closed loop", "closed_ops_s", 1000, True)],
}


def cpus():
    """The exchange or the generator gets both CPUs of the first core that has two, rt2 the first CPU of the last other core."""
    cores, may = {}, os.sched_getaffinity(0)
    for line in subprocess.run(["lscpu", "-p=CPU,CORE,SOCKET"], capture_output=True, text=True, check=True).stdout.splitlines():
        if not line.startswith("#"):
            cpu, core, socket = line.split(",")[:3]
            if int(cpu) in may:
                cores.setdefault((socket, core), []).append(int(cpu))
    pair = next((k for k, v in cores.items() if len(v) >= 2), None)
    others = [v for k, v in cores.items() if k != pair]
    if pair is None or not others:
        sys.exit(f"no core with two CPUs beside another core: {cores}")
    return cores[pair][0], cores[pair][1], others[-1][0]


def program(group, setup):
    side = RT2.get(setup.removesuffix("-biased"), "before")   # tokio's code is the same in both
    return f"target/burst-bin/{'order_burst' if group == 'bursts' else 'async-runtime-latency'}.{side}"


def file(group, workload, setup, rep):
    return OUT / f"{group}.{workload}.{setup}.{rep}.json"


def one(group, workload, setup, rt, settings, rep):
    a, b, pin = cpus()
    env = {"ARL_KNOBS": json.dumps({"pin_core": pin, **settings})}
    out = file(group, workload, setup, rep)
    out.unlink(missing_ok=True)   # or a run that fails leaves the figures of an older one
    if group == "tput":
        env.update(ARL_TPUT_SERVER_CPU=str(pin), ARL_TPUT_GEN_CPUS=f"{a},{b}", ARL_TPUT_MODE="mst")
        cmd = [program(group, setup), rt, workload]
    else:
        if group == "bursts":
            env["ARL_ORDER_CPUS"] = f"{a},{b}"
        cmd = [program(group, setup), rt, workload, "1", str(SECONDS[group]), str(out)]
    try:
        p = subprocess.run(cmd, env={**os.environ, **env}, capture_output=True, text=True, timeout=90)
    except subprocess.TimeoutExpired:
        print(f"FAILED {TAG} {setup} {workload} {rep}: over 90 s", flush=True)
        return
    if p.returncode != 0:
        print(f"FAILED {TAG} {setup} {workload} {rep}: exit {p.returncode}: {p.stderr.strip()[-300:]}", flush=True)
        out.unlink(missing_ok=True)
        return
    if group == "tput":
        out.write_text(p.stdout.strip().splitlines()[-1])
    r = json.loads(out.read_text())
    figures = " ".join(f"{name} {r[key] / by:.2f}" for name, key, by, _ in FIGURES[group])
    print(f"RUN {TAG} {setup} {workload} {rep} {figures} {mark(group, r)}", flush=True)


def mark(group, r):
    """What makes a run doubtful. Such a run stays in the table and is counted there."""
    m = []
    if group == "bursts":
        if r["order_send_lag_p99_ns"] > 50_000:
            m.append("SENT-LATE")
        if r["order_feed_kept_up_pct"] < 99:
            m.append("FEEDS-BEHIND")
    if group == "tput":
        m += [k.upper() for k in ("mst_capped", "gen_limited") if r[k]]
    return ",".join(m) or "ok"


def runs(group):
    for rep in range(1, (TPUT_REPS if group == "tput" else REPS) + 1):
        todo = PLAN[group][:]
        random.Random(f"{TAG}-{group}-{rep}").shuffle(todo)
        for job in todo:
            one(group, *job, rep)


def spread(v, digits):
    return f"{statistics.median(v):.{digits}f} ({min(v):.{digits}f}-{max(v):.{digits}f})" if v else "-"


def table():
    missing = 0
    for group, plan in PLAN.items():
        if not any(OUT.glob(f"{group}.*.json")):
            print(f"\nNOT MEASURED {TAG} {group}")
            continue
        reps =range(1, (TPUT_REPS if group == "tput" else REPS) + 1)
        for workload in dict.fromkeys(w for w, *_ in plan):
            got = {s: {i: json.loads(f.read_text()) for i in reps if (f := file(group, workload, s, i)).exists()} for w, s, *_ in plan if w == workload}
            missing += sum(len(reps) - len(v) for v in got.values())
            marked = " ".join(f"{s}:{n}" for s, v in got.items() if (n := sum(mark(group, r) != "ok" for r in v.values())))
            print(f"\nTABLE {TAG} {workload}, runs {min(map(len, got.values()))} to {max(map(len, got.values()))}, marked: {marked or 'none'}")
            for name, key, by, up in FIGURES[group]:
                def ratio(a, b):
                    return [got[a][i][key] / got[b][i][key] for i in reps if i in got[a] and i in got[b]]

                print(f"  {name}: " + "; ".join(f"{s} {spread([r[key] / by for r in v.values()], 2)}" for s, v in got.items()))
                for kind in ("", "-biased"):
                    if "after" + kind not in got:
                        continue
                    noise, change = ratio("again" + kind, "before" + kind), ratio("after" + kind, "before" + kind)
                    if not noise or not change:
                        print(f"FIGURE {TAG} {workload}{kind} {name}: no pairs")
                        continue
                    mid = statistics.median(change)
                    over, under = mid > max(noise), mid < min(noise)
                    word = "WORSE" if (under if up else over) else "BETTER" if (over if up else under) else "within"
                    line = f"FIGURE {TAG} {workload}{kind} {name}: after/before {spread(change, 3)} again/before {spread(noise, 3)} {word}"
                    if "tokio-buffered" in got and not kind:
                        line += f" | before/tokio {spread(ratio('before', 'tokio-buffered'), 3)} after/tokio {spread(ratio('after', 'tokio-buffered'), 3)}"
                    print(line)
    print(f"\nMISSING {TAG} {missing} runs")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    what = sys.argv[1] if len(sys.argv) == 2 else ""
    if what == "cpus":
        print("exchange or generator CPUs {} and {}, runtime CPU {}".format(*cpus()))
    elif what in PLAN:
        runs(what)
    elif what == "table":
        table()
    else:
        sys.exit(__doc__)

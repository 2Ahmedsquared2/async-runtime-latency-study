#!/usr/bin/env python3
"""rt2 at two commits against each other on one machine. Called by burst_before_after.sh, which builds the programs.

Usage: burst_before_after.py cpus | bursts | basics | tput | turns | table | clear (removes all results)
Env: MACHINE (a name for the output, 0), REPS (8), TPUT_REPS (5), TURN_REPS (16), OUT (target/burst-before-after)

Three setups of rt2: `before`, `again` (the program of `before` once more) and `after`; beside them, in the bursts, tokio with a
buffered reader and, in the turns, tokio with one thread. `turns` is what a task pays to yield or to wake another one
(src/bin/task_turns.rs), and how much the main future reads between two tasks that wake each other (HANDOVER, a count).
Every repetition runs each setup once, in an order shuffled anew. Runs are compared within a repetition.

What counts as worse: on one machine, the median of after / before lies outside the lowest to highest of again / before, on the
slow side. A figure got worse if that holds on at least three of four machines. Better is the same the other way round. The range
of again / before is printed beside it: a loss smaller than that range cannot be seen here.
`table` leaves out a group that was not measured on this machine, and says so. It warns of a workload with fewer pairs than planned, or
fewer than 5, and of results beyond the number of repetitions it is set to; the verdicts are given all the same. A figure that is 0 in
`before` gets none, and where lower is better neither does one that is 0 in `again` or `after`.
A run that fails or takes over 90 s leaves no result. The others go on, and the exit code is 1 at the end.
"""
import json, os, random, statistics, subprocess, sys
from pathlib import Path

OUT = Path(os.environ.get("OUT", "target/burst-before-after"))
TAG = "m" + os.environ.get("MACHINE", "0")
REPS, TPUT_REPS = int(os.environ.get("REPS", "8")), int(os.environ.get("TPUT_REPS", "5"))
TURN_REPS, TURNS = int(os.environ.get("TURN_REPS", "16")), 3_000_000
RT2 = {"before": "before", "again": "before", "after": "after"}   # setup: whose program
BURSTS = ("order-burst-8x10", "order-burst-64x10", "order-burst-32x200")

# group: (workload, setup, runtime, settings beside pin_core)
PLAN = {
    "bursts": [(w, s, "rt2", {}) for w in (*BURSTS, "order-calm") for s in RT2]
    + [(w, "tokio-buffered", "tokio", {"buffered": True}) for w in (*BURSTS, "order-calm")]
    + [(w, s + "-biased", "rt2", {"urgent": "biased"}) for w in BURSTS[1:] for s in RT2],
    "basics": [(w, s, "rt2", {}) for w in ("spawn", "wake", "timer1ms", "echo64") for s in RT2],
    "tput": [("echo64r", s, "rt2", {}) for s in RT2],
    "turns": [(w + beside, s, rt, {}) for w in ("yield-1", "yield-32", "ping-pong") for beside in ("", "-beside")
              for s, rt in (*((s, "rt2") for s in RT2), ("tokio", "tokio"))],
}
PROGRAM = {"bursts": "order_burst", "turns": "task_turns"}   # the others: async-runtime-latency
SECONDS = {"bursts": 4, "basics": 3}
FEW = 5   # pairs; with fewer the table warns, also when no more were planned
# name, field, True if higher is better
FIGURES = {
    "bursts": [("order p99", "order_from_sent_p99_ns", False), ("order p50", "order_from_sent_p50_ns", False),
               ("feed p99", "order_feed_delay_p99_ns", False), ("feed p50", "order_feed_delay_p50_ns", False)],
    "basics": [("p50", "p50", False), ("p99", "p99", False), ("mean", "mean", False)],
    "tput": [("most at p99 1 ms", "mst1ms", True), ("closed loop", "closed_ops_s", True)],
    "turns": [("a turn", "ns_per_turn", False)],
}


def repetitions(group):
    return range(1, {"tput": TPUT_REPS, "turns": TURN_REPS}.get(group, REPS) + 1)


def unit(group, workload):
    """What the figures are printed in, and what to divide them by for that. A spawn is 30 to 40 ns, too little for two decimals in us."""
    if group == "tput":
        return "1,000/s", 1000
    return ("ns", 1) if workload == "spawn" or group == "turns" else ("us", 1000)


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
    return f"target/burst-bin/{PROGRAM.get(group, 'async-runtime-latency')}.{side}"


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
    elif group == "turns":
        cmd = [program(group, setup), rt, workload, str(TURNS), str(out)]
    else:
        if group == "bursts":
            env["ARL_ORDER_CPUS"] = f"{a},{b}"
        cmd = [program(group, setup), rt, workload, "1", str(SECONDS[group]), str(out)]
    try:
        p = subprocess.run(cmd, env={**os.environ, **env}, capture_output=True, text=True, timeout=90)
        if p.returncode != 0:
            raise ValueError(f"exit {p.returncode}: {p.stderr.strip()[-300:]}")
        if group == "tput":
            out.write_text((p.stdout.strip().splitlines() or [""])[-1])
        r = json.loads(out.read_text())
        what, by = unit(group, workload)
        figures = " ".join(f"{name} {r[key] / by:.2f}" for name, key, _ in FIGURES[group])
        line = f"RUN {TAG} {setup} {workload} {rep} in {what}: {figures} {mark(group, r)}"
    except (subprocess.TimeoutExpired, OSError, ValueError, KeyError, TypeError) as e:
        out.unlink(missing_ok=True)   # a program that was stopped or failed may have written its file before that
        why = "over 90 s" if isinstance(e, subprocess.TimeoutExpired) else f"{type(e).__name__}: {e}"
        print(f"FAILED {TAG} {setup} {workload} {rep}: {why}", flush=True)
        return False
    print(line, flush=True)
    return True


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
    """Returns how many runs failed. The others go on."""
    failed = 0
    for rep in repetitions(group):
        todo = PLAN[group][:]
        random.Random(f"{TAG}-{group}-{rep}").shuffle(todo)
        for job in todo:
            failed += not one(group, *job, rep)
    return failed


def handover():
    """Counts, no times, so once for each setup is enough. Returns how many failed."""
    failed = 0
    for setup, rt in (("before", "rt2"), ("after", "rt2"), ("tokio", "tokio")):
        out = file("turns", "handover", setup, 1)
        p = subprocess.run([program("turns", setup), rt, "handover", "1", str(out)], capture_output=True, text=True, timeout=90)
        failed += p.returncode != 0
        print(f"HANDOVER {TAG} {setup}: {p.stderr.strip()[-300:] if p.returncode else out.read_text().strip()}", flush=True)
    return failed


def spread(v, digits):
    return f"{statistics.median(v):.{digits}f} ({min(v):.{digits}f}-{max(v):.{digits}f})" if v else "-"


def table():
    missing = 0
    for group, plan in PLAN.items():
        if not any(OUT.glob(f"{group}.*.json")):
            print(f"\nNOT MEASURED {TAG} {group}")
            continue
        reps = repetitions(group)
        made = [int(n) for f in OUT.glob(f"{group}.*.json") if (n := f.name.split(".")[-2]).isdecimal()]
        if beyond := [n for n in made if n > len(reps)]:
            setting = {"tput": "TPUT_REPS", "turns": "TURN_REPS"}.get(group, "REPS")
            print(f"\nNOT READ {TAG} {group}: {len(beyond)} results of repetitions above {len(reps)}, the highest is {max(beyond)}. "
                  f"Set {setting} to what was measured")
        for workload in dict.fromkeys(w for w, *_ in plan):
            got = {s: {i: json.loads(f.read_text()) for i in reps if (f := file(group, workload, s, i)).exists()} for w, s, *_ in plan if w == workload}
            missing += sum(len(reps) - len(v) for v in got.values())
            marked = " ".join(f"{s}:{n}" for s, v in got.items() if (n := sum(mark(group, r) != "ok" for r in v.values())))
            what, by = unit(group, workload)
            print(f"\nTABLE {TAG} {workload} in {what}, runs {min(map(len, got.values()))} to {max(map(len, got.values()))}, marked: {marked or 'none'}")
            for kind in ("", "-biased"):
                if "after" + kind in got:
                    change, noise = (len(got[s + kind].keys() & got["before" + kind].keys()) for s in ("after", "again"))
                    if min(change, noise) < max(FEW, len(reps)):
                        print(f"FEW PAIRS {TAG} {workload}{kind}: after/before {change}, again/before {noise}, planned {len(reps)}. "
                              "The range of again/before is narrower with few, so WORSE and BETTER come easier")
            for name, key, up in FIGURES[group]:
                def ratio(a, b):
                    return [got[a][i][key] / got[b][i][key] for i in reps if i in got[a] and i in got[b]]

                print(f"  {name}: " + "; ".join(f"{s} {spread([r[key] / by for r in v.values()], 2)}" for s, v in got.items()))
                for kind in ("", "-biased"):
                    if "after" + kind not in got:
                        continue
                    # A time of 0 was not measured. Where more is better a 0 can be true, and only `before` is divided by.
                    zero = {s: [i for i, r in got[s + kind].items() if r[key] == 0] for s in (("before",) if up else RT2)}
                    if where := "; ".join(f"{s} is 0 in repetition {', '.join(map(str, at))}" for s, at in zero.items() if at):
                        print(f"FIGURE {TAG} {workload}{kind} {name}: no verdict, {where}")
                        continue
                    noise, change = ratio("again" + kind, "before" + kind), ratio("after" + kind, "before" + kind)
                    if not noise or not change:
                        print(f"FIGURE {TAG} {workload}{kind} {name}: no pairs")
                        continue
                    mid = statistics.median(change)
                    over, under = mid > max(noise), mid < min(noise)
                    word = "WORSE" if (under if up else over) else "BETTER" if (over if up else under) else "within"
                    line = f"FIGURE {TAG} {workload}{kind} {name}: after/before {spread(change, 3)} again/before {spread(noise, 3)} {word}"
                    tokio = next((s for s in got if s.startswith("tokio")), None)
                    if tokio and not kind:
                        line += f" | before/tokio {spread(ratio('before', tokio), 3)} after/tokio {spread(ratio('after', tokio), 3)}"
                    print(line)
    print(f"\nMISSING {TAG} {missing} runs")


def main(args):
    OUT.mkdir(parents=True, exist_ok=True)
    what = args[0] if len(args) == 1 else ""
    if what == "cpus":
        print("exchange or generator CPUs {} and {}, runtime CPU {}".format(*cpus()))
    elif what in PLAN:
        failed = runs(what) + (handover() if what == "turns" else 0)
        print(f"{failed} runs of {what} failed", flush=True)
        return int(failed > 0)
    elif what == "table":
        table()
    elif what == "clear":
        for group in PLAN:
            for f in OUT.glob(f"{group}.*.json"):
                f.unlink()
    else:
        return __doc__
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

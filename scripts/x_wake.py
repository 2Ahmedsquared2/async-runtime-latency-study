#!/usr/bin/env python3
"""Scratch: why a wake of a sleeping runtime costs what it costs.

Usage: x_wake.py times | counts | table
Env: X_MACHINE (a tag), X_REPS (12), X_WARM_S (0.5), X_MEASURE_S (3), X_OUT (target/x-wake)
Times and counts come from separate runs: counting kernel calls slows the program.
"""
import json, os, random, re, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

OUT = Path(os.environ.get("X_OUT", "target/x-wake"))
TAG = "m" + os.environ.get("X_MACHINE", "0")
REPS = int(os.environ.get("X_REPS", "12"))
WARM, MEASURE = os.environ.get("X_WARM_S", "0.5"), os.environ.get("X_MEASURE_S", "3")
EXE = "target/release/async-runtime-latency"
PARK = {"ARL_KNOBS": '{"idle":"park","pin_core":3}'}
SMOL = {"ARL_SMOL_PIN_CORE": "3"}

def sibling():
    """The other CPU of the core that CPU 3 is on."""
    f = Path("/sys/devices/system/cpu/cpu3/topology/thread_siblings_list")
    found = {int(x) for part in f.read_text().strip().split(",") for x in part.split("-")} - {3} if f.exists() else {2}
    return str(min(found, default=2))


SIB = sibling()
FAR = "2" if SIB == "0" else "0"

# name: runtime, environment (the first four as in scripts/rt2_trials.py)
TRIALS = {
    "rt2-park": ("rt2", PARK),
    "smol-pin": ("smol", SMOL),
    "smol-local": ("smol", {**SMOL, "ARL_KNOBS": '{"local_executor":true}'}),
    "tokio-base": ("tokio-knob", {"ARL_KNOBS": '{"flavor":"multi_thread"}'}),
    "rt2-park-aa": ("rt2", PARK),
    "smol-pin-aa": ("smol", SMOL),
    # Variants of rt2 (src/rt2/x_sleep.rs)
    "rt2-futex": ("rt2", {**PARK, "X_RT2_SLEEP": "futex"}),
    "rt2-read": ("rt2", {**PARK, "X_RT2_SLEEP": "read"}),
    "rt2-noreg": ("rt2", {**PARK, "X_RT2_NOREG": "1"}),
    # The other way round: smol after some timers sleeps in epoll. And the same timers for rt2.
    "smol-pin-timers": ("smol", {**SMOL, "X_PRE_TIMER": "1"}),
    "rt2-park-timers": ("rt2", {**PARK, "X_PRE_TIMER": "1"}),
    # Both with the notifier on one CPU (far: another core; sib: the sibling of 3), and both with a stamp on its own lines.
    "rt2-park@far": ("rt2", {**PARK, "X_NOTIFIER_CPU": FAR}),
    "smol-pin@far": ("smol", {**SMOL, "X_NOTIFIER_CPU": FAR}),
    "rt2-park@sib": ("rt2", {**PARK, "X_NOTIFIER_CPU": SIB}),
    "smol-pin@sib": ("smol", {**SMOL, "X_NOTIFIER_CPU": SIB}),
    "rt2-park+stamp": ("rt2", {**PARK, "X_STAMP": "own"}),
    "smol-pin+stamp": ("smol", {**SMOL, "X_STAMP": "own"}),
}
del TRIALS["smol-local"], TRIALS["tokio-base"]
COUNTED = ["rt2-park", "rt2-futex", "rt2-read", "smol-pin", "smol-pin-timers"]
# (a, b): a over b, paired by repetition
PAIRS = [("rt2-park", "smol-pin"), ("rt2-park", "rt2-park-aa"), ("smol-pin", "smol-pin-aa"),
         ("rt2-futex", "smol-pin"), ("rt2-read", "smol-pin"), ("rt2-noreg", "smol-pin"),
         ("smol-pin-timers", "smol-pin"), ("rt2-park", "smol-pin-timers"), ("rt2-park-timers", "smol-pin-timers"),
         ("rt2-park@far", "smol-pin@far"), ("rt2-park@sib", "smol-pin@sib"), ("rt2-park+stamp", "smol-pin+stamp")]


def run(trial, warm, measure, out, prefix=()):
    rt, env = TRIALS[trial]
    cmd = [*prefix, EXE, rt, "wake", str(warm), str(measure), str(out)]
    p = subprocess.run(cmd, env={**os.environ, **env}, capture_output=True, text=True, timeout=120)
    if p.returncode != 0:
        print(f"FAILED {TAG} {trial}: exit {p.returncode}: {p.stderr.strip()[-600:]}", flush=True)
        return None
    r = json.loads(Path(out).read_text())
    for who in ("notifier", "owner"):
        m = re.search(rf"^x-{who} (.*)$", p.stderr, re.M)
        r[who] = dict(x.split("=", 1) for x in m[1].split()) if m else {}
    return r


def times():
    for rep in range(1, REPS + 1):
        todo = list(TRIALS)
        random.Random(f"{TAG}-{rep}").shuffle(todo)
        for t in todo:
            f = OUT / f"run.{t}.{rep}.json"
            r = run(t, WARM, MEASURE, f)
            if r:
                f.write_text(json.dumps(r))
                n, o = r["notifier"], r["owner"]
                print(f"RUN {TAG} {t} rep {rep} p50 {r['p50']} p99 {r['p99']} p999 {r['p999']} n {r['count']} slept {int(o['vcsw']) / int(o['wakes']):.3f} "
                      f"parks {int(o['parks']) / int(o['wakes']):.3f} cpu_ms {r['cpu_ms']} notifier cpu {int(n['cpu_us']) * 1000 / int(o['wakes']):.0f} ns/wake on {n['cpus']}", flush=True)


def counts():
    """Kernel calls by thread: strace, one file per thread. Then perf trace as a second count, if it is there."""
    for t in COUNTED:
        d = OUT / f"strace.{t}"
        d.mkdir(parents=True, exist_ok=True)
        r = run(t, 0.2, 1.5, OUT / f"strace.{t}.json", ("strace", "-ff", "-qq", "-o", str(d / "t")))
        if not r:
            continue
        wakes = int(r["owner"]["wakes"])
        print(f"\nCOUNT {TAG} {t}: {wakes} wakes under strace, slept {int(r['owner']['vcsw']) / wakes:.3f}, parks {int(r['owner']['parks']) / wakes:.3f}, p50 {r['p50']} ns")
        for f in sorted(d.iterdir()):
            tid = f.name.split(".")[-1]
            who = "owner" if tid == r["owner"]["tid"] else "notifier" if tid == r["notifier"]["tid"] else f"other {tid}"
            c = Counter()
            for line in f.read_text(errors="replace").splitlines():
                m = re.match(r"(\w+)\(", line)
                if m:
                    kind = re.search(r"FUTEX_(WAIT|WAKE)\w*", line)
                    failed = re.search(r"= -1 (E\w+)", line)
                    c[m[1] + (f" {kind[1].lower()}" if kind else "") + (f" {failed[1]}" if failed else "")] += 1
            if sum(c.values()) >= wakes * 0.01:
                print(f"  {who:12} " + ", ".join(f"{k} {n / wakes:.3f}" for k, n in c.most_common(8)))
        sys.stdout.flush()
    for t in COUNTED:
        rt, env = TRIALS[t]
        f = OUT / f"perf.{t}.txt"
        cmd = ["sudo", "env", *(f"{k}={v}" for k, v in env.items()), "perf", "trace", "-s", "-o", str(f), "--", EXE, rt, "wake", "0.2", "1.5", str(OUT / f"perf.{t}.json")]
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
            m = re.search(r"^x-owner .*wakes=(\d+)", p.stderr, re.M)
            if p.returncode or not m:
                print(f"perf trace {t}: not done: exit {p.returncode} {p.stderr.strip()[-300:]}", flush=True)
                continue
            print(f"\nPERF {TAG} {t}: {m[1]} wakes")
            for line in subprocess.run(["sudo", "cat", str(f)], capture_output=True, text=True).stdout.splitlines():
                w = line.split()
                if re.match(r"\s*\S.* \(\d+\), \d+ events", line):
                    print("  " + line.strip())
                elif len(w) > 3 and w[1].isdigit() and int(w[1]) >= int(m[1]) * 0.01:
                    print(f"      {w[0]} {int(w[1]) / int(m[1]):.3f} (errors {w[2]})")
        except (OSError, subprocess.TimeoutExpired) as e:
            print(f"perf trace {t}: not done: {e}", flush=True)


def spread(v, d=3):
    return f"{statistics.median(v):.{d}f} ({min(v):.{d}f}-{max(v):.{d}f})" if v else "-"


def table():
    got = {}
    for f in OUT.glob("run.*.json"):
        t, rep = f.name.removeprefix("run.").removesuffix(".json").rsplit(".", 1)
        got.setdefault(t, {})[int(rep)] = json.loads(f.read_text())
    print(f"TABLE {TAG}: us, median of the runs (lowest-highest); slept = times the owner gave up its CPU over wakes")
    for t in TRIALS:
        rows = got.get(t, {}).values()
        if not rows:
            continue
        cpus = Counter()
        for r in rows:
            for x in r["notifier"]["cpus"].split(","):
                c, n = x.split(":")
                cpus[c] += int(n)
        total = sum(cpus.values())
        slept = [int(r["owner"]["vcsw"]) / int(r["owner"]["wakes"]) for r in rows]
        parks = [int(r["owner"]["parks"]) / int(r["owner"]["wakes"]) for r in rows]
        ncpu = [int(r["notifier"]["cpu_us"]) / int(r["owner"]["wakes"]) for r in rows]
        print(f"{t:22} n {len(rows):2} p50 {spread([r['p50'] / 1000 for r in rows]):22} p99 {spread([r['p99'] / 1000 for r in rows], 2):22} slept {spread(slept, 2):18}"
              f" parks {statistics.median(parks):.2f} notifier {statistics.median(ncpu):.2f} us/wake, on " + " ".join(f"{c}:{100 * n / total:.0f}%" for c, n in sorted(cpus.items())))
    print(f"\nPAIRED {TAG}: by repetition, median (lowest-highest)")
    for a, b in PAIRS:
        both = sorted(set(got.get(a, {})) & set(got.get(b, {})))
        line = f"{a + ' / ' + b:44}"
        for k in ("p50", "p99"):
            line += f" {k} ratio {spread([got[a][i][k] / got[b][i][k] for i in both]):22} diff ns {spread([got[a][i][k] - got[b][i][k] for i in both], 0):20}"
        print(line)
    # The rule: a variant stands on this machine if it closes at least half of the paired p50 gap.
    base = {i: got["rt2-park"][i]["p50"] - got["smol-pin"][i]["p50"] for i in got.get("rt2-park", {}) if i in got.get("smol-pin", {})}
    gap = statistics.median(base.values()) if base else 0
    print(f"\nRULE {TAG}: gap of rt2-park to smol-pin at p50 {gap:.0f} ns")
    for t in TRIALS:
        if t in ("rt2-park-aa", "rt2-futex", "rt2-read", "rt2-noreg") and base:
            closed = [got["rt2-park"][i]["p50"] - got[t][i]["p50"] for i in base if i in got.get(t, {})]
            if closed:
                share = statistics.median(closed) / gap if gap > 0 else float("nan")
                print(f"  {t:22} saves {spread(closed, 0)} ns, {100 * share:.0f}% of the gap: {'STANDS' if share >= 0.5 else 'does not stand'}")
    # Placement and the stamp change both sides, so what counts is how much smaller the gap is under the same condition.
    for c in ("@far", "@sib", "+stamp"):
        a, b = got.get("rt2-park" + c, {}), got.get("smol-pin" + c, {})
        saved = [base[i] - (a[i]["p50"] - b[i]["p50"]) for i in base if i in a and i in b]
        if saved and gap > 0:
            share = statistics.median(saved) / gap
            print(f"  both {c:17} gap smaller by {spread(saved, 0)} ns, {100 * share:.0f}%: {'STANDS' if share >= 0.5 else 'does not stand'}")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    what = sys.argv[1] if len(sys.argv) == 2 else ""
    if what not in ("times", "counts", "table"):
        sys.exit(__doc__)
    {"times": times, "counts": counts, "table": table}[what]()

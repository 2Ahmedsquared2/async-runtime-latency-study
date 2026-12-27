#!/usr/bin/env python3
"""Scratch: does the CPU of the waking thread (the notifier) explain the slow tail of an awake wake, and the gap of a sleeping rt2
to a sleeping smol when the notifier is on the sibling CPU?

Usage: x_wake.py times | counts | table
Env: X_MACHINE (a tag), X_REPS (10), X_WARM_S (0.2), X_MEASURE_S (1), X_OUT (target/x-wake)
Times and counts come from separate runs: counting kernel calls slows the program.

Every trial runs with the notifier free, on the sibling of the runtime's CPU 3 (@sib) and on another core (@far), in mixed order.

RULES, fixed before the first run.
(a) Placement stands on a machine if p99 of rt2-base@sib is at least 1.3 times that of rt2-base@far (median of the ratios paired by
    repetition). The copy and the two rivals are printed beside it and do not decide. If the sibling is the faster place, the rule fails.
(b) The kind of sleep explains the gap on the sibling if rt2-futex@sib closes at least half of the paired p50 gap of rt2-park@sib to
    smol-pin@sib. The same measure for rt2-read@sib. A machine with no gap (0 or less) has nothing to explain and does not count for (b).
Each needs three of four machines. With fewer that count: all but one of them, and at least two must count.
A machine where CPU 3 has no sibling is reported as such and does not count.

ROUND 2 (X_ONLY=asleep), fixed before it runs. Round 1 got no Xeon 6975P-C, the model on which rt2-park@sib took 5.7 us and smol-pin@sib
1.7. Its gaps on the sibling were 0.4 to 0.6 us, so the large gap is still open. Eight machines are asked for. Only those where the paired
gap on the sibling is at least 2 us count, and rule (b) with its counting is applied to them unchanged. All eight are reported.
fast = share of samples up to 3.5 us, to see whether the runs mix a fast and a slow kind of wake.
"""
import json, os, random, re, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

OUT = Path(os.environ.get("X_OUT", "target/x-wake"))
TAG = "m" + os.environ.get("X_MACHINE", "0")
REPS = int(os.environ.get("X_REPS", "10"))
WARM, MEASURE = os.environ.get("X_WARM_S", "0.2"), os.environ.get("X_MEASURE_S", "1")
EXE = "target/release/async-runtime-latency"
PARK = {"ARL_KNOBS": '{"idle":"park","pin_core":3}'}
BASE = {"ARL_KNOBS": '{"pin_core":3}'}
SMOL = {"ARL_SMOL_PIN_CORE": "3"}


def sibling():
    """The other CPU of the core that CPU 3 is on, or None."""
    f = Path("/sys/devices/system/cpu/cpu3/topology/thread_siblings_list")
    if not f.exists():
        return None
    found = set()
    for part in f.read_text().strip().split(","):
        a, _, b = part.partition("-")
        found |= set(range(int(a), int(b or a) + 1))
    return min(found - {3}, default=None)


SIB = sibling()
FAR = 2 if SIB == 0 else 0
PLACES = {"": None, "@far": FAR} | ({"@sib": SIB} if SIB is not None else {})

# name: runtime, environment (as in scripts/rt2_trials.py; X_* chooses a scratch variant)
AWAKE = {
    "rt2-base": ("rt2", BASE),
    "rt2-base-aa": ("rt2", BASE),
    "tokio-ct-awake": ("tokio-knob", {"ARL_KNOBS": '{"flavor":"current_thread","pin_core":3,"spinner_us":"forever"}'}),
    "smol-spin-helper": ("smol", {**SMOL, "ARL_KNOBS": '{"local_executor":true,"awake":"helper"}'}),
}
ASLEEP = {
    "rt2-park": ("rt2", PARK),
    "rt2-park-aa": ("rt2", PARK),
    "smol-pin": ("smol", SMOL),
    "smol-pin-aa": ("smol", SMOL),
    "rt2-futex": ("rt2", {**PARK, "X_RT2_SLEEP": "futex"}),
    "rt2-read": ("rt2", {**PARK, "X_RT2_SLEEP": "read"}),
    "smol-pin-timers": ("smol", {**SMOL, "X_PRE_TIMER": "1"}),
}
TRIALS = {t + p: (rt, env if cpu is None else {**env, "X_NOTIFIER_CPU": str(cpu)})
          for t, (rt, env) in (AWAKE | ASLEEP).items() for p, cpu in PLACES.items()
          if os.environ.get("X_ONLY") != "asleep" or (t in ASLEEP and p)}
COUNTED = [t + "@sib" for t in ("rt2-park", "rt2-futex", "rt2-read", "smol-pin", "smol-pin-timers") if SIB is not None]
# (a, b): a over b, paired by repetition
PAIRS = [(t + "@sib", t + "@far") for t in (*AWAKE, *ASLEEP)]
PAIRS += [(a + p, b + p) for p in PLACES for a, b in (
    ("rt2-base", "rt2-base-aa"), ("rt2-base", "tokio-ct-awake"), ("rt2-base", "smol-spin-helper"),
    ("rt2-park", "rt2-park-aa"), ("smol-pin", "smol-pin-aa"), ("rt2-park", "smol-pin"), ("rt2-futex", "smol-pin"),
    ("rt2-read", "smol-pin"), ("rt2-park", "smol-pin-timers"))]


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
    print(f"PLACES {TAG}: runtime on 3, sibling {SIB if SIB is not None else 'NONE: this machine does not count'}, other core {FAR}", flush=True)
    for rep in range(1, REPS + 1):
        todo = list(TRIALS)
        random.Random(f"{TAG}-{rep}").shuffle(todo)
        for t in todo:
            f = OUT / f"run.{t}.{rep}.json"
            r = run(t, WARM, MEASURE, f)
            if r:
                f.write_text(json.dumps(r))
                n, o = r["notifier"], r["owner"]
                print(f"RUN {TAG} {t} rep {rep} p10 {o['p10']} p25 {o['p25']} p50 {r['p50']} p75 {o['p75']} p90 {o['p90']} p99 {r['p99']} p999 {r['p999']} "
                      f"over1400 {100 * float(o['over']):.3f}% n {r['count']} slept {int(o['vcsw']) / int(o['wakes']):.3f} owner on {o['cpu']} "
                      f"notifier {int(n['cpu_us']) * 1000 / int(o['wakes']):.0f} ns/wake vcsw {int(n['vcsw']) / int(o['wakes']):.3f} "
                      f"on {n['cpus']} first {n['first']} last {n['last']} moves {n['moves']}", flush=True)


def counts():
    """Kernel calls by thread, notifier on the sibling: strace, one file per thread. Then perf trace as a second count, if it is there."""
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

    def paired(a, b, how):
        return [how(got[a][i], got[b][i]) for i in sorted(set(got.get(a, {})) & set(got.get(b, {})))]

    print(f"TABLE {TAG}: us, median of the runs (lowest-highest); over = share of samples above 1.4 us; high = runs with a p99 above 1.4 us")
    for t in TRIALS:
        rows = list(got.get(t, {}).values())
        if not rows:
            continue
        cpus = Counter()
        for r in rows:
            for x in r["notifier"]["cpus"].split(","):
                c, n = x.split(":")
                cpus[c] += int(n)
        total = sum(cpus.values())
        slept = statistics.median(int(r["owner"]["vcsw"]) / int(r["owner"]["wakes"]) for r in rows)
        ncpu = statistics.median(int(r["notifier"]["cpu_us"]) / int(r["owner"]["wakes"]) for r in rows)
        over = [100 * float(r["owner"]["over"]) for r in rows]
        print(f"{t:22} n {len(rows):2} p50 {spread([r['p50'] / 1000 for r in rows]):22} p99 {spread([r['p99'] / 1000 for r in rows], 2):20} over% {spread(over, 2):22}"
              f" fast% {spread([100 * float(r['owner']['fast']) for r in rows], 1):18} high {sum(r['p99'] > 1400 for r in rows):2} slept {slept:.2f} notifier {ncpu:.2f} us/wake, on " + " ".join(f"{c}:{100 * n / total:.0f}%" for c, n in sorted(cpus.items())))
    print(f"\nFREE {TAG}: the awake runs with a free notifier, by p99: most used CPU and its share, first and last CPU, moves")
    for t in AWAKE:
        for i, r in sorted(got.get(t, {}).items(), key=lambda x: x[1]["p99"]):
            n = r["notifier"]
            seen = {int(c): int(k) for c, k in (x.split(":") for x in n["cpus"].split(","))}
            top = max(seen, key=seen.get)
            print(f"  {t:18} rep {i:2} p50 {r['p50']:5} p99 {r['p99']:5} over {100 * float(r['owner']['over']):6.3f}% sibling {100 * seen.get(SIB, 0) / sum(seen.values()):5.1f}%"
                  f" top {top}:{100 * seen[top] / sum(seen.values()):.0f}% first {n['first']} last {n['last']} moves {n['moves']}")
    print(f"\nPAIRED {TAG}: by repetition, median (lowest-highest)")
    for a, b in PAIRS:
        line = f"{a + ' / ' + b:40}"
        for k in ("p50", "p99"):
            line += f" {k} ratio {spread(paired(a, b, lambda x, y: x[k] / y[k])):22} diff ns {spread(paired(a, b, lambda x, y: x[k] - y[k]), 0):22}"
        print(line)
    if SIB is None:
        print(f"\nRULE {TAG}: CPU 3 has no sibling, this machine does not count")
        return
    print()
    for t in AWAKE:
        v = paired(t + "@sib", t + "@far", lambda x, y: x["p99"] / y["p99"])
        if v:
            m = statistics.median(v)
            says = "PLACEMENT STANDS" if m >= 1.3 else "does not stand, the sibling is the faster place" if m < 1 else "does not stand"
            print(f"RULE A {TAG} {t:18} p99 sibling over other core {spread(v)}: {says}{' (decides)' if t == 'rt2-base' else ''}")
    for p in PLACES:
        gaps = paired("rt2-park" + p, "smol-pin" + p, lambda x, y: x["p50"] - y["p50"])
        if not gaps:
            continue
        gap = statistics.median(gaps)
        print(f"RULE B {TAG} {p or 'free'}: gap of rt2-park to smol-pin at p50 {spread(gaps, 0)} ns{' (decides)' if p == '@sib' else ''}{'' if gap > 0 else ': no gap, does not count'}")
        for t in ("rt2-park-aa", "rt2-futex", "rt2-read"):
            closed = paired("rt2-park" + p, t + p, lambda x, y: x["p50"] - y["p50"])
            if closed and gap > 0:
                share = statistics.median(closed) / gap
                print(f"  {t:14} saves {spread(closed, 0)} ns, {100 * share:.0f}% of the gap: {'STANDS' if share >= 0.5 else 'does not stand'}")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    what = sys.argv[1] if len(sys.argv) == 2 else ""
    if what not in ("times", "counts", "table"):
        sys.exit(__doc__)
    {"times": times, "counts": counts, "table": table}[what]()

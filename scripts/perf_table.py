#!/usr/bin/env python3
"""Where the time of the server core goes: the tables of scripts/perf_profile.sh.

Usage: perf_table.py --hz N [--json FILE] [--no-calls] DIR TRIAL...
N is the rate at which the core was sampled: one sample stands for 1000/N ms. FILE gets the samples of each row and what else
scripts/floor_table.py reads. With --no-calls there was no second run, and the table of calls is left out.

DIR holds for each trial
  TRIAL.perf        `perf script -F comm,tid,ip,sym,dso` of the server's core, with call chains
  TRIAL.json        the line that ARL_TPUT_MODE=fixed printed for the same run
  TRIAL.calls.json  the same of a second run, with the build that counts kernel calls

A sample goes to one row, by its call chain:
  - a symbol that perf could not name is `unknown`, whatever called it. It is never added to another row;
  - what another program did on this core is `other processes`, with or without a name. Only its software interrupts are not;
  - software interrupts come before the call they run in. On loopback a send runs the receive path of the peer inside itself, so
    this row holds the peer's half of the TCP work, and `kernel send` only the server's;
  - the core is idle only while it is in a halt, an mwait or the idle poll. What else the kernel's idle loop does is work,
    mostly the switch to the thread that was woken: `idle loop and wake-up`;
  - user code belongs to the innermost function that is the runtime's or the program's; what std and core do counts for their caller;
  - what no rule places is `other kernel` or `other user code`, and its most frequent functions are listed.
Shares are of the samples in which the core was not idle, and the time of a row is that of its own samples. /proc/stat is a second
clock, and the two can differ by a lot on a core that sleeps often: both are printed, and the share outside the kernel over both.

A trial that cannot be read is a line `FAILED <trial>: <why>` on stderr. The others get their tables, and the status is 1.
"""
import argparse, collections, json, os, re, sys

ROWS = ("kernel send", "kernel receive", "softirq", "epoll", "call entry", "idle loop and wake-up", "other kernel", "runtime", "program",
        "other user code", "other processes", "unknown")
# The server's thread, as src/tput/calls.rs knows it, and the kernel's own: the idle task and the one for software interrupts.
OURS = re.compile(r"^(tput-|tokio-|swapper|ksoftirqd/)")
USER = ("runtime", "program", "other user code")
FRAME = re.compile(r"^\s+([0-9a-f]+)\s+(.*?)\s+\((.*)\)$")
SOFTIRQ = re.compile(r"^(__do_softirq|do_softirq|handle_softirqs|__softirqentry_text_start|net_rx_action|run_ksoftirqd)")
CALLS = (("kernel send", re.compile(r"sys_sendto|sys_writev|sock_write_iter|sock_sendmsg|tcp_sendmsg")),
         ("kernel receive", re.compile(r"sys_recvfrom|sys_readv|sock_read_iter|sock_recvmsg|tcp_recvmsg")),
         ("epoll", re.compile(r"epoll|^ep_")))
# The functions that hold the halt itself: `default_idle` where the kernel inlines it, but not `default_idle_call` around it.
IDLE = re.compile(r"^((pv_native_safe_halt|native_safe_halt|native_halt|default_idle|poll_idle|cpu_do_idle)(\.|$)|intel_idle|mwait_idle|acpi_idle|acpi_safe_halt)")
IDLE_LOOP = re.compile(r"^(do_idle|cpu_startup_entry|cpuidle_|default_idle|intel_idle|acpi_idle|pv_native_safe_halt|native_safe_halt)")
ENTRY = re.compile(r"^(entry_SYSCALL|do_syscall_64|x64_sys_call|syscall_|__syscall|exit_to_user_mode|el0|invoke_syscall|do_el0_svc)")
STUB = re.compile(r"^(__)?(libc_)?(recv|send|readv|epoll_wait|epoll_pwait|syscall|internal_syscall_cancel|syscall_cancel)(@.*|_arch.*)?$")
RUNTIME = re.compile(r"^(tokio|mio)::|^async_runtime_latency::rt2::")
PROGRAM = re.compile(r"^async_runtime_latency::")
# perf records the whole life of the program and wall_ms is a part of it, so a recording with fewer samples than that has lost some.
# What is outside that part is short (under 0.1% of a profile of 20 s), so one with many more holds samples twice, or those of another run.
WHOLE, TOO_MANY = 0.98, 1.1
# What the tables and --json read of a record, and of its calls.
RECORD = ("wall_ms", "server_cpu_ms", "offered", "achieved", "echoes", "p99", "lost", "valid")
COUNTED = ("waiting", "reads", "reads_empty", "writes", "epolls")


def samples(text):
    """The thread of each sample and its call chain, innermost first: [(in the kernel, symbol)]. The chain is empty when perf gave no frame."""
    chain = thread = None
    for line in text.splitlines():
        if not line.strip():
            if chain is not None:
                yield thread, chain
            chain = None
        elif not line[0].isspace():
            chain, thread = [], line
        elif chain is not None:
            m = FRAME.match(line)
            if not m:
                raise ValueError(f"not a line of perf script: {line!r}")
            chain.append((int(m[1], 16) >> 63 == 1, re.sub(r"\+0x[0-9a-f]+$", "", m[2])))
    if chain is not None:
        yield thread, chain


def owner(symbol):
    """The path a Rust symbol starts with: `<&mut tokio::x as core::y>::z` is tokio's."""
    return re.sub(r"^(<|&|\*|mut |const |dyn )+", "", symbol)


def row(thread, chain):
    kernel, leaf = chain[0]
    if not OURS.match(thread):
        return "softirq" if leaf != "[unknown]" and any(k and SOFTIRQ.match(s) for k, s in chain) else "other processes"
    if leaf == "[unknown]":
        return "unknown"
    if kernel:
        names = [s for k, s in chain if k]
        if any(SOFTIRQ.match(s) for s in names):
            return "softirq"
        for name, rule in CALLS:
            if any(rule.search(s) for s in names):
                return name
        if IDLE.match(leaf):
            return "idle"
        if any(IDLE_LOOP.match(s) for s in names):
            return "idle loop and wake-up"
        return "call entry" if ENTRY.match(leaf) else "other kernel"
    if STUB.match(leaf):
        return "call entry"
    for _, s in chain:
        s = owner(s)
        if RUNTIME.match(s):
            return "runtime"
        if PROGRAM.match(s):
            return "program"
    return "other user code"


def record(d, name, keys):
    with open(os.path.join(d, name)) as f:
        run = json.load(f)
    if not isinstance(run, dict):
        raise ValueError(f"{name} is not a record")
    if gone := [k for k in keys if run.get(k) is None and (k != "calls" or k not in run)]:   # calls is null in a build that counts none
        raise ValueError(f"{name} has no {', '.join(gone)}")
    return run


def read(d, trial, hz, counted):
    """The samples of each row, the innermost functions of each row, the profiled run and the one that counted, or None, and the number of
    samples without a frame, which are in no row."""
    with open(os.path.join(d, trial + ".perf")) as f:
        rows, leaves, bare = collections.Counter(), collections.defaultdict(collections.Counter), 0
        for thread, chain in samples(f.read()):
            if not chain:
                bare += 1
                continue
            r = row(thread, chain)
            rows[r] += 1
            leaves[r][chain[0][1]] += 1
    run = record(d, trial + ".json", RECORD)
    calls = record(d, trial + ".calls.json", (*RECORD, "calls")) if counted else None
    n = sum(rows.values())
    if n == rows["idle"]:
        raise ValueError("no sample in which the core was busy")
    found = f"{n} samples in {run['wall_ms']} ms at {hz} a second" + (f", and {bare} without a frame" if bare else "")
    if n * 1000 < WHOLE * hz * run["wall_ms"]:
        raise ValueError(f"samples are missing: {found}")
    if (n + bare) * 1000 > TOO_MANY * hz * run["wall_ms"]:
        raise ValueError(f"too many samples: {found}")
    if not run["server_cpu_ms"]:
        raise ValueError("no time of the server core in /proc/stat")
    if counted and not calls["calls"]:
        raise ValueError("the second run is not from the build that counts calls")
    if counted and (gone := [k for k in COUNTED if k not in calls["calls"]]):
        raise ValueError(f"the calls of {trial}.calls.json have no {', '.join(gone)}")
    return rows, leaves, run, calls, bare


def table(head, lines):
    print("| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for l in lines:
        print("| " + " | ".join(l) + " |")
    print()


def top(functions):
    return ", ".join(f"{s} {n}" for s, n in functions.most_common(6)) or "none"


def report(got, ms, counted):
    """Print the tables. `got` holds what read() gave for each trial, `ms` is the time that one sample stands for."""
    busy = {t: sum(g[0].values()) - g[0]["idle"] for t, g in got.items()}
    outside = {t: sum(g[0][r] for r in USER) for t, g in got.items()}
    part = lambda t, n: f"{100 * n / busy[t]:.1f}"
    echo = lambda t, time: f"{time * 1e6 / got[t][2]['echoes'] if got[t][2]['echoes'] else 0:.0f}"
    print("Share of the busy samples of the server core, in percent\n")
    lines = [[r, *(part(t, g[0][r]) for t, g in got.items())] for r in ROWS]
    lines += [["**outside the kernel**", *(f"**{part(t, outside[t])}**" for t in got)],
              ["the same if all unknown were too", *(part(t, outside[t] + g[0]["unknown"]) for t, g in got.items())],
              ["busy samples", *(str(busy[t]) for t in got)], ["idle samples", *(str(g[0]["idle"]) for g in got.values())]]
    table(["", *got], lines)
    print("Nanoseconds of the server core for one echo, by the samples of each row\n")
    lines = [[r, *(echo(t, g[0][r] * ms) for t, g in got.items())] for r in ROWS]
    lines += [["all", *(echo(t, busy[t] * ms) for t in got)], ["all by /proc/stat", *(echo(t, g[2]["server_cpu_ms"]) for t, g in got.items())]]
    table(["", *got], lines)
    print("The two clocks of the server core in ms, and the share outside the kernel in percent of the larger and of the smaller busy time\n")
    lines = []
    for t, g in got.items():
        by_samples, by_stat = busy[t] * ms, g[2]["server_cpu_ms"]
        small, large = sorted((by_samples, by_stat))
        shares = (outside[t] / large, outside[t] / small, (outside[t] + g[0]["unknown"]) / small)
        lines.append([t, *(str(round(x)) for x in (by_samples, by_stat, by_stat - by_samples, g[0]["idle"] * ms)), *(f"{100 * ms * s:.1f}" for s in shares)])
    table(["", "busy by samples", "busy by /proc/stat", "gap", "idle by samples", "outside, of the larger", "outside, of the smaller",
           "the smaller, with all unknown"], lines)
    if counted:
        print("Messages that a read found waiting, in percent of the reads that found any, and calls for one echo\n")
        lines = []
        for t, (_, _, _, run, _) in got.items():
            c, w = run["calls"], run["calls"]["waiting"]
            parts, n, e = [sum(w[:1]), sum(w[1:2]), sum(w[2:4]), sum(w[4:])], sum(w) or 1, run["echoes"] or 1
            lines.append([t, *(f"{100 * p / n:.1f}" for p in parts), *(f"{c[k] / e:.2f}" for k in ("reads", "reads_empty", "writes", "epolls"))])
        table(["", "1", "2", "3 to 4", "more", "reads", "of them empty", "writes", "epoll_wait"], lines)
    print("The two runs of each trial: the profiled one, and the one that counted\n" if counted else "The profiled run of each trial\n")
    lines = [[f"{t}{x}", *(f"{r[k]:,.0f}" for k in ("offered", "achieved")), str(r["lost"]), f"{r['p99'] / 1000:.0f}", f"{r['server_cpu_ms']} of {r['wall_ms']}", "yes" if r["valid"] else "**no**"]
             for t, g in got.items() for x, r in (("", g[2]), (", counted", g[3])) if r]
    table(["", "offered", "achieved", "lost", "p99, us", "server core, ms", "generator on time"], lines)
    # Another kernel may halt in a function that IDLE does not know. It would be the first name of the second line.
    for t, (_, leaves, _, _, bare) in got.items():
        if bare:
            print(f"{t}: {bare} samples without a frame are in no row")
        print(f"{t}, functions of the idle samples: {top(leaves['idle'])}")
        print(f"{t}, functions of the idle loop and wake-up: {top(leaves['idle loop and wake-up'])}")
        left = collections.Counter({f"{s} ({r})": n for r in ("other kernel", "other user code") for s, n in leaves[r].items()})
        if left:
            print(f"{t}, placed by no rule: {top(left)}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--hz", type=int, required=True)
    p.add_argument("--json")
    p.add_argument("--no-calls", action="store_true")
    p.add_argument("dir")
    p.add_argument("trial", nargs="+")
    a = p.parse_args()
    if a.hz < 1:
        p.error("--hz is not a number above 0")
    ms, got = 1000 / a.hz, {}
    for t in a.trial:
        try:
            got[t] = read(a.dir, t, a.hz, not a.no_calls)
        except (OSError, ValueError) as e:
            print(f"FAILED {t}: {e}", file=sys.stderr)
    if a.json:
        with open(a.json, "w") as f:
            json.dump({t: {"rows": {r: rows[r] for r in ROWS}, "busy": sum(rows.values()) - rows["idle"], "idle": rows["idle"], "sample_ms": ms,
                           **{k: run[k] for k in ("server_cpu_ms", "offered", "achieved", "p99", "lost", "valid")}} for t, (rows, _, run, *_) in got.items()}, f)
    if got:
        report(got, ms, not a.no_calls)
    return 0 if len(got) == len(set(a.trial)) else 1


if __name__ == "__main__":
    sys.exit(main())

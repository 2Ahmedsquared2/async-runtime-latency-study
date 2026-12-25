#!/usr/bin/env python3
"""Where the time of the server core goes: the tables of scripts/perf_profile.sh.

Usage: perf_table.py [--json FILE] DIR TRIAL...
FILE gets the samples of each row, for scripts/floor_table.py.

DIR holds for each trial
  TRIAL.perf        `perf script -F comm,tid,ip,sym,dso` of the server's core, with call chains
  TRIAL.json        the line that ARL_TPUT_MODE=fixed printed for the same run
  TRIAL.calls.json  the same of a second run, with the build that counts kernel calls

A sample goes to one row, by its call chain:
  - a symbol that perf could not name is `unknown`, whatever called it. It is never added to another row;
  - what another program did on this core is `other processes`, with or without a name. Only its software interrupts are not;
  - software interrupts come before the call they run in. On loopback a send runs the receive path of the peer inside itself, so
    this row holds the peer's half of the TCP work, and `kernel send` only the server's;
  - user code belongs to the innermost function that is the runtime's or the program's; what std and core do counts for their caller;
  - what no rule places is `other kernel` or `other user code`, and its most frequent functions are listed.
Shares are of the samples in which the core was not idle.
"""
import collections, json, os, re, sys

ROWS = ("kernel send", "kernel receive", "softirq", "epoll", "call entry", "other kernel", "runtime", "program", "other user code", "other processes", "unknown")
# The server's thread, as src/tput/calls.rs knows it, and the kernel's own: the idle task and the one for software interrupts.
OURS = re.compile(r"^(tput-|tokio-|swapper|ksoftirqd/)")
USER = ("runtime", "program", "other user code")
FRAME = re.compile(r"^\s+([0-9a-f]+)\s+(.*?)\s+\((.*)\)$")
SOFTIRQ = re.compile(r"^(__do_softirq|do_softirq|handle_softirqs|__softirqentry_text_start|net_rx_action|run_ksoftirqd)")
CALLS = (("kernel send", re.compile(r"sys_sendto|sys_writev|sock_write_iter|sock_sendmsg|tcp_sendmsg")),
         ("kernel receive", re.compile(r"sys_recvfrom|sys_readv|sock_read_iter|sock_recvmsg|tcp_recvmsg")),
         ("epoll", re.compile(r"epoll|^ep_")),
         ("idle", re.compile(r"^(do_idle|cpu_startup_entry|cpuidle_|default_idle|intel_idle|acpi_idle|pv_native_safe_halt|native_safe_halt)")))
ENTRY = re.compile(r"^(entry_SYSCALL|do_syscall_64|x64_sys_call|syscall_|__syscall|exit_to_user_mode|el0|invoke_syscall|do_el0_svc)")
STUB = re.compile(r"^(__)?(libc_)?(recv|send|readv|epoll_wait|epoll_pwait|syscall|internal_syscall_cancel|syscall_cancel)(@.*|_arch.*)?$")
RUNTIME = re.compile(r"^(tokio|mio)::|^async_runtime_latency::rt2::")
PROGRAM = re.compile(r"^async_runtime_latency::")


def samples(text):
    """The thread of each sample and its call chain, innermost first: [(in the kernel, symbol)]."""
    chain = thread = None
    for line in text.splitlines():
        if not line.strip():
            if chain:
                yield thread, chain
            chain = None
        elif not line[0].isspace():
            chain, thread = [], line
        elif chain is not None:
            m = FRAME.match(line)
            if not m:
                raise ValueError(f"not a line of perf script: {line!r}")
            chain.append((int(m[1], 16) >> 63 == 1, re.sub(r"\+0x[0-9a-f]+$", "", m[2])))
    if chain:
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


def read(d, trial):
    with open(os.path.join(d, trial + ".perf")) as f:
        rows, left = collections.Counter(), collections.Counter()
        for thread, chain in samples(f.read()):
            r = row(thread, chain)
            rows[r] += 1
            if r in ("other kernel", "other user code"):
                left[f"{chain[0][1]} ({r})"] += 1
    with open(os.path.join(d, trial + ".json")) as f:
        run = json.load(f)
    with open(os.path.join(d, trial + ".calls.json")) as f:
        calls = json.load(f)
    if not sum(rows.values()) - rows["idle"]:
        raise ValueError(f"{trial}: no sample in which the core was busy")
    if not calls["calls"]:
        raise ValueError(f"{trial}: the second run is not from the build that counts calls")
    return rows, left, run, calls


def table(head, lines):
    print("| " + " | ".join(head) + " |\n|" + "---|" * len(head))
    for l in lines:
        print("| " + " | ".join(l) + " |")
    print()


def main(a):
    to = None
    if a[:1] == ["--json"]:
        to, a = a[1:2], a[2:]
    if len(a) < 2:
        sys.exit(__doc__)
    try:
        got = {t: read(a[0], t) for t in a[1:]}
    except (OSError, ValueError) as e:
        sys.exit(f"error: {e}")
    busy = {t: sum(g[0].values()) - g[0]["idle"] for t, g in got.items()}
    if to:
        with open(to[0], "w") as f:
            json.dump({t: {"rows": {r: g[0][r] for r in ROWS}, "busy": busy[t], "idle": g[0]["idle"], "valid": g[2]["valid"]} for t, g in got.items()}, f)
    part = lambda t, names: 100 * sum(got[t][0][n] for n in names) / busy[t]
    ns = {t: g[2]["server_cpu_ms"] * 1e6 / g[2]["echoes"] if g[2]["echoes"] else 0 for t, g in got.items()}
    print("Share of the busy samples of the server core, in percent\n")
    lines = [[r, *(f"{part(t, [r]):.1f}" for t in got)] for r in ROWS]
    lines += [["**outside the kernel**", *(f"**{part(t, USER):.1f}**" for t in got)], ["the same if all unknown were too", *(f"{part(t, (*USER, 'unknown')):.1f}" for t in got)],
              ["busy samples", *(str(busy[t]) for t in got)], ["idle samples", *(str(got[t][0]["idle"]) for t in got)]]
    table(["", *got], lines)
    print("Nanoseconds of the server core for one echo\n")
    table(["", *got], [[r, *(f"{part(t, [r]) * ns[t] / 100:.0f}" for t in got)] for r in ROWS] + [["all", *(f"{ns[t]:.0f}" for t in got)]])
    print("Messages that a read found waiting, in percent of the reads that found any, and calls for one echo\n")
    lines = []
    for t, (_, _, _, run) in got.items():
        c, w = run["calls"], run["calls"]["waiting"]
        parts, n, e = [sum(w[:1]), sum(w[1:2]), sum(w[2:4]), sum(w[4:])], sum(w) or 1, run["echoes"] or 1
        lines.append([t, *(f"{100 * p / n:.1f}" for p in parts), *(f"{c[k] / e:.2f}" for k in ("reads", "reads_empty", "writes", "epolls"))])
    table(["", "1", "2", "3 to 4", "more", "reads", "of them empty", "writes", "epoll_wait"], lines)
    print("The two runs of each trial: the profiled one, and the one that counted\n")
    lines = [[f"{t}{x}", *(f"{r[k]:,.0f}" for k in ("offered", "achieved")), str(r["lost"]), f"{r['p99'] / 1000:.0f}", f"{r['server_cpu_ms']} of {r['wall_ms']}", "yes" if r["valid"] else "**no**"]
             for t, g in got.items() for x, r in (("", g[2]), (", counted", g[3]))]
    table(["", "offered", "achieved", "lost", "p99, us", "server core, ms", "generator on time"], lines)
    for t, g in got.items():
        if g[1]:
            print(f"{t}, placed by no rule: " + ", ".join(f"{s} {n}" for s, n in g[1].most_common(6)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

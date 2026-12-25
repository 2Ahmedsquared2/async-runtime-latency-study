#!/usr/bin/env python3
"""How many locked instructions rt2 runs to wake a task on another core, counted in the program itself.

    remote_wake_locked.py <remote_wake binary, built with --features rt2> [wakes]

gdb stops the program at each call of rt2's wake and steps through it, one instruction at a time, until it returns. A locked instruction is
one with a `lock` prefix, or an `xchg` with memory, which locks without one. Counted for a runtime that never sleeps and for one that does.
One line for each: the setting, then every count that was seen with how often. Exit 0, or 2 when there is nothing to count.
x86-64 and Linux only. Needs gdb and nm.
"""
import collections
import os
import re
import shutil
import subprocess
import sys

SETTINGS = ["never_park", "park"]
WAKE = re.compile(r"rt2.*waker_wake(_by_ref)?(17h[0-9a-f]{16}E)?(\.llvm\.\d+)?$")


def locked(asm):
    """Is this instruction, as gdb or objdump print it, a locked one?"""
    # gdb puts the address in front: "=> 0x5555 <name+12>:\tlock xadd %rax,(%rdi)"
    text = asm.split("\t", 1)[-1].strip()
    words = text.split()
    if not words:
        return False
    if words[0] == "lock":
        return True
    # Without memory it is a swap of registers, or `xchg %ax,%ax`, which does nothing.
    return re.fullmatch(r"xchg[bwlq]?", words[0]) is not None and ("(" in text or "[" in text or "%fs:" in text)


def function(asm):
    """The function that gdb names in front of an instruction. A wake that writes to the kernel passes through the C library, which has
    locked instructions of its own."""
    m = re.search(r"<(.*?)(\+\d+)?>:\t", asm)
    return m[1] if m else "?"


def wake_symbols(nm):
    """The names of rt2's two wake functions in the output of `nm`. The compiler may have made one of the two."""
    names = [line.split()[-1] for line in nm.splitlines() if re.match(r"^[0-9a-f]+ [tT] ", line)]
    return [n for n in names if WAKE.search(n)]


def inside_gdb():
    """Runs in gdb, which has the program loaded."""
    import gdb

    symbols, wakes = os.environ["REMOTE_WAKE_SYMBOLS"].split(), int(os.environ["REMOTE_WAKE_WAKES"])
    for setting in ["pagination off", "confirm off", "breakpoint pending off", "print thread-events off", "disassembly-flavor att"]:
        gdb.execute(f"set {setting}")
    gdb.execute("starti", to_string=True)
    for s in symbols:
        gdb.execute(f"break *'{s}'", to_string=True)
    reg = lambda name: int(gdb.parse_and_eval(f"(unsigned long)${name}"))
    seen = []
    while len(seen) < wakes:
        gdb.execute("continue", to_string=True)
        if not gdb.selected_inferior().pid:
            print(f"ENDED after {len(seen)} wakes")
            return
        # Only this thread moves while it is stepped, so no other one can stop at the breakpoint in between.
        gdb.execute("set scheduler-locking on")
        stack = reg("rsp")
        back = int(gdb.parse_and_eval("*(unsigned long *)$rsp"))
        found = []
        while not (reg("rip") == back and reg("rsp") > stack):
            asm = gdb.execute("x/i $pc", to_string=True)
            if locked(asm):
                found.append(f"{' '.join(asm.split(chr(9), 1)[-1].split())} in {function(asm)}")
            gdb.execute("stepi", to_string=True)
        gdb.execute("set scheduler-locking off")
        seen.append(found)
    for found in seen:
        print("WAKE " + str(len(found)) + " " + "; ".join(found))
    gdb.execute("kill", to_string=True)


def count(binary, symbols, setting, wakes):
    env = dict(os.environ, ARL_KNOBS='{"idle":"%s"}' % setting, REMOTE_WAKE_SYMBOLS=" ".join(symbols), REMOTE_WAKE_WAKES=str(wakes))
    command = ["gdb", "-nx", "-q", "-batch", "-x", os.path.abspath(__file__), "--args", binary, "rt2", "pair1-expected", "0", "600", os.devnull]
    p = subprocess.run(command, env=env, capture_output=True, text=True, timeout=600)
    found = [line.split(" ", 2)[1:] for line in p.stdout.splitlines() if line.startswith("WAKE ")]
    if len(found) != wakes:
        sys.exit(refused(f"{len(found)} of {wakes} wakes were counted with idle={setting}\n{p.stdout[-2000:]}\n{p.stderr[-2000:]}"))
    counts = collections.Counter(int(n) for n, *_ in found)
    print(f"idle={setting}: " + ", ".join(f"{n} locked in {times} wakes" for n, times in sorted(counts.items())))
    for (n, *which), times in sorted(collections.Counter(map(tuple, found)).items()):
        print(f"  {times} x {n}: {' '.join(which)}")


def refused(why):
    print(f"refused: {why}", file=sys.stderr)
    return 2


def main(args):
    if not 1 <= len(args) <= 2 or (len(args) == 2 and not (args[1].isdigit() and int(args[1]) > 0)):
        return refused("usage: remote_wake_locked.py <remote_wake binary> [wakes]")
    binary, wakes = args[0], int(args[1]) if len(args) == 2 else 200
    missing = [tool for tool in ["gdb", "nm"] if not shutil.which(tool)]
    if missing:
        return refused("not installed: " + " ".join(missing))
    if not os.path.isfile(binary):
        return refused(f"no program {binary}")
    symbols = wake_symbols(subprocess.run(["nm", binary], capture_output=True, text=True).stdout)
    if not symbols:
        return refused(f"no wake function of rt2 in {binary}: build it with --features rt2, and do not strip it")
    for setting in SETTINGS:
        count(binary, symbols, setting, wakes)
    return 0


if __name__ == "__main__":
    if "gdb" in sys.modules:
        inside_gdb()
    else:
        sys.exit(main(sys.argv[1:]))

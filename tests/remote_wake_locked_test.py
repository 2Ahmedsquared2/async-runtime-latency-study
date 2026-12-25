"""scripts/remote_wake_locked.py: which instructions count as locked, which functions are stepped through, and what is refused."""
import importlib.util
import pathlib
import subprocess
import sys

import pytest

SCRIPT = pathlib.Path(__file__).resolve().parent.parent / "scripts" / "remote_wake_locked.py"
spec = importlib.util.spec_from_file_location("remote_wake_locked", SCRIPT)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


@pytest.mark.parametrize(
    "asm",
    [
        "=> 0x555555 <wake+12>:\tlock incq (%rax)",
        "=> 0x555555 <wake+12>:\tlock cmpxchg %rcx,0x80(%rdi)",
        "=> 0x555555 <wake+12>:\tlock decq 0x8(%rax,%rcx,1)",
        "=> 0x555555 <wake+12>:\txchg   %al,0x10(%rbx)",
        "=> 0x555555 <wake+12>:\txchgb  %al,(%rbx)",
        "xchg %rax,(%rdi)",
        "xchg QWORD PTR [rdi],rax",
        "xchg   %rax,%fs:0x28",
    ],
)
def test_locked(asm):
    assert m.locked(asm)


@pytest.mark.parametrize(
    "asm",
    [
        "=> 0x555555 <wake+12>:\txchg   %ax,%ax",
        "=> 0x555555 <wake+12>:\txchg   %rax,%rbx",
        "=> 0x555555 <wake+12>:\tmov    %al,0x10(%rbx)",
        "=> 0x555555 <wake+12>:\tcmpxchg %rcx,(%rdi)",
        "=> 0x555555 <std::sync::block+12>:\tmov    (%rax),%rcx",
        "=> 0x555555 <wake+12>:\tcall   0x5555 <lock_api::lock>",
        "=> 0x555555 <wake+12>:\tmfence",
        "=> 0x555555 <wake+12>:",
        "",
    ],
)
def test_not_locked(asm):
    assert not m.locked(asm)


def test_the_function_of_an_instruction():
    assert m.function("=> 0x7f12 <__GI___libc_write+29>:\tlock cmpxchg %esi,(%rdi)") == "__GI___libc_write"
    assert m.function("=> 0x5555 <<a::B as c::D>::wake+4>:\tlock incq (%rax)") == "<a::B as c::D>::wake"
    assert m.function("=> 0x5555:\tlock incq (%rax)") == "?"


def test_the_wake_functions_of_rt2_and_no_others():
    nm = "\n".join(
        [
            "00000000000a1000 t _ZN21async_runtime_latency3rt24task17waker_wake_by_ref17h0123456789abcdefE",
            "00000000000a1100 t _ZN21async_runtime_latency3rt24task10waker_wake17h0123456789abcdefE.llvm.123",
            "00000000000a1200 t _ZN21async_runtime_latency3rt24task11waker_clone17h0123456789abcdefE",
            "00000000000a1300 t _ZN5tokio7runtime4task5waker11wake_by_ref17h0123456789abcdefE",
            "00000000000a1400 d _ZN21async_runtime_latency3rt24task12WAKER_VTABLE17h0123456789abcdefE",
            "                 U write",
        ]
    )
    assert [n.split("task")[1][:14] for n in m.wake_symbols(nm)] == ["17waker_wake_b", "10waker_wake17"]


def run(*args):
    return subprocess.run([sys.executable, str(SCRIPT), *map(str, args)], capture_output=True, text=True)


@pytest.mark.parametrize("args", [[], ["a", "b", "c"], ["a", "0"], ["a", "x"]])
def test_wrong_arguments_are_refused(args):
    r = run(*args)
    assert r.returncode == 2 and "usage" in r.stderr and not r.stdout


def test_a_program_that_is_not_there_is_refused(tmp_path, monkeypatch):
    for tool in ["gdb", "nm"]:
        (tmp_path / tool).write_text("#!/bin/sh\n")
        (tmp_path / tool).chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}:/usr/bin:/bin")
    r = run(tmp_path / "none")
    assert r.returncode == 2 and "no program" in r.stderr
    # One without the wake of rt2 in it: here `nm` names nothing.
    r = run(tmp_path / "gdb")
    assert r.returncode == 2 and "no wake function of rt2" in r.stderr and not r.stdout


def test_without_gdb_it_says_so(tmp_path, monkeypatch):
    monkeypatch.setenv("PATH", str(tmp_path))
    r = run(SCRIPT)
    assert r.returncode == 2 and "not installed: gdb nm" in r.stderr

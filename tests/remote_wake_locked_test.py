"""scripts/remote_wake_locked.py: which instructions count as locked, which functions are stepped through, and what is refused."""
import importlib.util
import json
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


RT2 = "_ZN21async_runtime_latency3rt213schedule_wake17h0e877fb10ce8b895E"
OWN = [f"lock incq 0x8(%rbx) in {RT2}", f"lock cmpxchg %rdx,0x20(%r8) in {RT2}", f"xchg %al,0x2c(%r8) in {RT2}", f"lock decq 0x8(%r14) in {RT2}"]
LIBC = ["lock cmpxchg %esi,(%rdi) in __GI___pthread_enable_asynccancel", "lock cmpxchg %ecx,(%rdi) in __GI___pthread_disable_asynccancel"]


@pytest.mark.parametrize(
    "name, own",
    [
        (RT2, True),
        ("async_runtime_latency::rt2::schedule_wake", True),
        ("_RNvNtCs1_21async_runtime_latency3rt213schedule_wake", True),
        ("_ZN4core3ptr60drop_in_place$LT$async_runtime_latency..rt2..Guard$GT$17h0123456789abcdefE", True),
        ("_ZN21async_runtime_latency4rt2x4wake17h0123456789abcdefE", False),
        ("_ZN11remote_wake7program3All4wake17h0123456789abcdefE", False),
        ("__GI___libc_write", False),
        ("?", False),
    ],
)
def test_which_functions_are_rt2s_own(name, own):
    assert m.is_own(f"lock incq (%rax) in {name}") == own


def counted(tmp_path, monkeypatch, never_park, park, wakes=3):
    """The script with a gdb that says these wakes, each a list of locked instructions."""
    for setting, seen in [("never_park", never_park), ("park", park)]:
        (tmp_path / setting).write_text("".join(f"WAKE {json.dumps(w)}\n" for w in seen))
    for tool, text in [("nm", "echo '0000 t _ZN21async_runtime_latency3rt24task10waker_wake17h0123456789abcdefE'"),
                       ("gdb", f'case "$ARL_KNOBS" in *never_park*) cat "{tmp_path}/never_park" ;; *) cat "{tmp_path}/park" ;; esac')]:
        (tmp_path / tool).write_text(f"#!/bin/sh\n{text}\n")
        (tmp_path / tool).chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}:/usr/bin:/bin")
    return run(tmp_path / "gdb", wakes)


def test_the_c_library_is_counted_apart_and_named(tmp_path, monkeypatch):
    r = counted(tmp_path, monkeypatch, [OWN] * 3, [OWN, OWN[:3] + LIBC + OWN[3:], OWN])
    assert r.returncode == 0, r.stdout + r.stderr
    lines = r.stdout.splitlines()
    assert "idle=never_park: rt2's own: 4 locked in 3 wakes; others: 0 locked in 3 wakes" in lines
    assert "idle=park: rt2's own: 4 locked in 3 wakes; others: 0 locked in 2 wakes, 2 locked in 1 wakes" in lines
    assert f"  others, 1 x: {'; '.join(LIBC)}" in lines and f"  rt2's own, 3 x: {'; '.join(OWN)}" in lines


@pytest.mark.parametrize("setting", ["never_park", "park"])
@pytest.mark.parametrize("wake", [OWN[:3], OWN + OWN[:1], [], OWN[:3] + LIBC[:1], OWN[:2] + LIBC])
def test_another_count_of_its_own_in_one_wake_fails(tmp_path, monkeypatch, setting, wake):
    """Also when the C library's make up for it."""
    seen = {"never_park": [OWN] * 3, "park": [OWN] * 3} | {setting: [OWN, wake, OWN]}
    r = counted(tmp_path, monkeypatch, **seen)
    n = sum(RT2 in x for x in wake)
    assert r.returncode == 1, r.stdout + r.stderr
    assert f"idle={setting}: rt2 ran {n} locked instructions of its own in 1 wakes, not 4" in r.stderr
    assert "idle=park: rt2's own" in r.stdout, "the other setting is counted too"


def test_too_few_wakes_are_refused(tmp_path, monkeypatch):
    r = counted(tmp_path, monkeypatch, [OWN] * 3, [OWN] * 2)
    assert r.returncode == 2 and "2 of 3 wakes were counted with idle=park" in r.stderr


def test_a_gdb_that_hangs_is_refused(monkeypatch, capsys):
    """Not exit 1, which says that rt2's number changed."""

    def hangs(command, **kwargs):
        raise subprocess.TimeoutExpired(command, kwargs["timeout"])

    monkeypatch.setattr(m.subprocess, "run", hangs)
    with pytest.raises(SystemExit) as e:
        m.count("remote_wake", ["waker_wake"], "park", 3)
    assert e.value.code == 2 and "gdb did not end within 600 s with idle=park" in capsys.readouterr().err


def test_without_gdb_it_says_so(tmp_path, monkeypatch):
    monkeypatch.setenv("PATH", str(tmp_path))
    r = run(SCRIPT)
    assert r.returncode == 2 and "not installed: gdb nm" in r.stderr

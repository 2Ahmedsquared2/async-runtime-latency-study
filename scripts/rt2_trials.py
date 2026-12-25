#!/usr/bin/env python3
"""The trials files of two amendments (docs/round3-registration.md). A22: rt2 beside tokio, smol, monoio, glommio and compio.
A24, the stages main and tput-main: rt2 before and after its fixes, two binaries on one host.

Usage: rt2_trials.py make                  writes configs/rt2/{latency,t2o,main}.trials, their -aa.trials and configs/throughput/{rt2,main}.trials
       rt2_trials.py check STAGE [FILE]    exit 1 unless FILE, and the -aa file beside it, are what make writes
                                           STAGE is latency, t2o, tput, main or tput-main

A22: the defaults and the tuned setups are read from the files that the comparison (cmp) and T1 measured, so they are the same lines here. One is
not: smol's tuned setup turns TCP_NODELAY off, which alone doubles throughput on three runtimes (A20). Here it is on in every trial, and that
setup without this part is called smol-pin."""
import os, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
# rt2-base and rt2-park, reading one message per call as the five others do (A22, point 5). In the latency stage and in tick to order both, in throughput the first
NOAHEAD = {"rt2-noahead": ["rt2", 'ARL_KNOBS={"pin_core":3,"read_ahead":false}'], "rt2-park-noahead": ["rt2", 'ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}']}
BIN = "target/release/async-runtime-latency"
STAGES = ("latency", "t2o", "tput", "main", "tput-main")
FIVE = ("tokio", "smol", "glommio", "monoio", "compio")
EXCHANGE_CPU = 2   # not CPU 3, where the pinned trials run, and not the core that the host keeps for itself
NEVER = "never: sleeps when it has nothing to do"
TASK = "always: a task of the harness that never lets the thread sleep"
SELF = "always: the runtime itself, its default"
AWAKE = {"tokio-awake": TASK, "smol-awake": TASK, "compio-awake": TASK, "rt2-base": SELF, "rt2-aa": SELF, "rt2-twin": SELF, "rt2-noahead": SELF,
         "glommio-awake": "always: the runtime itself, a setting (it spins for 1 s before it sleeps)",
         "glommio-final": "at times: the runtime itself, 7 us before it sleeps", "busypoll": "always: a plain loop, no runtime"}


def measured(path):
    """{trial: [runtime, settings]} of a trials file that has been measured."""
    with open(os.path.join(ROOT, path)) as f:
        rows = [l.rstrip("\n").split("|") for l in f if l.strip() and not l.startswith("#")]
    return {r[0]: r[2:4] for r in rows}


def host_trials(stage):
    """[(trial, runtime, settings)] of the latency stage or of tick to order."""
    m = measured("configs/comparison/trials")
    pin = m["smol-final"][1].replace(";ARL_SMOL_NODELAY=0", "")
    m["smol-pin"] = ["smol", pin]
    worker = m["tokio-final"][1][:-1] + ',"driven":true}'
    m |= {"tokio-aa": m["tokio-base"], "tokio-worker": ["tokio-knob", worker], "tokio-awake": ["tokio-knob", worker[:-1] + ',"spinner_us":"forever"}'],
          "smol-awake": ["smol", pin + ';ARL_KNOBS={"spinner_us":"forever"}'],
          "glommio-awake": ["glommio-knob", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}'],
          "compio-awake": ["compio-knob", m["compio-final"][1][:-1] + ',"spinner_us":"forever"}'],
          "rt2-base": ["rt2", 'ARL_KNOBS={"pin_core":3}'], "rt2-park": ["rt2", 'ARL_KNOBS={"idle":"park","pin_core":3}'],
          "busypoll": ["busypoll", 'ARL_KNOBS={"pin_core":3}']}
    m |= {"rt2-aa": m["rt2-base"], **NOAHEAD}
    order = ("tokio-base", "tokio-aa", "tokio-final", "tokio-worker", "tokio-awake", "smol-base", "smol-pin", "smol-awake", "glommio-base", "glommio-final",
             "glommio-awake", "monoio-base", "monoio-final", "compio-base", "compio-final", "compio-awake", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead", "busypoll")
    out = ("compio-awake",) if stage == "t2o" else ()
    cpu = f"ARL_T2O_CPU={EXCHANGE_CPU}" if stage == "t2o" else ""
    return [(t, m[t][0], ";".join(x for x in (m[t][1], cpu) if x)) for t in order if t not in out]


def host_pairs(stage):
    tuned = [f"{r}-final" if r != "smol" else "smol-pin" for r in FIVE]
    awake = [f"{r}-awake" for r in ("tokio", "smol", "glommio", "compio") if (r, stage) != ("compio", "t2o")]
    others = (*awake, "tokio-worker", *tuned, *(f"{r}-base" for r in FIVE))
    asleep = ("tokio-worker", *tuned)
    pairs = [("rt2-base", x) for x in others] + [("rt2-park", x) for x in (*asleep, "rt2-base")]
    return pairs + [("rt2-noahead", x) for x in others] + [("rt2-park-noahead", x) for x in asleep]


def tput_trials():
    m = measured("configs/throughput/t1.trials")
    m |= {"glommio-awake": ["glommio", 'ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}'],
          "rt2-base": ["rt2", 'ARL_KNOBS={"pin_core":3}'], "rt2-park": ["rt2", 'ARL_KNOBS={"idle":"park","pin_core":3}'],
          "smol-pin": ["smol", m["smol-final"][1].replace(',"nodelay":false', "")]}
    m |= {"rt2-twin": m["rt2-base"], "rt2-noahead": NOAHEAD["rt2-noahead"]}
    order = ("tokio-base", "tokio-twin", "smol-base", "smol-pin", "monoio-base", "monoio-final", "glommio-base", "glommio-final", "glommio-awake",
             "compio-base", "compio-final", "rt2-base", "rt2-twin", "rt2-noahead", "rt2-park")
    return [(t, *m[t]) for t in order]


def text(head, trials, pairs, awake=True):
    off = [t for t, _, env in trials if "NODELAY=0" in env or '"nodelay":false' in env]
    if off:
        sys.exit(f"error: TCP_NODELAY is off in {', '.join(off)}, and A22 has it on in every trial")
    head = [*head, "TCP_NODELAY is on in every trial. smol-pin is smol's tuned setup without the part that turns it off."]
    out = [f"# {l}" for l in head]
    out += [f"# awake: {t}|{AWAKE.get(t, NEVER)}" for t, _, _ in trials] if awake else []
    out += [f"{t}|{BIN}|{rt}|{env}" for t, rt, env in trials]
    return "\n".join(out + [f"# contrast: {a}|{b}" for a, b in pairs]) + "\n"


def versions_text(head, trials, pairs):
    """A24: like text, but the version in the name of a trial decides its binary."""
    out = [f"# {l}" for l in head]
    out += [f"{t}|target/release-{t.split('-')[0]}/async-runtime-latency|rt2|{env}" for t, env in trials]
    return "\n".join(out + [f"# contrast: {a}|{b}" for a, b in pairs]) + "\n"


def versions_files(stage):
    """{path: text} of the two stages of A24."""
    built = "Two binaries, built on the host by scripts/before_after_build.sh. Written by scripts/rt2_trials.py."
    spin, park = 'ARL_KNOBS={"pin_core":3}', 'ARL_KNOBS={"idle":"park","pin_core":3}'
    if stage == "tput-main":
        head = [f"Amendment A24, throughput stage main: name|binary|runtime|ENV=VAL. {built}",
                "spin, not direct: with 64 connections the spinning server uses epoll. The pairs are in scripts/rt2_before_after.py."]
        return {"configs/throughput/main.trials": versions_text(head, [(f"{v}-{m}", env) for m, env in (("spin", spin), ("park", park)) for v in ("before", "after")], ())}
    cpu = f";ARL_T2O_CPU={EXCHANGE_CPU}"
    direct, epoll = spin + cpu, 'ARL_KNOBS={"pin_core":3,"direct_sockets":0}' + cpu
    trials = [("before-direct", direct), ("after-direct", direct), ("after-direct-aa", direct), ("before-epoll", epoll), ("after-epoll", epoll),
              ("before-park", park + cpu), ("after-park", park + cpu)]
    head = [f"Amendment A24, stage main: name|binary|runtime|ENV=VAL;ENV2=VAL2. {built}",
            f"In tick to order the exchange has CPU {EXCHANGE_CPU} for itself."]
    return {"configs/rt2/main.trials": versions_text(head, trials, [(f"after-{m}", f"before-{m}") for m in ("direct", "epoll", "park")]),
            "configs/rt2/main-aa.trials": versions_text(["Amendment A24, stage main: the A/A pair, one binary twice."], trials[1:3], [("after-direct-aa", "after-direct")])}


def files(stage):
    """{path: text} of one stage."""
    if stage in ("main", "tput-main"):
        return versions_files(stage)
    built = "One binary, built on the host with --features mini-knob,rt2. Written by scripts/rt2_trials.py."
    if stage == "tput":
        head = [f"Amendment A22, throughput stage rt2: name|binary|runtime|ENV=VAL. {built}",
                "tokio-final is not here: on one core it is tokio-base (A13, point 5). The pairs are in scripts/tput_verdict.py."]
        return {"configs/throughput/rt2.trials": text(head, tput_trials(), ())}
    head = [f"Amendment A22, stage {stage}: name|binary|runtime|ENV=VAL;ENV2=VAL2. {built}",
            "monoio has no always-awake trial: it has no setting for it, and the harness's spinner works on it for one timer workload only."]
    if stage == "t2o":
        head.append(f"The exchange has CPU {EXCHANGE_CPU} for itself.")
        head.append("compio has no always-awake trial here: with the harness's task it could not keep up with the ticks (A22, point 2).")
    trials = host_trials(stage)
    twins = [t for t in trials if t[0] in ("tokio-base", "tokio-aa", "rt2-base", "rt2-aa")]
    return {f"configs/rt2/{stage}.trials": text(head, trials, host_pairs(stage)),
            f"configs/rt2/{stage}-aa.trials": text([f"Amendment A22, stage {stage}: the two A/A pairs, scored apart from the others."], twins,
                                                   [("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base")], awake=False)}


def main(a):
    if a == ["make"]:
        for stage in STAGES:
            for path, s in files(stage).items():
                path = os.path.join(ROOT, path)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w") as f:
                    f.write(s)
        return 0
    if len(a) not in (2, 3) or a[0] != "check" or a[1] not in STAGES:
        sys.exit(__doc__)
    want = files(a[1])
    first = a[2] if len(a) == 3 else os.path.join(ROOT, next(iter(want)))
    for i, (path, s) in enumerate(want.items()):
        at = first if i == 0 else os.path.join(os.path.dirname(first), os.path.basename(path))
        try:
            with open(at) as f:
                same = f.read() == s
        except OSError as e:
            sys.exit(f"error: {at}: {e.strerror}")
        if not same:
            sys.exit(f"error: {at} is not what rt2_trials.py make writes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

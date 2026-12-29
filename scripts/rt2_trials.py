#!/usr/bin/env python3
"""The trials files of four amendments (docs/round3-registration.md). A22: rt2 beside tokio, smol, monoio, glommio and compio.
A24, the stages main and tput-main: rt2 before and after its fixes, two binaries on one host. A25, the stage rivals: rt2 beside every rival at its
best known setting. Five of its trials run in timer1ms alone, by a line "# only: <trial>|timer1ms" that scripts/knob_sweep.sh reads.
A29, the stage helpers: smol as shipped, and its tuned setup with smol's own threads on the pinned core or off it.
And the stage p1, the paid latency run of docs/p1-registration.md. scripts/p1_verdict.py holds the same trials itself, and tests/rt2_p1_trials_test.py compares the two.

Usage: rt2_trials.py make                  writes configs/rt2/{latency,t2o,main,rivals,helpers}.trials, their -aa.trials, configs/rt2/p1.trials and configs/throughput/{rt2,main}.trials
       rt2_trials.py check STAGE [FILE]    exit 1 unless FILE, and the -aa file beside it, are what make writes
                                           STAGE is latency, t2o, tput, main, tput-main, rivals, helpers or p1
       rt2_trials.py check                 the same for the committed files of every stage

A22: the defaults and the tuned setups are read from the files that the comparison (cmp) and T1 measured, so they are the same lines here. One is
not: smol's tuned setup turns TCP_NODELAY off, which alone doubles throughput on three runtimes (A20). Here it is on in every trial of A22 and A25, and that
setup without this part is called smol-pin."""
import os, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
# rt2-base and rt2-park, reading one message per call as the five others do (A22, point 5). In the latency stage and in tick to order both, in throughput the first
NOAHEAD = {"rt2-noahead": ["rt2", 'ARL_KNOBS={"pin_core":3,"read_ahead":false}'], "rt2-park-noahead": ["rt2", 'ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}']}
BIN = "target/release/async-runtime-latency"
STAGES = ("latency", "t2o", "tput", "main", "tput-main", "rivals", "helpers", "p1")
FIVE = ("tokio", "smol", "glommio", "monoio", "compio")
EXCHANGE_CPU = 2   # not CPU 3, where the pinned trials run, and not the core that the host keeps for itself
NEVER = "never: sleeps when it has nothing to do"
TASK = "always: a task of the harness that never lets the thread sleep"
SELF = "always: the runtime itself, its default"
AWAKE = {"tokio-awake": TASK, "smol-awake": TASK, "compio-awake": TASK, "rt2-base": SELF, "rt2-aa": SELF, "rt2-twin": SELF, "rt2-noahead": SELF,
         "glommio-awake": "always: the runtime itself, a setting (it spins for 1 s before it sleeps)",
         "glommio-final": "at times: the runtime itself, 7 us before it sleeps", "busypoll": "always: a plain loop, no runtime"}
TURN = "always: the harness's loop around the runtime, which never sleeps and takes events on every turn"
AWAKE |= {t: TASK for t in ("tokio-awake-pin", "tokio-ct-awake", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd")}
AWAKE |= {"smol-spin": TURN, "smol-spin-helper": "always: the harness's loop around the runtime, which never sleeps, while smol's helper thread takes the events",
          "compio-spin": TURN, "compio-spin-op": "always: the runtime's own loop, which never sleeps because an operation of the harness is always done, and takes events on every turn",
          "monoio-awake": "always: a task of the harness that keeps the thread awake for 1 ms after each wake, as long as a tick"}
RIVALS_TIMER = ("tokio-worker-tfd", "tokio-awake-tfd", "tokio-awake-pin-tfd", "tokio-ct-awake-tfd", "monoio-awake")   # refused by the harness in every other test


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


def rivals_trials():
    """[(trial, runtime, settings)] of A25: the trials of A22 that are still asked about, as they were, and settings that A22 did not give the rivals."""
    m = {t: [rt, env] for t, rt, env in host_trials("latency")}
    more = lambda t, s: [m[t][0], m[t][1][:-1] + "," + s + "}"]
    ct = '"flavor":"current_thread","pin_core":3'
    m |= {"tokio-awake-pin": more("tokio-awake", '"pin_core":3'), "tokio-ct": ["tokio-knob", f"ARL_KNOBS={{{ct}}}"],
          "tokio-ct-awake": ["tokio-knob", f'ARL_KNOBS={{{ct},"spinner_us":"forever"}}'],
          "smol-local": ["smol", m["smol-pin"][1] + ';ARL_KNOBS={"local_executor":true}'], "compio-spin": more("compio-final", '"awake":"turn"'),
          "compio-spin-op": more("compio-final", '"awake":"op"'),
          "monoio-awake": measured("configs/screening-next/monoio-a10a-spin.trials")["monoio-final-spin1000"]}
    m |= {"smol-spin": more("smol-local", '"awake":"turn"'), "smol-spin-helper": more("smol-local", '"awake":"helper"')}
    m |= {f"{t}-tfd": more(t, '"timer":"timerfd"') for t in ("tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct-awake")}
    order = ("tokio-base", "tokio-aa", "tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct", "tokio-ct-awake", "smol-pin", "smol-local", "smol-spin", "smol-spin-helper",
             "glommio-final", "glommio-awake", "monoio-final", "compio-final", "compio-spin", "compio-spin-op", "rt2-base", "rt2-aa", "rt2-noahead", "rt2-park", "rt2-park-noahead")
    return [(t, *m[t]) for t in (*order, *RIVALS_TIMER)]


def rivals_pairs(trials):
    """rt2-base over every trial of another runtime except the A/A copy, rt2-park over the tuned ones that may sleep and over rt2-base, and their twins without read_ahead."""
    others = [t for t, rt, _ in trials if rt != "rt2" and t != "tokio-aa"]
    asleep = [t for t in others if t != "tokio-base" and not AWAKE.get(t, NEVER).startswith("always")]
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


def text(head, trials, pairs, awake=True, only=()):
    """only: the trials that run in timer1ms alone."""
    if gone := set(only) - {t for t, _, _ in trials}:
        sys.exit(f"error: a scope for {', '.join(sorted(gone))}, which is no trial of the file")
    off = [t for t, _, env in trials if "NODELAY=0" in env or '"nodelay":false' in env]
    if off:
        sys.exit(f"error: TCP_NODELAY is off in {', '.join(off)}, and A22 has it on in every trial")
    head = [*head, "TCP_NODELAY is on in every trial. smol-pin is smol's tuned setup without the part that turns it off."]
    out = [f"# {l}" for l in head]
    out += [f"# awake: {t}|{AWAKE.get(t, NEVER)}" for t, _, _ in trials] if awake else []
    out += [f"# only: {t}|timer1ms" for t in only]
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


def helpers_files():
    """{path: text} of A29. Not through text(): the tuned setup is the one that was measured, with TCP_NODELAY off."""
    tuned = "ARL_SMOL_PIN_CORE=3;ARL_SMOL_NODELAY=0;ARL_SMOL_HELPERS="
    trials = [("smol-base", ""), *((f"smol-{v}{twin}", tuned + where) for v, where in (("old", "same"), ("new", "away")) for twin in ("", "-aa"))]
    head = ["Amendment A29, stage helpers: name|binary|runtime|ENV=VAL;ENV2=VAL2. One binary, built on the host with --features mini-knob,rt2. Written by scripts/rt2_trials.py.",
            "smol-base is smol as shipped. The others are its tuned setup: the loop pinned to core 3, and TCP_NODELAY is off.",
            "ARL_SMOL_HELPERS says where smol's own threads run: same, they may run on core 3 too, as before A25; away, on every other core. The two words are equally long (A27)."]
    twins = "Amendment A29, stage helpers: the two A/A pairs, scored apart from the others."
    out = lambda head, trials, pairs: "\n".join([*(f"# {l}" for l in head), *(f"{t}|{BIN}|smol|{env}" for t, env in trials), *(f"# contrast: {a}|{b}" for a, b in pairs)]) + "\n"
    return {"configs/rt2/helpers.trials": out(head, trials, [("smol-new", "smol-old"), ("smol-new", "smol-base"), ("smol-old", "smol-base")]),
            "configs/rt2/helpers-aa.trials": out([twins], trials[1:], [("smol-old-aa", "smol-old"), ("smol-new-aa", "smol-new")])}


P1_BUILDS = ("rt2-pre223", "rt2-at223", "rt2-at225", "rt2-pre229", "rt2-at229")   # each target/release-<name>, from its own commit
P1_ORDER = {"biased-pre229": "rt2-pre229", "biased-at229": "rt2-at229", "biased-at229-aa": "rt2-at229"}   # the order cell: trial, build
P1_ONLY = {**dict.fromkeys(RIVALS_TIMER, "timer1ms"), "monoio-spin-op": "wake,timer1ms", "monoio-spin-null": "wake,timer1ms", "monoio-spin-null-defer": "wake",
           "rt2-noahead": "wake,echo64", "rt2-park-noahead": "echo64", "rt2-prewake": "timer1ms", **dict.fromkeys(("rt2-noahead-aa", "rt2-ahead-said", "rt2-base-padded"), "wake"),
           "rt2-planted": "wake,timer1ms", **dict.fromkeys(P1_ORDER, "order-burst-32x200")}
OPERATION = "always: the runtime's own loop, whose wait ends at once because an operation of the harness is always done: a poll for writing on "
P1_AWAKE = {**dict.fromkeys(("rt2-noahead-aa", "rt2-ahead-said", "rt2-base-padded", "rt2-planted", *P1_BUILDS, *P1_ORDER), SELF),
            "monoio-spin-op": OPERATION + "a socket", "monoio-spin-null": OPERATION + "/dev/null", "monoio-spin-null-defer": OPERATION + "/dev/null",
            "rt2-prewake": "at times: the runtime itself, from 300 us before the next deadline",
            "compio-spin": "always: the harness's loop around the runtime, which takes events on every turn, but not in timer1ms, where it slept in A25"}


def p1_trials():
    """[(trial, binary, runtime, settings)] of P1: the lines of A25 as they were, tokio-final of A22, the faster forms of monoio, and rt2 from six builds."""
    m = {t: [rt, env] for t, rt, env in rivals_trials()}
    more = lambda t, s: [m[t][0], m[t][1][:-1] + "," + s + "}"]
    m |= {"tokio-final": measured("configs/comparison/trials")["tokio-final"], "monoio-final-defer": ["monoio-knob", m["monoio-final"][1].replace("coop_taskrun", "defer_taskrun")]}
    m |= {"monoio-spin-op": more("monoio-final", '"awake":"op"'), "monoio-spin-null": more("monoio-final", '"awake":"op-null"'), "monoio-spin-null-defer": more("monoio-final-defer", '"awake":"op-null"')}
    base, ahead = m["rt2-base"][1], len(',"read_ahead":false')
    m |= {"rt2-prewake": ["rt2", 'ARL_KNOBS={"idle":"prewake","pin_core":3}'], "rt2-noahead-aa": m["rt2-noahead"], "rt2-ahead-said": more("rt2-base", '"read_ahead":true '),
          "rt2-base-padded": ["rt2", base[:-1] + " " * ahead + "}"], "rt2-planted": ["rt2", base + ";ARL_PLANT_NS=200"]}
    order = ("tokio-base", "tokio-aa", "tokio-final", "tokio-worker", "tokio-awake", "tokio-awake-pin", "tokio-ct", "tokio-ct-awake", "smol-pin", "smol-local", "smol-spin", "smol-spin-helper",
             "glommio-final", "glommio-awake", "monoio-final", "monoio-final-defer", "compio-final", "compio-spin", "compio-spin-op", *RIVALS_TIMER,
             "monoio-spin-op", "monoio-spin-null", "monoio-spin-null-defer", "rt2-base", "rt2-aa", "rt2-park", "rt2-noahead", "rt2-park-noahead", "rt2-prewake",
             "rt2-noahead-aa", "rt2-ahead-said", "rt2-base-padded", "rt2-planted")
    biased = base[:-1] + ',"urgent":"biased"};ARL_ORDER_CPUS=1,2'
    return [(t, BIN, *m[t]) for t in order] + [(t, f"target/release-{t}/async-runtime-latency", "rt2", base) for t in P1_BUILDS] + \
           [(t, f"target/release-{build}/order_burst", "rt2", biased) for t, build in P1_ORDER.items()]


def p1_pairs(trials):
    """Every pair that scripts/p1_verdict.py reads: rt2 against the rivals, the copies, the planted wait, the wake control, and before and after."""
    others = [t for t, _, rt, _ in trials if rt != "rt2" and t != "tokio-aa"]
    asleep = [t for t in others if t != "tokio-base" and not {**AWAKE, **P1_AWAKE}.get(t, NEVER).startswith("always")]
    runs = lambda t, test: test in P1_ONLY.get(t, test).split(",")
    pairs = [("rt2-base", x) for x in others] + [("rt2-park", x) for x in asleep] + [("rt2-prewake", x) for x in others if runs(x, "timer1ms")]
    pairs += [("rt2-noahead", x) for x in others if runs(x, "echo64")] + [("rt2-park-noahead", x) for x in asleep if runs(x, "echo64")]
    pairs += [("tokio-aa", "tokio-base"), ("rt2-aa", "rt2-base"), ("rt2-noahead-aa", "rt2-noahead"), ("rt2-planted", "rt2-base")]
    pairs += [("rt2-noahead", "rt2-base"), ("rt2-ahead-said", "rt2-noahead"), ("rt2-base-padded", "rt2-base")]
    pairs += [("rt2-at223", "rt2-pre223"), ("rt2-at225", "rt2-at223"), ("rt2-at229", "rt2-pre229"), ("rt2-at229", "rt2-base")]
    return pairs + [("biased-at229", "biased-pre229"), ("biased-at229-aa", "biased-at229")]


def p1_files():
    trials, awake = p1_trials(), {**AWAKE, **P1_AWAKE}
    head = ["The paid latency run P1 (docs/p1-registration.md): name|binary|runtime|ENV=VAL;ENV2=VAL2. Written by scripts/rt2_trials.py.",
            "target/release is the launch commit. Each target/release-<name> is built from the commit that the page names for it.",
            "A trial runs in spawn, wake, timer1ms and echo64, or where its \"# only:\" line says, with a comma between two tests.",
            "scripts/knob_sweep.sh and scripts/round2_launch.sh take one test a line today and refuse this file until they read such a list.",
            "TCP_NODELAY is on in every trial."]
    out = [f"# {l}" for l in head] + [f"# awake: {t}|{awake.get(t, NEVER)}" for t, *_ in trials] + [f"# only: {t}|{P1_ONLY[t]}" for t, *_ in trials if t in P1_ONLY]
    out += ["|".join(t) for t in trials] + [f"# contrast: {a}|{b}" for a, b in p1_pairs(trials)]
    return {"configs/rt2/p1.trials": "\n".join(out) + "\n"}


def files(stage):
    """{path: text} of one stage."""
    if stage == "p1":
        return p1_files()
    if stage in ("main", "tput-main"):
        return versions_files(stage)
    if stage == "helpers":
        return helpers_files()
    built = "One binary, built on the host with --features mini-knob,rt2. Written by scripts/rt2_trials.py."
    if stage == "tput":
        head = [f"Amendment A22, throughput stage rt2: name|binary|runtime|ENV=VAL. {built}",
                "tokio-final is not here: on one core it is tokio-base (A13, point 5). The pairs are in scripts/tput_verdict.py."]
        return {"configs/throughput/rt2.trials": text(head, tput_trials(), ())}
    a = "A25" if stage == "rivals" else "A22"
    head = [f"Amendment {a}, stage {stage}: name|binary|runtime|ENV=VAL;ENV2=VAL2. {built}"]
    if stage == "rivals":
        head += ["The current_thread trials of tokio (tokio-ct, tokio-ct-awake, tokio-ct-awake-tfd) are pinned to core 3, because a rival gets every setting that rt2 gets.",
                 "Five trials run in timer1ms alone: the harness refuses a timerfd for tokio, and its spinner for monoio, in the other tests."]
        trials = rivals_trials(); pairs = rivals_pairs(trials); only = RIVALS_TIMER
    else:
        head.append("monoio has no always-awake trial: it has no setting for it, and the harness's spinner works on it for one timer workload only.")
        trials = host_trials(stage); pairs = host_pairs(stage); only = ()
    if stage == "t2o":
        head.append(f"The exchange has CPU {EXCHANGE_CPU} for itself.")
        head.append("compio has no always-awake trial here: with the harness's task it could not keep up with the ticks (A22, point 2).")
    twins = [t for t in trials if t[0] in ("tokio-base", "tokio-aa", "rt2-base", "rt2-aa")]
    return {f"configs/rt2/{stage}.trials": text(head, trials, pairs, only=only),
            f"configs/rt2/{stage}-aa.trials": text([f"Amendment {a}, stage {stage}: the two A/A pairs, scored apart from the others."], twins,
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
    if a == ["check"]:
        return max(main(["check", stage]) for stage in STAGES)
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

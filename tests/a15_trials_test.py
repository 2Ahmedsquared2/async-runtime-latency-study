"""configs/screening-next/{tokio-r4,smol-r4}.trials: amendment A15 (docs/round3-registration.md), round 4 for tokio and smol.
One rule for both: the runtime's base, its best setup of round 3 (configs/screening-next/finals.md), and that best plus each of the other two
settings round 3 tested, one at a time. The files are derived here from the round-3 files by that rule and compared line by line."""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import cli, rows, write, v
from a9_trials_test import BIN, NEXT, PASSES, read, trials
from a10_round_a_test import cell_refusal, knobs

RUNTIMES = {"tokio": "tokio-knob", "smol": "smol"}
WORKLOADS = "spawn wake timer1ms echo64"


def parts(rt, env):
    """The settings of an env column, one {name: value}; for tokio the keys inside ARL_KNOBS."""
    return json.loads(env[len("ARL_KNOBS="):]) if rt == "tokio" else dict(kv.split("=", 1) for kv in env.split(";") if kv)


def column(rt, s):
    return "ARL_KNOBS=" + json.dumps(s, separators=(",", ":")) if rt == "tokio" else ";".join(f"{k}={x}" for k, x in s.items())


def best_of_round_3(rt):
    return re.search(rf"^- {rt}: ({rt}-\S+): score .*; so {rt} stops and keeps \1$", open(os.path.join(NEXT, "finals.md")).read(), re.M)[1]


def derived(rt):
    """A15's rule on the round-3 file: {name: [binary, runtime, env]} in file order."""
    old = trials(rt + "-r3"); base, best = f"{rt}-base", best_of_round_3(rt)
    s = {n: parts(rt, f[2]) for n, f in old.items()}
    out = {base: old[base], best: old[best]}
    for n in old:
        added = {k: x for k, x in s[n].items() if k not in s[best]}
        if added:      # not the base, its twin, the best, or a setup the best already holds (smol-pin3)
            out[f"{best}-{n.rsplit('-', 1)[1]}"] = [*old[best][:2], column(rt, s[best] | added)]
    return out


def test_the_files_are_what_a15_derives_from_round_3():
    for rt in RUNTIMES:
        want = derived(rt)
        assert len(want) == 4, rt
        assert list(trials(rt + "-r4").items()) == list(want.items()), rt


def test_the_trials_are_the_ones_a15_names():
    assert {n: knobs(dict([f[2].split("=", 1)])) for n, f in trials("tokio-r4").items()} == {
        "tokio-base": {"flavor": "multi_thread"}, "tokio-workers1": {"flavor": "multi_thread", "worker_threads": 1},
        "tokio-workers1-keepalive100": {"flavor": "multi_thread", "worker_threads": 1, "thread_keep_alive_ms": 100},
        "tokio-workers1-gqi127": {"flavor": "multi_thread", "worker_threads": 1, "global_queue_interval": 127}}
    best = {"ARL_SMOL_PIN_CORE": "3", "ARL_SMOL_NODELAY": "0"}
    assert {n: parts("smol", f[2]) for n, f in trials("smol-r4").items()} == {
        "smol-base": {}, "smol-pin3-nodelayoff": best,
        "smol-pin3-nodelayoff-rcvbuf16k": best | {"ARL_SMOL_RCVBUF": "16384"}, "smol-pin3-nodelayoff-sndbuf16k": best | {"ARL_SMOL_SNDBUF": "16384"}}
    for rt, col in RUNTIMES.items(): assert all(f[:2] == [BIN, col] for f in trials(rt + "-r4").values())


def test_every_trial_is_contrasted_with_its_base_and_scored(tmp_path):
    for rt in RUNTIMES:
        name, base = rt + "-r4", rt + "-base"; t = trials(name)
        want = sorted((n, base) for n in t if n != base)
        assert sorted(v.explicit(read(name).splitlines())) == want, name
        f = write(str(tmp_path), name + ".csv", [x[:3] + [t[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in t])])
        o = cli([f], os.path.join(NEXT, name + ".trials"))
        assert o.returncode == 0, o.stderr
        for n, b in want: assert f"| L | {n} | {b} |" in o.stdout, n


def test_no_cell_is_refused_and_no_pair_is_listed_as_incompatible():
    listed = {l.split("|")[0] for l in open(os.path.join(NEXT, "..", "round3", "incompatible")) if l.strip() and not l.startswith("#")
              and {"tokio-workers1", "tokio-keepalive", "tokio-gqi127"} >= set(l.split("|")[1:3])}
    assert not listed                                   # the tokio pairs listed there are with tokio-ct and tokio-pinned; smol has none
    for n, (_, rt, env) in trials("tokio-r4").items():
        for w in WORKLOADS.split(): assert cell_refusal(rt, w, knobs(dict([env.split("=", 1)])), {}) is None, (n, w)
    main = open(os.path.join(NEXT, "..", "..", "src", "main.rs")).read()
    env = main[main.index("fn smol_env()"):]; env = env[:env.index("\n}\n")]
    for n, f in trials("smol-r4").items():
        for k in parts("smol", f[2]): assert f'"{k}"' in env, (n, k)


def test_the_two_passes_come_first_and_run_as_the_a9_rounds():
    active = [l for l in open(PASSES).read().splitlines() if l and not l.startswith("#")]
    assert active[:2] == [f"aws-{rt}-r4|configs/screening-next/{rt}-r4.trials|{WORKLOADS}|TRIAL_GRACE_S=15" for rt in RUNTIMES]


def test_the_registration_names_a15_before_the_commands():
    t = open(os.path.join(NEXT, "..", "..", "docs", "round3-registration.md")).read()
    assert t.index("## Amendment A14:") < t.index("## Amendment A15:") < t.index("## Commands")

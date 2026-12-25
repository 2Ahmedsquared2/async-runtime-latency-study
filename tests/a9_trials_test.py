"""configs/screening-next/{tokio-r3,smol-r3,monoio-r4}.trials: amendment A9 (docs/round3-registration.md), the extra rounds for tokio, smol and monoio.
Each file holds the runtime's base and best (S1) and the three round-1 settings with the lowest round-1 score added to the best, one at a time (S2)."""
import json, math, os, re, sys
sys.path.insert(0, os.path.dirname(__file__))
from round2_verdict_test import SCRIPT, cli, rows, write, v
import round3_trials as r3
import finetune_trials as ft

ROOT = os.path.join(os.path.dirname(SCRIPT), "..")
NEXT = os.path.join(ROOT, "configs", "screening-next")
PASSES = os.path.join(NEXT, "passes")
BIN = "target/release/async-runtime-latency"
R1_REPORT = os.path.join(ROOT, "results", "reports", "art2-r1-1797225983-64029", "VERDICTS.md")
R1_TRIALS = os.path.join(ROOT, "configs", "round1", "screening.trials")
TOKIO = {"flavor": "multi_thread"}
FILES = {"tokio-r3": "tokio-base", "smol-r3": "smol-base", "monoio-r4": "monoio-base"}


def read(name):
    return open(os.path.join(NEXT, name + ".trials")).read()


def trials(name):
    return {f[0]: f[1:] for f in (l.strip().split("|") for l in read(name).splitlines() if l.strip() and not l.startswith("#"))}


def knobs(f): return json.loads(f[2][len("ARL_KNOBS="):])
def env(f): return dict(kv.split("=") for kv in f[2].split(";")) if f[2] else {}
def src(p): return open(os.path.join(ROOT, "src", p)).read()


def test_tokio_trials_and_knobs():
    t = trials("tokio-r3")
    assert list(t) == ["tokio-base", "tokio-aa", "tokio-workers1", "tokio-keepalive100", "tokio-gqi127"]
    assert {n: knobs(f) for n, f in t.items()} == {
        "tokio-base": TOKIO, "tokio-aa": TOKIO, "tokio-workers1": TOKIO | {"worker_threads": 1},
        "tokio-keepalive100": TOKIO | {"thread_keep_alive_ms": 100}, "tokio-gqi127": TOKIO | {"global_queue_interval": 127}}
    assert all(f[:2] == [BIN, "tokio-knob"] for f in t.values())


def test_smol_trials_and_env():
    t = trials("smol-r3")
    assert list(t) == ["smol-base", "smol-pin3", "smol-pin3-nodelayoff", "smol-pin3-rcvbuf16k", "smol-pin3-sndbuf16k"]
    pin = {"ARL_SMOL_PIN_CORE": "3"}
    assert {n: env(f) for n, f in t.items()} == {
        "smol-base": {}, "smol-pin3": pin, "smol-pin3-nodelayoff": pin | {"ARL_SMOL_NODELAY": "0"},
        "smol-pin3-rcvbuf16k": pin | {"ARL_SMOL_RCVBUF": "16384"}, "smol-pin3-sndbuf16k": pin | {"ARL_SMOL_SNDBUF": "16384"}}
    assert all(f[:2] == [BIN, "smol"] for f in t.values())


def test_monoio_trials_and_knobs():
    t = trials("monoio-r4")
    best = {"timer": "timerfd", "pin_core": 3}
    assert list(t) == ["monoio-base", "monoio-timerfd-pin3", "monoio-timerfd", "monoio-timerfd-pin3-cq4096",
                       "monoio-timerfd-pin3-coop", "monoio-timerfd-pin3-entries4096"]
    assert {n: knobs(f) for n, f in t.items()} == {
        "monoio-base": {}, "monoio-timerfd-pin3": best, "monoio-timerfd": {"timer": "timerfd"},
        "monoio-timerfd-pin3-cq4096": best | {"cq_entries": 4096}, "monoio-timerfd-pin3-coop": best | {"coop_taskrun": True},
        "monoio-timerfd-pin3-entries4096": best | {"entries": 4096}}
    assert all(f[:2] == [BIN, "monoio-knob"] for f in t.values())


def test_the_best_line_is_round_4_s_byte_for_byte():
    best = [l for l in open(os.path.join(ROOT, "configs", "round4", "trials")) if l.startswith("monoio-best-pin-core-3|")][0]
    ours = [l for l in read("monoio-r4").splitlines() if l.startswith("monoio-timerfd-pin3|")][0]
    assert best.strip().split("|", 1)[1] == ours.split("|", 1)[1]


def test_the_round_1_lines_are_copied_byte_for_byte():
    old = {l.split("|")[0]: l.strip().split("|", 1)[1] for l in open(R1_TRIALS) if l.strip() and not l.startswith("#")}
    for new, was in {"tokio-workers1": "tokio-workers1", "tokio-keepalive100": "tokio-keepalive", "tokio-gqi127": "tokio-gqi127"}.items():
        assert trials("tokio-r3")[new] == old[was].split("|"), new
    for new, was in {"smol-pin3-nodelayoff": "smol-nodelayoff", "smol-pin3-rcvbuf16k": "smol-rcvbuf16k", "smol-pin3-sndbuf16k": "smol-sndbuf16k"}.items():
        k, val = old[was].split("|")[2].split("=")
        assert env(trials("smol-r3")[new])[k] == val, new


def test_every_key_is_accepted_by_the_adapter():
    tuned, adapters, main = src("tuned_rt.rs"), src("adapters.rs"), src("main.rs")
    for f in trials("tokio-r3").values():
        for k in knobs(f): assert f'"{k}"' in tuned, k
    allowed = re.search(r'pub fn monoio.*?check\(k, &\[(.*?)\]\)', adapters, re.S).group(1)
    for f in trials("monoio-r4").values():
        for k in knobs(f): assert f'"{k}"' in allowed, k
    known = re.search(r'const KNOWN: \[&str; \d+\] = \[(.*?)\];', main, re.S).group(1)
    for f in trials("smol-r3").values():
        for k, val in env(f).items(): assert f'"{k}"' in known and 0 <= int(val) < 2 ** 31, k
    assert 'flag("coop_taskrun")' in adapters and '"cq_entries"' in adapters


def test_every_trial_is_contrasted_with_its_base_and_scored(tmp_path):
    for name, base in FILES.items():
        t = trials(name)
        want = sorted((n, base) for n in t if n != base)
        assert sorted(v.explicit(read(name).splitlines())) == want, name
        f = write(str(tmp_path), name + ".csv", [x[:3] + [t[x[2]][1]] + x[4:] for x in rows(ts=[(n, 1.0) for n in t])])
        o = cli([f], os.path.join(NEXT, name + ".trials"))
        assert o.returncode == 0, o.stderr
        for n, b in want: assert f"| L | {n} | {b} |" in o.stdout, n


def test_the_chosen_settings_are_the_three_lowest_round_1_scores():
    """The repo's own reading of the round-1 report (round3_trials.read_report) and the score of finetune_trials.evaluate (worst host of the geometric
    mean of the four p99 ratios, three digits), over what S2 leaves in."""
    rep = r3.read_report(R1_REPORT, R1_TRIALS, "round 1")
    score = {}
    for k, c in rep.items():
        rs = [[c["aws-unpinned", w][h][1] for w in r3.WORKLOADS] for h in (0, 1)]
        if all(x is not None for r in rs for x in r): score[k] = round(max(math.exp(sum(map(math.log, r)) / 4) for r in rs), 3)
    # Left out by S2: pin_core, current_thread, defer_taskrun, legacy, sqpoll, the mimalloc binary, pinned, and values WORSE on both hosts
    out = {"tokio": {"tokio-ct", "tokio-mimalloc", "tokio-pinned"}, "smol": {"smol-pin", "smol-pin3", "smol-mimalloc"} | {f"smol-threads{n}" for n in (2, 3, 4, 6, 8, 16)},
           "monoio": {"monoio-timerfd", "monoio-pin1", "monoio-pin3", "monoio-defer", "monoio-legacy", "monoio-mimalloc", "monoio-sqpoll1", "monoio-sqpoll100"}}
    top = {rt: sorted((s, k) for k, s in score.items() if k.startswith(rt + "-") and k not in gone)[:3] for rt, gone in out.items()}
    assert top["tokio"] == [(0.981, "tokio-workers1"), (0.998, "tokio-keepalive"), (1.0, "tokio-gqi127")]
    assert top["smol"] == [(1.001, "smol-nodelayoff"), (1.004, "smol-rcvbuf16k"), (1.004, "smol-sndbuf16k")]    # smol-threads1 ties at 1.004: name order
    assert top["monoio"] == [(1.027, "monoio-cq4096"), (1.031, "monoio-coop"), (1.034, "monoio-entries4096")]


def test_the_passes_file_no_longer_holds_the_a9_passes():
    """The three A9 passes ran; the passes file now belongs to A10 Round A (tests/a10_round_a_test.py) and the A9 trials files stay as the record."""
    lines = [l.strip() for l in open(PASSES) if l.strip() and not l.startswith("#")]
    assert not any(re.match(r"aws-(tokio-r3|smol-r3|monoio-r4)\|", l) for l in lines)
    assert all(os.path.exists(os.path.join(NEXT, n + ".trials")) for n in FILES)


def round_trials():
    """Trials files of the rounds. The local knob-sweep pilot is not a round, and the round-4 maker does not read it.
    remote-wake runs a program of its own (remote_wake), so its settings were not tested in a round either."""
    out = []
    for dirpath, dirnames, names in os.walk(os.path.join(ROOT, "configs")):
        dirnames[:] = [d for d in dirnames if d not in ("knob-sweep", "remote-wake")]
        for n in names:
            if n == "trials" or n.endswith(".trials"):
                out.append(os.path.join(dirpath, n))
    return sorted(out)


def values_named(rt):
    return ft.tested_values([r3.parse(r3.read(f), f) for f in round_trials()], rt)


def neighbours(rt, key, value):
    kind = "env" if key.isupper() else "knob"
    return [x for k, x in ft.neighbours(rt, {(kind, key): str(value)}, values_named(rt)) if k == (kind, key)]


def test_tokio_global_queue_interval_127_has_neighbours_11_and_254():
    assert values_named("tokio-knob")["knob", "global_queue_interval"] == {1, 127}
    assert neighbours("tokio-knob", "global_queue_interval", 127) == [11, 254]


def test_tokio_thread_keep_alive_ms_100_has_neighbours_50_and_200():
    assert neighbours("tokio-knob", "thread_keep_alive_ms", 100) == [50, 200]


def test_smol_rcvbuf_16384_has_neighbours_8192_and_32768():
    assert neighbours("smol", "ARL_SMOL_RCVBUF", 16384) == [8192, 32768]


def test_smol_sndbuf_16384_has_neighbours_8192_and_32768():
    assert neighbours("smol", "ARL_SMOL_SNDBUF", 16384) == [8192, 32768]


def test_tokio_worker_threads_1_has_no_neighbours():
    assert neighbours("tokio-knob", "worker_threads", 1) == []


def test_the_registration_holds_a9_after_a7_and_before_commands():
    t = open(os.path.join(ROOT, "docs", "round3-registration.md")).read()
    a = t.index("## Amendment A9:")
    assert t.index("## Amendment A7:") < a < t.index("## Amendment A10:") < t.index("## Commands")
    body = t[a:t.index("## Amendment A10:")]
    assert "tokio, smol and monoio do not stop early" in body and "exploratory" in body.lower() and "deviation" in body

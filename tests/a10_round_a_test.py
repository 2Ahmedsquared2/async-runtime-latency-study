"""configs/screening-next/*-a10a*.trials: amendment A10 Round A (docs/round3-registration.md), each applicable lever alone on a runtime's cmp final.
finetune_trials.py check refuses these files by design (every lever is a value no earlier round tested), so the rules the binary applies to a cell
(docs/knobs.md, src/w2.rs) are checked here against every trial and every workload of its pass: a refused cell would be FAILED in the sweep."""
import json, os, re

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
NEXT = os.path.join(ROOT, "configs", "screening-next")
FINALS = os.path.join(ROOT, "configs", "comparison", "trials")
BIN, MI = "target/release/async-runtime-latency", "target/release-mimalloc/async-runtime-latency"
FILES = {"tokio-a10a": "tokio-knob", "tokio-a10a-timer": "tokio-knob", "smol-a10a": "smol", "smol-a10a-timer": "smol", "compio-a10a": "compio-knob",
         "monoio-a10a": "monoio-knob", "monoio-a10a-spin": "monoio-knob", "glommio-a10a": "glommio-knob", "glommio-a10a-spin": "glommio-knob"}
ALL4 = "spawn wake timer1ms echo64"
PASS_WL = {"tokio-a10a-timer": "timer1ms", "smol-a10a-timer": "timer1ms", "monoio-a10a-spin": "timer1ms", "glommio-a10a-spin": "timer1ms"}
# The keys each runtime accepts in ARL_KNOBS: src/adapters.rs check() lists (glommio :73, monoio :118, compio :263), smol_knobs_ok in src/main.rs,
# and the settings match in src/tuned_rt.rs for tokio.
KEYS_OK = {
    "tokio-knob": {"flavor", "pinned", "pinned_cores", "cfg", "worker_driven", "driven", "timer", "spinner_us", "nodelay", "worker_threads",
                   "event_interval", "global_queue_interval", "max_blocking_threads", "thread_keep_alive_ms", "lifo_slot", "disable_lifo_slot"},
    "smol": {"timer", "spinner_us"},
    "glommio-knob": {"pin_core", "spin_before_park_us", "nodelay", "ring_depth", "io_memory_kb", "preempt_timer_us", "spinner_us"},
    "monoio-knob": {"pin_core", "driver", "entries", "nodelay", "sqpoll_idle_ms", "coop_taskrun", "defer_taskrun", "timer", "single_issuer", "cq_entries", "spinner_us"},
    "compio-knob": {"pin_core", "event_interval", "nodelay", "sqpoll_idle_ms", "entries", "thread_pool_limit", "spinner_us"},
}
ENV_OK = {"ARL_KNOBS", "ARL_TIMERSLACK_NS", "ARL_SMOL_PIN_CORE", "ARL_SMOL_NODELAY"}


def trials(name):
    out = {}
    for l in open(os.path.join(NEXT, name + ".trials")):
        l = l.rstrip("\n")
        if not l or l.startswith("#"): continue
        n, b, rt, env = l.split("|")
        e = dict(kv.split("=", 1) for kv in env.split(";") if kv)
        out[n] = (b, rt, e)
    return out


def knobs(e): return json.loads(e.get("ARL_KNOBS", "{}"))
def finals(): return {l.split("|")[0]: l.strip().split("|", 3) for l in open(FINALS) if l.strip() and not l.startswith("#")}


def passes():
    """Active lines plus the lines of an earlier launch kept in the header as `# launch N: <line>`."""
    out = {}
    for l in open(os.path.join(NEXT, "passes")):
        l = l.strip(); m = re.match(r"# launch \d: (aws-.*)", l)
        l = m[1] if m else ("" if l.startswith("#") else l)
        if l: out[l.split("|")[0]] = l.split("|")
    return out


def cell_refusal(rt, wl, k, e):
    """The reason the binary refuses this cell, or None (the rules of src/w2.rs, src/adapters.rs and main.rs)."""
    sp, timer = k.get("spinner_us", 0), k.get("timer")
    ok = KEYS_OK[rt]
    if rt == "smol" and e.get("ARL_KNOBS") is None: ok = set()
    if set(k) - ok: return f"unsupported key {sorted(set(k) - ok)}"
    if timer == "timerfd" and rt in ("tokio-knob", "smol") and wl != "timer1ms": return "timerfd off timer1ms"
    if rt == "compio-knob" and timer: return "compio takes no timer"
    if sp:
        if rt == "tokio-knob" and not (k.get("driven") is True and k.get("worker_threads") == 1): return "tokio spinner needs driven and one worker"
        if rt in ("monoio-knob", "glommio-knob"):
            if wl != "timer1ms": return "spinner only on timer1ms"
            if sp == "forever" or sp > 1000: return "spinner past the interval"
            if rt == "monoio-knob" and timer != "timerfd": return "monoio spinner needs timerfd"
    if rt == "tokio-knob" and (timer or k.get("driven")) and "flavor" not in k: return "needs flavor"
    if "driven" in k and k["driven"] and k.get("flavor") != "multi_thread": return "driven needs multi_thread"
    if "ARL_TIMERSLACK_NS" in e and not 1 <= int(e["ARL_TIMERSLACK_NS"]) <= 2**31 - 1: return "slack out of range"
    return None


def test_every_file_has_a_base_an_aa_twin_the_cmp_final_and_its_contrasts():
    f = finals()
    for name, rt in FILES.items():
        t = trials(name); short = name.split("-")[0]
        assert {f"{short}-base", f"{short}-aa", f"{short}-final"} <= set(t), name
        assert t[f"{short}-aa"] == t[f"{short}-base"], name
        assert [t[f"{short}-base"][0], t[f"{short}-base"][1]] == [BIN, rt]
        assert t[f"{short}-base"][2].get("ARL_KNOBS") == (f[f"{short}-base"][3].split("=", 1)[1] if "ARL_KNOBS=" in f[f"{short}-base"][3] else None), name
        assert t[f"{short}-final"][2] == dict(kv.split("=", 1) for kv in f[f"{short}-final"][3].split(";")), name
        lines = [l for l in open(os.path.join(NEXT, name + ".trials")) if l.startswith("# contrast: ")]
        got = sorted(l[len("# contrast: "):].strip() for l in lines)
        assert len(got) == len(set(got)), name
        lever = [n for n in t if n not in (f"{short}-base", f"{short}-aa", f"{short}-final", "smol-final-knobpath")]
        want = {f"{n}|{short}-base" for n in t if n != f"{short}-base"}      # every trial against the base, as before
        want |= {f"{n}|{short}-final" for n in lever}                        # every lever against its own final: the lever contrast
        if short == "smol":                                                  # a knob-arm lever is also read against the knob arm alone
            want |= {f"{n}|smol-final-knobpath" for n in lever if "ARL_KNOBS" in t[n][2]}
            want.add("smol-final-knobpath|smol-final")
        assert set(got) == want, (name, set(got) ^ want)


def test_every_trial_is_one_lever_on_the_final_and_only_known_variables():
    for name in FILES:
        short = name.split("-")[0]; t = trials(name); fin = t[f"{short}-final"]
        for n, (b, rt, e) in t.items():
            assert b in (BIN, MI) and set(e) <= ENV_OK, n
            if n in (f"{short}-base", f"{short}-aa", f"{short}-final", "smol-final-knobpath"): continue
            fk, k = knobs(fin[2]), knobs(e)
            levers = {x for x in set(k) | set(fk) if k.get(x) != fk.get(x)} | {v for v in e if v != "ARL_KNOBS" and e[v] != fin[2].get(v)} | ({"binary"} if b != fin[0] else set())
            if short == "tokio" and "driven" in levers:
                assert levers <= {"driven", "timer", "spinner_us", "event_interval", "global_queue_interval"} and len(levers) <= 3, (n, levers)   # P3, P5 need P4: the label says driven
                assert "-driven" in n, n
            elif n == "tokio-final-currentthread": assert levers == {"flavor", "worker_threads"} and k == {"flavor": "current_thread"}, (n, k)   # one thread, no other key
            elif n == "smol-final-timerfd-spin1000": assert levers == {"timer", "spinner_us"}, (n, levers)   # timerfd and the spinner together
            else: assert len(levers) == 1, (n, levers)
            if "-driven" in n: assert k.get("driven") is True, n


def test_no_cell_of_a_pass_is_refused_by_the_binary():
    ps = passes()
    for name, rt in FILES.items():
        label = "aws-" + name
        assert label in ps, label
        wl = ps[label][2].split()
        assert wl == PASS_WL.get(name, ALL4).split(), label
        assert ps[label][1] == f"configs/screening-next/{name}.trials" and ps[label][3] == "TRIAL_GRACE_S=15", label
        for n, (b, r, e) in trials(name).items():
            assert r == rt
            for w in wl: assert cell_refusal(r, w, knobs(e), e) is None, (n, w, cell_refusal(r, w, knobs(e), e))


def test_the_refusal_rules_catch_a_bad_cell():
    assert cell_refusal("monoio-knob", "spawn", {"timer": "timerfd", "spinner_us": 50}, {})
    assert cell_refusal("glommio-knob", "timer1ms", {"spinner_us": "forever"}, {})
    assert cell_refusal("glommio-knob", "timer1ms", {"spinner_us": 1001}, {})
    assert cell_refusal("tokio-knob", "spawn", {"flavor": "multi_thread", "timer": "timerfd"}, {})
    assert cell_refusal("tokio-knob", "timer1ms", {"flavor": "multi_thread", "spinner_us": 50}, {})
    assert cell_refusal("smol", "spawn", {"timer": "timerfd"}, {"ARL_KNOBS": "{}"})
    assert cell_refusal("smol", "timer1ms", {"timer": "timerfd"}, {"ARL_KNOBS": "{}"}) is None
    assert cell_refusal("compio-knob", "spawn", {"spiner_us": 1000}, {})                     # an unknown key
    assert cell_refusal("smol", "spawn", {"pin_core": 3}, {"ARL_KNOBS": "{}"})
    assert cell_refusal("compio-knob", "spawn", {"spinner_us": 1000}, {}) is None


def test_smol_levers_keep_the_final_s_pin_and_nodelay():
    """src/main.rs: the knob arm of smol calls smol_env(), which reads ARL_SMOL_PIN_CORE and ARL_SMOL_NODELAY."""
    main = open(os.path.join(ROOT, "src", "main.rs")).read()
    arm = main[main.index('("smol" | "smol-knob", _)'):main.index('("smol", _) =>')]
    assert "smol_env();" in arm
    env = main[main.index("fn smol_env()"):]
    assert "ARL_SMOL_PIN_CORE" in env and "ARL_SMOL_NODELAY" in env
    for name in ("smol-a10a", "smol-a10a-timer"):
        for n, (b, rt, e) in trials(name).items():
            if n not in ("smol-base", "smol-aa"):
                assert e["ARL_SMOL_PIN_CORE"] == "3" and e["ARL_SMOL_NODELAY"] == "0", n


def test_launches_are_split_in_two_commits_by_passes_file_history():
    """The active lines are launch 2 (compio, monoio, glommio); launch 1 (tokio, smol) is kept in the header as `# launch 1: <line>`."""
    text = open(os.path.join(NEXT, "passes")).read()
    held = {m[1].split("|")[0] for m in re.finditer(r"^# launch 1: (aws-.*)$", text, re.M)}
    active = {l.split("|")[0] for l in text.splitlines() if l.startswith("aws-")}
    assert "A10 Round A" in text and "Launch 2" in text
    assert held == {"aws-tokio-a10a", "aws-tokio-a10a-timer", "aws-smol-a10a", "aws-smol-a10a-timer"}
    assert active == {"aws-compio-a10a", "aws-monoio-a10a", "aws-monoio-a10a-spin", "aws-glommio-a10a", "aws-glommio-a10a-spin"}


def test_no_spinner_of_50_us_and_the_tokio_timerfd_cells_name_flavor_and_workers():
    """The diagnostic run: spinner_us 50 did nothing on any runtime; a timerfd row without flavor exited 2 (unknown flavor None)."""
    for name in FILES:
        for n, (b, rt, e) in trials(name).items():
            assert knobs(e).get("spinner_us") != 50, n
    t = trials("tokio-a10a-timer")
    assert {"tokio-final-timerfd", "tokio-final-timerfd-driven", "tokio-final-timerfd-driven-spin1000"} <= set(t)
    for n in t:
        if "timerfd" in n:
            k = knobs(t[n][2]); assert k["flavor"] == "multi_thread" and k["worker_threads"] == 1 and k["timer"] == "timerfd", n

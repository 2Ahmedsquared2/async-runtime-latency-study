"""docs/p1-registration.md: the rule of the paid latency run P1 in code. Every rule is shown to say yes and to say no.

A cell is a list of block ratios per host. rt2 / rival: under 1 is good for rt2. after / before: above 1 is worse."""
import base64, collections, contextlib, copy, csv, gzip, json,math, os, random, re, shutil, signal, struct,subprocess, sys, tarfile
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import p1_verdict as v
import round2_unpack

ORD, QUIET = "ordinary", "quiet"
STWE = ("spawn", "wake", "timer1ms", "echo64")
F0 = {0: 0.0, 1: 0.0, 2: 0.0}


def page():
    with open(os.path.join(ROOT, "docs", "p1-registration.md")) as f:
        return f.read()


def three(a, b=None, c=None):
    """The blocks of the three Intel hosts."""
    return {0: list(a), 1: list(b or a), 2: list(c or a)}


# --- the counts

def test_the_counts_are_the_exact_binomial_ones():
    at = lambda m: tuple(v.called_at(n, m) for n in (48, 32, 16))
    assert at(906) == (39, 28, 16) and at(48) == (36, 26, 15) and at(6) == (34, 24, 14)
    assert v.called_at(16, 2) == 13 and tuple(v.shown_at(n) for n in (48, 32, 16)) == (32, 23, 13)
    # worked out by hand from the tails: one block of 16 lost, and no count is rare enough for 906 cells
    assert 2 ** -16 <= 0.05 / 906 / 2 < 2 ** -15 and v.called_at(15, 906) is None


# --- the words of F

def word(hosts, floors=F0, m=906):
    return v.word(hosts, {h: floors[h] for h in hosts}, m)


def test_ahead_and_behind():
    assert word(three([0.9] * 16)) == "ahead" and word(three([1.1] * 16)) == "behind"
    # 39 of 48 blocks are enough, and 38 are not
    at = lambda r, k: three([r] * 13 + [1.0] * 3, [r] * 13 + [1.0] * 3, [r] * (k - 26) + [1.0] * (42 - k))
    for r, said in ((0.9, "ahead"), (1.1, "behind")):
        assert word(at(r, 39)) == said and word(at(r, 38)) == "cannot tell"
    # exactly 5% is not more than 5%
    assert word(three([1.05] * 16)) == "level" and word(three([1 / 1.05] * 16)) == "level"
    # 39 blocks agree, and one host's median is level
    for r in (0.9, 1.1):
        assert word(three([r] * 16, [r] * 16, [r] * 7 + [1.0] * 9)) == "cannot tell"
    # one host's copies are as far apart as the lead
    for r in (0.9, 1.1):
        assert word(three([r] * 16), {**F0, 2: 0.12}) == "cannot tell"
        assert word(three([r] * 16), {**F0, 2: 0.09}) == ("ahead" if r < 1 else "behind")


def test_level_is_shown_and_a_steady_gap_of_7_percent_is_not_level():
    assert word(three([1.02, 0.98] * 8)) == "level"
    assert word(three([1.07] * 16)) == "behind" and word(three([1.07] * 6 + [1.04] * 10)) == "level"
    # 7% in 38 blocks of 48: neither behind nor level
    assert word(three([1.07] * 13 + [1.0] * 3, [1.07] * 13 + [1.0] * 3, [1.07] * 12 + [1.0] * 4)) == "cannot tell"
    # 32 of 48 blocks have to be inside 10% on each side, and 31 do not do
    wide = lambda far, r: three([1.0] * 10 + [r] * 6, [1.0] * 11 + [r] * 5, [1.0] * (27 - far) + [r] * (far - 11))
    for r in (1.2, 0.8):
        assert word(wide(16, r)) == "level" and word(wide(17, r)) == "cannot tell"
    # copies that are over 5% apart on one host
    assert word(three([1.0] * 16), {**F0, 1: 0.05}) == "level" and word(three([1.0] * 16), {**F0, 1: 0.06}) == "cannot tell"


def test_no_result():
    assert word({}) == "no result" and v.word(three([0.9] * 16), {0: 0.0, 1: None, 2: 0.0}, 906) == "no result"
    assert word(three([0.9] * 16, [0.9] * 16, [0.9] * 11)) == "no result" and word(three([0.9] * 16, [0.9] * 16, [0.9] * 12)) == "ahead"


def test_one_host_speaks_only_when_all_16_blocks_agree():
    one = lambda rs, m=906: v.word({3: rs}, {3: 0.0}, m)
    assert one([0.9] * 16) == "ahead" and one([0.9] * 15 + [1.0]) == "cannot tell" and one([0.9] * 15) == "cannot tell"
    assert one([1.1] * 16) == "behind" and one([1.1] * 15 + [1.0]) == "cannot tell"
    # the named tests need 14 of 16
    assert one([1.1] * 14 + [1.0] * 2, 6) == "behind" and one([1.1] * 13 + [1.0] * 3, 6) == "cannot tell"


def test_swapping_rt2_and_the_rival_turns_ahead_into_behind_and_back():
    other = {"ahead": "behind", "behind": "ahead"}
    rng, seen = random.Random(1), collections.Counter()
    for _ in range(4000):
        mid, wide = rng.choice((0.8, 0.9, 0.94, 1.0, 1.06, 1.12, 1.3)), rng.choice((0.0, 0.02, 0.06))
        hosts = {h: [mid * math.exp(rng.gauss(0, wide)) for _ in range(16)] for h in range(3)}
        floors = {h: rng.choice((0.0, 0.03, 0.08, 0.115)) for h in range(3)}
        said = v.word(hosts, floors, 906)
        assert v.word({h: [1 / r for r in rs] for h, rs in hosts.items()}, floors, 906) == other.get(said, said)
        seen[said] += 1
    assert set(seen) == {"ahead", "behind", "level", "cannot tell"} and min(seen.values()) > 50


# --- the words of C and of the wake control

def test_better_worse_within_and_open():
    say = lambda hosts, floors=F0, limit=0.10, m=48: v.changed(hosts, {h: floors[h] for h in hosts}, limit, m)
    at = lambda r, k: three([r] * 12 + [1.0] * 4, [r] * 12 + [1.0] * 4, [r] * (k - 24) + [1.0] * (40 - k))
    assert say(at(1.03, 36)) == "worse" and say(at(1.03, 35)) == "within"
    assert say(at(0.97, 36)) == "better" and say(at(0.97, 35)) == "within"
    # 2% is not beyond 2%, one host is level, or one host's copies differ by as much
    assert say(three([1.02] * 16)) == "within" and say(three([1.03] * 16, [1.03] * 16, [1.0] * 9 + [1.03] * 7)) == "within"
    assert say(three([1.03] * 16), {**F0, 1: 0.04}) == "within" and say(three([0.97] * 16), {**F0, 1: 0.04}) == "within"
    # over the limit in 17 of 48 blocks: 31 are under it, and 32 are needed
    far = lambda k: three([1.0] * 10 + [1.2] * 6, [1.0] * 11 + [1.2] * 5, [1.0] * (27 - k) + [1.2] * (k - 11))
    assert say(far(16)) == "within" and say(far(17)) == "open"
    # the copies are further apart than the limit
    assert say(three([1.0] * 16), {**F0, 0: 0.11}) == "open" and say(three([1.0] * 16), {**F0, 0: 0.11}, limit=0.15) == "within"
    assert say(three([1.0] * 16), limit=0.05) == "within" and v.changed({}, {}, 0.05, 48) == "no result"
    assert v.changed(three([1.3] * 16), {0: None, 1: 0.0, 2: 0.0}, 0.05, 48) == "no result" and say(three([1.3] * 11)) == "no result"
    # the same rule for the 12 cells of the wake control: 34 of 48 are enough there
    assert v.called_at(48, 12) < 36 and say(at(1.03, 35), m=12) == "worse"


def test_what_the_wake_control_says():
    """noahead / base, ahead-said / noahead, and whether ahead-said is as near to noahead as noahead's own copy is on every host."""
    assert v.control("better", "within", True) == "placement"
    for said in (("better", "within", False), ("better", "open", True), ("better", "better", True), ("worse", "within", True)):
        assert v.control(*said) == "open", said
    assert v.control("better", "worse", False) == "the setting" and v.control("within", "within", True) == "no difference"
    assert v.control("no result", "within", True) == v.control("better", "no result", True) == "no result"


# --- the planted fault and the copies

def test_the_planted_fault_is_seen_on_a_host_by_itself():
    calm = [1.01, 0.99] * 8
    assert v.seen([1.1] * 13 + [1.0] * 3, calm) and not v.seen([1.1] * 12 + [1.0] * 4, calm)
    assert not v.seen([1.02] * 16, calm) and v.seen([1.03] * 16, calm) and not v.seen([0.9] * 16, calm)
    # the copies differ by as much as the wait
    apart = [1.12] * 9 + [0.95] * 7
    assert not v.seen([1.1] * 16, apart) and v.seen([1.15] * 16, apart)
    # copies that are called different are no copies; too few blocks see nothing
    assert not v.seen([1.5] * 16, [1.1] * 16) and not v.seen([1.5] * 11, calm) and not v.seen([1.5] * 16, calm[:11]) and v.seen([1.5] * 12, calm)


def test_copies_that_are_called_different():
    assert v.differ([1.06] * 13 + [1.0] * 3) and not v.differ([1.06] * 12 + [1.0] * 4)
    assert v.differ([0.94] * 16) and not v.differ([1.05] * 16) and not v.differ([1.0] * 16)


# --- the pooled p99.9 of timer1ms

def ticks(tail, n=15000, over=30):
    """One run: n + over samples, half of `over` at `tail` and the rest further out. With 15,030 samples its p99.9 is `tail`. The tail needs a spread: were all
    of it at one value, a side with 9 slow runs of 16 would show the same p99.9 as one with 16, and no shuffle could tell them apart."""
    return ((500, n), (tail, over // 2), (2 * tail, over // 3), (4 * tail, over // 6))


def test_a_tail_at_one_value_cannot_be_told():
    flat = lambda tail: tuple(((500, 15000), (tail, 30)) for _ in range(16))
    assert v.pooled_test(flat(800), flat(1000), v.SEEDS[0])[3] > 0.3


def test_a_pooled_percentile_adds_the_counts():
    # 1,000 and 3,000 samples: the 3,996th of 4,000 is the first at 900
    a, b = ((10, 995), (900, 5)), ((10, 3000),)
    assert v.pooled_p999([a, b]) == 900 and v.pooled_p999([a, b, b]) == 10
    # against counting one by one, on made-up runs
    rng = random.Random(3)
    runs = [tuple(sorted(collections.Counter(int(rng.lognormvariate(5, 1)) + 1 for _ in range(700)).items())) for _ in range(6)]
    flat = sorted(x for r in runs for x, n in r for _ in range(n))
    assert v.pooled_p999(runs) == flat[math.ceil(len(flat) * 999 / 1000) - 1]


def test_the_draws_are_those_of_whole_runs():
    """The quick sums of the test give the same percentile as adding the histograms of the drawn runs."""
    rng = random.Random(4)
    runs = [tuple(sorted(collections.Counter(int(rng.lognormvariate(5, 1)) + 1 for _ in range(900)).items())) for _ in range(8)]
    of = v.Pool(runs)
    for _ in range(300):
        some = [rng.randrange(8) for _ in range(5)]
        assert of.p999(sum(of.packed[i] for i in some)) == v.pooled_p999([runs[i] for i in some])


def plain_pooled_test(a, b, seed):
    """The test as the page describes it, adding histograms run by run: what the quick one has to equal to the last digit."""
    n, runs = len(a), [*a, *b]
    shuffles, boots = v._draws(seed, n)
    ratio = v.pooled_p999(a) / v.pooled_p999(b)
    hits = 0
    for some in shuffles:
        rest = [runs[i] for i in range(2 * n) if i not in some]
        hits += abs(math.log(v.pooled_p999([runs[i] for i in some]) / v.pooled_p999(rest))) >= abs(math.log(ratio)) - 1e-12
    spread = sorted(v.pooled_p999([a[i] for i in x]) / v.pooled_p999([b[i] for i in y]) for x, y in boots)
    return ratio, v._share(spread, 0.025), v._share(spread, 0.975), (hits + 1) / (v.DRAWS + 1)


@pytest.fixture
def few_draws(monkeypatch):
    monkeypatch.setattr(v, "DRAWS", 300)
    v._draws.cache_clear()
    yield
    v._draws.cache_clear()


def test_the_quick_pooled_test_equals_the_plain_one(few_draws):
    rng = random.Random(5)
    side = lambda mean: tuple(tuple(sorted(collections.Counter(int(rng.lognormvariate(mean, 1)) + 1 for _ in range(400)).items())) for _ in range(12))
    for a, b in ((side(5), side(5)), (side(5), side(5.3)), (side(7), side(4))):      # the last two sides share few values
        for seed in v.SEEDS:
            assert v._pooled_test(a, b, seed) == plain_pooled_test(a, b, seed)


def test_several_processes_give_what_one_gives():
    # with all draws: a worker loads the script afresh
    jobs = [(tuple(ticks(1000 + i) for i in range(12)), tuple(ticks(x + 7 * i) for i in range(12)), seed) for x in (1000, 1040, 1300) for seed in v.SEEDS]
    assert v._pooled_tests(jobs, 2) == [v._pooled_test(*job) for job in jobs]


def test_the_score_makes_its_pooled_tests_before_it_needs_them(monkeypatch):
    """Every pooled test of the cells goes through the list that the processes share, once, and none is left to be made one by one."""
    asked = []
    monkeypatch.setattr(v, "_tested", {})
    monkeypatch.setattr(v, "_pooled_tests", lambda jobs: asked.append(jobs) or [(1.0, 0.99, 1.01, 1.0) if a == b else (0.8, 0.79, 0.81, 1e-9) for a, b, _ in jobs])
    monkeypatch.setattr(v, "_pooled_test", lambda *job: pytest.fail("made one by one"))
    assert {r.word for r in rows(v.score(made(hosts=(3,))), "AMD", test="timer1ms", metric="p99.9")} == {"ahead"}
    # first the copies with the seed that decides, then the cells with both seeds
    assert [{seed for *_, seed in jobs} for jobs in asked] == [{v.SEEDS[0]}, set(v.SEEDS)] and all(len(jobs) == len(set(jobs)) for jobs in asked)


def test_the_pooled_test_says_each_word_and_turns_when_swapped():
    low, high = tuple(ticks(1000 + i) for i in range(16)), tuple(ticks(1300 + i) for i in range(16))
    say = lambda a, b, floor=0.0, seed=v.SEEDS[0]: v.pooled_word(a, b, floor, seed, v.POOLED_FAMILY)
    for seed in v.SEEDS:
        assert say(low, high, seed=seed) == "ahead" and say(high, low, seed=seed) == "behind"
        assert say(low, tuple(ticks(1001 + i) for i in range(16)), seed=seed) == "level"
    ratio, lo, hi, p = v.pooled_test(low, high, v.SEEDS[0])
    assert 0.76 < lo <= ratio <= hi < 0.79 and p == 1 / (v.DRAWS + 1)
    # one run with a tail holds the whole difference: the runs do not agree
    odd = tuple(ticks(1000) for _ in range(15)) + (ticks(5000, over=3000),)
    assert say(odd, tuple(ticks(1000) for _ in range(16))) == "cannot tell"
    # a lead no larger than what the copies differ by, copies that are apart, and no copies
    assert say(low, high, 0.35) == "cannot tell" and say(low, low, 0.06) == "cannot tell" and say(low, high, None) == "no result"
    # under 100,000 samples on one side, and under 12 blocks
    assert say(tuple(ticks(1000, 6000) for _ in range(16)), high) == "no result" and say(low[:11], high[:11]) == "no result"
    assert say(low[:12], high[:12]) == "ahead"


# --- the rows

def test_the_outcome_of_a_row():
    say = lambda *words: v.outcome(dict(enumerate(words)))
    assert say("ahead", "ahead") == "ahead" and say("ahead", "level") == "level" and say("level", "level") == "level"
    assert say("ahead", "cannot tell") == "cannot tell" and say("cannot tell", "no result", "ahead") == "no result"
    assert say("no result", "behind", "ahead", "ahead") == "behind" and v.outcome({}) == "no result"


def test_a_lead_in_the_echo_counts_only_if_the_twin_has_it_too():
    assert v.with_twin("ahead", "ahead") == "ahead" and v.with_twin("ahead", "no result") == "no result"
    for twin in ("level", "cannot tell", "behind"):
        assert v.with_twin("ahead", twin) == "cannot tell"
    for said in ("behind", "level", "cannot tell", "no result"):
        assert v.with_twin(said, "ahead") == said


# --- what is registered

def test_the_45_trials_and_the_runs_of_a_host():
    assert len(v.TRIALS) == 45
    runs = collections.Counter(test for t in v.TRIALS.values() for test in t.tests)
    assert runs == {"spawn": 27, "wake": 35, "timer1ms": 36, "echo64": 29, "order-burst-32x200": 3}
    assert sum(runs[w] for w in STWE) == 127
    assert v.BLOCKS * (2 * sum(runs[w] for w in STWE) + 3) == 4112
    # the knob strings of the wake control have one length
    long = {len(v.TRIALS[t].settings) for t in ("rt2-noahead", "rt2-noahead-aa", "rt2-ahead-said", "rt2-base-padded")}
    assert long == {len(v.TRIALS["rt2-base"].settings) + 19}
    for a, b in v.COPIES:
        assert v.TRIALS[a][:3] == v.TRIALS[b][:3]


def test_a_line_that_was_registered_before_is_word_for_word_the_same():
    def lines(name):
        with open(os.path.join(ROOT, "configs", "rt2", name)) as f:
            return {ln.split("|")[0]: tuple(ln.split("|")[1:]) for ln in f.read().splitlines() if ln and ln[0] != "#"}
    old = lines("rivals.trials")
    assert set(old) <= set(v.TRIALS) and all(v.TRIALS[t][:3] == line for t, line in old.items())
    assert v.TRIALS["tokio-final"][:3] == lines("latency.trials")["tokio-final"]


def test_the_cells_of_each_family():
    f = v.f_cells()
    assert len(f) == len(set(f)) == 906 == v.FAMILY["F"]
    one = collections.Counter((c.row, c.test) for c in f if c.when == ORD and c.metric == "p50")
    assert one == {("rt2-base", "spawn"): 18, ("rt2-base", "wake"): 21, ("rt2-base", "timer1ms"): 25, ("rt2-base", "echo64"): 18,
                   ("rt2-park", "spawn"): 9, ("rt2-park", "wake"): 9, ("rt2-park", "timer1ms"): 10, ("rt2-park", "echo64"): 9,
                   ("rt2-prewake", "timer1ms"): 25, ("rt2-noahead", "echo64"): 18, ("rt2-park-noahead", "echo64"): 9}
    assert sum(one.values()) == 171 and sum(c.metric == "p99.9" and c.when == ORD for c in f) == 111
    assert not [c for c in f if c.other == "tokio-aa" or (c.test, c.metric) == ("timer1ms", "p99.9")]
    assert len(v.pooled_cells()) == 120 == v.POOLED_FAMILY and {c.metric for c in v.pooled_cells()} == {"p99.9"}
    c = v.c_cells()
    assert len(c) == 48 == v.FAMILY["C"] and collections.Counter((x.row, x.other) for x in c) == dict.fromkeys(v.CHANGES.values(), 16)
    assert len(v.control_cells()) == 12 == v.FAMILY["control"]
    assert v.NAMED == {"Intel": [("rt2-base", "monoio-spin-op", "wake", "p99", ORD), ("rt2-base", "monoio-spin-op", "wake", "p99", QUIET)],
                       "AMD": [("rt2-base", "tokio-ct-awake", "wake", "p50", ORD), ("rt2-base", "smol-spin", "wake", "p50", ORD)],
                       "6975P": [("rt2-base", "monoio-spin-op", "wake", "p99", ORD), ("rt2-base", "monoio-spin-op", "wake", "p99", QUIET)]}
    assert sum(map(len, v.NAMED.values())) == 6 == v.FAMILY["N"] and all(set(cs) <= set(f) for cs in v.NAMED.values())


# --- a whole run, made up

BASE = {"p50": 1000, "p99": 2000, "p99.9": 4000}


def made(change=(), hosts=range(5), rt2=0.8):
    """Every run of P1. rt2 is at `rt2` times the rivals. change: {(host, pass, trial, test, metric), any of them None: factor}."""
    out, change = {}, dict(change)
    for h in hosts:
        for when in (ORD, QUIET):
            for name, t in v.TRIALS.items():
                for test in t.tests:
                    if test not in STWE:
                        continue
                    f = {}
                    for metric in BASE:
                        f[metric] = (rt2 if name.startswith("rt2-") else 1.0) * (1.3 if name == "rt2-planted" else 1.0)
                        for k, x in change.items():
                            if all(a is None or a == b for a, b in zip(k, (h, when, name, test, metric))):
                                f[metric] *= x
                    run = {m: BASE[m] * f[m] for m in BASE}
                    ends = v.sleep_bound(name, test)
                    run |= {"count": 15030 if test == "timer1ms" else 500000, "sleeps": 1.0 if ends and ends[0] else 0.0, "cpu": 1.0,
                            "hist": ticks(round(4000 * f["p99.9"])) if test == "timer1ms" else None}
                    out[h, when, name, test] = {b: dict(run) for b in range(1, 17)}
    return out


def rows(got, where="Intel", **only):
    return [r for r in got.rows[where] if all(getattr(r, k) == x for k, x in only.items())]


@pytest.fixture(scope="module")
def lead():
    return v.score(made())


def test_a_lead_everywhere_and_the_same_run_the_other_way_round(lead):
    for where in ("Intel", "AMD", "6975P"):
        assert len(lead.rows[where]) == 135 and {r.word for r in lead.rows[where]} == {"ahead"}
        assert v.everywhere(lead, where)
    lag = v.score(made(rt2=1.25))
    assert {r.word for w in lag.rows for r in lag.rows[w]} == {"behind"} and not v.everywhere(lag, "AMD")
    assert {w for w in lead.named["Intel"].values()} == {"ahead"} and {w for w in lag.named["AMD"].values()} == {"behind"}


def test_one_line_behind_in_one_pass_makes_the_row_behind():
    got = v.score(made({(None, QUIET, "smol-spin", "spawn", "p99"): 0.7}))
    hit, = rows(got, row="rt2-base", test="spawn", metric="p99", runtime="smol")
    assert hit.word == "behind" and [(c.other, c.when) for c, w in hit.cells.items() if w == "behind"] == [("smol-spin", QUIET)]
    assert {r.word for r in rows(got) if r != hit} == {"ahead"} and not v.everywhere(got, "Intel")


def test_the_echo_needs_the_twin():
    got = v.score(made({(None, None, "rt2-noahead", "echo64", "p50"): 1.25}))
    assert {r.word for r in rows(got, row="rt2-base", test="echo64", metric="p50")} == {"cannot tell"}
    assert {r.word for r in rows(got, row="rt2-park", test="echo64")} == {"ahead"} == {r.word for r in rows(got, row="rt2-base", test="echo64", metric="p99")}


@pytest.mark.parametrize("row, twin, lines", [("rt2-base", "rt2-noahead", 18), ("rt2-park", "rt2-park-noahead", 9)])
def test_the_list_of_cells_has_the_words_of_the_rows_in_the_echo(row, twin, lines):
    """Rows, cells and the printed list have one word for a cell, in each of the two rows of rt2 that have a twin."""
    def printed(data):
        got = v.score(data)
        intel = v.report(got).split("## Intel")[1].split("## AMD")[0]
        words = [m[1] for ln in intel.splitlines() if (m := re.match(rf"- {row} / [\w-]+, echo64 p50, \w+ pass: ([a-z ]+) \(", ln))]
        assert len(words) == 2 * lines and {r.word for r in rows(got, row=row, test="echo64", metric="p50")} == set(words)
        assert {w for r in rows(got, row=row, test="echo64", metric="p50") for w in r.cells.values()} == set(words)
        return set(words)
    assert printed(made(hosts=(0, 1, 2))) == {"ahead"}
    assert printed(made({(None, None, twin, "echo64", "p50"): 1.25}, hosts=(0, 1, 2))) == {"cannot tell"}
    gone = made(hosts=(0, 1, 2))
    for h in range(3):
        for when in (ORD, QUIET):
            gone[h, when, twin, "echo64"] = {}
    assert printed(gone) == {"no result"}


def test_a_named_cell_carries_the_word_of_its_own_family():
    data = made()
    for b in (1, 2):      # 14 of 16 blocks: enough for 6 cells and not for 906
        data[3, ORD, "smol-spin", "wake"][b]["p50"] = data[3, ORD, "smol-spin-helper", "wake"][b]["p50"] = 800
    got = v.score(data)
    smol, = rows(got, "AMD", row="rt2-base", test="wake", metric="p50", runtime="smol")
    said = {(c.other, c.when): w for c, w in smol.cells.items()}
    assert said["smol-spin", ORD] == "ahead" and said["smol-spin-helper", ORD] == "cannot tell"


def blind(*hosts, test="wake"):
    """These hosts do not see the planted wait in this test."""
    return {(h, QUIET, "rt2-planted", test, "p50"): 1 / 1.3 for h in hosts}


def words_of(got, where, wake):
    """Every word of a set, in wake or in the other three tests."""
    mine = lambda cells: {c: w for c, w in cells.items() if (c.test == "wake") == wake}
    return ({r[:4]: (r.word, r.cells) for r in rows(got, where) if (r.test == "wake") == wake}, mine(got.cells[where]), mine(got.named[where]), mine(got.changes[where]),
            mine(got.controls[where]), got.control[where] if wake else None)


def section(got, where):
    return v.report(got).split(f"\n## {where}\n")[1].split("\n## ")[0]


ALONE = "### Behind in wake, on a host that did not see the planted wait"


def behind_there(got, where):
    """What the report prints under the heading for hosts that are lost for wake alone, or None without the heading."""
    text = section(got, where)
    return [ln for ln in text.split(ALONE)[1].split("\n| rt2 |")[0].splitlines() if ln.startswith("- ")] if ALONE in text else None


def test_the_planted_wait_is_judged_in_the_quiet_pass_and_in_p50_alone(drawn):
    drawn()
    both = {"wake": True, "timer1ms": True}
    assert v.score(made({(None, ORD, "rt2-planted", None, None): 1 / 1.3, (None, QUIET, "rt2-planted", None, "p99"): 1 / 1.3})).seen == dict.fromkeys(range(5), both)
    assert v.score(made(blind(1) | blind(3, test="timer1ms"))).seen == {0: both, 1: both | {"wake": False}, 2: both, 3: both | {"timer1ms": False}, 4: both}


@pytest.mark.parametrize("lost, where", [((4,), "6975P"), ((1,), "Intel"), ((0, 1), "Intel")])
def test_a_host_that_misses_the_wait_in_wake_is_lost_for_wake_alone(drawn, lost, where):
    """There the set is judged as if the host had sent nothing. spawn, timer1ms and echo64 keep every word."""
    drawn()
    # on the hosts that will be lost some figures differ, so that a word shows whether they were counted
    odd = {(h, None, *k): x for h in lost for k, x in {("tokio-ct", None, "p50"): 0.8, ("rt2-at229", None, "p50"): 1.2, ("rt2-noahead", "wake", "p99"): 0.7, ("monoio-spin-op", "wake", "p99"): 0.8}.items()}
    every, got, without = v.score(made(odd)), v.score(made(odd | blind(*lost))), v.score(made(odd, hosts=[h for h in range(5) if h not in lost]))
    assert words_of(got, where, False) == words_of(every, where, False) != words_of(without, where, False)
    assert words_of(got, where, True) == words_of(without, where, True) != words_of(every, where, True)
    for other in set(v.SETS) - {where}:
        assert all(words_of(got, other, wake) == words_of(every, other, wake) for wake in (True, False))
    left = {r.word for r in rows(got, where, test="wake")}
    assert left == ({"ahead"} if lost == (1,) else {"no result"})
    text, top = section(got, where), v.report(got).split("\n## ")[0]
    assert all(f"host-{h}, {v.MODELS[h]}: LOST FOR wake ALONE" in top for h in lost) and top.count("LOST") == len(lost)
    assert ("In wake two machines, not three." in text) == (lost == (1,)) and ("NO RESULT in wake, in the ordinary and the quiet pass: too few hosts." in text) == (lost != (1,))
    assert ("In wake the loss on shared machines stays the only evidence." in text) == (where == "6975P")
    # the printed blocks are those of the hosts that are judged: 16 for each, and all of a lost host's are over 1
    over = {test: re.search(rf"- rt2-at229 / rt2-pre229, {test} p50, ordinary pass: .*?(\d+ of \d+) blocks over 1", text)[1] for test in ("spawn", "wake")}
    hosts = len(v.SETS[where])
    assert over == {"spawn": f"{16 * len(lost)} of {16 * hosts}", "wake": f"0 of {16 * (hosts - len(lost))}"}


def test_a_host_that_misses_the_wait_in_the_timer_is_lost_for_everything(drawn):
    drawn()
    slow = {(h, None, "monoio-spin-op", "wake", "p99"): 0.5 for h in (1, 3)}      # rt2 is behind there, and nothing of a lost host is used
    without = v.score(made(slow, hosts=(0, 2, 4)))
    for more in ({}, blind(1, 3)):
        got = v.score(made(slow | blind(1, 3, test="timer1ms") | more))
        assert got.hosts["Intel"] == {ORD: [0, 2], QUIET: [0, 2]} and got.hosts["AMD"] == {ORD: [], QUIET: []}
        assert all(words_of(got, where, wake) == words_of(without, where, wake) for where in v.SETS for wake in (True, False))
        assert {r.word for r in rows(got, "AMD")} == {"no result"} == set(got.named["AMD"].values()) == set(got.changes["AMD"].values())
        assert not any(behind_there(got, where) for where in v.SETS) and v.everywhere(got, "Intel")


@pytest.mark.parametrize("h, where", [(4, "6975P"), (1, "Intel"), (3, "AMD")])
def test_a_loss_in_wake_on_a_host_that_missed_the_wait_is_printed(drawn, h, where):
    drawn()
    slow = {(h, ORD, "monoio-spin-op", "wake", "p99"): 0.64}      # rt2 / rival is 1.25
    got = v.score(made(slow | blind(h)))
    assert behind_there(got, where) == [f"- host-{h}, ordinary pass: rt2-base / monoio-spin-op, wake p99: behind, on a host that did not see the planted wait (1.250; 16 of 16 blocks over 1.05)"]
    assert not v.everywhere(got, where) and "every rival may not be written" in section(got, where) and "stays the only evidence" not in section(got, where)
    assert [behind_there(got, other) for other in v.SETS if other != where] == [None, None]
    # nor does the report say above the list that nothing was measured
    unmeasured = "wake was not measured on AMD."
    assert unmeasured not in section(got, where) and (unmeasured in section(v.score(made(blind(h))), where)) == (where == "AMD")
    # the rows say what the other hosts of the set say, and without the loss the sentence is theirs again
    assert {r.word for r in rows(got, where, test="wake")} == ({"ahead"} if where == "Intel" else {"no result"})
    assert v.everywhere(v.score(made(blind(h))), where) == (where == "Intel")
    # a pass with 11 blocks is lost as for any host
    data = made(slow | blind(h))
    for b in range(12, 17):
        del data[h, ORD, "rt2-base", "spawn"][b]
    assert behind_there(v.score(data), where) == []


def off(k, h, name, when, metric, x):
    """A run in which rt2 is level in wake, but for one line, which is at x times itself in k blocks of a host that did not see the wait there."""
    data = made(blind(h), rt2=1.0)
    for b in range(1, k + 1):
        data[h, when, name, "wake"][b][metric] *= x
    return v.score(data)


def near_there(got, where):
    """How many cells the report counts as higher for rt2 and not called behind, for the one host of a set that is lost for wake alone."""
    found, = re.findall(r"cells with a median more than 5% higher for rt2 that are not called behind: (\d+) of 180\.", section(got, where))
    return int(found)


HERE_NAMED = [(4, "6975P", "monoio-spin-op", ORD, "p99"), (4, "6975P", "monoio-spin-op", QUIET, "p99"), (1, "Intel", "monoio-spin-op", QUIET, "p99"),
              (3, "AMD", "smol-spin", ORD, "p50"), (3, "AMD", "tokio-ct-awake", ORD, "p50")]
# never named, named in another pass, and named for another set
NOT_NAMED = [(4, "6975P", "monoio-spin-null", ORD, "p99"), (3, "AMD", "smol-spin", QUIET, "p50"), (3, "AMD", "monoio-spin-op", ORD, "p99"),
             (4, "6975P", "smol-spin", ORD, "p50"), (1, "Intel", "tokio-ct-awake", ORD, "p50")]


@pytest.mark.parametrize("h, where, name, when, metric, least", [(*c, 14) for c in HERE_NAMED] + [(*c, 16) for c in NOT_NAMED])
def test_a_named_cell_needs_14_blocks_on_a_host_that_missed_the_wait_and_any_other_16(drawn, h, where, name, when, metric, least):
    drawn()
    for k in (13, 14, 15, 16):
        got = off(k, h, name, when, metric, 0.8)      # rt2 / rival is 1.25
        said = [f"- host-{h}, {when} pass: rt2-base / {name}, wake {metric}: behind, on a host that did not see the planted wait (1.250; {k} of 16 blocks over 1.05)"]
        assert behind_there(got, where) == (said if k >= least else []), k
        assert v.everywhere(got, where) == (where == "Intel" and k < least), k
        # what is not called is in the count, and what is called is not
        assert near_there(got, where) == (k < least), k


@pytest.mark.parametrize("h, where, name, when, metric", HERE_NAMED + NOT_NAMED)
def test_swapping_rt2_and_a_rival_on_a_host_that_missed_the_wait_never_helps_rt2(drawn, h, where, name, when, metric):
    drawn()
    level = off(0, h, name, when, metric, 1.0)
    assert near_there(level, where) == 0 and v.everywhere(level, where) == (where == "Intel")
    for k in (13, 14, 16):
        assert v.report(off(k, h, name, when, metric, 1.25)) == v.report(level)


def test_the_count_of_near_losses_reads_the_median(drawn):
    drawn()
    at = lambda k, x: near_there(off(k, 4, "smol-spin", ORD, "p50", x), "6975P")
    # 8 blocks of 16 at 1 / 0.92 put the median under 1.05, and 9 over it. A gap under 5% is not counted, however steady
    assert at(8, 0.92) == 0 and at(9, 0.92) == 1 and at(16, 0.96) == 0
    # a cell without a result is counted too, by the blocks that it has
    data = made(blind(4), rt2=1.0)
    for b in range(1, 17):
        data[4, ORD, "smol-spin", "wake"][b]["p50"] *= 0.8
    for b in range(1, 6):
        del data[4, ORD, "smol-spin", "wake"][b]
    got = v.score(data)
    assert behind_there(got, "6975P") == [] and near_there(got, "6975P") == 1 and "host-4: 3 of its 180 cells have no result" in section(got, "6975P")
    # a host that sees the wait has no such line
    assert "not called behind" not in v.report(v.score(made(rt2=1.0)))


def test_the_report_says_what_one_machine_needs_and_that_one_build_was_measured(drawn):
    drawn()
    def said_at(k, name, metric):
        data = made(rt2=1.0)
        for b in range(1, k + 1):
            data[4, ORD, name, "wake"][b][metric] *= 0.8
        return v.score(data).word(v.Cell("rt2-base", name, "wake", metric, ORD), "6975P")
    # what the sentence says is what the script does, on a machine that sees the wait
    assert [said_at(k, "monoio-spin-op", "p99") == "behind" for k in (13, 14)] == [False, True]
    assert [said_at(k, "smol-spin", "p50") == "behind" for k in (15, 16)] == [False, True]
    got = v.score(made())
    one = "One machine: with 16 blocks, a cell against a rival is ahead or behind only when all 16 agree, and a named test when 14 do. The pooled p99.9 has its own test."
    assert [one in section(got, where) for where in v.SETS] == [False, True, True]
    assert v.report(got).count("One build of rt2 was measured. A change to the harness alone moved rt2 by up to 4.6%") == 1


def test_copies_that_differ_on_a_host_that_missed_the_wait_are_said(drawn):
    drawn()
    got = v.score(made({(4, QUIET, "rt2-aa", "wake", "p50"): 1.2, (4, None, "smol-spin", "wake", "p50"): 0.6}))      # with such copies the wait is not seen either
    said, = behind_there(got, "6975P")
    assert got.seen[4] == {"wake": False, "timer1ms": True} and "rt2-base / smol-spin, wake p50" in said and "ordinary pass" in said
    assert "30 of its 180 cells have no result, so a loss there would not be seen." in section(got, "6975P")


@pytest.mark.parametrize("h, where", [(4, "6975P"), (1, "Intel")])
def test_nothing_on_a_host_that_missed_the_wait_speaks_for_rt2(drawn, h, where):
    """The same figures the other way round: behind is printed and forbids the sentence, ahead leaves no trace, not even a figure."""
    drawn()
    rivals = [t for t in v.TRIALS if t.split("-")[0] in v.RIVALS]
    at = lambda x, more=blind(h): v.score(made({(h, None, t, "wake", None): x for t in rivals} | more, rt2=1.0))
    behind, level, ahead = at(0.8), at(1.0), at(1.25)
    assert len(behind_there(behind, where)) == 180 and behind_there(level, where) == behind_there(ahead, where) == []
    assert v.report(ahead) == v.report(level)
    assert not v.everywhere(behind, where) and v.everywhere(level, where) == v.everywhere(ahead, where) == (where == "Intel")
    assert {w: words_of(ahead, w, True) for w in v.SETS} == {w: words_of(behind, w, True) for w in v.SETS}
    if where == "6975P":      # its only host: no ratio of wake is left in the report of the set
        assert not [ln for ln in section(ahead, where).splitlines() if re.search(r"(?<![\w-])wake(?![\w-])", ln) and re.search(r"\d\.\d{3}", ln)]
    # a host that sees the wait has no such list
    assert behind_there(at(0.8, {}), where) is None


def test_a_lost_host():
    got = v.score(made(hosts=(0, 2, 3)))
    assert {r.word for r in rows(got)} == {"ahead"} and {r.word for r in rows(got, "6975P")} == {"no result"}
    # the count is that of 32 blocks: 28 are enough, and 27 are not
    for lost, said in ((4, "ahead"), (5, "cannot tell")):
        data = made(hosts=(0, 2))
        for i in range(lost):
            data[(0, 2)[i % 2], ORD, "tokio-ct", "spawn"][i + 1]["p50"] = 800
        hit, = [w for c, w in rows(v.score(data), row="rt2-base", test="spawn", metric="p50", runtime="tokio")[0].cells.items() if (c.other, c.when) == ("tokio-ct", ORD)] ,
        assert hit == [said]
    one = v.score(made(hosts=(0, 3, 4)))
    assert {r.word for r in rows(one)} == {"no result"} and {r.word for r in rows(one, "AMD")} == {"ahead"}


def test_a_host_with_11_blocks_in_a_pass_is_lost_for_that_pass():
    def cut(blocks, when):
        data = made()
        for (h, w, *_), runs in data.items():
            if (h, w) == (1, when):
                for b in range(blocks + 1, 17):
                    del runs[b]
        return v.score(data)
    assert cut(12, ORD).hosts["Intel"] == {ORD: [0, 1, 2], QUIET: [0, 1, 2]} and cut(11, ORD).hosts["Intel"] == {ORD: [0, 2], QUIET: [0, 1, 2]}
    # without the quiet pass nobody knows whether the host sees the planted wait
    assert cut(11, QUIET).hosts["Intel"] == {ORD: [0, 2], QUIET: [0, 2]}


def test_a_run_that_is_not_valid_leaves_its_block_out():
    data = made()
    for b in range(1, 5):
        del data[0, ORD, "tokio-ct", "spawn"][b]
    cell = v.Cell("rt2-base", "tokio-ct", "spawn", "p50", ORD)
    assert len(v.score(data).ratios(cell, 0)) == 12 and v.score(data).word(cell, "Intel") == "ahead"
    del data[0, ORD, "tokio-ct", "spawn"][5]
    got = v.score(data)
    assert got.word(cell, "Intel") == "no result" and {r.word for r in rows(got, runtime="tokio", test="spawn", metric="p50")} == {"no result"}


def test_an_awake_trial_that_slept_and_a_sleeping_one_that_did_not():
    ok = lambda name, test, sleeps: v.valid(name, test, {"sleeps": sleeps, "count": 1000})
    assert ok("rt2-base", "echo64", 0.09) and not ok("rt2-base", "echo64", 0.1) and ok("smol-spin", "wake", 0.49) and not ok("smol-spin", "wake", 0.5)
    assert ok("tokio-ct", "timer1ms", 0.5) and not ok("tokio-ct", "timer1ms", 0.49) and not ok("rt2-park", "timer1ms", 0.0)
    # in the other tests a trial that may sleep often has no reason to, and glommio-final sleeps at times
    assert ok("tokio-ct", "echo64", 0.0) and ok("glommio-final", "timer1ms", 0.0) and ok("glommio-final", "wake", 1.0)
    data = made()
    for b in range(1, 6):
        data[2, QUIET, "compio-spin-op", "timer1ms"][b]["sleeps"] = 0.4
    got = v.score(data)
    assert {r.word for r in rows(got, runtime="compio", test="timer1ms", row="rt2-base")} == {"no result"}
    assert {r.word for r in rows(got, runtime="compio", test="timer1ms", row="rt2-park")} == {"ahead"}


def test_compio_spin_has_no_awake_bound_in_the_timer_alone():
    ok = lambda name, test, sleeps: v.valid(name, test, {"sleeps": sleeps, "count": 1000})
    assert ok("compio-spin", "timer1ms", 0.0) and ok("compio-spin", "timer1ms", 0.4) and ok("compio-spin", "timer1ms", 5.0)
    assert not ok("compio-spin", "spawn", 0.1) and not ok("compio-spin", "echo64", 0.1) and not ok("compio-spin", "wake", 0.5)
    assert not ok("compio-spin-op", "timer1ms", 0.1)
    assert [(t, w) for t, x in v.TRIALS.items() for w in x.tests if w == "timer1ms" and v.sleep_bound(t, w) is None] == [("glommio-final", "timer1ms"), ("compio-spin", "timer1ms")]
    # it stays a line that rt2 has to beat, and its sleeps are printed beside it with the label
    data = made({(None, ORD, "compio-spin", "timer1ms", "p99"): 0.7})
    for (_, _, name, test), runs in data.items():
        for r in runs.values() if (name, test) == ("compio-spin", "timer1ms") else ():
            r["sleeps"] = 0.4
    got = v.score(data)
    hit, = rows(got, row="rt2-base", test="timer1ms", metric="p99", runtime="compio")
    assert got.dropped_runs == [] and hit.word == "behind" and {r.word for r in rows(got) if r.runtime == "compio" and r.metric == "p50"} == {"ahead"}
    intel = v.report(got).split("## Intel")[1].split("## AMD")[0].splitlines()
    label = "compio-spin not kept awake in timer1ms, 0.400 sleeps a sample"
    for row in ("rt2-base", "rt2-prewake"):
        for metric in ("p50", "p99", "p99.9"):
            assert [ln for ln in intel if ln.startswith(f"| {row} | timer1ms | {metric} | compio |") and label in ln], (row, metric)
    assert not [ln for ln in intel if "not kept awake" in ln and ("compio-spin-op /" in ln or "| rt2-park |" in ln or ", spawn " in ln)]
    assert len([ln for ln in intel if ln.startswith("- rt2-") and " / compio-spin, timer1ms" in ln and label in ln]) == 12


def test_monoio_with_defer_taskrun_is_beaten_too_or_the_row_is_behind():
    """monoio's faster forms: a sleeping one in all four tests, and one kept awake in wake alone. The older ones stay."""
    knobs = '"timer":"timerfd","pin_core":3,"defer_taskrun":true'
    assert v.TRIALS["monoio-final-defer"] == (v.TRIALS["monoio-final"].binary, "monoio-knob", f"ARL_KNOBS={{{knobs}}}", STWE)
    assert v.TRIALS["monoio-spin-null-defer"] == (v.TRIALS["monoio-final"].binary, "monoio-knob", f'ARL_KNOBS={{{knobs},"awake":"op-null"}}', ("wake",))
    assert {t for t in v.TRIALS if t.startswith("monoio-")} == {"monoio-final", "monoio-final-defer", "monoio-awake", "monoio-spin-op", "monoio-spin-null", "monoio-spin-null-defer"}
    assert "rt2-planted-small" not in v.TRIALS
    against = lambda line, test: {row for row, t in v.pairs(test) if t == line}
    assert against("monoio-final-defer", "spawn") == {"rt2-base", "rt2-park"} == against("monoio-final-defer", "wake")
    assert against("monoio-final-defer", "timer1ms") == {"rt2-base", "rt2-park", "rt2-prewake"} and against("monoio-final-defer", "echo64") == {"rt2-base", "rt2-park", "rt2-noahead", "rt2-park-noahead"}
    assert against("monoio-spin-null-defer", "wake") == {"rt2-base"} and not against("monoio-spin-null-defer", "timer1ms")
    got = v.score(made({(None, None, "monoio-final-defer", "echo64", "p50"): 0.7, (None, QUIET, "monoio-spin-null-defer", "wake", "p99"): 0.7}))
    assert {(r.row, r.test, r.metric, r.runtime) for r in rows(got) if r.word != "ahead"} == {("rt2-base", "echo64", "p50", "monoio"), ("rt2-park", "echo64", "p50", "monoio"), ("rt2-base", "wake", "p99", "monoio")}
    assert {r.word for r in rows(got) if r.word != "ahead"} == {"behind"}


def test_the_sleep_bounds_of_monoio():
    ok = lambda name, test, sleeps: v.valid(name, test, {"sleeps": sleeps, "count": 1000})
    # asleep: at least half of the ticks, and nothing is asked in the other tests
    assert ok("monoio-final-defer", "timer1ms", 0.5) and not ok("monoio-final-defer", "timer1ms", 0.49) and ok("monoio-final-defer", "echo64", 0.0)
    # awake in wake: 1 in 100 as in tests/measured_thread.rs, and 1 in 50 with defer_taskrun: 627 sleeps in 100,000 samples were seen there
    for name in ("monoio-spin-op", "monoio-spin-null"):
        assert ok(name, "wake", 0.0099) and not ok(name, "wake", 0.01) and ok(name, "timer1ms", 0.099) and not ok(name, "timer1ms", 0.1)
    assert ok("monoio-spin-null-defer", "wake", 0.00627) and ok("monoio-spin-null-defer", "wake", 0.0199) and not ok("monoio-spin-null-defer", "wake", 0.02)
    with open(os.path.join(ROOT, "tests", "measured_thread.rs")) as f:
        assert 'let wake = if rt == "monoio-knob" { 100 } else { 2 };' in f.read()


def test_each_cell_says_which_blocks_were_left_out_and_why():
    data = made()
    del data[0, ORD, "tokio-ct", "wake"][3], data[0, ORD, "tokio-ct", "wake"][4]
    data[0, ORD, "rt2-base", "wake"][5]["sleeps"] = 0.9
    data[1, ORD, "tokio-ct", "wake"][6]["count"] = 99999
    got = v.score(data)
    out = lambda metric, other="tokio-ct": v.left_out(got, v.Cell("rt2-base", other, "wake", metric, ORD), "Intel", {(0, ORD, "tokio-ct", "wake", 3)})
    assert out("p50") == "blocks left out: host-0 3 (rt2-base slept 1, tokio-ct failed 1, tokio-ct not run 1)"
    assert out("p99.9") == out("p50") + ", host-1 1 (tokio-ct under 100,000 samples 1)"
    assert out("p50", "smol-spin") == "blocks left out: host-0 1 (rt2-base slept 1)" and v.left_out(got, v.Cell("rt2-at223", "rt2-pre223", "wake", "p50", ORD), "Intel", ()) == "no block left out"
    # a sleeping line that did not sleep has its own words
    data[2, QUIET, "tokio-ct", "timer1ms"][1]["sleeps"] = 0.0
    assert v.left_out(v.score(data), v.Cell("rt2-park", "tokio-ct", "timer1ms", "p99.9", QUIET), "Intel", ()) == "blocks left out: host-2 1 (tokio-ct did not sleep 1)"
    # every cell of the report carries one of the two, and each run left out is named with its block
    text = v.report(got, failed=[(0, ORD, "tokio-ct", "wake", 3)])
    cells = [ln for ln in text.split("## Printed")[0].splitlines() if re.match(r"- rt2-[\w-]+ (/|over) ", ln)]
    assert len(cells) == 3 * (906 + 120 + 48) + 6 and all("left out" in ln for ln in cells)
    assert sum(ln.count("left out") for ln in text.splitlines() if re.match(r"- p\d+, (ordinary|quiet) pass", ln)) == 3 * 12
    assert "host-0 ordinary rt2-base/wake, slept: block 5" in text and "host-0 ordinary tokio-ct/wake, block 3" in text


def test_a_p999_needs_100000_samples_in_the_run():
    data = made()
    for b in range(1, 6):
        data[0, ORD, "tokio-ct", "wake"][b]["count"] = 99999
    got = v.score(data)
    word_of = lambda metric: rows(got, row="rt2-base", test="wake", metric=metric, runtime="tokio")[0].word
    assert word_of("p99.9") == "no result" and word_of("p99") == word_of("p50") == "ahead"


def test_copies_that_differ_take_the_result_of_their_test_pass_and_metric():
    got = v.score(made({(0, ORD, "tokio-aa", "echo64", "p99"): 1.2}))
    assert {r.word for r in rows(got, test="echo64", metric="p99")} == {"no result"} and {r.word for r in rows(got, test="echo64", metric="p50")} == {"ahead"}
    assert {w for c, w in got.changes["Intel"].items() if (c.test, c.metric, c.when) == ("echo64", "p99", ORD)} == {"no result"}
    assert {r.word for r in rows(got, "AMD")} == {"ahead"}
    got = v.score(made({(0, ORD, "rt2-aa", "timer1ms", "p99.9"): 1.2}))
    assert {r.word for r in rows(got, test="timer1ms", metric="p99.9")} == {"no result"} and {r.word for r in rows(got, test="timer1ms", metric="p99")} == {"ahead"}


def test_a_lag_stays_behind_when_another_line_has_no_result():
    data = made({(None, None, "tokio-ct", "spawn", "p50"): 0.7})
    for h in range(3):
        data[h, ORD, "tokio-worker", "spawn"] = {}
    assert rows(v.score(data), row="rt2-base", test="spawn", metric="p50", runtime="tokio")[0].word == "behind"


def test_before_and_after_and_what_a_worse_cell_does(lead):
    assert set(lead.changes["Intel"].values()) == {"within"} and v.dropped(lead) is False
    worse = {(None, None, "rt2-at229", "spawn", "p50"): 1.03}
    assert v.dropped(v.score(made(worse))) is True
    # worse on the AMD host alone, or in another pair, does not drop it
    assert v.dropped(v.score(made({(3, None, "rt2-at229", "spawn", "p50"): 1.03}))) is False
    got = v.score(made({(None, None, "rt2-at225", "echo64", "p99"): 1.04, (None, None, "rt2-at223", "wake", "p50"): 0.9}))
    said = {(c.row, c.test, c.metric): w for c, w in got.changes["Intel"].items()}
    assert v.dropped(got) is False and said["rt2-at225", "echo64", "p99"] == "worse" and said["rt2-at223", "wake", "p50"] == "better"


def test_the_wake_control_in_a_run(lead):
    assert set(lead.control["Intel"].values()) == {"no difference"}
    short = {(None, QUIET, t, "wake", "p50"): 0.9 for t in ("rt2-noahead", "rt2-noahead-aa", "rt2-ahead-said")}
    got = v.score(made(short))
    assert got.control["Intel"] == {(QUIET, "p50"): "placement", (QUIET, "p99"): "no difference", (ORD, "p50"): "no difference", (ORD, "p99"): "no difference"}
    del short[None, QUIET, "rt2-ahead-said", "wake", "p50"]
    assert v.score(made(short)).control["Intel"][QUIET, "p50"] == "the setting"
    # it changes no word of F
    assert [r.word for r in got.rows["Intel"]] == [r.word for r in lead.rows["Intel"]]


def test_the_report_prints_behind_first_then_cannot_tell_level_and_ahead(lead):
    text = v.report(v.score(made({(None, None, "tokio-ct", "spawn", "p50"): 0.7, (None, None, "smol-pin", "spawn", "p50"): 0.8,
                                  (None, None, "compio-final", "spawn", "p50"): 0.85, (0, None, "compio-final", "spawn", "p50"): 0.95})))
    intel = text.split("## Intel")[1].split("## AMD")[0]
    said = [ln.split(" | ")[4] for ln in intel.splitlines() if re.match(r"\| rt2-\w+ \| (spawn|wake|timer1ms|echo64) \|", ln)]
    assert len(said) == 135 and list(dict.fromkeys(said)) == ["behind", "cannot tell", "level", "ahead"]
    assert "tokio-ct (ordinary)" in text and "over its sleeping form" in text
    assert "may not be written" in intel and "may be written" not in text and v.report(lead).count("may be written") == 3
    assert text.count("spawn, wake, timer1ms and echo64, and the order cell") >= 1 and "every metric" not in text


def test_what_the_report_says_of_sets_without_a_result(drawn):
    drawn()
    text = v.report(v.score(made(hosts=(3,))))
    six, last = text.split("## 6975P")[1].split("## What")[0], text.split("## What #229 does")[1]
    assert "NO RESULT in the ordinary and the quiet pass: too few hosts. The loss on shared machines stays the only evidence." in six and "shared machines" not in text.split("## AMD")[1].split("## 6975P")[0]
    assert "Not judged: none of its 16 cells has a result on the Intel hosts." in last and "ropped" not in last.split("## The second seed")[0]
    # some of its cells have a result
    data = made(hosts=(0, 1, 2))
    for h in range(3):
        data[h, ORD, "rt2-at229", "spawn"] = {}
    assert "Not dropped: no cell that has a result is worse on the Intel hosts, and 2 of 16 have none." in v.report(v.score(data))
    assert "Not dropped: no cell is worse on the Intel hosts." in v.report(v.score(made(hosts=(0, 1, 2))))


def test_sleeps_and_cores_are_printed_for_each_set_and_pass(drawn):
    drawn()
    data = made(hosts=(0, 1, 2, 3))
    for b in range(1, 17):
        data[3, QUIET, "tokio-ct", "wake"][b] |= {"sleeps": 2.0, "cpu": 0.25}
    line, = [ln for ln in v.report(v.score(data)).splitlines() if ln.startswith("- tokio-ct, wake: ")]
    same = "1.00 cores, 0.000 sleeps a sample"
    assert line == f"- tokio-ct, wake: Intel ordinary {same}; Intel quiet {same}; AMD ordinary {same}; AMD quiet 0.25 cores, 2.000 sleeps a sample"


def test_the_report_adds_up_the_histograms_of_a_cell_once(drawn, monkeypatch):
    drawn()
    got, asked = v.score(made(hosts=(3,))), collections.Counter()
    plain = v.pooled_p999
    monkeypatch.setattr(v, "pooled_p999", lambda runs: asked.update([id(got)]) or plain(runs))
    v.report(got)
    # two sides for each of the 60 pairs and the three changes, in two passes
    assert asked[id(got)] <= 2 * 2 * (60 + 3)


# --- rules that hold in one place only: each of these tests was seen to fail with its rule taken out

@pytest.fixture
def drawn(monkeypatch):
    """The pooled tests without their draws: answers(ratio, seed) gives (low, high, p), or None for a wide gap that is sure and a narrow one that is not there."""
    def use(answers=lambda ratio, seed: None):
        def one(a, b, seed):
            ratio = v.pooled_p999(a) / v.pooled_p999(b)
            return ratio, *(answers(ratio, seed) or (ratio * 0.99, ratio * 1.01, 1e-9 if v.dist(ratio) > 0.02 else 1.0))
        monkeypatch.setattr(v, "_tested", {})
        monkeypatch.setattr(v, "_pooled_tests", lambda jobs: [one(*job) for job in jobs])
    return use


TAIL = v.Cell("rt2-base", "tokio-ct", "timer1ms", "p99.9", ORD)


def test_a_set_has_a_pooled_word_only_when_all_its_hosts_have_it(drawn):
    drawn()
    say = lambda *at: v.score(made({(h, ORD, "tokio-ct", "timer1ms", "p99.9"): x for h, x in enumerate(at)}, hosts=(0, 1, 2))).word(TAIL, "Intel")
    assert say(1, 1, 1) == "ahead" and say(0.8, 0.8, 0.8) == "level" and say(0.6, 0.6, 0.6) == "behind"
    # rt2 ahead on one host or on two, and level on the rest; the same with behind
    for at in ((1, 0.8, 0.8), (0.8, 1, 1), (0.6, 0.8, 0.8), (0.8, 0.6, 0.6), (1, 0.6, 1)):
        assert say(*at) == "cannot tell", at


def test_the_first_seed_decides_the_pooled_word(drawn):
    for first, second in (("ahead", "cannot tell"), ("cannot tell", "ahead")):
        drawn(lambda ratio, seed: (ratio * 0.99, ratio * 1.01, 1e-9 if (first if seed == v.SEEDS[0] else second) == "ahead" else 0.5) if v.dist(ratio) > 0.02 else None)
        got = v.score(made(hosts=(3,)))
        assert got.word(TAIL, "AMD") == first and (TAIL, 3, first, second) in got.unstable


def test_a_pooled_lead_needs_its_whole_interval_on_one_side(monkeypatch):
    side = tuple(ticks(1000 + i) for i in range(16))
    for ratio, lo, hi, said in ((0.8, 0.7, 0.99, "ahead"), (0.8, 0.7, 1.01, "cannot tell"), (1.25, 1.01, 1.4, "behind"), (1.25, 0.99, 1.4, "cannot tell")):
        monkeypatch.setattr(v, "pooled_test", lambda a, b, seed: (ratio, lo, hi, 1e-9))
        assert v.pooled_word(side, side, 0.0, v.SEEDS[0], v.POOLED_FAMILY) == said, (ratio, lo, hi)


def test_the_copies_of_the_pooled_tail_are_tested_as_two_and_not_as_120(drawn):
    """p of 0.01: under 0.05 / 2, and far from 0.05 / 120."""
    apart = {(0, ORD, "tokio-aa", "timer1ms", "p99.9"): 1.2}
    for p, said in ((0.01, "no result"), (0.03, "cannot tell")):      # not called different, they still are further apart than 5%
        drawn(lambda ratio, seed: (ratio * 0.99, ratio * 1.01, p) if 1.1 < ratio < 1.3 else None)
        assert v.score(made(apart | {(0, ORD, "tokio-ct", "timer1ms", "p99.9"): 0.8}, hosts=(0, 1, 2))).word(TAIL, "Intel") == said


def test_the_limit_of_wake_is_15_percent():
    """12% in 20 of 48 blocks: too few for worse, too many for a limit of 5 or 10%."""
    data = made(hosts=(0, 1, 2))
    for h, slow in enumerate((7, 7, 6)):
        for test in ("wake", "spawn"):
            for b in range(1, slow + 1):
                for metric in ("p50", "p99"):
                    data[h, ORD, "rt2-at229", test][b][metric] *= 1.12
    said = {(c.test, c.metric): w for c, w in v.score(data).changes["Intel"].items() if c.row == "rt2-at229" and c.when == ORD}
    assert said["wake", "p50"] == said["wake", "p99"] == "within" and said["spawn", "p50"] == said["spawn", "p99"] == "open"


@pytest.mark.parametrize("line", ["tokio-base", "tokio-aa", "rt2-base", "rt2-aa"])
def test_a_block_counts_for_its_host_only_with_all_four_lines(line):
    data = made(hosts=(0, 1, 2))
    for b in range(1, 6):
        del data[1, ORD, line, "spawn"][b]
    assert v.score(data).hosts["Intel"] == {ORD: [0, 2], QUIET: [0, 1, 2]}


def test_placement_is_measured_against_the_copy_of_noahead():
    short = {(None, QUIET, t, "wake", "p50"): 0.9 for t in ("rt2-noahead", "rt2-noahead-aa")} | {(None, QUIET, "rt2-ahead-said", "wake", "p50"): 0.9 * 1.01}
    say = lambda more: v.score(made(short | more, hosts=(0, 1, 2))).control["Intel"][QUIET, "p50"]
    # the copy of rt2-base is 3% off and that of rt2-noahead is not, and the other way round
    assert say({(None, QUIET, "rt2-aa", "wake", "p50"): 1.03}) == "open"
    assert say({(None, QUIET, "rt2-noahead-aa", "wake", "p50"): 0.9 * 1.02}) == "placement"


def test_every_line_that_is_not_a_sleeper_has_an_awake_bound():
    sleepers = {"tokio-base", "tokio-aa", "tokio-final", "tokio-worker", "tokio-worker-tfd", "tokio-ct", "smol-pin", "smol-local", "glommio-final", "monoio-final", "monoio-final-defer",
                "compio-final", "rt2-park", "rt2-park-noahead", "rt2-prewake"}
    awake = {(t, test) for t, x in v.TRIALS.items() for test in x.tests if t not in sleepers and test != v.ORDER} - {("compio-spin", "timer1ms")}
    assert {("rt2-noahead", "wake"), ("rt2-noahead", "echo64"), ("rt2-noahead-aa", "wake"), ("rt2-ahead-said", "wake")} <= awake
    for t, test in sorted(awake):
        assert not v.valid(t, test, {"sleeps": 0.5}) and v.valid(t, test, {"sleeps": 0.0}), (t, test)
    data = made(hosts=(3,))
    for b in range(1, 17):
        data[3, ORD, "rt2-noahead", "echo64"][b]["sleeps"] = 0.5
    assert {r.word for r in rows(v.score(data), "AMD", row="rt2-base", test="echo64")} == {"no result"}


# --- the files, and what is refused

def index_rows(host, launch="4" * 40):
    """(rows of index.csv, {label: lines of the order file}) of one host as scripts/knob_sweep.sh writes them."""
    model = {3: "AMD EPYC 7R13 Processor", 4: "Intel(R) Xeon(R) 6975P-C"}.get(host, "Intel(R) Xeon(R) Platinum 8488C")
    out, plan = [], {}
    for label, tests in (("aws-unpinned", STWE), ("aws-pinned", STWE), ("aws-order", ("order-burst-32x200",))):
        for b in range(1, 17):
            for name, t in v.TRIALS.items():
                for test in t.tests:
                    if test not in tests:
                        continue
                    commit = v.COMMITS.get(name)
                    slow = (0.8 if name.startswith("rt2-") else 1.0) * (1.3 if name == "rt2-planted" else 1.0)
                    out.append({"version": "p1", "label": label, "trial": name, "runtime": t.runtime, "workload": test, "rep": b, "settings": t.settings,
                                "p50_ns": 500 if test == "timer1ms" else round(1000 * slow), "p99_ns": 500 if test == "timer1ms" else round(2000 * slow), "p999_ns": round(4000 * slow),
                                "count": 15030 if test == "timer1ms" else 500000, "host": f"x86_64-8cpu-{model}", "commit": commit + "0" * 32 if commit else launch,
                                "file": f"results/p1/{label}/{name}/{test}/rep{b}.json", "measure_s": {"timer1ms": 30, "order-burst-32x200": 32}.get(test, 10),
                                "bin_sha256": f"{sorted({x.binary for x in v.TRIALS.values()}).index(t.binary) + 1:064x}", "tail_ok": 1, "block": b, "seed": 11 + host})
                    plan.setdefault(label, []).append("|".join((name, t.binary, t.runtime, t.settings, test, str(b))))
    return out, plan


def histogram(*counts):
    """An HdrHistogram V2 with three digits, as the program writes it. counts: (value under 2048 or a multiple of 2 under 4096, how many)."""
    at = {x if x < 2048 else 2048 + (x - 2048) // 2: n for x, n in counts}
    body, last = b"", -1
    def zigzag(n):
        n, part = (n << 1) ^ (n >> 63), b""
        while n > 127:
            part, n = part + bytes([n & 127 | 128]), n >> 7
        return part + bytes([n])
    for i in sorted(at):
        body += (zigzag(last + 1 - i) if i > last + 1 else b"") + zigzag(at[i])
        last = i
    return base64.b64encode(struct.pack(">Iiiiqqd", 0x1C849313, len(body), 0, 3, 1, 1 << 40, 1.0) + body).decode()


def put(root, host, rows, plan, env=None, status="", records=False, seed=None):
    rows = [{**r, "seed": seed or 11 + host} for r in rows]
    d = root / f"host-{host}" / "phase2" / "results" / "p1"
    d.mkdir(parents=True)
    with open(d / "index.csv", "w", newline="") as f:
        w = csv.DictWriter(f, list(rows[0]))
        w.writeheader()
        w.writerows(rows)
    for label, lines in plan.items():
        (d / f"order-{label}-seed{11 + host}.txt").write_text("\n".join(lines) + "\n")
    (d / "env.txt").write_text("".join(f"{k}={x}\n" for k, x in {"sha": "4" * 40, "host_index": host, "run_id": "art2-p1-1-1", **(env or {})}.items()))
    (d / "status.txt").write_text(status)
    for r in rows if records else ():
        p = d / r["label"] / r["trial"] / r["workload"] / f"rep{r['rep']}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        ends = v.sleep_bound(r["trial"], r["workload"]) if r["label"] != "aws-order" else None
        more = {"order_feed_delay_p50_ns": 7000} if r["label"] == "aws-order" else {}
        if r["workload"] == "timer1ms":
            # a p50 of 400 for rt2 and 500 for a rival, 520 with the planted wait
            mid = 500 if not r["trial"].startswith("rt2-") else 520 if r["trial"] == "rt2-planted" else 400
            r["p50_ns"], r["p99_ns"], r["p999_ns"] = mid, mid, r["p999_ns"] // 4
            more = {"hist_base64_v2": histogram((mid, 15000), (r["p999_ns"], 15), (r["p999_ns"] + 200, 10), (r["p999_ns"] + 300, 5))}
        if m := re.search(r"ARL_KNOBS=(\{.*?\})", r["settings"]):
            more["knobs"] = json.loads(m[1])
        p.write_text(json.dumps({"runtime": r["runtime"], "workload": r["workload"], "p50": r["p50_ns"], "p99": r["p99_ns"], "p999": r["p999_ns"], "max": 10 ** 9,
                                 "count": r["count"], "cpu_ms": 1000 * r["measure_s"], "measured_thread_vcsw": r["count"] if ends and ends[0] else 0, **more}))
    if records:
        with open(d / "index.csv", "w", newline="") as f:
            w = csv.DictWriter(f, list(rows[0]))
            w.writeheader()
            w.writerows(rows)
    return str(d / "index.csv")


@pytest.fixture(scope="module")
def clean():
    return {h: index_rows(h) for h in (0, 1, 3)}


def refused(files, capsys, *words):
    with pytest.raises(SystemExit) as e:
        v.read_index(files)
    said = capsys.readouterr()
    assert e.value.code == 2 and said.out == "" and "refused" in said.err, said
    for w in words:
        assert w in said.err, said.err


def test_files_of_one_launch_are_read(tmp_path, clean):
    got = v.read_index([put(tmp_path, h, *clean[h]) for h in (0, 1, 3)])
    assert len(got.rows) == 3 * 4112 and got.failed == []


@pytest.mark.parametrize("what, words", [
    ("launch", ["2 launches"]), ("no launch", ["does not name its launch"]), ("folder", ["host_index=1"]), ("hash", ["rt2-base", "more than one binary"]),
    ("equal", ["same binary"]), ("trial", ["rt2-new", "not registered"]), ("test", ["rt2-prewake", "echo64"]), ("settings", ["rt2-park", "other line"]),
    ("blank", ["rt2-base-padded", "other line"]), ("model", ["7R13", "8488C"]), ("commit", ["rt2-at229", "24403d16"]), ("dirty", ["rt2-at229", "24403d16"]),
    ("two commits", ["target/release/async-runtime-latency", "commit"]), ("block", ["17"]), ("plan", ["smol-spin", "plan"]), ("vanished", ["smol-spin", "neither a record nor a failure"]),
    ("no plan", ["order"]), ("twice", ["twice"]), ("figure", ["p50_ns"]), ("pass", ["aws-other"])])
def test_what_is_refused(tmp_path, clean, capsys, what, words):
    (rows0, plan0), (rows1, plan1), env, host1 = clean[0], copy.deepcopy(clean[1]), {}, 1
    of = lambda name: [r for r in rows1 if r["trial"] == name]
    if what == "launch": env = {"run_id": "art2-p1-2-2"}
    if what == "no launch": env = {"run_id": ""}
    if what == "folder": rows0, plan0, env = clean[0][0], clean[0][1], {"host_index": 11}; words = ["host_index=11"]
    if what == "hash": of("rt2-base")[5]["bin_sha256"] = "f" * 64
    if what == "equal":
        for r in rows1:
            if r["bin_sha256"] == of("rt2-at223")[0]["bin_sha256"]: r["bin_sha256"] = "e" * 64
        for r in of("rt2-pre223") + of("rt2-at223"): r["bin_sha256"] = "e" * 64
    if what == "trial": of("rt2-base")[0]["trial"] = "rt2-new"
    if what == "test": of("rt2-prewake")[0]["workload"] = "echo64"
    if what == "settings": of("rt2-park")[0]["settings"] = 'ARL_KNOBS={"pin_core":3}'
    if what == "blank": of("rt2-base-padded")[0]["settings"] = 'ARL_KNOBS={"pin_core":3}'
    if what == "model": rows1, host1 = [{**r, "host": rows0[0]["host"]} for r in clean[3][0]], 3
    if what == "commit": of("rt2-at229")[0]["commit"] = "5" * 40
    if what == "dirty": of("rt2-at229")[0]["commit"] += "-dirty"
    if what == "two commits":
        for r in of("rt2-base"): r["commit"] = "5" * 40
    if what == "block": of("rt2-base")[0]["rep"] = 17
    if what == "plan": plan1["aws-pinned"] = [ln for ln in plan1["aws-pinned"] if not ln.startswith("smol-spin|")]
    if what == "vanished": rows1 = [r for r in rows1 if r["trial"] != "smol-spin"]
    if what == "no plan": del plan1["aws-pinned"]; words = ["aws-pinned", "plan"]
    if what == "twice": rows1.append({**of("rt2-base")[0], "p50_ns": 1})
    if what == "figure": of("rt2-base")[0]["p50_ns"] = "nan"
    if what == "pass": of("rt2-base")[0]["label"] = "aws-other"
    refused([put(tmp_path, 0, rows0, plan0), put(tmp_path, host1, rows1, clean[3][1] if what == "model" else plan1, env)], capsys, *words)


@pytest.mark.parametrize("test, seconds", [("spawn", 3), ("wake", 30), ("timer1ms", 10), ("echo64", 10.5), ("order-burst-32x200", 10)])
def test_a_run_of_another_length_is_refused(tmp_path, clean, capsys, test, seconds):
    assert v.SECONDS == {"spawn": 10, "wake": 10, "timer1ms": 30, "echo64": 10, "order-burst-32x200": 32}
    rows0, plan0 = copy.deepcopy(clean[0])
    name = "rt2-base" if test in STWE else "biased-at229"
    hit = next(r for r in rows0 if (r["trial"], r["workload"], r["rep"]) == (name, test, 7))
    hit["measure_s"] = seconds
    refused([put(tmp_path, 0, rows0, plan0)], capsys, f"{name}/{test}/rep7: measured for {seconds} s, not {v.SECONDS[test]}")


def test_a_failed_run_and_a_host_that_stopped_are_not_refused(tmp_path, clean):
    rows1, plan1 = copy.deepcopy(clean[1])
    kept = [r for r in rows1 if (r["trial"], r["rep"]) != ("smol-spin", 3) and not (r["label"] == "aws-pinned" and r["rep"] > 9) and r["label"] != "aws-order"]
    lost = "".join(f"FAILED smol-spin/{w}/rep3 (stopped after 71s)\n" for w in STWE)
    del plan1["aws-order"]
    got = v.read_index([put(tmp_path, 1, kept, plan1, status=lost + lost + ended(plan1["aws-pinned"][9 * 127]))])
    assert len(got.rows) == len(kept) and len(got.failed) == 8
    assert got.cut == [(1, QUIET, 7 * 127), (1, "aws-order", 48)]


# --- missing data is never silently a lost host

def ended(line):
    """What scripts/knob_sweep.sh writes when it has no time left for a run of the plan."""
    name, *_, test, block = line.split("|")
    return f"STOPPED before {name}/{test}/rep{block}: it may take 71s and 5s more, and the sweep has to end by second 1798000000\n"


def until(rows, plan, label, blocks):
    """The rows of a sweep that ends after `blocks` blocks of a pass, and the plans written by then."""
    labels = list(plan)[:list(plan).index(label) + 1]
    return [r for r in rows if r["label"] in labels[:-1] or r["label"] == label and r["rep"] <= blocks], {x: plan[x] for x in labels}


@pytest.mark.parametrize("cut", ["0 bytes", "the head alone", "aws-unpinned", "aws-pinned", "aws-order"])
def test_an_index_that_is_cut_off_is_refused(tmp_path, clean, capsys, cut):
    """The plans are whole and status.txt has no word of a stop: nobody knows why the rest is not there."""
    f = put(tmp_path, 1, *(clean[1] if cut[:3] != "aws" else (until(*clean[1], cut, 11)[0], clean[1][1])))
    if cut[:3] != "aws":
        with open(f) as fh:
            head = fh.readline()
        with open(f, "w") as fh:
            fh.write(head if cut == "the head alone" else "")
    refused([f], capsys, "host-1", "neither a record nor a failure", "no STOPPED line")


@pytest.mark.parametrize("label", ["aws-unpinned", "aws-pinned"])
def test_a_sweep_that_ended_itself_is_read(tmp_path, clean, capsys, label):
    rows1, plan1 = until(*clean[1], label, 11)
    first = plan1[label][11 * 127]
    said = {"before": ended(first), "round": "STOPPED after round 11: no good run of rt2-base in it\n",
            "remove": f"STOPPED: cannot remove results/p1/run.out or results/p1/{label}/tokio-base/spawn/rep12.json, which the next run would leave in its place\n"}
    assert first.startswith("tokio-base|") and "|spawn|12" in first
    for n, line in enumerate(said.values()):
        got = v.read_index([put(tmp_path / str(n), 1, rows1, plan1, status=line)])
        assert got.failed == [] and got.cut[0] == (1, dict(v.LABELS)[label], 5 * 127), line
    # a line that ends another run, an earlier round or another pass does not say why these are gone
    other = "aws-pinned" if label == "aws-unpinned" else "aws-unpinned"
    for n, line in enumerate((ended(plan1[label][11 * 127 + 1]), ended(plan1[label][3]), said["round"].replace("11", "12"), said["remove"].replace(label, other))):
        refused([put(tmp_path / f"no{n}", 1, rows1, plan1, status=line)], capsys, "neither a record nor a failure")
    # the line is for one pass: the next one has a plan, and nothing says why it has no records
    after = list(clean[1][1])[list(clean[1][1]).index(label) + 1]
    refused([put(tmp_path / "next", 1, rows1, {**plan1, after: clean[1][1][after]}, status=said["before"])], capsys, "no STOPPED line")


@pytest.mark.parametrize("label", ["aws-unpinned", "aws-pinned"])
def test_a_pass_of_which_there_is_nothing_is_refused(tmp_path, clean, capsys, label):
    rows1, plan1 = until(*clean[1], label, 16)
    refused([put(tmp_path, 1, rows1, plan1)], capsys, "host-1", "neither a plan nor a record", {"aws-unpinned": "aws-pinned", "aws-pinned": "aws-order"}[label])


def test_a_failure_excuses_one_run_of_one_pass(tmp_path, clean, capsys):
    rows1, plan1 = clean[1]
    kept = [r for r in rows1 if (r["trial"], r["workload"], r["rep"]) != ("smol-spin", "wake", 3)]
    refused([put(tmp_path / "one", 1, kept, plan1, status="FAILED smol-spin/wake/rep3\n")], capsys, "1 run with neither a record nor a failure")
    assert len(v.read_index([put(tmp_path / "two", 1, kept, plan1, status="FAILED smol-spin/wake/rep3\n" * 2)]).failed) == 2
    # one of another test of the line says nothing either
    refused([put(tmp_path / "test", 1, kept, plan1, status="FAILED smol-spin/spawn/rep3\n" * 2)], capsys, "aws-unpinned: 1 run with neither", "aws-pinned: 1 run with neither")
    # a failure of rep 3 says nothing about rep 4
    refused([put(tmp_path / "rep", 1, kept, plan1, status="FAILED smol-spin/wake/rep4\n" * 2)], capsys, "aws-unpinned: 1 run with neither", "aws-pinned: 1 run with neither")


def test_a_run_that_is_planned_twice_is_refused(tmp_path, clean, capsys):
    rows1, plan1 = copy.deepcopy(clean[1])
    plan1["aws-pinned"].insert(9, plan1["aws-pinned"][3])
    refused([put(tmp_path, 1, rows1, plan1)], capsys, "aws-pinned: a run is planned twice")


def test_the_two_phases_of_a_host_tell_of_a_failure_once_each(tmp_path, clean, capsys):
    """phase2 repeats what phase1 has: a line that both hold is one failure."""
    rows1, plan1 = clean[1]
    kept = [r for r in rows1 if (r["trial"], r["workload"], r["rep"]) != ("smol-spin", "wake", 3)]
    second = put(tmp_path, 1, kept, plan1, status="FAILED smol-spin/wake/rep3\n")
    first = second.replace("phase2", "phase1")
    os.makedirs(os.path.dirname(first))
    for name in os.listdir(os.path.dirname(second)):
        with open(os.path.join(os.path.dirname(second), name)) as a, open(os.path.join(os.path.dirname(first), name), "w") as b:
            b.write(a.read())
    refused([first, second], capsys, "1 run with neither a record nor a failure")


def test_a_record_without_a_row_is_refused(tmp_path, clean, capsys):
    rows1, plan1 = copy.deepcopy(clean[1])
    f = put(tmp_path, 1, rows1, plan1, status="FAILED rt2-base/wake/rep4\n", records=True)
    assert len(v.read_index([f]).rows) == 4112
    with open(f) as fh:
        lines = fh.readlines()
    with open(f, "w") as fh:
        fh.writelines(ln for ln in lines if "aws-pinned/rt2-base/wake/rep4.json" not in ln)
    refused([f], capsys, "aws-pinned/rt2-base/wake/rep4.json: a record without a row")


def launch(root, clean, hosts, launched=None, **k):
    if launched:
        (root / "hosts_launched").write_text(f"{launched}\n")
    return [put(root, h, *copy.deepcopy(clean[0] if h in (2, 4) else clean[h]), **k) for h in hosts]


def turned_down(capsys, args, *words):
    try:
        code = v.main(args)
    except SystemExit as e:
        code = e.code
    said = capsys.readouterr()
    assert code == 2 and said.out == "", said
    for w in words:
        assert w in said.err, said.err[:3000]


def test_a_host_that_is_not_given_is_named(tmp_path, clean, capsys):
    """Leaving out a file is no way to lose a host: on host 1 a rival may be as fast as rt2."""
    files = launch(tmp_path, clean, (0, 1, 3))
    rest = ["--lost", "host-2=no capacity", "--lost", "host-4=no capacity"]
    turned_down(capsys, [files[0], files[2], *rest], "host-1: launched or registered, and not among the files")
    # nothing of host 2 is there, and nobody said so; hosts_launched may name one that is not registered
    turned_down(capsys, [*files, *rest[2:]], "host-2: launched or registered")
    (tmp_path / "hosts_launched").write_text("6\n")
    turned_down(capsys, [*files, *rest], "host-5: launched or registered")
    (tmp_path / "hosts_launched").write_text("many\n")
    turned_down(capsys, [*files, *rest], "is not a number of hosts")


def test_calling_a_host_lost_in_a_wrong_way(tmp_path, clean, capsys):
    files = launch(tmp_path, clean, (0, 1, 3), launched=5, records=True)
    others = ["--lost", "host-2=no capacity", "--lost", "host-4=no capacity"]
    say = lambda *more, given=files, rest=others: [*given, *rest, *more]
    turned_down(capsys, say("--lost", "host-1=it looked odd"), "host-1: called lost, and no run of it is missing")
    # its file has to be given too, so that this can be seen; so does a tarball that nobody unpacked
    turned_down(capsys, say("--lost", "host-1=it looked odd", given=[files[0], files[2]]), "host-1: called lost, but", "index.csv is there")
    os.makedirs(tmp_path / "host-2")
    (tmp_path / "host-2" / "phase2.tgz").write_text("x")
    turned_down(capsys, say(), "host-2: called lost, but", "phase2.tgz is there")
    os.remove(tmp_path / "host-2" / "phase2.tgz")
    for reason in ("host-1=", "host-1=  ", "host-1", "=x"):
        turned_down(capsys, say("--lost", reason), "--lost host-<i>=<reason>")
    turned_down(capsys, say("--lost", "host-5=no capacity"), "host-5", "no host of this run")
    turned_down(capsys, say("--lost", "host-2=twice"), "host-2", "twice")
    turned_down(capsys, say("--lost"), "Usage")
    turned_down(capsys, ["--records-only", *say()], "Usage")


def test_a_host_that_ended_itself_is_read_and_not_called_lost(tmp_path, clean, capsys):
    rows1, plan1 = until(*copy.deepcopy(clean[1]), "aws-pinned", 14)
    f = put(tmp_path, 1, rows1, plan1, status=ended(plan1["aws-pinned"][14 * 127]), records=True)
    others = [x for h in (0, 2, 3, 4) for x in ("--lost", f"host-{h}=no capacity")]
    turned_down(capsys, [f, *others, "--lost", "host-1=it stopped"], "host-1: called lost, and it can be read as it is")


def test_a_host_that_is_called_lost_is_out_for_every_line(tmp_path, clean, capsys, monkeypatch):
    """Host 1 died in the quiet pass. All of it is out, and the reason stands at the top, whether its figures were good for rt2 or bad."""
    monkeypatch.setattr(v, "_pooled_tests", lambda jobs: [(1.0, 0.99, 1.01, 1.0) if a == b else (0.8, 0.79, 0.81, 1e-9) for a, b, _ in jobs])
    monkeypatch.setattr(v, "_tested", {})
    data, said = tmp_path / "run", []
    files = {h: put(data, h, *copy.deepcopy(clean[0 if h == 2 else h]), records=True) for h in (0, 2)}
    for n, slow in enumerate((1.0, 0.5)):
        rows1, plan1 = copy.deepcopy(clean[1])
        for r in rows1:
            if r["trial"].startswith("rt2-") and r["workload"] != "timer1ms":
                r["p50_ns"] = round(r["p50_ns"] * slow)
        cut = until(rows1, plan1, "aws-pinned", 11)[0]
        d = tmp_path / f"one{n}"
        f = put(d, 1, cut, plan1, records=True)
        os.rename(d / "host-1", data / "host-1")
        f = f.replace(str(d), str(data))
        args = [files[0], f, files[2], "--lost", "host-3=no capacity", "--lost", "host-4=no capacity"]
        turned_down(capsys, args, "host-1", "neither a record nor a failure")
        assert v.main([*args, "--lost", "host-1=the machine went away"]) == 0
        said.append(capsys.readouterr().out)
        os.rename(data / "host-1", tmp_path / f"seen{n}")
    assert said[0] == said[1]
    top = said[0].split("## Intel")[0]
    assert "- host-1, 8488C: CALLED LOST, nothing of it is used: the machine went away" in top and "- host-3, 7R13: CALLED LOST" in top
    intel = said[0].split("## Intel")[1].split("## AMD")[0]
    assert "ordinary pass: host-0, host-2; quiet pass: host-0, host-2." in intel and "Two machines, not three." in intel and "host-1" not in intel


# --- a host whose records are there is not lost, whatever its index says
#
# The records are counted on the disk, in every phase, under host-<i> and partial-host-<i>. What a host called lost may look like there:
#   refused, nothing is missing:     index whole / empty / its head alone / cut in either pass or inside a row / one row short / one byte changed / not UTF-8 / gone;
#                                    phase1 given alone; the records split over the phases; all of it in partial-host-<i>, or on the other side of unpacked/;
#                                    runs missing with a FAILED line each, also when status.txt has a byte that is not UTF-8
#   refused, all of it is explained: the sweep ended itself with a STOPPED line, index whole or cut, one copy of a plan sound and the other not
#   refused, nobody can tell:        a STOPPED line and no sound plan to place it in; a status.txt that cannot be read or is cut inside a line
#   refused, the host ended itself:  the marker FAILED begins with exit=6, 7 or 8 or has a whole STOPPED line, whatever status.txt has
#   refused, it cannot be counted:  a tarball that is not unpacked, whole or damaged, under any name, or whose files on the disk differ from it;
#                                    a link, a pipe, a folder that cannot be read
#   lost, with the number:           nothing sent; the first phase alone, its tarball still beside it; broken off in the middle; one record missing or damaged

GONE = ["--lost", "host-3=no capacity", "--lost", "host-4=no capacity", "--lost", "host-1=the machine went away"]


@pytest.fixture(scope="module")
def three_hosts(tmp_path_factory, clean):
    """Hosts 0 to 2 with every record. On host 1 a rival is as fast as rt2 in spawn, so losing it turns cannot tell into ahead."""
    root = tmp_path_factory.mktemp("three")
    for h in range(3):
        rows, plan = copy.deepcopy(clean[h % 2])
        for r in rows if h == 1 else ():
            if (r["trial"], r["workload"]) == ("tokio-ct", "spawn"):
                r["p50_ns"] = 800
        put(root, h, rows, plan, records=True)
    return root


@pytest.fixture
def run(three_hosts, tmp_path, drawn):
    """The three hosts again, as links to the same files: a file is replaced and never written to. No pooled test is drawn."""
    drawn()
    shutil.copytree(three_hosts,tmp_path / "run", copy_function=os.link)
    return tmp_path / "run"


def home(root, host=1, phase="phase2"):
    return root / f"host-{host}" / phase / "results" / "p1"


def rewrite(path, change):
    old = path.read_bytes()
    path.unlink()
    path.write_bytes(change(old))


def given(root, *more):
    return [str(home(root, h) / "index.csv") for h in (0, 2)] + [str(x) for x in more] + GONE


def first_phase(root, status=""):
    """What host 1 had after its ordinary pass, in phase1. phase2 stays."""
    d, one = home(root), home(root, phase="phase1")
    one.mkdir(parents=True)
    shutil.copytree(d / "aws-unpinned", one / "aws-unpinned", copy_function=os.link)
    for name in ("index.csv", "env.txt", "order-aws-unpinned-seed12.txt"):
        shutil.copy(d / name, one / name)
    rewrite(one / "index.csv", lambda old: b"".join(old.splitlines(True)[:1 + 16 * 127]))
    (one / "status.txt").write_text(status)
    return one


def drop(root, keep):
    """The records of host 1, and their rows, of which only some are kept."""
    d = home(root)
    for p in list(d.glob("*/*/*/rep*.json")):
        if not keep(p.parts[-4], int(p.stem[3:])):
            p.unlink()
    rewrite(d / "index.csv", lambda old: b"".join(ln for n, ln in enumerate(old.splitlines(True)) if n == 0 or (d / ln.split(b",results/p1/")[1].split(b",")[0].decode()).exists()))


INDEXES = {
    "whole": lambda old: old,
    "0 bytes": lambda old: b"",
    "the head alone": lambda old: old.splitlines(True)[0],
    "cut in the ordinary pass": lambda old: b"".join(old.splitlines(True)[:1 + 11 * 127]),
    "cut in the quiet pass": lambda old: b"".join(old.splitlines(True)[:1 + 27 * 127]),
    "cut inside the last row": lambda old: old[:-60],
    "one row gone": lambda old: b"".join(ln for ln in old.splitlines(True) if b"aws-pinned/rt2-base/wake/rep4.json" not in ln),
    "one byte of a block": lambda old: old.replace(b",rt2-base,rt2,wake,4,", b",rt2-base,rt2,wake,x,", 1),
    "one byte of a figure": lambda old: old.replace(b",800,1600,", b",x00,1600,", 1),
    "not UTF-8": lambda old: old.replace(b"Platinum", b"Pl\xfftinum", 1),
}


@pytest.mark.parametrize("index", INDEXES)
def test_a_host_with_all_its_records_is_not_lost_whatever_its_index_says(run, capsys, index):
    f = home(run) / "index.csv"
    rewrite(f, INDEXES[index])
    said = [] if index == "whole" else ["its index.csv is damaged or cut off", "fetch it again"]
    turned_down(capsys, given(run, f), "host-1: called lost, and no run of it is missing: 4,112 of 4,112 records were there", *said)


@pytest.mark.parametrize("where", ["no index", "partial", "partial without an index", "phase1 alone is given", "split over the phases", "beside unpacked", "staging"])
def test_the_records_of_a_lost_host_are_looked_for_wherever_they_lie(run, capsys, where):
    more, said = [], []
    if "without" in where or where == "no index":
        (home(run) / "index.csv").unlink()
        said = ["no index.csv of it was there"]
    if where == "phase1 alone is given":
        more, said = [first_phase(run) / "index.csv"], ["phase2/results/p1/index.csv is there: give it too"]
    if where == "split over the phases":
        more = [first_phase(run) / "index.csv", home(run) / "index.csv"]
        shutil.rmtree(home(run) / "aws-unpinned")
        for f in more:
            rewrite(f, lambda old: old[:5000])
    if "partial" in where:
        os.rename(run / "host-1", run / "partial-host-1")
    if where == "staging":      # a collect that was broken off
        os.rename(run / "host-1", run / ".staging-host-1")
        said = ["A folder .staging-host-1 is read when it is named host-1"]
    root = run
    if where == "beside unpacked":
        root = run / "unpacked"
        root.mkdir()
        for h in (0, 2):
            os.rename(run / f"host-{h}", root / f"host-{h}")
    turned_down(capsys, given(root, *more), "host-1: called lost, and no run of it is missing", *said)


def test_runs_that_are_missing_for_a_reason_do_not_make_a_host_lost(run, capsys):
    """A FAILED line for each, or a STOPPED line for the rest: the host is read, and an index that is damaged does not change that."""
    f, status = home(run) / "index.csv", home(run) / "status.txt"
    drop(run, lambda label, b: (label, b) != ("aws-pinned", 3))
    failed = b"".join(b"FAILED %s/%s/rep3 (stopped after 71s)\n" % (p.parts[-3].encode(), p.parts[-2].encode()) for p in home(run).glob("aws-pinned/*/*/rep4.json"))
    assert failed.count(b"\n") == 127
    for change in (lambda old: failed, lambda old: old + b"note \xff\n"):
        rewrite(status, change)
        for cut in (INDEXES["whole"], INDEXES["the head alone"]):
            rewrite(f, cut)
            turned_down(capsys, given(run, f), "host-1: called lost, and no run of it is missing: 3,985 of 4,112 records were there", "FAILED line for each of the others")
    # now the sweep ends itself after block 14 of the quiet pass
    drop(run, lambda label, b: label == "aws-unpinned" or label == "aws-pinned" and b <= 14)
    (home(run) / "order-aws-order-seed12.txt").unlink()
    line = (home(run) / "order-aws-pinned-seed12.txt").read_text().splitlines()[14 * 127]
    rewrite(status, lambda old: failed + ended(line).encode())
    for f_ in ([f], []):
        if not f_:
            f.unlink()
        turned_down(capsys, given(run, *f_), "host-1: called lost, and every run that is missing has its line in status.txt")


def stopped_after_14(run):
    """Host 1 ended itself after block 14 of the quiet pass: 3,810 of its records are there, and status.txt has the line."""
    drop(run, lambda label, b: label == "aws-unpinned" or label == "aws-pinned" and b <= 14)
    (home(run) / "order-aws-order-seed12.txt").unlink()
    line = (home(run) / "order-aws-pinned-seed12.txt").read_text().splitlines()[14 * 127]
    rewrite(home(run) / "status.txt", lambda old: ended(line).encode())


EXPLAINED = "and every run that is missing has its line in status.txt: 3,810 of 4,112 records were there"
STOPPED_HOST = {      # {what happened to its files: (file, change or None when it is deleted, what the refusal of --lost says)}
    "nothing": (None, None, ["and it can be read as it is"]),
    "the plan gone": ("order-aws-pinned-seed12.txt", None, ["STOPPED line", "order-aws-pinned-seed12.txt", "fetch it again"]),
    "the plan empty": ("order-aws-pinned-seed12.txt", lambda old: b"", ["STOPPED line", "order-aws-pinned-seed12.txt", "fetch it again"]),
    "one byte of the plan": ("order-aws-pinned-seed12.txt", lambda old: old.replace(b"rt2-base", b"rt2-bose", 1), ["STOPPED line", "order-aws-pinned-seed12.txt", "fetch it again"]),
    "the last line of the plan cut": ("order-aws-pinned-seed12.txt", lambda old: old[:-20], ["STOPPED line", "order-aws-pinned-seed12.txt", "fetch it again"]),
    "the plan and the index cut": ("order-aws-pinned-seed12.txt", lambda old: old[:5000], ["STOPPED line", "order-aws-pinned-seed12.txt", "fetch it again"]),
    "the ordinary plan cut": ("order-aws-unpinned-seed12.txt", lambda old: old[:5000], ["STOPPED line", "order-aws-unpinned-seed12.txt", "fetch it again"]),
    "the ordinary plan empty, its copy in phase1 sound": ("order-aws-unpinned-seed12.txt", lambda old: b"", [EXPLAINED]),
    "status.txt cut": ("status.txt", lambda old: old[:20], ["status.txt is cut off", "fetch it again"]),
}


@pytest.mark.parametrize("what", STOPPED_HOST)
def test_a_host_that_ended_itself_is_not_lost_when_a_file_of_it_is_damaged(run, capsys, what):
    """With all of host 1 the word is cannot tell. Without host 1 it is ahead, so a damaged file must not be a way to call it lost."""
    stopped_after_14(run)
    files = [home(run) / "index.csv"]
    if "phase1" in what:
        files.append(first_phase(run) / "index.csv")
    name, change, said = STOPPED_HOST[what]
    if name:
        rewrite(home(run) / name, change) if change else (home(run) / name).unlink()
    if "index" in what:
        rewrite(files[0], INDEXES["cut in the ordinary pass"])
    turned_down(capsys, given(run, *files), "host-1: called lost, ", *said)
    read = [str(home(run, h) / "index.csv") for h in (0, 2)] + [str(f) for f in files]
    if what != "nothing":
        return turned_down(capsys, [*read, *GONE[:4]], "host-1")
    assert v.main([*read, *GONE[:4]]) == 0
    assert "host-1 quiet: the sweep ended itself, and 254 planned runs were never made" in capsys.readouterr().out
    for given_, word_ in ((read, "cannot tell"), (read[:2], "ahead")):
        assert [r.word for r in rows(v.score(v.read(given_)[1]), "Intel", row="rt2-base", test="spawn", metric="p50", runtime="tokio")] == [word_]


def test_a_stop_and_a_plan_of_which_not_even_a_record_is_left(run, capsys):
    """The quiet pass began and its plan and records are gone: the line in status.txt is all that tells of it."""
    line = (home(run) / "order-aws-pinned-seed12.txt").read_text().splitlines()[14 * 127]
    drop(run, lambda label, b: label == "aws-unpinned")
    for label in ("pinned", "order"):
        (home(run) / f"order-aws-{label}-seed12.txt").unlink()
    rewrite(home(run) / "status.txt", lambda old: ended(line).encode())
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, but", "STOPPED line", "order-aws-pinned-seed12.txt")


def test_a_host_that_ended_itself_and_misses_one_record_more_can_be_lost(run, capsys):
    stopped_after_14(run)
    (home(run) / "aws-pinned/rt2-base/wake/rep4.json").unlink()
    assert v.main(given(run, home(run) / "index.csv")) == 0
    assert "3,809 of 4,112 records were there" in capsys.readouterr().out


@pytest.mark.parametrize("what", ["cut", "not readable"])
def test_a_status_that_cannot_be_read_stops_the_loss(run, capsys, what):
    """One run failed, and its line is damaged: nobody can tell that from a run that is missing."""
    p, status = home(run) / "aws-pinned/rt2-base/wake/rep4.json", home(run) / "status.txt"
    p.unlink()
    rewrite(status, lambda old: b"FAILED rt2-base/wake/rep4 (stopped after 71s)\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, and no run of it is missing")
    if what == "cut":
        rewrite(status, lambda old: old[:20])
    else:
        status.chmod(0)
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {status} ", "is cut off" if what == "cut" else "cannot be read", "fetch it again")


def one_record_gone(run):
    (home(run) / "aws-pinned/rt2-base/wake/rep4.json").unlink()


def status_is(run, text):
    rewrite(home(run) / "status.txt", lambda old: text.encode())


def stopped_in_order_pass(run):
    """Host 1 ended itself after block 14 of its last pass, so all three plans are sound."""
    drop(run, lambda label, b: label != "aws-order" or b <= 14)
    status_is(run, ended((home(run) / "order-aws-order-seed12.txt").read_text().splitlines()[14 * 3]))


def lost(run, capsys, *more):
    """What the report says of host 1, which is called lost and may be."""
    code = v.main(given(run, home(run) / "index.csv", *more))
    said = capsys.readouterr()
    assert code == 0, said.err
    lines = said.out.splitlines()
    return lines[lines.index("- host-1, 8488C: CALLED LOST, nothing of it is used: the machine went away") + 1]


NO_DONE = "; no DONE of it was there"
FULL = """FAILED rt2-base/wake/rep3
FAILED rt2-base/wake/rep5 (stopped after 71s)
FAILED monoio-spin-op/wake/rep5 (killed: over 71s, or out of memory)
FAILED tokio-ct/echo64/rep16 (unreadable json)
FAILED biased-at229-aa/order-burst-32x200/rep1 (another binary)
"""


@pytest.mark.parametrize("end", ["exit=143 phase=results\n", "exit=5 phase=results\n", "exit=0 phase=phase2\n", ""])
@pytest.mark.parametrize("done", [False, True])
def test_the_lines_that_the_host_writes_do_not_stop_an_honest_loss(run, capsys, end, done):
    """Each form of scripts/knob_sweep.sh and of finish() in scripts/round2_user_data.sh."""
    one_record_gone(run)
    status_is(run, FULL + end)
    if done:
        (run / "host-1" / "DONE").write_text((end.split()[0] if end else "exit=143") + "\n" + FULL + end)
    assert lost(run, capsys) == "  - when it was called lost, 4,111 of 4,112 records were there" + ("" if done else NO_DONE)


def test_a_stop_in_done_and_in_status_and_one_record_missing_besides_can_be_lost(run, capsys):
    """As before: the STOPPED line has its place, and a record is gone that it does not account for."""
    stopped_after_14(run)
    one_record_gone(run)
    status = (home(run) / "status.txt").read_text() + "exit=8 phase=results\n"
    status_is(run, status)
    (run / "host-1" / "DONE").write_text("exit=8\n" + status)
    assert lost(run, capsys) == "  - when it was called lost, 3,809 of 4,112 records were there"


@pytest.mark.parametrize("folder, status", [("host-1", "older"), ("partial-host-1", "older"), ("partial-host-1", "empty"), ("partial-host-1", "gone")])
def test_a_stop_that_only_done_tells_of_stops_the_loss(run, capsys, folder, status):
    """results.tgz never arrived. partial.tgz has the status.txt from before the stop, and DONE has the line."""
    stopped_after_14(run)
    line, done = (home(run) / "status.txt").read_text(), run / folder / "DONE"
    done.parent.mkdir(exist_ok=True)
    done.write_text(f"exit=8\n{line}exit=8 phase=results\n")
    status_is(run, "FAILED rt2-base/wake/rep15\n" if status == "older" else "")
    if status == "gone":
        (home(run) / "status.txt").unlink()
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {done} has a STOPPED line that no status.txt of it has", "the host ended itself")
    # what the page allows: a status.txt made by hand from DONE without its first line
    (home(run) / "status.txt").write_text(done.read_text().split("\n", 1)[1])
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, and it can be read as it is")


LOG = "round2: passes 2 of 3\nFAILED rt2-ba\n\x1b[0m warning: \ufffd\n"      # lines of a log that status.txt never has


@pytest.mark.parametrize("folder", ["host-1", "partial-host-1"])
@pytest.mark.parametrize("status", ["older", "empty", "gone"])
@pytest.mark.parametrize("first, stop, says", [("exit=6", False, "exit=6"), ("exit=7", False, "exit=7"), ("exit=8", False, "exit=8"), ("exit=8", True, "exit=8"), ("exit=x", True, "STOPPED before")])
def test_a_stop_that_only_the_marker_failed_tells_of_stops_the_loss(run, capsys, folder, status, first, stop, says):
    """finish() sends FAILED first. The network went before results.tgz and DONE."""
    stopped_after_14(run)
    line, marker = (home(run) / "status.txt").read_text(), run / folder / "FAILED"
    marker.parent.mkdir(exist_ok=True)
    marker.write_text(f"{first} phase=results host_index=1\n{LOG}{line if stop else ''}")
    status_is(run, "FAILED rt2-base/wake/rep15\n" if status == "older" else "")
    if status == "gone":
        (home(run) / "status.txt").unlink()
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {marker} tells of a stop, so the host ended itself: {says}")
    marker.unlink()
    assert "3,810 of 4,112" in lost(run, capsys)


def test_a_marker_of_a_stop_stops_the_loss_also_when_status_has_the_stop_and_a_record_is_gone(run, capsys):
    stopped_after_14(run)
    one_record_gone(run)
    (run / "host-1" / "FAILED").write_text("exit=8 phase=results host_index=1\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), "so the host ended itself: exit=8 phase=results host_index=1")


@pytest.mark.parametrize("stop", ["in all three", "in the marker alone"])
def test_a_marker_of_a_stop_stops_the_loss_also_beside_a_sound_done_and_status(run, capsys, stop):
    """Everything arrived. A sound DONE is no reason to pass over the marker."""
    stopped_after_14(run)
    one_record_gone(run)
    host, status = run / "host-1", (home(run) / "status.txt").read_text() + "exit=8 phase=results\n" if stop == "in all three" else "exit=143 phase=results\n"
    status_is(run, status)
    (host / "DONE").write_text(f"exit={8 if stop == 'in all three' else 143}\n{status}")
    (host / "FAILED").write_text("exit=8 phase=results host_index=1\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {host / 'FAILED'} tells of a stop, so the host ended itself: exit=8 phase=results host_index=1")
    (host / "FAILED").unlink()
    assert lost(run, capsys) == "  - when it was called lost, 3,809 of 4,112 records were there"


def test_a_marker_in_a_collect_that_was_broken_off_stops_the_loss(run, capsys):
    one_record_gone(run)
    marker = run / ".staging-host-1" / "FAILED"
    marker.parent.mkdir()
    marker.write_text("exit=7 phase=results host_index=1\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {marker} tells of a stop, so the host ended itself: exit=7 phase=results host_index=1")
    marker.unlink()
    assert "4,111 of 4,112" in lost(run, capsys)


@pytest.mark.parametrize("text", [f"exit={n} phase=start host_index=1\n{LOG}" for n in (1, 3, 5, 10, 64, 65, 66, 101, 128, 143)] + [
    "", "\n", "exit=", "exit=66", "exit=80 phase=results\n", "exit=143 phase=results\nexit=8 phase=results\n", "exit=5 phase=results\nSTOPPED before rt2-base/wake/rep15: it\n",
    "exit=5 phase=results\nSTOPPED after round 14: no good run of rt2-bose in it\n", "exit=5 phase=results\nsaid: STOPPED after round 14: no good run of rt2-base in it\n", "\0\xff" * 50])
def test_a_marker_that_tells_of_no_stop_does_not_stop_an_honest_loss(run, capsys, text):
    """It has up to 40 lines of the log of the host, so nothing else in it counts."""
    one_record_gone(run)
    (run / "host-1" / "FAILED").write_bytes(text.encode("latin-1", "replace"))
    assert "4,111 of 4,112" in lost(run, capsys)


def test_a_marker_changes_nothing_for_a_host_that_is_not_called_lost(run, capsys):
    """The normal call reads neither FAILED nor DONE."""
    args, said = [str(home(run, h) / "index.csv") for h in (0, 1, 2)] + GONE[:4], []
    stopped_after_14(run)
    for marker in (None, "exit=8 phase=results host_index=1\n", "exit=66 phase=start host_index=1\n"):
        if marker:
            (run / "host-1" / "FAILED").write_text(marker)
        code = v.main(args)
        said.append((code, *capsys.readouterr()))
    assert said[0][0] == 0 and said[0] == said[1] == said[2]


@pytest.mark.parametrize("text, said", [
    ("", "is empty"), ("exit=143\nFAILED rt2-ba", "is cut off inside a line"), ("exit=8\nexit=8 phase=results\n", "has exit=8 and no STOPPED line"), ("exit=6\n", "has exit=6 and no STOPPED line"),
    ("exit=143\nSTOPPFD before rt2-base/wake/rep15: it\n", "has a line that no script writes")])
def test_a_damaged_done_stops_the_loss(run, capsys, text, said):
    one_record_gone(run)
    done = run / "host-1" / "DONE"
    done.write_text(text)
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {done} {said}", "fetch it again")


@pytest.mark.parametrize("phase", ["phase1", "phase2"])
def test_a_status_that_is_missing_in_one_phase_is_in_the_report(run, capsys, phase):
    one = first_phase(run, "exit=0 phase=phase1\n")
    status_is(run, "exit=143 phase=results\n")
    one_record_gone(run)
    (home(run, phase=phase) / "status.txt").unlink()
    if phase == "phase1":      # its plan tells of the folder too
        (one / "index.csv").unlink()
    more = [one / "index.csv"] if phase == "phase2" else []
    assert lost(run, capsys, *more) == f"  - when it was called lost, 4,111 of 4,112 records were there; no status.txt of it was in host-1/{phase}/results/p1{NO_DONE}"


def test_a_status_that_is_empty_in_one_phase_is_in_the_report_without_its_folder(run, capsys):
    one = first_phase(run)
    status_is(run, "exit=143 phase=results\n")
    one_record_gone(run)
    assert lost(run, capsys, one / "index.csv") == f"  - when it was called lost, 4,111 of 4,112 records were there; one status.txt of it is empty{NO_DONE}"


def test_a_missing_status_and_an_empty_one_are_both_in_the_report(run, capsys):
    one = first_phase(run)
    one_record_gone(run)
    (home(run) / "status.txt").unlink()
    assert lost(run, capsys, one / "index.csv").endswith("; no status.txt of it was in host-1/phase2/results/p1; its status.txt is empty" + NO_DONE)


STOPS = {
    "time": "STOPPED before {next}: it may take 71s and 5s more, and the sweep has to end by second 1798000000\n",
    "round": "STOPPED after round 14: no good run of rt2-base in it\n",
    "file": "STOPPED: cannot remove results/p1/run.out or results/p1/aws-pinned/{next}.json, which the next run would leave in its place\n",
}


@pytest.mark.parametrize("line", STOPS)
def test_each_form_of_a_stop_has_its_place(run, capsys, line):
    stopped_after_14(run)
    status_is(run, STOPS[line].format(next=(home(run) / "status.txt").read_text().split()[2][:-1]))
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, and it can be read as it is")
    one_record_gone(run)
    assert "3,809 of 4,112" in lost(run, capsys)


@pytest.mark.parametrize("line", [STOPS["time"].format(next="rt2-base/wake/rep3"), STOPS["round"].replace("14", "4"), STOPS["file"].format(next="rt2-base/wake/rep3"),
                                  STOPS["file"].format(next="biased-at229/order-burst-32x200/rep15").replace("pinned", "ordfr")])
def test_a_stopped_line_that_fits_no_plan_stops_the_loss(run, capsys, line):
    """Each is a full line, and there are records behind the place that it names, or no such pass."""
    stopped_in_order_pass(run)
    status_is(run, line)
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, but its status.txt has a STOPPED line that fits no plan of it: STOPPED")


def test_a_stop_that_is_there_in_two_copies_has_its_place(run, capsys):
    """A collect that was broken off leaves a second folder with the same files."""
    stopped_after_14(run)
    one_record_gone(run)
    shutil.copytree(run / "host-1", run / "partial-host-1", copy_function=os.link)
    assert "3,809 of 4,112" in lost(run, capsys)


@pytest.mark.parametrize("line", [STOPS["file"].format(next="rt2-bose/wake/rep15"), STOPS["file"].format(next="rt2-base/wake/rep17"), STOPS["round"].replace("rt2-base", "rt2-bose")])
def test_a_stop_that_names_an_unknown_run_or_trial_is_no_line_of_the_host(run, capsys, line):
    stopped_after_14(run)
    one_record_gone(run)
    status_is(run, line)
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {home(run) / 'status.txt'} has a line that no script writes: {line.strip()[:60]}")


DAMAGED_LINES = {      # {what happened to the line of the stop: the change}
    "the word": lambda s: s.replace("STOPPED", "STOPPFD"), "the trial": lambda s: s.replace(" before ", " before x"), "the block": lambda s: s.replace("/rep", "/rfp"),
    "the text behind the run": lambda s: s.replace("it may", "it mby"), "the second": lambda s: s.replace("179800", "1798x0"), "a line end in it": lambda s: s.replace(" and ", "\n", 1),
    "Windows line ends": lambda s: s.replace("\n", "\r\n"), "zeros behind it": lambda s: s + "\0\0\n", "an empty line": lambda s: s + "\n"}


@pytest.mark.parametrize("what", DAMAGED_LINES)
def test_a_line_of_status_in_no_known_form_stops_the_loss(run, capsys, what):
    """After a stop in the last pass all three plans are sound, so nothing but the line itself tells of it. A record is gone besides, or some of these are still read as the stop."""
    stopped_in_order_pass(run)
    one_record_gone(run)
    rewrite(home(run) / "status.txt", lambda old: DAMAGED_LINES[what](old.decode()).encode())
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {home(run) / 'status.txt'} has a line that no script writes: ", "fetch it again")


@pytest.mark.parametrize("line", ["FAILED rt2-bose/wake/rep4", "FAILED rt2-base/wake/rep17", "FAILED rt2-planted/spawn/rep4", "FAILED rt2-base/wake/rep5 (stopped after", "FAILED rt2-base", "exit=0", "exit=0 phase=",
                                  "exit=x phase=results", "note"])
def test_a_damaged_failure_or_exit_line_stops_the_loss(run, capsys, line):
    """With the run in a FAILED line damaged, one run has no line, and that alone would let a host be lost that ended itself."""
    one_record_gone(run)
    status_is(run, line + "\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, but", f"has a line that no script writes: {line}")


@pytest.mark.parametrize("code, stops", [(6, True), (7, True), (8, True), (5, False), (66, False), (143, False)])
def test_an_exit_of_a_stop_without_its_line_stops_the_loss(run, capsys, code, stops):
    stopped_after_14(run)
    status_is(run, f"exit={code} phase=results\n")
    if stops:
        turned_down(capsys, given(run, home(run) / "index.csv"), "host-1: called lost, but", f"has exit={code} and no STOPPED line")
    else:
        assert "3,810 of 4,112" in lost(run, capsys)


def test_a_tarball_is_spoken_of_only_when_there_is_one(run, capsys):
    one_record_gone(run)
    status_is(run, "note\n")
    turned_down(capsys, given(run, home(run) / "index.csv"), "no tarball of it is here: fetch it again")
    pack(run)
    turned_down(capsys, given(run, home(run) / "index.csv"), "unpack its tarball again")


@pytest.mark.parametrize("what", ["another order", "a line twice"])
def test_a_plan_that_nobody_can_be_sure_of_places_no_stop(run, capsys, what):
    stopped_after_14(run)
    one, plan = first_phase(run), "order-aws-pinned-seed12.txt"
    lines = (home(run) / plan).read_text().splitlines(True)
    if what == "another order":
        (one / plan).write_text("".join(lines[::-1]))
    else:
        rewrite(home(run) / plan, lambda old: old + lines[0].encode())
    turned_down(capsys, given(run, home(run) / "index.csv", one / "index.csv"), "host-1: called lost, but its status.txt has a STOPPED line, and", f"{plan}, the plan to place it in, is missing or damaged")


@pytest.mark.parametrize("phase", ["phase1", "phase2"])
def test_a_tarball_is_compared_with_every_folder_that_may_be_its_own(run, capsys, phase):
    """Whichever of the two folders is looked at first: the files of one are those of the tarball, and that is enough."""
    one_record_gone(run)
    pack(run)
    shutil.copytree(home(run), home(run, phase="phase1"), copy_function=os.link)
    rewrite(home(run, phase=phase) / "env.txt", lambda old: b"x" + old[1:])
    assert "4,111 of 4,112" in lost(run, capsys, home(run, phase="phase1") / "index.csv")


@pytest.mark.parametrize("who", ["biased-pre229", "rt2-bose", "rt2-planted", ""])
def test_a_stop_after_the_last_round_names_a_trial_of_its_pass(tmp_path, clean, capsys, who):
    """The quiet and the order pass are gone. A line about the order pass, or about nobody, must not stand for the ordinary one."""
    rows1, plan1 = until(*clean[1], "aws-unpinned", 16)
    sound = [r for r in rows1 if (r["trial"], r["rep"]) != ("rt2-planted", 16)]
    failed = "".join(f"FAILED rt2-planted/{test}/rep16\n" for test in v.TRIALS["rt2-planted"].tests)
    f = put(tmp_path, 1, sound, plan1, status=failed + f"STOPPED after round 16: no good run of {who} in it\n")
    if who == "rt2-planted":
        assert v.read_index([f]).cut == [(1, QUIET, 16 * 127), (1, "aws-order", 48)]
    else:
        refused([f], capsys, "aws-pinned: neither a plan nor a record of this pass")


@pytest.mark.parametrize("what", ["a link to itself", "a link to its records", "the host is a link", "a pipe", "a folder that cannot be read"])
def test_what_cannot_be_searched_does_not_make_a_host_lost(run, capsys, what):
    d = home(run)
    (d / "index.csv").unlink()
    name = d / "loop"
    if what == "a link to itself":
        for n in ("loop", "loop2"):
            os.symlink(d, d / n)
    if what == "a link to its records":
        os.rename(d / "aws-pinned", run.parent / "elsewhere")
        name = d / "aws-pinned"
        os.symlink(run.parent / "elsewhere", name)
    if what == "the host is a link":
        name = run / "host-1"
        os.rename(name, run.parent / "elsewhere")
        os.symlink(run.parent / "elsewhere", name)
    if what == "a pipe":
        name = d / "aws-pinned" / "rt2-base" / "wake" / "rep4.json"
        name.unlink()
        os.mkfifo(name)
    if what == "a folder that cannot be read":
        name = d / "aws-pinned"
        name.chmod(0)
    # two links to their own folder took a search that follows them longer than anyone waits
    before = signal.signal(signal.SIGALRM, lambda *_: pytest.fail("still searching after 60 s"))
    signal.alarm(60)
    try:
        turned_down(capsys, given(run), f"host-1: called lost, but {name} is ", "cannot be searched", "move it away and say so in the reason")
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM, before)
        if what == "a folder that cannot be read":
            name.chmod(0o755)


@pytest.mark.parametrize("name", ["partial-host-1/results.tgz", "host-1/results.tgz", "host-1/phase2.tgz", "host-1/phase2.tgz.old", "partial-host-1/deep/phase1.tar.gz"])
@pytest.mark.parametrize("cut", [False, True])
def test_a_tarball_that_is_not_unpacked_stops_the_loss(run, capsys, name, cut):
    os.rename(run / "host-1", run.parent / "away")
    p = run / name
    p.parent.mkdir(parents=True)
    with tarfile.open(p, "w:gz") as t:
        t.add(run.parent / "away" / "phase2" / "results" / "p1" / "aws-order", "results/p1/aws-order")
    if cut:
        rewrite(p, lambda old: old[:-200])
    turned_down(capsys, given(run), f"host-1: called lost, but {p} is there", "unpack it", "if it cannot be unpacked, move it away and say so in the reason")


@pytest.mark.parametrize("name, kind", [("phase2.tgz~", "w:gz"), ("phase2.tgz_old", "w:gz"), ("phase2.tgz-1", "w:gz"), ("phase2", "w:gz"), ("phase2.bak", "w"), ("results.gz", "w:gz"),
                                        ("phase2.taz", "w:gz"), ("phase2.tb2", "w:bz2"), ("phase2.tlz", "w:xz"), ("phase2.tzst", b"\x28\xb5\x2f\xfd"), ("phase2.7z", b"7z\xbc\xaf\x27\x1c"), ("old", b"PK\x03\x04")])
def test_a_tarball_is_known_by_its_first_bytes(run, capsys, name, kind):
    p = run / "host-1" / "kept" / name
    p.parent.mkdir()
    shutil.move(home(run) / "aws-order", run.parent / "away")
    if isinstance(kind, bytes):
        p.write_bytes(kind + b"x" * 1000)
    else:
        with tarfile.open(p, kind) as t:
            t.add(run.parent / "away", "results/p1/aws-order")
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {p} is there", "unpack it")


def pack(run):
    """A tarball of a part of host 1, beside the files that came out of it."""
    p = run / "host-1" / "phase2.tgz"
    with tarfile.open(p, "w:gz", format=tarfile.GNU_FORMAT) as t:
        for name in ("env.txt", "order-aws-pinned-seed12.txt", "aws-order", "aws-pinned/rt2-base"):
            t.add(home(run) / name, f"results/p1/{name}")
    return p


@pytest.mark.parametrize("what, said", [
    ("a record deleted", "its files are not"), ("a record cut", "its files are not"), ("a record damaged at its size", "rep4.json"), ("the plan damaged at its size", "order-aws-pinned-seed12.txt")])
def test_a_tarball_beside_other_files_than_its_own_stops_the_loss(run, capsys, what, said):
    p, record_ = pack(run), home(run) / "aws-pinned/rt2-base/wake/rep4.json"
    if what == "a record deleted":
        record_.unlink()
    if what == "a record cut":
        rewrite(record_, lambda old: old[:60])
    if what == "a record damaged at its size":
        rewrite(record_, lambda old: b"x" + old[1:])
    if what == "the plan damaged at its size":
        (home(run) / "aws-unpinned/rt2-base/wake/rep4.json").unlink()
        rewrite(home(run) / "order-aws-pinned-seed12.txt", lambda old: old.replace(b"rt2-base", b"rt2-bose", 1))
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {p} is there", said, "unpack it again")


def test_a_record_that_is_damaged_in_its_tarball_too_can_be_lost(run, capsys):
    rewrite(home(run) / "aws-pinned/rt2-base/wake/rep4.json", lambda old: b"x" + old[1:])
    pack(run)
    assert v.main(given(run, home(run) / "index.csv")) == 0
    assert "4,111 of 4,112 records were there, and 1 that cannot be read" in capsys.readouterr().out


@pytest.mark.parametrize("what", ["a header damaged", "cut before a header", "5,000 long names"])
def test_a_tarball_that_ends_too_early_is_not_unpacked(run, capsys, what):
    """tarfile ends at a damaged header without an error. The files before it are on the disk, and those behind it are not."""
    p = pack(run)
    with tarfile.open(p) as t:
        at = next(m.offset for m in t if m.name.endswith("aws-pinned/rt2-base"))
    raw = bytearray(gzip.decompress(p.read_bytes()))
    if what == "a header damaged":
        raw[at + 3] ^= 1
    if what == "cut before a header":
        del raw[at:]
    if what == "5,000 long names":
        name = tarfile.TarInfo("././@LongLink")
        name.type, name.size = tarfile.GNUTYPE_LONGNAME, 5
        raw = (name.tobuf(tarfile.GNU_FORMAT) + b"abcd".ljust(512, b"\0")) * 5000
    p.write_bytes(gzip.compress(bytes(raw), 1))
    shutil.rmtree(home(run) / "aws-pinned/rt2-base")
    turned_down(capsys, given(run, home(run) / "index.csv"), f"host-1: called lost, but {p} is there", "cannot be read to its end")


@pytest.mark.parametrize("what, said", [
    ("nothing sent", "0 of 4,112 records were there"), ("the first phase alone", "2,032 of 4,112 records were there; its status.txt is empty"),
    ("broken off in the middle", "3,429 of 4,112 records were there; its status.txt is empty"), ("one record gone", "4,111 of 4,112 records were there; its status.txt is empty"),
    ("one record gone, a line in status.txt", "4,111 of 4,112 records were there"), ("one record gone, no status.txt", "4,111 of 4,112 records were there; no status.txt of it was there"),
    ("one record damaged", "4,111 of 4,112 records were there, and 1 that cannot be read; its status.txt is empty"),
    ("broken off, the index cut", "3,429 of 4,112 records were there; its index.csv is damaged or cut off: it has no sound row for 2,032 of them; its status.txt is empty"),
    ("broken off, no index", "3,429 of 4,112 records were there; no index.csv of it was there; its status.txt is empty")])
def test_an_honest_loss_passes_and_the_report_says_how_much_was_there(run, capsys, drawn, what, said):
    drawn()
    d, given_ = home(run), []
    if what == "nothing sent":
        shutil.rmtree(run / "host-1")
    if what == "the first phase alone":      # as collect and round2_unpack.py leave it: the tarball stays beside what came out of it
        one = first_phase(run)
        with tarfile.open(run / "phase1.tgz", "w:gz") as t:
            t.add(run / "host-1" / "phase1" / "results", "results")
        shutil.rmtree(run / "host-1")
        (run / "host-1").mkdir()
        os.rename(run / "phase1.tgz", run / "host-1" / "phase1.tgz")
        round2_unpack.main([str(run)])
        for h in (0, 2):
            os.rename(run / f"host-{h}", run / "unpacked" / f"host-{h}")
        run = run / "unpacked"
        given_ = [home(run, phase="phase1") / "index.csv"]
    if what.startswith("broken off"):
        drop(run, lambda label, b: label == "aws-unpinned" or label == "aws-pinned" and b <= 11)
        given_ = [d / "index.csv"]
        if "cut" in what:
            rewrite(d / "index.csv", lambda old: b"".join(ln for ln in old.splitlines(True) if b"/aws-unpinned/" not in ln))
        if "no index" in what:
            given_.pop().unlink()
    if what.startswith("one record"):
        given_, p = [d / "index.csv"], d / "aws-pinned/rt2-base/wake/rep4.json"
        rewrite(p, lambda old: old[:60]) if "damaged" in what else p.unlink()
        if "a line" in what:
            rewrite(d / "status.txt", lambda old: b"exit=0 phase=phase2\n")
        if "no status" in what:
            (d / "status.txt").unlink()
    code = v.main(given(run, *given_))
    out = capsys.readouterr().out
    top = out.split("## Intel")[0].splitlines()
    at = top.index("- host-1, 8488C: CALLED LOST, nothing of it is used: the machine went away")
    assert code == 0 and top[at + 1] == f"  - when it was called lost, {said}{NO_DONE}"
    assert top[at + 4:at + 7:2] ==[f"  - when it was called lost, 0 of 4,112 records were there{NO_DONE}"] * 2


# --- where the notifier of wake ran, and the state of the hosts: printed, and never a reason for a word or a refusal

STATE = "## Where the notifier of wake ran, and the state of the hosts"
TUNED = "tune_exit=0\nisolated_cpus=1-3,5-7\npinned_cpus=1-3\npartition=root\neffective_cpus=1-3,5-7\nworkqueue_cpumask=00000011\nidle_states_off=9 of 9 on the pinned CPUs\ngovernors=none\n"
UNTUNED = TUNED.replace("9 of 9 on the pinned CPUs\n", "0 of 0 on the pinned CPUs\nidle_states_missing=allowed for host 3 by configs/rt2/p1.hosts\n")
TUNE_SAID = "tune_exit 0; idle_states_off 9 of 9 on the pinned CPUs; idle_states_missing not written"


def said_of(run, capsys):
    """(the report up to the new section, the lines of that section) for the hosts 0 to 2."""
    code = v.main([str(home(run, h) / "index.csv") for h in range(3)] + GONE[:4])
    said = capsys.readouterr()
    assert code == 0 and said.err == ""
    before, after = said.out.split(STATE)
    return before, after.splitlines()


def one_of(lines, start):
    found = [ln for ln in lines if ln.startswith(start)]
    assert len(found) == 1, (start, found)
    return found[0][len(start):]


def wakes_are(run, change, name="rt2-base", blocks=range(1, 17)):
    for b in blocks:
        rewrite(home(run) / f"aws-pinned/{name}/wake/rep{b}.json", lambda old: json.dumps({**json.loads(old), **change(b)}).encode())


def test_the_wakes_of_each_cpu_are_added_up_over_the_runs(run, capsys):
    # four runs with 1,000,000 wakes from CPU 0 and twelve with 500,000 from CPU 2: 4 of 10 million, and not 4 of 16 runs
    wakes_are(run, lambda b: {"notifier_wakes_per_cpu": {"0": 1000000} if b <= 4 else {"2": 499900, "10": 100}})
    before, lines = said_of(run, capsys)
    assert one_of(lines, "- host-1, quiet pass, rt2-base: ") == "CPU 0 40.0%, CPU 2 60.0%, CPU 10 under 0.1% (16 of 16 runs)"
    # each host, pass and line of wake has its own; a build from before the count has none, and that is no zero
    assert one_of(lines, "- host-1, ordinary pass, rt2-base: ") == one_of(lines, "- host-0, quiet pass, rt2-base: ") == "missing"
    assert one_of(lines, "- host-1, quiet pass, rt2-at229: ") == "not recorded"
    of_wake = [t for t, x in v.TRIALS.items() if "wake" in x.tests]
    assert len([ln for ln in lines if re.match(r"- host-\d, \w+ pass, ", ln)]) == 3 * 2 * len(of_wake) == 210
    # a run that does not count is not in the shares, and one without the field or with a damaged one is named
    wakes_are(run, lambda b: {"measured_thread_vcsw": 500000}, blocks=[1])
    wakes_are(run, lambda b: {"notifier_wakes_per_cpu": {"0": 5}}, blocks=[2])
    p = home(run) / "aws-pinned/rt2-base/wake/rep3.json"
    rewrite(p, lambda old: json.dumps({k: x for k, x in json.loads(old).items() if k != "notifier_wakes_per_cpu"}).encode())
    assert one_of(said_of(run, capsys)[1], "- host-1, quiet pass, rt2-base: ") == "CPU 0 14.3%, CPU 2 85.7%, CPU 10 under 0.1% (13 of 15 runs; damaged in block 2; missing in block 3)"


def test_a_cpu_that_sent_nearly_every_wake_is_not_said_to_have_sent_all():
    assert v._shares([{2: 999900, 5: 100}]) == "CPU 2 over 99.9%, CPU 5 under 0.1%" and v._shares([{2: 7}]) == "CPU 2 100.0%"


@pytest.mark.parametrize("bad", [None, {}, [], "0", {"0": 0, "2": 500000}, {"0": -1, "2": 500001}, {"0": 500000.0}, {"0": True, "2": 500000}, {"0": "500000"}, {"0": math.nan}, {"0": 10 ** 30},
                                 {"x\x1b[2J": 500000}, {"02": 500000}, {"-1": 500000}, {"٣": 500000}, {"0": 499999}])
def test_damaged_counts_of_wakes_are_called_damaged(bad):
    assert v._wakes({"count": 500000, "notifier_wakes_per_cpu": bad}) == "damaged"
    # the warm-up is in the counts, so there may be more of them than samples
    assert v._wakes({"count": 500000, "notifier_wakes_per_cpu": {"0": 1, "7": 500000}}) == {0: 1, 7: 500000} and v._wakes({"count": 500000}) == "missing"


def test_a_line_of_which_no_run_counts_has_no_shares(drawn):
    drawn()
    data = made(hosts=(3,))
    for r in data[3, QUIET, "rt2-base", "wake"].values():
        r["sleeps"] = 1.0
    assert "- host-3, quiet pass, rt2-base: none of its runs counts" in v.report(v.score(data)).split(STATE)[1].splitlines()


def test_the_state_of_a_host_is_printed(run, capsys):
    env = home(run) / "env.txt"
    sound = env.read_text()
    rewrite(env, lambda old: old + b"quiet_pass_cpus=1-3\ncpus_1_2_3=NOT FREE\ndisk_free_gb=61.2\n")
    (home(run) / "tune.txt").write_text(TUNED)
    lines = said_of(run, capsys)[1]
    assert one_of(lines, "- host-1, env.txt: ") == "cpus_1_2_3 NOT FREE" and one_of(lines, "- host-1, tune.txt: ") == TUNE_SAID
    assert one_of(lines, "- host-0, env.txt: ") == "cpus_1_2_3 missing" and one_of(lines, "- host-0, tune.txt: ") == "missing"
    # phase1 has the same env.txt, and no tune.txt yet
    one = first_phase(run)
    files = [str(home(run) / "index.csv"), str(one / "index.csv")]
    assert v.host_state(files) == {1: {"env.txt": "cpus_1_2_3 NOT FREE", "tune.txt": TUNE_SAID}}
    rewrite(one / "env.txt", lambda old: old.replace(b"NOT FREE", b"free"))
    assert v.host_state(files)[1]["env.txt"] == "cpus_1_2_3 damaged: free / NOT FREE"
    assert "cpus_1_2_3" not in sound


def test_the_host_without_idle_states_says_why(whole):
    with replaced(whole, "tune.txt", UNTUNED.encode()):
        assert v.host_state([whole])[3]["tune.txt"] == "tune_exit 0; idle_states_off 0 of 0 on the pinned CPUs; idle_states_missing allowed for host 3 by configs/rt2/p1.hosts"


@pytest.mark.parametrize("name, text, said", [
    ("tune.txt", b"", "tune_exit missing; idle_states_off missing; idle_states_missing missing"),
    ("tune.txt", TUNED.encode()[:11], "tune_exit damaged ('0'); idle_states_off missing; idle_states_missing missing"),
    ("tune.txt", TUNED.split("governors")[0].encode(), TUNE_SAID.replace("not written", "missing")),      # its end is gone, and what was in it nobody knows
    ("tune.txt", TUNED.replace("9 of 9", "10 of 9").encode(), TUNE_SAID.replace("9 of 9 on the pinned CPUs", "damaged ('10 of 9 on the pinned CPUs')")),
    ("tune.txt", TUNED.encode() + b"tune_exit=0\n", TUNE_SAID.replace("tune_exit 0", "tune_exit damaged (there 2 times)")),
    ("tune.txt", TUNED.replace("exit=0", "exit=nan").encode(), TUNE_SAID.replace("exit 0", "exit damaged ('nan')")),
    ("tune.txt", TUNED.replace("exit=0", "exit=\x1b[2J0\r").encode(), TUNE_SAID.replace("exit 0", "exit damaged ('\\x1b[2J0\\r')")),
    ("tune.txt", UNTUNED.replace("host 3", "host 4").encode(), "tune_exit 0; idle_states_off 0 of 0 on the pinned CPUs; idle_states_missing damaged ('allowed for host 4 by configs/rt2/p1.hosts')"),
    ("tune.txt", b"\xff\x00" * 50, "tune_exit missing; idle_states_off missing; idle_states_missing missing"),
    ("env.txt", lambda old: old + b"cpus_1_2_3=\n", "cpus_1_2_3 damaged ('')"),
    ("env.txt", lambda old: old + b"cpus_1_2_3=free", "cpus_1_2_3 damaged ('free')"),      # cut off, or a line without its end
    ("env.txt", lambda old: old + b"cpus_1_2_3=free\ncpus_1_2_3=NOT FREE\n", "cpus_1_2_3 damaged (there 2 times)")])
def test_a_damaged_state_of_a_host_is_called_damaged(whole, name, text, said):
    with replaced(whole, name, text):
        assert v.host_state([whole])[3][name] == said


def test_a_tune_file_that_cannot_be_read_is_damaged_and_never_waited_for(run):
    tune, files = home(run) / "tune.txt", [str(home(run) / "index.csv")]
    tune.mkdir()
    assert v.host_state(files)[1]["tune.txt"] == "damaged: it cannot be read"
    tune.rmdir()
    os.mkfifo(tune)
    assert v.host_state(files)[1]["tune.txt"] == "damaged: it cannot be read"


def test_the_new_lines_change_nothing_before_them(run, capsys):
    """Missing, sound or damaged: the exit code is 0 and every other line of the report stays."""
    before = said_of(run, capsys)[0]
    assert "| behind |" in before or "| ahead |" in before
    wakes_are(run, lambda b: {"notifier_wakes_per_cpu": {"0": 500000}})
    (home(run) / "tune.txt").write_text(TUNED)
    assert said_of(run, capsys)[0] == before
    wakes_are(run, lambda b: {"notifier_wakes_per_cpu": {"\x1b[2J": -1}})
    (home(run) / "tune.txt").write_bytes(b"tune_exit=1\ntune_exit=\x1b[2J\n\xff")
    rewrite(home(run) / "env.txt", lambda old: old + b"cpus_1_2_3=\x1b[2J\n")
    after, lines = said_of(run, capsys)
    assert after == before and one_of(lines, "- host-1, quiet pass, rt2-base: ") == "damaged"
    assert "\x1b" not in "".join(lines)


def test_a_stop_after_the_last_round_of_a_pass_is_a_sound_stop(tmp_path, clean, capsys):
    rows1, plan1 = until(*clean[1], "aws-unpinned", 16)
    line = "STOPPED after round 16: no good run of rt2-base in it\n"
    # the line says that no run of rt2-base in round 16 was good
    sound = [r for r in rows1 if (r["trial"], r["rep"]) != ("rt2-base", 16)]
    none_good = "".join(f"FAILED rt2-base/{test}/rep16\n" for test in STWE) + line
    got = v.read_index([put(tmp_path / "whole", 1, sound, plan1, status=none_good)])
    assert len(got.failed) == 4 and got.cut == [(1, QUIET, 16 * 127), (1, "aws-order", 48)]
    # with a good run of it there, the line is about the quiet pass, of which nothing is left
    refused([put(tmp_path / "quiet", 1, rows1, plan1, status=line)], capsys, "aws-pinned: neither a plan nor a record of this pass")
    refused([put(tmp_path / "17", 1, sound, plan1, status=none_good.replace("round 16", "round 17"))], capsys, "aws-pinned: neither a plan nor a record of this pass")
    # the order pass is there, so the host went on, and the quiet pass between them was made
    order = [r for r in clean[1][0] if r["label"] == "aws-order"]
    refused([put(tmp_path / "order", 1, sound + order, {**plan1, "aws-order": clean[1][1]["aws-order"]}, status=none_good)], capsys, "aws-pinned: neither a plan nor a record of this pass, and a later pass is there")
    short = [r for r in rows1 if r["rep"] < 16]
    failed = "".join(f"FAILED {r['trial']}/{r['workload']}/rep16\n" for r in rows1 if r["rep"] == 16)
    assert len(v.read_index([put(tmp_path / "failed", 1, short, plan1, status=failed + line)]).failed) == 127
    # it excuses nothing in the pass itself, nor a pass that was begun
    refused([put(tmp_path / "gone", 1, short, plan1, status=line)], capsys, "neither a record nor a failure")
    refused([put(tmp_path / "begun", 1, rows1, {**plan1, "aws-pinned": clean[1][1]["aws-pinned"]}, status=line)], capsys, "aws-pinned: 2032 runs with neither")


def test_an_env_with_two_launches_or_two_hosts_is_refused(tmp_path, clean, capsys):
    f = put(tmp_path, 1, *clean[1])
    env = home(tmp_path) / "env.txt"
    good = env.read_text()
    # each pass adds the state of the host, with the same keys and other values
    env.write_text(good + "".join(f"host_state={x}\ncpu0 governor={x} idle_off=none\n" for x in ("aws-unpinned", "aws-order")) + "run_id=art2-p1-1-1\n")
    assert len(v.read_index([f]).rows) == 4112
    for key, other in (("run_id", "art2-p1-2-2"), ("host_index", "0"), ("sha", "5" * 40)):
        old = re.search(f"^{key}=(.*)$", good, re.M)[1]
        for text in (f"{key}={other}\n{good}", f"{good}{key}={other}\n"):
            env.write_text(text)
            refused([f], capsys, f"host-1: its env.txt has 2 values of {key}: ", other, old)


# --- damaged files:exit 2 with the name of the file, never a traceback, a hang or a word

@pytest.fixture(scope="module")
def whole(tmp_path_factory, clean):
    return put(tmp_path_factory.mktemp("whole"), 3, *copy.deepcopy(clean[3]), records=True)


@contextlib.contextmanager
def replaced(f, name, text):
    """One file of the host is another one for a while."""
    path = os.path.join(os.path.dirname(f), name)
    old = None
    if os.path.exists(path):
        with open(path, "rb") as fh:
            old = fh.read()
    try:
        with open(path, "wb") as fh:
            fh.write(text(old) if callable(text) else text)
        yield
    finally:
        if old is None:
            os.remove(path)
        else:
            with open(path, "wb") as fh:
                fh.write(old)


def damaged(f, name, text, capsys, *words):
    """What is said of the host with one file replaced. A record is judged by itself, anything else with the whole index."""
    with replaced(f, name, text):
        if name.endswith(".json"):
            run, why = v.checked(f, next(r for r in v._csv(f, []) if r["file"].endswith(name)))
            assert run is None and all(w in why for w in words), (words, why)
            return
        refused([f], capsys, *words)
        faults = v.read_index([f], records_only=True).faults
        assert all(any(w in v.plain(x) for x in faults) for w in words), faults


def test_the_command_names_a_damaged_file(whole, capsys):
    """The whole way, with and without --records-only: exit 2, the name of the file, and no word."""
    for name in (WAKE, TICK):
        with replaced(whole, name, lambda old: old.replace(b'"hist_base64_v2": "', b'"hist_base64_v2": "AAAA').replace(b'"cpu_ms": 10000', b'"cpu_ms": -1')):
            turned_down(capsys, [whole, *alone(3)], name)
            assert v.main(["--records-only", whole]) == 2
            said = capsys.readouterr().out
            assert "## Missing or wrong: 1\n" in said and name in said


WAKE, TICK, CELL = "aws-pinned/rt2-base/wake/rep4.json", "aws-pinned/rt2-base/timer1ms/rep4.json", "aws-order/biased-at229/order-burst-32x200/rep4.json"


def test_a_damaged_record_is_named(whole, capsys):
    change = lambda **k: lambda old: json.dumps({**json.loads(old), **k}).encode()
    for name in (WAKE, TICK, CELL):
        assert v.checked(whole, next(r for r in v._csv(whole, []) if r["file"].endswith(name)))[1] is None
    for text in (b"\xff\xfe{}", b"[" * 200000, b"[1]", b"", lambda old: old[:60]):
        damaged(whole, WAKE, text, capsys, "the record is missing or cannot be read")
    for key, bad in (("p50", "800"), ("cpu_ms", math.nan), ("cpu_ms", math.inf), ("cpu_ms", -5000), ("cpu_ms", "7"), ("cpu_ms", True), ("measured_thread_vcsw", -1), ("measured_thread_vcsw", math.nan), ("p50", 10 ** 400), ("count", 10 ** 30)):
        damaged(whole, WAKE, change(**{key: bad}), capsys, f"no figure in {key}")
    for bad in (math.inf, -1, "7000"):
        damaged(whole, CELL, change(order_feed_delay_p50_ns=bad), capsys, "no figure in order_feed_delay_p50_ns")
    # the settings that the program says it ran with, and not only the text of the row
    for name, bad in ((WAKE, {"pin_core": 2}), (WAKE, None), (CELL, {"pin_core": 3}), ("aws-pinned/smol-pin/wake/rep4.json", {"local_executor": True})):
        damaged(whole, name, change(knobs=bad), capsys, "the record has other settings than registered")


def test_a_damaged_histogram_is_named(whole, capsys):
    with open(os.path.join(os.path.dirname(whole), TICK)) as fh:
        good = json.load(fh)
    raw = base64.b64decode(good["hist_base64_v2"])
    of = lambda b: json.dumps({**good, "hist_base64_v2": base64.b64encode(b).decode()}).encode()
    digits = lambda n: raw[:12] + struct.pack(">i", n) + raw[16:]
    far = b"\xff" * 9 + raw[41:]      # a run of 2^62 empty counts
    for bad in (raw[:18], b"", raw[:-3], digits(0), digits(6), digits(3 + (1 << 24)), raw[:4] + struct.pack(">i", len(far)) + raw[8:40] + far):
        damaged(whole, TICK, of(bad), capsys, "its histogram cannot be read")
    # more ticks than 30 s can hold: they would overflow the sums of the pooled test
    n = 2 ** 33
    row = {**next(r for r in v._csv(whole, []) if r["file"].endswith(TICK)), "count": str(n)}
    with replaced(whole, TICK, json.dumps({**good, "count": n, "hist_base64_v2": histogram((400, n))}).encode()):
        assert v.checked(whole, row) == (None, "more ticks than 30 s can hold")
    assert v.too_many("timer1ms", 60001, 30) and not v.too_many("timer1ms", 29993, 30) and not v.too_many("wake", 5 * 10 ** 6, 10)


def test_damaged_files_beside_the_records_are_named(whole, capsys):
    damaged(whole, "env.txt", lambda old: old + b"kernel=\xff\n", capsys, "env.txt: cannot be read")
    damaged(whole, "status.txt", b"note \xff\n", capsys, "status.txt: cannot be read")
    damaged(whole, "index.csv", lambda old: old.replace(b"EPYC", b"EP\xffC", 1), capsys, "index.csv: cannot be read")
    damaged(whole, "order-aws-pinned-seed14.txt", lambda old: b"\xff" + old, capsys, "order-aws-pinned-seed14.txt: cannot be read")
    damaged(whole, "order-aws-pinned-seed14-old.txt", b"x\n", capsys, "order-aws-pinned-seed14-old.txt: no plan of this run")
    damaged(whole, "index.csv", lambda old: old.replace(b",wake,4,", b",wake," + b"4" * 5000 + b",", 1), capsys, "wake/rep444")
    damaged(whole, "index.csv", lambda old: old.replace(b"/wake/rep4.json", b"/../../../../outside.json", 1), capsys, "another file than its row: ")


def test_text_of_a_file_cannot_write_to_the_terminal(whole, capsys):
    for name in (b"x\x1b]0;title\x07\x1b[2J\x1b[31mrt2", "x\u202ert2".encode()):
        damaged(whole, "index.csv", lambda old: old.replace(b",rt2-base,rt2,wake,4,", b"," + name + b",rt2,wake,4,", 1), capsys, "\\x1b[31mrt2" if b"\x1b" in name else "\\u202ert2")
    # a line of its own that says that all is well
    with replaced(whole, "index.csv", lambda old: old.replace(b",rt2-base,rt2,wake,4,", b',"x\n\nNothing is missing.\n",rt2,wake,4,', 1)):
        turned_down(capsys, [whole, *alone(3)], "x\\n\\nNothing is missing.\\n/wake")
        text, complete = v.check_records([whole])
    assert not complete and "x\\n\\nNothing is missing.\\n/wake" in text and "Nothing is missing." not in text.splitlines()


def test_the_seeds_of_the_hosts_are_registered(tmp_path, clean, capsys):
    assert [v.FIRST_SEED + h for h in v.MODELS] == [11, 12, 13, 14, 15]
    refused([put(tmp_path / "row", 1, *copy.deepcopy(clean[1]), seed=11)], capsys, "of seed 11, not 12")
    f = put(tmp_path / "plan", 1, *copy.deepcopy(clean[1]))
    d = os.path.dirname(f)
    os.rename(os.path.join(d, "order-aws-pinned-seed12.txt"), os.path.join(d, "order-aws-pinned-seed7.txt"))
    refused([f], capsys, "order-aws-pinned-seed7.txt: shuffled with seed 7, not 12")


def test_more_than_16_blocks_or_a_sixth_host(tmp_path, clean, capsys):
    refused([put(tmp_path, 5, *clean[0])], capsys, "host-5")


def cli(*args):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "p1_verdict.py"), *args], capture_output=True, text=True)


def alone(host):
    """The other hosts, each called lost."""
    return [x for h in range(5) if h != host for x in ("--lost", f"host-{h}=no capacity")]


def test_the_command(tmp_path, clean):
    f = put(tmp_path, 3, *copy.deepcopy(clean[3]), records=True)
    out = cli(f, *alone(3))
    assert out.returncode == 0, out.stderr
    amd = out.stdout.split("## AMD")[1].split("## 6975P")[0]
    assert "135 ahead" in amd and "NO RESULT" in out.stdout.split("## Intel")[1].split("## AMD")[0] and "not measured on AMD" not in out.stdout
    # a record that does not agree with its row, and one that is not there
    p = os.path.join(os.path.dirname(f), "aws-pinned", "rt2-base", "wake", "rep4.json")
    with open(p) as fh:
        d = json.load(fh)
    with open(p, "w") as fh:
        json.dump({**d, "p99": 1}, fh)
    out = cli(f, *alone(3))
    assert (out.returncode, out.stdout) == (2, "") and "rt2-base/wake/rep4" in out.stderr
    os.remove(p)
    assert cli(f, *alone(3)).returncode == 2


def rehearsal(rows, plan, blocks=1, cpu="x86_64-4cpu-AMD EPYC 9V74 80-Core Processor"):
    """The first blocks of a host, on another CPU."""
    return [{**r, "host": cpu} for r in rows if r["rep"] <= blocks], {label: [ln for ln in lines if int(ln.rsplit("|", 1)[1]) <= blocks] for label, lines in plan.items()}


def no_word_and_no_ratio(text):
    assert not re.search(r"(?<![\w-])(ahead|behind|level|cannot tell|no result|worse|better|within|open|placement|dropped)(?![\w-])", text, re.I), text
    assert not re.search(r"(?<![p\d])\d+\.\d", text), text      # p99.9 is a name


def test_records_only_gives_no_word_even_when_there_is_one(tmp_path, clean):
    f = put(tmp_path, 3, *copy.deepcopy(clean[3]), records=True)
    out = cli("--records-only", f)
    assert out.returncode == 0, out.stdout + out.stderr
    no_word_and_no_ratio(out.stdout)
    for said in ("host-3 ordinary: 2032 of 2032 planned runs, 16 blocks", "host-3 quiet: 2032 of 2032", "host-3 aws-order: 48 of 48", "Nothing is missing"):
        assert said in out.stdout, out.stdout
    assert "135 ahead" in cli(f, *alone(3)).stdout      # the same records do give words


def test_a_rehearsal_is_checked_and_the_normal_call_refuses_it(tmp_path, clean):
    f = put(tmp_path, 0, *rehearsal(*copy.deepcopy(clean[0])), records=True)
    out = cli("--records-only", f)
    assert out.returncode == 0 and "host-0 ordinary: 127 of 127 planned runs, 1 block," in out.stdout and "host-0 aws-order: 3 of 3" in out.stdout, out.stdout + out.stderr
    no_word_and_no_ratio(out.stdout)
    out = cli(f, *alone(0))
    assert (out.returncode, out.stdout) == (2, "") and "not a 8488C" in out.stderr


def test_a_rehearsal_on_the_right_cpu_is_refused_for_its_blocks(tmp_path, clean):
    f = put(tmp_path, 0, *rehearsal(*copy.deepcopy(clean[0]), cpu=clean[0][0][0]["host"]), records=True)
    out = cli(f, *alone(0))
    assert (out.returncode, out.stdout) == (2, "") and "registered, and not in the plan" in out.stderr
    assert cli("--records-only", f).returncode == 0


def test_records_only_takes_more_blocks_than_the_run_has(tmp_path, clean):
    rows, plan = rehearsal(*copy.deepcopy(clean[0]))
    rows = [{**r, "rep": b, "block": b, "file": r["file"].replace("rep1.", f"rep{b}.")} for b in range(1, 19) for r in rows]
    plan = {label: [f"{ln.rsplit('|', 1)[0]}|{b}" for b in range(1, 19) for ln in lines] for label, lines in plan.items()}
    index = v.read_index([put(tmp_path, 0, rows, plan)], records_only=True)
    assert index.faults == [] and index.failed == [] and len(index.rows) == 18 * 257


def test_records_only_names_what_is_missing(tmp_path, clean):
    rows, plan = rehearsal(*copy.deepcopy(clean[0]), blocks=2)
    plan["aws-pinned"] = [ln for ln in plan["aws-pinned"] if not ln.startswith("rt2-prewake|")]
    rows = [r for r in rows if (r["label"], r["trial"]) != ("aws-pinned", "rt2-prewake") and (r["trial"], r["workload"]) != ("smol-spin", "wake") and r["label"] != "aws-order"]
    del plan["aws-order"]
    f = put(tmp_path, 0, rows, plan, status="FAILED smol-spin/wake/rep1 (stopped after 71s)\n", records=True)
    at = os.path.join(os.path.dirname(f), "aws-unpinned")
    p = os.path.join(at, "tokio-ct", "timer1ms", "rep2.json")
    with open(p) as fh:
        d = json.load(fh)
    del d["hist_base64_v2"], d["cpu_ms"]
    with open(p, "w") as fh:
        json.dump(d, fh)
    os.remove(os.path.join(at, "rt2-park", "echo64", "rep1.json"))
    out = cli("--records-only", f)
    assert out.returncode == 2, out.stdout + out.stderr
    no_word_and_no_ratio(out.stdout)
    for said in ("smol-spin/wake: planned, and no record of block 1 (failed), 2", "tokio-ct/timer1ms/rep2: the record has no cpu_ms, hist_base64_v2", "rt2-park/echo64/rep1: the record is missing or cannot be read",
                 "registered, and not in the plan: rt2-prewake/timer1ms", "host-0 aws-order: nothing of it is there",
                 "host-0 ordinary: no block for the cell rt2-base / smol-spin, wake p50, p99, p99.9\n", "host-0 quiet: no block for the cell rt2-prewake / tokio-ct, timer1ms p50, p99, p99.9\n"):
        assert said in out.stdout, (said, out.stdout[:3000])
    assert "no block for the cell rt2-park / tokio-ct, echo64" not in out.stdout      # its other block is there


def test_records_only_names_a_host_that_was_launched_and_not_given(tmp_path, clean):
    f = put(tmp_path, 0, *rehearsal(*copy.deepcopy(clean[0])), records=True)
    (tmp_path / "hosts_launched").write_text("2\n")
    out = cli("--records-only", f)
    assert out.returncode == 2 and "- host-1: launched, and not among the files" in out.stdout and "host-2" not in out.stdout, out.stdout + out.stderr


def test_records_only_says_which_runs_would_not_count(tmp_path, clean):
    f = put(tmp_path, 0, *rehearsal(*copy.deepcopy(clean[0])), records=True)
    p = os.path.join(os.path.dirname(f), "aws-pinned", "rt2-prewake", "timer1ms", "rep1.json")
    with open(p) as fh:
        d = json.load(fh)
    with open(p, "w") as fh:
        json.dump({**d, "measured_thread_vcsw": 0}, fh)
    out = cli("--records-only", f)
    assert out.returncode == 0 and "host-0 quiet rt2-prewake/timer1ms: outside its sleep bound in block 1" in out.stdout, out.stdout + out.stderr


def test_a_column_that_is_not_there_is_named(tmp_path, clean, capsys):
    rows, plan = copy.deepcopy(clean[0])
    for r in rows:
        del r["bin_sha256"]
    refused([put(tmp_path, 0, rows, plan)], capsys, "no bin_sha256 in its row")


def test_a_wrong_call():
    assert cli("--records-only").returncode == 2 and cli("--records-only", "no-such-index.csv").returncode == 2
    assert cli().returncode == 2 and cli("--draws", "10").returncode == 2 and cli("no-such-index.csv").returncode == 2


# --- the page and the script say the same

def test_the_page_has_every_trial_line_and_its_tests():
    text = page()
    letters = dict(zip("SWTE", STWE))
    lines = [re.fullmatch(r"([a-z0-9-]+)\|(target/[^|]+)\|([a-z0-9-]+)\|(.+?)  # ([SWTE ]+|order)", ln) for ln in text.splitlines()]
    on = {m[1]: (m[2], m[3], m[4], tuple(letters[x] for x in m[5].split()) if m[5] != "order" else ("order-burst-32x200",)) for m in lines if m}
    assert on == {name: tuple(t) for name, t in v.TRIALS.items()}
    for name, commit in v.COMMITS.items():
        assert commit in text, name
    assert f"measured for {v.SECONDS['spawn']} s (T: {v.SECONDS['timer1ms']} s, the order cell: {v.SECONDS[v.ORDER]} s)" in text
    assert f"**{len(v.TRIALS)} trials**" in text and "127 runs, in an order" in text and "4,112 runs" in text and f"**{v.BLOCKS} blocks**" in text


def test_the_page_has_the_cells_and_the_counts():
    text = page()
    counts = lambda m: " / ".join(str(v.called_at(n, m)) for n in (48, 32, 16))
    for row in (f"| F, `rt2` against the rivals | {len(v.f_cells())} | {counts(906)} |", f"| C, before and after | {len(v.c_cells())} | {counts(48)} |",
                f"| the wake control | {len(v.control_cells())} | {counts(12)} |", f"| N, the named tests | {v.FAMILY['N']} in all sets together | {counts(6)} |",
                f"| the planted fault, each host by itself | 2 | {v.called_at(16, 2)} of 16 |", f"| \"level\" and \"within\" | | {' / '.join(str(v.shown_at(n)) for n in (48, 32, 16))} |"):
        assert row in text, row
    per = collections.Counter((c.row, c.test) for c in v.f_cells() if c.when == ORD and c.metric == "p50")
    for row in v.ROWS:
        line = " | ".join(str(per.get((row, w), "")) for w in STWE)
        assert re.sub(" +", " ", f"| `{row}` | {line} |") in text, row
    for said in (f"{v.POOLED_FAMILY} cells of a host", f"{v.DRAWS:,} times", f"seed {v.SEEDS[0]} decides", f"with seed {v.SEEDS[1]}", f"fewer than {v.LEAST} valid blocks",
                 f"{v.SAMPLES:,} samples", "more than 5% lower means a ratio under 1 / 1.05", "under 1.10 and", "over 1 / 1.10", "5% for a p50, 10% for a p99 and 15% for both in `wake`"):
        assert said in text, said
    assert (v.MARGIN, v.EVEN, v.CALL, v.LIMIT) == (1.05, 1.10, 1.02, {"p50": 0.05, "p99": 0.10, "wake": 0.15})


def test_the_page_has_what_was_decided_before_the_run():
    text = page()
    for said in ("not kept awake in `timer1ms`", "89 of 90 runs", "A gap of 7% in enough blocks is \"behind\" or \"ahead\"", "how many blocks were left out and why"):
        assert said in text, said
    assert "some runs of A25" not in text and "steady gap of 7%" not in text
    # the faster monoio: added after figures were seen, which way that goes, its bound, and what nobody has checked
    for said in ("**Two lines were added after figures were seen.**", "They make it harder for `rt2`", "2.6 to 3.5% lower", "6 to 35% lower", "1.35 times", "in under 1 in 50 of them", "in under 1 in 100"):
        assert said in text, said
    open_points = text.split("## Not checked")[1].split("\n## ")[0]
    assert "`monoio-final-defer`" in open_points and "`monoio-spin-null-defer`" in open_points and "rt2-planted-small" not in text
    per_pass = collections.Counter(c.metric for c in v.f_cells() if c.when == ORD)
    assert f"({per_pass['p50']} pairs) and in S, W and E its p99.9 ({per_pass['p99.9']} pairs): {sum(per_pass.values())} cells a pass" in text


def test_the_page_says_when_a_host_is_lost_for_missing_data():
    text = page()
    for said in ("**Missing data is never silently a lost host.**", "`--lost host-<i>=<reason>`", "committed before the first scoring", "`STOPPED` line", "a record without a row",
                 "a run that was measured for another time than registered", "Added on 2026-12-28, before any run of P1"):
        assert said in text, said


def test_the_page_says_when_a_host_may_be_called_lost():
    text = page()
    for said in ("**The records of a lost host are counted on the disk.**", "Changed on 2026-12-28, before any run of P1", "whatever its `index.csv` says", "N of 4,112 records were there",
                 "One missing record is enough", "a tarball that is not unpacked", "follows no link", "The refusal names the file, or the host, the pass and the run",
                 "two values of `run_id`, `sha` or `host_index`", "whatever its name is", "Added on 2026-12-29, before any run of P1", "no sound plan to place it in",
                 "`partial.tgz` and `phase1.tgz`", "each into a folder of its own", "Changed on 2026-12-29, before any run of P1", "in `DONE` alone", "fits no plan of the host",
                 "and no `STOPPED` line", "is planned there and has no good run in that round", "whether a `status.txt` was empty, and whether it was missing, in both phases or in one, whose folder it then names",
                 "when the marker `FAILED` begins with `exit=6`, `7` or `8`", "cut off between two lines or older than the stop", "look for `DONE` and `FAILED` before a host is called lost",
                 "from a sound `DONE` without its first line", "A `status.txt` or `DONE` that is damaged in the bucket too is moved away", "A damaged plan, or a `status.txt` that cannot be read or is cut off inside a line, is no way"):
        assert said in text, said
    assert "The refusal names the file." not in text and "A damaged file is no way" not in text


def test_the_page_says_that_the_planted_wait_is_judged_for_each_test():
    text = page()
    for said in ("**The planted fault is judged for each test.**", "Changed on 2026-12-28, after run 52361918550 and before any run of P1", "lost for `wake` alone", "lost for both passes in every test",
                 "\"behind, on a host that did not see the planted wait\"", "leans against `rt2` on purpose", "no *ahead* and no *level*", "all 16 of its blocks",
                 "Corrected on 2026-12-28, before any run of P1", "14 of 16 blocks", "on one more host than the family was sized for", "without being called behind", "4.6%", "1.6 to 7.3%"):
        assert said in text, said
    cells = sum(c.test == "wake" for c in v.f_cells())
    assert f"its {cells} cells of F in `wake`" in text
    # the chance that a host prints a line though nothing differs: the sum over its cells, with all 16 blocks and with whatever number is worst
    chance = lambda n, m: 0 if (k := v.called_at(n, m)) is None else sum(math.comb(n, i) for i in range(k, n + 1)) / 2 ** n
    for named in v.NAMED.values():
        full, worst = (sum(count * max(chance(n, m) for n in ns) for count, m in ((cells - len(named), 906), (len(named), 6))) for ns in ((16,), range(v.LEAST, 17)))
        assert f"at most {100 * full:.1f}% of cases" in text and f"at most {100 * worst:.1f}% with" in text


def test_the_page_has_the_seeds_and_what_a_damaged_file_does():
    text = page()
    assert f"seeds {v.FIRST_SEED} to {v.FIRST_SEED + len(v.MODELS) - 1} for hosts 0 to {len(v.MODELS) - 1}" in text
    for said in ("a file that is damaged", "other settings than registered", "is mirrored in its words", "one median for each set and pass", "up to 514"):
        assert said in text, said


def test_the_page_has_the_hosts_and_the_named_tests():
    text = page()
    for host, model in v.MODELS.items():
        assert re.search(rf"\| [0-9, ]*\b{host}\b[0-9, ]* \| [^|]* \| [^|]*{model}", text), model
    for where, cells in v.NAMED.items():
        for c in cells:
            assert re.search(rf"\| {where} \| `{c[1]}` \| `{c[2]}` \| {c[3]} \| [^|]*{c[4]}", text), c

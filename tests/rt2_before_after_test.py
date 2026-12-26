"""scripts/rt2_before_after.py: two versions of rt2 timed on the same hosts.

The runs are made here in the layout the hosts write (index.csv, order files, raw records, host-<i>.jsonl, binaries.txt, DONE), with the
registered numbers: 3 hosts and 12 repeats in two passes for the latency stage, 2 hosts and 20 repeats for echo64r.
A planted slowdown must be found and named; data that is missing, short, from another commit or not mixed must end in NO RESULT."""
import csv, io, json, math, os, random, statistics, subprocess, sys, tarfile
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
SCRIPT = os.path.join(ROOT, "scripts", "rt2_before_after.py")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
sys.path.insert(0, os.path.dirname(__file__))

COMMIT = {"before": "8c8cde509d3de4ac7f505274a06b114e4f01c8b9", "after": "1f58bf1f477089da2b80eb07c912f00220896111"}
SHA = {"before": "b" * 64, "after": "a" * 64}
PATH = {v: f"target/release-{v}/async-runtime-latency" for v in COMMIT}
DIRECT, EPOLL, PARK = '{"pin_core":3}', '{"pin_core":3,"direct_sockets":0}', '{"idle":"park","pin_core":3}'
LATENCY = {"before-direct": DIRECT, "after-direct": DIRECT, "after-direct-aa": DIRECT, "before-epoll": EPOLL, "after-epoll": EPOLL,
           "before-park": PARK, "after-park": PARK}
TPUT = {"before-spin": DIRECT, "after-spin": DIRECT, "before-park": PARK, "after-park": PARK}
TESTS = ("spawn", "wake", "timer1ms", "echo64", "t2o-steady", "t2o-burst")
PASSES = ("aws-unpinned", "aws-pinned")
POINTS = {"idle": 1000.0, "c25": .25, "c50": .5, "c75": .75, "c90": .9, "burst": .5, "ladder1": 68537.0, "ladder2": 137073.0, "ladder3": 205610.0, "ladder4": 246732.0}
HEADER = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed".split(",")


class Run:
    """One stage as plain lists, so that a test can break one thing before it is written."""
    def __init__(self, stage, effect=None, noise=0.004, seed=7, commit=COMMIT, more=None, tests=TESTS):
        """effect: {(trial, what): factor}; what is (pass, test, figure) or (point, figure), "mst1ms" for the peak. A key may end in a host number.
        more: {test: repeats} for a test with other repeats than the rest."""
        self.stage, self.rng, self.commit, self.more, self.tests = stage, random.Random(seed), commit, more or {}, tests
        self.trials, self.reps, hosts = (LATENCY, 12, 3) if stage == "latency" else (TPUT, 20, 2)
        self.effect, self.noise = effect or {}, noise
        self.hosts = [self.host(i) for i in range(hosts)]
        self.missing = set()   # archives that are not written

    def value(self, base, trial, what, i):
        f = self.effect.get((trial, what), 1) * self.effect.get((trial, what, i), 1)
        return base * f * math.exp(self.rng.gauss(0, self.noise))

    def order(self, tests):
        out = []
        for rep in range(1, max(self.reps, *self.more.values(), 0) + 1):
            block = [(t, w, rep) for t in self.trials for w in tests if rep <= self.more.get(w, self.reps)]
            self.rng.shuffle(block)
            out += block
        return out

    def line(self, t, w, rep):
        return f"{t}|{PATH[t.split('-')[0]]}|rt2|{self.settings(t)}|{w}|{rep}"

    def settings(self, t):
        return f"ARL_KNOBS={self.trials[t]}" + (";ARL_T2O_CPU=2" if self.stage == "latency" else "")

    def host(self, i):
        h = {"done": "exit=0\nexit=0 phase=phase2\n", "status": "", "index": i, "sha": "c" * 40, "seed": i + 1, "run": None if self.commit is COMMIT else f"art2-r{'rt2' if self.stage == 'latency' else 'tput'}-{len(self.tests)}-1",
             "binaries": [[PATH[v], self.commit[v], SHA[v]] for v in ("before", "after")], "orders": {}, "rows": [], "raw": {}}
        if self.stage == "tput":
            o = self.order(["echo64r"])
            h["orders"]["tput"] = [self.line(*x) for x in o]
            h["rows"] = [self.tput_row(i, *x) for x in o]
            return h
        for label in PASSES:
            o = self.order(self.tests)
            h["orders"][label] = [self.line(*x) for x in o]
            for t, w, rep in o:
                v = t.split("-")[0]
                p50, p99 = (round(self.value(b, t, (label, w, k), i)) for b, k in ((9_000_000, "p50"), (20_000_000, "p99")))
                file = f"{label}/{t}/{w}/rep{rep}.json"
                h["rows"].append(dict(zip(HEADER, ["rt2-main", label, t, "rt2", w, rep, self.settings(t), p50, p99, p99 + 9, 120_000, "cpu", self.commit[v],
                                                   "results/rt2-main/" + file, 30 if w == "timer1ms" else 10, SHA[v], 1, rep, i + 1])))
                h["raw"][file] = {"runtime": "rt2", "workload": w, "knobs": json.loads(self.trials[t]), "p50": p50, "p99": p99, "count": 120_000,
                                  **({"t2o_send_lag_p99_ns": 250} if w.startswith("t2o") else {})}
        return h

    def tput_row(self, i, t, w, rep):
        v, mst = t.split("-")[0], self.value(330_000, t, "mst1ms", i)
        cpu = {"server_cpu_ms": 80, "gen_cpu_ms": 50, "ops_per_cpu_s": 12000.0}
        points = [{"name": n, "offered": x if x >= 1 else x * mst, "achieved": x if x >= 1 else x * mst, "p50": round(self.value(9_000_000, t, (n, "p50"), i)), "p75": 1,
                   "p99": round(self.value(20_000_000, t, (n, "p99"), i)), "lost": 0, "valid": True, "wall_ms": 4520,
                   "echoes": round(4.5 * (x if x >= 1 else x * mst)), **cpu} for n, x in POINTS.items()]
        return {"kind": "tput", "runtime": "rt2", "workload": w, "trial": t, "knobs": json.loads(self.trials[t]), "mst1ms": mst, "mst_capped": False,
                "gen_limited": False, "gen_invalid": False, "dropped": 0, "points": points, "rep": rep, "commit": self.commit[v], "bin_sha256": SHA[v],
                "steps": [{"offered_rate": mst, "achieved_rate": mst, "passed": True, "blocked_ms": 0, "recv_busy": 0.4, **cpu}]}

    def each(self, change, hosts=None):
        for i, h in enumerate(self.hosts):
            if hosts is None or i in hosts:
                for r in h["rows"]:
                    change(r)
        return self

    def drop(self, gone, hosts=None):
        """Take runs out of the rows, the records and the order, as if they had never been planned."""
        for i, h in enumerate(self.hosts):
            if hosts is None or i in hosts:
                h["rows"] = [r for r in h["rows"] if not gone(r["trial"], r["workload"], int(r["rep"]))]
                for k, lines in h["orders"].items():
                    h["orders"][k] = [x for x in lines if not gone(x.split("|")[0], x.split("|")[4], int(x.split("|")[5]))]
        return self

    def fixed(self, test, figure, before, after):
        """The same whole number of nanoseconds in every run of a version, in both passes."""
        for h in self.hosts:
            for r in h["rows"]:
                if r["workload"] == test:
                    r[figure + "_ns"] = h["raw"][r["file"].split("/", 2)[2]][figure] = before if r["trial"].startswith("before") else after
        return self

    def reorder(self, key, hosts=None):
        """Another order of the runs, in the order files and in the rows. key(trial, test, repeat); equal keys stay as they are."""
        for i, h in enumerate(self.hosts):
            if hosts is None or i in hosts:
                for k in h["orders"]:
                    h["orders"][k].sort(key=lambda x: key(x.split("|")[0], x.split("|")[4], int(x.split("|")[5])))
                h["rows"].sort(key=lambda r: (PASSES.index(r["label"]) if "label" in r else 0, *key(r["trial"], r["workload"], int(r["rep"]))))
        return self

    def write(self, top):
        os.makedirs(top)
        with open(os.path.join(top, "hosts_launched"), "w") as f:
            f.write(f"{len(self.hosts)}\n")
        for i, h in enumerate(self.hosts):
            name = "phase2" if self.stage == "latency" else "phase1"
            base = "results/rt2-main/" if self.stage == "latency" else "results/throughput/"
            files = {"env.txt": f"sha={h['sha']}\nhost_index={h['index']}\n" + (f"run_id={h['run']}\n" if h["run"] else "") + "rustc 1.88.0\n6.18\n", "status.txt": h["status"] + f"exit=0 phase={name}\n"}
            if h["binaries"] is not None:
                files["binaries.txt"] = "".join("|".join(b) + "\n" for b in h["binaries"])
            for k, lines in h["orders"].items():
                files[f"order-{k}-seed{h['seed']}.txt"] = "".join(x + "\n" for x in lines)
            if self.stage == "latency":
                out = io.StringIO()
                w = csv.DictWriter(out, HEADER, lineterminator="\n")
                w.writeheader()
                w.writerows(h["rows"])
                files["index.csv"] = out.getvalue()
                files.update({k: json.dumps(d) for k, d in h["raw"].items()})
            else:
                files[f"host-{i}.jsonl"] = "".join(json.dumps(r) + "\n" for r in h["rows"])
            os.makedirs(os.path.join(top, f"host-{i}"))
            with open(os.path.join(top, f"host-{i}", "DONE"), "w") as f:
                f.write(h["done"])
            if i in self.missing:
                continue
            with tarfile.open(os.path.join(top, f"host-{i}", name + ".tgz"), "w:gz", compresslevel=1) as t:
                for k, text in files.items():
                    m = tarfile.TarInfo(base + k)
                    m.size = len(text.encode())
                    t.addfile(m, io.BytesIO(text.encode()))
        return top


def latency(**k): return Run("latency", **k)


def tput(**k): return Run("tput", **k)


@pytest.fixture(scope="session")
def plain(tmp_path_factory):
    """The two stages without a change, written once: they are only read."""
    top = tmp_path_factory.mktemp("plain")
    return latency().write(str(top / "one")), tput().write(str(top / "two"))


@pytest.fixture
def score(tmp_path, capsys, plain):
    """Score two stages in this process: (exit code, the whole output, its last line)."""
    def go(one=None, two=None, *options):
        import rt2_before_after as S
        n = len(os.listdir(tmp_path))
        dirs = [r.write(str(tmp_path / f"{n}-{k}")) if r else plain[k] for k, r in enumerate((one, two))]
        capsys.readouterr()
        code = S.main([*options, *dirs])
        out = capsys.readouterr().out
        return code, out, out.rstrip().splitlines()[-1]
    return go


def row(out, *words):
    """The one table row that starts with these cells."""
    found = [ln for ln in out.splitlines() if ln.startswith("| " + " | ".join(words) + " |")]
    assert len(found) == 1, (words, found)
    return [c.strip() for c in found[0].strip("|").split("|")]


# --- the answer that is expected: no change, and what could have been seen

def test_no_change_is_said_with_the_smallest_change_it_could_see(score):
    code, out, last = score()
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    assert "67 scored cells and 4 judged for a slowdown only, intervals corrected for 71" in out and "18 scored cells, intervals corrected for 18" in out
    head = [c.strip() for c in next(ln for ln in out.splitlines() if ln.startswith("| pass | test")).strip("|").split("|")]
    r = row(out, "aws-pinned", "echo64", "p50", "epoll")
    # never below the 2% floor: a change under it is not called one, so it cannot be seen
    assert float(r[head.index("could see")].rstrip("%")) >= 2.0
    assert r[-1] == "no change beyond noise"
    assert "could see" in last and "left open" in last


def test_every_scored_cell_has_hosts_pooled_interval_and_corrected_interval(score):
    _, out, _ = score()
    r = row(out, "aws-pinned", "spawn", "p50", "direct")
    assert all(x.count("[") == 1 for x in r[4:7]), r            # three hosts, each with its interval
    assert r[7].count("[") == 1 and r[8].startswith("[")        # pooled with its interval, and the corrected one
    lo, hi = (float(x) for x in r[7].split("[")[1].rstrip("]").split(" to "))
    clo, chi = (float(x) for x in r[8].strip("[]").split(" to "))
    assert clo <= lo <= hi <= chi


# --- a planted change is found, in the right cell and the right direction

def test_a_planted_5_percent_slowdown_is_found_and_named(score):
    code, out, last = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 1.055}))
    assert code == 0 and last.startswith("SLOWDOWN aws-pinned/echo64/p50/epoll +5."), last
    assert last.count("/epoll") == 1 and "/direct" not in last and "/park" not in last
    assert "nothing is published" in last
    assert float(row(out, "aws-pinned", "echo64", "p50", "epoll")[7].split()[0]) == pytest.approx(1.055, abs=0.005)


def test_3_percent_is_published_as_a_cost(score):
    _, _, last = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 1.03}))
    assert last.startswith("SLOWDOWN aws-pinned/echo64/p50/epoll +3.") or last.startswith("SLOWDOWN aws-pinned/echo64/p50/epoll +2."), last
    assert "published as a cost" in last and "nothing is published" not in last


@pytest.mark.parametrize("figure, within, over", [("p50", 1.045, 1.055), ("p99", 1.095, 1.105)])
def test_the_limits_of_a_latency_are_5_percent_in_the_p50_and_10_in_the_p99(score, figure, within, over):
    _, _, last = score(latency(effect={("after-park", ("aws-pinned", "wake", figure)): within}))
    assert f"SLOWDOWN aws-pinned/wake/{figure}/park" in last and "published as a cost" in last, last
    _, _, last = score(latency(effect={("after-park", ("aws-pinned", "wake", figure)): over}))
    assert f"SLOWDOWN aws-pinned/wake/{figure}/park" in last and "nothing is published" in last, last


@pytest.mark.parametrize("figure, before, after, published", [
    ("p50", 1000, 1049, True), ("p50", 1000, 1050, True), ("p50", 40, 42, True), ("p50", 20, 21, True), ("p99", 20, 22, True), ("p50", 1000, 1051, False),
    ("p99", 1000, 1099, True), ("p99", 1000, 1100, True), ("p99", 50, 55, True), ("p99", 1000, 1101, False)])
def test_exactly_the_limit_is_not_above_it(score, figure, before, after, published):
    """55 / 50 - 1 is 0.10000000000000009 as a float, and times of a few dozen nanoseconds land on the limit often."""
    _, _, last = score(latency().fixed("wake", figure, before, after))
    assert last.startswith("SLOWDOWN ") and ("published as a cost" if published else "nothing is published") in last, last


@pytest.mark.parametrize("after, published", [(95_100, True), (95_000, True), (94_900, False)])
def test_exactly_the_limit_of_the_peak_is_not_above_it(score, after, published):
    r = tput()
    for h in r.hosts:
        for x in h["rows"]:
            x["mst1ms"] = x["steps"][0]["offered_rate"] = after if x["trial"] == "after-park" else 100_000
    _, _, last = score(two=r)
    assert last.startswith("SLOWDOWN echo64r/peak/mst1ms/park") and ("published as a cost" if published else "nothing is published") in last, last


@pytest.mark.parametrize("before, after, slower", [(1000, 1019, False), (1000, 1020, False), (50, 51, False), (1000, 1021, True)])
def test_exactly_2_percent_is_not_over_2_percent(score, before, after, slower):
    _, _, last = score(latency().fixed("echo64", "p50", before, after))
    assert last.startswith("SLOWDOWN ") == slower, last


@pytest.mark.parametrize("copy, void", [(1049, False), (1050, False), (1051, True)])
def test_a_second_copy_exactly_5_percent_apart_is_not_over_5_percent(score, copy, void):
    r = latency().fixed("echo64", "p50", 1000, 1000)
    for h in r.hosts:
        for x in h["rows"]:
            if (x["trial"], x["workload"]) == ("after-direct-aa", "echo64"):
                x["p50_ns"] = h["raw"][x["file"].split("/", 2)[2]]["p50"] = copy
    _, _, last = score(r)
    assert last.startswith("NO RESULT for 2 of 85 scored cells: ") == void, last


def test_the_limit_of_the_peak_is_5_percent(score):
    _, _, last = score(two=tput(effect={("after-park", "mst1ms"): 0.955}))
    assert last.startswith("SLOWDOWN echo64r/peak/mst1ms/park +4.") and "published as a cost" in last, last
    _, _, last = score(two=tput(effect={("after-park", "mst1ms"): 0.945}))
    assert last.startswith("SLOWDOWN echo64r/peak/mst1ms/park +5.") and "nothing is published" in last, last


def test_a_lower_peak_is_a_slowdown_and_a_higher_one_is_not(score):
    _, _, last = score(two=tput(effect={("after-park", "mst1ms"): 0.97}))
    assert last.startswith("SLOWDOWN echo64r/peak/mst1ms/park +3.") or last.startswith("SLOWDOWN echo64r/peak/mst1ms/park +2."), last
    code, out, last = score(two=tput(effect={("after-park", "mst1ms"): 1.06}))
    assert code == 0 and last.startswith("NO SLOWDOWN"), last
    assert row(out, "echo64r", "peak", "mst1ms", "park")[-1].startswith("faster")


def test_a_faster_version_is_a_difference_and_not_a_slowdown(score):
    code, out, last = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 0.94}))
    assert code == 0 and last.startswith("NO SLOWDOWN"), last
    assert row(out, "aws-pinned", "echo64", "p50", "epoll")[-1].startswith("faster")
    assert "faster: aws-pinned/echo64/p50/epoll" in out


# --- nothing under the thresholds is called a change

def test_a_certain_change_under_2_percent_is_not_called_a_change(score):
    code, out, last = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 1.015}, noise=0.001))
    r = row(out, "aws-pinned", "echo64", "p50", "epoll")
    assert float(r[8].strip("[]").split(" to ")[0]) > 1.0        # the interval alone would say slower
    assert r[-1] == "no change by the rule: under 2%" and code == 0 and last.startswith("NO SLOWDOWN"), last


def test_a_host_that_points_the_other_way_stops_the_claim_and_x_is_what_was_left_open(score):
    what = ("aws-pinned", "echo64", "p50")
    e = {("after-epoll", what, 0): 1.2, ("after-epoll", what, 1): 1.2, ("after-epoll", what, 2): 0.98}
    _, out, last = score(latency(effect=e))
    r = row(out, *what, "epoll")
    assert r[-1] == "no change by the rule: hosts disagree" and last.startswith("NO SLOWDOWN"), last
    # "could see" is about 2% here: a sentence with that figure would be false
    could_see, left_open = (float(x.rstrip("%")) for x in r[10:12])
    assert could_see < 3 and 20 < left_open < 21
    assert f"- aws-pinned/echo64 p50 (direct, epoll, park): no slowdown larger than {left_open:.1f}% was found" in out.splitlines()


def test_a_wide_interval_is_no_change_and_says_how_little_it_saw(score):
    r = latency()
    rng = random.Random(3)
    for h in r.hosts:
        for x in h["rows"]:
            if (x["label"], x["workload"]) == ("aws-pinned", "wake"):
                x["p50_ns"] = round(9_000_000 * math.exp(rng.gauss(0, 0.3)) * (1.03 if x["trial"] == "after-park" else 1))
                h["raw"][x["file"].split("/", 2)[2]]["p50"] = x["p50_ns"]
    # the twin of the direct pair is as noisy and would void that cell; it is not what is asked here
    _, out, _ = score(r)
    c = row(out, "aws-pinned", "wake", "p50", "park")
    assert c[-1] == "no change beyond noise" and float(c[10].rstrip("%")) > 15, c


def test_a_difference_no_larger_than_the_twins_is_not_a_slowdown(score):
    what = ("aws-pinned", "echo64", "p50")
    _, out, last = score(latency(effect={("after-direct", what): 1.03, ("after-direct-aa", what): 1.03 * 1.04}))
    assert row(out, *what, "direct")[-1] == "no change by the rule: not above the A/A difference" and last.startswith("NO SLOWDOWN"), last


def test_a_twin_over_5_percent_leaves_the_cell_without_a_result(score):
    what = ("aws-pinned", "echo64", "p50")
    code, out, last = score(latency(effect={("after-direct-aa", what): 0.93}))
    assert row(out, *what, "direct")[-1].startswith("NO RESULT: the twin differs by")
    assert code == 1 and last.startswith("NO RESULT for 1 of 85 scored cells: aws-pinned/echo64/p50/direct"), last
    assert "no slowdown in the other 84" in last and "larger than" not in out


@pytest.mark.parametrize("copy, void", [(1.045, False), (1.055, True), (1 / 1.045, False), (1 / 1.055, True)])
def test_the_limit_of_the_second_copy_is_5_percent(score, copy, void):
    what = ("aws-pinned", "echo64", "p50")
    code, out, _ = score(latency(effect={("after-direct-aa", what): copy}, noise=0.001))
    assert row(out, *what, "direct")[-1].startswith("NO RESULT: the twin differs by") == void and code == void


def test_x_is_the_end_of_the_corrected_interval_and_not_of_the_95_percent_one(score):
    _, out, _ = score(None, tput(noise=0.04))
    for pair in ("spin", "park"):
        r = row(out, "echo64r", "peak", "mst1ms", pair)                       # a rate has no step, so X is the end of the interval itself
        low = lambda cell: float(cell.split("[")[1].split(" to ")[0])
        plain, corrected, x = 100 * (1 - low(r[6])), 100 * (1 - low(r[7])), float(r[10].rstrip("%"))
        assert corrected > plain + 0.3, r                                     # else the two cannot be told apart
        assert corrected - 0.051 <= x <= corrected + 0.151, r                 # printed to 0.1%, and rounded up


# --- latencies are kept in whole nanoseconds, so a cell of a few ns cannot say 0.0%

@pytest.mark.parametrize("figure, before, after, could_see, left_open, words", [
    ("p50", 43, 43, "2.3%", "2.4%", "no change beyond noise"),                # one ns is 2.33%
    ("p99", 57, 57, "3.5%", "1.8%", "no change beyond noise"),                # one ns is 1.75%, under the 2%: the first that counts is two
    ("p99", 57, 58, "3.5%", "3.6%", "no change by the rule: under 2%"),
    ("p50", 43, 44, "2.3%", "4.8%", "SLOWDOWN +2.3%"),
    ("p99", 57, 59, "3.5%", "5.4%", "SLOWDOWN +3.5%")])
def test_a_cell_of_a_few_nanoseconds_says_what_its_step_hides(score, figure, before, after, could_see, left_open, words):
    _, out, last = score(latency().fixed("spawn", figure, before, after))
    r = row(out, "aws-pinned", "spawn", figure, "epoll")
    assert r[10:] == [could_see, left_open, words]
    if "SLOWDOWN" not in words:
        assert f"- aws-pinned/spawn {figure} (direct, epoll, park): no slowdown larger than {left_open} was found" in out.splitlines()


def test_the_step_of_a_recorded_time():
    import rt2_before_after as S
    # exact up to 2047 ns, then in steps of 2, 4, 8 ns and so on (a histogram of three figures)
    assert [round(ns * math.expm1(S.step(ns)), 6) for ns in (43, 2047, 2048, 4095, 4096, 9_000_000)] == [1, 1, 2, 2, 4, 8192]


# --- cells without a verdict

@pytest.mark.parametrize("point", ["c25", "c50", "c75", "c90", "burst", "ladder4"])
def test_a_point_without_a_verdict_is_printed_and_changes_nothing(score, point):
    code, out, last = score(two=tput(effect={("after-spin", (point, "p50")): 1.4, ("after-spin", (point, "p99")): 1.4}))
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    r = row(out, "echo64r", point, "p50", "spin")
    assert r[-1].startswith("no verdict") and float(r[6].split()[0]) == pytest.approx(1.4, abs=0.02)


def test_parked_steady_p99_counts_in_the_quiet_pass_only(score):
    code, out, last = score(latency(effect={("after-park", ("aws-unpinned", "t2o-steady", "p99")): 1.5}))
    assert code == 0 and last.startswith("NO SLOWDOWN"), last
    assert row(out, "aws-unpinned", "t2o-steady", "p99", "park")[-1].startswith("no verdict")
    _, _, last = score(latency(effect={("after-park", ("aws-pinned", "t2o-steady", "p99")): 1.5}))
    assert last.startswith("SLOWDOWN aws-pinned/t2o-steady/p99/park"), last


@pytest.mark.parametrize("pair", ["direct", "epoll"])
@pytest.mark.parametrize("figure", ["p50", "p99"])
def test_spinning_wake_in_the_ordinary_pass_counts_as_a_slowdown_and_as_nothing_else(score, pair, figure):
    cell = lambda f, label="aws-unpinned": {(t, (label, "wake", figure)): f for t in (f"after-{pair}", f"after-{pair}-aa")}   # the twin is the new version too
    for label in PASSES:
        code, out, last = score(latency(effect=cell(1.5, label)))
        assert code == 0 and last.startswith(f"SLOWDOWN {label}/wake/{figure}/{pair} +") and "nothing is published" in last, last
        assert row(out, label, "wake", figure, pair)[-1].startswith("SLOWDOWN +")
    _, _, last = score(latency(effect=cell(1.04)))
    assert last.startswith(f"SLOWDOWN aws-unpinned/wake/{figure}/{pair} +") and "published as a cost" in last, last
    assert last.count(f"wake/{figure}/{pair}") == 1                          # it was judged, so it is not in the other list
    # faster, or no change: not judged, with its figure
    code, out, last = score(latency(effect=cell(0.7)))
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells") and "\nfaster" not in out, last
    r = row(out, "aws-unpinned", "wake", figure, pair)
    assert r[-1].startswith("not judged: ") and float(r[7].split()[0]) == pytest.approx(0.7, abs=0.01)
    assert f"aws-unpinned/wake/{figure}/{pair} {r[7].split()[0]} {r[8]}" in last


@pytest.mark.parametrize("pair", ["direct", "epoll"])
@pytest.mark.parametrize("figure", ["p50", "p99"])
def test_a_cell_that_counts_one_way_needs_the_hosts_to_agree_and_says_so(score, pair, figure):
    what = ("aws-unpinned", "wake", figure)
    e = {(t, what, i): f for t in (f"after-{pair}", f"after-{pair}-aa") for i, f in enumerate((1.4, 1.4, 0.98))}   # the twin is the new version too
    code, out, last = score(latency(effect=e))
    r = row(out, *what, pair)
    assert float(r[8].strip("[]").split(" to ")[0]) > 1.02                    # its interval is narrow, and far from 1
    assert r[-1].startswith("not judged: ") and r[-1].endswith("; here: hosts disagree"), r
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    assert f"{'/'.join(what)}/{pair} {r[7].split()[0]} {r[8]} (hosts disagree)" in last
    assert last.count("hosts disagree") == 1
    assert sum("(hosts disagree)" in x for x in sentences(out)) == 1


def test_a_faster_cell_that_counts_one_way_has_no_reason_to_give(score):
    what = ("aws-unpinned", "wake", "p50")
    _, out, last = score(latency(effect={("after-epoll", what): 0.7}))
    r = row(out, *what, "epoll")
    assert "here:" not in out and f"{'/'.join(what)}/epoll {r[7].split()[0]} {r[8]}, " in last, last


def test_a_cell_that_never_has_a_verdict_has_no_reason_to_give(score):
    what = ("aws-unpinned", "t2o-steady", "p99")
    _, out, last = score(latency(effect={("after-park", what): 1.012}, noise=0.001))
    r = row(out, *what, "park")
    assert float(r[8].strip("[]").split(" to ")[0]) > 1.005                   # outside the noise, and under 2%
    assert r[-1] == "no verdict: the spread between runs is about as large as the figure"
    assert "(under 2%)" not in out and f"{'/'.join(what)}/park {r[7].split()[0]} {r[8]}" in last, last


def test_the_reason_for_not_judging_is_given_by_figure_and_by_pair(score):
    _, out, _ = score()
    why = {(f, p): row(out, "aws-unpinned", "wake", f, p)[-1] for f in ("p50", "p99") for p in ("direct", "epoll")}
    assert len(set(why.values())) == 4 and "the limits here" not in out
    assert all("second copy" in why[f, "epoll"] and "not measured" in why[f, "epoll"] for f in ("p50", "p99"))


def test_the_intervals_are_corrected_for_the_cells_that_count_one_way_too(score, monkeypatch):
    import rt2_before_after as S
    seen, judge = [], S.judge
    monkeypatch.setattr(S, "judge", lambda c, n: seen.append(n) or judge(c, n))
    score()
    assert seen == [71] * 72 + [18] * 42


def test_parked_wake_counts_in_the_ordinary_pass_too(score):
    _, _, last = score(latency(effect={("after-park", ("aws-unpinned", "wake", "p50")): 1.5}))
    assert last.startswith("SLOWDOWN aws-unpinned/wake/p50/park"), last


def test_the_second_copy_of_spinning_wake_in_the_ordinary_pass_voids_nothing(score):
    what = ("aws-unpinned", "wake", "p99")
    code, _, last = score(latency(effect={("after-direct-aa", what): 0.9}))
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    # a slowdown larger than the difference of the copies counts, also when they are over 5% apart; a smaller one does not
    _, _, last = score(latency(effect={("after-direct", what): 1.5, ("after-direct-aa", what): 1.35}))
    assert last.startswith("SLOWDOWN aws-unpinned/wake/p99/direct"), last
    _, _, last = score(latency(effect={("after-direct", what): 1.05, ("after-direct-aa", what): 1.2}))
    assert last.startswith("NO SLOWDOWN"), last


NOT_JUDGED = ("aws-unpinned/wake/p50/direct", "aws-unpinned/wake/p50/epoll", "aws-unpinned/wake/p99/direct", "aws-unpinned/wake/p99/epoll",
              "aws-unpinned/t2o-steady/p99/park")


def not_judged(out):
    """The end of a last line: every cell that was not judged, with its figure and its corrected interval as the table has them."""
    rows = [row(out, *c.split("/")) for c in NOT_JUDGED]
    return "; not judged, too noisy: " + ", ".join(f"{c} {r[7].split()[0]} {r[8]}" for c, r in zip(NOT_JUDGED, rows))


def test_no_slowdown_is_never_said_without_the_figures_that_were_not_judged(score):
    code, out, last = score()
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells") and last.endswith(not_judged(out)), last
    # "no slowdown in the other 84" is the same claim, and so is a cost beside which nothing else is named
    code, out, last = score(latency(effect={("after-direct-aa", ("aws-pinned", "echo64", "p50")): 0.93}))
    assert code == 1 and last.endswith("no slowdown in the other 84" + not_judged(out)), last
    code, out, last = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 1.03}))
    assert code == 0 and last.endswith("published as a cost of the fixes" + not_judged(out)), last


# --- the sentences that may be published

def sentences(out):
    return [ln for ln in out.splitlines() if "no slowdown larger than" in ln]


def test_there_is_one_sentence_for_each_test_and_figure_with_its_worst_left_open(score):
    _, out, _ = score(latency(effect={("after-epoll", ("aws-pinned", "echo64", "p50")): 1.015}))
    assert len(sentences(out)) == 24 + 1 + 8
    worst = max(float(row(out, "aws-pinned", "echo64", "p50", p)[11].rstrip("%")) for p in ("direct", "epoll", "park"))
    assert worst > 1.4 and f"- aws-pinned/echo64 p50 (direct, epoll, park): no slowdown larger than {worst:.1f}% was found" in sentences(out)
    # it speaks of the cells that were scored, and names the others with their figures
    line = next(x for x in sentences(out) if x.startswith("- aws-unpinned/wake p50 (park): "))
    assert "; not judged, too noisy: aws-unpinned/wake/p50/direct " in line and "aws-unpinned/wake/p50/epoll " in line


def test_a_test_with_a_slowdown_has_no_such_sentence(score):
    for label, pair in (("aws-pinned", "park"), ("aws-unpinned", "epoll")):   # the second one counts as a slowdown only
        _, out, last = score(latency(effect={(f"after-{pair}", (label, "wake", "p50")): 1.04}))
        assert "published as a cost" in last and len(sentences(out)) == 32
        assert not any(x.startswith(f"- {label}/wake p50") for x in sentences(out))
        assert f"- {label}/wake p50: SLOWDOWN {label}/wake/p50/{pair} +" in out


def test_no_sentence_when_nothing_may_be_published(score):
    _, out, last = score(latency(effect={("after-park", ("aws-pinned", "wake", "p50")): 1.08}))
    assert "nothing is published" in last and sentences(out) == []
    _, out, _ = score(None, None, "--rehearsal")
    assert sentences(out) == []


def test_a_rehearsal_names_the_cells_that_were_not_judged_only_with_the_stage_that_has_them(score):
    _, out, last = score(None, None, "--rehearsal")
    assert "NO SLOWDOWN" in last and last.endswith(not_judged(out)), last
    import rt2_before_after as S
    c = S.Cell("echo64r/idle", "p50", "spin", [[0.0] * 20] * 2)
    line = S.last_line([(c, S.judge(c, 18))], [])[0]
    assert line.startswith("NO SLOWDOWN in 1 ") and "not judged" not in line, line


def test_late_ticks_leave_the_trials_cells_without_a_result(score):
    r = latency()
    for h in r.hosts[:1]:
        for k, d in h["raw"].items():
            if k.startswith("aws-pinned/after-epoll/t2o-burst/"):
                d["t2o_send_lag_p99_ns"] = 10_001
    code, out, last = score(r)
    assert code == 1 and last.startswith("NO RESULT for 2 of 85 scored cells"), last
    assert "ticks sent late" in row(out, "aws-pinned", "t2o-burst", "p50", "epoll")[-1]
    r = latency()                                                            # the second copy alone: its cell cannot be compared with it
    for k, d in r.hosts[1]["raw"].items():
        if k.startswith("aws-pinned/after-direct-aa/t2o-burst/"):
            d["t2o_send_lag_p99_ns"] = 10_001
    code, out, last = score(r)
    assert code == 1 and last.startswith("NO RESULT for 2 of 85 scored cells"), last
    assert row(out, "aws-pinned", "t2o-burst", "p99", "direct")[-1].startswith("NO RESULT: after-direct-aa: ")


def test_an_invalid_point_and_a_bound_leave_the_cell_without_a_result(score):
    r = tput()
    r.hosts[1]["rows"][5]["gen_limited"] = True
    bad = r.hosts[0]["rows"][3]
    next(p for p in bad["points"] if p["name"] == "ladder2")["valid"] = False
    code, out, last = score(two=r)
    assert code == 1 and last.startswith("NO RESULT for 3 of 85 scored cells"), last
    assert "invalid" in row(out, "echo64r", "ladder2", "p50", bad["trial"].split("-")[1])[-1]


def point_of(r, host, trial, name):
    """The point in the first run of a trial on a host."""
    rec = next(x for x in r.hosts[host]["rows"] if x["trial"] == trial)
    return rec, next(p for p in rec["points"] if p["name"] == name)


@pytest.mark.parametrize("figure", ["p50", "p99"])
def test_a_server_that_could_not_keep_up_leaves_the_cell_without_a_result(score, figure):
    r = tput()
    point_of(r, 0, "after-park", "ladder3")[1][figure] = 2 ** 64 - 1
    code, out, last = score(two=r)
    assert code == 1 and last.startswith(f"NO RESULT for 1 of 85 scored cells: echo64r/ladder3/{figure}/park"), last
    assert "after-park could not keep up" in row(out, "echo64r", "ladder3", figure, "park")[-1]


@pytest.mark.parametrize("why", ["mst_capped", "gen_limited", "zero"])
def test_a_peak_that_is_not_known_leaves_only_its_own_cell_without_a_result(score, why):
    r = tput()
    rec, _ = point_of(r, 1, "before-spin", "idle")
    rec.update({"mst1ms": 0} if why == "zero" else {why: True})
    code, _, last = score(two=r)
    assert code == 1 and last.startswith("NO RESULT for 1 of 85 scored cells: echo64r/peak/mst1ms/spin;"), last


def test_requests_that_were_never_echoed_leave_the_cell_without_a_result(score):
    r = tput()
    point_of(r, 0, "after-spin", "ladder1")[1]["lost"] = 1
    code, out, last = score(two=r)
    assert code == 1 and last.startswith("NO RESULT for 2 of 85 scored cells"), last
    assert "lost" in row(out, "echo64r", "ladder1", "p99", "spin")[-1]


def test_a_late_send_that_was_the_servers_doing_is_a_valid_point(score):
    r = tput()                                                               # rule A18
    _, p = point_of(r, 0, "after-spin", "ladder2")
    p.update(valid=False, lag_p99=60_000, blocked_ms=100, recv_busy=0.4, server_cpu_ms=4500, achieved=0.9 * p["offered"])
    code, _, last = score(two=r)
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    p.update(valid=False, recv_busy=0.9)                                     # here the generator was busy
    code, _, last = score(two=r)
    assert code == 1 and last.startswith("NO RESULT for 2 of 85 scored cells"), last


def test_a_point_short_of_its_rate_counts_and_is_named(score):
    late = {"valid": False, "lag_p99": 60_000, "blocked_ms": 100, "recv_busy": 0.4, "server_cpu_ms": 4500}
    r = tput()
    for rec in (x for h in r.hosts for x in h["rows"]):
        p = next(p for p in rec["points"] if p["name"] == "ladder3")
        if rec["trial"] == "after-park":
            p.update(late, achieved=0.6 * p["offered"])                      # by rule A18 the server's doing
        elif rec["trial"] == "before-park" and rec["rep"] == 1:
            p.update(achieved=0.98 * p["offered"])                           # the generator was on time
        elif rec["trial"] == "before-spin":
            p.update(achieved=0.99 * p["offered"])                           # the limit itself is not short
    plain, (code, out, last) = score(), score(two=r)
    said = "; short of its rate and counted: 2 of 40 runs of before-park, 40 of 40 runs of after-park"
    for figure in ("p50", "p99"):
        cells = row(out, "echo64r", "ladder3", figure, "park")
        assert cells[-1].endswith(said) and cells[:-1] == row(plain[1], "echo64r", "ladder3", figure, "park")[:-1], cells
        assert cells[-1][:-len(said)] == row(plain[1], "echo64r", "ladder3", figure, "park")[-1]
    quoted = [x for x in sentences(out) if "short of its rate" in x]          # the sentences that get quoted say it too
    assert [x.split(" (")[0] for x in quoted] == ["- echo64r/ladder3 p50", "- echo64r/ladder3 p99"] and all(x.endswith("was found" + said) for x in quoted)
    assert [x.removesuffix(said) for x in sentences(out)] == sentences(plain[1])
    assert out.count("short of its rate") == 4 and "short of its rate" not in plain[1]
    assert (code, last) == (plain[0], plain[2])


def test_a_slowdown_that_is_published_names_the_runs_short_of_their_rate(score):
    r = tput(effect={("after-park", ("ladder3", "p50")): 1.03}, noise=0.001)
    r.each(lambda x: [p.update(achieved=0.98 * p["offered"]) for p in x["points"] if p["name"] == "ladder3" and x["trial"] == "after-park"])
    _, out, _ = score(two=r)
    x, = (x for x in out.splitlines() if x.startswith("- echo64r/ladder3 p50: SLOWDOWN"))
    assert x.endswith("; short of its rate and counted: 40 of 40 runs of after-park"), x


def test_a_point_that_does_not_count_is_not_called_counted(score):
    r = tput().each(lambda x: [p.update(achieved=0.5 * p["offered"]) for p in x["points"] if p["name"] in ("c90", "burst", "ladder4")])
    point_of(r, 0, "after-spin", "ladder1")[1].update(achieved=100.0, lost=1)
    _, out, _ = score(two=r)
    assert "1 requests were lost" in row(out, "echo64r", "ladder1", "p50", "spin")[-1] and "short of its rate" not in out


def test_a_slowdown_beside_a_cell_without_a_result(score):
    gone, slow = ("after-direct-aa", ("aws-pinned", "echo64", "p50")), ("after-epoll", ("aws-pinned", "spawn", "p50"))
    code, _, last = score(latency(effect={gone: 0.93, slow: 1.07}))          # over the limit: that is decided
    assert code == 0 and last.startswith("SLOWDOWN aws-pinned/spawn/p50/epoll") and last.endswith("nothing is published; no result for aws-pinned/echo64/p50/direct"), last
    code, out, last = score(latency(effect={gone: 0.93, slow: 1.03}))        # under it: the other cell can hide more
    assert code == 1 and last.startswith("NO RESULT for 1 of 85 scored cells: aws-pinned/echo64/p50/direct; SLOWDOWN aws-pinned/spawn/p50/epoll +"), last
    assert last.endswith("nothing is published") and "published as a cost" not in out and sentences(out) == []


# --- NO RESULT: the data

def no_result(got, *words):
    code, out, last = got
    assert code == 1 and last.startswith("NO RESULT: "), last
    assert all(w in out for w in words), out[-1500:]
    assert "SLOWDOWN" not in last and "| pooled" not in out       # no table that could be quoted


def change(trial, **new):
    def go(r):
        if r["trial"] == trial:
            r.update(new)
    return go


def test_a_missing_version(score):
    no_result(score(latency().drop(lambda t, w, rep: t == "after-park", hosts=[1])), "host-1", "no run of after-park")
    no_result(score(two=tput().drop(lambda t, w, rep: t == "before-spin")), "no run of before-spin")


def test_short_data(score):
    no_result(score(latency().drop(lambda t, w, rep: (t, w, rep) == ("before-epoll", "wake", 12), hosts=[0])), "1 of 504 runs missing")
    no_result(score(latency().drop(lambda t, w, rep: rep == 12)), "42 of 504 runs missing")
    no_result(score(two=tput().drop(lambda t, w, rep: rep > 10)), "40 of 80 runs missing")
    no_result(score(latency().each(lambda r: r["workload"] == "echo64" and r.update(measure_s=3))), "measured for 3 s, not 10")
    few = latency()
    for r in few.hosts[0]["rows"][:1]:
        r["count"] = few.hosts[0]["raw"][r["file"].split("/", 2)[2]]["count"] = 500
    no_result(score(few), "500 samples")


@pytest.mark.parametrize("new, words", [({"wall_ms": 3999}, "ladder1 was measured for 3999 ms, under 4000"), ({"wall_ms": None}, "ladder1 was measured for None ms"),
                                        ({"echoes": 999}, "ladder1 has 999 echoes, under 1000"), ({"echoes": None}, "ladder1 has None echoes")])
def test_a_short_point_of_the_throughput_stage(score, new, words):
    r = tput()
    point_of(r, 1, "before-park", "ladder1")[1].update(new)
    no_result(score(two=r), "host-1", "before-park", words)


def test_a_missing_host_and_a_missing_stage(score, tmp_path, capsys):
    r = latency()
    r.hosts.pop()
    no_result(score(r), "2 hosts, not 3")
    r = tput()
    r.missing = {1}
    no_result(score(two=r), "host-1", "phase1.tgz")
    import rt2_before_after as S
    code = S.main([tput().write(str(tmp_path / "x")), str(tmp_path / "not there")])
    assert code == 1 and capsys.readouterr().out.rstrip().splitlines()[-1].startswith("NO RESULT: ")


def test_a_record_from_the_wrong_commit(score):
    no_result(score(latency().each(change("before-epoll", commit=COMMIT["after"]), hosts=[2])), "host-2", "before-epoll", "commit")
    no_result(score(latency().each(change("after-epoll", bin_sha256=SHA["before"]))), "after-epoll", "binary")
    no_result(score(two=tput().each(change("after-spin", commit="d" * 40))), "after-spin", "commit")
    no_result(score(two=tput().each(lambda r: r.pop("commit"))), "commit")


def test_the_binaries_of_a_host(score):
    r = latency()
    r.hosts[0]["binaries"][0][1] = "d" * 40
    no_result(score(r), "binaries.txt")
    r = latency()
    r.hosts[0]["binaries"][1][2] = SHA["before"]
    r.each(lambda x: x.update(bin_sha256=SHA["before"]), hosts=[0])
    no_result(score(r), "the same binary")
    r = tput()
    r.hosts[1]["binaries"] = None
    no_result(score(two=r), "binaries.txt")


def test_versions_that_were_not_mixed(score):
    first = lambda t, w, rep: (rep, t.startswith("after"))
    no_result(score(latency().reorder(first, hosts=[1])), "host-1", "not mixed", "before ran first in 100%")
    no_result(score(two=tput().reorder(first)), "not mixed")
    no_result(score(latency().reorder(lambda t, w, rep: (t.startswith("after"), rep))), "not run as blocks")


@pytest.mark.parametrize("first, good", [(0.18, False), (0.22, True), (0.78, True), (0.82, False)])
@pytest.mark.parametrize("stage", ["latency", "tput"])
def test_before_has_to_come_first_in_20_to_80_percent_of_the_pairs(score, stage, first, good):
    names, tests = (("direct", "epoll", "park"), TESTS) if stage == "latency" else (("spin", "park"), ("echo64r",))
    r = latency() if stage == "latency" else tput()
    pairs = len(names) * len(tests) * r.reps

    def key(t, w, rep):
        version, pair = t.split("-")[:2]
        n = (rep - 1) * len(names) * len(tests) + tests.index(w) * len(names) + names.index(pair)   # the number of the pair on its host
        return rep, n, (version == "after") == (n < round(first * pairs))
    r.reorder(key)
    got = score(r) if stage == "latency" else score(two=r)
    if good:
        assert got[0] == 0 and got[2].startswith("NO SLOWDOWN"), got[2]
    else:
        no_result(got, "not mixed", f"before ran first in {first:.0%}")


def test_rows_in_another_order_than_the_order_file(score):
    r = latency()
    rows = r.hosts[0]["rows"]
    rows[0], rows[1] = rows[1], rows[0]
    no_result(score(r), "another order")


def test_a_repeat_that_counts_twice(score):
    r = tput()
    r.hosts[0]["rows"].append(dict(r.hosts[0]["rows"][-1]))
    no_result(score(two=r), "more than once")


def test_a_host_that_failed(score):
    r = latency()
    r.hosts[1]["done"] = "exit=5\n"
    no_result(score(r), "host-1", "exit=5")
    r = tput()
    r.hosts[0]["done"] += "FAILED after-spin/echo64r/rep3\n"
    no_result(score(two=r), "FAILED after-spin/echo64r/rep3")


def test_text_from_the_records_reaches_the_terminal_as_plain_letters(score):
    escape = "\x1b[2J\u202eok\u00e9\nNO SLOWDOWN"
    for key in ("commit", "trial", "workload"):
        r = latency()
        r.hosts[0]["rows"][0][key] = escape
        code, out, _ = score(r)
        assert code == 1 and all(c == "\n" or " " <= c <= "~" for c in out) and "\nNO SLOWDOWN" not in out and "\\x1b[2J" in out, ascii(out)
    r = tput()
    r.hosts[0]["rows"][0]["trial"] = escape
    code, out, _ = score(two=r)
    assert code == 1 and all(c == "\n" or " " <= c <= "~" for c in out) and "[2J" in out, ascii(out)


@pytest.mark.parametrize("change, words", [
    (lambda r: r.update(steps=[]), "a search with no steps"),
    (lambda r: r.update(mst1ms=1e30), "its peak is not the rate of a step that passed"),
    (lambda r: r["steps"][0].update(passed=False), "its peak is not the rate of a step that passed")])
def test_a_peak_that_its_search_does_not_hold(score, change, words):
    r = tput()
    change(next(x for x in r.hosts[1]["rows"] if x["trial"] == "after-spin"))
    no_result(score(two=r), "throughput host-1: after-spin: " + words)


def test_hosts_that_are_mixed_up(score):
    r = latency()
    r.hosts[2]["index"] = 1
    no_result(score(r), "host-2", "host_index")
    r = latency()
    r.hosts[2]["seed"] = 1
    no_result(score(r), "host-2", "seed")
    r = latency()
    r.hosts[2]["sha"] = "e" * 40
    no_result(score(r), "different checkouts")


def test_other_settings_than_registered(score):
    r = latency()
    r.each(change("after-park", settings=f"ARL_KNOBS={DIRECT};ARL_T2O_CPU=2"))
    no_result(score(r), "after-park", "settings")
    no_result(score(two=tput().each(change("after-park", knobs=json.loads(DIRECT)))), "after-park", "settings")


@pytest.mark.parametrize("make, key", [(latency, "aws-pinned"), (tput, "tput")])
@pytest.mark.parametrize("old, new, words", [(PATH["after"], PATH["before"], "names another binary"), ('"idle":"park",', "", "the order file has other settings")])
def test_an_order_file_with_another_binary_or_other_settings(score, make, key, old, new, words):
    r = make()
    lines = r.hosts[1]["orders"][key]
    n = next(i for i, x in enumerate(lines) if x.startswith("after-park|"))
    lines[n] = lines[n].replace(old, new)
    no_result(score(r) if make is latency else score(two=r), "host-1", "after-park", words)


def test_a_raw_record_with_other_settings(score):
    r = latency()
    r.hosts[0]["raw"]["aws-pinned/after-park/wake/rep3.json"]["knobs"] = json.loads(DIRECT)
    no_result(score(r), "after-park/wake", "raw record")


def test_a_raw_record_that_disagrees_with_its_row(score):
    r = latency()
    r.hosts[0]["raw"]["aws-pinned/after-epoll/wake/rep3.json"]["p50"] += 1
    no_result(score(r), "raw record")
    r = latency()
    del r.hosts[0]["raw"]["aws-pinned/after-epoll/wake/rep3.json"]
    no_result(score(r), "raw record")


def test_different_loads_at_a_common_rate(score):
    r = tput()
    r.each(lambda x: x["trial"] == "after-spin" and x["points"][6].update(offered=60000.0))
    no_result(score(two=r), "ladder1", "not the same rate")


def test_a_missing_point(score):
    no_result(score(two=tput().each(lambda x: x["points"].pop(0), hosts=[0])), "no point idle")


def test_a_damaged_archive(score, tmp_path, capsys):
    import rt2_before_after as S
    a, b = latency().write(str(tmp_path / "a")), tput().write(str(tmp_path / "b"))
    f = os.path.join(a, "host-1", "phase2.tgz")
    data = open(f, "rb").read()
    with open(f, "wb") as out:
        out.write(data[:-200])
    assert S.main([a, b]) == 1
    last = capsys.readouterr().out.rstrip().splitlines()[-1]
    assert last.startswith("NO RESULT: ") and "phase2.tgz" in last


# --- trial runs, exit codes, the arithmetic

def test_a_rehearsal_is_never_a_result(score):
    r = latency()
    r.drop(lambda t, w, rep: rep > 3).each(lambda x: x.update(measure_s=1))
    r.hosts = r.hosts[:1]
    two = tput().drop(lambda t, w, rep: rep > 3)
    no_result(score(r, two))
    code, out, last = score(r, two, "--rehearsal")
    assert code == 1 and last.startswith("NO RESULT: rehearsal"), last
    assert row(out, "aws-pinned", "spawn", "p50", "direct")
    # it does not switch off the checks that are not about size
    code, _, last = score(r.each(change("after-epoll", commit=COMMIT["before"])), two, "--rehearsal")
    assert code == 1 and "commit" in last


def test_exit_codes_from_the_command_line(tmp_path):
    a, b = latency().write(str(tmp_path / "a")), tput().write(str(tmp_path / "b"))
    go = lambda *x: subprocess.run([sys.executable, SCRIPT, *x], capture_output=True, text=True)
    good, swapped, usage = go(a, b), go(b, a), go(a)
    assert good.returncode == 0 and good.stdout.rstrip().splitlines()[-1].startswith("NO SLOWDOWN"), good.stderr
    assert swapped.returncode == 1 and swapped.stdout.rstrip().splitlines()[-1].startswith("NO RESULT: ")
    assert usage.returncode == 2


def test_the_exact_interval_is_the_one_that_resampling_gives():
    import rt2_before_after as S
    rng = random.Random(11)
    groups = [[rng.gauss(m, 1) for _ in range(12)] for m in (0, 0.3, -0.2)]
    meds = sorted(statistics.median([x for g in groups for x in rng.choices(g, k=len(g))]) for _ in range(20000))
    lo, hi = S.interval(groups, 0.05)
    assert lo <= meds[500] + 1e-12 and hi >= meds[19499] - 1e-12          # it holds the resampled one
    assert lo >= meds[200] and hi <= meds[19799]                            # and is not much wider


def test_a_change_of_the_size_it_could_see_is_found_about_four_times_in_five():
    import rt2_before_after as S
    rng = random.Random(5)
    size, found, n = [], 0, 400
    for k in range(2 * n):
        shift = statistics.median(size) if k >= n else 0
        c = S.Cell("t", "p50", "x", [[rng.gauss(shift, 0.03) for _ in range(12)] for _ in range(3)])
        got = S.judge(c, 67)
        if k < n:
            size.append(got["see"])
        else:
            found += got["verdict"] == "slowdown"
    assert 0.65 <= found / n <= 0.92, found / n


def test_no_change_is_almost_never_called_one():
    import rt2_before_after as S
    rng = random.Random(6)
    called = 0
    for _ in range(3000):
        c = S.Cell("t", "p50", "x", [[rng.gauss(0, 0.06) for _ in range(12)] for _ in range(3)])
        called += S.judge(c, 67)["verdict"] in ("slowdown", "faster")
    assert called <= 9                                                       # 0.05 / 67 a cell is 2 in 3000


# --- A27: the same round for a newer commit, with 24 repeats of wake, and wake in a launch of its own that is judged first. The rules are those of A24

NEWER = {"before": COMMIT["before"], "after": "d" * 40}
REST = tuple(w for w in TESTS if w != "wake")
CHECKOUT = "c" * 40


def newer(launch, **k):
    """A launch of A27: wake, rest (the other tests of the latency stage) or tput."""
    more = {"wake": {"more": {"wake": 24}, "tests": ("wake",)}, "rest": {"tests": REST}, "tput": {}}[launch]
    return Run("tput" if launch == "tput" else "latency", **{"commit": NEWER, **more, **k})


@pytest.fixture
def named(monkeypatch):
    """A27 with a made-up commit in the place of the one it registers."""
    import rt2_before_after as S
    monkeypatch.setitem(S.AMENDMENTS, "A27", S.AMENDMENTS["A27"]._replace(commits=NEWER))
    return S


@pytest.fixture
def a27(named, tmp_path, capsys):
    """Score the three launches: (exit code, the whole output, its last line)."""
    def go(wake=None, rest=None, two=None, *options):
        n = len(os.listdir(tmp_path))
        dirs = [(r or newer(k)).write(str(tmp_path / f"{n}-{k}")) for k, r in (("wake", wake), ("rest", rest), ("tput", two))]
        capsys.readouterr()
        code = named.main(["--amendment", "A27", *options, *dirs])
        out = capsys.readouterr().out
        return code, out, out.rstrip().splitlines()[-1]
    return go


@pytest.fixture
def first(named, tmp_path, capsys):
    """Judge the launch of wake alone: (exit code, the whole output, its last line, the answer file as {key: value})."""
    def go(wake=None, *options):
        n = len(os.listdir(tmp_path))
        top, answer = (wake or newer("wake")).write(str(tmp_path / f"{n}-wake")), tmp_path / f"{n}-answer"
        capsys.readouterr()
        code = named.main(["--amendment", "A27", "--first", str(answer), *options, top])
        out = capsys.readouterr().out
        return code, out, out.rstrip().splitlines()[-1], dict(ln.split("=", 1) for ln in answer.read_text().splitlines())
    return go


GO_ON = {"answer": "go on", "run_id": "art2-rrt2-1-1", "commit": CHECKOUT}


def test_the_first_launch_goes_on_when_wake_decides_nothing(first):
    code, out, last, answer = first()
    assert code == 0 and last.startswith("GO ON: ") and "no claim" in last and answer == GO_ON, last
    assert "8 scored cells and 4 judged for a slowdown only, intervals corrected for 71" in out
    assert "Nothing from this run." in out and "was found" not in out and "NO SLOWDOWN" not in out


def test_a_small_slowdown_of_wake_goes_on(first):
    code, _, last, answer = first(newer("wake", effect={("after-park", ("aws-pinned", "wake", "p50")): 1.04}))
    assert code == 0 and last.startswith("GO ON: ") and "aws-pinned/wake/p50/park +" in last and "published" not in last and answer == GO_ON, last


@pytest.mark.parametrize("label, trial, figure, factor", [("aws-unpinned", "after-epoll", "p50", 1.143), ("aws-pinned", "after-park", "p50", 1.055), ("aws-pinned", "after-park", "p99", 1.105)])
def test_the_first_launch_stops_when_wake_is_over_the_limit(first, a27, label, trial, figure, factor):
    wake = lambda: newer("wake", effect={(trial, (label, "wake", figure)): factor})
    code, out, last, answer = first(wake())
    name = f"{label}/wake/{figure}/{trial[6:]}"
    assert code == 3 and last.startswith(f"STOP: SLOWDOWN {name} +") and "over the limit, nothing is published" in last, last
    assert answer == {**GO_ON, "answer": "stop"}
    _, _, whole = a27(wake())                                                # the whole round would have ended in the same way
    assert whole.startswith(f"SLOWDOWN {name} +") and "over the limit, nothing is published" in whole, whole


def test_the_first_launch_stops_when_a_cell_of_wake_has_no_result(first, a27):
    wake = lambda: newer("wake", effect={("after-direct-aa", ("aws-pinned", "wake", "p50")): 1.287}, noise=0.001)
    code, _, last, answer = first(wake())
    assert code == 1 and last.startswith("STOP: NO RESULT for 1 of 8 scored cells: aws-pinned/wake/p50/direct"), last
    assert answer == {**GO_ON, "answer": "stop"}
    code, _, whole = a27(wake())
    assert code == 1 and whole.startswith("NO RESULT for 1 of 85 scored cells: aws-pinned/wake/p50/direct"), whole


def test_the_first_launch_stops_when_its_data_does_not_pass(first):
    code, out, last, answer = first(newer("wake").drop(lambda t, w, rep: rep == 24, hosts=[1]))
    assert code == 1 and last.startswith("NO RESULT: ") and "7 of 168 runs missing" in out and answer["answer"] == "stop", last
    code, out, last, answer = first(newer("rest"))                           # another launch in its place
    assert code == 1 and last.startswith("NO RESULT: ") and "runs that are not registered" in out and answer["answer"] == "stop", last
    r = newer("wake")
    r.hosts[2]["run"], r.hosts[2]["sha"] = "art2-rrt2-9-9", "e" * 40        # no one launch and no one checkout to name
    code, _, last, answer = first(r)
    assert code == 1 and answer == {"answer": "stop", "run_id": "unknown", "commit": "unknown"}, answer


def test_an_answer_is_never_written_over_and_a_rehearsal_gives_none(named, first, tmp_path):
    _, _, last, answer = first(None, "--rehearsal")
    assert last.startswith("NO RESULT: rehearsal") and answer["answer"] == "rehearsal", last
    old = tmp_path / "old"
    old.write_text("answer=stop\n")
    with pytest.raises(SystemExit) as e:
        named.main(["--amendment", "A27", "--first", str(old), newer("wake").write(str(tmp_path / "again"))])
    assert e.value.code == 2 and old.read_text() == "answer=stop\n"


def test_the_first_judgement_and_the_last_one_give_wake_the_same_figures(first, a27):
    wake = lambda: newer("wake", effect={("after-epoll", ("aws-pinned", "wake", "p99")): 1.03})
    rows = lambda out: [ln for ln in out.splitlines() if ln.startswith("| aws-") and "| wake |" in ln and ln.count("|") > 8]
    once, whole = rows(first(wake())[1]), rows(a27(wake())[1])
    assert len(once) == 12 and once == whole


def test_the_number_of_runs_that_is_scored(named, tmp_path):
    """A24 takes two, A27 three, and the first judgement of A27 one; A24 has no such judgement."""
    for call in (["a", "b", "c"], ["--amendment", "A27", "a", "b"], ["--amendment", "A27", "--first", str(tmp_path / "x"), "a", "b"], ["--first", str(tmp_path / "x"), "a"]):
        with pytest.raises(SystemExit) as e:
            named.main(call)
        assert e.value.code == 2 and not (tmp_path / "x").exists()


def test_a27_scores_24_repeats_of_wake_and_12_of_the_others(a27):
    code, out, last = a27()
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    assert "67 scored cells and 4 judged for a slowdown only, intervals corrected for 71" in out and "18 scored cells, intervals corrected for 18" in out
    assert out.startswith(f"# rt2 before ({NEWER['before'][:8]}) and after ({NEWER['after'][:8]}) its fixes, on the same hosts\n")
    assert "`wake` ran on hosts of its own" in out


def test_a27_needs_wake_from_its_own_launch_and_the_others_from_theirs(a27):
    everything = lambda: Run("latency", commit=NEWER, more={"wake": 24})
    for wake, rest, words in ((newer("rest"), None, "latency launch 1 host-0 aws-unpinned: no run"), (None, newer("wake"), "latency launch 2 host-0 aws-unpinned: 420 of 420 runs missing"),
                              (everything(), None, "latency launch 1 host-0 aws-unpinned: 420 runs that are not registered"),
                              (None, everything(), "latency launch 2 host-0 aws-unpinned: 168 runs that are not registered")):
        code, out, last = a27(wake, rest)
        assert code == 1 and last.startswith("NO RESULT: ") and (words in out or "168 of 168 runs missing" in out and "launch 1" in words), out
        assert "| pooled" not in out


def test_a27_uses_every_repeat_of_wake(a27):
    r = newer("wake")
    for h in r.hosts:                                                        # slower in the repeats after the twelfth only: 12 of 24 pairs
        for x in h["rows"]:
            if (x["label"], x["trial"], x["workload"]) == ("aws-pinned", "after-park", "wake") and x["rep"] > 12:
                x["p50_ns"] = round(x["p50_ns"] * 1.2)
                h["raw"][x["file"].split("/", 2)[2]]["p50"] = x["p50_ns"]
    _, out, _ = a27(r)
    assert float(row(out, "aws-pinned", "wake", "p50", "park")[7].split()[0]) == pytest.approx(1.1, abs=0.03)


@pytest.mark.parametrize("launch, more, words", [
    ("wake", {"wake": 12}, "84 of 168 runs missing"), ("wake", {"wake": 23}, "7 of 168 runs missing"),
    ("wake", {"wake": 25}, "7 runs that are not registered"), ("rest", {"spawn": 24}, "84 runs that are not registered")])
def test_a27_takes_no_other_number_of_repeats(a27, launch, more, words):
    code, out, last = a27(**{launch: newer(launch, more=more)})
    assert code == 1 and last.startswith("NO RESULT: ") and words in out and "| spawn |" not in out, out


@pytest.mark.parametrize("wrong, words", [(lambda n: n % 2, None), (lambda n: 0, "before ran first in 100%"), (lambda n: 1, "before ran first in 0%")])
def test_a27_needs_the_versions_mixed_in_the_later_repeats_of_wake(a27, wrong, words):
    """36 of the 72 pairs of a host and pass: all of them one way round leave the whole between 20 and 80%."""
    pairs = ("direct", "epoll", "park")

    def key(t, w, rep):
        version, pair = t.split("-")[:2]
        n = (rep - 1) * 3 + pairs.index(pair)
        return rep, n, (version == "before") == bool(n % 2 if rep <= 12 else wrong(n))
    code, out, last = a27(newer("wake").reorder(key, hosts=[1]))
    if words is None:
        assert code == 0 and last.startswith("NO SLOWDOWN"), last
    else:
        assert code == 1 and "latency launch 1 host-1 aws-pinned: the versions were not mixed in the repeats after 12: " + words in out and "were not mixed: " not in out, out


def test_a27_tells_the_hosts_of_two_launches_apart(a27):
    for launch, arg in (("wake", "wake"), ("rest", "rest"), ("tput", "two")):
        r = newer(launch)
        r.hosts[1]["run"] = "made-up-other"
        code, out, last = a27(**{arg: r})
        assert code == 1 and "the hosts are of 2 different launches" in last and "made-up" not in out and "art2-r" not in out, last
        r = newer(launch)
        r.hosts[1]["run"] = None
        code, _, last = a27(**{arg: r})
        assert code == 1 and "host-1: its env.txt does not name its launch" in last, last


def test_a_run_of_the_other_amendment_is_not_scored(score, a27):
    for old in ({"wake": latency()}, {"rest": latency()}, {"two": tput()}):  # a stage of A24 scored as A27
        code, out, last = a27(**old)
        assert code == 1 and "binaries.txt does not name the two registered commits" in out and last.startswith("NO RESULT: "), last
    code, out, last = score(newer("wake"), newer("tput"))                    # and the other way round, with no --amendment
    assert code == 1 and "binaries.txt does not name the two registered commits" in out and last.startswith("NO RESULT: "), last


@pytest.mark.parametrize("effect, words", [(1.045, "published as a cost"), (1.055, "nothing is published")])
@pytest.mark.parametrize("launch, test", [("wake", "wake"), ("rest", "echo64")])
def test_a27_keeps_the_limits_of_a24(a27, launch, test, effect, words):
    _, _, last = a27(**{launch: newer(launch, effect={("after-park", ("aws-pinned", test, "p50")): effect})})
    assert last.startswith(f"SLOWDOWN aws-pinned/{test}/p50/park +") and words in last, last


@pytest.mark.parametrize("copy, void", [(1.045, False), (1.055, True)])
def test_a27_keeps_the_limit_of_the_second_copy_in_quiet_wake(a27, copy, void):
    code, _, last = a27(newer("wake", effect={("after-direct-aa", ("aws-pinned", "wake", "p50")): copy}, noise=0.001))
    assert last.startswith("NO RESULT for 1 of 85 scored cells: aws-pinned/wake/p50/direct") == void and code == void, last


def test_a_placeholder_for_the_commit_is_never_scored(named, monkeypatch, tmp_path, capsys):
    empty = {**NEWER, "after": "0" * 40}
    monkeypatch.setitem(named.AMENDMENTS, "A27", named.AMENDMENTS["A27"]._replace(commits=empty))
    dirs = [newer(k, commit=empty).write(str(tmp_path / k)) for k in ("wake", "rest", "tput")]
    for call in (dirs, ["--first", str(tmp_path / "answer"), dirs[0]]):
        assert named.main(["--amendment", "A27", *call]) == 1
        out = capsys.readouterr().out
        assert out.rstrip().splitlines()[-1] == "NO RESULT: A27 does not name the commit of after yet" and "| wake |" not in out
    assert not (tmp_path / "answer").exists()


def test_a_rehearsal_of_a27_may_have_other_repeats_but_not_a_missing_one(a27):
    wake = newer("wake").drop(lambda t, w, rep: rep > 4)
    rest = newer("rest").drop(lambda t, w, rep: rep > 2)
    two = newer("tput").drop(lambda t, w, rep: rep > 3)
    _, _, last = a27(wake, rest, two, "--rehearsal")
    assert last.startswith("NO RESULT: rehearsal; with registered data the last line would be: "), last
    wake.drop(lambda t, w, rep: (t, w, rep) == ("after-park", "wake", 4))
    code, out, _ = a27(wake, rest, two, "--rehearsal")
    assert code == 1 and "1 of 28 runs missing" in out                       # 7 trials, wake four times


def test_the_registered_rounds_are_the_ones_of_the_build_script_and_the_page():
    import rt2_before_after as S
    assert S.AMENDMENTS["A24"] == (COMMIT, {}, (TESTS,))
    commits, more, launches = S.AMENDMENTS["A27"]
    assert more == {"wake": 24} and commits["before"] == COMMIT["before"] and launches == (("wake",), REST)
    with open(os.path.join(ROOT, "scripts", "before_after_build.sh")) as f:
        built = dict(ln.strip().split("=", 1) for ln in f if ln.startswith(("before=", "after=")))
    assert commits == built
    with open(os.path.join(ROOT, "docs", "round3-registration.md")) as f:
        part = f.read().split("\n## Amendment A27:")[1].split("\n## ")[0]
    for v, c in commits.items():
        assert f"\n| `{v}` | `{c}` |" in part

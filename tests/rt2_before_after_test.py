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
    def __init__(self, stage, effect=None, noise=0.004, seed=7):
        """effect: {(trial, what): factor}; what is (pass, test, figure) or (point, figure), "mst1ms" for the peak. A key may end in a host number."""
        self.stage, self.rng = stage, random.Random(seed)
        self.trials, self.reps, hosts = (LATENCY, 12, 3) if stage == "latency" else (TPUT, 20, 2)
        self.effect, self.noise = effect or {}, noise
        self.hosts = [self.host(i) for i in range(hosts)]
        self.missing = set()   # archives that are not written

    def value(self, base, trial, what, i):
        f = self.effect.get((trial, what), 1) * self.effect.get((trial, what, i), 1)
        return base * f * math.exp(self.rng.gauss(0, self.noise))

    def order(self, tests):
        out = []
        for rep in range(1, self.reps + 1):
            block = [(t, w, rep) for t in self.trials for w in tests]
            self.rng.shuffle(block)
            out += block
        return out

    def line(self, t, w, rep):
        return f"{t}|{PATH[t.split('-')[0]]}|rt2|{self.settings(t)}|{w}|{rep}"

    def settings(self, t):
        return f"ARL_KNOBS={self.trials[t]}" + (";ARL_T2O_CPU=2" if self.stage == "latency" else "")

    def host(self, i):
        h = {"done": "exit=0\nexit=0 phase=phase2\n", "status": "", "index": i, "sha": "c" * 40, "seed": i + 1,
             "binaries": [[PATH[v], COMMIT[v], SHA[v]] for v in ("before", "after")], "orders": {}, "rows": [], "raw": {}}
        if self.stage == "tput":
            o = self.order(["echo64r"])
            h["orders"]["tput"] = [self.line(*x) for x in o]
            h["rows"] = [self.tput_row(i, *x) for x in o]
            return h
        for label in PASSES:
            o = self.order(TESTS)
            h["orders"][label] = [self.line(*x) for x in o]
            for t, w, rep in o:
                v = t.split("-")[0]
                p50, p99 = (round(self.value(b, t, (label, w, k), i)) for b, k in ((9_000_000, "p50"), (20_000_000, "p99")))
                file = f"{label}/{t}/{w}/rep{rep}.json"
                h["rows"].append(dict(zip(HEADER, ["rt2-main", label, t, "rt2", w, rep, self.settings(t), p50, p99, p99 + 9, 120_000, "cpu", COMMIT[v],
                                                   "results/rt2-main/" + file, 30 if w == "timer1ms" else 10, SHA[v], 1, rep, i + 1])))
                h["raw"][file] = {"runtime": "rt2", "workload": w, "knobs": json.loads(self.trials[t]), "p50": p50, "p99": p99, "count": 120_000,
                                  **({"t2o_send_lag_p99_ns": 250} if w.startswith("t2o") else {})}
        return h

    def tput_row(self, i, t, w, rep):
        v, mst = t.split("-")[0], self.value(330_000, t, "mst1ms", i)
        cpu = {"server_cpu_ms": 80, "gen_cpu_ms": 50, "ops_per_cpu_s": 12000.0}
        points = [{"name": n, "offered": x if x >= 1 else x * mst, "achieved": x if x >= 1 else x * mst, "p50": round(self.value(9_000_000, t, (n, "p50"), i)), "p75": 1,
                   "p99": round(self.value(20_000_000, t, (n, "p99"), i)), "lost": 0, "valid": True, **cpu} for n, x in POINTS.items()]
        return {"kind": "tput", "runtime": "rt2", "workload": w, "trial": t, "knobs": json.loads(self.trials[t]), "mst1ms": mst, "mst_capped": False,
                "gen_limited": False, "gen_invalid": False, "dropped": 0, "points": points, "rep": rep, "commit": COMMIT[v], "bin_sha256": SHA[v],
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
            files = {"env.txt": f"sha={h['sha']}\nhost_index={h['index']}\nrustc 1.88.0\n6.18\n", "status.txt": h["status"] + f"exit=0 phase={name}\n"}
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


@pytest.fixture
def score(tmp_path, capsys):
    """Score two stages in this process: (exit code, the whole output, its last line)."""
    def go(one=None, two=None, *options):
        import rt2_before_after as S
        n = len(os.listdir(tmp_path))
        dirs = [(r or make()).write(str(tmp_path / f"{n}-{k}")) for k, r, make in (("one", one, latency), ("two", two, tput))]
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
    assert "67 scored cells" in out and "18 scored cells" in out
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


def test_a_p99_stops_the_publication_only_above_10_percent(score):
    _, _, last = score(latency(effect={("after-park", ("aws-pinned", "wake", "p99")): 1.08}))
    assert "SLOWDOWN aws-pinned/wake/p99/park" in last and "published as a cost" in last, last
    _, _, last = score(latency(effect={("after-park", ("aws-pinned", "wake", "p99")): 1.12}))
    assert "nothing is published" in last, last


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
    assert r[-1] == "no change beyond noise" and code == 0 and last.startswith("NO SLOWDOWN"), last


def test_a_host_that_points_the_other_way_stops_the_claim(score):
    what = ("aws-pinned", "echo64", "p50")
    e = {("after-epoll", what, 0): 1.06, ("after-epoll", what, 1): 1.06, ("after-epoll", what, 2): 0.99}
    _, out, last = score(latency(effect=e))
    assert row(out, *what, "epoll")[-1] == "no change beyond noise" and last.startswith("NO SLOWDOWN"), last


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
    assert row(out, *what, "direct")[-1] == "no change beyond noise" and last.startswith("NO SLOWDOWN"), last


def test_a_twin_over_5_percent_leaves_the_cell_without_a_result(score):
    what = ("aws-pinned", "echo64", "p50")
    code, out, last = score(latency(effect={("after-direct-aa", what): 0.93}))
    assert row(out, *what, "direct")[-1].startswith("NO RESULT: the twin differs by")
    assert code == 1 and last.startswith("NO RESULT for 1 of 85 scored cells: aws-pinned/echo64/p50/direct"), last
    assert "no slowdown in the other 84" in last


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
def test_spinning_wake_counts_in_the_quiet_pass_only(score, pair, figure):
    code, out, last = score(latency(effect={(f"after-{pair}", ("aws-unpinned", "wake", figure)): 1.5}))
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last
    r = row(out, "aws-unpinned", "wake", figure, pair)
    assert r[-1].startswith("no verdict") and float(r[7].split()[0]) == pytest.approx(1.5, abs=0.02)
    # the twin is the new version too, so it is slower with it
    _, _, last = score(latency(effect={(t, ("aws-pinned", "wake", figure)): 1.5 for t in (f"after-{pair}", f"after-{pair}-aa")}))
    assert last.startswith(f"SLOWDOWN aws-pinned/wake/{figure}/{pair}"), last


def test_parked_wake_counts_in_the_ordinary_pass_too(score):
    _, _, last = score(latency(effect={("after-park", ("aws-unpinned", "wake", "p50")): 1.5}))
    assert last.startswith("SLOWDOWN aws-unpinned/wake/p50/park"), last


def test_a_noisy_twin_of_a_cell_without_a_verdict_does_not_take_the_result_away(score):
    code, _, last = score(latency(effect={("after-direct-aa", ("aws-unpinned", "wake", "p99")): 0.9}))
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells"), last


NOT_JUDGED = ("not judged, too noisy: aws-unpinned/wake/p50/direct, aws-unpinned/wake/p50/epoll, aws-unpinned/wake/p99/direct, "
              "aws-unpinned/wake/p99/epoll, aws-unpinned/t2o-steady/p99/park")


def test_no_slowdown_is_never_said_without_the_cells_that_were_not_judged(score):
    code, out, last = score()
    assert code == 0 and last.startswith("NO SLOWDOWN in 85 scored cells") and last.endswith("; " + NOT_JUDGED), last
    # the table with the sentence for each test has no row for spinning wake, so it says why
    assert NOT_JUDGED in out.split("## What the run could see")[1].split("\n| test |")[0]
    # "no slowdown in the other 84" is the same claim
    code, _, last = score(latency(effect={("after-direct-aa", ("aws-pinned", "echo64", "p50")): 0.93}))
    assert code == 1 and last.endswith("no slowdown in the other 84; " + NOT_JUDGED), last


def test_a_rehearsal_names_the_cells_that_were_not_judged_only_with_the_stage_that_has_them(score):
    _, _, last = score(None, None, "--rehearsal")
    assert "NO SLOWDOWN" in last and last.endswith(NOT_JUDGED), last
    import rt2_before_after as S
    line, _ = S.last_line([(None, {"verdict": "no change"})], [(0.02, 0.02)], [])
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


def test_an_invalid_point_and_a_bound_leave_the_cell_without_a_result(score):
    r = tput()
    r.hosts[1]["rows"][5]["gen_limited"] = True
    bad = r.hosts[0]["rows"][3]
    next(p for p in bad["points"] if p["name"] == "ladder2")["valid"] = False
    code, out, last = score(two=r)
    assert code == 1 and last.startswith("NO RESULT for 3 of 85 scored cells"), last
    assert "invalid" in row(out, "echo64r", "ladder2", "p50", bad["trial"].split("-")[1])[-1]


def test_a_slowdown_stays_the_last_word_when_another_cell_has_no_result(score):
    e = {("after-direct-aa", ("aws-pinned", "echo64", "p50")): 0.93, ("after-epoll", ("aws-pinned", "spawn", "p50")): 1.07}
    _, _, last = score(latency(effect=e))
    assert last.startswith("SLOWDOWN aws-pinned/spawn/p50/epoll") and "no result for aws-pinned/echo64/p50/direct" in last, last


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

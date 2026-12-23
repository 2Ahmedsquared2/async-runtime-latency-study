"""scripts/tput_figures.py on made-up T1 records only (tests/fixtures/tput). No measured number is in here."""
import json, os, re, subprocess, sys

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import tput_figures as figs

FIXTURE = os.path.join(ROOT, "tests/fixtures/tput/t1_host0.jsonl")
RUN = "art2-rtput-1-1"
SPEED = {"tokio": 1.0, "smol": .94, "monoio": 1.6, "glommio": 1.4, "compio": 1.3, "mini-knob": 1.7, "null": .8}


def records(host):
    """All trials of T1, from the runs of tokio in the fixture, with one of each mark that the scorer prints."""
    with open(FIXTURE) as fh:
        rows = [json.loads(ln) for ln in fh]
    source, out = {k: [r for r in rows if r["trial"] == f"tokio-{k}"] for k in ("base", "aa")}, []
    trials = [f"{r}-{k}" for r in list(SPEED)[:5] for k in ("base", "twin", "final")] + ["mini-knob", "null"]
    for t in trials:
        runtime, _, kind = t.partition("-") if t.count("-") == 1 and t != "mini-knob" else (t, "", "final")
        for n, r in enumerate(source["aa" if kind == "twin" else "base"]):
            r = json.loads(json.dumps(r))
            f = 20 * SPEED[runtime] * (1.12 if kind == "final" and runtime != "tokio" else 1) * (1 + .01 * host)
            r.update(trial=t, runtime=runtime, mst1ms=r["mst1ms"] * f, server_cpu=1 + host)
            for s in r["steps"]:
                s.update(offered_rate=s["offered_rate"] * f, achieved_rate=s["achieved_rate"] * f)
            for p in r["points"]:
                if p["name"] != "idle":
                    p.update(offered=p["offered"] * f, achieved=p["achieved"] * f)
                p["server_cpu_ms"] = 3000 * p["offered"] / (r["mst1ms"] * 1.02) + 60
                p["ops_per_cpu_s"] = p["achieved"] * 3 / (p["server_cpu_ms"] / 1000)
            late = next(p for p in r["points"] if p["name"] == "c90")
            if t == "smol-final":
                r["knobs"] = {"nodelay": False}
            if t == "monoio-final":
                r["mst_capped"] = True
            if t == "glommio-base" and n < 2:   # A18: the server was the limit
                r["gen_limited"] = True
                r["steps"].append(r["steps"][0] | {"offered_rate": r["mst1ms"] * 1.1, "achieved_rate": r["mst1ms"], "passed": False, "lag_p99": 60_000,
                                                   "blocked_ms": 900, "recv_busy": .5, "server_cpu_ms": 2990, "wall_ms": 3000})
                late.update(valid=False, achieved=late["offered"] * .9, lag_p99=60_000, blocked_ms=900, recv_busy=.5, server_cpu_ms=2990, wall_ms=3000)
                r["gen_invalid"] = True
            if t == "compio-base" and n == 0:
                r["gen_invalid"] = True
            if t == "compio-final":
                late["lost"] = 7
            out.append(r)
    return out


def report(folder, run=None, hosts=(0, 1)):
    paths = []
    for h in hosts:
        d = folder / (run or "made-up") / f"host-{h}"
        d.mkdir(parents=True, exist_ok=True)
        paths.append(d / f"host-{h}.jsonl")
        paths[-1].write_text("".join(json.dumps(r) + "\n" for r in records(h)))
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts/tput_verdict.py"), *map(str, paths)], capture_output=True, text=True)
    assert p.returncode == 0, p.stderr
    f = folder / "t1.md"
    f.write_text(p.stdout)
    return f


def draw(f, out, kind="svg"):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/tput_figures.py"), str(f), str(out), "--format", kind], capture_output=True, text=True)


@pytest.fixture(scope="module")
def made_up(tmp_path_factory):
    return report(tmp_path_factory.mktemp("made_up"))


@pytest.fixture(scope="module")
def drawn(made_up):
    """{file name: its text} of the figures. matplotlib writes each text into the SVG as a comment."""
    out = made_up.parent / "figures"
    p = draw(made_up, out)
    assert p.returncode == 0, p.stderr
    return {f.name: " ".join(re.findall(r"<!-- (.*?) -->", f.read_text(), re.S)) for f in out.iterdir()}


def test_five_figures_and_each_says_made_up(drawn):
    assert sorted(drawn) == ["c10-echo64r-host-0.svg", "c10-echo64r-host-1.svg", "c11-echo64r.svg", "c12-echo64r-host-0.svg", "c12-echo64r-host-1.svg"]
    assert all("MADE-UP DATA" in text for text in drawn.values())


def test_a_run_folder_gives_the_run_id_and_no_stamp(tmp_path):
    assert draw(report(tmp_path, RUN), tmp_path / "out").returncode == 0
    for f in (tmp_path / "out").iterdir():
        assert "MADE-UP" not in f.read_text() and RUN in f.read_text()


def test_two_runs_or_one_made_up_host_are_refused(made_up, tmp_path):
    text = made_up.read_text()
    for new in (f"/x/{RUN}/host-0", None):
        f = tmp_path / "t1.md"
        f.write_text(re.sub(r"(?m)^(# Throughput, host file ).*host-1.jsonl$", rf"\g<1>/x/{RUN}/host-1.jsonl", text) if new is None
                     else re.sub(r"(?m)^(# Throughput, host file ).*host-0.jsonl$", rf"\g<1>{new}.jsonl", text))
        p = draw(f, tmp_path / "out")
        assert p.returncode == 1 and "not of one run" in p.stderr and not (tmp_path / "out").exists()


def test_every_number_is_the_one_the_scorer_computes(made_up):
    import tput_verdict as scorer
    hosts, _, _ = figs.parse(made_up.read_text())
    for i, h in enumerate(hosts["echo64r"]):
        c = scorer.cells(scorer.read(str(made_up.parent / f"made-up/host-{i}/host-{i}.jsonl"), {}))["echo64r"]
        assert set(h.mst) == set(c.trials) and h.floor == round(c.floor, 3)
        for t, m in h.mst.items():
            assert m["median"] == round(scorer.med(c.mst[t])) and m["lo"] <= m["median"] <= m["hi"]
            for name, ps in c.points(t).items():
                got = h.points[t][name]
                assert got["rate"] == round(scorer.med(p["offered"] for p in ps)) and got["ops"] == round(scorer.med(p["ops_per_cpu_s"] for p in ps))
                assert got["p99"] == pytest.approx(scorer.med(p["p99"] for p in ps) / 1000, abs=.051) and got["least"] == any(p["lost"] for p in ps)


def test_the_marks_of_the_scorer_are_on_the_figure_they_concern(drawn):
    c10, c11, c12 = (drawn[n] for n in ("c10-echo64r-host-0.svg", "c11-echo64r.svg", "c12-echo64r-host-0.svg"))
    assert "(A18, so MST1ms" in c11 and "glommio-base 2" in c11
    assert "(lines" not in c10 + c11 + c12 and "Lines of the host file" not in c11   # they stay in the report
    assert "(A18, so a late" in c10 and "(A18, so a late" in c12
    assert "not an upper bound" in c11 and "times the fastest runtime" in c11
    assert "Capped runs" in c11 and "at least 3" in c11 and "monoio-final" in c11
    assert "nothing can be claimed" in c11 or "twin floor 1." in c11
    assert "tokio-final over tokio-base: " in c11
    assert all("compio-base 1" in text for text in (c10, c11, c12))


def test_a_gain_of_smol_final_stands_beside_its_latency_curve(drawn):
    """A17, point 2."""
    c11 = drawn["c11-echo64r.svg"]
    assert "smol, host 0: latency at idle, 25, 50, 75, 90% and burst" in c11 and "smol, host 1: latency" in c11
    assert "TCP_NODELAY is off in smol-final" in c11 and "TCP_NODELAY is off in smol-final" in drawn["c10-echo64r-host-0.svg"]


def test_a_point_without_a_latency_is_named_and_not_drawn(made_up, tmp_path):
    text = re.sub(r"(?m)^(\| tokio-final \| c90 \| [\d,]+ \| )0 \| [\d.]+ \| [\d.]+ \| [\d.]+ \|", r"\g<1>9 in 9 of 10 runs | no figure | no figure | no figure |", made_up.read_text())
    f = tmp_path / "t1.md"
    f.write_text(text)
    assert draw(f, tmp_path / "out").returncode == 0
    assert "the server never kept up and there is no latency: tokio-final c90" in " ".join((tmp_path / "out/c10-echo64r-host-0.svg").read_text().split())


def test_no_point_is_outside_its_panel(made_up, monkeypatch, tmp_path):
    """Host 1 is made much faster here: the panels of c11 share their axes."""
    text = made_up.read_text()
    cut = text.index("# Throughput, host file", 5)
    faster = re.sub(r"(?m)^(\| smol-final \| c90 \| )[\d,]+", r"\g<1>900,000", text[cut:])
    hosts, both, run = figs.parse(text[:cut] + faster)
    seen = []
    monkeypatch.setattr(figs, "finish", lambda fig, *a: seen.append(fig))
    (h0, h1), both = hosts["echo64r"], both["echo64r"]
    figs.c11("echo64r", [h0, h1], both, run, "")
    for i, h in enumerate((h0, h1)):
        figs.c10("echo64r", i, h, run, "")
        figs.c12("echo64r", i, h, run, "")
    for fig in seen:
        for ax in fig.axes:
            (left, right), (low, high) = sorted(ax.get_xlim()), sorted(ax.get_ylim())
            for ln in (x for x in ax.lines if len(x.get_xdata()) and x.get_transform() == ax.transData):
                assert all(left <= x <= right for x in ln.get_xdata()) and all(low <= y <= high for y in ln.get_ydata()), ax.get_title(loc="left")
        figs.plt.close(fig)
    assert len(seen) == 5


def test_other_reports_are_refused(made_up, tmp_path):
    t0 = subprocess.run([sys.executable, os.path.join(ROOT, "scripts/tput_verdict.py"), "--t0", os.path.join(ROOT, "tests/fixtures/tput/t0.jsonl")],
                        capture_output=True, text=True).stdout
    text = made_up.read_text()
    for name, bad in (("t0", t0), ("empty", ""), ("one host", text[:text.index("# Both hosts")]), ("no floor", text.replace("Floor used", "Floor")),
                      ("a cell too many", text.replace("| idle |", "| idle | 1 |", 1)), ("not a number", text.replace("| idle | 1,000 |", "| idle | many |", 1))):
        f = tmp_path / "bad.md"
        f.write_text(bad)
        p = draw(f, tmp_path / "out")
        assert p.returncode == 1 and p.stderr.startswith("error: ") and "Traceback" not in p.stderr, name


def test_the_same_report_gives_the_same_bytes(made_up, tmp_path):
    for d in ("a", "b"):
        assert draw(made_up, tmp_path / d).returncode == 0
    assert all((tmp_path / "a" / f.name).read_bytes() == f.read_bytes() for f in (tmp_path / "b").iterdir())

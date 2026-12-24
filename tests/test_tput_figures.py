"""scripts/tput_figures.py on made-up T1 records only (tests/fixtures/tput). No measured number is in here."""
import json, os, re, subprocess, sys

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import tput_figures as figs

FIXTURE = os.path.join(ROOT, "tests/fixtures/tput/t1_host0.jsonl")
RUN = "art2-rtput-1700000000-1"   # the form of a real one
SPEED = {"tokio": 1.0, "smol": .94, "monoio": 1.6, "glommio": 1.4, "compio": 1.3, "mini-knob": 1.7, "null": .8}

# {trial: its settings} of T1, as the binary records them.
KNOBS = {t: json.loads(sets.removeprefix("ARL_KNOBS=") or "{}")
         for t, _, _, sets in (ln.strip().split("|") for ln in open(os.path.join(ROOT, "configs/throughput/t1.trials")) if ln[0] not in "#\n")}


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
            r.update(trial=t, runtime=runtime, mst1ms=r["mst1ms"] * f, server_cpu=1 + host, knobs=KNOBS[t])
            for s in r["steps"]:
                s.update(offered_rate=s["offered_rate"] * f, achieved_rate=s["achieved_rate"] * f)
            for p in r["points"]:
                if p["name"] != "idle":
                    p.update(offered=p["offered"] * f, achieved=p["achieved"] * f)
                p["server_cpu_ms"] = 3000 * p["offered"] / (r["mst1ms"] * 1.02) + 60
                p["ops_per_cpu_s"] = p["achieved"] * 3 / (p["server_cpu_ms"] / 1000)
            late = next(p for p in r["points"] if p["name"] == "c90")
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
            if t == "smol-final":
                next(p for p in r["points"] if p["name"] == "burst")["lost"] = 5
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


def test_a_run_id_of_another_form_or_not_right_above_the_host_is_no_measurement(made_up):
    text = made_up.read_text()
    for path in ("art2-rtput-1-1/host-{}/host-{}.jsonl", f"{RUN}/made-up/host-{{}}/host-{{}}.jsonl", f"{RUN}/host-{{}}.jsonl"):
        one = re.sub(r"(?m)^(# Throughput, host file ).*(\d).jsonl$", lambda m: m[1] + path.format(m[2], m[2]), text)
        assert figs.parse(one)[2] is None, path
    collected = re.sub(r"(?m)^(# Throughput, host file ).*(\d).jsonl$", rf"\g<1>{RUN}/unpacked/host-\2/results/throughput/host-\2.jsonl", text)
    assert figs.parse(collected)[2] == RUN


def test_two_runs_or_one_made_up_host_are_refused(made_up, tmp_path):
    text = made_up.read_text()
    for new in (f"/x/{RUN}/host-0/host-0", None):
        f = tmp_path / "t1.md"
        f.write_text(re.sub(r"(?m)^(# Throughput, host file ).*host-1.jsonl$", rf"\g<1>/x/{RUN}/host-1/host-1.jsonl", text) if new is None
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
    for i in (0, 1):
        assert f"smol, host {i}: latency at idle, 25, 50, 75, 90% and burst" in drawn[f"c12-echo64r-host-{i}.svg"]
    for text in drawn.values():
        assert "TCP_NODELAY is off in smol-final: a gain of it is a gain of the setup, not of the runtime." in " ".join(text.split())


def test_what_the_curve_of_smol_leaves_out_is_said_on_every_figure_that_has_it(made_up, tmp_path):
    text = re.sub(r"(?m)^(\| smol-final \| c90 \| [\d,]+ \| )0 \| [\d.]+ \| [\d.]+ \| [\d.]+ \|", r"\g<1>9 in 9 of 10 runs | no figure | no figure | no figure |", made_up.read_text())
    assert "A18, so a late" in text
    text = text.replace("\nFloor used: ", "\nMissing runs (10 expected a trial): smol-final 8\nLeft out, because no rate passed in the run: the points c25 to c90 and burst of smol-final 3 (lines 1, 2, 3)\nFloor used: ")
    f = tmp_path / "t1.md"
    f.write_text(text)
    assert draw(f, tmp_path / "out").returncode == 0
    for name in ("c10-echo64r-host-0", "c11-echo64r", "c12-echo64r-host-1"):
        said = " ".join(re.sub(r"<!-- (.*?) -->|<[^>]*>", r" \1 ", (tmp_path / f"out/{name}.svg").read_text(), flags=re.S).split())
        for want in ("there is no latency: smol-final c90", "(triangle): ", "smol-final burst", "A18, so a late", "Missing runs (10 expected a trial): smol-final 8",
                     "Left out, because no rate passed in the run: the points c25 to c90 and burst of smol-final 3"):
            assert want in said, (name, want)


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


COLOR = {"base": "#257de0", "final": "#f47230", None: "#666666"}
CURVE, LADDER = ("idle", "c25", "c50", "c75", "c90"), ("ladder1", "ladder2", "ladder3", "ladder4")


def on(ax):
    """What a panel shows: its lines, its points as (x, y, marker, color, filled), without the 1 ms line."""
    lines, points = [], []
    for ln in (x for x in ax.lines if len(x.get_xdata()) and x.get_transform() == ax.transData):
        xy = [(round(float(x), 6), round(float(y), 6)) for x, y in zip(ln.get_xdata(), ln.get_ydata())]
        if ln.get_marker() == "None":
            lines.append((ln.get_color(), ln.get_linestyle(), xy))
        else:
            color = ln.get_color() if ln.get_marker() != "D" and ln.get_markeredgecolor() == "white" else ln.get_markeredgecolor()
            points += [(*p, ln.get_marker(), color, ln.get_markerfacecolor() != "white") for p in xy]
    return sorted(lines), sorted(points)


def expected(h, runtime, names, fields):
    """The same from the numbers of the report. fields: [(name, line style, divisor)]"""
    lines, points = [], []
    for trial, kind in [("mini-knob", "final")] if runtime == "mini-knob" else [(f"{runtime}-base", "base"), (f"{runtime}-final", "final")]:
        for field, dash, by in fields:
            at = {n: (round(p["rate"] / 1000, 6), round(p[field] / by, 6), p["least"] and field != "ops") for n, p in h.points[trial].items() if n in names}
            curve = sorted(v for n, v in at.items() if n != "burst")
            lines.append((COLOR[kind], dash, [v[:2] for v in curve]))
            points += [(x, y, "^" if least else "o", COLOR[kind], True) for x, y, least in curve]
            if "burst" in at:
                x, y, least = at["burst"]
                points.append((x, y, "^" if least else "D", COLOR[kind], dash == "-"))
    return sorted(lines), sorted(points)


def test_the_figures_draw_the_numbers_of_the_report(made_up, monkeypatch):
    hosts, both, run = figs.parse(made_up.read_text())
    hosts, seen = hosts["echo64r"], []
    monkeypatch.setattr(figs, "finish", lambda fig, *a: seen.append((fig, a[5:])))
    latency = [("p50", "--", 1), ("p99", "-", 1)]
    lost = 0
    for i, h in enumerate(hosts):
        assert h.points["smol-final"]["burst"]["least"] and not h.points["smol-base"]["burst"]["least"]
        figs.c10("echo64r", i, h, run, "")
        figs.c12("echo64r", i, h, run, "")
        (ten, ten_keys), (twelve, twelve_keys) = seen[-2:]
        for ax, r in zip(ten.axes, figs.PANELS):
            assert ax.get_title(loc="left").startswith(r) and on(ax) == expected(h, r, (*CURVE, *LADDER, "burst"), latency), r
            lost += sum(p[2] == "^" for p in on(ax)[1])
        for ax, r in zip(twelve.axes, figs.PANELS):
            assert ax.get_title(loc="left").startswith(r) and on(ax) == expected(h, r, (*CURVE, *LADDER), [("ops", "-", 1000)]), r
        assert len(ten.axes) == 6 and len(twelve.axes) == 7 and on(twelve.axes[6]) == expected(h, "smol", (*CURVE, "burst"), latency)
        for keys in (ten_keys, twelve_keys):
            check_keys([k for row in keys for k in row], burst=True)
    assert lost == 8   # on each host p50 and p99 of the burst of smol-final and of c90 of compio-final
    figs.c11("echo64r", hosts, both["echo64r"], run, "")
    eleven, keys = seen[-1]
    check_keys([k for row in keys for k in row], burst=True)
    assert eleven.axes[0].get_yticklabels()
    for i, h in enumerate(hosts):
        rows(eleven.axes[i], h)
        assert on(eleven.axes[2 + i]) == expected(h, "smol", (*CURVE, "burst"), latency)
    for fig, _ in seen:
        figs.plt.close(fig)


def check_keys(keys, burst):
    by = {k.get_label(): k for k in keys}
    assert by["base"].get_color() == COLOR["base"] and by["final"].get_color() == COLOR["final"]
    if burst:
        assert (by["p99"].get_linestyle(), by["p50"].get_linestyle()) == ("-", "--")
        assert by["burst (hollow: p50)"].get_marker() == "D" and by["requests lost: at least this"].get_marker() == "^"


def rows(ax, h):
    """The upper panels of c11: median, interval, floor band and label of each trial, on the row of its runtime."""
    lines, points = on(ax)
    names = [*figs.PANELS, "null server"]
    shown = [t.get_text() for t in ax.get_yticklabels()]
    assert shown == names or not shown   # the second panel shares the axis of the first
    want_lines, want_points, want_text, bands = [], [], [], []
    for y, name in enumerate(names):
        trials = {"mini-knob": [("mini-knob", "final", 0)], "null server": [("null", None, 0)]}.get(name, [(f"{name}-base", "base", -.17), (f"{name}-final", "final", .17)])
        for t, kind, off in trials:
            m, at, least = h.mst[t], round(y + off, 6), t == "monoio-final"
            assert m["lo"] < m["median"] < m["hi"] or t != "tokio-base"   # the ends differ, so that a mix-up shows
            want_lines.append((COLOR[kind], "-", [(round(m["lo"] / 1000, 6), at), (round(m["hi"] / 1000, 6), at)]))
            want_points.append((round(m["median"] / 1000, 6), at, ">" if least else "o", COLOR[kind], True))
            want_text.append((at, f"{'at least ' if least else ''}{m['median'] / 1000:,.1f}"))
            if kind == "base" and h.floor:
                bands.append((y, round(m["median"] / h.floor / 1000, 4), round(m["median"] * h.floor / 1000, 4)))
    assert lines == sorted(want_lines) and points == sorted(want_points)
    assert sorted((round(t.xy[1], 6), t.get_text()) for t in ax.texts) == sorted(want_text)
    assert sorted((round(b.get_y() + b.get_height() / 2), round(b.get_x(), 4), round(b.get_x() + b.get_width(), 4)) for b in ax.patches) == bands and bands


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

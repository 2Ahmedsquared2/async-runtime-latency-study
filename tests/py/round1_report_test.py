"""A collected round-1 run (two hosts, one unpinned phase, configs/round1/screening.trials) goes to its report with one command, and the
report shows what was planted in a made-up run. No measured number is in here. Only the tokio trials get runs, to keep the test short;
ROUND1_FULL=1 gives all 78 trials runs (some minutes)."""
import csv, io, json, math, os, random, re, subprocess, tarfile, tempfile, time, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
TRIALS = os.path.join(ROOT, "configs", "round1", "screening.trials")
FULL = os.environ.get("ROUND1_FULL") == "1"
WLS = "spawn wake timer1ms echo64".split()
COLS = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed".split(",")
SAME = "NO PRACTICAL DIFFERENCE"
# (knob, workload): p99 ratio to the base on host-0 and host-1. Every other cell is the same as its base.
PLANTED = {("tokio-mimalloc", "spawn"): (.70, .72),                                            # BETTER on both
           ("tokio-gqi1", "wake"): (.70, 1),                                                   # on one host only
           ("tokio-keepalive", "echo64"): (.70, 1.40),                                         # BETTER here, WORSE there
           ("tokio-workers1", "spawn"): (.80, .75), ("tokio-workers2", "spawn"): (.70, .78),   # two values of one setting, one cell each
           ("tokio-ei1", "spawn"): (.70, .70), ("tokio-ei1", "wake"): (1, 1.30)}               # a trade-off
FAILED = ("host-1", "tokio-ei7", "timer1ms", 4)
SKIPPED = ("host-0", "tokio-ei255", "echo64")


def trials():
    with open(TRIALS) as fh: return [l.strip().split("|") for l in fh if l.strip() and not l.startswith("#")]


def word(x): return "BETTER" if x < 1 else "WORSE" if x > 1 else SAME


def tgz(path, files):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with tarfile.open(path, "w:gz") as t:
        for name, data in files.items(): m = tarfile.TarInfo(name); m.size = len(data); t.addfile(m, io.BytesIO(data))


def host(run, i):
    """host-<i> as `collect` leaves it: STARTED, DONE, partial.tgz, phase1.tgz, trials/. The tarball is results/round1 of the host's clone,
    so the committed files of the old round 1 are in it too."""
    rng, h, rows, files, status = random.Random(i), f"host-{i}", [], {}, []
    for name in ("NOTE.md", "index-host1.csv"):
        with open(os.path.join(ROOT, "results", "round1", name), "rb") as fh: files[f"results/round1/{name}"] = fh.read()
    for trial, _, rt, env in trials():
        if not (FULL or trial.startswith("tokio-")): continue
        for w, wl in enumerate(WLS):
            for rep in range(1, 11):
                f = f"results/round1/aws-unpinned/{trial}/{wl}/rep{rep}"
                if (h, trial, wl, rep) == FAILED or (h, trial, wl) == SKIPPED:
                    status.append(f"FAILED {trial}/{wl}/rep{rep}"); files[f + ".err"] = b"made-up failure\n"; continue
                p99 = round(10000 * (w + 1) * (1 + .2 * i) * PLANTED.get((trial, wl), (1, 1))[i] * math.exp(rng.gauss(0, .01)))
                n = 14000 if wl == "timer1ms" else 500000
                files[f + ".err"] = b""; files[f + ".json"] = json.dumps({"p50": p99 // 2, "p99": p99, "p999": p99 * 2, "count": n, "hist": rng.randbytes(1500).hex()}).encode()
                rows.append(["round1", "aws-unpinned", trial, rt, wl, rep, env, p99 // 2, p99, p99 * 2, n, "x86_64-8cpu-made-up", "c" * 40, f + ".json",
                             30 if wl == "timer1ms" else 10, "b" * 64, int(n >= 100000), rep, 1])
    rng.shuffle(rows); s = io.StringIO(); csv.writer(s, lineterminator="\n").writerows([COLS] + rows)
    small = {"results/round1/index.csv": s.getvalue().encode(), "results/round1/status.txt": "\n".join(status + ["exit=0 phase=phase1", ""]).encode(),
             "results/round1/env.txt": f"sha={'c' * 40}\nhost_index={i}\n".encode(), "results/round1/order-aws-unpinned-seed1.txt": b""}
    d = os.path.join(run, h); tgz(os.path.join(d, "phase1.tgz"), {**files, **small}); tgz(os.path.join(d, "partial.tgz"), small)
    for name in ("STARTED", "DONE"):
        with open(os.path.join(d, name), "w") as fh: fh.write("exit=0\n")
    os.makedirs(os.path.join(d, "trials", "aws-unpinned"))


def report(run):
    return subprocess.run(["bash", "scripts/round2_all.sh", run], cwd=ROOT, capture_output=True, text=True, env={**os.environ, "CONFIRM_LAUNCH": "no"})


def read(path, key):
    """{host: {(column 1.. key): cells}} of the tables under the "## host-<i>" headings."""
    out, h = {}, None
    with open(path) as fh: lines = fh.read().splitlines()
    for l in lines:
        if m := re.match(r"## (host-\d+)", l): h = out.setdefault(m[1], {})
        elif l.startswith("| aws-"): c = [x.strip() for x in l.strip("|").split("|")]; h[tuple(c[j] for j in key)] = c
    return out, lines


class Round1(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        t = tempfile.TemporaryDirectory(); cls.addClassCleanup(t.cleanup); cls.run_dir = os.path.join(os.path.realpath(t.name), "results/round1/art2-r1-1-1")
        for i in (0, 1): host(cls.run_dir, i)
        with open(os.path.join(cls.run_dir, "hosts_launched"), "w") as fh: fh.write("2\n")
        t0 = time.monotonic(); cls.p = report(cls.run_dir); print(f"report took {time.monotonic() - t0:.0f} s")

    def setUp(self): self.assertEqual(self.p.returncode, 0, self.p.stderr)

    def verdicts(self):
        t, lines = read(os.path.join(self.run_dir, "report", "VERDICTS.md"), (0, 1, 3)); self.assertEqual(sorted(t), ["host-0", "host-1"]); return t, lines

    def test_the_tables_show_the_planted_effects_and_nothing_else(self):
        got, lines = self.verdicts(); self.assertEqual(lines[0], "# Round-1 verdicts per host: 2 hosts, exploratory")
        knobs = [t[0] for t in trials() if not t[0].endswith("-base")]; self.assertEqual(len(knobs), 73)
        for i, h in enumerate(("host-0", "host-1")):
            want = {("aws-unpinned", k, w): word(PLANTED.get((k, w), (1, 1))[i]) if FULL or k.startswith("tokio-") else "NOT RUN" for k in knobs for w in WLS}
            if h == SKIPPED[0]: want["aws-unpinned", *SKIPPED[1:]] = "NOT RUN"
            self.assertEqual({k: c[-1] for k, c in got[h].items() if k in want}, want)
            self.assertEqual({c[-1] for k, c in got[h].items() if k not in want}, {"NOT RUN"})   # the one trial that needs another build
            for (k, w), r in PLANTED.items(): self.assertAlmostEqual(float(got[h]["aws-unpinned", k, w][5].split()[0]), r[i], delta=.03)

    def test_a_failed_run_and_a_skipped_cell_are_counted(self):
        got, _ = self.verdicts(); pct, lines = read(os.path.join(self.run_dir, "report", "PERCENTILES.md"), (0, 1, 2))
        for h, k, w, n, status in ((*FAILED[:3], "9/10", "partial 9/10"), (*SKIPPED, "0/10", "NOT RUN")):
            other = "host-0" if h == "host-1" else "host-1"
            self.assertEqual(got[h]["aws-unpinned", k, w][4], n); self.assertEqual(got[other]["aws-unpinned", k, w][4], "10/10")
            self.assertEqual(pct[h]["aws-unpinned", k, w][3], status); self.assertEqual(pct[other]["aws-unpinned", k, w][3], "ok")
        self.assertEqual(lines[0], "# Round-1 percentiles per host: 2 hosts"); self.assertIn("commit=" + "c" * 40, "\n".join(lines))

    def test_the_round_3_rule_can_be_applied_from_the_tables(self):
        got, _ = self.verdicts(); a, b = got["host-0"], got["host-1"]; ratio = lambda c: float(c[5].split()[0])
        both = {}
        for k in a:
            if a[k][-1] == b[k][-1] == "BETTER": both.setdefault(k[1], []).append(max(ratio(a[k]), ratio(b[k])))
        worse = {k[1] for t in (a, b) for k, c in t.items() if c[-1] == "WORSE"}
        self.assertEqual(sorted(both), ["tokio-ei1", "tokio-mimalloc", "tokio-workers1", "tokio-workers2"])
        self.assertEqual(worse & set(both), {"tokio-ei1"})                                   # the trade-off stays out
        self.assertEqual(len(both["tokio-workers1"]), len(both["tokio-workers2"]))           # a tie in cells,
        self.assertLess(min(both["tokio-workers2"]), min(both["tokio-workers1"]))            # so the ratio on the worse host decides


class Layout(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = os.path.realpath(t.name)

    def test_tarballs_of_two_rounds_stop(self):
        for i, r in enumerate((1, 2)): tgz(os.path.join(self.d, f"host-{i}", "phase1.tgz"), {f"results/round{r}/index.csv": b"x\n"})
        p = report(self.d); self.assertEqual(p.returncode, 1, p.stdout); self.assertIn("more than one round", p.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.d, "report")))

    def test_a_round_1_tarball_without_an_index_is_named(self):
        tgz(os.path.join(self.d, "host-0", "phase1.tgz"), {"results/round1/index-host1.csv": b"x\n"})
        p = report(self.d); self.assertEqual(p.returncode, 1, p.stdout); self.assertIn("host-0: no index.csv in phase1.tgz", p.stderr)


if __name__ == "__main__": unittest.main()

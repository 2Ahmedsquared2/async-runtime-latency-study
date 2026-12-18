"""configs/screening-next/*.trials and scripts/screening_next_summary.py (docs/screening-next-registration.md).
No measured number is in here: the run files are made up."""
import csv
import json
import re
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
NEXT = ROOT / "configs/screening-next"


def lines(path):
    return [l for l in path.read_text().splitlines() if l.strip() and not l.startswith("#")]


def names(path):
    return [l.split("|")[0] for l in lines(path)]


def allowed_keys(fn_name):
    src = (ROOT / "src/adapters.rs").read_text()
    body = src[src.index(f"fn {fn_name}"):]
    return set(re.findall(r'"(\w+)"', re.search(r"check\(k, &\[(.*?)\]\)", body).group(1)))


class Trials(unittest.TestCase):
    def test_compio_event_interval_values(self):
        p = NEXT / "compio-event-interval.trials"
        self.assertEqual(names(p), ["compio-base", "compio-ei128", "compio-ei256", "compio-ei512", "compio-ei1024", "compio-ei2048"])
        for l in lines(p)[1:]:
            n, _, rt, env = l.split("|")
            self.assertEqual(rt, "compio-knob")
            self.assertEqual(json.loads(env[len("ARL_KNOBS="):]), {"event_interval": int(n.rsplit("ei", 1)[1])})

    def test_glommio_preempt_values(self):
        p = NEXT / "glommio-preempt.trials"
        self.assertEqual(names(p), ["glommio-base", "glommio-preempt100us", "glommio-preempt1ms"])
        got = {l.split("|")[0]: json.loads(l.split("|")[3][len("ARL_KNOBS="):]) for l in lines(p)}
        self.assertEqual(got["glommio-preempt100us"], {"preempt_timer_us": 100})
        self.assertEqual(got["glommio-preempt1ms"], {"preempt_timer_us": 1000})
        # 10 us hangs the runtime (round 1): it is never in a screening-next file.
        for f in NEXT.glob("*.trials"):
            self.assertNotIn("preempt10us", f.read_text())

    def test_idle_only_pass_has_one_base_per_runtime(self):
        self.assertEqual(names(NEXT / "idle-only.trials"), ["tokio-base", "compio-base", "smol-base", "glommio-base", "monoio-base"])

    def test_keys_are_accepted_by_the_harness(self):
        ok = {"compio-knob": allowed_keys("compio"), "glommio-knob": allowed_keys("glommio")}
        for f in ("compio-event-interval.trials", "glommio-preempt.trials"):
            for l in lines(NEXT / f):
                n, _, rt, env = l.split("|")
                self.assertLessEqual(set(json.loads(env[len("ARL_KNOBS="):])), ok[rt], n)

    def test_a_name_means_one_line_in_every_trials_file(self):
        seen = {}
        files = [ROOT / "configs/round1/screening.trials"] + sorted(NEXT.glob("*.trials"))
        for f in files:
            for l in lines(f):
                n = l.split("|")[0]
                self.assertEqual(seen.setdefault(n, l), l, f"{n} differs in {f.name}")


def write_run(d, trial, wl, rep, p50, p99, p999, mean, count=200000, label="aws-unpinned"):
    f = d / label / trial / wl / f"rep{rep}.json"
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_text(json.dumps({"p50": p50, "p99": p99, "p999": p999, "mean": mean, "count": count}))
    return f


def write_index(d, rows, name="index-host0.csv"):
    hdr = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"
    with open(d / name, "w", newline="") as fh:
        fh.write(hdr + "\n")
        w = csv.writer(fh)
        for r in rows:
            w.writerow(r)


def row(trial, wl, rep, f, p50, p99, p999, count=200000, label="aws-unpinned"):
    return ["v", label, trial, "compio", wl, rep, "{}", p50, p99, p999, count, "h", "c", str(f), 10, "s", 1, rep, 1]


class Summary(unittest.TestCase):
    def test_mean_is_read_from_the_run_file_and_percentiles_from_the_index(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            rows = []
            for rep, mean in ((1, 100.0), (2, 300.0), (3, 200.0)):
                f = write_run(d, "compio-ei256", "spawn", rep, 1000, 4000, 9000, mean)
                rows.append(row("compio-ei256", "spawn", rep, f, 1000, 4000, 9000))
            write_index(d, rows)
            out = s.summarize(s.load(str(d)), 50, 1)
            self.assertEqual(len(out), 1)
            o = out[0]
            self.assertEqual(o["mean_ns"][0], 200.0)
            self.assertEqual(o["p99_ns"][0], 4000)
            self.assertEqual(o["p999_ns"][0], 9000)
            text = s.table(out)
            self.assertIn("mean us", text)
            self.assertIn("| compio | compio-ei256 | spawn | 3 |", text)

    def test_missing_run_file_gives_na_not_a_crash(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            write_index(d, [row("compio-ei256", "spawn", r, d / "gone.json", 1, 2, 3) for r in (1, 2, 3)])
            o = s.summarize(s.load(str(d)), 50, 1)[0]
            self.assertIsNone(o["mean_ns"][0])
            self.assertIn("n/a", s.table([o]))

    def test_low_count_keeps_p999_na_as_round_1_does(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            rows = [row("x", "spawn", r, write_run(d, "x", "spawn", r, 1, 2, 3, 2.0, 5), 1, 2, 3, 5) for r in (1, 2, 3)]
            write_index(d, rows)
            o = s.summarize(s.load(str(d)), 50, 1)[0]
            self.assertIsNone(o["p999_ns"][0])
            self.assertEqual(o["mean_ns"][0], 2.0)

    def test_two_labels_are_two_cells_not_one(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            rows = []
            for label, p99, mean in (("aws-unpinned", 200000, 50000.0), ("aws-pinned", 8000, 3000.0)):
                for rep in (1, 2, 3):
                    f = write_run(d, "tokio-base", "timer1ms", rep, 1000, p99, p99, mean, label=label)
                    rows.append(row("tokio-base", "timer1ms", rep, f, 1000, p99, p99, label=label))
            write_index(d, rows)
            out = s.summarize(s.load(str(d)), 50, 1)
            self.assertEqual(len(out), 2)
            self.assertEqual(sorted((o["p99_ns"][0], o["n"]) for o in out), [(8000, 3), (200000, 3)])
            text = s.table(out)
            self.assertIn("| aws-pinned |", text)
            self.assertIn("| aws-unpinned |", text)
            self.assertNotIn("104.0", text)

    def test_two_hosts_are_two_cells_not_one(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            for name, p99 in (("index-host0.csv", 4000), ("index-host1.csv", 9000)):
                rows = [row("x", "spawn", r, write_run(d, "x", "spawn", r, 1, p99, p99, 2.0), 1, p99, p99) for r in (1, 2, 3)]
                write_index(d, rows, name)
            out = s.summarize(s.load(str(d)), 50, 1)
            self.assertEqual(sorted(o["p99_ns"][0] for o in out), [4000, 9000])
            self.assertIn("index-host1.csv", s.table(out))

    def test_header_does_not_say_the_hosts_are_pooled(self):
        import screening_next_summary as s
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            for name, p99 in (("index-host0.csv", 4000), ("index-host1.csv", 9000)):
                rows = [row("x", "spawn", r, write_run(d, "x", "spawn", r, 1, p99, p99, 2.0), 1, p99, p99) for r in (1, 2, 3)]
                write_index(d, rows, name)
            text = s.report(str(d))
            self.assertNotIn("pooled", text)
            self.assertNotIn("interchangeable", text)
            self.assertIn("one label on one host", text)

    def test_round_1_script_is_unchanged_by_this_pass(self):
        import round1_percentiles as r1
        self.assertNotIn("mean", r1.table([]))


if __name__ == "__main__":
    unittest.main()

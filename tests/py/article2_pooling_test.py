"""B41: analyze.py never pools two labels, hosts, commits or measure windows. B43: p99.9 needs 100,000 samples in every run."""
import csv, json, os, subprocess, sys, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
S = os.path.join(ROOT, "scripts", "article2", "analyze.py")
sys.path.insert(0, os.path.dirname(S))
import analyze
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file measure_s".split()


def rows(base, **kw):
    out = []
    for r in range(1, 6):
        d = dict(version="v1", label="aws-unpinned", trial="tokio-base", runtime="tokio-knob", workload="spawn", rep=r, settings="",
                 p50_ns=100, p99_ns=base + r, p999_ns=5000, count=500000, host="x-8cpu-y", commit="c1", file="f", measure_s=10)
        d.update(kw); out.append([d[c] for c in H])
    return out


class Data(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name

    def index(self, path, data):
        f = os.path.join(self.d, path); os.makedirs(os.path.dirname(f), exist_ok=True)
        with open(f, "w", newline="") as fh: csv.writer(fh).writerows([H] + data)

    def refused(self, *words):
        rs = analyze.load([self.d])
        for fn in (analyze.summarise, analyze.winners):
            with self.assertRaises(SystemExit) as e: fn(rs, 30)
            for w in words: self.assertIn(w, str(e.exception))


class Pooling(Data):
    def test_two_labels(self):
        self.index("index.csv", rows(1000) + rows(9000, label="aws-pinned")); self.refused("label", "aws-pinned", "aws-unpinned", "--label")

    def test_two_hosts(self):
        self.index("host-0/index.csv", rows(1000)); self.index("host-1/index.csv", rows(9000)); self.refused("host-0", "host-1", "--host")

    def test_round1_file_names_carry_the_host(self):
        self.index("index-host1.csv", rows(1000)); self.index("index-host2.csv", rows(9000)); self.refused("host1", "host2")

    def test_commit_window_and_machine(self):
        for k, v in (("commit", "c2"), ("measure_s", 240), ("host", "x-4cpu-z"), ("version", "v2")):
            self.index("index.csv", rows(1000) + rows(9000, **{k: v})); self.refused(str(v))

    def test_base_arm_of_another_label(self):
        self.index("index.csv", rows(1000) + rows(9000, trial="tokio-x", label="aws-pinned")); self.refused("aws-pinned")

    def test_same_rep_twice_in_one_group(self):
        self.index("a/index.csv", rows(1000)); self.index("b/index.csv", rows(9000)); self.refused("same run", "a/index.csv", "b/index.csv")

    def test_timer_window_may_differ_from_another_workload(self):
        self.index("index.csv", rows(1000) + rows(9000, workload="timer1ms", measure_s=240))
        self.assertEqual({c["n"] for c in analyze.summarise(analyze.load([self.d]), 30).values()}, {5})

    def test_json_runs_of_two_folders(self):
        for f in ("pinned", "unpinned"):
            os.makedirs(os.path.join(self.d, f))
            with open(os.path.join(self.d, f, "smol_spawn_run1.json"), "w") as fh: json.dump({"runtime": "smol", "workload": "spawn", "p99": 5, "count": 1}, fh)
        self.refused("pinned", "unpinned")

    def test_options_select_one_label_and_one_host(self):
        for h in (0, 1): self.index(f"host-{h}/index.csv", rows(1000 + 100 * h) + rows(9000 + 100 * h, label="aws-pinned"))
        rs = analyze.select(analyze.load([self.d]), "aws-pinned", "host-1")
        self.assertEqual(analyze.summarise(rs, 30)[("tokio-base", "spawn")]["p99"]["runs"], [9101, 9102, 9103, 9104, 9105])
        out = os.path.join(self.d, "out")
        p = subprocess.run([sys.executable, S, self.d, "--out", out, "--label", "aws-pinned", "--host", "host-1"], capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        with open(os.path.join(out, "summary.md")) as fh: self.assertIn("label aws-pinned, host host-1", fh.read())
        p = subprocess.run([sys.executable, S, self.d, "--out", out, "--label", "nope"], capture_output=True, text=True)
        self.assertNotEqual(p.returncode, 0); self.assertIn("aws-pinned", p.stderr)

    def test_equal_rows_on_two_hosts_are_both_loaded(self):
        for h in (0, 1): self.index(f"host-{h}/index.csv", rows(1000))
        self.assertEqual(len(analyze.select(analyze.load([self.d]), None, "host-1")), 5)


class P999(Data):
    def cell(self, data):
        self.index("index.csv", data); return analyze.summarise(analyze.load([self.d]), 5)

    def test_one_short_run_blanks_p999(self):
        data = rows(1000); data[2][H.index("count")] = 99999; s = self.cell(data); c = s[("tokio-base", "spawn")]
        self.assertNotIn("p999", c); self.assertIn("p99", c)
        analyze.write(s, self.d, 5)
        with open(os.path.join(self.d, "summary.md")) as fh: self.assertIn("n/a (count<100000)", fh.read())

    def test_missing_count_blanks_p999(self):
        self.assertNotIn("p999", self.cell(rows(1000, count=""))[("tokio-base", "spawn")])

    def test_exactly_100000_keeps_p999(self):
        self.assertEqual(self.cell(rows(1000, count=100000))[("tokio-base", "spawn")]["p999"]["median"], 5000)

    def test_blanking_p999_leaves_every_other_number_alone(self):
        # all metrics of a cell share one random stream. With few runs two streams can give the same interval by chance,
        # so: 60 spread-out runs, and several cells (each cell has its own stream)
        def cells(count):
            rs = [{"runtime": "smol", "workload": wl, "count": count, "p50": 100 + i * i, "p99": 1000 + i ** 3, "p999": 5000 + i ** 3, "max": 9000 + i ** 4}
                  for wl in ("echo64", "spawn", "timer1ms", "wake") for i in range(60)]
            return analyze.summarise(rs, 5)
        short, full = cells(99999), cells(100000)
        for k in full:
            self.assertNotIn("p999", short[k]); self.assertIn("p999", full[k])
            self.assertEqual({m: short[k][m] for m in ("p50", "p99", "max")}, {m: full[k][m] for m in ("p50", "p99", "max")}, k)


if __name__ == "__main__": unittest.main()

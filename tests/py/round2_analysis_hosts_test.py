"""B39: round2_analysis.py must never drop or pool the runs of a second host without a word."""
import csv, os, subprocess, sys, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def row(rep, p99, commit="c1", label="aws-unpinned"):
    return ["v1", label, "tokio-base", "tokio-knob", "spawn", rep, "", 100, p99, 5000, 500000, "x-8cpu-y", commit, f"rep{rep}.json"]


class Hosts(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name

    def index(self, host, rows):
        os.makedirs(os.path.join(self.d, host)); f = os.path.join(self.d, host, "index.csv")
        with open(f, "w", newline="") as fh: csv.writer(fh).writerows([H] + rows)
        return f

    def run_it(self, *files):
        return subprocess.run([sys.executable, "scripts/round2_analysis.py", *files, "--workloads", "spawn", "--reps", "10",
                               "--out", os.path.join(self.d, "out")], cwd=ROOT, capture_output=True, text=True)

    def test_two_hosts_with_the_same_reps_stop_and_name_both_files(self):
        a = self.index("h0", [row(r, 1000 + r) for r in range(1, 6)])
        b = self.index("h1", [row(r, 9000 + r) for r in range(1, 6)])
        p = self.run_it(a, b)
        self.assertNotEqual(p.returncode, 0, p.stdout)
        self.assertIn(f"{a}:2", p.stderr); self.assertIn(f"{b}:2", p.stderr)
        self.assertEqual(p.stdout, ""); self.assertFalse(os.path.exists(os.path.join(self.d, "out")))

    def test_same_run_under_another_commit_stops(self):
        a = self.index("h0", [row(1, 1000)]); b = self.index("h1", [row(1, 9000, commit="c2")])
        p = self.run_it(a, b)
        self.assertNotEqual(p.returncode, 0, p.stdout); self.assertIn("duplicate run", p.stderr)

    def test_identical_rows_are_counted_once(self):
        rows = [row(r, 1000 + r) for r in range(1, 6)]
        p = self.run_it(self.index("phase1", rows), self.index("phase2", rows))
        self.assertEqual(p.returncode, 0, p.stderr); self.assertIn("partial 5/10", p.stdout)

    def test_different_labels_stay_separate(self):
        p = self.run_it(self.index("h0", [row(1, 1000)]), self.index("h1", [row(1, 9000, label="aws-pinned")]))
        self.assertEqual(p.returncode, 0, p.stderr); self.assertEqual(p.stdout.count("partial 1/10"), 2)


if __name__ == "__main__": unittest.main()

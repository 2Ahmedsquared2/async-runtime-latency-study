"""B40: each collected host (folder host-<i>) is its own family with its own table, never pooled; one host prints what it always did."""
import csv, os, subprocess, sys, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def rows(base, knob, label="aws-unpinned", commit="c1"):
    return [["v1", label, t, "tokio-knob", "spawn", r, "", 100, p + r, 5000, 500000, "x-8cpu-y", commit, f"{t}/rep{r}.json"]
            for t, p in (("tokio-base", base), ("tokio-x", knob)) for r in range(1, 11)]


class Hosts(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name
        with open(os.path.join(self.d, "trials"), "w") as fh: fh.write("tokio-base|b|tokio-knob|\ntokio-x|b|tokio-knob|X=1\n")

    def index(self, folder, data):
        os.makedirs(os.path.join(self.d, folder)); f = os.path.join(self.d, folder, "index.csv")
        with open(f, "w", newline="") as fh: csv.writer(fh).writerows([H] + data)
        return f

    def run_it(self, script, *files, more=()):
        return subprocess.run([sys.executable, f"scripts/{script}", *files, "--trials", os.path.join(self.d, "trials"),
                               "--workloads", "spawn", *more], cwd=ROOT, capture_output=True, text=True)

    @staticmethod
    def table(text): return [l for l in text.splitlines() if l.startswith("|")]

    def two(self): return self.index("host-0", rows(1000, 700)), self.index("host-1", rows(1000, 1500))

    def test_each_host_gets_the_table_it_would_get_alone(self):
        a, b = self.two()
        for s in ("round2_verdict.py", "round2_analysis.py"):
            both = self.run_it(s, a, b); self.assertEqual(both.returncode, 0, both.stderr)
            alone = [self.table(self.run_it(s, f).stdout) for f in (a, b)]
            self.assertNotEqual(*alone); self.assertEqual(self.table(both.stdout), alone[0] + alone[1], s)
            self.assertLess(both.stdout.index("## host-0"), both.stdout.index("## host-1"))

    def test_several_hosts_say_exploratory_and_after_the_freeze(self):
        for s in ("round2_verdict.py", "round2_analysis.py"):
            o = self.run_it(s, *self.two()).stdout if s == "round2_verdict.py" else self.run_it(s, os.path.join(self.d, "host-0/index.csv"), os.path.join(self.d, "host-1/index.csv")).stdout
            for w in ("EXPLORATORY", "after the pre-registration was frozen", "never pooled"): self.assertIn(w, o, s)
            if s == "round2_verdict.py": self.assertIn("2 families of 0.05: up to 0.10", o)

    def test_some_hosts_of_a_run_are_not_confirmatory(self):
        a, b = self.two(); c = self.index("host-2", rows(1000, 900))
        for given, left in (([a], "host-1, host-2"), ([a, c], "host-1")):
            p = self.run_it("round2_verdict.py", *given); self.assertEqual(p.returncode, 0, p.stderr)
            for w in ("confirmatory", "pre-registered"): self.assertNotIn(w, p.stdout)
            for w in ("EXPLORATORY", "3 families of 0.05: up to 0.15", f"Not given here: {left}."): self.assertIn(w, p.stdout)
            self.assertEqual(p.stdout.count("\n## host-"), len(given))
        self.assertNotIn("Not given here", self.run_it("round2_verdict.py", a, b, c).stdout)

    def test_one_host_folder_prints_the_same_bytes_as_a_plain_folder(self):
        a = self.index("host-0", rows(1000, 700)); b = self.index("plain", rows(1000, 700))
        v = [self.run_it("round2_verdict.py", f) for f in (a, b)]
        self.assertEqual(v[0].stdout, v[1].stdout); self.assertIn("BETTER", v[0].stdout); self.assertNotIn("EXPLORATORY", v[0].stdout)

    def test_duplicate_inside_one_host_still_stops(self):
        a = self.index("host-0/phase1", rows(1000, 700)); b = self.index("host-0/phase2", rows(1001, 700)); c = self.index("host-1", rows(1, 2))
        for s in ("round2_verdict.py", "round2_analysis.py"):
            p = self.run_it(s, a, b, c); self.assertNotEqual(p.returncode, 0); self.assertIn("duplicate run", p.stderr)

    def test_unclear_host_stops(self):
        a = self.index("host-0", rows(1000, 700))
        for other in ("plain", "other-run/host-0"):
            b = self.index(other, rows(1000, 1500, label="aws-pinned"))
            for s in ("round2_verdict.py", "round2_analysis.py"):
                p = self.run_it(s, a, b); self.assertNotEqual(p.returncode, 0, p.stdout); self.assertIn("host-<i>", p.stderr)

    def test_one_commit_per_label_holds_across_hosts(self):
        p = self.run_it("round2_verdict.py", self.index("host-0", rows(1, 2)), self.index("host-1", rows(1, 2, commit="c2")))
        self.assertNotEqual(p.returncode, 0); self.assertIn("more than one commit", p.stderr)

    def test_out_folder_has_one_chart_per_host(self):
        out = os.path.join(self.d, "out"); p = self.run_it("round2_analysis.py", *self.two(), more=("--out", out))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(sorted(os.listdir(out)), ["PERCENTILES.md", "p99-host-0.svg", "p99-host-1.svg"])


if __name__ == "__main__": unittest.main()

"""B42: one run present in two unpacked tarballs is one run in the article's analysis."""
import csv, os, sys, tempfile, unittest
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "scripts", "article2"))
import analyze
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def row(rep, p99):
    return ["v1", "aws", "tokio-base", "tokio-knob", "spawn", rep, "", 100, p99, 5000, 500000, "x-8cpu-y", "c1", f"rep{rep}.json"]


class DuplicateRows(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = t.name

    def index(self, folder, rows):
        os.makedirs(os.path.join(self.d, folder))
        with open(os.path.join(self.d, folder, "index.csv"), "w", newline="") as fh: csv.writer(fh).writerows([H] + rows)

    def cell(self, dirs):
        return analyze.summarise(analyze.load(dirs), 10)[("tokio-base", "spawn")]

    def test_phase1_rows_in_both_tarballs_count_once(self):
        phase1 = [row(r, 1000 + r) for r in range(1, 6)]
        self.index("phase1", phase1); self.index("phase2", phase1 + [row(6, 1006)])
        c = self.cell([self.d])
        self.assertEqual(c["n"], 6); self.assertTrue(c["placeholder"])
        self.assertEqual(sorted(c["p99"]["runs"]), [1001, 1002, 1003, 1004, 1005, 1006])

    def test_copies_under_two_data_dirs_count_once(self):
        for f in ("a", "b"): self.index(f, [row(r, 1000 + r) for r in range(1, 6)])
        self.assertEqual(self.cell([os.path.join(self.d, f) for f in ("a", "b")])["n"], 5)

    def test_rows_that_differ_are_all_loaded_but_never_pooled(self):
        # round 1 is two hosts with the same rep numbers: de-duplication keeps both, and B41 refuses to pool them in one cell
        for f, base in (("host1", 1000), ("host2", 2000)): self.index(f, [row(r, base + r) for r in range(1, 6)])
        rows = analyze.load([self.d]); self.assertEqual(len(rows), 10)
        with self.assertRaises(SystemExit): analyze.summarise(rows, 10)


if __name__ == "__main__": unittest.main()

import sys, unittest, os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "scripts"))
import round1_percentiles as r
R = lambda p: {"runtime": "x", "trial": "t", "workload": "w", "p50_ns": p, "p99_ns": p * 2, "p999_ns": p * 3}
class T(unittest.TestCase):
    def test_median_and_ci(self):
        s = r.summarize([R(str(v)) for v in (1000, 2000, 3000)], 500, 1)[0]
        self.assertEqual(s["p50_ns"][0], 2000); self.assertLessEqual(s["p50_ns"][1], 2000); self.assertGreaterEqual(s["p50_ns"][2], 2000)
        self.assertEqual(s["n"], 3)
    def test_deterministic(self):
        a = [R(str(v)) for v in (1, 5, 9, 20)]
        self.assertEqual(r.summarize(a, 200, 7), r.summarize(a, 200, 7))
    def test_table(self):
        self.assertIn("| x | t | w | 1 |", r.table(r.summarize([R("1000")], 50, 1)))
    def test_real_data(self):
        root = os.path.join(os.path.dirname(__file__), "..", "..", "results", "round1")
        s = r.summarize(r.load(root), 50, 1)
        self.assertEqual(len(s), 48)
        self.assertTrue(all(o["n"] == 10 for o in s))
        self.assertFalse(any("mimalloc" in o["key"][1] for o in s))
    def test_small_n(self):
        s = r.summarize([R("1"), R("2")], 50, 1)[0]
        self.assertIsNone(s["p50_ns"][1])
        self.assertIn("n/a", r.table([s]))
class P999(unittest.TestCase):
    def test_low_count_flagged(self):
        rows = [dict(R("1000"), count="50000") for _ in range(3)]
        s = r.summarize(rows, 50, 1)[0]
        self.assertIsNone(s["p999_ns"][0]); self.assertIn("n/a (count<100000)", r.table([s]))
    def test_high_count_kept(self):
        rows = [dict(R("1000"), count="200000") for _ in range(3)]
        self.assertIsNotNone(r.summarize(rows, 50, 1)[0]["p999_ns"][0])
    def test_edge_pinned(self):
        lo = [dict(R("1000"), count="99999") for _ in range(3)]
        hi = [dict(R("1000"), count="100000") for _ in range(3)]
        self.assertIsNone(r.summarize(lo, 50, 1)[0]["p999_ns"][0])
        self.assertIsNotNone(r.summarize(hi, 50, 1)[0]["p999_ns"][0])
    def test_any_short_run_flags(self):
        rows = [dict(R("1000"), count=c) for c in ("200000", "200000", "50000")]
        self.assertIsNone(r.summarize(rows, 50, 1)[0]["p999_ns"][0])
    def test_missing_count_na(self):
        s = r.summarize([R("1000") for _ in range(3)], 50, 1)[0]
        self.assertIsNone(s["p999_ns"][0]); self.assertIn("n/a", r.table([s]))
if __name__ == "__main__": unittest.main()

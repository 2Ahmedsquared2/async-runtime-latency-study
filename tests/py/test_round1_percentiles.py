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
if __name__ == "__main__": unittest.main()

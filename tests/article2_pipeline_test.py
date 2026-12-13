#!/usr/bin/env python3
"""Tests for scripts/article2/analyze.py: stats, placeholder gating, figures from one command."""
import json, os, subprocess, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "scripts", "article2"))
import analyze

def mk(d, rt, wl, run, p99):
    json.dump({"runtime": rt, "workload": wl, "unit": "ns", "count": 200000, "p50": p99 // 2,
               "p90": p99 // 1.5, "p99": p99, "p999": p99 * 2, "p9999": p99 * 3, "max": p99 * 4},
              open(os.path.join(d, f"{rt}_{wl}_run{run}.json"), "w"))

class T(unittest.TestCase):
    def test_median_and_ci(self):
        s = analyze.summarise([{"runtime": "a", "workload": "w", "p99": v} for v in range(1, 11)], 30)
        c = s[("a", "w")]
        self.assertEqual(c["n"], 10); self.assertEqual(c["p99"]["median"], 5.5)
        self.assertLessEqual(c["p99"]["lo"], 5.5); self.assertGreaterEqual(c["p99"]["hi"], 5.5)
        self.assertTrue(c["placeholder"])  # 10 < 30 reps

    def test_final_when_enough_reps(self):
        s = analyze.summarise([{"runtime": "a", "workload": "w", "p99": v} for v in range(30)], 30)
        self.assertFalse(s[("a", "w")]["placeholder"])

    def test_ci_none_below_5(self):
        s = analyze.summarise([{"runtime": "a", "workload": "w", "p99": 1}] * 3, 30)
        self.assertIsNone(s[("a", "w")]["p99"]["lo"])

    def test_one_command_end_to_end(self):
        with tempfile.TemporaryDirectory() as d:
            data = os.path.join(d, "data"); out = os.path.join(d, "out"); os.mkdir(data)
            for r in range(1, 11):
                mk(data, "tokio-mt", "spawn", r, 1000 + r); mk(data, "smol", "spawn", r, 2000 + r)
            subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "article2", "analyze.py"),
                            data, "--out", out, "--final-reps", "30"], check=True)
            for f in ("summary.json", "summary.md", "p99_by_cell.png", "percentile_ladder.png", "run_spread.png"):
                self.assertTrue(os.path.getsize(os.path.join(out, f)) > 0, f)
            md = open(os.path.join(out, "summary.md")).read()
            self.assertIn("PLACEHOLDER", md)
            j = json.load(open(os.path.join(out, "summary.json")))
            self.assertTrue(all(c["placeholder"] for c in j["cells"]))

if __name__ == "__main__": unittest.main()

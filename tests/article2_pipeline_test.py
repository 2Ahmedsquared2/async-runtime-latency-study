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

    def test_index_csv_ingest(self):
        with tempfile.TemporaryDirectory() as d:
            f = os.path.join(d, "index-host1.csv")
            with open(f, "w") as fh:
                fh.write("version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file\n")
                for r in range(1, 6):
                    fh.write(f'round1,aws,smol-base,smol,wake,{r},"",100,{200 + r},300,1000,h,c,x\n')
            rows = analyze.load([d])
            self.assertEqual(len(rows), 5)
            self.assertEqual((rows[0]["runtime"], rows[0]["workload"]), ("smol-base", "wake"))
            self.assertEqual(rows[0]["p99"], 201.0)
            self.assertTrue(analyze.summarise(rows, 30)[("smol-base", "wake")]["placeholder"])

    def test_knob_deltas(self):
        rows = [{"runtime": "smol-base", "workload": "w", "p99": 100.0}] * 5 + [{"runtime": "smol-x", "workload": "w", "p99": 80.0}] * 5
        kd = analyze.knob_deltas(analyze.summarise(rows, 30))
        self.assertEqual(len(kd), 1); self.assertAlmostEqual(kd[0]["pct"], -20.0); self.assertTrue(kd[0]["placeholder"])

    def _rows(self, base, knob, n):
        import random; rng = random.Random(1)
        R = [{"runtime": "smol-base", "workload": "w", "p99": base * (1 + rng.uniform(-.02, .02))} for _ in range(n)]
        return R + [{"runtime": "smol-x", "workload": "w", "p99": knob * (1 + rng.uniform(-.02, .02))} for _ in range(n)]

    def test_winner_clear_effect(self):
        w = analyze.winners(self._rows(100.0, 70.0, 30), 30)
        self.assertEqual(w[0]["verdict"], "WINNER"); self.assertFalse(w[0]["placeholder"])

    def test_not_winner_inside_noise(self):
        w = analyze.winners(self._rows(100.0, 99.0, 30), 30)
        self.assertEqual(w[0]["verdict"], "NOT A WINNER")

    def test_winner_placeholder_before_30_rep_base(self):
        w = analyze.winners(self._rows(100.0, 70.0, 10), 30)
        self.assertTrue(w[0]["verdict"].startswith("PLACEHOLDER"))


class FigPlan(unittest.TestCase):
    def test_winners_forest_figure(self):
        with tempfile.TemporaryDirectory() as d:
            W = [{"trial": "tokio-pin", "workload": "echo64", "ratio": 0.9, "ci": [0.8, 1.0], "placeholder": True, "verdict": "PLACEHOLDER NOT A WINNER"}]
            analyze.winners_figure(W, d); self.assertTrue(os.path.exists(os.path.join(d, "winners_forest.png")))

    def test_quickack_figure_without_data_is_placeholder(self):
        with tempfile.TemporaryDirectory() as d:
            ph = analyze.quickack_figure(None, d)
            self.assertTrue(ph); self.assertTrue(os.path.exists(os.path.join(d, "quickack_before_after.png")))

if __name__ == "__main__": unittest.main()

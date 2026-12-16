import csv, json, os, sys, tempfile, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "scripts"))
import sweep2_percentiles as sp

def put(root, ds, trial, wl, rep, p50, p99, p999, runtime="rt"):
    d = os.path.join(root, ds, "aws", trial, wl); os.makedirs(d, exist_ok=True)
    json.dump({"runtime": runtime, "workload": wl, "p50": p50, "p99": p99, "p999": p999},
              open(os.path.join(d, f"rep{rep}.json"), "w"))

class T(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.mkdtemp()
        for rep in range(1, 6):
            put(self.t, "pinned-full2r", "a-base", "spawn", rep, 100 + rep, 200 + rep, 300 + rep)
            put(self.t, "unpinned-full2", "a-base", "spawn", rep, 1, 2, 3)
        with open(os.path.join(self.t, "disc.csv"), "w", newline="") as f:
            w = csv.writer(f); w.writerow(["version", "trial", "workload", "rep", "file"])
            w.writerow(["full2", "a-base", "spawn", "1", "results/full2/aws/a-base/spawn/rep1.json"])
            w.writerow(["full2", "a-base", "spawn", "2", "results/full2/aws/a-base/spawn/rep2.json"])

    def test_non_full2_version_ignored(self):
        with open(os.path.join(self.t, "d2.csv"), "w", newline="") as f:
            w = csv.writer(f); w.writerow(["version", "trial", "workload", "rep", "file"])
            w.writerow(["other", "a-base", "spawn", "1", "x"])
        self.assertEqual(len(sp.load(self.t, os.path.join(self.t, "d2.csv"))), 10)

    def test_small_n_shows_na(self):
        o = {"dataset": "d", "trial": "t", "workload": "w", "n": 1}
        for k, _ in sp.KEYS: o[k] = {"median": 4400, "lo": 4400, "hi": 4400}
        self.assertIn("[n/a]", sp.table([o]))
        self.assertNotIn("4.4, 4.4", sp.table([o]))

    def test_real_data_excludes_13(self):
        r = "results/sweep2"
        if not os.path.isdir(r): self.skipTest("no data")
        n = len(__import__("glob").glob(r + "/unpinned-full2/aws/*/*/rep*.json"))
        rows = sp.load(r, r + "/DISCARDED-contaminated-index.csv")
        self.assertEqual(n - len([x for x in rows if x["dataset"] == "unpinned-full2"]), 13)

    def test_discarded_rows_excluded(self):
        rows = sp.load(self.t, os.path.join(self.t, "disc.csv"))
        unp = [r for r in rows if r["dataset"] == "unpinned-full2"]
        self.assertEqual(sorted(r["rep"] for r in unp), [3, 4, 5])
        self.assertEqual(len([r for r in rows if r["dataset"] == "pinned-full2r"]), 5)

    def test_summarize_median_and_ci_bounds(self):
        rows = sp.load(self.t, os.path.join(self.t, "disc.csv"))
        out = sp.summarize(rows, n_boot=500, seed=1)
        c = [o for o in out if o["dataset"] == "pinned-full2r"][0]
        self.assertEqual(c["n"], 5); self.assertEqual(c["p50"]["median"], 103)
        self.assertEqual(c["p99"]["median"], 203)
        for k in ("p50", "p99", "p999"):
            self.assertLessEqual(c[k]["lo"], c[k]["median"]); self.assertLessEqual(c[k]["median"], c[k]["hi"])
            self.assertGreaterEqual(c[k]["lo"], min(r[k] for r in sp.load(self.t, os.path.join(self.t, "disc.csv")) if r["dataset"] == "pinned-full2r"))

    def test_deterministic(self):
        rows = sp.load(self.t, os.path.join(self.t, "disc.csv"))
        self.assertEqual(sp.summarize(rows, 300, 7), sp.summarize(rows, 300, 7))

    def test_markdown_has_row(self):
        rows = sp.load(self.t, os.path.join(self.t, "disc.csv"))
        md = sp.table(sp.summarize(rows, 100, 1))
        self.assertIn("| pinned-full2r | a-base | spawn | 5 |", md)

if __name__ == "__main__": unittest.main()

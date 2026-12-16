import csv, io, os, subprocess, sys, tempfile, unittest
S = os.path.join(os.path.dirname(__file__), "..", "..", "scripts", "round2_combine.py")
T = """tokio-base|b|tokio-knob|ARL_KNOBS={"flavor":"mt","w":4}
tokio-w2|b|tokio-knob|ARL_KNOBS={"flavor":"mt","w":2}
tokio-w1|b|tokio-knob|ARL_KNOBS={"flavor":"mt","w":1}
tokio-mim|m|tokio-knob|ARL_KNOBS={"flavor":"mt","w":4}
tokio-slow|b|tokio-knob|ARL_KNOBS={"flavor":"ct","w":4}
smol-base|b|smol|
smol-t2|b|smol|SMOL_THREADS=2
# NOT WIRED: smol-x|b|smol|
"""
P = {"tokio-base": 100, "tokio-w2": 80, "tokio-w1": 85, "tokio-mim": 90, "tokio-slow": 120, "smol-base": 100, "smol-t2": 99}

class T2(unittest.TestCase):
    def run_it(self):
        d = tempfile.mkdtemp(); t = os.path.join(d, "t"); c = os.path.join(d, "c.csv")
        open(t, "w").write(T)
        with open(c, "w") as f:
            w = csv.writer(f); w.writerow(["trial", "workload", "p99_ns"])
            for n, v in P.items():
                for wl in ("spawn", "echo64"): w.writerow([n, wl, v])
        return subprocess.run([sys.executable, S, t, c], capture_output=True, text=True, check=True).stdout

    def test_combo(self):
        o = self.run_it()
        self.assertIn('tokio-combo|m|tokio-knob|ARL_KNOBS={"flavor":"mt","w":2}', o)
        self.assertIn("dropped (conflict): tokio-w1", o)
        self.assertNotIn("tokio-slow", o)
        self.assertNotIn("smol-t2", o)
        self.assertIn("smol-base|b|smol|", o)

    def test_two_rows_for_one_pair_stop(self):
        sys.path.insert(0, os.path.dirname(S)); import round2_combine as c
        rows = [{"trial": "tokio-base", "workload": "spawn", "p99_ns": p} for p in (100, 50)]
        with self.assertRaises(SystemExit) as e: c.winners({}, rows, 0.05, 2)
        self.assertIn("tokio-base", str(e.exception)); self.assertIn("spawn", str(e.exception))

if __name__ == "__main__":
    unittest.main()

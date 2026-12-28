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

    def _short(self):
        """smol-x is no better than its base over 30 runs, and only its 6 fastest are left. smol-y has all 30."""
        R = [{"runtime": t, "workload": "w", "p99": m * ((86 if i < 6 else 100) + i / 10)} for t, m in (("smol-base", 1), ("smol-x", 1.016), ("smol-y", 1.0)) for i in range(30)]
        return R, [r for i, r in enumerate(R) if not 36 <= i < 60]

    def test_a_trial_with_missing_runs_keeps_its_verdict_and_gets_a_warning(self):
        whole, left = self._short()
        self.assertEqual([(w["verdict"], "warning" in w) for w in analyze.winners(whole, 30)], [("NOT A WINNER", False)] * 2)
        x, y = sorted(analyze.winners(left, 30), key=lambda w: w["trial"])
        self.assertEqual((x["verdict"], x["n"], x["warning"]), ("WINNER", (6, 30), "6 runs against 30: the missing ones may be the slow ones"))
        self.assertNotIn("warning", y)

    def test_a_trial_and_its_base_that_are_equally_short_are_named_beside_a_fuller_trial(self):
        whole, _ = self._short()
        by = {w["trial"]: w.get("warning") for w in analyze.winners([r for i, r in enumerate(whole) if i % 30 < 6 or r["runtime"] == "smol-y"], 30)}
        self.assertEqual(by, {"smol-x": "6 runs against 6, and another trial has 30: the missing ones may be the slow ones", "smol-y": "30 runs against 6: the missing ones may be the slow ones"})

    def test_missing_runs_stand_on_stdout_and_beside_the_row_of_the_figure(self):
        from unittest import mock
        whole, left = self._short()
        for rows, n in ((whole, 0), (left, 1)):
            with tempfile.TemporaryDirectory() as d:
                data = os.path.join(d, "data"); out = os.path.join(d, "out"); os.mkdir(data); k = {}
                for r in rows: k[r["runtime"]] = i = k.get(r["runtime"], 0) + 1; mk(data, r["runtime"], "spawn", i, r["p99"])
                p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "article2", "analyze.py"), data, "--out", out], capture_output=True, text=True, check=True)
                self.assertEqual([l for l in p.stdout.splitlines() if "WARNING" in l], ["WARNING: smol-x in spawn: 6 runs against 30: the missing ones may be the slow ones"][:n])
                fig = mock.Mock(); ax = mock.Mock()
                with mock.patch.object(analyze.plt, "subplots", return_value=(fig, ax)), mock.patch.object(analyze.plt, "close"):
                    analyze.winners_figure(json.load(open(os.path.join(out, "winners.json"))), d)
                self.assertEqual(sorted(ax.set_yticklabels.call_args[0][0]), ["smol-x / spawn" + " (6 runs against 30)" * n, "smol-y / spawn"])

    def _said(self, by_host, *more):
        """The lines on missing pairs that analyze.py prints for these cells, {host: [(trial, workload)]}, without their explanation."""
        with tempfile.TemporaryDirectory() as d:
            for host, cells in by_host.items():
                data = os.path.join(d, "data", host, "lab"); os.makedirs(data)
                for t, wl in cells:
                    for i in range(1, 7): mk(data, t, wl, i, 1000 + i)
            p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "article2", "analyze.py"), os.path.join(d, "data"), "--out", os.path.join(d, "out"), *more], capture_output=True, text=True, check=True)
            return [l.split(". ")[0] for l in p.stdout.splitlines() if l.startswith(("WARNING", "Not checked"))]

    def test_a_trial_that_is_missing_in_one_workload_is_named(self):
        """Lost when another host has it. When none has, it may never have been planned, and the input does not tell."""
        whole = [(t, wl) for t in ("smol-base", "smol-x") for wl in ("spawn", "wake")]
        for lost in (("smol-x", "wake"), ("smol-base", "wake")):
            left = [c for c in whole if c != lost]
            self.assertEqual(self._said({"host-0": left, "host-1": whole}, "--host", "host-0"), ["WARNING: no runs of " + " in ".join(lost)])
            self.assertEqual(self._said({"host-0": left, "host-1": left}, "--host", "host-0"), ["Not checked, whether runs are missing: the input has none of " + " in ".join(lost)])
        self.assertEqual(self._said({"host-0": whole}), [])

    def test_a_trial_that_lost_every_workload_on_a_host_is_named(self):
        """No cell of it is left on that host, so only the other host shows that it was there."""
        whole = [(t, wl) for t in ("smol-base", "smol-x", "smol-y") for wl in ("spawn", "wake")]
        for lost in ("smol-x", "smol-base"):
            left = [c for c in whole if c[0] != lost]
            self.assertEqual(self._said({"host-0": left, "host-1": whole}, "--host", "host-0"), [f"WARNING: no runs of {lost} in spawn, {lost} in wake"])

    def test_a_trial_of_another_label_is_not_missing(self):
        """Two labels may have other trials by plan. Under the same label, another host shows that it was there."""
        for hosts, n in ((("host-0",), 0), (("host-0", "host-1"), 1)):
            with tempfile.TemporaryDirectory() as d:
                for host in hosts:
                    os.makedirs(os.path.join(d, "data", host))
                    with open(os.path.join(d, "data", host, "index.csv"), "w") as fh:
                        fh.write("version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file\n")
                        for label, t in (("a", "smol-base"), ("a", "smol-x"), ("b", "smol-base"), ("b", "smol-y")) + ((("a", "smol-z"),) if host == "host-1" else ()):
                            for r in range(1, 7): fh.write(f'round1,{label},{t},smol,wake,{r},"",100,{200 + r},300,1000,{host},c,x\n')
                p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "article2", "analyze.py"), os.path.join(d, "data"), "--out", os.path.join(d, "out"), "--label", "a", "--host", "host-0"], capture_output=True, text=True, check=True)
                self.assertEqual([l.split(". ")[0] for l in p.stdout.splitlines() if l.startswith(("WARNING", "Not checked"))], ["WARNING: no runs of smol-z in wake"][:n])

    def test_a_base_without_a_pair_is_not_missing(self):
        """No pair needs uring-base, so Holm is over all of them where it did not run."""
        self.assertEqual(self._said({"host-0": [("smol-base", "spawn"), ("smol-x", "spawn"), ("smol-base", "echo64"), ("smol-x", "echo64"), ("uring-base", "echo64")]}), [])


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

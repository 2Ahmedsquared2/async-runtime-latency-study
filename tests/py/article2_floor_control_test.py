"""floor is a control: never ranked, never a winner or knob delta, shown only as a labelled reference."""
import json, os, sys, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
sys.path.insert(0, os.path.join(ROOT, "scripts", "article2"))
import analyze


def mk(d, rt, wl, run, p99):
    json.dump({"runtime": rt, "workload": wl, "unit": "ns", "count": 200000, "p50": p99 // 2,
               "p90": p99, "p99": p99, "p999": p99 * 2, "p9999": p99 * 3, "max": p99 * 4},
              open(os.path.join(d, f"{rt}_{wl}_run{run}.json"), "w"))


class FloorControl(unittest.TestCase):
    def test_controls_set_names_floor(self):
        self.assertEqual(analyze.CONTROLS, {"floor"})

    def test_floor_run_is_never_a_runtime_row_winner_or_delta(self):
        with tempfile.TemporaryDirectory() as d:
            data, out = os.path.join(d, "data"), os.path.join(d, "out")
            os.mkdir(data); os.mkdir(out)
            for r in range(1, 6):
                mk(data, "tokio-mt", "spawn", r, 5000 + r)
                mk(data, "smol-base", "spawn", r, 4000 + r)
                mk(data, "smol-x", "spawn", r, 3000 + r)
                mk(data, "floor", "spawn", r, 100 + r)
            rows = analyze.load([data])
            s = analyze.summarise(rows, 30)
            analyze.write(s, out, 30)
            seen, orig = [], analyze.colors
            analyze.colors = lambda rts: (seen.append(list(rts)), orig(rts))[1]
            try:
                analyze.figures(s, out)
            finally:
                analyze.colors = orig
            self.assertTrue(seen, "figures did not pick colours for its runtimes")
            for rts in seen:
                self.assertNotIn("floor", rts, "floor got a runtime colour, so it is drawn as a runtime")
            md = open(os.path.join(out, "summary.md")).read()
            runtime_rows = [ln for ln in md.splitlines()
                            if ln.startswith("| ") and not ln.startswith("| runtime") and not ln.startswith("|---")]
            self.assertTrue(runtime_rows, md)
            for ln in runtime_rows:
                self.assertNotEqual(ln.split("|")[1].strip(), "floor", md)
            self.assertIn("floor", md)
            self.assertRegex(md, r"floor.*control|control.*floor")
            winners = analyze.winners(rows, 30)
            self.assertTrue(all(w.get("trial") not in analyze.CONTROLS for w in winners), winners)
            deltas = analyze.knob_deltas(s)
            self.assertTrue(all(dlt.get("trial") not in analyze.CONTROLS for dlt in deltas), deltas)
            for name in ("p99_by_cell.png", "percentile_ladder.png", "run_spread.png"):
                self.assertTrue(os.path.getsize(os.path.join(out, name)) > 0, name)


if __name__ == "__main__":
    unittest.main()

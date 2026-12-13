import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import round1_trials as r1  # noqa: E402

CATALOG = json.loads((ROOT / "configs/round1/knobs.json").read_text())


def allowed_keys(fn_name):
    src = (ROOT / "src/adapters.rs").read_text()
    body = src[src.index(f"fn {fn_name}"):]
    return set(re.findall(r'"(\w+)"', re.search(r"check\(k, &\[(.*?)\]\)", body).group(1)))


class Round1Trials(unittest.TestCase):
    def test_about_15_knobs_per_runtime(self):
        for rt in CATALOG["baselines"]:
            n = sum(k["rt"] == rt for k in CATALOG["knobs"])
            self.assertGreaterEqual(n, 8, rt)

    def test_each_trial_changes_one_thing(self):
        for k in CATALOG["knobs"]:
            changes = len(k["set"]) + ("env" in k) + ("binary" in k)
            self.assertEqual(changes, 1, k["name"]) if k["wired"] else None

    def test_names_unique_and_documented(self):
        names = [(k["rt"], k["name"]) for k in CATALOG["knobs"]]
        self.assertEqual(len(names), len(set(names)))
        for k in CATALOG["knobs"]:
            self.assertTrue(k["why"] and k["source"], k["name"])

    def test_compio_keys_are_accepted_by_harness(self):
        ok = allowed_keys("compio")
        for k in CATALOG["knobs"]:
            if k["rt"] == "compio" and k["wired"]:
                self.assertLessEqual(set(k["set"]), ok, k["name"])

    def test_tokio_keys_are_accepted_by_harness(self):
        src = (ROOT / "src/tuned_rt.rs").read_text()
        for k in CATALOG["knobs"]:
            if k["rt"] == "tokio" and k["wired"]:
                for key in k["set"]:
                    self.assertIn(f'"{key}"', src, k["name"])

    def test_unwired_are_comments(self):
        lines = r1.trial_lines(CATALOG)
        for k in CATALOG["knobs"]:
            tag = f"{k['rt']}-{k['name']}|"
            hit = [l for l in lines if tag in l]
            self.assertEqual(len(hit), 1)
            self.assertEqual(hit[0].startswith("#"), not k["wired"])

    def test_smol_rejects_arl_knobs(self):
        bad = {"baselines": {"smol": {"runtime": "smol", "knobs": None}},
               "knobs": [{"rt": "smol", "name": "x", "set": {"a": 1}, "wired": True}]}
        with self.assertRaises(ValueError):
            r1.trial_lines(bad)

    def test_cli_output_parses_as_trials(self):
        out = subprocess.run([sys.executable, str(ROOT / "scripts/round1_trials.py")],
                             capture_output=True, text=True, check=True).stdout
        for l in out.splitlines():
            if not l.startswith("#"):
                self.assertEqual(len(l.split("|")), 4, l)


if __name__ == "__main__":
    unittest.main()

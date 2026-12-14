"""A collected round-2 run, raw or unpacked, stays out of git; the report folder does not."""
import os, shutil, subprocess, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


class Ignore(unittest.TestCase):
    def test_collected_runs_are_ignored_and_the_report_is_not(self):
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True); shutil.copy(os.path.join(ROOT, ".gitignore"), d)
            run = "results/round2/art2-r2-1-2"
            raw = [f"{run}/host-0/phase1.tgz", f"{run}/host-0/trials/a.json", f"{run}/unpacked/host-0/phase1/results/round2/index.csv",
                   f"{run}/report/PERCENTILES.md", "results/round2/renamed-run/host-0/phase1.tgz",
                   "results/round1/art2-r1-1-2/host-0/phase1.tgz", "results/round1/art2-r1-1-2/unpacked/host-0/phase1/results/round1/index.csv"]
            kept = ["results/round2/report/PERCENTILES.md", "results/round2/report/p99.svg", "results/round1/index-host1.csv"]
            p = subprocess.run(["git", "-C", d, "check-ignore", *raw, *kept], capture_output=True, text=True)
            self.assertEqual(p.stdout.split(), raw, p.stderr)


if __name__ == "__main__": unittest.main()

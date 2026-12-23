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

    def test_the_published_comparison_is_tracked_and_what_collect_leaves_beside_it_is_not(self):
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True); shutil.copy(os.path.join(ROOT, ".gitignore"), d)
            run, other = "results/comparison/art2-rcmp-1797662893-4931", "results/comparison/art2-rcmp-1-2"
            raw = [f"{run}/host-0/phase1.tgz", f"{run}/host-0/partial.tgz", f"{run}/host-0/DONE", f"{run}/host-0/trials/a.json", f"{run}/partial-host-1/DONE",
                   f"{run}/art2-rcmp-1797662893-4931.state", f"{run}/bench.log", f"{run}/results.tgz", f"{run}/host-0/phase2/a.log", f"{run}/host-0/phase2/x.tgz",
                   f"{run}/host-0/phase2/aws-pinned/a.log", f"{run}/host-0/phase2/aws-pinned/smol-base/spawn/x.tgz", f"{run}/report/x.zip",
                   f"{run}/unpacked/host-0/phase2/results/comparison/index.csv", f"{other}/host-0/phase2/index.csv", f"{other}/report/VERDICTS.md"]
            kept = [f"{run}/{f}" for f in ("NOTE.md", "SHA256SUMS", "hosts_launched", "report/PERCENTILES.md", "report-aa/VERDICTS.md", "report/p99-host-0.svg", "host-2/phase2/index.csv",
                                           "host-2/phase2/tune.txt", "host-2/phase2/order-aws-pinned-seed1.txt", "host-0/phase2/aws-pinned/smol-base/spawn/rep1.err",
                                           "host-0/phase2/aws-pinned/smol-base/spawn/rep1.json")]
            p = subprocess.run(["git", "-C", d, "check-ignore", *raw, *kept], capture_output=True, text=True)
            self.assertEqual(p.stdout.split(), raw, p.stderr)


if __name__ == "__main__": unittest.main()

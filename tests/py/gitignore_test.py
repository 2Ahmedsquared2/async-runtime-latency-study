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
            raw += [f"{run}/host-0/phase2/aws-pinned/smol-base/spawn/report-x.json"]
            p = subprocess.run(["git", "-C", d, "check-ignore", *raw, *kept], capture_output=True, text=True)
            self.assertEqual(p.stdout.split(), raw, p.stderr)

    def test_of_a_throughput_run_only_what_is_published_can_be_added(self):
        """With a plain `git add` of everything, as a person would do it."""
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True); shutil.copy(os.path.join(ROOT, ".gitignore"), d)
            top, run = "results/throughput", "results/throughput/art2-rtput-1700000000-1"
            raw = [f"{run}/{f}" for f in ("art2-rtput-1700000000-1.state", "bench.log", "results.tgz", "x.zip", "host-0/phase1.tgz", "host-0/partial.tgz", "host-0/DONE", "host-0/STARTED",
                   "host-0/bench.log", "host-0/x.state", "host-0/trials/smol-base/echo64r/rep1.json", "partial-host-1/DONE", "unpacked/host-0/phase1/results/throughput/host-0.jsonl",
                   "unpacked/host-0/results/throughput/host-0.jsonl", "report/bench.log", "report/x.state", "report/x.tgz", "figures/x.log", "figures/x.state", "figures/deep/c10.svg", "host-0/host-0.jsonl.gz")]
            # a folder whose name fits the rule of a file
            raw += [f"{run}/{f}" for f in ("x.md/a.state", "SHA256SUMS2/a.log", "hosts_launched.d/a.log", "report/x.md/a.tgz", "figures/c10-x.svg/a.log", "host-0/host-a.jsonl/b.tgz", "host-0/order-tput-x.txt/a.log")]
            raw += [f"{top}/art2-rtput-1-2/NOTE.md/a.state", f"{top}/art2-rtput-1-2/hosts_launched/a.log", f"{top}/art2-rtput-1-2/host-0/env.txt/a.log", "elsewhere/x.state"]
            raw += [f"results/comparison/art2-rcmp-1797662893-4931/{f}" for f in ("NOTE.md/a.state", "report/VERDICTS.md/a.log", "report/p99-host-0.svg/a.tgz", "host-0/phase1/env.txt/a.log")]
            raw += [f"{top}/bench.log", f"{top}/x.state", f"{top}/x.tgz", f"{top}/renamed/host-0/phase1.tgz", f"{top}/renamed/x.state"]
            kept = [f"{run}/{f}" for f in ("NOTE.md", "SHA256SUMS", "hosts_launched", "t1-echo64r.md", "nagle-echo4kr.md", "report/t1-echo64r.md", "host-0/host-0.jsonl", "host-1/host-1.jsonl",
                    "host-0/env.txt", "host-0/status.txt", "host-0/order-tput-seed1.txt", "figures/c10-echo64r-host-0.svg", "figures/c10-echo64r-host-0.png", "figures/c11-echo4kr.svg")]
            for f in raw + kept:
                os.makedirs(os.path.dirname(os.path.join(d, f)), exist_ok=True); open(os.path.join(d, f), "w").close()
            subprocess.run(["git", "-C", d, "add", "."], check=True)
            p = subprocess.run(["git", "-C", d, "ls-files"], capture_output=True, text=True, check=True)
            self.assertEqual(sorted(p.stdout.split()), sorted([".gitignore", *kept]))


if __name__ == "__main__": unittest.main()

"""B46: the round-1 report header states what is in the rows, not what an earlier run looked like."""
import csv, os, sys, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import round1_percentiles as r


class Header(unittest.TestCase):
    def head(self, hosts, reps, count, label="lab", note=False):
        with tempfile.TemporaryDirectory() as d:
            for h in range(1, hosts + 1):
                with open(os.path.join(d, f"index-host{h}.csv"), "w", newline="") as fh:
                    w = csv.writer(fh); w.writerow("label runtime trial workload rep p50_ns p99_ns p999_ns count commit".split())
                    for wl, c in count.items():
                        for k in range(reps): w.writerow([label, "x", "t", wl, k, 1, 2, 3, c, "abc"])
            if note: open(os.path.join(d, "NOTE.md"), "w").close()
            return r.header(r.load(d), note=os.path.exists(os.path.join(d, "NOTE.md")))

    def test_hosts_reps_label_commit_come_from_the_rows(self):
        h = self.head(3, 4, {"wake": 200000})
        self.assertIn("(lab, 3 hosts, n=12 per cell)", h); self.assertIn("commit abc", h)
        for old in ("AWS", "2 hosts", "n=10", "mimalloc", "echo64", "timer1ms", "NOTE.md"): self.assertNotIn(old, h)

    def test_one_host_is_not_called_pooled(self):
        h = self.head(1, 5, {"wake": 200000}); self.assertIn("1 host, n=5", h); self.assertNotIn("pooled", h)

    def test_low_sample_workloads_come_from_the_counts(self):
        h = self.head(2, 5, {"wake": 5, "spawn": 200000}); self.assertIn("wake (1 of 1 cells)", h); self.assertNotIn("spawn", h)

    def test_note_is_named_only_when_present(self):
        self.assertIn("NOTE.md", self.head(1, 5, {"wake": 5}, note=True))

    def test_committed_data(self):
        self.assertIn("(aws, 2 hosts, n=10 per cell)", r.header(r.load(os.path.join(ROOT, "results", "round1"))))


if __name__ == "__main__": unittest.main()

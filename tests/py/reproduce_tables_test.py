"""scripts/reproduce_tables.sh scores a published comparison run again and compares the tables with the published ones. The run is made up,
goes through round2_all.sh and publish_results.sh as a real one does, and no measured number is in here. The scripts run in a copy of
scripts/ and configs/, with a shorter trials file, to keep the test short."""
import csv, glob, json, os, shutil, subprocess, sys, tempfile, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import round3_path_test as r3
from publish_results_test import BUCKET, NOREPLY, PRIVATE, files, git, write

ROOT, ID = r3.r1.ROOT, "art2-rcmp-1-1"
KEPT = ("smol-base|", "smol-final|", "smol-aa|", "tokio-base|", "# contrast: smol-final|smol-base")   # tokio-base is the baseline of the percentiles


class Reproduce(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        t = tempfile.TemporaryDirectory(); cls.addClassCleanup(t.cleanup); cls.top = top = os.path.realpath(t.name); cls.copy = os.path.join(top, "repo")
        for d in ("scripts", "configs"): shutil.copytree(os.path.join(ROOT, d), os.path.join(cls.copy, d), ignore=shutil.ignore_patterns("__pycache__"))
        trials = os.path.join(cls.copy, "configs/comparison/trials"); aa = os.path.join(cls.copy, "configs/comparison/aa.trials")
        for f, keep in ((trials, KEPT), (aa, ("smol-", "# contrast: smol-"))):
            with open(f) as fh: lines = [l for l in fh if l.startswith(keep)]
            with open(f, "w") as fh: fh.writelines(lines)
        run = os.path.join(top, "collected", ID)
        for i in (0, 1): r3.host(run, i, "comparison", r3.active(trials), {("smol-final", "spawn"): (.70, .72)})
        r3.launched(run); p = cls.bash("scripts/round2_all.sh", run)
        if p.returncode: raise AssertionError(p.stderr[-2000:])
        state, values = os.path.join(top, "state"), os.path.join(top, "values")
        write(state, f"RUN_ID={ID}\nRESULTS_BUCKET={BUCKET}\n"); write(values, "\n".join(PRIVATE) + "\n"); os.chmod(values, 0o600)
        cls.published = {}
        for name, more in (("short", ["--leave-out-repeated-phases"]), ("whole", [])):
            d = os.path.join(top, name); subprocess.run(["git", "init", "-q", "-b", "results-test", d], check=True)
            for k, v in (("user.name", "made up"), ("user.email", NOREPLY), ("commit.gpgsign", "false")): git(d, "config", k, v)
            p = cls.bash("scripts/publish_results.sh", run, d, "--state", state, "--private-values", values, *more)
            if p.returncode: raise AssertionError(p.stderr[-2000:])
            cls.published[name] = os.path.join(d, "results/comparison", ID)

    @classmethod
    def bash(cls, script, *args, cwd=None): return subprocess.run(["bash", os.path.join(cls.copy, script), *args], cwd=cwd or cls.copy, capture_output=True, text=True)

    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = os.path.realpath(t.name); self.run = os.path.join(self.d, "results/comparison", ID)

    def take(self, name): shutil.copytree(self.published[name], self.run)

    def change(self, name, old, new, sums=True):
        """Edits a published file; with sums, SHA256SUMS is made to fit, so that only the scoring can notice."""
        f = os.path.join(self.run, name)
        with open(f) as fh: text = fh.read()
        self.assertIn(old, text)
        with open(f, "w") as fh: fh.write(text.replace(old, new, 1))
        if sums: self.sums()

    def sums(self):
        names = [f for f in files(self.run) if f != "SHA256SUMS"]
        out = subprocess.run(["shasum", "-a", "256", *names], cwd=self.run, check=True, capture_output=True).stdout
        with open(os.path.join(self.run, "SHA256SUMS"), "wb") as fh: fh.write(out)

    def reproduce(self, cwd=None): return self.bash("scripts/reproduce_tables.sh", self.run, cwd=cwd)

    def fails(self, *says):
        p = self.reproduce(); self.assertEqual(p.returncode, 1, p.stdout + p.stderr); self.assertNotIn("REPRODUCED", p.stdout)
        for s in says: self.assertIn(s, p.stdout + p.stderr)

    def test_the_report_that_is_published_was_made_by_the_run_that_is_published(self):
        with open(os.path.join(self.published["short"], "report/VERDICTS.md")) as fh: self.assertRegex(fh.read(), r"\| smol-final \| smol-base \| spawn \|.*BETTER")

    def test_a_run_without_its_repeated_phases_gives_the_same_tables_and_the_checksum_line_is_explained(self):
        self.take("short"); self.assertFalse(glob.glob(self.run + "/host-*/phase1")); before = files(self.run); p = self.reproduce(cwd=self.d)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr); self.assertIn("REPRODUCED", p.stdout); self.assertEqual(files(self.run), before)
        for w in ("index_sha256", "not compared", "report/VERDICTS.md", "report-aa/VERDICTS.md", "report/p99-host-0.svg"): self.assertIn(w, p.stdout)

    def test_a_whole_run_gives_the_same_bytes(self):
        self.take("whole"); p = self.reproduce(); self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("byte for byte", p.stdout); self.assertNotIn("not compared", p.stdout)

    def test_the_checksum_line_is_not_excused_when_every_phase_is_there(self):
        self.take("whole")
        with open(os.path.join(self.run, "report/PERCENTILES.md")) as fh: sha = fh.read().split("index_sha256=")[1][:12]
        self.change("report/PERCENTILES.md", sha, "0" * 12); self.fails("index_sha256")

    def test_another_number_in_a_published_table_is_found(self):
        for name, old, new in (("report/VERDICTS.md", "BETTER", "WORSE"), ("report-aa/VERDICTS.md", "smol-aa", "smol-ab"), ("report/PERCENTILES.md", "seed=20261211", "seed=1"),
                               ("report/p99-host-1.svg", "<rect", "<rekt")):
            with self.subTest(name): self.take("short"); self.change(name, old, new); self.fails(name); shutil.rmtree(self.run)

    def test_another_measured_number_is_found(self):
        self.take("short"); f = os.path.join(self.run, "host-1/phase2/index.csv")
        with open(f, newline="") as fh: rows = list(csv.reader(fh))
        for r in rows[1:]: r[8] = str(int(r[8]) * 2) if r[2] == "smol-final" else r[8]
        with open(f, "w", newline="") as fh: csv.writer(fh, lineterminator="\n").writerows(rows)
        self.sums(); self.fails("report/VERDICTS.md")

    def test_the_cpu_table_is_made_from_the_json_files_and_compared(self):
        self.take("short"); p = self.reproduce(); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn("No CPU table is published with this run", p.stdout)
        for f in glob.glob(self.run + "/host-*/phase*/aws-*/*/*/rep*.json"):   # the made-up run files have no CPU time
            with open(f) as fh: r = json.load(fh)
            with open(f, "w") as fh: json.dump({**r, "cpu_ms": 1500, "count": 1000, "p99": 9}, fh)
        self.sums(); table = os.path.join(self.d, "results/tables", ID + "-cpu.csv"); os.makedirs(os.path.dirname(table), exist_ok=True)   # beside the run, not beside the script
        with open(table, "w") as fh: subprocess.run([sys.executable, os.path.join(self.copy, "scripts/latency_tables.py"), "cpu", self.run], stdout=fh, check=True)
        p = self.reproduce(); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn(f"byte for byte: results/tables/{ID}-cpu.csv", p.stdout)
        with open(table) as fh: text = fh.read()
        self.assertIn(",1500", text); write(table, text.replace(",1500", ",1501", 1)); self.fails("-cpu.csv differs")

    def test_a_report_that_is_not_there_or_that_is_one_too_many_is_found(self):
        self.take("short"); shutil.rmtree(os.path.join(self.run, "report-aa")); self.sums(); self.fails("report-aa")
        shutil.rmtree(self.run); self.take("short"); write(os.path.join(self.run, "report/more.md"), "x\n"); self.sums(); self.fails("more.md")

    def test_a_file_that_does_not_fit_its_checksum_stops_it_first(self):
        self.take("short"); self.change("host-0/phase2/env.txt", "sha=", "sha =", sums=False); self.fails("SHA256SUMS")

    def test_a_file_that_is_not_listed_is_found(self):
        self.take("short"); write(os.path.join(self.run, "host-0/phase2/unlisted.txt"), "x\n"); self.fails("host-0/phase2/unlisted.txt", "not listed")

    def test_a_host_that_is_gone_is_found(self):
        self.take("short"); shutil.rmtree(os.path.join(self.run, "host-1")); self.sums(); self.fails("host-1")

    def test_what_is_not_a_published_comparison_is_refused(self):
        for a in ([], [self.d], [os.path.join(self.d, "nothing")], ["a", "b"]):
            with self.subTest(a): p = self.bash("scripts/reproduce_tables.sh", *a); self.assertEqual(p.returncode, 64, p.stdout + p.stderr); self.assertTrue(p.stderr)


if __name__ == "__main__": unittest.main()

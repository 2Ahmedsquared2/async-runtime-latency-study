"""B44: collected phase*.tgz to the analysis in one step; nothing is written outside the target and no tarball is touched."""
import csv, glob, hashlib, io, json, os, random, shutil, subprocess, sys, tarfile, tempfile, unittest
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()


def index(label, base, reps=range(1, 11)):
    return [["round2", label, "tokio-base", "tokio-knob", "spawn", r, "", 100, base + r, 5000, 500000, "x-8cpu-y", "c1", f"{label}/rep{r}.json"] for r in reps]


def text(rows):
    s = io.StringIO(); csv.writer(s).writerows([H] + rows); return s.getvalue().encode()


class Unpack(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = os.path.realpath(t.name); self.run_dir = os.path.join(self.d, "run")

    def tgz(self, host, phase, members):
        f = os.path.join(self.run_dir, host, f"{phase}.tgz"); os.makedirs(os.path.dirname(f), exist_ok=True)
        with tarfile.open(f, "w:gz") as t:
            for name, data, kind in members:
                m = tarfile.TarInfo(name); m.type = kind
                if kind == tarfile.REGTYPE: m.size = len(data); t.addfile(m, io.BytesIO(data))
                else: m.linkname = data; t.addfile(m)
        return f

    def good(self, host, base):
        one = index("aws-unpinned", base)
        for phase, rows in (("phase1", one), ("phase2", one + index("aws-pinned", base + 500))):
            self.tgz(host, phase, [("results/round2/index.csv", text(rows), tarfile.REGTYPE)])

    def unpack(self): return subprocess.run([sys.executable, "scripts/round2_unpack.py", self.run_dir], cwd=ROOT, capture_output=True, text=True)
    def all(self, d): return subprocess.run(["bash", "scripts/round2_all.sh", d], cwd=ROOT, capture_output=True, text=True, env={**os.environ, "CONFIRM_LAUNCH": "no"})

    def state(self):
        return {f: (hashlib.sha256(open(f, "rb").read()).hexdigest(), os.stat(f).st_mtime_ns)
                for h in sorted(os.listdir(self.run_dir)) if h.startswith("host-") for f in [os.path.join(self.run_dir, h, p) for p in os.listdir(os.path.join(self.run_dir, h))]}

    def test_one_step_counts_phase1_once_and_keeps_tarballs(self):
        self.good("host-0", 1000); self.good("host-1", 2000); before = self.state()
        for _ in range(2):  # a second run reuses what is unpacked
            p = self.all(self.run_dir); self.assertEqual(p.returncode, 0, p.stderr)
            got = [l.split("|")[4].strip() for l in p.stdout.splitlines() if "| tokio-base | spawn |" in l]
            self.assertEqual(got, ["ok"] * 4, p.stdout); self.assertNotIn("DRY RUN", p.stdout); self.assertIn("## host-1", p.stdout)
        self.assertEqual(self.state(), before)

    def test_a_tarball_without_an_index_stops_and_names_the_host(self):
        for phases in (("phase1", "phase2"), ("phase2",)):
            with self.subTest(phases):
                shutil.rmtree(self.run_dir, ignore_errors=True); self.good("host-0", 1000); self.good("host-1", 2000)
                for ph in phases: self.tgz("host-1", ph, [("results/round2/status.txt", b"exit=1", tarfile.REGTYPE)])
                p = self.all(self.run_dir); self.assertNotEqual(p.returncode, 0, p.stdout)
                for ph in phases: self.assertIn(f"host-1: no index.csv in {ph}.tgz", p.stderr)
                self.assertNotIn("host-0", p.stderr); self.assertFalse(os.path.exists(os.path.join(self.run_dir, "report")))

    def test_phase1_rows_are_not_doubled_by_the_verdict_or_the_article(self):
        self.good("host-0", 1000); self.assertEqual(self.unpack().returncode, 0)
        u = os.path.join(self.run_dir, "unpacked", "host-0"); fs = [os.path.join(u, p, "results/round2/index.csv") for p in ("phase1", "phase2")]
        p = subprocess.run([sys.executable, "scripts/round2_verdict.py", *fs, "--workloads", "spawn"], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr); self.assertIn("0/10", p.stdout); self.assertNotIn("0/20", p.stdout)
        sys.path.insert(0, os.path.join(ROOT, "scripts", "article2")); import analyze
        self.assertEqual(len(analyze.load([os.path.join(self.run_dir, "unpacked")])), 20)

    def test_bad_members_are_refused_and_leave_nothing(self):
        F, out = tarfile.REGTYPE, os.path.join(self.d, "evil")
        bad = {"absolute": [(out, b"x", F)], "dotdot": [("../../../../../evil", b"x", F)], "inner dotdot": [("a/../../evil", b"x", F)],
               "symlink out": [("l", self.d, tarfile.SYMTYPE), ("l/evil", b"x", F)], "hard link": [("l", "/etc/hosts", tarfile.LNKTYPE)],
               "pipe": [("p", "", tarfile.FIFOTYPE)]}
        for name, members in bad.items():
            with self.subTest(name):
                f = self.tgz("host-0", "phase1", [("results/ok.txt", b"ok", F)] + members); before = self.state()
                p = self.unpack(); self.assertEqual(p.returncode, 1, p.stderr); self.assertIn(f, p.stderr); self.assertNotIn("Traceback", p.stderr)
                self.assertFalse(os.path.lexists(out)); self.assertEqual(self.state(), before)
                self.assertEqual([x for _, _, fs in os.walk(os.path.join(self.run_dir, "unpacked")) for x in fs], [])

    def test_cut_off_tarball_is_refused(self):
        self.good("host-0", 1000); f = os.path.join(self.run_dir, "host-0", "phase2.tgz"); b = open(f, "rb").read()
        with open(f, "wb") as fh: fh.write(b[:len(b) // 2])
        p = self.unpack(); self.assertEqual(p.returncode, 1); self.assertIn(f, p.stderr); self.assertNotIn("Traceback", p.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, "unpacked", "host-0", "phase2")))

    def cut(self, host, phase):
        f = os.path.join(self.run_dir, host, f"{phase}.tgz"); b = open(f, "rb").read()
        with open(f, "wb") as fh: fh.write(b[:len(b) // 2])

    def verdict(self, *files):
        """The verdict on what was unpacked (the command in round2_all.sh), or on the files given."""
        fs = files or sorted(glob.glob(os.path.join(glob.escape(self.run_dir), "unpacked/host-*/phase*/results/round2/index.csv")))
        p = subprocess.run([sys.executable, "scripts/round2_verdict.py", *fs, "--workloads", "spawn"], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr); return p.stdout

    def incomplete(self, text, missing, hosts):
        self.assertEqual(text.splitlines()[0], f"# Round-2 verdicts per host: {hosts}, exploratory; INCOMPLETE RUN, missing: {missing}")
        for w in ("confirmatory", "pre-registered:"): self.assertNotIn(w, text)
        self.assertIn("EXPLORATORY", text); self.assertIn("| aws-unpinned | ", text)

    def test_a_refused_host_is_named_by_the_verdict(self):
        self.good("host-0", 1000); self.good("host-1", 2000); self.cut("host-1", "phase1"); self.assertEqual(self.unpack().returncode, 1)
        o = self.verdict(); self.incomplete(o, "host-1", "2 hosts"); self.assertIn("Not given here: host-1.", o)

    def test_a_refused_phase_is_named_by_the_verdict(self):
        self.good("host-0", 1000); self.good("host-1", 2000); self.cut("host-1", "phase2"); self.assertEqual(self.unpack().returncode, 1)
        o = self.verdict(); self.incomplete(o, "host-1 phase2.tgz", "2 hosts"); self.assertNotIn("Not given here", o); self.assertIn("## host-1", o)

    def test_one_host_with_a_refused_phase_is_not_confirmatory(self):
        self.good("host-0", 1000); self.cut("host-0", "phase2"); self.assertEqual(self.unpack().returncode, 1)
        o = self.verdict(); self.incomplete(o, "host-0 phase2.tgz", "1 host"); self.assertNotIn("families", o)

    def test_a_partial_host_is_named_by_the_verdict(self):
        self.good("host-0", 1000); self.good("partial-host-1", 2000); self.assertEqual(self.unpack().returncode, 0)
        self.incomplete(self.verdict(), "host-1", "2 hosts")

    def test_the_files_of_a_partial_host_are_not_confirmatory(self):
        f = os.path.join(self.run_dir, "partial-host-0", "phase1", "results", "round2", "index.csv"); os.makedirs(os.path.dirname(f))
        with open(f, "wb") as fh: fh.write(text(index("aws-unpinned", 1000)))
        self.incomplete(self.verdict(f), "part of host-0", "1 host")

    def test_a_complete_run_prints_what_it_always_did(self):
        self.good("host-0", 1000); self.assertEqual(self.unpack().returncode, 0)
        plain = []
        for p in ("phase1", "phase2"):  # the same files with no run folder around them
            plain.append(os.path.join(self.d, "plain", p, "index.csv")); os.makedirs(os.path.dirname(plain[-1]))
            shutil.copy(os.path.join(self.run_dir, "unpacked/host-0", p, "results/round2/index.csv"), plain[-1])
        o = self.verdict(); self.assertEqual(o, self.verdict(*plain)); self.assertTrue(o.startswith("# Round-2 confirmatory verdicts (pre-registered: "))
        self.good("host-1", 2000); self.assertEqual(self.unpack().returncode, 0); o = self.verdict()
        self.assertEqual(o.splitlines()[0], "# Round-2 verdicts per host: 2 hosts, exploratory"); self.assertNotIn("INCOMPLETE", o)

    def test_a_complete_host_with_an_older_partial_copy_is_complete(self):
        self.good("host-0", 1000); self.good("partial-host-0", 1000); self.assertEqual(self.unpack().returncode, 0)
        self.assertTrue(self.verdict().startswith("# Round-2 confirmatory verdicts"))

    def launched(self, n):
        """The record that `collect` leaves in the run folder: how many hosts the launcher started."""
        os.makedirs(self.run_dir, exist_ok=True)
        with open(os.path.join(self.run_dir, "hosts_launched"), "w") as fh: fh.write(f"{n}\n")

    def test_a_host_that_uploaded_nothing_is_named_by_the_verdict(self):
        self.good("host-0", 1000); self.launched(2); self.assertEqual(self.unpack().returncode, 0)
        o = self.verdict(); self.incomplete(o, "host-1", "2 hosts"); self.assertIn("Not given here: host-1.", o); self.assertIn("## host-0", o)
        self.launched(3); self.incomplete(self.verdict(), "host-1, host-2", "3 hosts")

    def test_the_files_of_a_partial_host_also_name_the_silent_one(self):
        f = os.path.join(self.run_dir, "partial-host-0", "phase1", "results", "round2", "index.csv"); os.makedirs(os.path.dirname(f))
        with open(f, "wb") as fh: fh.write(text(index("aws-unpinned", 1000)))
        self.launched(1); self.incomplete(self.verdict(f), "part of host-0", "1 host")
        self.launched(2); o = self.verdict(f); self.incomplete(o, "host-1, part of host-0", "2 hosts"); self.assertIn("## part of host-0", o)

    def test_the_record_changes_nothing_when_every_host_is_there(self):
        for n in (1, 2):
            self.good(f"host-{n - 1}", 1000 * n); self.assertEqual(self.unpack().returncode, 0)
            self.launched(n); withit = self.verdict(); os.remove(os.path.join(self.run_dir, "hosts_launched"))
            self.assertEqual(withit, self.verdict()); self.assertNotIn("INCOMPLETE", withit)

    def test_a_damaged_record_stops(self):
        self.good("host-0", 1000); self.assertEqual(self.unpack().returncode, 0)
        for bad in ("", "0", "two", "-1"):
            self.launched(bad); f = os.path.join(self.run_dir, "unpacked/host-0/phase1/results/round2/index.csv")
            p = subprocess.run([sys.executable, "scripts/round2_verdict.py", f, "--workloads", "spawn"], cwd=ROOT, capture_output=True, text=True)
            for q in (p, self.all(self.run_dir)):
                self.assertNotEqual(q.returncode, 0, bad); self.assertIn("hosts_launched", q.stderr); self.assertNotIn("Traceback", q.stderr)

    def test_one_step_stops_and_names_a_host_that_uploaded_nothing(self):
        self.launched(2); p = self.all(self.run_dir)  # no host at all: not a reason to plan a launch
        self.assertNotEqual(p.returncode, 0, p.stdout); self.assertNotIn("DRY RUN", p.stdout)
        for h in ("host-0", "host-1"): self.assertIn(f"{h}: launched, but", p.stderr)
        self.good("host-0", 1000); p = self.all(self.run_dir)
        self.assertNotEqual(p.returncode, 0, p.stdout); self.assertIn("host-1: launched, but", p.stderr); self.assertNotIn("host-0: ", p.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, "report"))); self.incomplete(self.verdict(), "host-1", "2 hosts")
        self.good("host-1", 2000); p = self.all(self.run_dir); self.assertEqual(p.returncode, 0, p.stderr)

    def realistic(self):
        """A host's phase1.tgz of 100 JSON run files and their index.csv: (tarball, {member: bytes})."""
        rng = random.Random(7); rows = index("aws-unpinned", 1000, range(1, 101)); files = {}
        for r in rows:
            r[7:11] = rng.randrange(900, 1100), rng.randrange(4000, 9000), rng.randrange(20000, 90000), rng.randrange(400000, 600000)
            files[f"results/round2/{r[-1]}"] = json.dumps(dict(zip(H, r))).encode()
        files["results/round2/index.csv"] = text(rows)
        return self.tgz("host-0", "phase1", [(n, b, tarfile.REGTYPE) for n, b in files.items()]), files

    def test_one_flipped_byte_is_refused_wherever_it_is(self):
        f, _ = self.realistic(); good = open(f, "rb").read(); n = len(good)
        for at in (n // 8, n // 4, n // 2, 3 * n // 4, 7 * n // 8, n - 8, n - 1):  # the last two: checksum, length
            with self.subTest(at=at, size=n):
                left = os.path.join(self.run_dir, "unpacked"); shutil.rmtree(left, ignore_errors=True)
                b = bytearray(good); b[at] ^= 0xFF
                with open(f, "wb") as fh: fh.write(b)
                before = self.state(); p = self.unpack()
                self.assertEqual(p.returncode, 1, p.stdout); self.assertIn(f"{f}: damaged", p.stderr); self.assertNotIn("Traceback", p.stderr)
                self.assertEqual(self.state(), before); self.assertFalse(os.path.lexists(left))

    def test_a_good_tarball_unpacks_to_the_same_bytes(self):
        _, files = self.realistic(); before = self.state(); p = self.unpack(); self.assertEqual(p.returncode, 0, p.stderr)
        u = os.path.join(self.run_dir, "unpacked", "host-0", "phase1")
        got = {os.path.relpath(os.path.join(d, x), u): open(os.path.join(d, x), "rb").read() for d, _, fs in os.walk(u) for x in fs}
        got.pop(".tarball.sha256"); self.assertEqual(got, files); self.assertEqual(self.state(), before)

    def test_a_changed_tarball_is_not_mixed_with_the_old_unpacked_files(self):
        self.good("host-0", 1000); self.assertEqual(self.unpack().returncode, 0); self.good("host-0", 3000)
        p = self.unpack(); self.assertEqual(p.returncode, 1); self.assertIn("another tarball", p.stderr)

    def test_linked_target_is_refused(self):
        self.good("host-0", 1000); other = os.path.join(self.d, "other"); os.mkdir(other)
        os.symlink(other, os.path.join(self.run_dir, "unpacked"))
        self.assertEqual(self.unpack().returncode, 1); self.assertEqual(os.listdir(other), [])

    def test_folder_above_the_runs_names_the_runs(self):
        self.good("host-0", 1000); p = self.all(self.d)
        self.assertNotEqual(p.returncode, 0, p.stdout); self.assertIn(self.run_dir, p.stderr)


if __name__ == "__main__": unittest.main()

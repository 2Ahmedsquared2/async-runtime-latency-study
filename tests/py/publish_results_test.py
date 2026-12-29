"""scripts/publish_results.sh copies a collected run to a results branch, or refuses before it writes anything.
Every run folder, and every private value planted in one, is made up. The values are put together from pieces, so that none of them
stands in this file. No real collected run is read."""
import base64, gzip, hashlib, io, json, os, re, shutil, struct, subprocess, sys, tarfile, tempfile, time, unittest, urllib.parse, zipfile, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import round1_report_test as collected
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SCRIPT = os.path.join(ROOT, "scripts", "publish_results.sh")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import latency_tables
import publish_results as script
OWN = [SCRIPT, SCRIPT[:-3] + ".py", os.path.join(ROOT, "scripts", "check_no_addresses.py"), os.path.join(ROOT, "scripts", "one_launch.py")]   # the script and what it calls of its own
COLS, SHA = collected.COLS, "c" * 40
KINDS = {"round1": "r1", "round2": "r2", "round5": "r5", "comparison": "rcmp", "screening-next": "rnext"}
# A run's histogram: hex in the made-up runs of round1_report_test.py, base64 in the real ones. Both hold runs of 8, 12 and 17
# characters that look like the second half of an id or an account number.
HEX = "0123456789abcdef0" * 20 + "111122223333" * 3 + "deadbeef" * 5
BASE64 = "HISTi0123456789abcdef0/vol01234567+i01234567//111122223333+AAAA=="

DOTS, DASHES = (s.join(["203", "0", "113", "7"]) for s in ".-")
INSTANCE, VOLUME, OLD_ID = "i" + "-0123456789abcdef0", "vol" + "-0123456789abcdef0", "i" + "-01234567"
ACCOUNT = "1111" + "2222" + "3333"
ARN, ARN_ACCOUNT = ":".join(["arn", "aws", "s3", "", "", "made-up"]), ":".join(["arn", "aws", "iam", "", ACCOUNT, "role/made-up"])
EMAIL = "@".join(["someone", "example.invalid"])
NOREPLY = "@".join(["1+made-up", "users.noreply.github.com"])
IPV6 = ":".join(["2001", "db8", "", "7"])
INTERNAL, PUBLIC = "made-up-name.example." + "compute.internal", "ec2" + f"-{DASHES}.example.amazonaws" + ".com"
BUCKET = "-".join(["made", "up", "bucket", "name"])
ACCESS_KEYS = ["".join([a, "IA", "MADEUP7", "MADEUP7", "XY"]) for a in ("AK", "AS")]
TOKENS = ["-----BEGIN " + "OPENSSH PRIVATE" + " KEY-----", "aws_secret" + "_access_key=made-up", "gh" + "p_" + "a1B2" * 9, "github" + "_pat_" + "a1B2" * 20,
          "_".join(["github", "pat", "11MADEUP0" + "a1B2" * 3 + "c", "a1B2" * 14 + "c3D"])]   # the last: 22 characters, a "_" and 59 more, as GitHub makes a fine-grained one
LABEL = "Secret" + "Access" + "Key"
DASHED = "-".join(["1111", "2222", "3333"])
SERIAL = "vol" + "0123456789abcdef0"
MAC = ":".join(["0a", "1b", "2c", "3d", "4e", "5f"])
LOGIN = "@".join(["someone", "made-up-mac"])
PRIVATE = ["Made-Up-" + "Role", ":".join(["Made", "Up", "Profile"]), "made up" + "+key/pair", "made" + "?>?>?>" + "up"]   # the file for --private-values


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as fh: fh.write(text if isinstance(text, bytes) else text.encode())


def files(d):
    return sorted(os.path.relpath(os.path.join(b, f), d) for b, _, names in os.walk(d) for f in names if ".git" not in b.split(os.sep))


def git(d, *a): return subprocess.run(["git", "-C", d, *a], check=True, capture_output=True, text=True).stdout


class Case(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.d = os.path.realpath(t.name)
        self.dest = self.checkout("dest", "results-test"); self.make("round1", 1)
        self.values = os.path.join(self.d, "values"); write(self.values, "\n".join(PRIVATE) + "\n"); os.chmod(self.values, 0o600)

    def checkout(self, name, branch, email=NOREPLY):
        d = os.path.join(self.d, name); subprocess.run(["git", "init", "-q", "-b", branch, d], check=True)
        for k, v in (("user.name", "made up"), ("user.email", email), ("commit.gpgsign", "false")): git(d, "config", k, v)
        shutil.copy(os.path.join(ROOT, ".gitignore"), d); git(d, "add", "."); git(d, "commit", "-q", "-m", "start"); return d

    def make(self, rnd, phases, hosts=2):
        """A run folder as `round2_launch.sh collect` and then round2_all.sh leave it, with one trial, one workload and two runs."""
        self.id = f"art2-{KINDS[rnd]}-1-1"; self.run_dir = os.path.join(self.d, "collected", self.id); self.rnd = rnd
        self.state = os.path.join(self.d, self.id + ".state"); write(self.state, f"RUN_ID={self.id}\nHOSTS={hosts}\nRESULTS_BUCKET={BUCKET}\n")
        self.put("hosts_launched", f"{hosts}\n"); self.put("report/VERDICTS.md", "# made-up verdicts\n"); self.put("report/PERCENTILES.md", "# made up\n")
        for i in range(hosts):
            for name in ("STARTED", "DONE", "partial.tgz", "trials/aws-unpinned/tokio-base/spawn/rep1.json"): self.put(f"host-{i}/{name}", "x\n")
            for n in range(1, phases + 1): self.put(f"host-{i}/phase{n}.tgz", "x\n"); self.phase(i, n)

    def phase(self, i, n):
        rows = [",".join(COLS)]
        for label in ("aws-unpinned", "aws-pinned")[:n]:
            for rep in (1, 2):
                f = f"{label}/tokio-base/spawn/rep{rep}"
                self.put(self.at(f + ".json", i, n), json.dumps({"p50": 1, "p99": 111122223333, "p999": 111122223334, "count": 5, "hist": HEX, "hist_base64_v2": BASE64}))
                self.put(self.at(f + ".err", i, n), "made-up warning: 127.0.0.1:80, tokio::runtime::task\n" if rep == 2 else "")
                rows.append(f'{self.rnd},{label},tokio-base,tokio-knob,spawn,{rep},"",1,111122223333,111122223334,5,x86_64-8cpu-made-up,{SHA},results/{self.rnd}/{f}.json,10,{"b" * 64},0,{rep},1')
            self.put(self.at(f"order-{label}-seed1.txt", i, n), "tokio-base|b|tokio-knob||spawn|1\n")
        self.put(self.at("index.csv", i, n), "\n".join(rows) + "\n"); self.put(self.at("status.txt", i, n), f"exit=0 phase=phase{n}\n")
        self.put(self.at("env.txt", i, n), f"sha={SHA}\nhost_index={i}\nrustc 1.88.0 (6b00bc388 2025-06-23)\n6.1.158-180.294.amzn2023.x86_64\n")
        if n == 2: self.put(self.at("tune.txt", i, n), "tune_exit=0\npartition=root\n")
        self.put(self.at("NOTE.md", i, n), "a file of the host's clone, not of this run\n"); self.put(f"unpacked/host-{i}/phase{n}/.tarball.sha256", "a" * 64)

    def at(self, name, i=1, n=1): return f"unpacked/host-{i}/phase{n}/results/{self.rnd}/{name}"
    def put(self, name, text): write(os.path.join(self.run_dir, name), text)

    def add(self, name, text):
        with open(os.path.join(self.run_dir, name), "a") as fh: fh.write(text)

    def publish(self, *more, dest=None, state=True, env=None):
        a = (["--state", self.state] if state else []) + (["--private-values", self.values] if self.values else [])
        return subprocess.run(["bash", SCRIPT, self.run_dir, dest or self.dest, *a, *more], cwd=self.d, capture_output=True, text=True, env=env)

    def hook(self, name, body, dest=None):
        f = os.path.join(dest or self.dest, ".git/hooks", name); write(f, "#!/bin/sh\nset -e\n" + body + "\n"); os.chmod(f, 0o755)

    def fake_git(self, when, body):
        """An environment whose `git` runs body once, right before the first `git -C DIR <when>`."""
        bin_dir, done = os.path.join(self.d, "bin"), os.path.join(self.d, "fake-git-ran"); f = os.path.join(bin_dir, "git")
        write(f, f'#!/bin/sh\nif [ "$3" = {when} ] && [ ! -e "{done}" ]; then : > "{done}"; {body}; fi\nexec "{shutil.which("git")}" "$@"\n'); os.chmod(f, 0o755)
        return {**os.environ, "PATH": bin_dir + os.pathsep + os.environ["PATH"]}

    def snapshot(self, d): return files(d), git(d, "rev-parse", "HEAD"), git(d, "status", "--porcelain", "--ignored")

    def refused(self, *says, secret=None, more=(), dest=None, state=True, env=None):
        d = dest or self.dest; before = self.snapshot(d); p = self.publish(*more, dest=d, state=state, env=env); said = p.stdout + p.stderr
        self.assertNotEqual(p.returncode, 0, said); self.assertNotIn("Traceback", said)
        for s in says: self.assertIn(s, p.stderr)
        if secret: self.assertNotIn(secret.lower(), said.lower())
        self.assertEqual(self.snapshot(d), before); return p


class Published(Case):
    def note(self, dest=None):
        with open(os.path.join(dest or self.dest, "results", self.rnd, self.id, "NOTE.md")) as fh: return fh.read()

    def test_a_screening_next_run_is_published_under_its_own_folder(self):
        self.make("screening-next", 1); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(self.id, "art2-rnext-1-1"); self.assertTrue(os.path.isfile(os.path.join(self.dest, "results/screening-next", self.id, "NOTE.md")))
        self.assertIn("`report/` was made from them by `scripts/screening_next_score.py`", self.note()); self.assertNotIn("round2_all.sh", self.note())   # round2_all.sh does not know this round

    def test_a_round_5_run_and_a_comparison_run_are_published_under_their_own_folders(self):
        for rnd, tag in (("round5", "r5"), ("comparison", "rcmp")):
            with self.subTest(rnd):
                self.make(rnd, 1); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
                self.assertEqual(self.id, f"art2-{tag}-1-1"); self.assertTrue(os.path.isfile(os.path.join(self.dest, "results", rnd, self.id, "NOTE.md")))
                git(self.dest, "reset", "-q", "--hard", "HEAD~1")

    def test_the_note_of_a_run_with_one_phase_per_host_names_no_phase_before_it(self):
        self.make("screening-next", 1); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertNotIn("The last phase repeats", self.note()); self.assertIn("of the host. `report/` was made from them", self.note())

    def test_the_note_of_a_run_with_two_phases_says_that_the_last_one_repeats_the_rows(self):
        says = "of the host. The last phase repeats the rows of the one before it. `report/` was made from them"
        self.make("round5", 2); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn(says, self.note())
        git(self.dest, "reset", "-q", "--hard", "HEAD~1"); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1/phase2")); os.remove(os.path.join(self.run_dir, "host-1/phase2.tgz"))
        p = self.publish("--incomplete"); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn(says, self.note())   # host-0 still has two

    def test_the_old_comparison_id_is_not_a_run_id(self):
        self.make("comparison", 1); old = os.path.join(self.d, "collected", "art2-cmp-1-1"); os.rename(self.run_dir, old); self.run_dir = old
        write(self.state, f"RUN_ID=art2-cmp-1-1\nHOSTS=2\nRESULTS_BUCKET={BUCKET}\n")
        self.refused("not a run id")

    def test_round_2_gives_exactly_these_files_in_one_commit(self):
        self.make("round2", 2); old = git(self.dest, "rev-parse", "HEAD"); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        base = f"results/round2/{self.id}"; want = [f"{base}/{f}" for f in ("NOTE.md", "SHA256SUMS", "hosts_launched", "report/PERCENTILES.md", "report/VERDICTS.md")]
        for h in ("host-0", "host-1"):
            for n, labels in ((1, ["aws-unpinned"]), (2, ["aws-unpinned", "aws-pinned"])):
                want += [f"{base}/{h}/phase{n}/{f}" for f in ["index.csv", "status.txt", "env.txt"] + ["tune.txt"] * (n == 2)]
                for l in labels: want += [f"{base}/{h}/phase{n}/{f}" for f in [f"order-{l}-seed1.txt"] + [f"{l}/tokio-base/spawn/{r}" for r in ("rep1.json", "rep2.err", "rep2.json")]]
        self.assertEqual(sorted(git(self.dest, "show", "--name-only", "--format=").split()), sorted(want))
        self.assertEqual(files(self.dest), sorted(want + [".gitignore"])); self.assertEqual(git(self.dest, "status", "--porcelain"), "")
        self.assertEqual(git(self.dest, "rev-parse", "HEAD~1"), old)
        for w in ("round2", self.id, "2 hosts"): self.assertIn(w, git(self.dest, "log", "-1", "--format=%s"))
        one = "host-1/phase2/aws-pinned/tokio-base/spawn/rep1.json"
        with open(os.path.join(self.dest, base, one), "rb") as a, open(os.path.join(self.run_dir, self.at("aws-pinned/tokio-base/spawn/rep1.json", 1, 2)), "rb") as b: self.assertEqual(a.read(), b.read())
        n = self.note()
        for w in (SHA, "2 hosts, exploratory", "Round 2", self.id, "Runs per cell: 2"): self.assertIn(w, n)
        for w in ("INCOMPLETE", BUCKET): self.assertNotIn(w, n)
        self.assertIn(os.path.join(self.dest, base), p.stdout); self.assertIn("Nothing was pushed", p.stdout)
        self.assertIn(f"\n  git -C {self.dest} push origin results-test:results-test\n", p.stdout); self.assertNotIn(BUCKET, p.stdout + p.stderr)

    def test_the_folder_that_collect_and_round2_all_leave_is_published(self):
        shutil.rmtree(self.run_dir)
        for i in (0, 1): collected.host(self.run_dir, i)
        self.put("hosts_launched", "2\n"); r = collected.report(self.run_dir); self.assertEqual(r.returncode, 0, r.stderr)
        p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        got = git(self.dest, "show", "--name-only", "--format=").split(); self.assertTrue(any(f.endswith(".json") for f in got))
        self.assertFalse([f for f in got if f.endswith((".tgz", "index-host1.csv", "/phase1/NOTE.md"))])   # tarballs, and files of the host's clone
        h, trial, wl, _ = collected.FAILED; self.assertEqual([f for f in got if f.endswith(".err") and f"/{trial}/" in f], [f"results/round1/{self.id}/{h}/phase1/aws-unpinned/{trial}/{wl}/rep4.err"])
        self.assertIn("Runs per cell: 10", self.note()); self.assertIn("have fewer", self.note())

    def test_the_checksum_list_names_every_other_file_and_fits_the_commit(self):
        self.assertEqual(self.publish().returncode, 0); base = f"results/round1/{self.id}"
        listed = dict(reversed(l.split("  ", 1)) for l in git(self.dest, "show", f"HEAD:{base}/SHA256SUMS").splitlines())
        self.assertEqual(sorted([*listed, "SHA256SUMS"]), files(os.path.join(self.dest, base)))
        for name, want in listed.items():
            blob = subprocess.run(["git", "-C", self.dest, "cat-file", "blob", f"HEAD:{base}/{name}"], check=True, capture_output=True).stdout
            self.assertEqual(hashlib.sha256(blob).hexdigest(), want, name)
        with open(os.path.join(self.run_dir, self.at("index.csv")), "rb") as fh: self.assertEqual(hashlib.sha256(fh.read()).hexdigest(), listed["host-1/phase1/index.csv"])

    def test_git_settings_that_would_change_the_bytes_are_refused(self):
        self.put(self.at("aws-unpinned/tokio-base/spawn/rep2.err"), "a line\r\n"); git(self.dest, "config", "core.autocrlf", "input"); self.refused("rep2.err", "byte for byte")
        git(self.dest, "config", "core.autocrlf", "false"); self.assertEqual(self.publish().returncode, 0)

    def test_the_main_checkout_keeps_its_branch_and_its_files(self):
        main = self.checkout("main-checkout", "main"); tree = os.path.join(self.d, "tree"); git(main, "worktree", "add", "-q", "-b", "results-tree", tree); before = self.snapshot(main)
        self.assertEqual(self.publish(dest=tree).returncode, 0); self.assertEqual(self.snapshot(main), before); self.assertEqual(git(main, "branch", "--show-current"), "main\n")
        self.assertEqual(git(tree, "branch", "--show-current"), "results-tree\n"); self.assertEqual(git(tree, "rev-parse", "HEAD~1"), before[1])

    def test_a_second_time_is_refused(self):
        self.assertEqual(self.publish().returncode, 0); self.refused("already")

    def test_a_deleted_folder_that_is_still_in_the_branch_is_refused(self):
        self.assertEqual(self.publish().returncode, 0); shutil.rmtree(os.path.join(self.dest, "results")); self.refused("already")

    def test_an_incomplete_run_needs_the_flag_and_its_note_says_which_host(self):
        shutil.rmtree(os.path.join(self.run_dir, "host-1")); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1")); self.refused("host-1", "--incomplete")
        for f in ("DONE", "partial.tgz", "results.tgz", "trials/aws-unpinned/tokio-base/spawn/rep1.json"): self.put("partial-host-1/" + f, "x\n")
        self.put("partial-host-1/trials/aws-unpinned/tokio-base/spawn/rep1.err", ""); self.put(".staging-host-1/DONE", "x\n"); self.refused("host-1", "--incomplete")
        p = self.publish("--incomplete"); self.assertEqual(p.returncode, 0, p.stderr); self.assertRegex(self.note(), r"INCOMPLETE RUN: host-1\b")
        got = [f for f in files(os.path.join(self.dest, "results/round1", self.id)) if f.startswith((".staging", "partial", "host-1"))]
        self.assertEqual(got, ["partial-host-1/DONE", "partial-host-1/trials/aws-unpinned/tokio-base/spawn/rep1.json"])

    def test_a_host_without_one_of_the_phases_is_incomplete(self):
        self.make("round2", 2); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1/phase2")); os.remove(os.path.join(self.run_dir, "host-1/phase2.tgz"))
        self.refused("host-1", "phase2", "--incomplete"); self.assertEqual(self.publish("--incomplete").returncode, 0); self.assertIn("INCOMPLETE RUN: host-1", self.note())

    def test_a_complete_run_is_not_called_incomplete(self): self.refused("--incomplete", more=["--incomplete"])

    def test_without_a_state_file_a_reason_is_needed_and_goes_into_the_note(self):
        self.refused("--state", "--no-bucket-check", state=False); self.refused("reason", more=["--no-bucket-check", " "], state=False)
        p = self.publish("--no-bucket-check", "made-up reason: the state file is gone", state=False); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("made-up reason: the state file is gone", self.note())


class Private(Case):
    def test_an_ipv4_address_in_index_csv(self):
        self.add(self.at("index.csv"), f"# {DOTS}\n"); self.refused("host-1/phase1/index.csv", "address", secret=DOTS)

    def test_an_account_id_in_an_arn_in_env_txt(self):
        self.add(self.at("env.txt"), ARN_ACCOUNT + "\n"); self.refused("host-1/phase1/env.txt", "account id", secret=ACCOUNT)

    def test_an_arn_without_an_account_in_status_txt(self):
        self.add(self.at("status.txt"), ARN + "\n"); self.refused("host-1/phase1/status.txt", "ARN", secret=ARN)

    def test_an_id_is_told_from_the_hex_of_a_histogram(self):
        """The rule needs the prefix, "i-" or "vol-", and neither hex nor base64 has a "-". So the histograms above pass with no exception
        for per-run JSON, and the same characters after a prefix are refused in that JSON (also inside "hist") and everywhere else."""
        self.assertIn(INSTANCE[2:], HEX); self.assertEqual(self.publish(dest=self.checkout("clean", "results-clean")).returncode, 0)
        run = self.at("aws-unpinned/tokio-base/spawn/rep1.json"); shown = "host-1/phase1/aws-unpinned/tokio-base/spawn/rep1.json"
        for secret in (INSTANCE, VOLUME, OLD_ID):
            for d in ({"hist": HEX, "where": secret}, {"hist": f"{HEX} {secret}"}, {"hist": f"a line\n{secret}"}):
                self.put(run, json.dumps(d)); self.refused(shown, "id", secret=secret)
        self.put(run, "{}")
        for name in ("env.txt", "status.txt", "index.csv", "order-aws-unpinned-seed1.txt"):
            with self.subTest(name):
                self.add(self.at(name), INSTANCE + "\n"); self.refused(f"host-1/phase1/{name}", "id", secret=INSTANCE); self.phase(1, 1)

    def test_an_access_key_in_a_file_or_in_its_name(self):
        for key in ACCESS_KEYS:
            with self.subTest(key[:4]):
                for text in (key, f"key={key};"): self.add(self.at("env.txt"), text + "\n"); self.refused("host-1/phase1/env.txt", "AWS access key", secret=key); self.phase(1, 1)
                f = self.at(f"order-{key}.txt"); self.put(f, "x\n"); self.refused("host-1/phase1/", "AWS access key in the file name", secret=key); os.remove(os.path.join(self.run_dir, f))

    def test_a_private_key_or_a_token(self):
        for text in TOKENS: self.put("report/VERDICTS.md", text + "\n"); self.refused("report/VERDICTS.md", "key or token", secret=text)

    def test_an_account_id_without_an_arn(self):
        dashed = "-".join(["1111", "2222", "3333"])
        for text, secret in ((f'{{"Account": "{ACCOUNT}"}}', ACCOUNT), (f"OwnerId={ACCOUNT}", ACCOUNT), (f"account number: {dashed}", dashed), (f'{{"x": "{ACCOUNT}"}}', ACCOUNT)):
            self.put(self.at("aws-unpinned/tokio-base/spawn/rep1.json"), text); self.refused("spawn/rep1.json", "account id", secret=secret)
        self.phase(1, 1)
        for name in ("env.txt", "status.txt", "aws-unpinned/tokio-base/spawn/rep2.err"): self.add(self.at(name), f"made up {ACCOUNT}\n"); self.refused(name, "12-digit number", secret=ACCOUNT); self.phase(1, 1)
        f = self.at(f"order-{ACCOUNT}.txt"); self.put(f, "x\n"); self.refused("12-digit number in the file name", secret=ACCOUNT)

    def test_an_internal_host_name(self):
        for end in ("internal", "local", "lan", "corp"):
            name = "made-up-mac." + end; self.add(self.at("env.txt"), f"host={name}\n"); self.refused("host-1/phase1/env.txt", "internal host name", secret=name); self.phase(1, 1)

    def test_an_archive_is_never_opened_and_never_published(self):
        """The tarballs stay behind. One that stands among the published files is refused whole, also when it is clean or broken."""
        self.put("host-1/phase1.tgz", BUCKET); d = self.checkout("clean", "results-clean"); self.assertEqual(self.publish(dest=d).returncode, 0); self.assertFalse([f for f in files(d) if f.endswith(".tgz")])
        tar, zipped = io.BytesIO(), io.BytesIO(); info = tarfile.TarInfo("x.txt"); info.size = len(BUCKET)
        with tarfile.open(fileobj=tar, mode="w") as t: t.addfile(info, io.BytesIO(BUCKET.encode()))
        with zipfile.ZipFile(zipped, "w") as z: z.writestr("x.txt", BUCKET)
        for name, data in (("x.tar", tar.getvalue()), ("x.tgz", gzip.compress(tar.getvalue())), ("x.md", gzip.compress(b"clean")), ("x.zip", zipped.getvalue()), ("x.tgz", gzip.compress(b"broken")[:12])):
            with self.subTest(name): self.put("report/" + name, data); self.refused("report/" + name, "not plain UTF-8 text", secret=BUCKET); os.remove(os.path.join(self.run_dir, "report", name))

    def test_a_branch_name_that_holds_a_private_value(self): self.refused("branch", "bucket", secret=BUCKET, dest=self.checkout("named", f"results-{BUCKET}"))

    def test_a_file_name_with_a_line_break(self): self.put("report/a\nb.md", "x\n"); self.refused("file name", "printable")

    def test_an_email_address_in_the_report(self):
        for e in (EMAIL, NOREPLY): self.put("report/VERDICTS.md", f"by {e}\n"); self.refused("report/VERDICTS.md", "email", secret=e)

    def test_an_ipv6_address_in_an_err_file(self):
        for text in (IPV6, f"[{IPV6}]:443", f"addr:{IPV6}", f"{IPV6}."):
            self.put(self.at("aws-unpinned/tokio-base/spawn/rep2.err"), text + "\n"); self.refused("spawn/rep2.err", "IPv6", secret=IPV6)

    def test_host_names_of_ec2(self):
        for name, secret in (("env.txt", "ip-" + DASHES), ("status.txt", INTERNAL), ("order-aws-unpinned-seed1.txt", PUBLIC), ("env.txt", PUBLIC.replace(DASHES, "x"))):
            self.add(self.at(name), secret + "\n"); self.refused(f"host-1/phase1/{name}", secret=secret); self.phase(1, 1)

    def test_the_bucket_name_in_a_per_run_json_and_in_hosts_launched(self):
        run = self.at("aws-unpinned/tokio-base/spawn/rep1.json")
        for text in (BUCKET, BUCKET.upper(), f"s3://{BUCKET}/x"): self.put(run, json.dumps({"hist": text})); self.refused("spawn/rep1.json", "bucket", secret=BUCKET)
        self.put(run, json.dumps({"x": f"s3://{BUCKET}/x"})); self.refused("spawn/rep1.json", "bucket", secret=BUCKET, state=False, more=["--no-bucket-check", "made up"])
        self.put(run, "{}"); self.put("hosts_launched", f"2\n{BUCKET}\n"); self.refused("hosts_launched", secret=BUCKET)

    def test_a_private_value_in_a_file_name_is_not_printed(self):
        for secret in (INSTANCE, DOTS, BUCKET, EMAIL, "ip-" + DASHES, IPV6):
            with self.subTest(secret):
                f = self.at(f"order-{secret}.txt"); self.put(f, "x\n"); self.refused("host-1/phase1/", "name", secret=secret); os.remove(os.path.join(self.run_dir, f))
        self.put(self.at(f"aws-unpinned/{BUCKET}/spawn/rep1.json"), "{}"); self.refused("host-1/phase1/aws-unpinned/", "/spawn/rep1.json", secret=BUCKET)

    def test_a_private_value_in_the_reason(self):
        self.refused("NOTE.md", "email", secret=EMAIL, state=False, more=["--no-bucket-check", f"ask {EMAIL}"])

    def test_escaped_characters_do_not_hide_a_value(self):
        self.put(self.at("aws-unpinned/tokio-base/spawn/rep1.json"), '{"x": "' + EMAIL.replace("@", "\\u0040") + '"}'); self.refused("rep1.json", "email", secret=EMAIL)
        self.phase(1, 1); self.put("report/p99.svg", f"<text>{EMAIL.replace('@', '&#64;')}</text>"); self.refused("report/p99.svg", "email", secret=EMAIL)

    def test_a_file_that_cannot_be_read_as_text(self):
        for data in (b"\x89PNG\xff\xfe", EMAIL.encode("utf-16-le")): self.put("report/p99.png", data); self.refused("report/p99.png", "text", secret=EMAIL)

    def test_a_link(self):
        write(os.path.join(self.d, "elsewhere"), BUCKET); os.symlink(os.path.join(self.d, "elsewhere"), os.path.join(self.run_dir, "report/x.md")); self.refused("report/x.md", "link", secret=BUCKET)

    def test_a_linked_raw_file(self):
        f = os.path.join(self.run_dir, self.at("aws-unpinned/tokio-base/spawn/rep1.json")); write(os.path.join(self.d, "elsewhere"), "{}"); os.remove(f); os.symlink(os.path.join(self.d, "elsewhere"), f)
        self.refused("host-1/phase1/aws-unpinned/tokio-base/spawn/rep1.json", "link")

    def test_a_linked_folder(self):
        """The contents are clean and whole, so only the link itself can be the reason."""
        for name in ("report", "unpacked", "unpacked/host-1", "unpacked/host-1/phase1", "unpacked/host-1/phase1/results/round1", self.at("aws-unpinned/tokio-base")):
            with self.subTest(name):
                at, away = os.path.join(self.run_dir, name), os.path.join(self.d, "away"); os.rename(at, away); os.symlink(away, at); self.refused("link"); os.remove(at); os.rename(away, at)
        os.symlink(self.d, os.path.join(self.run_dir, "report/more")); self.refused("report/more", "link")

    def test_partial_hosts_are_checked_too(self):
        shutil.rmtree(os.path.join(self.run_dir, "host-1")); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1")); self.put("partial-host-1/DONE", BUCKET)
        self.refused("partial-host-1/DONE", "bucket", secret=BUCKET, more=["--incomplete"])


    def test_shapes_that_carry_no_usual_label(self):
        """In a report, in the JSON file of a run, and in a file name."""
        run = self.at("aws-unpinned/tokio-base/spawn/rep1.json")
        for secret, kind in ((DASHED, "AWS account id"), (SERIAL, "AWS resource id"), (MAC, "MAC address"), (MAC.replace(":", "-").upper(), "MAC address"),
                             (LOGIN, "user and host name"), (LABEL, "key or token"), ("_".join(["secret", "access", "key"]), "key or token")):
            with self.subTest(kind):
                self.put("report/VERDICTS.md", f"made up {secret}, x\n"); self.refused("report/VERDICTS.md:1", kind, secret=secret); self.put("report/VERDICTS.md", "x\n")
                self.put(run, json.dumps({"x": f"_{secret}"})); self.refused("spawn/rep1.json:1", kind, secret=secret); self.put(run, "{}")
                f = f"report/x-{secret}.md"; self.put(f, "x\n"); self.refused(kind + " in the file name", secret=secret); os.remove(os.path.join(self.run_dir, f))

    def test_more_shapes_of_an_account_a_person_and_a_secret(self):
        """All made up, and put together here so that no scan of this file takes one for real."""
        run, tail = self.at("aws-unpinned/tokio-base/spawn/rep1.json"), "0123456789abcdef0"
        for secret, kind in (*((f"{p}-{tail}", "AWS resource id") for p in ("r", "nat", "acl")), ("-".join(["sir", "ab12cd3e"]), "AWS resource id"), ("ARO" + "A" + "Q7" * 8 + "Q", "AWS identity id"),
                             ("AID" + "A" + "Q7" * 8 + "Q", "AWS identity id"), ("/home/" + "ec2-user2", "home folder"), ("/home/" + "runner2/x", "home folder"),
                             ("/home/" + "madeup", "home folder"), ("/Users/" + "madeup/code", "home folder"), ("pass" + "word=x9", "password"), ("PASS" + 'WD: "x9"', "password"),
                             ("Bearer " + "x9" * 10, "key or token"), ("sk-" + "ant-api03-x9", "key or token"), (DOTS.replace(".", "_"), "with _ or -"), (DOTS.replace(".", "-"), "with _ or -")):
            with self.subTest(secret[:6], kind=kind):
                self.put("report/VERDICTS.md", f"made up {secret}, x\n"); self.refused("report/VERDICTS.md:1", kind, secret=secret); self.put("report/VERDICTS.md", "x\n")
                self.put(run, json.dumps({"x": f"_{secret}"})); self.refused("spawn/rep1.json:1", kind, secret=secret); self.put(run, "{}")

    def test_a_password_with_its_name_in_quotes(self):
        self.assertEqual(script.findings({"report/x.json": ('{"pass' + 'word": "x9"}').encode()}, script.RULES), ["report/x.json:1: password"])

    def test_a_home_folder_in_another_letter_case(self):
        """macOS keeps the case that a person typed in $PWD, Windows does not look at it, and some clusters have their home folders in /users/."""
        for folder in ("/users/", "/USERS/", "/uSeRs/", "/Home/", "/HOME/", "C:/users/", "file:///users/", "%2Fusers%2F", "\\/users\\/"):
            for name in ("report/x.md", "report/x.json"):
                with self.subTest(folder, name=name): self.assertEqual(script.findings({name: f'"{folder}madeup"'.encode()}, script.RULES), [f"{name}:1: home folder"])
        self.put("report/VERDICTS.md", "made up " + "/users/" + "madeup, x\n"); self.refused("report/VERDICTS.md:1", "home folder", secret="madeup")

    def test_the_text_of_a_histogram_is_no_home_folder_and_no_id(self):
        """Base64 has slashes and both cases. Nobody writes /hOME/, and an id has 21 characters and no more."""
        for text in ("bQU/hOME/wS6h", "AIPA" + "Q7" * 9):
            with self.subTest(text): self.assertEqual(script.findings({"report/x.json": json.dumps({"histogram": text}).encode()}, script.RULES), [])

    def test_text_that_only_looks_like_one_of_those_shapes(self):
        for text in ("/home/ec2-user/x", "/home/runner/work", "linear-deadbeef", "for-0123456789", "bearer of news", "a password is needed", "1-3,5-7", "300-1-2-3", "1_2_3", "risk-ant-1", "HISTFAAA" + "AIPA" + "A" * 40 + "Bk9w==","2025-12-14-06-49-10", "06:49:10", "x @ 100", "rate@100", "a1111-2222-33334", "vol01234567+", "@media print", "access key"):
            with self.subTest(text): self.assertEqual(script.findings({"report/x.md": text.encode()}, script.RULES), [])


class Repeated(Case):
    """--leave-out-repeated-phases: an earlier phase stays behind only when the last one of its host holds all of it."""
    FLAG = "--leave-out-repeated-phases"

    def setUp(self):
        super().setUp(); self.make("comparison", 2)
        for i in (0, 1): self.put(self.at("status.txt", i, 1), "")   # as in a real run: the first pass writes no line when nothing failed

    def test_only_the_last_phase_is_published_and_the_note_says_so(self):
        p = self.publish(self.FLAG); self.assertEqual(p.returncode, 0, p.stderr); base = os.path.join(self.dest, "results/comparison", self.id); got = files(base)
        self.assertEqual({f.split("/")[1] for f in got if f.startswith("host-")}, {"phase2"})
        for i in (0, 1):
            for f in ("index.csv", "status.txt", "env.txt", "tune.txt", "aws-unpinned/tokio-base/spawn/rep1.json", "aws-pinned/tokio-base/spawn/rep2.json"):
                with open(os.path.join(base, f"host-{i}/phase2", f), "rb") as a, open(os.path.join(self.run_dir, self.at(f, i, 2)), "rb") as b: self.assertEqual(a.read(), b.read(), f)
        with open(os.path.join(base, "SHA256SUMS")) as fh: self.assertEqual(sorted(l.split("  ", 1)[1].rstrip("\n") for l in fh), [f for f in got if f != "SHA256SUMS"])
        with open(os.path.join(base, "NOTE.md")) as fh: note = fh.read()
        for h in ("host-0", "host-1"): self.assertIn(f"- Phase left out: {h}/phase1 (7 files)", note)   # index, status, env, order, two .json and one .err
        for w in ("byte for byte", "index_sha256", "Runs per cell: 2"): self.assertIn(w, note)
        self.assertNotIn("repeats the rows of the one before it", note)
        self.assertIn("of the host. Only the last phase of each host is here, since it repeats the earlier one. `report/` was made from them", note)

    def test_without_the_option_every_phase_is_published(self):
        self.assertEqual(self.publish().returncode, 0); base = os.path.join(self.dest, "results/comparison", self.id)
        self.assertEqual({f.split("/")[1] for f in files(base) if f.startswith("host-")}, {"phase1", "phase2"})
        with open(os.path.join(base, "NOTE.md")) as fh: self.assertNotIn("left out:", fh.read())

    def test_a_phase_that_the_last_one_does_not_hold_whole_is_refused(self):
        run = "aws-unpinned/tokio-base/spawn/rep1.json"
        def gone(f): return lambda: os.remove(os.path.join(self.run_dir, self.at(f, 1, 2)))
        cases = {"one byte more in a run": (run, lambda: self.add(self.at(run, 1, 1), " ")), "a run is gone": (run, gone(run)),
                 "a warning differs": ("rep2.err", lambda: self.put(self.at("aws-unpinned/tokio-base/spawn/rep2.err", 1, 1), "another\n")),
                 "another row": ("index.csv", lambda: self.add(self.at("index.csv", 1, 1), "x\n")), "a cut row": ("index.csv", lambda: self.put(self.at("index.csv", 1, 1), "vers")),
                 "a line in status.txt": ("status.txt", lambda: self.put(self.at("status.txt", 1, 1), "FAILED made-up\n")),
                 "env.txt only begins alike": ("env.txt", lambda: self.add(self.at("env.txt", 1, 2), "more\n")), "no order file": ("order-", gone("order-aws-unpinned-seed1.txt"))}
        for name, (says, change) in cases.items():
            with self.subTest(name):
                change(); self.refused("host-1/phase1", says, "phase2", more=[self.FLAG]); self.phase(1, 1); self.phase(1, 2); self.put(self.at("status.txt", 1, 1), "")
        self.assertEqual(self.publish(self.FLAG).returncode, 0)

    def test_a_run_with_one_phase_or_an_incomplete_one_is_refused(self):
        self.make("comparison", 2); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1/phase2")); os.remove(os.path.join(self.run_dir, "host-1/phase2.tgz"))
        self.refused(self.FLAG, "--incomplete", more=[self.FLAG, "--incomplete"])
        shutil.rmtree(self.run_dir); self.make("comparison", 1); self.refused(self.FLAG, "one phase", more=[self.FLAG])

    def test_a_private_value_in_the_phase_that_stays_behind_is_still_refused(self):
        for n in (1, 2): self.put(self.at("aws-unpinned/tokio-base/spawn/rep1.json", 1, n), json.dumps({"x": BUCKET}))
        self.refused("host-1/phase1/", "bucket", secret=BUCKET, more=[self.FLAG])


class SecondReport(Case):
    """report-aa/, the A/A verdicts that round2_all.sh writes for the comparison."""
    def test_it_is_published_when_it_is_there(self):
        self.make("comparison", 1); self.put("report-aa/VERDICTS.md", "# made-up A/A verdicts\n"); self.assertEqual(self.publish().returncode, 0)
        base = os.path.join(self.dest, "results/comparison", self.id); self.assertIn("report-aa/VERDICTS.md", files(base))
        with open(os.path.join(base, "NOTE.md")) as fh: self.assertIn("`report-aa/`", fh.read())

    def test_it_is_checked_like_every_other_file(self):
        self.make("comparison", 1); self.put("report-aa/VERDICTS.md", f"x\n{DOTS}\n"); self.refused("report-aa/VERDICTS.md:2", "address", secret=DOTS)
        self.put("report-aa/VERDICTS.md", "x\n"); self.put("report-aa/x.zip", gzip.compress(b"x")); self.refused("report-aa/x.zip", "not plain UTF-8 text")


class PrivateValues(Case):
    def rules(self): return script.private_rules(script.Path(self.values))

    def test_every_form_of_every_value_is_found_and_never_shown(self):
        def b64(v, before): return base64.b64encode(b"\xff" * before + v.encode() + b"\xff\xff").decode()
        for n, v in enumerate(PRIVATE, 1):
            bare = v.replace("-", "").replace(":", "")
            forms = {"as it is": v, "bare": bare, "upper": v.upper(), "lower": v.lower(), "bare upper": bare.upper(), "reversed": v[::-1], "reversed bare": bare[::-1].lower(),
                     "hex": v.encode().hex(), "hex upper": v.encode().hex().upper(), "hex of bare": bare.encode().hex(), "hex of lower": v.lower().encode().hex(), "hex with colons": v.encode().hex(":"),
                     "url": urllib.parse.quote(v, safe=""), "url plus": urllib.parse.quote_plus(v), "url, every character": "".join(f"%{b:02x}" for b in v.encode()),
                     **{f"base64 at {o}": b64(v, o) for o in range(4)}, **{f"base64 of bare at {o}": b64(bare, o) for o in range(3)}, **{f"base64 of upper at {o}": b64(v.upper(), o) for o in range(3)},
                     **{f"url-safe base64 at {o}": base64.urlsafe_b64encode(b"\xfb\xff"[:o] + v.encode()).decode() for o in range(3)}}
            for form, text in forms.items():
                for name in ("report/x.md", "host-0/phase1/a/b/c/rep1.json"):
                    with self.subTest(f"value {n}, {form}, {name}"):
                        found = script.findings({name: f"clean\nx{text}x\n".encode()}, self.rules()); self.assertEqual(found, [f"{name}:2: private value (line {n} of the values file)"])

    def test_a_clean_histogram_is_no_private_value(self):
        self.assertEqual(script.findings({"x.json": (HEX + BASE64).encode()}, self.rules()), [])

    def test_in_a_file_stops_the_publish(self):
        for name in ("report/VERDICTS.md", self.at("aws-unpinned/tokio-base/spawn/rep1.json"), self.at("env.txt")):
            with self.subTest(name):
                self.put(name, f"x\n{PRIVATE[0].upper()}\n"); self.refused(name.replace("unpacked/", "").replace("results/round1/", "") + ":2: private value", secret=PRIVATE[0]); self.make("round1", 1)

    def test_in_a_file_name_or_a_path(self):
        for name in (f"report/{PRIVATE[0]}.md", f"report/{PRIVATE[0]}/x.md", self.at(f"aws-unpinned/{PRIVATE[0].lower()}/spawn/rep1.json")):
            with self.subTest(name): self.put(name, "x\n"); self.refused("private value", "in the file name", secret=PRIVATE[0]); shutil.rmtree(self.run_dir); self.make("round1", 1)
        self.put("report/made up+key/pair.md", "x\n"); self.refused("private value", "in the file name", secret="made up+key")   # over two parts of the path

    def test_in_the_commit_message(self):
        """The message has the round and the run id. The run id is in the path too, so a value that only the message has is used."""
        write(self.values, "run " + self.id + ", 2 hosts\n"); self.refused("the commit message", "private value", secret="run " + self.id)

    def test_in_the_reason_and_in_the_branch_name(self):
        self.refused("NOTE.md", "private value", secret=PRIVATE[0], state=False, more=["--no-bucket-check", f"ask {PRIVATE[0]}"])
        self.refused("branch", "private value", secret=PRIVATE[0], dest=self.checkout("named", f"results-{PRIVATE[0]}"))

    def test_the_bucket_name_is_compared_in_the_same_forms(self):
        for text in (BUCKET.replace("-", ""), BUCKET[::-1], base64.b64encode(b"x" + BUCKET.encode()).decode(), BUCKET.encode().hex()):
            self.put("report/VERDICTS.md", text + "\n"); self.refused("report/VERDICTS.md:1: bucket name", secret=text)

    def test_the_file_is_needed(self):
        self.values = None; self.refused("--private-values")

    def test_a_file_that_is_not_there_is_empty_or_is_not_text(self):
        for text, says in (("", "empty"), (" \n\n", "empty"), (b"\xff\xfe\x00", "UTF-8"), ("xyz\n", "too short to compare: line 1"), ("fine-value\n\n-:-:-\n", "too short to compare: line 3")):
            with self.subTest(says): write(self.values, text); self.refused("values file", says)
        os.remove(self.values); self.refused("values file", "not there"); os.mkdir(self.values); self.refused("values file")

    def test_a_file_that_others_can_read(self):
        for mode in (0o640, 0o604, 0o644, 0o620): os.chmod(self.values, mode); self.refused("values file", "chmod 600", secret=PRIVATE[0])

    def test_a_file_inside_a_checkout_also_behind_a_link_and_in_a_linked_worktree(self):
        tree = os.path.join(self.d, "tree"); git(self.dest, "worktree", "add", "-q", "-b", "results-tree", tree); out = self.checkout("clean", "results-clean")
        for d in (self.dest, os.path.join(self.dest, "a/b"), os.path.join(self.dest, ".git"), tree):
            with self.subTest(d):
                f = os.path.join(d, "values"); write(f, PRIVATE[0] + "\n"); os.chmod(f, 0o600); self.values = f; self.refused("values file", "git checkout", secret=PRIVATE[0], dest=out)
                self.values = os.path.join(self.d, "link"); os.symlink(f, self.values); self.refused("values file", "git checkout", secret=PRIVATE[0], dest=out); os.remove(self.values)


class LinearTime(unittest.TestCase):
    def test_a_long_line_takes_well_under_a_second(self):
        """Lines that made a rule start again at each character: 6 s for the first one before the rules were changed."""
        for text in ("arn:a:" * 8000, "0123456789abcdef" * 3000, "a" * 24000 + ":" + "b" * 24000, "a:" * 5 + "g:" * 24000, ":" * 48000, "g:::1:" * 8000, "a@" * 24000, "a@" + "1" * 48000,
                     "-----BEGIN " * 4400, "0a:" * 4 + "x" + "0a-" * 16000, "1111-2222-" * 4800, "%41" * 16000, "account" * 7000):
            with self.subTest(text[:12]):
                start = time.perf_counter(); script.findings({"report/x.md": text.encode()}, script.RULES); self.assertLess(time.perf_counter() - start, 0.8)

    def test_an_account_number_far_behind_in_an_arn_is_still_seen(self):
        self.assertIn("report/x.md:1: AWS account id", script.findings({"report/x.md": f"{'arn:a:' * 8000}{ACCOUNT}/x".encode()}, script.RULES))


class Whole(Case):
    """Whole publishes in a throwaway repo in which something changes files behind the script's back."""
    def stopped(self, *says, secret=None, dest=None):
        """The commit is there and is not undone, and the script says so."""
        d = dest or self.dest; old = git(d, "rev-parse", "HEAD"); p = self.publish(dest=d); said = p.stdout + p.stderr
        self.assertNotEqual(p.returncode, 0, said); self.assertNotIn("Traceback", said); self.assertNotIn("Nothing was published", said); self.assertNotIn(" push origin ", said)
        for s in ("STOPPED", "not undone", *says): self.assertIn(s, p.stderr)
        if secret: self.assertNotIn(secret.lower(), said.lower())
        self.assertNotEqual(git(d, "rev-parse", "HEAD"), old); self.assertTrue(os.path.isfile(os.path.join(d, "results/round1", self.id, "NOTE.md"))); return p

    def test_a_hook_that_adds_a_file(self):
        self.hook("pre-commit", "echo x > added.txt; git add added.txt"); self.stopped("added.txt")

    def test_a_hook_that_adds_a_file_with_a_private_name(self):
        self.hook("pre-commit", f"echo x > '{PRIVATE[0]}'; git add ."); self.stopped("private value", secret=PRIVATE[0])

    def test_a_hook_that_changes_a_file(self):
        self.hook("pre-commit", f"echo {INSTANCE} >> results/round1/{self.id}/report/VERDICTS.md; git add results -f"); self.stopped("report/VERDICTS.md", secret=INSTANCE)

    def test_a_hook_that_takes_a_file_out_or_makes_it_a_program(self):
        f = f"results/round1/{self.id}/report/VERDICTS.md"
        self.hook("pre-commit", f"git rm -q --cached {f}"); self.stopped("report/VERDICTS.md")
        d = self.checkout("two", "results-two"); self.hook("pre-commit", f"git update-index --chmod=+x {f}", d); self.stopped("report/VERDICTS.md", dest=d)

    def test_a_hook_that_changes_the_message(self):
        self.hook("commit-msg", f'echo "by {EMAIL}" >> "$1"'); self.stopped("the commit message", secret=EMAIL)

    def test_a_hook_that_makes_a_commit_of_its_own(self):
        self.hook("post-commit", "[ -e .git/once ] && exit 0; : > .git/once; git commit -q --allow-empty -m more"); self.stopped("more than one commit")

    def test_a_hook_that_changes_the_author(self):
        self.hook("post-commit", f"[ -e .git/once ] && exit 0; : > .git/once; git commit -q --amend --no-edit --author 'x <{EMAIL}>'"); self.stopped("address", secret=EMAIL)

    def test_a_hook_that_commits_and_then_fails(self):
        self.hook("pre-commit", "[ -e .git/once ] && exit 0; : > .git/once; git commit -q -m other; exit 1"); self.stopped("git commit")

    def test_a_hook_that_changes_nothing_is_no_problem(self):
        self.hook("pre-commit", ": > .git/hook-ran"); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr); self.assertTrue(os.path.exists(os.path.join(self.dest, ".git/hook-ran")))

    def test_a_source_file_changed_between_the_check_and_the_copy(self):
        """The first git command comes after the check and before the copy. What is committed is what was checked."""
        name = "host-1/phase1/env.txt"; source = os.path.join(self.run_dir, self.at("env.txt"))
        with open(source) as fh: checked = fh.read()
        p = self.publish(env=self.fake_git("rev-parse", f"echo {INSTANCE} >> '{source}'")); self.assertEqual(p.returncode, 0, p.stderr)
        with open(source) as fh: self.assertIn(INSTANCE, fh.read())
        base = f"results/round1/{self.id}"; self.assertEqual(git(self.dest, "show", f"HEAD:{base}/{name}"), checked); self.assertNotIn(INSTANCE, git(self.dest, "show", "HEAD"))
        self.assertIn(f"{hashlib.sha256(checked.encode()).hexdigest()}  {name}\n", git(self.dest, "show", f"HEAD:{base}/SHA256SUMS"))

    def test_a_copy_changed_before_git_takes_it(self):
        copy = os.path.join(self.dest, "results/round1", self.id, "host-1/phase1/env.txt"); self.refused("env.txt", "byte for byte", secret=INSTANCE, env=self.fake_git("add", f"echo {INSTANCE} >> '{copy}'"))


class Refused(Case):
    def test_a_destination_that_is_no_checkout(self):
        d = os.path.join(self.d, "plain"); os.mkdir(d); p = self.publish(dest=d); self.assertNotEqual(p.returncode, 0); self.assertIn("git checkout", p.stderr); self.assertEqual(files(d), [])
        sub = os.path.join(self.dest, "sub"); os.mkdir(sub); self.refused("git checkout", dest=sub)

    def test_a_branch_that_is_not_a_results_branch(self):
        for b in ("main", "a2-launch", "my-results-x"): self.refused("results-", dest=self.checkout(b, b))
        git(self.dest, "checkout", "-q", "--detach"); self.refused("results-")

    def test_a_destination_with_staged_changes(self):
        write(os.path.join(self.dest, "x"), "x"); git(self.dest, "add", "x"); self.refused("staged")

    def test_a_private_commit_address(self): self.refused("commit", "email", secret=EMAIL, dest=self.checkout("mine", "results-mine", EMAIL))

    def test_a_folder_outside_the_checkout(self):
        out = os.path.join(self.d, "outside"); os.mkdir(out); os.symlink(out, os.path.join(self.dest, "results")); self.refused("link"); self.assertEqual(files(out), [])

    def test_results_of_two_rounds(self):
        self.put("unpacked/host-1/phase1/results/round2/index.csv", "x\n"); self.refused("more than one round")

    def test_a_run_id_of_another_round(self):
        new = os.path.join(os.path.dirname(self.run_dir), "art2-r2-1-1"); os.rename(self.run_dir, new); self.run_dir = new; self.refused("round", state=False, more=["--no-bucket-check", "made up"])

    def test_a_folder_whose_name_is_not_a_run_id(self):
        first = self.run_dir
        for name in ("my-run", "art2-r1-1", "art2-r9-1-1", "art2-r1-1-1-copy", "art2-r1-1-x"):
            with self.subTest(name):
                new = os.path.join(os.path.dirname(first), name); os.rename(self.run_dir, new); self.run_dir = new; write(self.state, f"RUN_ID={name}\nRESULTS_BUCKET={BUCKET}\n"); self.refused("is not a run id")

    def test_a_host_that_was_not_launched(self):
        self.put("host-2/phase1.tgz", "x\n"); self.phase(2, 1); self.refused("host-2 is not one of the 2 hosts")

    def test_a_phase_without_one_of_its_files(self):
        for name in ("index.csv", "status.txt", "env.txt"): os.remove(os.path.join(self.run_dir, self.at(name))); self.refused(f"host-1/phase1 has no {name}"); self.phase(1, 1)

    def test_a_partial_folder_that_does_not_fit(self):
        for name in ("partial-host-1", "partial-host-2"): self.put(name + "/DONE", "x\n"); self.refused(f"{name} does not fit", more=["--incomplete"]); shutil.rmtree(os.path.join(self.run_dir, name))

    def test_rows_of_another_round_in_index_csv(self):
        self.add(self.at("index.csv"), "round2,aws-unpinned,tokio-base\n"); self.refused("host-1/phase1/index.csv has rows of more than one round")

    def change(self, name, old, new):
        with open(os.path.join(self.run_dir, name)) as fh: text = fh.read()
        self.assertIn(old, text); self.put(name, text.replace(old, new, 1))

    def test_a_row_that_is_not_the_one_of_its_json_file(self):
        """The row of repeat 1 has p50 1, p99 111122223333, p99.9 111122223334 and count 5, as its file has."""
        for what, old, new in (("p50", ',"",1,', ',"",7,'), ("p99", ",111122223333,", ",111122223339,"), ("p999", ",111122223334,", ",9,"), ("count", ",5,x86", ",6,x86"), ("p50", ',"",1,', ',"",,')):
            with self.subTest(what=what, new=new):
                self.change(self.at("index.csv"), old, new); self.refused("host-1/phase1/index.csv", f"line 2 differs from its JSON file in {what}\n"); self.phase(1, 1)
        run = self.at("aws-unpinned/tokio-base/spawn/rep1.json")
        for text in ("{}", "[]", "not json", '{"p50": 1%s}' % ("0" * 400)):
            with self.subTest(text[:12]): self.put(run, text); self.refused("host-1/phase1/index.csv", "line 2 differs from its JSON file"); self.phase(1, 1)

    def test_a_row_without_its_json_file(self):
        os.remove(os.path.join(self.run_dir, self.at("aws-unpinned/tokio-base/spawn/rep2.json"))); self.refused("host-1/phase1/index.csv", "line 3 has no JSON file")

    def test_a_row_that_stands_twice(self):
        with open(os.path.join(self.run_dir, self.at("index.csv"))) as fh: row = fh.read().splitlines()[1]
        self.add(self.at("index.csv"), row + "\n"); self.refused("host-1/phase1/index.csv", "line 4 is the run of line 2 again")

    def test_a_refused_row_is_named_by_its_line_and_none_of_its_text_is_shown(self):
        """A 12-digit number is allowed in a CSV, quoting can split an address so that no rule sees it, and a line break fakes a line of output."""
        for value, field in ((ACCOUNT, ACCOUNT), (DOTS, f'"{DOTS[:5]}"{DOTS[5:]}'), ("\x1b[2J", "\x1b[2J"), ("made-up-line", '"a\nmade-up-line"'), ("z" * 5000, "z" * 5000)):
            for change in ("label", "commit"):
                with self.subTest(value[:12], change=change):
                    self.change(self.at("index.csv"), *((",aws-unpinned,", f",{field},") if change == "label" else (f",{SHA},", f",{field},")))
                    self.refused("host-1/phase1/index.csv", "no JSON file" if change == "label" else "another commit", secret=value); self.phase(1, 1)

    def test_a_row_of_another_commit(self):
        for commit in ("d" * 40, SHA + "-dirty", ""):
            with self.subTest(commit): self.change(self.at("index.csv"), f",{SHA},", f",{commit},"); self.refused("host-1/phase1/index.csv", "commit", "env.txt"); self.phase(1, 1)

    def test_an_earlier_phase_is_compared_too(self):
        self.make("round2", 2); self.change(self.at("index.csv", 1, 1), f",{SHA},", f",{'d' * 40},"); self.refused("host-1/phase1/index.csv", "commit")

    def test_an_env_txt_of_another_run_or_with_two_commits(self):
        self.add(self.at("env.txt"), "run_id=art2-r1-9-9\n"); self.refused("host-1/phase1/env.txt", "another run"); self.phase(1, 1)
        for line in ("run_id=art2-r1-9-9", " run_id=art2-r1-9-9", "run_id =art2-r1-9-9"):
            with self.subTest(line): self.add(self.at("env.txt"), f"run_id={self.id}\n{line}\n"); self.refused("host-1/phase1/env.txt", "another run"); self.phase(1, 1)
        for line in (f"sha={'d' * 40}", f"sha={'d' * 40}-dirty", f"sha={SHA}-dirty", f" sha={'d' * 40}", f"sha ={'d' * 40}", "sha="):
            with self.subTest(line): self.add(self.at("env.txt"), line + "\n"); self.refused("do not give one commit"); self.phase(1, 1)

    def test_a_second_value_behind_an_odd_character_counts(self):
        """One reader for this script and the scorers, scripts/one_launch.py."""
        for before in ("\ufeff", "\f", "\r", "\u00a0", "\x1c"):
            for line, says in ((f"sha={'d' * 40}", "do not give one commit"), ("run_id=art2-r1-9-9", "another run")):
                with self.subTest(before, line=line): self.add(self.at("env.txt"), before + line + "\n"); self.refused(says); self.phase(1, 1)

    def test_what_follows_an_odd_line_break_belongs_to_the_value(self):
        """Python ends a line at each of these, so -dirty behind one of them was not seen."""
        for odd in ("\r", "\v", "\f", "\x1c", "\x85", "\u2028", "\u2029"):
            with self.subTest(odd, key="sha"): self.change(self.at("env.txt"), f"sha={SHA}", f"sha={SHA}{odd}-dirty"); self.refused("do not give one commit"); self.phase(1, 1)
            with self.subTest(odd, key="run_id"): self.add(self.at("env.txt"), f"run_id={self.id}{odd}-9\n"); self.refused("another run"); self.phase(1, 1)
            with self.subTest(odd, key="sha", on="both sides"): self.change(self.at("env.txt"), f"sha={SHA}", f"x{odd}sha={SHA}{odd}-dirty"); self.refused("do not give one commit"); self.phase(1, 1)
            with self.subTest(odd, key="run_id", on="both sides"): self.add(self.at("env.txt"), f"x{odd}run_id={self.id}{odd}-9\n"); self.refused("another run"); self.phase(1, 1)

    def test_the_note_says_which_env_txt_names_no_run(self):
        """Hosts write run_id since December 2026, so an older run is published, and what was not checked is said."""
        def said():
            p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
            with open(os.path.join(self.dest, "results/round1", self.id, "NOTE.md")) as fh: return [l for l in fh.read().splitlines() if "Not checked" in l]
        self.add(self.at("env.txt", 0), f"run_id={self.id}\n")
        self.assertEqual(said(), ["- Not checked, whether the files are of this run: the env.txt of host-1/phase1 has no run_id"])
        git(self.dest, "reset", "-q", "--hard", "HEAD~1")
        self.add(self.at("env.txt"), f"run_id={self.id}\n"); self.assertEqual(said(), [])

    def test_the_note_names_a_json_file_without_a_row(self):
        self.put(self.at("aws-unpinned/tokio-base/spawn/rep3.json"), '{"p50": 1}\n'); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        with open(os.path.join(self.dest, "results/round1", self.id, "NOTE.md")) as fh: self.assertIn("1 JSON file(s) have no row in index.csv", fh.read())

    def test_a_run_without_a_report(self):
        for f in ("VERDICTS.md", "PERCENTILES.md"): os.remove(os.path.join(self.run_dir, "report", f))
        self.refused("report"); os.rmdir(os.path.join(self.run_dir, "report")); self.refused("report")

    def test_a_tarball_that_was_not_unpacked(self):
        self.put("host-1/phase2.tgz", "x\n"); self.refused("host-1", "round2_all.sh")

    def test_hosts_of_two_commits(self):
        self.put(self.at("env.txt"), f"sha={'d' * 40}\n"); self.refused("commit")

    def test_a_state_file_of_another_run_or_without_a_bucket(self):
        for text in (f"RUN_ID=art2-r1-9-9\nRESULTS_BUCKET={BUCKET}\n", f"RUN_ID={self.id}\n", f"RUN_ID={self.id}\nRESULTS_BUCKET=\n"): write(self.state, text); self.refused("state file", secret=BUCKET)
        os.remove(self.state); self.refused("state file")

    def test_a_commit_that_fails_leaves_nothing(self):
        hook = os.path.join(self.dest, ".git/hooks/pre-commit"); write(hook, "#!/bin/sh\nexit 1\n"); os.chmod(hook, 0o755); self.refused("git commit")

    def test_a_git_add_that_stages_something_else(self):
        bin_dir = os.path.join(self.d, "bin"); f = os.path.join(bin_dir, "git"); write(f, f'#!/bin/sh\n[ "$3" = add ] || exec "{shutil.which("git")}" "$@"\n'); os.chmod(f, 0o755)
        self.refused("git add did not stage exactly the new files", env={**os.environ, "PATH": bin_dir + os.pathsep + os.environ["PATH"]})


class Local(Case):
    def test_the_word_push_is_only_printed_and_there_is_no_network_in_the_script(self):
        """The script says that nothing was sent and prints the command for a person. The next test shows which programs it starts."""
        for f in OWN:
            with open(f) as fh: text = fh.read()
            self.assertEqual([l for l in text.splitlines() if re.search(r"(?i)(?<![a-z])push", l) and not l.strip().startswith('print(')], [], f)
            self.assertIsNone(re.search(r"(?<![a-z])(curl|wget|ssh|scp|rsync|gh(?!\[)|fetch|pull|urlopen|requests|socket|http\.client|urllib\.request|boto3)(?![a-z])", text), f)

    def test_it_calls_only_local_git_commands(self):
        bin_dir, log = os.path.join(self.d, "bin"), os.path.join(self.d, "log")
        for name in ("git", "aws", "gh", "curl", "ssh"):
            write(os.path.join(bin_dir, name), f'#!/bin/sh\nprintf "%s\\n" "{name} $3" >> "{log}"\n' + (f'exec "{shutil.which("git")}" "$@"\n' if name == "git" else "")); os.chmod(os.path.join(bin_dir, name), 0o755)
        p = self.publish(env={**os.environ, "PATH": bin_dir + os.pathsep + os.environ["PATH"]}); self.assertEqual(p.returncode, 0, p.stderr)
        with open(log) as fh: called = set(fh.read().splitlines())
        self.assertIn("git commit", called); self.assertLessEqual(called, {f"git {c}" for c in ("rev-parse", "symbolic-ref", "var", "ls-files", "diff", "add", "commit", "diff-tree", "cat-file")})


class Check(Case):
    """--check: the same rules for files that are committed by hand. It writes nothing."""
    PNG = b"\x89PNG\r\n\x1a\n"

    HEAD = (2).to_bytes(4, "big") + (3).to_bytes(4, "big") + bytes([8, 6, 0, 0, 0])   # 2 by 3 pixels, 8 bits, RGBA: as matplotlib writes it
    PIXELS = bytes(3 * (1 + 2 * 4))
    SIZE = (6299).to_bytes(4, "big") * 2 + b"\1"

    def chunk(self, kind, body=b"", crc=None): return len(body).to_bytes(4, "big") + kind + body + (zlib.crc32(kind + body).to_bytes(4, "big") if crc is None else crc)

    def png(self, *more, end=b"", head=None, pixels=None):
        data = zlib.compress(self.PIXELS) if pixels is None else pixels
        return (self.PNG + self.chunk(b"IHDR", self.HEAD if head is None else head) + b"".join(more) + self.chunk(b"IDAT", data[:5]) + self.chunk(b"IDAT", data[5:])
                + self.chunk(b"IEND") + end)

    def check(self, files, *more, state=True, folder=None):
        """folder: where the files stand. The other one is in no checkout and has the run id of the state file in its path."""
        folder, paths = folder or os.path.join(self.d, "by-hand", self.id), []
        for name, data in files.items(): write(os.path.join(folder, name), data); paths.append(os.path.join(folder, name))
        return subprocess.run(["bash", SCRIPT, "--check", *paths, *(["--state", self.state] if state else []), "--private-values", self.values, *more], capture_output=True, text=True)

    def test_a_table_a_host_file_and_a_figure_pass(self):
        soft = self.chunk(b"tEXt", b"Software\0Matplotlib version3.9.2, https://matplotlib.org/")
        p = self.check({"x-cpu.csv": "host,ops\nhost-0,111122223333\n", "host-0.jsonl": '{"hist": "%s"}\n' % BASE64, "c10.svg": "<svg><!-- p99 --></svg>\n", "c10.png": self.png(soft, self.chunk(b"pHYs", self.SIZE))})
        self.assertEqual(p.returncode, 0, p.stderr); self.assertIn("4 file(s) checked, nothing found", p.stdout); self.assertIn("Nothing was written", p.stdout)

    def test_a_private_value_in_any_of_them_is_refused_and_not_shown(self):
        for name in ("x-cpu.csv", "host-0.jsonl", "c10.svg", "t1.md"):
            for secret in (DOTS, BUCKET, PRIVATE[0], ARN, LOGIN):
                with self.subTest(name=name, secret=secret):
                    p = self.check({name: f"a\nb {secret} c\n"}); self.assertEqual(p.returncode, 1); self.assertIn(f"{name}:2:", p.stderr)
                    self.assertNotIn(secret.lower(), (p.stdout + p.stderr).lower())
        p = self.check({f"{BUCKET}.csv": "x\n"}); self.assertEqual(p.returncode, 1); self.assertNotIn(BUCKET, p.stderr)

    def test_a_picture_is_refused_without_its_svg_or_with_anything_else_in_it(self):
        svg = {"c10.svg": "<svg/>\n"}
        for says, files in (("give the SVG", {"c10.png": self.png()}), ("more in it than", {**svg, "c10.png": self.png(self.chunk(b"tEXt", b"Comment\0x"))}),
                            ("behind its end", {**svg, "c10.png": self.png(end=b"x")}), ("cut off", {**svg, "c10.png": self.png()[:-6]}), ("not a PNG", {**svg, "c10.png": b"x"})):
            with self.subTest(says): p = self.check(files); self.assertEqual(p.returncode, 1); self.assertIn(says, p.stderr)

    def test_it_needs_the_bucket_name_or_a_reason_and_an_archive_is_refused(self):
        p = self.check({"a.csv": "x\n"}, state=False); self.assertEqual(p.returncode, 1); self.assertIn("--state", p.stderr)
        p = self.check({"a.csv": "x\n"}, "--no-bucket-check", "no state file", state=False); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn("NOT compared", p.stdout)
        p = self.check({"a.tgz": gzip.compress(b"x")}); self.assertEqual(p.returncode, 1); self.assertIn("not plain UTF-8", p.stderr)

    def says_no(self, p, *says, secret=None):
        said = p.stdout + p.stderr; self.assertEqual(p.returncode, 1, said); self.assertNotIn("nothing found", said); self.assertNotIn("Traceback", said)
        for s in says: self.assertIn(s, p.stderr)
        if secret: self.assertNotIn(secret.lower(), said.lower())

    def test_every_file_of_a_repeated_check_is_checked_and_named(self):
        one = os.path.join(self.d, "by-hand", self.id, "one.csv"); write(one, f"a\n{BUCKET}\n")
        for more in (["--check", one], ["--check", one, "--check", one.replace("one.csv", "none.csv")]): self.says_no(self.check({"two.csv": "x\n"}, *more), "one.csv:2: bucket name", secret=BUCKET)
        write(one, "x\n"); p = self.check({"two.csv": "x\n"}, "--check", one); self.assertEqual(p.returncode, 0, p.stderr)
        for w in ("2 file(s) checked", "one.csv", "two.csv"): self.assertIn(w, p.stdout)

    def test_a_second_private_values_file_is_refused(self):
        """argparse takes the last one, and the values of the first would not be compared."""
        other = os.path.join(self.d, "other"); write(other, "made-up-other\n"); os.chmod(other, 0o600)
        self.says_no(self.check({"a.csv": f"{PRIVATE[0]}\n"}, "--private-values", other), "--private-values", "once", secret=PRIVATE[0])
        self.refused("--private-values", "once", more=["--private-values", other])

    def test_it_does_not_run_without_private_values(self):
        for text in (None, "", " \n\n"):
            with self.subTest(text):
                if text is None: self.values = os.path.join(self.d, "not-there")
                else: self.values = os.path.join(self.d, "blank"); write(self.values, text); os.chmod(self.values, 0o600)
                self.says_no(self.check({"a.csv": "x\n"}), "the private values file is")
        p = subprocess.run(["bash", SCRIPT, "--check", self.state, "--state", self.state], capture_output=True, text=True); self.assertEqual(p.returncode, 2); self.assertIn("--private-values", p.stderr)

    def test_the_folders_in_a_checkout_are_checked_like_the_name(self):
        for secret in (BUCKET, PRIVATE[0], DOTS, INSTANCE, LOGIN, ACCOUNT):
            with self.subTest(secret): self.says_no(self.check({"a.csv": "x\n"}, folder=os.path.join(self.dest, "results", secret, self.id)), "in the file name", "a.csv", secret=secret)
        # Behind a link it is the folder that the file is really in.
        write(os.path.join(self.dest, BUCKET, "a.csv"), "x\n"); link = os.path.join(self.d, "link"); os.symlink(os.path.join(self.dest, BUCKET), link)
        self.says_no(self.check({"a.csv": "x\n"}, folder=link), "bucket name in the file name", secret=BUCKET)
        p = self.check({"a.csv": "x\n"}, folder=os.path.join(self.dest, "results/throughput", self.id)); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn(f"results/throughput/{self.id}/a.csv", p.stdout); self.assertNotIn("in no git checkout", p.stdout)

    def test_outside_a_checkout_it_says_that_the_folders_were_not_checked(self):
        """There the path is the one of this computer, and it is not what is committed."""
        p = self.check({"a.csv": "x\n"}, folder=os.path.join(self.d, PRIVATE[0], self.id)); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("in no git checkout", p.stdout); self.assertNotIn(PRIVATE[0], p.stdout + p.stderr)

    def test_a_png_with_text_in_its_headers_or_behind_its_pixels(self):
        svg, text = {"c10.svg": "<svg/>\n"}, BUCKET.encode()
        soft = lambda version: self.chunk(b"tEXt", b"Software\0Matplotlib version" + version.encode() + b", https://matplotlib.org/")
        planted = {"a long IHDR": self.png(head=self.HEAD + text), "text for an IHDR": self.png(head=(text * 2)[:13]), "a second IHDR": self.png(self.chunk(b"IHDR", self.HEAD)),
                   "a long pHYs": self.png(self.chunk(b"pHYs", self.SIZE + text)), "text for a pHYs": self.png(self.chunk(b"pHYs", text[:8] + b"\1")),
                   "two pHYs": self.png(self.chunk(b"pHYs", self.SIZE), self.chunk(b"pHYs", self.SIZE)),
                   "behind the compressed pixels": self.png(pixels=zlib.compress(self.PIXELS) + text), "behind the last row": self.png(pixels=zlib.compress(self.PIXELS + text)),
                   "in the filter bytes": self.png(pixels=zlib.compress(b"".join(text[i:i + 1] + bytes(8) for i in range(3)))), "no pixels": self.png(pixels=text),
                   "too few pixels": self.png(pixels=zlib.compress(self.PIXELS[:-1])), "pixels cut off": self.png(pixels=zlib.compress(self.PIXELS)[:-2]),
                   "in a checksum": self.png(self.chunk(b"IDAT", crc=text[:4])), "in the end": self.png()[:-12] + self.chunk(b"IEND", text),
                   "an address for a version": self.png(soft(DOTS)), "an account for a version": self.png(soft(ACCOUNT)), "two versions": self.png(soft("3.9.2"), soft("3.9.3"))}
        self.assertEqual(self.check({**svg, "c10.png": self.png(soft("3.11.2"), self.chunk(b"pHYs", self.SIZE))}).returncode, 0)
        for what, data in planted.items():
            with self.subTest(what): self.says_no(self.check({**svg, "c10.png": data}), "c10.png: ", secret=BUCKET)

    def test_an_svg_with_a_picture_or_another_file_in_it(self):
        inside = base64.b64encode(b"a made-up picture").decode()
        planted = (f'<image href="data:image/png;base64,{inside}"/>', f'<IMAGE xlink:href="x.png"/>', f'<svg:image href="x.png"/>', f'<a style="fill:url(data:image/png,{inside})"/>',
                   f'<a href="data&#58;image/png;base64,{inside}"/>', f'<a href="data:\nimage/png;\nbase64,{inside}"/>', "<foreignObject><p>x</p></foreignObject>", '<feImage href="x"/>',
                   '<!DOCTYPE svg [<!ENTITY a "x">]>')
        for text in planted:
            with self.subTest(text): self.says_no(self.check({"c10.svg": f"<svg>\n{text}\n</svg>\n"}), "c10.svg: ", "cannot be read")
        for text in ("Data: host-0/host-0.jsonl", "MADE-UP DATA: requests/s"):
            with self.subTest(text): p = self.check({"c10.svg": f"<svg><text>{text}</text></svg>\n"}); self.assertEqual(p.returncode, 0, p.stderr)
        self.put("report/p99.svg", f"<svg>{planted[0]}</svg>\n"); self.refused("report/p99.svg: ", "cannot be read")

    def test_no_message_shows_a_12_digit_number_from_a_name(self):
        link = os.path.join(self.d, "by-hand", self.id, f"{ACCOUNT}.csv"); write(os.path.join(self.d, "x"), "x\n"); os.makedirs(os.path.dirname(link)); os.symlink(os.path.join(self.d, "x"), link)
        self.says_no(self.check({"a.csv": "x\n"}, "--check", link), "12-digit number", "a link", secret=ACCOUNT)
        self.says_no(self.check({f"{ACCOUNT}.png": self.png()}), "12-digit number", "give the SVG", secret=ACCOUNT)
        self.says_no(self.check({f"{ACCOUNT}.png": b"x", f"{ACCOUNT}.svg": "<svg/>\n"}), "12-digit number", "not a PNG", secret=ACCOUNT)
        os.symlink(os.path.join(self.d, "x"), os.path.join(self.run_dir, "report", f"{ACCOUNT}.md")); self.refused("12-digit number", "a link", secret=ACCOUNT)

    def test_the_state_file_has_to_be_of_the_run_that_the_files_name(self):
        other = "art2-rtput-1700000000-2"
        self.says_no(self.check({"a.csv": "x\n"}, folder=os.path.join(self.d, "by-hand", other)), other, "--state")           # in the path
        self.says_no(self.check({f"{other}-cpu.csv": "x\n"}), other, "--state")                                              # in the name
        for name in ("t1.md", "c10.svg"): self.says_no(self.check({name: f"<svg>\nhost file {other}/host-0\n"}), other, "--state")   # in the text
        second = os.path.join(self.d, "second.state"); write(second, f"RUN_ID={other}\nRESULTS_BUCKET={BUCKET}-two\n")
        p = self.check({"t1.md": f"{other}\n"}, "--state", second); self.assertEqual(p.returncode, 0, p.stderr)
        for w in (self.id, other): self.assertIn(w, p.stdout)
        self.says_no(self.check({"t1.md": f"{other}\n{BUCKET}-two\n"}, "--state", second), "t1.md:2: bucket name", secret=BUCKET)
        write(second, f"RUN_ID={ACCOUNT}\nRESULTS_BUCKET={BUCKET}\n"); self.says_no(self.check({"a.csv": "x\n"}, "--state", second), "RUN_ID", secret=ACCOUNT)

    def launched(self):
        """The rounds in the run ids that round2_launch.sh accepts, from its own line: r1 to r5, rcmp, ..."""
        with open(os.path.join(ROOT, "scripts/round2_launch.sh")) as fh: found = re.findall(r"^check_run_id\(\) \{ check RUN_ID 'art2-\(([^)]*)\)-\[0-9\]\+-\[0-9\]\+'; \}", fh.read(), re.MULTILINE)
        self.assertEqual(len(found), 1, "check_run_id of round2_launch.sh has another form")
        rounds = []
        for part in found[0].split("|"):
            m = re.fullmatch(r"([a-z0-9]+)(?:\[(\d)-(\d)\])?", part); self.assertIsNotNone(m, part)
            rounds += [f"{m[1]}{n}" for n in range(int(m[2]), int(m[3]) + 1)] if m[2] else [part]
        return rounds

    def test_every_round_that_the_launcher_makes_is_known(self):
        rounds = self.launched(); self.assertLessEqual({"r1", "r5", "rcmp", "rtput", "rrt2"}, set(rounds)); self.assertNotIn("r6", rounds)
        self.assertEqual([r for r in rounds if not script.RUN_ID.fullmatch(f"art2-{r}-1700000000-2")], [], "publish_results.py does not know these")

    def test_a_file_of_each_round_needs_the_state_file_of_its_run(self):
        """cmp: the id of the comparison before it was called rcmp."""
        for r in ("r1", "r2", "r3", "r4", "r5", "rcmp", "cmp", "rnext", "rtput", "rrt2", "rp1", "rorder", "rtimers", "rwake"):
            with self.subTest(r):
                run = f"art2-{r}-1700000000-2"; self.says_no(self.check({"t.md": f"made from {run}\n"}), f"names {run}", "--state")
                own = os.path.join(self.d, "own.state"); write(own, f"RUN_ID={run}\nRESULTS_BUCKET={BUCKET}-two\n")
                p = self.check({"t.md": f"made from {run}\n"}, "--state", own); self.assertEqual(p.returncode, 0, p.stderr); self.assertIn(run, p.stdout)
                self.says_no(self.check({"t.md": f"made from {run}\n{BUCKET}-two\n"}, "--state", own), "t.md:2: bucket name", secret=BUCKET)

    def test_a_file_that_names_no_run_is_named_beside_the_runs_of_the_state_files(self):
        p = self.check({"a.csv": "x\n"}, folder=os.path.join(self.d, "elsewhere")); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn(f"compared with the bucket name of: {self.id}", p.stdout); self.assertRegex(p.stdout, r"name no run.*:\n  a\.csv\n")
        self.assertNotIn("name no run", self.check({"b.csv": "x\n"}).stdout)
        p = self.check({"c10.svg": f"<svg>{self.id}</svg>\n", "c10.png": self.png()}, folder=os.path.join(self.d, "figures")); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertNotIn("name no run", p.stdout)   # the SVG speaks for its PNG



class Histograms(Case):
    """A host file of a throughput run holds HdrHistograms in base64, and any capital letters can stand in those by chance. All counts are made up."""
    KEY = re.compile(r"(?<![A-Z0-9])A[KS]IA[A-Z0-9]{16}(?![A-Z0-9])")
    HIT = [0, 2, 6609, 6669, 2, 68, 4232, 26, 47, -5384, 3839, 2420, -59, 1783, 18, 1809, -313, 1]   # its base64 holds a run that has the shape of a key

    def varint(self, n):
        n, out = 2 * n if n >= 0 else -2 * n - 1, b""
        while n > 127: n, out = n >> 7, out + bytes([n & 127 | 128])
        return out + bytes([n])

    def pack(self, body, head=(0, 3, 1, 60 * 10 ** 9, 1.0), size=None): return struct.pack(">IIIIQQd", 0x1c849313, len(body) if size is None else size, *head) + body

    def hist(self, runs): return base64.b64encode(self.pack(b"".join(map(self.varint, runs)))).decode()

    def point(self, text, **other):
        """A point whose percentiles are read from the histogram by another script."""
        counts = latency_tables.histogram(text); p50, p75, p99 = (latency_tables.at_share(counts, q) for q in (.5, .75, .99)); n = sum(c for _, c in counts)
        return {"name": "c50", "p50": p50, "p75": p75, "p99": p99, "p99.9": latency_tables.at_share(counts, .999) if n > 100_000 else None, "uncorrected_p99": p99,
                "histogram": text, "uncorrected_histogram": text, **other}

    def host(self, *points, name="host-0.jsonl", **other): return self.check_text(name, json.dumps({"trial": "smol-base", "points": points, **other}) + "\n")

    def check_text(self, name, text):
        path = os.path.join(self.d, "by-hand", self.id, name); write(path, text)
        return subprocess.run(["bash", SCRIPT, "--check", path, "--state", self.state, "--private-values", self.values], capture_output=True, text=True)

    def says_no(self, p, *says, secret=None):
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr); self.assertNotIn("Traceback", p.stderr)
        for w in says: self.assertIn(w, p.stderr)
        if secret: self.assertNotIn(secret.lower(), (p.stdout + p.stderr).lower())

    def test_a_histogram_that_holds_a_key_by_chance_passes(self):
        text = self.hist(self.HIT); self.assertRegex(text, self.KEY)
        for points in ([self.point(text)], [self.point(text), self.point(self.hist([0, 5, -3, 7]))], [self.point(text, echoes=40_000)], [self.point(text), self.point(text, histogram="", uncorrected_histogram="")]):
            p = self.host(*points); self.assertEqual(p.returncode, 0, p.stderr)

    def test_the_same_text_anywhere_else_is_refused(self):
        text = self.hist(self.HIT); good = self.point(text); key = self.KEY.search(text)[0]
        self.says_no(self.host(good, note=text), "host-0.jsonl:1: AWS access key", secret=key)
        self.says_no(self.host(good, steps=[{"histogram": text}]), "AWS access key"); self.says_no(self.host(good, histogram=text), "AWS access key")
        self.says_no(self.host({**good, "other": text}), "AWS access key"); self.says_no(self.host({**good, "name": key}), "AWS access key", secret=key)
        self.says_no(self.host({**good, "in": {"histogram": text}}), "AWS access key")
        for name in ("t1.md", "x.jsonl", "host-0.json", "host-0.csv"): self.says_no(self.host(good, name=name), "AWS access key")
        line = json.dumps({"points": [good]}); twice = line.replace('"histogram": ', f'"histogram": "{key}", "histogram": ', 1); self.assertNotEqual(line, twice)
        self.says_no(self.check_text("host-0.jsonl", twice + "\n"), "AWS access key", secret=key)   # a reader of JSON takes the second one

    def test_a_text_there_that_is_no_histogram_is_refused(self):
        text = self.hist(self.HIT); good = self.point(text); key = ACCESS_KEYS[0]; raw = base64.b64decode(text); body = raw[40:]
        b64 = lambda data: base64.b64encode(data).decode()
        for what, bad in {"a key": key, "words": "made up", "a number": 5, "a list": [key], "null": None, "a key behind it": text + key, "a key before it": key + text, "bytes behind it": b64(raw + key.encode()),
                          "a space in it": text[:8] + " " + text[8:], "no padding": text.rstrip("=") if text.endswith("=") else text + "=", "cut off": b64(raw[:-1]), "only a header": b64(self.pack(b"")),
                          "a wrong length": b64(self.pack(body, size=len(body) + 1)), "another cookie": b64(b"\0" + raw[1:]), "another top value": b64(self.pack(body, (0, 3, 1, 10 ** 9, 1.0))),
                          "an offset": b64(self.pack(body, (7, 3, 1, 60 * 10 ** 9, 1.0))), "other digits": b64(self.pack(body, (0, 2, 1, 60 * 10 ** 9, 1.0))), "another ratio": b64(self.pack(body, (0, 3, 1, 60 * 10 ** 9, 0.0))),
                          "a count written longer": b64(self.pack(b"\x84\0" + body[1:])), "two runs of zeros": self.hist([0, 5, -3, -4, 5]), "a run of one zero": self.hist([0, 5, -1, 5]), "zeros one by one": self.hist([0, 5, 0, 0, 5]),
                          "zeros at the end": self.hist([0, 5, -9]), "more places than it has": self.hist([0, 5, -30_000, 5]), "a huge count": self.hist([0, 1 << 60])}.items():
            for field in ("histogram", "uncorrected_histogram"):
                with self.subTest(what, field=field): self.says_no(self.host({**good, field: bad}), "host-0.jsonl:1: ", "not the histogram", secret=key)

    def test_a_histogram_that_does_not_fit_its_record_is_refused(self):
        good = self.point(self.hist(self.HIT))
        for change in ({"p50": good["p50"] + 1}, {"p75": 1}, {"p99": 1}, {"p99.9": 1}, {"uncorrected_p99": 1}, {"echoes": 5}, {"p50": None}):
            with self.subTest(change): self.says_no(self.host({**good, **change}), "not the histogram")

    def test_the_ends_of_what_the_harness_can_write(self):
        """The figures of each point are read from its own histogram, so only the rule that is named can refuse it."""
        top = 25 * 1024 + (60 * 10 ** 9 >> 25)   # the place of 60 s: 25 half buckets of 1,024 before it, and steps of 2^25 ns
        self.assertGreaterEqual(latency_tables.histogram(self.hist([-top, 5]))[0][0], 60 * 10 ** 9); self.assertLess(latency_tables.histogram(self.hist([-(top - 1), 5]))[0][0], 60 * 10 ** 9)
        for what, runs in {"1 ns": [0, 5], "60 s": [-top, 5], "the most echoes": [0, 1 << 40], "100,000 echoes": [0, 100_000], "one more": [0, 100_001], "nothing": [0]}.items():
            with self.subTest(what):
                point = self.point(self.hist(runs)) if what != "nothing" else {"p50": 0, "p75": 0, "p99": 0, "p99.9": None, "uncorrected_p99": 0, "histogram": self.hist(runs), "uncorrected_histogram": self.hist(runs)}
                self.assertEqual(point["p99.9"] is not None, what in ("the most echoes", "one more")); p = self.host(point); self.assertEqual(p.returncode, 0, p.stderr)
        for what, runs in {"a latency of 0": [5], "0 and more": [5, 5], "over 60 s": [-(top + 1), 5], "the last place": [-(27 * 1024 - 1), 5], "a place that is not there": [-27 * 1024, 5], "too many echoes": [0, (1 << 40) + 1]}.items():
            with self.subTest(what): self.says_no(self.host(self.point(self.hist(runs))), "not the histogram")

    def test_a_second_spelling_of_the_same_bytes_is_refused(self):
        """The spare bits in front of the "=" are 0 when the harness writes them."""
        text = next(t for t in (self.hist([0, 5, 5]), self.hist([0, 5, 5, 5])) if t.endswith("=")); body = text.rstrip("="); letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        other = body[:-1] + letters[letters.index(body[-1]) + 1] + text[len(body):]
        self.assertEqual(base64.b64decode(other), base64.b64decode(text)); self.assertEqual(self.host(self.point(text)).returncode, 0); self.says_no(self.host(self.point(other)), "not the histogram")

    def test_a_private_value_spelled_in_the_base64_text(self):
        """It is not in the bytes. From 8 letters and digits on it does not stand there by chance; a shorter one can, and the docs say so."""
        text = self.hist(self.HIT); at = self.KEY.search(text).start()
        for size, code in ((8, 1), (12, 1), (7, 0)):
            with self.subTest(size):
                secret = text[at + 2:at + 2 + size]; write(self.values, f"{secret[:3]}-{secret[3:].lower()}\n"); os.chmod(self.values, 0o600); p = self.host(self.point(text)); self.assertEqual(p.returncode, code, p.stderr)
                if code: self.says_no(p, "host-0.jsonl:1: private value", secret=secret)
        write(self.values, PRIVATE[0] + "\n"); bucket = text[at + 1:at + 13].lower(); write(self.state, f"RUN_ID={self.id}\nRESULTS_BUCKET={bucket}\n"); self.says_no(self.host(self.point(text)), "host-0.jsonl:1: bucket name", secret=bucket)

    def test_the_bytes_of_a_histogram_are_scanned(self):
        """A private value written as counts: each letter is one count, or a run of zeros."""
        secret = "hidden-role"; write(self.values, secret + "\n"); os.chmod(self.values, 0o600)
        for before in ([0, 5], [0, 5, 5], [0, 5, 5, 5]):
            text = self.hist([*before, *(-(b + 1) // 2 if b & 1 else b // 2 for b in secret.encode()), 5]); self.assertIn(secret.encode(), base64.b64decode(text))
            self.says_no(self.host(self.point(text)), "private value", secret=secret)


if __name__ == "__main__": unittest.main()

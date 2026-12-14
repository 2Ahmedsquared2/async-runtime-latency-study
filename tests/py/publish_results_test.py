"""scripts/publish_results.sh copies a collected run to a results branch, or refuses before it writes anything.
Every run folder, and every private value planted in one, is made up. The values are put together from pieces, so that none of them
stands in this file. No real collected run is read."""
import json, os, re, shutil, subprocess, sys, tempfile, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import round1_report_test as collected
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SCRIPT = os.path.join(ROOT, "scripts", "publish_results.sh")
OWN = [SCRIPT, SCRIPT[:-3] + ".py", os.path.join(ROOT, "scripts", "check_no_addresses.py")]   # the script and what it calls of its own
COLS, SHA = collected.COLS, "c" * 40
KINDS = {"round1": "r1", "round2": "r2", "comparison": "cmp"}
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
                self.put(self.at(f + ".json", i, n), json.dumps({"p50": 1, "p99": 111122223333, "count": 5, "hist": HEX, "hist_base64_v2": BASE64}))
                self.put(self.at(f + ".err", i, n), "made-up warning: 127.0.0.1:80, tokio::runtime::task\n" if rep == 2 else "")
                rows.append(f'{self.rnd},{label},tokio-base,tokio-knob,spawn,{rep},"",1,2,3,5,x86_64-8cpu-made-up,{SHA},results/{self.rnd}/{f}.json,10,{"b" * 64},0,{rep},1')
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
        a = ["--state", self.state] if state else []
        return subprocess.run(["bash", SCRIPT, self.run_dir, dest or self.dest, *a, *more], cwd=self.d, capture_output=True, text=True, env=env)

    def snapshot(self, d): return files(d), git(d, "rev-parse", "HEAD"), git(d, "status", "--porcelain", "--ignored")

    def refused(self, *says, secret=None, more=(), dest=None, state=True):
        d = dest or self.dest; before = self.snapshot(d); p = self.publish(*more, dest=d, state=state); said = p.stdout + p.stderr
        self.assertNotEqual(p.returncode, 0, said); self.assertNotIn("Traceback", said)
        for s in says: self.assertIn(s, p.stderr)
        if secret: self.assertNotIn(secret.lower(), said.lower())
        self.assertEqual(self.snapshot(d), before); return p


class Published(Case):
    def note(self, dest=None):
        with open(os.path.join(dest or self.dest, "results", self.rnd, self.id, "NOTE.md")) as fh: return fh.read()

    def test_round_2_gives_exactly_these_files_in_one_commit(self):
        self.make("round2", 2); old = git(self.dest, "rev-parse", "HEAD"); p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        base = f"results/round2/{self.id}"; want = [f"{base}/{f}" for f in ("NOTE.md", "hosts_launched", "report/PERCENTILES.md", "report/VERDICTS.md")]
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
        self.assertIn(os.path.join(self.dest, base), p.stdout); self.assertIn("Nothing was pushed", p.stdout); self.assertNotIn(BUCKET, p.stdout + p.stderr)

    def test_the_folder_that_collect_and_round2_all_leave_is_published(self):
        shutil.rmtree(self.run_dir)
        for i in (0, 1): collected.host(self.run_dir, i)
        self.put("hosts_launched", "2\n"); r = collected.report(self.run_dir); self.assertEqual(r.returncode, 0, r.stderr)
        p = self.publish(); self.assertEqual(p.returncode, 0, p.stderr)
        got = git(self.dest, "show", "--name-only", "--format=").split(); self.assertTrue(any(f.endswith(".json") for f in got))
        self.assertFalse([f for f in got if f.endswith((".tgz", "index-host1.csv", "/phase1/NOTE.md"))])   # tarballs, and files of the host's clone
        h, trial, wl, _ = collected.FAILED; self.assertEqual([f for f in got if f.endswith(".err") and f"/{trial}/" in f], [f"results/round1/{self.id}/{h}/phase1/aws-unpinned/{trial}/{wl}/rep4.err"])
        self.assertIn("Runs per cell: 10", self.note()); self.assertIn("have fewer", self.note())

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

    def test_partial_hosts_are_checked_too(self):
        shutil.rmtree(os.path.join(self.run_dir, "host-1")); shutil.rmtree(os.path.join(self.run_dir, "unpacked/host-1")); self.put("partial-host-1/DONE", BUCKET)
        self.refused("partial-host-1/DONE", "bucket", secret=BUCKET, more=["--incomplete"])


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


class Local(Case):
    def test_no_word_push_and_no_network_in_the_script(self):
        """The whole word: the script has to say that nothing was pushed."""
        for f in OWN:
            with open(f) as fh: text = fh.read()
            self.assertIsNone(re.search(r"(?i)(?<![a-z])push(?![a-z])", text), f)
            self.assertIsNone(re.search(r"(?<![a-z])(curl|wget|ssh|scp|rsync|gh|fetch|pull|urlopen|requests|socket|http\.client|urllib\.request|boto3)(?![a-z])", text), f)

    def test_it_calls_only_local_git_commands(self):
        bin_dir, log = os.path.join(self.d, "bin"), os.path.join(self.d, "log")
        for name in ("git", "aws", "gh", "curl", "ssh"):
            write(os.path.join(bin_dir, name), f'#!/bin/sh\nprintf "%s\\n" "{name} $3" >> "{log}"\n' + (f'exec "{shutil.which("git")}" "$@"\n' if name == "git" else "")); os.chmod(os.path.join(bin_dir, name), 0o755)
        p = self.publish(env={**os.environ, "PATH": bin_dir + os.pathsep + os.environ["PATH"]}); self.assertEqual(p.returncode, 0, p.stderr)
        with open(log) as fh: called = set(fh.read().splitlines())
        self.assertIn("git commit", called); self.assertLessEqual(called, {f"git {c}" for c in ("rev-parse", "symbolic-ref", "var", "ls-files", "diff", "add", "commit")})


if __name__ == "__main__": unittest.main()

"""The whole way to round 3 with the real scripts: reports of rounds 1 and 2, round 3's trials file made from them, the launcher's dry run
with the real checker, and the report of round 3. Only the runs are made up, and no measured number is in here. The scripts run in a copy of
scripts/ and configs/, so no trials file is left in the repository, and nothing reaches AWS: plan makes no aws call."""
import csv, glob, io, json, math, os, random, shutil, subprocess, sys, tempfile, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import round1_report_test as r1

PASSES = ("aws-unpinned", "aws-pinned")
HOSTS = ("host-0", "host-1")
R3 = "configs/round3/trials"
# (trial, workload): p99 ratio to the base on host-0 and host-1, the same in both passes.
PLANTED2 = {("tokio-mimalloc", "spawn"): (.70, .72), ("smol-mimalloc", "spawn"): (.70, 1)}
# tokio-all is .70 of the base in spawn. Leaving mimalloc out: 1.40 of tokio-all there. Leaving workers2 out: no change in spawn, .70 in wake.
PLANTED3 = {("tokio-all", "spawn"): (.70, .70), ("tokio-all-no-tokio-mimalloc", "spawn"): (.98, .98),
            ("tokio-all-no-tokio-workers2", "spawn"): (.70, .70), ("tokio-all-no-tokio-workers2", "wake"): (.70, .70)}

# The golden answer, written by hand from the rule and the planted cases. Settings stand in the order of the trials files.
BIN, MM = "target/release/async-runtime-latency", "target/release-mimalloc/async-runtime-latency"
BODY = ['tokio-base|' + BIN + '|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}',
        'tokio-all|' + MM + '|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":2}',
        'tokio-all-no-tokio-workers2|' + MM + '|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}',
        'tokio-all-no-tokio-mimalloc|' + BIN + '|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","worker_threads":2}',
        '# contrast: tokio-all|tokio-base',
        '# contrast: tokio-all-no-tokio-workers2|tokio-all',
        '# contrast: tokio-all-no-tokio-mimalloc|tokio-all']
FATES = {"tokio-workers2": ("round 1", "on"), "tokio-mimalloc": ("round 2", "on"), "tokio-workers1": ("round 1", "lost the tie to tokio-workers2"),
         "tokio-ei1": ("round 1", "trade-off"), "tokio-gqi1": ("round 1", "one host only"), "tokio-keepalive": ("round 1", "one host only"),
         "smol-mimalloc": ("round 2", "one host only")}
# (knob, base, workload): verdict and ratio. Every other cell of the three contrasts shows no difference.
WANT3 = {("tokio-all", "tokio-base", "spawn"): ("BETTER", .70), ("tokio-all-no-tokio-mimalloc", "tokio-all", "spawn"): ("WORSE", 1.40),
         ("tokio-all-no-tokio-workers2", "tokio-all", "wake"): ("BETTER", .70)}


def active(path):
    with open(path) as fh: return [l.strip().split("|") for l in fh if l.strip() and not l.startswith("#")]


def host(run, i, rnd, trials, planted):
    """host-<i> of a round with both passes as `collect` leaves it. phase2.tgz is packed after the second pass, so it repeats the rows of
    the first; partial.tgz is the last one sent."""
    rng, rows, root, d = random.Random(f"{rnd}|{i}"), [], f"results/{rnd}", os.path.join(run, f"host-{i}"); files = {}
    for n, label in enumerate(PASSES, 1):
        new = []
        for trial, _, rt, env in trials:
            for w, wl in enumerate(r1.WLS):
                for rep in range(1, 11):
                    f = f"{root}/{label}/{trial}/{wl}/rep{rep}.json"
                    p99 = round(10000 * (w + 1) * (1 + .2 * i) / n * planted.get((trial, wl), (1, 1))[i] * math.exp(rng.gauss(0, .01)))
                    count = 2900 if wl == "timer1ms" else 500000
                    files[f] = json.dumps({"p50": p99 // 2, "p99": p99, "p999": p99 * 2, "count": count}).encode()
                    new.append([rnd, label, trial, rt, wl, rep, env, p99 // 2, p99, p99 * 2, count, "x86_64-8cpu-made-up", "c" * 40, f,
                                30 if wl == "timer1ms" else 10, "b" * 64, int(count >= 100000), rep, 1])
        rng.shuffle(new); rows += new; s = io.StringIO(); csv.writer(s, lineterminator="\n").writerows([r1.COLS] + rows)
        files[f"{root}/order-{label}-seed1.txt"] = b""; files[f"{root}/env.txt"] = f"sha={'c' * 40}\nhost_index={i}\n".encode()
        files[f"{root}/index.csv"] = s.getvalue().encode(); files[f"{root}/status.txt"] = b""
        r1.tgz(os.path.join(d, f"phase{n}.tgz"), files)
    r1.tgz(os.path.join(d, "partial.tgz"), {f"{root}/index.csv": files[f"{root}/index.csv"]})
    for name in ("STARTED", "DONE"):
        with open(os.path.join(d, name), "w") as fh: fh.write("exit=0\n")


def launched(run):
    with open(os.path.join(run, "hosts_launched"), "w") as fh: fh.write("2\n")


class Path(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        t = tempfile.TemporaryDirectory(); cls.addClassCleanup(t.cleanup); top = os.path.realpath(t.name); cls.copy = os.path.join(top, "repo")
        # Nothing of the caller's shell may change the plan or reach an account; the same names as in tests/sh/round3_launch.sh.
        drop = ("RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S MEASURE_S "
                "MEASURE_S_timer1ms MEASURE_S_timer100us ROUND1_REPORT ROUND2_REPORT INSTANCE_PROFILE RESULTS_BUCKET RETRY_S STATE_DIR").split()
        cls.env = {k: x for k, x in os.environ.items() if k not in drop and not k.startswith(("AWS_", "GIT_"))}
        cls.env.update(AWS_ENV_FILE="/dev/null", AWS_ENDPOINT_URL="http://127.0.0.1:1", AWS_CONFIG_FILE="/dev/null", AWS_SHARED_CREDENTIALS_FILE="/dev/null",
                       AWS_EC2_METADATA_DISABLED="true")
        for d in ("scripts", "configs"): shutil.copytree(os.path.join(r1.ROOT, d), os.path.join(cls.copy, d), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.rmtree(os.path.join(cls.copy, "configs/round3"), ignore_errors=True); os.makedirs(os.path.join(cls.copy, "configs/round3"))
        shutil.copy(os.path.join(r1.ROOT, "configs/round3/incompatible"), os.path.join(cls.copy, "configs/round3"))   # never a trials file made earlier

        one, two, three = (os.path.join(cls.copy, f"results/round{n}/art2-r{n}-1-1") for n in (1, 2, 3))
        for i in (0, 1): r1.host(one, i)
        launched(one); cls.ok("scripts/round2_all.sh", one)

        for i in (0, 1): host(two, i, "round2", [t for t in active(os.path.join(r1.ROOT, "configs/round2/trials")) if t[2] in ("tokio-knob", "smol")], PLANTED2)
        launched(two); cls.ok("scripts/round2_all.sh", two)
        cls.ok("scripts/round2_verdict.py", *sorted(glob.glob(two + "/unpacked/host-*/phase*/results/round2/index.csv")), "--labels", " ".join(PASSES),
               "--trials", "configs/round2/trials", "--out", two + "/report")

        cls.trials, cls.decisions, cls.run3 = os.path.join(cls.copy, R3), os.path.join(top, "decisions.md"), three
        cls.ok("scripts/round3_trials.py", "make", "--round1-report", one + "/report/VERDICTS.md", "--round1-trials", "configs/round1/screening.trials",
               "--round2-report", two + "/report/VERDICTS.md", "--round2-trials", "configs/round2/trials", "--out", cls.trials, "--decisions", cls.decisions)

        for i in (0, 1): host(three, i, "round3", active(cls.trials), PLANTED3)
        launched(three); cls.ok("scripts/round2_all.sh", three)

    @classmethod
    def run_in_copy(cls, script, *args, **env):
        return subprocess.run([sys.executable if script.endswith(".py") else "bash", script, *args], cwd=cls.copy, env={**cls.env, **env}, capture_output=True, text=True)

    @classmethod
    def ok(cls, *a):
        p = cls.run_in_copy(*a)
        if p.returncode: raise AssertionError(f"{a[0]} exit {p.returncode}\n{p.stdout[-2000:]}\n{p.stderr[-2000:]}")

    def test_round_2_shows_what_was_planted_in_both_passes(self):
        got, lines = r1.read(os.path.join(self.copy, "results/round2/art2-r2-1-1/report/VERDICTS.md"), (0, 1, 3))
        self.assertEqual(lines[0], "# Round-2 verdicts per host: 2 hosts, exploratory")
        for i, h in enumerate(HOSTS):
            for lb in PASSES:
                for k in ("tokio-mimalloc", "smol-mimalloc"):
                    for w in r1.WLS: self.assertEqual(got[h][lb, k, w][-1], r1.word(PLANTED2.get((k, w), (1, 1))[i]), (h, lb, k, w))

    def test_the_trials_file_is_the_one_the_rule_gives(self):
        with open(self.trials) as fh: lines = fh.read().splitlines()
        self.assertEqual([l for l in lines if not l.startswith("#") or l.startswith("# contrast")], BODY)
        self.assertEqual([l for l in lines if l.endswith("no setting passed, no round 3")],
                         [f"# {rt}: no setting passed, no round 3" for rt in ("compio", "smol", "glommio", "monoio", "uring")])
        p = self.run_in_copy("scripts/round3_trials.py", "check", R3); self.assertEqual((p.returncode, p.stderr), (0, ""))

    def test_the_decisions_name_the_fate_of_each_planted_knob(self):
        with open(self.decisions) as fh: rows = [[c.strip() for c in l.strip().strip("|").split("|")] for l in fh if l.startswith("| ")]
        got = {c[0]: tuple(c[1:3]) for c in rows}
        self.assertEqual({k: got.get(k) for k in FATES}, FATES)
        self.assertEqual({k for k, f in got.items() if f[1] == "on"}, {"tokio-workers2", "tokio-mimalloc"})

    def test_the_plan_takes_the_file_with_the_registered_numbers(self):
        p = self.run_in_copy("scripts/round2_launch.sh", "plan", ROUND="3"); self.assertEqual(p.returncode, 0, p.stderr)
        self.assertNotIn("DEVIATION", p.stdout + p.stderr); self.assertIn("DRY RUN: nothing launched", p.stdout)
        self.assertRegex(p.stdout, r"(?m)^PLAN run_id=art2-r3-\S+ .* hosts=2 .* runs/cell=10$")
        # 4 trials x (3 x (1 + 10) s + (1 + 30) s) = 256 s; x 10 runs x 2 passes = 5120 s on each host; 2 hosts x 5120 / 3600 h x $0.357 = $1.02
        self.assertIn('ESTIMATE trials_file=configs/round3/trials trials=4 workloads="spawn wake timer1ms echo64" reps=10 phases=2 est_s_per_host=5120 '
                      "est_cost_usd=1.02 ", p.stdout)

    def test_the_plan_refuses_a_pair_from_the_table(self):
        with open(self.trials) as fh: good = fh.read()
        def back():
            with open(self.trials, "w") as fh: fh.write(good)
        self.addCleanup(back)
        with open(self.trials, "w") as fh:
            fh.write("\n".join([BODY[0], "tokio-all|" + BIN + '|tokio-knob|ARL_KNOBS={"flavor":"current_thread","worker_threads":2}', BODY[4]]) + "\n")
        p = self.run_in_copy("scripts/round2_launch.sh", "plan", ROUND="3"); self.assertNotEqual(p.returncode, 0); self.assertNotIn("PLAN", p.stdout)
        self.assertIn("tokio-all holds tokio-ct and tokio-workers2: no effect: worker_threads does nothing on a current_thread runtime", p.stderr)
        self.assertIn("REFUSED: scripts/round3_trials.py does not pass configs/round3/trials", p.stderr)

    def test_a_launch_takes_only_the_trials_file_that_make_writes(self):
        """The real launcher and the real make in a git copy; the aws command is a stand-in that writes down its calls."""
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); top = os.path.realpath(t.name); repo, log = os.path.join(top, "repo"), os.path.join(top, "aws.log")
        url, reports = "https://github.com/2Ahmedsquared2/async-runtime-latency-study", [f"results/round{n}/art2-r{n}-1-1/report/VERDICTS.md" for n in (1, 2)]
        for d in ("scripts", "configs"): shutil.copytree(os.path.join(self.copy, d), os.path.join(repo, d), ignore=shutil.ignore_patterns("__pycache__"))
        for f in reports: os.makedirs(os.path.dirname(os.path.join(repo, f))); shutil.copy(os.path.join(self.copy, f), os.path.join(repo, f))
        os.makedirs(os.path.join(repo, "docs")); shutil.copy(os.path.join(r1.ROOT, "docs/round3-registration.md"), os.path.join(repo, "docs"))
        shutil.copy(self.decisions, os.path.join(repo, "configs/round3/decisions.md")); os.makedirs(os.path.join(top, "bin"))
        with open(os.path.join(top, "bin/aws"), "w") as fh: fh.write('#!/bin/sh\necho "$1 $2" >> "$AWS_LOG"\necho made-up\n')
        os.chmod(os.path.join(top, "bin/aws"), 0o755)
        env = {**self.env, "PATH": os.path.join(top, "bin") + os.pathsep + os.environ["PATH"], "AWS_LOG": log, "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null",
               "ROUND": "3", "CONFIRM_LAUNCH": "yes", "AWS_REGION": "r", "INSTANCE_PROFILE": "p", "RESULTS_BUCKET": "b", "ROUND1_REPORT": reports[0], "ROUND2_REPORT": reports[1]}
        def git(*a): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", *a], cwd=repo, env=env, check=True, capture_output=True)
        def launch():
            git("add", "."); git("commit", "-qm", "t", "--allow-empty"); git("push", "-q", "origin", "HEAD:refs/heads/made-up")
            p = subprocess.run(["bash", "scripts/round2_launch.sh", "launch"], cwd=repo, env=env, capture_output=True, text=True); calls = []
            if os.path.exists(log):
                with open(log) as fh: calls = fh.read().splitlines()
                os.remove(log)
            return p, calls
        git("init", "-q", "--bare", os.path.join(top, "origin.git")); git("init", "-q"); git("remote", "add", "origin", url); git("config", f"url.{top}/origin.git.insteadOf", url)
        p, calls = launch(); self.assertEqual((p.returncode, calls.count("ec2 run-instances")), (0, 2), p.stderr)
        # One setting out of the combination by hand: check takes the file, and the commit has it.
        trials = os.path.join(repo, R3)
        with open(trials) as fh: good = fh.read()
        edited = good.replace(BODY[1], BODY[1].replace(',"worker_threads":2', "")); self.assertNotEqual(edited, good)
        with open(trials, "w") as fh: fh.write(edited)
        c = subprocess.run([sys.executable, "scripts/round3_trials.py", "check", R3], cwd=repo, env=env, capture_output=True, text=True); self.assertEqual(c.returncode, 0, c.stderr)
        p, calls = launch(); self.assertEqual((p.returncode, calls), (1, []), p.stderr)
        self.assertIn("REFUSED: configs/round3/trials is not what scripts/round3_trials.py make writes from these reports", p.stderr)

    def test_the_report_of_round_3_tests_the_contrasts_and_shows_what_was_planted(self):
        got, lines = r1.read(os.path.join(self.run3, "report/VERDICTS.md"), (0, 1, 2, 3))
        self.assertEqual(lines[0], "# Round-3 verdicts per host: 2 hosts, exploratory"); self.assertIn("Explicit contrasts from the trials file.", lines)
        pairs = [tuple(l[len("# contrast: "):].split("|")) for l in BODY if l.startswith("#")]
        self.assertEqual(sorted(got), list(HOSTS)); self.assertEqual(sum(l.startswith("| aws-") for l in lines), 2 * 3 * 4 * 2)
        for h in HOSTS:
            self.assertEqual(set(got[h]), {(lb, a, b, w) for lb in PASSES for a, b in pairs for w in r1.WLS})
            for (lb, a, b, w), c in got[h].items():
                verdict, ratio = WANT3.get((a, b, w), (r1.SAME, 1))
                with self.subTest(host=h, label=lb, knob=a, workload=w):
                    self.assertEqual(c[8], verdict); self.assertAlmostEqual(float(c[5].split()[0]), ratio, delta=.03)
                    self.assertEqual(c[4], "10/10"); self.assertRegex(c[7], r"\(12\)$")          # Holm: 3 contrasts x 4 workloads

    def test_the_percentiles_of_round_3_have_every_cell(self):
        got, lines = r1.read(os.path.join(self.run3, "report/PERCENTILES.md"), (0, 1, 2)); self.assertEqual(lines[0], "# Round-3 percentiles per host: 2 hosts")
        for h in HOSTS:
            self.assertEqual({k: c[3] for k, c in got[h].items()}, {(lb, l.split("|")[0], w): "ok" for lb in PASSES for l in BODY[:4] for w in r1.WLS})


if __name__ == "__main__": unittest.main()

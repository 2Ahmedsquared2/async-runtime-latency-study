"""Helper for the launcher tests in tests/finetune_trials_test.py: the real scripts in a git copy, with a stand-in for aws.
The tests of the old round 3 rule that lived here went with make-round4 and make-comparison of scripts/round4_trials.py."""
import os, shutil, subprocess
ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

# --- the launcher: the real scripts in a git copy, with a stand-in for aws that writes down its calls ---
class Launcher:
    def __init__(self, top):
        self.repo, self.log = top / "repo", top / "aws.log"; url = "https://github.com/2Ahmedsquared2/async-runtime-latency-study"
        for d in ("scripts", "configs"): shutil.copytree(f"{ROOT}/{d}", self.repo / d, ignore=shutil.ignore_patterns("__pycache__"))
        (self.repo / "docs").mkdir(); shutil.copy(f"{ROOT}/docs/round3-registration.md", self.repo / "docs"); (top / "bin").mkdir(); aws = top / "bin/aws"
        aws.write_text('#!/bin/sh\necho "$1 $2" >> "$AWS_LOG"\necho made-up\n'); aws.chmod(0o755)
        self.env = {k: os.environ[k] for k in ("HOME", "TMPDIR") if k in os.environ}
        self.env.update(PATH=f"{top}/bin{os.pathsep}{os.environ['PATH']}", AWS_LOG=str(self.log), AWS_ENV_FILE="/dev/null", AWS_ENDPOINT_URL="http://127.0.0.1:1", AWS_CONFIG_FILE="/dev/null",
                        AWS_SHARED_CREDENTIALS_FILE="/dev/null", AWS_EC2_METADATA_DISABLED="true", GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null", CONFIRM_LAUNCH="yes", AWS_REGION="r",
                        INSTANCE_PROFILE="p", RESULTS_BUCKET="b")
        self.git("init", "-q", "--bare", str(top / "origin.git")); self.git("init", "-q"); self.git("remote", "add", "origin", url); self.git("config", f"url.{top}/origin.git.insteadOf", url)

    def git(self, *a): subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", *a], cwd=self.repo, env=self.env, check=True, capture_output=True)

    def put(self, folder, trials, decisions=None):
        (self.repo / "configs" / folder).mkdir(exist_ok=True); shutil.copy(trials, self.repo / "configs" / folder / "trials")
        if decisions: shutil.copy(decisions, self.repo / "configs" / folder / "decisions.md")

    def launch(self, rnd, **env):
        self.git("add", "."); self.git("commit", "-qm", "t", "--allow-empty"); self.git("push", "-q", "origin", "HEAD:refs/heads/made-up"); self.log.write_text("")
        p = subprocess.run(["bash", "scripts/round2_launch.sh", "launch"], cwd=self.repo, env={**self.env, "ROUND": rnd, **env}, capture_output=True, text=True)
        return p.returncode, self.log.read_text().splitlines(), p.stderr

# AGENTS.md

(From the team AGENTS.md template; all 13 sections kept.)

## 1. Project
Public benchmark repo for an async Rust runtime latency study (tokio multi-thread, tokio current-thread, smol). Language: Rust (plus shell scripts). Owner Reason: Researcher. Public; assume everything here is public forever.

Layout:
- `src/lib.rs` histogram summary + base64; `src/main.rs` one binary: `<runtime> <workload> <warmup_s> <measure_s> <out.json>`, writes percentiles + base64 HdrHistogram V2.
- `scripts/run_matrix.sh` randomized-order matrix, records CPU steal per run.
- `scripts/env_capture.sh` environment metadata.
- `scripts/round2_launch.sh`, `scripts/round2_user_data.sh` AWS runs: launcher and host script.
- Raw data is never edited by hand. Each file in `data/` is one process run.

## 2. Secrets and config
- No secrets, ever. Credentials come from the environment (OIDC role / SSO) or a gitignored `.env`; `.env.example` lists names only (placeholders).
- Never put keys, tokens or passwords in code, tests, fixtures, logs, data files, READMEs, commit messages or PR bodies.

## 3. No infrastructure identifiers
- Never commit AWS account IDs, ARNs, instance/volume/AMI/security-group IDs, IAM names, bucket names, IPs or hostnames. Use placeholders (123456789012, 192.0.2.x). Real values live in `.env.aws` (gitignored), read by `scripts/round2_launch.sh`; call hosts `host-0`, `host-1`. `scripts/check_no_addresses.py` fails on an IPv4 address in a tracked file name or in a file under `results/` or `data/`.
- `scripts/env_capture.sh` records only instance type, region and software/CPU facts.

## 4. gitleaks before every commit
- Install the hook before committing: `pre-commit install`. Run `gitleaks git --staged` before every commit.
- GitHub Actions is disabled (billing); there is no CI. `scripts/local-checks.sh` runs gitleaks on the full history (gitleaks must be installed or the script fails); a finding blocks merge.
- On any hit: stop, do not push, report to CTO. Rotate first, then purge history.

## 5. Change only what you were asked to
- Read the code before editing. Smallest diff. Do not rewrite or "clean up" working code you were not asked to change. Unrelated problems: file an issue.

## 6. Tests first
- Write the failing test first, then the code. Every bug fix gets a regression test. Never skip, delete or weaken a test or check to go green.
- Tests: `tests/summary.rs` (percentiles, base64), `tests/scripts.rs` runs `tests/sh/*.sh` (run order, env recorder never emits IDs, AWS terminate-on-exit).

## 7. Error handling and input validation
- Validate CLI arguments (runtime, workload, durations, output path) and reject bad input with a clear error. No silent `unwrap` on external input; no swallowed errors in scripts (`set -euo pipefail`).
- Every AWS launch must terminate its instance (`round2_launch.sh` sets shutdown-terminates and an on-box deadline). Never log secrets or personal data.

## 8. Dependencies
- Add a crate only if needed; check maintenance, licence, advisories. Commit `Cargo.lock` and build with `--locked`. If GitHub Actions is re-enabled, pin actions to full commit SHAs.

## 9. Git workflow
- Never push to main. One small focused PR per change. Run the local checks (section 13) before every push.

## 10. Review before merge
- Every PR is reviewed by CI/CD and passes its gate (gitleaks on diff + history, AGENTS.md from template, .gitignore, hook, local checks). No self-merge without that verdict.

## 11. Forbidden repos
- Never touch any strat-xyz repo (clone, push, PR, review, merge, close) without Ahmed's explicit OK for that task.

## 12. Reporting
- Leaks and blockers: report to CTO immediately. AWS resources are created or changed only by the AWS Reason.

## 13. Done means verified
Local checks (there is no CI): run `scripts/local-checks.sh` before every PR. It runs:

```sh
cargo clippy --release --all-targets --locked -- -D warnings
cargo build --release --locked
cargo test --release --locked
./target/release/async-runtime-latency tokio-ct spawn 0.1 0.2 <tmpfile>   # smoke test
python3 -m pytest -q tests                 # install requirements-dev.txt
tests/sh/*.sh and tests/round2_*_test.sh  # each script
git status --porcelain results/            # no change left under results/
gitleaks detect --source . --config .gitleaks.toml --redact --no-banner
```

Never claim done without running these and quoting command + result. Say what was not verified.

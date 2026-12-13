# Things you need to run Article 2 yourself

Article 2 is the async Rust runtime tail-latency study (tokio multi-thread, tokio current-thread, smol, plus tuning "knobs"). This file lists what you need to run it without the Reason team, for example from Claude Code. It contains names only: no secret values, account IDs, bucket names or IPs.

## Repositories

| Repo | What it is | Access |
|---|---|---|
| `2Ahmedsquared2/async-runtime-latency-study` | Main repo: harness, AWS scripts, results, Article 2 draft pipeline | Public. Push needs your GitHub login. |
| `2Ahmedsquared2/rust-async-runtime-latency` | Earlier study (Tokio, Glommio, Monoio, compio, busy-poll servers and raw results) | Private. Your GitHub login. |
| `2Ahmedsquared2/reason` | Team notes and decisions about the study (optional background) | Private. Your GitHub login. |

## Secrets and settings (names only)

The repo stores no secrets. Copy `.env.example` to `.env` (gitignored) and fill in the values.

| Name | What it is for | Where you get it |
|---|---|---|
| AWS credentials (an SSO profile via `aws configure sso`, or `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY` / `AWS_SESSION_TOKEN`) | Lets `aws_run.sh` and `round2_launch.sh` start, check and terminate EC2 instances and read/write S3 | AWS console, IAM Identity Center (SSO) or IAM, console.aws.amazon.com |
| `AWS_REGION` | Region for instances and results bucket (`.env.example` says `us-east-1`; one earlier batch ran in Tokyo, `ap-northeast-1`) | Your choice, AWS console |
| `INSTANCE_PROFILE` | Name of the EC2 instance profile (IAM role) the benchmark box runs with: needs SSM access and write access to the results bucket | AWS console, IAM, Roles |
| `RESULTS_BUCKET` | S3 bucket where each host uploads its results (`s3://<bucket>/<run_id>/host-<i>/`) | AWS console, S3 |
| `AWS_ACCOUNT_ID` | Only referenced by scripts or tests; never commit it | AWS console, top-right account menu |
| GitHub login or token (`GH_TOKEN` if you use the `gh` CLI) | Clone the private repos, push branches, open PRs | github.com, Settings, Developer settings |

Non-secret knobs with defaults: `INSTANCE_TYPE` (c7i.2xlarge), `HOURLY_USD` (0.357, a placeholder until you check the live price), `BUDGET_USD` (15), `HOSTS` (1), `RUNS` (10), `WARMUP_S` (5), `MEASURE_S` (30), `RUST_VERSION` (1.88.0), `CONFIRM_LAUNCH=yes` (required for a real launch), `PIN`, `SEED`, `HOST_LABEL`.

There are no wallets, exchange accounts or trading keys in this project.

## Accounts and services

- AWS account with permission to run EC2 (c7i.2xlarge on-demand), read the public SSM AMI parameter, use S3 and pass the instance role. Set an AWS Budget alarm; the scripts also have their own budget guard.
- GitHub account (already yours).
- No GitHub Actions: CI is turned off for billing, so checks run locally.

## Machine and tools

- Linux machine (or Mac for docs/analysis only); benchmarks of record run on AWS, a laptop is fine for smoke tests.
- Rust 1.88.0 via rustup (pinned in `rust-toolchain.toml`), with clippy.
- AWS CLI v2.
- Python 3 with `matplotlib` and `python-docx` (Article 2 figures and the .docx draft).
- `gitleaks` and `pre-commit` (run `pre-commit install`; `scripts/local-checks.sh` fails without gitleaks).
- Optional for round 2: a host kernel with io_uring and permission to edit GRUB (`scripts/round2_host_tune.sh`).

## Data

- Committed: `results/round1/` (index CSVs per host are the data of record, percentiles), `results/round2/report/`, `results/sweep2`, pilots, `data/local/` (dev VM, not meaningful).
- Not committed: raw per-run JSON from AWS round 1. If you need it, it is in the results S3 bucket (if not yet deleted) or must be re-run.

## How to run it

```bash
cargo build --release --locked
scripts/local-checks.sh                         # clippy, build, tests, smoke test, gitleaks
scripts/run_matrix.sh                           # local matrix
scripts/round2_launch.sh plan                   # prints cost plan, touches nothing
CONFIRM_LAUNCH=yes scripts/round2_launch.sh launch   # spends money on AWS
scripts/round2_launch.sh status|collect|teardown
scripts/article2/make_all.sh <DATA_DIR>         # stats, figures, draft .docx
```

## Where the project stands

- End goal: a published Article 2 showing how much tail latency each runtime costs, which tuning knobs really help (Holm-corrected, beyond run-to-run noise), and one best config per runtime, from a fair 30-run baseline plus tuning rounds, within $15 (hard max $30).
- Done: harness and tests; AWS launcher with auto-terminate, S3 upload and budget guard; round 1 knob screening on 2 AWS hosts; round-2 harness; analysis pipeline with winner rule; full article draft with a prose pass and readable charts (PR #64).
- Left:
  1. Run the final 30-run baseline on AWS (needs your approval for spend). Until then every number in the draft is stamped PLACEHOLDER.
  2. Fix the round-1 mimalloc trials (binary was missing, 0 rows) and decide the method for the two round-2 hooks still marked NOT RUN in `configs/round2/trials` (monoio 1 ms timer fix, NIC busy-poll); the io_uring options are wired.
  3. Run rounds 2 to 4 (combine winners, leave-one-out) and the head-to-head comparison, checking the live hourly price first.
  4. Re-run `make_all.sh` on final data, replace placeholders, final edit, publish.

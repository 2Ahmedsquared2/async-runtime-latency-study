# AGENTS.md

Public benchmark repo for a latency and throughput study of five async Rust runtimes (tokio, smol, monoio, glommio, compio).

## Hard rules
- No secrets, ever. Credentials come from the environment (OIDC role / SSO) or a gitignored `.env`; `.env.example` lists names only.
- Never commit AWS account IDs, ARNs, instance/volume/AMI/security-group IDs, bucket names or IPs. They live in `.env.aws` (gitignored), which `scripts/round2_launch.sh` reads (names in its header); call hosts `host-0`, `host-1`. `scripts/check_no_addresses.py` fails on an IPv4 address in a tracked file name or in a file under `results/` or `data/`. `scripts/env_capture.sh` records only instance type, region and software/CPU facts.
- Install the hook before committing: `pre-commit install`. GitHub Actions is disabled (billing); there is no CI. Run `scripts/local-checks.sh` (clippy, release build, tests, smoke test, gitleaks on full history; gitleaks must be installed or the script fails) before every PR; a finding blocks merge.
- Raw data is never edited by hand. Each file in `data/` is one process run.
- Every AWS launch must terminate its instance (`round2_launch.sh` sets shutdown-terminates and an on-box deadline).

## Layout
- `src/lib.rs` histogram summary + base64; `src/main.rs` one binary: `<runtime> <workload> <warmup_s> <measure_s> <out.json>`, writes percentiles + base64 HdrHistogram V2.
- `scripts/run_matrix.sh` randomized-order matrix of the first study (of the five, only tokio and smol), records CPU steal per run.
- `scripts/env_capture.sh` environment metadata.
- `scripts/round2_launch.sh`, `scripts/round2_user_data.sh` AWS runs: launcher and host script.

## Checks
`scripts/local-checks.sh`, i.e. `cargo clippy --release --all-targets --locked -- -D warnings`, `cargo build --release --locked`, `cargo test --release --locked`, smoke test `./target/release/async-runtime-latency tokio-ct spawn 0.1 0.2 <tmpfile>`, `python3 -m pytest -q tests` (install `requirements-dev.txt`), every `tests/sh/*.sh` and `tests/round2_*_test.sh`, no change left under `results/`, `gitleaks detect --source . --config .gitleaks.toml --redact --no-banner`

Tests: `tests/summary.rs` (percentiles, base64), `tests/scripts.rs` runs `tests/sh/*.sh` (run order, env recorder never emits IDs, AWS terminate-on-exit). Write the failing test first.

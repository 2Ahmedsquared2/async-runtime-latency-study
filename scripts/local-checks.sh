#!/usr/bin/env bash
# Local replacement for CI (GitHub Actions disabled). Run before every PR/merge.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --check 2>/dev/null || echo "fmt: skipped/differences (informational)"
cargo clippy --release --all-targets --locked -- -D warnings
cargo test --release --locked
if command -v gitleaks >/dev/null; then gitleaks detect --config .gitleaks.toml --redact; else echo "gitleaks not installed: SKIPPED"; fi

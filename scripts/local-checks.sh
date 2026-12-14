#!/usr/bin/env bash
# Local replacement for CI (GitHub Actions disabled). Run before every PR/merge.
set -euo pipefail
cd "$(dirname "$0")/.."
RAN=0
step() { echo "==> $*"; "$@"; RAN=$((RAN + 1)); }

if ! command -v gitleaks >/dev/null 2>&1; then
  echo "ERROR: gitleaks is not installed; it is required (https://github.com/gitleaks/gitleaks)" >&2
  exit 1
fi
gitleaks version
python3 scripts/check_no_addresses.py   # first, because it is quick; a finding stops the script

step cargo clippy --release --all-targets --locked -- -D warnings
step cargo build --release --locked
step cargo test --release --locked
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
step ./target/release/async-runtime-latency tokio-ct spawn 0.1 0.2 "$tmp"
step gitleaks detect --source . --config .gitleaks.toml --redact --no-banner --verbose

EXPECTED=5
if [ "$RAN" -ne "$EXPECTED" ]; then
  echo "ERROR: ran $RAN checks, expected $EXPECTED" >&2
  exit 1
fi
echo "ALL CHECKS PASSED ($RAN/$EXPECTED)"

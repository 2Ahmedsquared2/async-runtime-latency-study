#!/usr/bin/env bash
# The checks with the real release profile, which the jobs on GitHub do not use. Run before every PR/merge.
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
if ! python3 -m pytest --version >/dev/null 2>&1; then
  echo "ERROR: pytest is not installed; the gate runs the Python tests with it. Run: python3 -m pip install -r requirements-dev.txt" >&2
  exit 1
fi

# Every shell test runs, found by glob so a new script cannot be forgotten. The first
# failure stops the gate and names the script. (The tests/sh and round-2 scripts read
# /proc and need util-linux, so this step is for the Linux check host.)
run_shell_tests() {
  local f
  for f in tests/sh/*.sh tests/round2_*_test.sh; do
    echo "--> $f"
    bash "$f" || { echo "ERROR: shell test failed: $f" >&2; return 1; }
  done
}

# results/ holds published numbers: the tests must leave its files and git status as they were.
results_state() { git status --porcelain --untracked-files=all -- results; git diff HEAD -- results | cksum; }
results_unchanged() {
  [ "$(results_state)" = "$results_before" ] && return 0
  echo "ERROR: the tests changed results/:" >&2
  git status --short --untracked-files=all -- results >&2
  return 1
}
results_before="$(results_state)"

step cargo clippy --release --all-targets --locked -- -D warnings
step cargo build --release --locked
step cargo test --release --locked
# mini-knob is behind a feature (layout, docs/mini-runtime.md); lint and test it in its own target dir
# so the default binary in target/release stays the one every other check and bench uses.
step cargo clippy --release --all-targets --locked --features mini-knob --target-dir target/mini-knob -- -D warnings
step cargo test --release --locked --features mini-knob --target-dir target/mini-knob
# rt2 is behind its own feature too; without these steps the gate never compiles or runs src/rt2.
step cargo clippy --release --all-targets --locked --features rt2 --target-dir target/rt2 -- -D warnings
step cargo test --release --locked --features rt2 --target-dir target/rt2
# Once more without --release: the debug assertions of rt2 are on only there, and a release run cannot see one fail.
step cargo test --locked --features rt2 --target-dir target/rt2 --lib --test rt2 --test rt2_net --test rt2_spawn --test rt2_timer --test rt2_program --test rt2_owner_restore --test rt2_panic_hook
# The throughput hosts build both features together.
step cargo clippy --release --all-targets --locked --features mini-knob,rt2 --target-dir target/rt2 -- -D warnings
# The standard read and write traits are behind rt2-io: their tests are empty without it. The unit and socket tests run
# once more, because rt2-io adds a field to the stream. First with rt2-io alone, as a user without hyper builds it.
step cargo clippy --release --all-targets --locked --features rt2-io --target-dir target/rt2 -- -D warnings
step cargo test --release --locked --features rt2-io --target-dir target/rt2 --lib --test rt2_net --test rt2_io
step cargo test --locked --features rt2-io --target-dir target/rt2 --lib --test rt2_net --test rt2_io
# The adapter for hyper is behind rt2-hyper, which turns on rt2-io. The tests of ordinary libraries on rt2 sockets run
# with it. (tests/rt2_channels.rs and tests/rt2_deadline.rs also run in the rt2 step above.)
step cargo clippy --release --all-targets --locked --features rt2-hyper --target-dir target/rt2 -- -D warnings
step cargo test --release --locked --features rt2-hyper --target-dir target/rt2 --lib
step cargo test --release --locked --features rt2-hyper --target-dir target/rt2 --test rt2_net --test rt2_io --test rt2_ws_lib --test rt2_http_lib --test rt2_lib_limits --test rt2_soak_local --test rt2_soak_heap
# The doc tests are the Rust blocks of docs/rt2-guide.md. tests/rt2_live.rs needs the network and is linted only.
step cargo test --release --locked --features rt2-full --target-dir target/rt2 --doc
# And without --release, as for rt2 above: the debug assertions of the stream are on only there, and each library
# calls the stream in its own way.
step cargo test --locked --features rt2-hyper --target-dir target/rt2 --test rt2_net --test rt2_io --test rt2_ws_lib --test rt2_http_lib --test rt2_lib_limits --test rt2_soak_local --test rt2_soak_heap --test rt2_deadline --test rt2_channels
# The host lookup is behind rt2-dns, and rt2-full turns on every part of rt2.
step cargo clippy --release --all-targets --locked --features rt2-dns --target-dir target/rt2 -- -D warnings
step cargo clippy --release --all-targets --locked --features rt2-full --target-dir target/rt2 -- -D warnings
step cargo test --release --locked --features rt2-dns --target-dir target/rt2 --test rt2_dns
step cargo test --locked --features rt2-dns --target-dir target/rt2 --test rt2_dns
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
step ./target/release/async-runtime-latency tokio-ct spawn 0.1 0.2 "$tmp"
step python3 -m pytest -q tests
step run_shell_tests
step results_unchanged
step gitleaks detect --source . --config .gitleaks.toml --redact --no-banner --verbose

EXPECTED=26
if [ "$RAN" -ne "$EXPECTED" ]; then
  echo "ERROR: ran $RAN checks, expected $EXPECTED" >&2
  exit 1
fi
echo "ALL CHECKS PASSED ($RAN/$EXPECTED)"

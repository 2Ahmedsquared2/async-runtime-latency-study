#!/usr/bin/env bash
# The merge gate (scripts/local-checks.sh) must run every Python test and every shell test.
# Static check on the gate script: its pytest, shell-test and results steps are there, EXPECTED
# equals the number of step calls, and no test file is outside what those steps pick up.
# tests/scripts.rs runs this too, so it still runs when the gate loses its shell-test step.
set -euo pipefail
cd "$(dirname "$0")/../.."
g=scripts/local-checks.sh
fail() { echo "FAIL: $*" >&2; exit 1; }
grep -q '^step python3 -m pytest -q tests$' "$g" || fail "$g does not run pytest on tests/"
grep -q '^step run_shell_tests$' "$g" || fail "$g does not run the shell tests"
grep -q '^step results_unchanged$' "$g" || fail "$g does not check that the tests left results/ alone"
grep -q 'requirements-dev.txt' "$g" || fail "$g does not name requirements-dev.txt for a missing pytest"
grep -qF 'for f in tests/sh/*.sh tests/round2_*_test.sh; do' "$g" || fail "$g does not loop over tests/sh/*.sh and tests/round2_*_test.sh"
[ -f requirements-dev.txt ] || fail "requirements-dev.txt missing"
grep -q '^pytest==' requirements-dev.txt || fail "requirements-dev.txt does not pin pytest"
# every test file, committed or new, matches the loop above or pytest's file names
missed=$(git ls-files --cached --others --exclude-standard 'tests/*.sh' 'tests/*.py' |
  grep -vE '^tests/sh/[^/]+\.sh$|^tests/round2_[^/]*_test\.sh$|/test_[^/]*\.py$|_test\.py$' || true)
[ -z "$missed" ] || fail "no gate step runs:" $missed
# step count: each top-level `step ...` line counts one; the loop's step is one call too
steps=$(grep -cE '^step ' "$g")
exp=$(sed -n 's/^EXPECTED=\([0-9]*\).*/\1/p' "$g")
[ "$steps" = "$exp" ] || fail "EXPECTED=$exp but $steps top-level step calls"
echo "gate_runs_everything: ok"

#!/usr/bin/env bash
# The merge gate (scripts/local-checks.sh) must run every Python test and every shell test.
# Static check on the gate script: it must name pytest, loop over tests/sh/*.sh and
# tests/round2_*_test.sh, and its EXPECTED step count must equal the number of step calls.
set -euo pipefail
cd "$(dirname "$0")/../.."
g=scripts/local-checks.sh
fail() { echo "FAIL: $*" >&2; exit 1; }
grep -q 'pytest' "$g" || fail "$g does not run pytest"
grep -q 'requirements-dev.txt' "$g" || fail "$g does not name requirements-dev.txt for a missing pytest"
grep -q 'tests/sh/\*\.sh' "$g" || fail "$g does not loop over tests/sh/*.sh"
grep -q 'tests/round2_\*_test\.sh' "$g" || fail "$g does not loop over tests/round2_*_test.sh"
[ -f requirements-dev.txt ] || fail "requirements-dev.txt missing"
grep -q '^pytest==' requirements-dev.txt || fail "requirements-dev.txt does not pin pytest"
# step count: each top-level `step ...` line counts one; the loop's step is one call too
steps=$(grep -cE '^step ' "$g")
exp=$(sed -n 's/^EXPECTED=\([0-9]*\).*/\1/p' "$g")
[ "$steps" = "$exp" ] || fail "EXPECTED=$exp but $steps top-level step calls"
echo "gate_runs_everything: ok"

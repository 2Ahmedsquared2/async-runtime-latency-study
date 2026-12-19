#!/usr/bin/env bash
# mini's own source must stay byte-identical to main. mini-knob is a copy in src/mini_knob.rs,
# so a switch cannot change the code that the mini runtime runs.
set -euo pipefail
cd "$(dirname "$0")/../.."
fail() { echo "FAIL: $*" >&2; exit 1; }
git rev-parse --verify origin/main >/dev/null || fail "origin/main is missing"
tmp="$(mktemp "${TMPDIR:-/tmp}/mini_unchanged.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
git show origin/main:src/mini.rs > "$tmp"
cmp -s src/mini.rs "$tmp" || fail "src/mini.rs differs from origin/main"
echo "mini_unchanged: src/mini.rs matches origin/main"

#!/usr/bin/env bash
# Every commit cited in results/mini-local/index.csv and docs/mini-runtime.md must be on main's history (HEAD ancestry).
set -euo pipefail
cd "$(dirname "$0")/../.."
fail=0
for c in $( (awk -F, 'NR>1{print $(NF-1)}' results/mini-local/index.csv; grep -oE '\b[0-9a-f]{7,40}\b' docs/mini-runtime.md | grep '[a-f]') | sed 's/-dirty$//' | sort -u); do
  git merge-base --is-ancestor "$c" HEAD 2>/dev/null || { echo "cited commit not on HEAD history: $c"; fail=1; }
done
exit $fail

#!/usr/bin/env bash
# AGENTS.md must carry all 13 numbered template sections, in order.
set -euo pipefail
cd "$(dirname "$0")/../.."
got=$(grep -cE '^## ([0-9]+)\. ' AGENTS.md || true)
[ "$got" -eq 13 ] || { echo "AGENTS.md has $got numbered sections, want 13" >&2; exit 1; }
n=1
while read -r num; do
  [ "$num" = "$n" ] || { echo "section $n out of order (found $num)" >&2; exit 1; }
  n=$((n + 1))
done < <(grep -oE '^## [0-9]+\.' AGENTS.md | tr -dc '0-9\n')
echo ok

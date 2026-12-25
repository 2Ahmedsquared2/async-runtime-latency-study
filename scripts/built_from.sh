#!/usr/bin/env bash
# built_from.sh BIN: prints "<commit> <sha256>" of a binary that scripts/before_after_build.sh built on this host (Amendment A24).
# The file is hashed now and compared with its line in $BINARIES (path|commit|sha256). Exit 5 when it is another binary, or when the list
# does not name it exactly once. knob_sweep.sh and round2_tput_run.sh call this before every run and end the host on a failure.
set -euo pipefail
bin=${1:?}; : "${BINARIES:?}"
no() { echo "$bin is not the binary that this host built: $1" >&2; exit 5; }
[ -f "$BINARIES" ] || no "$BINARIES is not there"
line=$(awk -F'|' -v b="$bin" '$1==b' "$BINARIES")
[[ "$line" =~ ^[^\|]+\|([0-9a-f]{40})\|([0-9a-f]{64})$ ]] || no "$BINARIES does not name it once with a commit and a sha256"
commit=${BASH_REMATCH[1]} want=${BASH_REMATCH[2]}
have=$(sha256sum "$bin" | cut -d' ' -f1) || no "it cannot be read"
[ "$have" = "$want" ] || no "its sha256 is $have, not $want"
echo "$commit $have"

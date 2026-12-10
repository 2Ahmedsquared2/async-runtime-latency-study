# run_matrix.sh must include ours (no-I/O workloads), fanout64/uneven, and HL replay at 1x and 10x.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin"; printf '#!/bin/sh\necho "{}" > "$5"\n' > "$t/bin/fake"; printf '#!/bin/sh\necho "{\\"speed\\":$2}"\n' > "$t/bin/rep"; chmod +x "$t/bin/"*
BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d" RUNS=1 SEED=1 WARMUP_S=0 MEASURE_S=0 scripts/run_matrix.sh >/dev/null
o="$t/d/local/unpinned/order.txt"
for c in "ours wake" "ours spawn" "ours timer100us" "ours timer1ms" "tokio-mt fanout64" "smol uneven" "hl-replay hl1x" "hl-replay hl10x"; do
  grep -q "^$c 1$" "$o" || { echo "missing cell $c"; exit 1; }; done
! grep -q "^ours echo" "$o" || { echo "ours has no I/O driver"; exit 1; }
[ "$(wc -l < "$o")" -eq 30 ] || { echo "expected 30 cells, got $(wc -l < "$o")"; exit 1; }
grep -q '"speed":10' "$t/d/local/unpinned/hl-replay_hl10x_run1.json" || { echo "replay output missing"; exit 1; }
echo ok

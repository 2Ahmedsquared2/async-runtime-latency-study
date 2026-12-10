# run_matrix.sh must use randomised complete blocks: block i holds every cell once
# (run index i) in shuffled order; each run records its binary hash and tail-sample count,
# and runs with fewer than 100 samples above p99 are flagged.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin"; printf '#!/bin/sh\necho "{\\"count\\": 5000}" > "$5"\n' > "$t/bin/fake"; chmod +x "$t/bin/fake"
printf '#!/bin/sh\necho "{\\"count\\": 20000}"\n' > "$t/bin/rep"; chmod +x "$t/bin/rep"
BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d" RUNS=3 SEED=7 WARMUP_S=0 MEASURE_S=0 scripts/run_matrix.sh >/dev/null
o="$t/d/local/unpinned/order.txt"; m="$t/d/local/unpinned/runs.csv"
for b in 1 2 3; do
  blk=$(sed -n "$(( (b-1)*30+1 )),$(( b*30 ))p" "$o")
  [ "$(echo "$blk" | awk '{print $3}' | sort -u)" = "$b" ] || { echo "block $b mixes run indices"; exit 1; }
  [ "$(echo "$blk" | awk '{print $1,$2}' | sort -u | wc -l)" -eq 30 ] || { echo "block $b incomplete"; exit 1; }
done
! cmp -s <(sed -n 1,30p "$o" | awk '{print $1,$2}') <(sed -n 31,60p "$o" | awk '{print $1,$2}') || { echo "blocks not reshuffled"; exit 1; }
[ "$(wc -l < "$m")" -eq 91 ] || { echo "runs.csv needs header + 90 rows"; exit 1; }
h=$(sha256sum "$t/bin/fake" | cut -d' ' -f1)
grep -q "^tokio-mt,wake,1,$h,5000,0$" "$m" || { echo "missing hash/tail-flag row"; cat "$m"; exit 1; }
grep -q "^hl-replay,hl1x,1,$(sha256sum "$t/bin/rep" | cut -d' ' -f1),20000,1$" "$m" || { echo "replay row wrong"; exit 1; }
echo ok

# run_matrix.sh must run every cell RUNS times, in an order that is shuffled,
# different per seed, and recorded so a run can be reproduced.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin"; printf '#!/bin/sh\necho "{}" > "$5"\n' > "$t/bin/fake"; chmod +x "$t/bin/fake"; printf "#!/bin/sh\necho {}\n" > "$t/bin/rep"; chmod +x "$t/bin/rep"
for seed in 1 2; do
  BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d$seed" RUNS=3 SEED=$seed WARMUP_S=0 MEASURE_S=0 scripts/run_matrix.sh >/dev/null
done
o1="$t/d1/local/unpinned/order.txt"; o2="$t/d2/local/unpinned/order.txt"
[ "$(wc -l < "$o1")" -eq 90 ] || { echo "expected 90 cells"; exit 1; }
[ "$(sort "$o1" | uniq | wc -l)" -eq 90 ] || { echo "duplicate cells"; exit 1; }
cmp -s <(sort "$o1") <(sort "$o2") || { echo "seeds ran different cell sets"; exit 1; }
! cmp -s "$o1" "$o2" || { echo "order does not depend on seed"; exit 1; }
# not grouped: first 30 lines must not all be the same runtime
[ "$(head -30 "$o1" | cut -d' ' -f1 | sort -u | wc -l)" -gt 1 ] || { echo "order looks unshuffled"; exit 1; }
grep -qx 1 "$t/d1/local/unpinned/seed.txt" || { echo "seed not recorded"; exit 1; }
[ "$(ls "$t/d1/local/unpinned/"*_run*.json | wc -l)" -eq 90 ] || { echo "missing outputs"; exit 1; }
[ "$(wc -l < "$t/d1/local/unpinned/steal.csv")" -eq 91 ] || { echo "steal.csv needs header + 90 rows"; exit 1; }
echo ok

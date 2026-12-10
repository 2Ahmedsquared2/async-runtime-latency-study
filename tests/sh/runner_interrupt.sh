# run_matrix.sh must never leave a partial order.txt (it would silently skip
# cells on resume) and must not count a run done until its steal row is saved.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin" "$t/py"; printf '#!/bin/sh\necho "{}" > "$5"\n' > "$t/bin/fake"; printf '#!/bin/sh\necho {}\n' > "$t/bin/rep"
printf '#!/bin/sh\necho "smol wake 1"\nexit 1\n' > "$t/py/python3"; chmod +x "$t/bin/"* "$t/py/python3"
run() { BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d" RUNS=1 SEED=1 WARMUP_S=0 MEASURE_S=0 "$@" scripts/run_matrix.sh >/dev/null 2>&1; }
PATH="$t/py:$PATH" run || true
[ ! -f "$t/d/local/unpinned/order.txt" ] || { echo "partial order.txt published"; exit 1; }
run
o="$t/d/local/unpinned"; [ "$(wc -l < "$o/order.txt")" -eq 30 ] || { echo "order incomplete after resume"; exit 1; }
# simulate interrupt after result, before steal: drop one sidecar/row and resume
rm -f "$o/smol_wake_run1.json.steal"; sed -i '/^smol,wake,1,/d' "$o/steal.csv"
run
grep -q '^smol,wake,1,' "$o/steal.csv" || { echo "steal row lost forever"; exit 1; }
[ "$(wc -l < "$o/steal.csv")" -eq 31 ] || { echo "steal.csv rows wrong: $(wc -l < "$o/steal.csv")"; exit 1; }
echo ok
# round 2: stale result without sidecar + failing retry must stop, not be marked done
rm -f "$o/smol_wake_run1.json.steal"
printf '#!/bin/sh\nexit 3\n' > "$t/bin/fake"
if run; then echo "failed retry did not stop the script"; exit 1; fi
[ ! -f "$o/smol_wake_run1.json.steal" ] || { echo "stale result marked complete"; exit 1; }
echo ok2

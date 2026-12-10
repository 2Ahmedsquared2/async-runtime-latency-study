#!/usr/bin/env bash
# Runs every (runtime, workload) cell RUNS times in a shuffled order and writes
# data/<host_label>/<pinned|unpinned>/. Re-running with the same output dir
# resumes: the saved order is reused and finished runs are skipped.
# Env: RUNS (10), WARMUP_S (5), MEASURE_S (30), HOST_LABEL (local), PIN ("taskset -c 1" or empty),
#      SEED (random), DATA_DIR (data), BIN (target/release/async-runtime-latency)
set -euo pipefail
RUNS=${RUNS:-10}; WARMUP_S=${WARMUP_S:-5}; MEASURE_S=${MEASURE_S:-30}; HOST_LABEL=${HOST_LABEL:-local}; PIN=${PIN:-}
BIN=${BIN:-target/release/async-runtime-latency}; DATA_DIR=${DATA_DIR:-data}
OUT="$DATA_DIR/${HOST_LABEL}/$( [ -n "$PIN" ] && echo pinned || echo unpinned )"
mkdir -p "$OUT"
if [ ! -f "$OUT/order.txt" ]; then
  SEED=${SEED:-$(od -An -N4 -tu4 /dev/urandom | tr -d ' ')}
  echo "$SEED" > "$OUT/seed.txt"
  PIN="$PIN" RUNS="$RUNS" WARMUP_S="$WARMUP_S" MEASURE_S="$MEASURE_S" scripts/env_capture.sh > "$OUT/environment.json"
  python3 - "$SEED" "$RUNS" > "$OUT/order.txt" <<'PY'
import random, sys
seed, runs = int(sys.argv[1]), int(sys.argv[2])
cells = [f"{r} {w} {i}" for r in ("tokio-mt", "tokio-ct", "smol")
         for w in ("wake", "spawn", "timer100us", "timer1ms", "echo64", "echo4k")
         for i in range(1, runs + 1)]
random.Random(seed).shuffle(cells)
print("\n".join(cells))
PY
  echo "runtime,workload,run,steal_fraction" > "$OUT/steal.csv"
fi
cpu() { awk '/^cpu /{s=0; for(k=2;k<=NF;k++) s+=$k; print $9, s}' /proc/stat; }
while read -r r w i; do
  f="$OUT/${r}_${w}_run${i}.json"
  [ -f "$f" ] && continue
  read -r s0 t0 < <(cpu)
  $PIN "$BIN" "$r" "$w" "$WARMUP_S" "$MEASURE_S" "$f.tmp" && mv "$f.tmp" "$f"
  read -r s1 t1 < <(cpu)
  echo "$r,$w,$i,$(awk -v a=$((s1-s0)) -v b=$((t1-t0)) 'BEGIN{printf "%.4f", (b>0?a/b:0)}')" >> "$OUT/steal.csv"
done < "$OUT/order.txt"

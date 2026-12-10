#!/usr/bin/env bash
# Runs every (runtime, workload) cell RUNS times in randomized order; writes data/<host_label>/.
# Env: RUNS (10), WARMUP_S (5), MEASURE_S (30), HOST_LABEL (e.g. c7i.2xlarge), PIN ("taskset -c 2-5" or empty)
set -euo pipefail
RUNS=${RUNS:-10}; WARMUP_S=${WARMUP_S:-5}; MEASURE_S=${MEASURE_S:-30}; HOST_LABEL=${HOST_LABEL:-local}; PIN=${PIN:-}
BIN=target/release/async-runtime-latency
OUT="data/${HOST_LABEL}/$( [ -n "$PIN" ] && echo pinned || echo unpinned )"
mkdir -p "$OUT"
scripts/env_capture.sh > "$OUT/environment.json"
cells=()
for r in tokio-mt tokio-ct smol; do for w in wake spawn timer100us timer1ms echo64 echo4k; do
  for i in $(seq 1 "$RUNS"); do cells+=("$r $w $i"); done; done; done
printf '%s\n' "${cells[@]}" | shuf --random-source=<(yes 42) > "$OUT/order.txt"
while read -r r w i; do
  s0=$(awk '/^cpu /{print $9}' /proc/stat); t0=$(awk '/^cpu /{s=0;for(k=2;k<=NF;k++)s+=$k;print s}' /proc/stat)
  $PIN "$BIN" "$r" "$w" "$WARMUP_S" "$MEASURE_S" "$OUT/${r}_${w}_run${i}.json"
  s1=$(awk '/^cpu /{print $9}' /proc/stat); t1=$(awk '/^cpu /{s=0;for(k=2;k<=NF;k++)s+=$k;print s}' /proc/stat)
  echo "$r,$w,$i,$(awk -v a=$((s1-s0)) -v b=$((t1-t0)) 'BEGIN{printf "%.4f", (b>0?a/b:0)}')" >> "$OUT/steal.csv"
done < "$OUT/order.txt"

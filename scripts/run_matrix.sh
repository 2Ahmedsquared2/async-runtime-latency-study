#!/usr/bin/env bash
# Runs every (runtime, workload) cell RUNS times in randomised complete blocks and writes
# data/<host_label>/<pinned|unpinned>/. Re-running with the same output dir
# resumes: the saved order is reused and finished runs are skipped.
# Cells: tokio-mt/tokio-ct/smol x 8 workloads, ours x wake/spawn/timers (no I/O driver yet),
#        hl-replay x hl1x/hl10x (REPLAY_BIN on HL_RECORDING). Tuned tiers are wired separately.
# Env: RUNS (10), WARMUP_S (5), MEASURE_S (30), HOST_LABEL (local), PIN ("taskset -c 1" or empty),
#      SEED (random), DATA_DIR (data), BIN (target/release/async-runtime-latency)
set -euo pipefail
RUNS=${RUNS:-10}; WARMUP_S=${WARMUP_S:-5}; MEASURE_S=${MEASURE_S:-30}; HOST_LABEL=${HOST_LABEL:-local}; PIN=${PIN:-}
BIN=${BIN:-target/release/async-runtime-latency}; DATA_DIR=${DATA_DIR:-data}
REPLAY_BIN=${REPLAY_BIN:-target/release/hl_replay}; HL_RECORDING=${HL_RECORDING:-tests/fixtures/hl_sample.jsonl}
OUT="$DATA_DIR/${HOST_LABEL}/$( [ -n "$PIN" ] && echo pinned || echo unpinned )"
mkdir -p "$OUT"
# Latency item 6: ours pins to the first PIN core (never 0), same as the baselines.
# Refuse before measuring: PIN on core 0, or an OURS_CORE override that differs from PIN.
# PIN must be empty or exactly "taskset -c N" (one core); lists, ranges, masks and other tools are refused
# so baselines and ours always share the same single core.
if [ -z "$PIN" ]; then first=1
elif [[ "$PIN" =~ ^taskset\ -c\ ([0-9]+)$ ]]; then first=${BASH_REMATCH[1]}
else echo "run_matrix: PIN must be empty or 'taskset -c N' with one core, got: $PIN" >&2; exit 2; fi
if [ "$first" -eq 0 ]; then echo "run_matrix: PIN uses core 0 (IRQ core); pick another core" >&2; exit 2; fi
if [ -n "${OURS_CORE:-}" ] && [ "$OURS_CORE" != "$first" ]; then echo "run_matrix: OURS_CORE=$OURS_CORE differs from PIN core $first" >&2; exit 2; fi
export OURS_CORE=$first
if [ ! -f "$OUT/order.txt" ]; then
  SEED=${SEED:-$(od -An -N4 -tu4 /dev/urandom | tr -d ' ')}
  echo "$SEED" > "$OUT/seed.txt"
  PIN="$PIN" OURS_CORE="$OURS_CORE" RUNS="$RUNS" WARMUP_S="$WARMUP_S" MEASURE_S="$MEASURE_S" scripts/env_capture.sh > "$OUT/environment.json"
  python3 - "$SEED" "$RUNS" > "$OUT/order.txt.tmp" <<'PY'
import random, sys
seed, runs = int(sys.argv[1]), int(sys.argv[2])
cells = [f"{r} {w} {i}" for r in ("tokio-mt", "tokio-ct", "smol")
         for w in ("wake", "spawn", "timer100us", "timer1ms", "echo64", "echo4k", "fanout64", "uneven")
         for i in range(1, runs + 1)]
cells += [f"ours {w} {i}" for w in ("wake", "spawn", "timer100us", "timer1ms") for i in range(1, runs + 1)]
cells += [f"hl-replay {w} {i}" for w in ("hl1x", "hl10x") for i in range(1, runs + 1)]
# Randomised complete blocks: block i runs every cell once (run index i), shuffled per block.
rng = random.Random(seed)
for i in range(1, runs + 1):
    blk = [c for c in cells if c.endswith(f" {i}")]
    rng.shuffle(blk)
    print("\n".join(blk))
PY
  mv "$OUT/order.txt.tmp" "$OUT/order.txt"   # publish only a complete order
fi
# steal.csv is rebuilt from per-run sidecars, so a run interrupted between its
# result and its steal row gets the row back on resume (the result is redone).
cpu() { awk '/^cpu /{s=0; for(k=2;k<=NF;k++) s+=$k; print $9, s}' /proc/stat; }
while read -r r w i; do
  [ -z "$r" ] && continue   # RUNS=0 dry run: empty order
  f="$OUT/${r}_${w}_run${i}.json"
  [ -f "$f" ] && [ -f "$f.steal" ] && [ -f "$f.runs" ] && continue
  read -r s0 t0 < <(cpu)
  # a failed run stops the script (never mark a stale result complete)
  if [ "$r" = hl-replay ]; then $PIN "$REPLAY_BIN" "$HL_RECORDING" "$(echo "${w#hl}" | tr -d x)" > "$f.tmp" || { echo "run failed: $r $w $i" >&2; exit 1; }
  else $PIN "$BIN" "$r" "$w" "$WARMUP_S" "$MEASURE_S" "$f.tmp" || { echo "run failed: $r $w $i" >&2; exit 1; }; fi
  mv "$f.tmp" "$f" || exit 1
  read -r s1 t1 < <(cpu)
  b=$BIN; [ "$r" = hl-replay ] && b=$REPLAY_BIN
  n=$(python3 -c 'import json,sys
try: print(int(json.load(open(sys.argv[1])).get("count",0)))
except Exception: print(0)' "$f")
  # Data Science rule: interval claims need >= 100 samples above p99 per run.
  echo "$r,$w,$i,$(sha256sum "$b" | cut -d' ' -f1),$n,$(( n / 100 >= 100 ? 1 : 0 ))" > "$f.runs.tmp" || exit 1
  mv "$f.runs.tmp" "$f.runs" || exit 1
  echo "$r,$w,$i,$(awk -v a=$((s1-s0)) -v b=$((t1-t0)) 'BEGIN{printf "%.4f", (b>0?a/b:0)}')" > "$f.steal.tmp" || exit 1
  mv "$f.steal.tmp" "$f.steal" || exit 1
done < "$OUT/order.txt"
{ echo "runtime,workload,run,steal_fraction"
  while read -r r w i; do [ -z "$r" ] && continue; cat "$OUT/${r}_${w}_run${i}.json.steal"; done < "$OUT/order.txt"; } > "$OUT/steal.csv.tmp"
mv "$OUT/steal.csv.tmp" "$OUT/steal.csv"
{ echo "runtime,workload,run,binary_sha256,count,tail_ok"
  while read -r r w i; do [ -z "$r" ] && continue; cat "$OUT/${r}_${w}_run${i}.json.runs"; done < "$OUT/order.txt"; } > "$OUT/runs.csv.tmp"
mv "$OUT/runs.csv.tmp" "$OUT/runs.csv"

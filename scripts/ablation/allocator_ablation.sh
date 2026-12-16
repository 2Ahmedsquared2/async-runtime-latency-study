#!/usr/bin/env bash
# One-change ablation: system allocator vs mimalloc. Everything else fixed
# (same commit, runtime, workload, pin to core 1). Interleaved ABAB order.
# LOCAL measurements only, not AWS. Usage: allocator_ablation.sh <outdir> [runs] [measure_s]
set -euo pipefail
OUT=${1:?outdir}; RUNS=${2:-6}; MS=${3:-10}; WU=2
mkdir -p "$OUT/bin"
cargo build --release --quiet
B=target/release/async-runtime-latency
cp "$B" "$OUT/bin/system"
cargo build --release --quiet --features mimalloc
cp "$B" "$OUT/bin/mimalloc"
for r in $(seq 1 "$RUNS"); do
  for cell in "tokio-ct spawn" "tokio-ct echo64" "smol spawn"; do
    set -- $cell
    for a in system mimalloc; do
      taskset -c 1 "$OUT/bin/$a" "$1" "$2" $WU "$MS" "$OUT/${a}_${1}_${2}_run$r.json" >/dev/null
    done
  done
done

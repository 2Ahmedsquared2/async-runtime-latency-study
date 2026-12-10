#!/usr/bin/env bash
# mini_summary.py: per step, delta vs previous step and vs busypoll-base, with CIs.
set -euo pipefail
cd "$(dirname "$0")/../.."
t="$(mktemp)"; trap 'rm -f "$t"' EXIT
echo "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file" > "$t"
for r in 1 2 3; do
  echo "v,local,busypoll-base,busypoll,spawn,$r,,100,200,300,1,h,c,f" >> "$t"
  echo "v,local,mini-s1,mini,spawn,$r,,1100,2200,3300,1,h,c,f" >> "$t"
  echo "v,local,mini-s2,mini,spawn,$r,,600,1200,1800,1,h,c,f" >> "$t"
done
out="$(python3 scripts/mini_summary.py "$t")"
echo "$out" | grep -q '| mini-s2 | spawn | 3 | 0.6 | -0.5 \[-0.5, -0.5\] | 0.5 \[0.5, 0.5\] |' || { echo "bad p50 row: $out"; exit 1; }
echo "$out" | grep -q '| mini-s1 | spawn | 3 | 1.1 | n/a | 1.0 \[1.0, 1.0\] |' || { echo "bad s1 row: $out"; exit 1; }
echo "$out" | grep -q 'LOCAL' || { echo "missing LOCAL label"; exit 1; }

#!/usr/bin/env bash
# Generator overhead against the in-process echo in tests/loadgen.rs (the cheapest echo those
# tests already use). Prints one table: corrected p50 and p99, lag p99, generator CPU per operation.
# Linux, no arguments. Release build of the loadgen test binary.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Linux ]; then
  echo "loadgen_overhead: Linux only (needs the release test binary and a quiet host)" >&2
  exit 2
fi
if [ "$#" -ne 0 ]; then
  echo "usage: scripts/loadgen_overhead.sh" >&2
  exit 2
fi
out=$(cargo test --release --locked --test loadgen generator_overhead -- --ignored --exact --nocapture)
# Keep the header and the three rate rows; drop cargo's test harness lines.
echo "$out" | awk '
  $1 == "rate_per_s" { p = 1 }
  p { print }
  p && $1 ~ /^[0-9]+$/ { n++; if (n == 3) exit }
'

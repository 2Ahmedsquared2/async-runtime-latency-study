#!/usr/bin/env bash
# What the load generator costs in the setup of the throughput runs: server CPU 3, the generator on the other physical cores that
# scripts/round2_pick_cpus.sh picks, 64 connections, 64 B and 4 KiB, from idle to 200,000 requests per second and one burst point.
# The server is a plain echo with one thread per connection, not a runtime. Prints one table. Linux, no arguments, a quiet host.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "$(uname -s)" = Linux ] || { echo "loadgen_overhead: Linux only" >&2; exit 2; }
[ "$#" -eq 0 ] || { echo "usage: scripts/loadgen_overhead.sh" >&2; exit 2; }
eval "$(scripts/round2_pick_cpus.sh)"
gen=$(tr , '\n' <<< "$PIN" | grep -vx 3 | paste -sd, -)
[[ ",$PIN," == *,3,* && "$gen" == *,* ]] || { echo "loadgen_overhead: need CPU 3 and two more physical cores, PIN=$PIN" >&2; exit 2; }
export ARL_TPUT_SERVER_CPU=3 ARL_TPUT_GEN_CPUS=$gen
out=$(cargo test --release --locked --test loadgen generator_overhead -- --ignored --exact --nocapture)
grep -E '^(bytes|64|4096)  ' <<< "$out"

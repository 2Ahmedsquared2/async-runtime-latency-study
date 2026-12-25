#!/usr/bin/env bash
# The part of ROUND=tput TPUT_STAGE=floor that the other stages do not have, on the host: docs/floor-profile.md.
#   floor_run.sh build                      the two programs and perf, tried once, so that a missing piece ends the host before the paid runs
#   floor_run.sh profile <host.jsonl> <dir> after the runs: the profiles at two rates, and the messages per read at four
# Env of profile: GEN_CPUS; REPS (3), SECS (20), COUNT_SECS (10), TRIALS.
set -euo pipefail
cd "$(dirname "$0")/.."
bin=target/release/async-runtime-latency count=target/floor-count-bin trials=${TRIALS:-configs/throughput/floor.trials}
case ${1:-} in
build)
  # Debug lines do not change the code, so the program that is timed is the one that is profiled.
  CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release --locked --features rt2,floor
  cargo build --release --locked --features floor-count --target-dir target/count
  cp target/count/release/async-runtime-latency "$count"
  cargo clean --release --target-dir target/count   # the disk is small
  # Amazon Linux names perf after its kernel: perf6.18 beside a 6.18 kernel.
  command -v perf > /dev/null || dnf install -y "perf$(uname -r | cut -d. -f1,2)" || dnf install -y perf
  t=$(mktemp -d)
  RATE=10000 SECS=2 GEN_CPUS=${GEN_CPUS:-1,2} BIN=$bin COUNT_BIN=$count scripts/perf_profile.sh "$t/try" rt2-park > "$t/log"
  ;;
profile)
  [ $# = 3 ] || { echo "floor_run: profile <host.jsonl> <new folder>" >&2; exit 64; }
  runs=$2 out=$3 reps=${REPS:-3}
  : "${GEN_CPUS:?}"
  mkdir -p "$out"
  # trial and median of its highest rate, over the runs of this host
  python3 scripts/floor_table.py medians "$runs" > "$out/medians.txt"
  max() { awk -v t="$1" '$1==t{print $2}' "$out/medians.txt"; }
  low=$(for t in rt2-park tokio-base; do max "$t"; done | sort -n | head -1)
  [ -n "$low" ] || { echo "floor_run: no highest rate of rt2-park and tokio-base in $runs" >&2; exit 1; }
  # 137073 is the half load of the ladder of T1, so the profile can be put beside those runs
  for r in $(seq "$reps"); do for rate in 137073 $((low * 9 / 10)); do
    d=$out/profile-$rate-$r
    RATE=$rate SECS=${SECS:-20} TRIALS=$trials BIN=$bin COUNT_BIN=$count scripts/perf_profile.sh "$d" > /dev/null
    find "$d" -name '*.data' -delete   # the text of the samples stays
    gzip "$d"/*.perf
  done; done
  for r in $(seq "$reps"); do for part in 50 75 90 100; do
    while IFS='|' read -r name _ rt envs; do
      case $name in ''|'#'*) continue ;; esac
      m=$(max "$name"); [ -n "$m" ] || { echo "FAILED counts $name: no highest rate" >> "$out/status.txt"; continue; }
      ( IFS=';'; for kv in $envs; do export "${kv?}" || exit 64; done; unset IFS
        export ARL_TPUT_SERVER_CPU=3 ARL_TPUT_GEN_CPUS=$GEN_CPUS ARL_TPUT_MODE=fixed ARL_TPUT_RATE=$((m * part / 100)) ARL_TPUT_SECS=${COUNT_SECS:-10} ARL_TRIAL=$name
        exec taskset -c "3,$GEN_CPUS" "$count" "$rt" echo64r ) < /dev/null > "$out/one.json" || { echo "FAILED counts $name $part $r" >> "$out/status.txt"; continue; }
      echo "{\"part\": $part, \"rep\": $r, \"run\": $(cat "$out/one.json")}" >> "$out/counts.jsonl"
    done < "$trials"
  done; done
  ;;
*) echo "floor_run: build, or profile <host.jsonl> <folder>" >&2; exit 64 ;;
esac

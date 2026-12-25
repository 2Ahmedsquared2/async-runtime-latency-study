#!/usr/bin/env bash
# The part of ROUND=tput TPUT_STAGE=floor that the other stages do not have, on the host: docs/floor-profile.md.
#   floor_run.sh build                      the two programs and perf, tried once, so that a missing piece ends the host before the paid runs
#   floor_run.sh profile <host.jsonl> <dir> after the runs: the messages per read at four rates, then the profiles at two
# Env of profile: GEN_CPUS; REPS (3), SECS (20), COUNT_SECS (10), TRIALS; DEADLINE_FILE and ROUND2_PUT, both of round2_user_data.sh.
# A count or a profile that fails or hangs is a line `FAILED ...` in <dir>/status.txt and costs only itself. The rest goes on, and the
# status at the end is 1. Without a failure there is no status.txt. Nothing runs into the last 300 s before the host's deadline: they are for
# the upload.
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
  # A recording of real length, because the time of perf script grows with it. 4800 s are set aside for 120 counts of 10 s and 48 profiles of
  # 20 s, and about 1.5 s go to the start and end of each: that leaves about 50 s for a perf script. A slower one would cost the last profiles.
  try=$(mktemp -d "${TMPDIR:-/tmp}/floor-try.XXXXXX") secs=${SECS:-20} most=45 kept=results/${ROUND_DIR:-throughput}/floor
  RATE=137073 SECS=$secs GEN_CPUS=${GEN_CPUS:-1,2} BIN=$bin COUNT_BIN=$count scripts/perf_profile.sh "$try/run" rt2-park > "$try/log"
  took=$(awk '{print $2}' "$try/run/script-seconds.txt")
  rm -r "$try"   # /tmp may be in memory, and the searches come next
  mkdir -p "$kept"   # it goes to the bucket with the results
  echo "perf script took $took s for a recording of $secs s, at most $most are allowed" | tee "$kept/try.txt" >&2
  [ "$took" -le "$most" ] || exit 1
  ;;
profile)
  [ $# = 3 ] || { echo "floor_run: profile <host.jsonl> <new folder>" >&2; exit 64; }
  runs=$2 out=$3 reps=${REPS:-3} count_secs=${COUNT_SECS:-10}
  : "${GEN_CPUS:?}"
  mkdir -p "$out"
  failed() { echo "FAILED $*" | tee -a "$out/status.txt" >&2; }
  # trial and median of its highest rate, over the runs of this host
  python3 scripts/floor_table.py medians "$runs" > "$out/medians.txt"
  max() { awk -v t="$1" '$1==t{print $2}' "$out/medians.txt"; }
  # Without a deadline that can be read, the 4800 s that the launcher's plan sets aside.
  end=$(cat "${DEADLINE_FILE:-/var/lib/round2.deadline}" 2> /dev/null) || end=
  if [[ "$end" =~ ^[1-9][0-9]*$ ]]; then stop=$((end - 300)); else stop=$(($(date +%s) + 4800)); fi
  # limit <seconds> <least>: as in perf_profile.sh
  limit() { local left=$((stop - $(date +%s))); [ "$left" -ge "$2" ] || return 1; echo $((left < $1 ? left : $1)); }

  # The counts come first: they are short, and nothing that goes wrong with perf can cost them.
  while IFS='|' read -r name _; do
    case $name in ''|'#'*) continue ;; esac
    [ -n "$(max "$name")" ] || failed "counts $name: no highest rate"
  done < "$trials"
  for r in $(seq "$reps"); do for part in 50 75 90 100; do
    while IFS='|' read -r name _ rt envs; do
      case $name in ''|'#'*) continue ;; esac
      m=$(max "$name"); [ -n "$m" ] || continue
      n=$(limit $((count_secs + 60)) $((count_secs + 5))) || { failed "counts $name $part $r: no time left"; continue; }
      ( IFS=';'; for kv in $envs; do export "${kv?}" || exit 64; done; unset IFS
        export ARL_TPUT_SERVER_CPU=3 ARL_TPUT_GEN_CPUS=$GEN_CPUS ARL_TPUT_MODE=fixed ARL_TPUT_RATE=$((m * part / 100)) ARL_TPUT_SECS=$count_secs ARL_TRIAL=$name
        exec timeout -k 5 "$n" taskset -c "3,$GEN_CPUS" "$count" "$rt" echo64r ) < /dev/null > "$out/one.json" ||
        { failed "counts $name $part $r: exit $?"; continue; }
      echo "{\"part\": $part, \"rep\": $r, \"run\": $(cat "$out/one.json")}" >> "$out/counts.jsonl"
    done < "$trials"
  done; done
  # They leave the host before perf runs again, so that no profile can cost them. A failed upload stops nothing: they are in the last one too.
  put=${ROUND2_PUT:-/usr/local/bin/round2_put}
  if [ -s "$out/counts.jsonl" ] && [ -x "$put" ]; then
    for _ in 1 2 3; do
      n=$(limit 60 1) || break
      timeout -k 5 "$n" "$put" "$out/counts.jsonl" floor-counts.jsonl && break
    done
  fi

  # 137073 is the half load of the ladder of T1, so the profile can be put beside those runs
  rates=(137073) park=$(max rt2-park) tokio=$(max tokio-base)
  if [ -n "$park" ] && [ -n "$tokio" ]; then
    low=$((park < tokio ? park : tokio)) high=$((low * 9 / 10))
    # First, because it decides: what runs out of time is the end of the list. It can be 137073 itself, and that folder is taken once.
    [ "$high" = 137073 ] || rates=("$high" 137073)
  else
    failed "profile: no 90% rate, because rt2-park or tokio-base has no highest rate"
  fi
  for r in $(seq "$reps"); do for rate in "${rates[@]}"; do
    d=$out/profile-$rate-$r rc=0
    mkdir -p "$d"   # also when nothing gets as far as a file, so that floor_table.py knows the rate
    RATE=$rate SECS=${SECS:-20} TRIALS=$trials BIN=$bin COUNT_BIN='' STOP_AT=$stop scripts/perf_profile.sh "$d" > /dev/null || rc=$?
    if [ -s "$d/status.txt" ]; then
      while IFS= read -r line; do failed "profile $rate $r ${line#FAILED }"; done < "$d/status.txt"
    elif [ $rc != 0 ]; then
      failed "profile $rate $r: perf_profile.sh, exit $rc"
    fi
    # The recordings are large and go. The text of the samples stays, packed.
    find "$d" -name '*.data' -delete || failed "profile $rate $r: the recordings could not be deleted"
    find "$d" -name '*.perf' -exec gzip {} + || failed "profile $rate $r: the samples could not be packed"
  done; done
  [ ! -e "$out/status.txt" ] || exit 1
  ;;
*) echo "floor_run: build, or profile <host.jsonl> <folder>" >&2; exit 64 ;;
esac

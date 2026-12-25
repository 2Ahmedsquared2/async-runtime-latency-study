#!/usr/bin/env bash
# Where the time of the server core goes, at one fixed offered rate: docs/floor-profile.md. Linux, root (perf reads kernel symbols).
#   BIN=<build with --features rt2,floor and CARGO_PROFILE_RELEASE_DEBUG=1> [COUNT_BIN=<build with --features floor-count>] \
#   RATE=137073 GEN_CPUS=1,2,4,5,6,7 scripts/perf_profile.sh <empty or new folder> [trial of configs/throughput/floor.trials]...
# Also read: SERVER_CPU (3, the core the trials name), SECS (20), TRIALS, HZ (1999), PERF (perf), STOP_AT (seconds since 1970; no call may
# run past it, and a trial that it leaves no time for has failed).
# A trial runs once under perf, and with COUNT_BIN once more with the build that counts kernel calls. The counting never runs under the profile.
# script-seconds.txt has the time that perf script took for each trial.
# The whole core is sampled, so interrupts that hit it are in the table. The event is the clock: a cloud machine may have no
# hardware counters. The clock cannot fire while interrupts are off; that time shows at the function that turns them on again.
# A trial that fails or hangs is a line `FAILED <trial>: <why>` in <folder>/status.txt. The others go on, report.md and shares.json
# are made from those that worked, and the status is 1. Without a failure there is no status.txt.
set -euo pipefail
cd "$(dirname "$0")/.."
die() { echo "perf_profile: $*" >&2; exit 2; }
[ $# -ge 1 ] || die "usage: perf_profile.sh <folder> [trial]..., see the head of this file"
out=$1; shift
server=${SERVER_CPU:-3} secs=${SECS:-20} trials=${TRIALS:-configs/throughput/floor.trials} hz=${HZ:-1999} perf=${PERF:-perf}
stop=${STOP_AT:-9999999999} count=${COUNT_BIN:-}
for v in BIN RATE GEN_CPUS; do [ -n "${!v:-}" ] || die "$v is not set"; done
for b in "$BIN" ${count:+"$count"}; do [ -x "$b" ] || die "no program $b"; done
for n in "$RATE" "$secs" "$hz" "$stop"; do [[ "$n" =~ ^[1-9][0-9]*$ ]] || die "not a number above 0: $n"; done
[[ ",$GEN_CPUS," != *",$server,"* ]] || die "GEN_CPUS $GEN_CPUS holds the server's CPU $server"
[ ! -e "$out" ] || [ -z "$(ls -A "$out")" ] || die "$out is not empty"
[ $# -gt 0 ] || set -- null null-et null-batch rt2-park rt2-park-noahead tokio-base tokio-current tokio-buffered
for t in "$@"; do grep -q "^$t|" "$trials" || die "no trial $t in $trials"; done
# Without lines perf cannot tell inlined functions apart, and the runtime's code would count as the program's.
readelf -S "$BIN" | grep -q '\.debug_info' || die "$BIN has no debug lines: build it with CARGO_PROFILE_RELEASE_DEBUG=1"
version=$("$perf" --version) || die "$perf does not run"
mkdir -p "$out"
echo "$version" > "$out/perf-version.txt"

one() { # <program> <trial> <command in front of it>...
  local bin=$1 t=$2 name _ rt envs; shift 2
  IFS='|' read -r name _ rt envs < <(grep "^$t|" "$trials")
  ( IFS=';'; for kv in $envs; do export "${kv?}" || exit 2; done; unset IFS
    export ARL_TPUT_SERVER_CPU=$server ARL_TPUT_GEN_CPUS=$GEN_CPUS ARL_TPUT_MODE=fixed ARL_TPUT_RATE=$RATE ARL_TPUT_SECS=$secs ARL_TRIAL=$name
    exec "$@" taskset -c "$server,$GEN_CPUS" "$bin" "$rt" echo64r )
}
failed() { echo "FAILED $1" | tee -a "$out/status.txt" >&2; }
# limit <seconds> <least>: the limit of the next call, cut to the time that is left. Fails when that is under <least>.
limit() { local left=$((stop - $(date +%s))); [ "$left" -ge "$2" ] || return 1; echo $((left < $1 ? left : $1)); }
worked=()
for t in "$@"; do
  echo "perf_profile: $t at $RATE a second" >&2
  n=$(limit $((secs + 60)) $((secs + 5))) || { failed "$t: no time left"; continue; }
  one "$BIN" "$t" timeout -k 5 "$n" "$perf" record -q -e cpu-clock -F "$hz" -C "$server" -g -o "$out/$t.data" -- > "$out/$t.json" ||
    { failed "$t: perf record, exit $?"; continue; }
  n=$(limit 300 1) || { failed "$t: no time left"; continue; }
  began=$(date +%s)
  timeout -k 5 "$n" "$perf" script -i "$out/$t.data" -F comm,tid,ip,sym,dso > "$out/$t.perf" 2> "$out/$t.script.err" ||
    { failed "$t: perf script, exit $?"; continue; }
  echo "$t $(($(date +%s) - began))" >> "$out/script-seconds.txt"
  if [ -n "$count" ]; then
    n=$(limit $((secs + 60)) $((secs + 5))) || { failed "$t: no time left"; continue; }
    one "$count" "$t" timeout -k 5 "$n" > "$out/$t.calls.json" || { failed "$t: the run that counts, exit $?"; continue; }
  fi
  worked+=("$t")
done
calls=(); [ -n "$count" ] || calls=(--no-calls)
{
  echo "Offered rate $RATE a second for $secs s, server core $server, event cpu-clock at $hz Hz, $version"; echo
  [ ${#worked[@]} -eq 0 ] || python3 scripts/perf_table.py --hz "$hz" --json "$out/shares.json" ${calls[@]+"${calls[@]}"} "$out" "${worked[@]}" 2> "$out/table.err"
} | tee "$out/report.md" || {
  # The table maker names each trial that it could not read. Without such a line, or with any other, the fault is its own.
  rc=$? named=0
  while IFS= read -r line; do failed "${line#FAILED }"; named=1; done < <(grep '^FAILED ' "$out/table.err")
  if grep -v '^FAILED ' "$out/table.err" >&2 || [ $named = 0 ]; then failed "report: perf_table.py, exit $rc, see table.err"; fi
}
[ ! -e "$out/status.txt" ] || exit 1

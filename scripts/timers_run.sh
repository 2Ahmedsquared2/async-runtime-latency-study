#!/usr/bin/env bash
# ROUND=timers on the host: docs/many-timers.md. Called by round2_user_data.sh; its own file because EC2 takes at most 16384 bytes of user data.
#   timers_run.sh build   the program, tried once, so that a host without io_uring ends before the paid runs
#   timers_run.sh run     RUNS rounds of 42 runs (7 trials, 3 sizes, 2 orders), each round in a new random order
# Env of run: ROUND_DIR, HOST_INDEX, RUNS, SEED.
# The records go to results/<ROUND_DIR>/host-<i>/, which holds no other .json file: scripts/many_timers_table.py takes that folder.
# compio ends with 1 in every run, because it fires timeouts early; its record is kept and that is no failure. Anything else than 0 is a
# line `FAILED ...` in status.txt and costs only that run.
# The program ends a run that hangs, but it cannot see every hang (docs/many-timers.md), so each run also has a limit from outside.
set -euo pipefail
cd "$(dirname "$0")/.."
bin=target/release/many_timers lim=60
eval "$(scripts/round2_pick_cpus.sh)"
IFS=, read -r cpu sender _ <<< "$PIN"   # one thread each of two cores
[ -n "$sender" ] || { echo "timers_run: need two cores beside the housekeeping one, PIN=$PIN" >&2; exit 64; }
export ARL_TIMERS_CPU=$sender
# One hardware thread of each core, as in round2_tput_run.sh: no helper thread of a runtime runs beside the runtime on its core. CPU 0 is for them.
cpus=0,$PIN
case ${1:-} in
build)
  cargo build --release --locked --features rt2 --bin many_timers
  rc=0; ARL_KNOBS="{\"pin_core\":$cpu}" timeout -k 5 $lim taskset -c "$cpus" "$bin" rt2 timers-100-usual 0.5 2 "$(mktemp)" || rc=$?
  [ $rc -le 1 ] || exit $rc   # 1 is a check of the run, which the paid runs count
  ;;
run)
  out=results/${ROUND_DIR:?} rec=results/$ROUND_DIR/host-${HOST_INDEX:?} order=results/$ROUND_DIR/order-seed${SEED:=1}.txt
  [ ! -e "$rec" ] || { echo "timers_run: $rec is there already: the records of an earlier run would count as records of this one" >&2; exit 64; }
  mkdir -p "$rec"
  # For the reader only, nothing is tuned: 1 beside an idle state means that it is turned off
  sys=${SYSFS_CPU:-/sys/devices/system/cpu}
  { m=$(grep -m1 '^model name' "${CPUINFO:-/proc/cpuinfo}" 2> /dev/null) || m=": unknown"; echo "cpu_model=${m#*: }"
    for c in $cpu $sender; do
      g=$(cat "$sys/cpu$c/cpufreq/scaling_governor" 2> /dev/null) || g=none
      idle=""; for s in "$sys/cpu$c"/cpuidle/state*; do [ ! -r "$s/disable" ] || idle="$idle,$(cat "$s/name"):$(cat "$s/disable")"; done
      idle=${idle#,}; echo "cpu$c governor=$g idle_off=${idle:-none}"
    done; } >> "$out/env.txt"
  for r in $(seq "${RUNS:?}"); do for name in tokio smol glommio monoio compio rt2 rt2-park; do for n in 100 1000 10000; do for o in usual mixed; do
    echo "$name|timers-$n-$o|$r"
  done; done; done; done | awk -F'|' -v s="$SEED" 'BEGIN{srand(s)}{print $NF"\t"rand()"\t"$0}' | sort -k1,1n -k2,2g | cut -f3- > "$order"
  good=0
  while IFS='|' read -r name wl r; do
    [ "$r" = 1 ] || [ $good -gt 0 ] || break   # nothing worked in the first round: the others would only cost money
    d=$rec/$name/$wl rt=$name knobs="\"pin_core\":$cpu" rc=0 why=""
    [ "$name" != rt2-park ] || { rt=rt2; knobs="$knobs,\"idle\":\"park\""; }
    mkdir -p "$d"
    ARL_KNOBS="{$knobs}" timeout --foreground -k 5 $lim taskset -c "$cpus" "$bin" "$rt" "$wl" 0.5 2 "$d/rep$r.json" > /dev/null 2> "$d/rep$r.err" < /dev/null || rc=$?
    # The scorer refuses the whole host for one broken record, so only a whole one of a run that came to its end keeps the name .json
    if [ $rc -gt 1 ] || ! python3 -c 'import json, sys; sys.exit(not isinstance(json.load(open(sys.argv[1])), dict))' "$d/rep$r.json" 2> /dev/null; then
      why=", no whole record"; [ ! -e "$d/rep$r.json" ] || mv "$d/rep$r.json" "$d/rep$r.cut"
    fi
    case $rc:$name:$why in
      0:*:) good=$((good+1)) ;;
      1:compio:) ;;
      *) echo "FAILED $name/$wl/rep$r (exit $rc$why)" >> "$out/status.txt" ;;
    esac
    # between two runs, so nothing is sent during a measurement; a failed upload never stops the runs
    [ -z "${TRIAL_HOOK:-}" ] || "$TRIAL_HOOK" "$d" "$r" < /dev/null || echo "trial hook failed for $d rep$r" >&2
  done < "$order"
  [ $good -gt 0 ] || { echo "FAILED the host: no run of the first round was good, the others were not made" >> "$out/status.txt"
    echo "timers_run: no run of the first round was good, see $out/status.txt" >&2; exit 1; }
  ;;
*) echo "timers_run: build or run" >&2; exit 64 ;;
esac

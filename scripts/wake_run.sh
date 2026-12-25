#!/usr/bin/env bash
# ROUND=wake on the host: docs/remote-wake.md, one build of rt2. Called by round2_user_data.sh; its own file for the reason given in timers_run.sh.
#   wake_run.sh build       the program, and one short try of each trial, so that a host that cannot run one of them ends before the paid runs
#   wake_run.sh run         RUNS rounds of 160 runs (configs/remote-wake/trials, 5 layouts, 4 loads) through knob_sweep.sh, each in a new random order
#   wake_run.sh <dir> <n>   knob_sweep.sh calls this after each run: once a round it sends what there is so far
# Env of run: ROUND_DIR, RUNS, SEED, and STATUS_FILE and TRIAL_HOOK of round2_user_data.sh.
# results/<ROUND_DIR>/ is then one sweep with one label, which is what scripts/remote_wake_table.py takes for a host.
set -euo pipefail
cd "$(dirname "$0")/.."
trials=configs/remote-wake/trials rec=results/${ROUND_DIR:=remote-wake}
case ${1:-} in results/*)
  # Two uploads after each of 3,200 runs would be about two hours. A run lost with its host gives no result anyway, so once a round is enough.
  n=$(($(wc -l < "$rec/index.csv") - 1 + $(grep -c ^FAILED "$STATUS_FILE" || true)))
  [ $((n % 160)) = 0 ] || exit 0
  tar czf "${TMPDIR:-/tmp}/wake-partial.tgz" "$rec"
  exec "$PUT" "${TMPDIR:-/tmp}/wake-partial.tgz" partial.tgz ;;
esac
eval "$(scripts/round2_pick_cpus.sh)"
IFS=, read -ra c <<< "$PIN"   # one thread each of the cores beside the housekeeping one
[ ${#c[@]} -ge 5 ] || { echo "wake_run: need five cores beside the housekeeping one, PIN=$PIN" >&2; exit 64; }
export ARL_WAKE_CPUS=${c[0]},${c[1]},${c[2]},${c[3]},${c[4]}
cpus=0,$PIN   # no thread of the program runs on the second hardware thread of a core
case ${1:-} in
build)
  cargo build --release --locked --features rt2 --bin remote_wake
  taskset -c "$cpus" true   # its own failure is a 1, and so is a check that a try did not pass
  out=$(mktemp)
  while IFS='|' read -r name bin rt knobs; do
    [[ $name != '#'* ]] || continue
    rc=0; (export ${knobs:+"$knobs"}; timeout -k 5 60 taskset -c "$cpus" "$bin" "$rt" ring4-idle 0.1 0.2 "$out") > /dev/null < /dev/null || rc=$?
    [ $rc -le 1 ] || { echo "wake_run: $name cannot run here (exit $rc)" >&2; exit $rc; }   # the paid runs count the checks
  done < "$trials"
  ;;
run)
  [ ! -e "$rec/index.csv" ] || { echo "wake_run: $rec has records already, and they would count as records of this run" >&2; exit 64; }
  mkdir -p "$rec"
  scripts/cpu_state.sh "${c[@]:0:5}" >> "$rec/env.txt"
  hook=${TRIAL_HOOK:-}
  if [ -n "$hook" ]; then export PUT=${hook%/*}/round2_put TRIAL_HOOK=scripts/wake_run.sh; fi
  # The program waits 10 s for a runtime to start and 10 s for one to end, so what is stopped at a grace of 25 s would not have ended by itself.
  TRIALS=$trials LABEL=aws VERSION=$ROUND_DIR REPS=${RUNS:?} WORKLOADS=$(echo {ring4,pairs2,pair1,pair1-busy,fanin}-{idle,expected,burst,peak}) \
    WARMUP_S=0.5 MEASURE_S=3 TRIAL_GRACE_S=25 PIN_CPUS=$cpus STOP_WITHOUT="floor rt2" scripts/knob_sweep.sh
  ;;
*) echo "wake_run: build or run" >&2; exit 64 ;;
esac

#!/usr/bin/env bash
# ROUND=order in three parts (docs/order-burst.md), on the host and in the plan of round2_launch.sh.
#   order_run.sh first <trials>   the lines of the first stage: plain and plain-held
#   order_run.sh rest <trials>    the others
#   order_run.sh run              part A with the idle states on (idle-on.trials beside TRIALS); then the idle states of the measured CPUs go off (as root);
#                                 the first stage; the rest only if plain is within its limit
# Env of run: TRIALS, VERSION; REPS, SEED, WORKLOADS, STATUS_FILE and TRIAL_HOOK as in knob_sweep.sh; STAGE_HOOK (optional) is called with the file that
# holds the answer of the first stage, up to three times until it works. A run that stops there is a finished one, status 0. A first stage that cannot be judged ends it with its status.
# A host whose idle states cannot be seen or do not go off ends with status 1 and a line NO RESULT in the status file, and sends that as its answer. SYSFS (default /sys) is for tests.
set -euo pipefail
sys=${SYSFS:-/sys}
# The CPUs in the trials files: 2 and 4 of the exchange, 3 of the program. 10, 11 and 12 share their cores on a c7i.4xlarge, and are only looked at.
state() { SYSFS_CPU=$sys/devices/system/cpu scripts/cpu_state.sh 2 3 4 10 11 12; }
# The run needs both hosts, so the answer goes out here too: the launcher can then end the other one.
no_result() {
  echo "NO RESULT: idle states: $1" | tee -a "$status" >&2
  echo "stop: NO RESULT: idle states: $1" > "$d/first-stage.txt"
  if [ -n "${STAGE_HOOK:-}" ]; then send; fi
  exit 1
}
case ${1:-}:$# in
first:2) grep -E '^plain(-held)?\|' "$2" ;;
rest:2) grep -vE '^(plain(-held)?\||#|$)' "$2" ;;
run:1)
  : "${TRIALS:?} ${VERSION:?}"
  d=results/$VERSION
  mkdir -p "$d"
  status=${STATUS_FILE:-$d/status-aws.txt}
  # <part> <label> <trials>. 687 orders in each flood and each control, 1,250 in order-calm; round2_launch.sh has the same lengths in its estimate.
  # The program gives up 10 s after the last message, so one that is stopped at a grace of 20 s would not have ended by itself.
  sweep() {
    TRIALS=$3 LABEL=$2 MEASURE_S=11 MEASURE_S_order_calm=5 TRIAL_GRACE_S=20 scripts/knob_sweep.sh
    # both stages have the same label and seed, so the second would write over the order of the first
    mv "$d/order-$2-seed${SEED:-1}.txt" "$d/order-$2-seed${SEED:-1}-$1.txt"
  }
  stage() { "$0" "$1" "$TRIALS" > "$d/$1.trials"; sweep "$1" aws "$d/$1.trials"; }
  # The other host is stopped early only if this answer arrives, so it is tried as often as the archive in round2_user_data.sh.
  send() {
    local i
    for i in 1 2 3; do
      "$STAGE_HOOK" "$d/first-stage.txt" STAGE1 && return 0
      [ "$i" = 3 ] || sleep 5
    done
    echo "order_run: the answer of the first stage could not be sent in 3 tries" >&2
  }
  # Before anything is measured: a host that hides its idle states can show neither part.
  state > "$d/order-state-before.txt"
  for c in 2 3 4; do
    compgen -G "$sys/devices/system/cpu/cpu$c/cpuidle/state[1-9]*/disable" > /dev/null || no_result "CPU $c shows none but polling"
  done
  # Part A. A failed run is written down without its label, and part C has the same trials, so part A has a status file of its own.
  WORKLOADS="order-calm order-alone-10" STATUS_FILE=$d/order-status-idle-on.txt sweep idle-on aws-idle-on "$(dirname "$TRIALS")/idle-on.trials"
  tune=$d/order-tune.txt
  TUNE_ONLY=idle PIN_CPUS=2,3,4 ISOLATED_CPUS=2,3,4 TUNE_FILE=$tune scripts/round2_host_tune.sh >&2 || true   # its status is in the file
  state > "$d/order-state-after.txt"
  off=$(sed -n 's/^idle_states_off=//p' "$tune" 2> /dev/null) || off=""
  # A state that takes the value and stays on does not fail the tuning, so the counts are compared.
  if ! grep -qx tune_exit=0 "$tune" 2> /dev/null || ! [[ $off =~ ^([1-9][0-9]*)\ of\ ([0-9]+)\  && ${BASH_REMATCH[1]} = "${BASH_REMATCH[2]}" ]]; then
    no_result "not all are off after the tuning: ${off:-no record}, $(grep -m1 '^tune_exit=' "$tune" 2> /dev/null || echo tune_exit=unknown)"
  fi
  # Linux counts an idle state when the CPU leaves it, and turning it off wakes no CPU. One that still sleeps from before is woken here, not in the first run.
  for c in 2 3 4; do taskset -c "$c" true || no_result "CPU $c could not be used after the tuning"; done
  trap 'state > "$d/order-state-end.txt" || true' EXIT
  stage first
  python3 scripts/order_burst_table.py "$d/index.csv" --first-stage > "$d/first-stage.txt"
  cat "$d/first-stage.txt"
  if [ -n "${STAGE_HOOK:-}" ]; then send; fi
  case $(cat "$d/first-stage.txt") in
  "go on: "*) stage rest ;;
  "stop: "*) ;;
  *) echo "order_run: the first stage has no answer" >&2; exit 1 ;;
  esac ;;
*) echo "usage: $0 first|rest <trials> | run" >&2; exit 64 ;;
esac

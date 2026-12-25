#!/usr/bin/env bash
# ROUND=order in two stages (docs/order-burst.md), on the host and in the plan of round2_launch.sh.
#   order_run.sh first <trials>   the lines of the first stage: plain and plain-held
#   order_run.sh rest <trials>    the others
#   order_run.sh run              the first stage, then the rest only if plain is within its limit
# Env of run: TRIALS, VERSION; REPS, SEED, WORKLOADS, STATUS_FILE and TRIAL_HOOK as in knob_sweep.sh; STAGE_HOOK (optional) is called with the file that
# holds the answer of the first stage, up to three times until it works. A run that stops there is a finished one, status 0. A first stage that cannot be judged ends it with its status.
set -euo pipefail
case ${1:-}:$# in
first:2) grep -E '^plain(-held)?\|' "$2" ;;
rest:2) grep -vE '^(plain(-held)?\||#|$)' "$2" ;;
run:1)
  : "${TRIALS:?} ${VERSION:?}"
  d=results/$VERSION
  mkdir -p "$d"
  # 687 orders in each flood and each control, 1,250 in order-calm; round2_launch.sh has the same lengths in its estimate.
  # The program gives up 10 s after the last message, so one that is stopped at a grace of 20 s would not have ended by itself.
  sweep() {
    "$0" "$1" "$TRIALS" > "$d/$1.trials"
    TRIALS=$d/$1.trials LABEL=aws MEASURE_S=11 MEASURE_S_order_calm=5 TRIAL_GRACE_S=20 scripts/knob_sweep.sh
    # both stages have the same seed, so the second would write over the order of the first
    mv "$d/order-aws-seed${SEED:-1}.txt" "$d/order-aws-seed${SEED:-1}-$1.txt"
  }
  # The other host is stopped early only if this answer arrives, so it is tried as often as the archive in round2_user_data.sh.
  send() {
    local i
    for i in 1 2 3; do
      "$STAGE_HOOK" "$d/first-stage.txt" STAGE1 && return 0
      [ "$i" = 3 ] || sleep 5
    done
    echo "order_run: the answer of the first stage could not be sent in 3 tries" >&2
  }
  sweep first
  python3 scripts/order_burst_table.py "$d/index.csv" --first-stage > "$d/first-stage.txt"
  cat "$d/first-stage.txt"
  if [ -n "${STAGE_HOOK:-}" ]; then send; fi
  case $(cat "$d/first-stage.txt") in
  "go on: "*) sweep rest ;;
  "stop: "*) ;;
  *) echo "order_run: the first stage has no answer" >&2; exit 1 ;;
  esac ;;
*) echo "usage: $0 first|rest <trials> | run" >&2; exit 64 ;;
esac

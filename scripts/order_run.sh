#!/usr/bin/env bash
# ROUND=order in two stages (docs/order-burst.md), on the host and in the plan of round2_launch.sh.
#   order_run.sh first <trials>   the lines of the first stage: plain and plain-held
#   order_run.sh rest <trials>    the others
#   order_run.sh run              the first stage, then the rest only if plain is within its limit
# Env of run: TRIALS, VERSION; REPS, SEED, WORKLOADS, STATUS_FILE and TRIAL_HOOK as in knob_sweep.sh; STAGE_HOOK (optional) is called with the file that
# holds the answer of the first stage. A run that stops there is a finished one, status 0. A first stage that cannot be judged ends it with its status.
set -euo pipefail
case ${1:-}:$# in
first:2) grep -E '^plain(-held)?\|' "$2" ;;
rest:2) grep -vE '^(plain(-held)?\||#|$)' "$2" ;;
run:1)
  : "${TRIALS:?} ${VERSION:?}"
  d=results/$VERSION
  mkdir -p "$d"
  # Each length gives more than 900 orders; round2_launch.sh has the same ones in its estimate.
  sweep() {
    "$0" "$1" "$TRIALS" > "$d/$1.trials"
    TRIALS=$d/$1.trials LABEL=aws MEASURE_S=10 MEASURE_S_order_alone_10=5 MEASURE_S_order_burst_8x10=5 \
      MEASURE_S_order_burst_64x10=15 MEASURE_S_order_burst_32x200=20 scripts/knob_sweep.sh
    # both stages have the same seed, so the second would write over the order of the first
    mv "$d/order-aws-seed${SEED:-1}.txt" "$d/order-aws-seed${SEED:-1}-$1.txt"
  }
  sweep first
  python3 scripts/order_burst_table.py "$d/index.csv" --first-stage > "$d/first-stage.txt"
  cat "$d/first-stage.txt"
  if [ -n "${STAGE_HOOK:-}" ]; then "$STAGE_HOOK" "$d/first-stage.txt" STAGE1 || echo "order_run: the answer of the first stage could not be sent" >&2; fi
  case $(cat "$d/first-stage.txt") in
  "go on: "*) sweep rest ;;
  "stop: "*) ;;
  *) echo "order_run: the first stage has no answer" >&2; exit 1 ;;
  esac ;;
*) echo "usage: $0 first|rest <trials> | run" >&2; exit 64 ;;
esac

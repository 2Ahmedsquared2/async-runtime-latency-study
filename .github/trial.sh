#!/usr/bin/env bash
# Scratch, never merged. trial.sh stop | path | controls <seed>
# No step prints a delay or a ratio of a runtime. Only "controls" prints figures, of plain and plain-held, and it runs nothing else.
set -euo pipefail
w=$RUNNER_TEMP/trial; mkdir -p "$w"
O=results/order-burst
case $1 in
stop)
  # The line of the host script that runs ROUND=order, unchanged, on the real /sys of this machine.
  line=$(sed -n '/^  if \[ "$ROUND" = order \]/,/exit 0; fi$/p' scripts/round2_user_data.sh)
  [ -n "$line" ]; mkdir -p "$O"
  ls -d /sys/devices/system/cpu/cpu[0-3]/cpuidle/state* 2> /dev/null || echo "this machine shows no idle states"
  rc=0
  env ROUND=order ROUND_DIR=order-burst TRIALS_FILE=configs/order-burst/trials RUNS=20 SEED=3 STATUS_FILE=$O/status.txt PUT=true \
    WORKLOADS="order-calm order-alone-10 order-alone-200 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200" \
    timeout 300 bash -c "set -eu; $line; exit 97" || rc=$?
  echo "exit code: $rc"; echo "status file:"; cat "$O/status.txt"; echo "files:"; ls "$O"; echo "order-state-before.txt:"; cat "$O/order-state-before.txt"
  rm -rf results
  [ "$rc" = 1 ] ;;
path)
  python3 .github/trial.py fit "$w/fit"; python3 .github/trial.py sys "$w/sys"
  printf '#!/usr/bin/env bash\necho "stage hook: $2, file with $(wc -l < "$1") line(s)"\n' > "$w/hook"; chmod +x "$w/hook"
  export SYSFS=$w/sys SEED=3 VERSION=order-burst STATUS_FILE=$O/status.txt TRIALS=$w/fit/trials STAGE_HOOK=$w/hook
  export WORKLOADS="order-calm order-alone-10 order-alone-200 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200"
  mkdir -p "$O"; rc=0
  echo "== parts A and B, by scripts/order_run.sh run, 2 runs a cell"
  REPS=2 scripts/order_run.sh run || rc=$?
  echo "exit code of order_run.sh run: $rc"; [ "$rc" = 0 ]
  echo "== part C, started here because the first stage says stop, 1 run a cell, with the lengths of order_run.sh"
  scripts/order_run.sh rest "$TRIALS" > "$O/rest.trials"
  TRIALS=$O/rest.trials LABEL=aws REPS=1 MEASURE_S=11 MEASURE_S_order_calm=5 TRIAL_GRACE_S=20 scripts/knob_sweep.sh || rc=$?
  mv "$O/order-aws-seed3.txt" "$O/order-aws-seed3-rest.txt"
  echo "exit code of part C: $rc"
  echo "== files"; ls "$O"; echo "== status files"; cat "$O/status.txt" "$O/order-status-idle-on.txt"; echo "== order-tune.txt"; cat "$O/order-tune.txt"
  echo "== the scorer"; prc=0
  python3 scripts/order_burst_table.py "$O/index.csv" --trials "$TRIALS" > "$w/page" 2> "$w/page.err" || prc=$?
  echo "exit code of the scorer: $prc"; tail -3 "$w/page.err"
  python3 .github/trial.py counts "$O" "$w/page" "$TRIALS"
  [ "$rc" = 0 ] && [ "$prc" = 1 ] && [[ $(head -1 "$w/page") == "NO RESULT: "*"idle states"* ]] ;;
controls)
  python3 .github/trial.py fit "$w/fit"
  scripts/order_run.sh first "$w/fit/trials" > "$w/first.trials"; cat "$w/first.trials"
  TRIALS=$w/first.trials VERSION=order-burst LABEL=aws SEED=$2 REPS=20 MEASURE_S=5 TRIAL_GRACE_S=20 STATUS_FILE=$O/status.txt \
    WORKLOADS="order-alone-10 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200" scripts/knob_sweep.sh
  cat "$O/status.txt"
  echo "== the page of the scorer, plain and plain-held only"
  python3 scripts/order_burst_table.py "$O/index.csv" --trials "$w/first.trials" | sed "/^## Failed runs/,\$d" || true
  python3 .github/trial.py verdicts "$O/index.csv" ;;
*) exit 64 ;;
esac

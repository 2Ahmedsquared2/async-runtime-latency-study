#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(scripts/round2_launch.sh); echo "$out" | grep -q "DRY RUN: nothing launched"
echo "$out" | grep -q "Key=auto-terminate"
scripts/round2_budget_guard.sh 0 1 15 3600 >/dev/null            # $1 spent: ok
if scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1; then echo "guard failed to trip"; exit 1; fi
DRY_RUN=1 scripts/round2_host_tune.sh | grep -q performance
bash -n scripts/round2_user_data.sh scripts/round2_launch.sh
[ "$(grep -vc '^#' configs/round2/trials)" -ge 8 ]
grep -q 's3 cp' scripts/round2_user_data.sh
grep -q 'PIN_CPUS' scripts/round2_user_data.sh && grep -q 'taskset' scripts/knob_sweep.sh
grep -q 'GIT_SHA' scripts/round2_user_data.sh
scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1 && { echo guard; exit 1; }; true
echo OK
grep -q 'systemctl enable' scripts/round2_user_data.sh
grep -q 'round2.deadline' scripts/round2_user_data.sh
! grep -q 'stable' scripts/round2_user_data.sh scripts/round2_launch.sh
# behavioural: pinned phase must actually run (taskset under IFS=';'), r3 guard
t=$(mktemp -d); mkdir -p $t/bin; printf '#!/bin/sh\necho "$@" > "$TASKSET_LOG"\nshift 2\nexec "$@"\n' > $t/bin/taskset; chmod +x $t/bin/taskset
printf '#!/bin/sh\nfor a; do f=$a; done\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":4}" > "$f"\n' > $t/fake; chmod +x $t/fake
printf 'x|%s|rt|A=1;B=2\n' "$t/fake" > $t/trials
PATH=$t/bin:$PATH TASKSET_LOG=$t/log PIN_CPUS=2-5 TRIALS=$t/trials LABEL=pin RESULTS=$t/res WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null
grep -q '^-c 2-5' $t/log && [ "$(wc -l < $t/res/v1/index.csv)" -eq 2 ] || { echo "pinned phase did not run"; exit 1; }
! grep -q 'busy_poll=50' scripts/round2_host_tune.sh
grep -q 'DONE' scripts/round2_launch.sh
echo OK2

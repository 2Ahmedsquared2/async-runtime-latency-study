#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(scripts/round2_launch.sh); echo "$out" | grep -q "DRY RUN: nothing launched"
echo "$out" | grep -q "Key=auto-terminate"
scripts/round2_budget_guard.sh 0 1 15 3600 >/dev/null            # $1 spent: ok
if scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1; then echo "guard failed to trip"; exit 1; fi
DRY_RUN=1 scripts/round2_host_tune.sh | grep -q performance
bash -n scripts/round2_user_data.sh scripts/round2_launch.sh
[ "$(grep -vc '^#' configs/round2/trials)" -ge 12 ]
grep -q 's3 cp' scripts/round2_user_data.sh
grep -q 'PIN_CPUS' scripts/round2_user_data.sh && grep -q 'taskset' scripts/knob_sweep.sh
grep -q 'GIT_SHA' scripts/round2_user_data.sh
set +e; scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1; [ $? -eq 3 ] || { echo "guard exit != 3"; exit 1; }
echo OK
grep -q 'systemctl enable' scripts/round2_user_data.sh
grep -q 'round2.deadline' scripts/round2_user_data.sh
! grep -q 'stable' scripts/round2_user_data.sh scripts/round2_launch.sh

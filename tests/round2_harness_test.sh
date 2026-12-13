#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(scripts/round2_launch.sh); grep -q "DRY RUN: nothing launched" <<<"$out"
grep -q "Key=auto-terminate" <<<"$out"
scripts/round2_budget_guard.sh 0 1 15 3600 >/dev/null            # $1 spent: ok
if scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1; then echo "guard failed to trip"; exit 1; fi
grep -q performance <<<"$(DRY_RUN=1 scripts/round2_host_tune.sh)"
bash -n scripts/round2_user_data.sh scripts/round2_launch.sh
[ "$(grep -vc '^#' configs/round2/trials)" -ge 8 ]
grep -q 's3 cp' scripts/round2_user_data.sh
grep -q 'PIN_CPUS' scripts/round2_user_data.sh && grep -q 'taskset' scripts/knob_sweep.sh
grep -q 'GIT_SHA' scripts/round2_user_data.sh
scripts/round2_budget_guard.sh 0 1 15 54000 >/dev/null 2>&1 && { echo guard; exit 1; }; true
echo OK
grep -q 'systemctl enable' scripts/round2_user_data.sh
grep -q 'round2.deadline' scripts/round2_user_data.sh
if grep -q 'stable' scripts/round2_user_data.sh scripts/round2_launch.sh; then echo "unpinned toolchain: stable"; exit 1; fi
# behavioural: pinned phase must actually run (taskset under IFS=';'), r3 guard
t=$(mktemp -d); mkdir -p $t/bin; printf '#!/bin/sh\necho "$@" > "$TASKSET_LOG"\nshift 2\nexec "$@"\n' > $t/bin/taskset; chmod +x $t/bin/taskset
printf '#!/bin/sh\nfor a; do f=$a; done\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":4}" > "$f"\n' > $t/fake; chmod +x $t/fake
printf 'x|%s|rt|A=1;B=2\n' "$t/fake" > $t/trials
PATH=$t/bin:$PATH TASKSET_LOG=$t/log PIN_CPUS=2-5 TRIALS=$t/trials LABEL=pin RESULTS=$t/res WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null
grep -q '^-c 2-5' $t/log && [ "$(wc -l < $t/res/v1/index.csv)" -eq 2 ] || { echo "pinned phase did not run"; exit 1; }
if grep -q 'busy_poll=50' scripts/round2_host_tune.sh; then echo "busy_poll=50 is back"; exit 1; fi
grep -q 'DONE' scripts/round2_launch.sh
echo OK2
# ---- A4: launcher fixes ----
# toolchain pinned >= 1.88 everywhere
grep -q 'channel = "1.88' rust-toolchain.toml
grep -q '^rust-version = "1.88"' Cargo.toml
if grep -q '1\.83' scripts/round2_launch.sh scripts/round2_user_data.sh; then echo "old toolchain 1.83"; exit 1; fi
# budget summed across hosts: 2 hosts x $1/h x 8h = $16 >= $15 trips; 1 host does not
scripts/round2_budget_guard.sh 0 1 15 28800 1 >/dev/null
if scripts/round2_budget_guard.sh 0 1 15 28800 2 >/dev/null 2>&1; then echo "guard ignores host count"; exit 1; fi
HOSTS=4 HOURLY_USD=1 BUDGET_USD=40 scripts/round2_launch.sh plan | grep -s 'max_hours=9 ' >/dev/null   # 40/(1*4)*0.9
# detached launcher: subcommands exist, default/plan is a dry run, unknown verb fails
for v in plan launch status collect teardown; do grep -Eq "^  ([a-z]+[|])*$v[|)]" scripts/round2_launch.sh || { echo "missing verb $v"; exit 1; }; done
scripts/round2_launch.sh | grep -s "DRY RUN" >/dev/null
if scripts/round2_launch.sh bogus >/dev/null 2>&1; then echo "unknown verb accepted"; exit 1; fi
if grep -q 'while :; do' scripts/round2_launch.sh; then echo "launch must not block polling"; exit 1; fi
# hosts as blocks: each host gets HOST_INDEX and its own result prefix; HOSTS in plan
grep -q 'HOST_INDEX' scripts/round2_user_data.sh
grep -q 'host-\$HOST_INDEX' scripts/round2_user_data.sh
HOSTS=3 scripts/round2_launch.sh plan | grep -s 'hosts=3 ' >/dev/null
# sibling-aware pinning: fake sysfs, 4 cores x 2 threads, siblings N and N+4
s=$(mktemp -d); for c in 0 1 2 3 4 5 6 7; do mkdir -p $s/cpu$c/topology; echo "$((c%4)),$((c%4+4))" > $s/cpu$c/topology/thread_siblings_list; done
out=$(SYSFS_CPU=$s scripts/round2_pick_cpus.sh)
echo "$out" | grep -sx 'ISOLATE=1,2,3,5,6,7' >/dev/null || { echo "bad isolate: $out"; exit 1; }
echo "$out" | grep -sx 'PIN=1,2,3' >/dev/null || { echo "bad pin: $out"; exit 1; }
if grep -q 'isolcpus=2-5' scripts/round2_user_data.sh; then echo "hard-coded isolcpus=2-5"; exit 1; fi
grep -q 'round2_pick_cpus.sh' scripts/round2_user_data.sh
echo OK-A4
# ---- A4 review r2: no false success (mock aws) ----
m=$(mktemp -d); mkdir -p $m/bin $m/st $m/scripts; cp scripts/round2_launch.sh $m/scripts/   # collect writes under its own repo, so run a copy
printf 'RESULTS_BUCKET=b\nHOSTS=1\nSTART=0\nHOURLY_USD=1\nBUDGET_USD=15\n' > $m/st/r.state
printf '#!/bin/sh\nexit 255\n' > $m/bin/aws; chmod +x $m/bin/aws
if PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=r scripts/round2_launch.sh teardown >/dev/null 2>&1; then echo "teardown ok after discovery failure"; exit 1; fi
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE"; exit 1\n' > $m/bin/aws
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=r scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok after download failure"; exit 1; fi
echo OK-A4R2
# ---- A4 review r3: stale DONE / missing archives must fail ----
printf '#!/bin/sh\nexit 0\n' > $m/bin/aws
mkdir -p $m/results/round2/r/host-0 && touch $m/results/round2/r/host-0/DONE
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=r scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok with stale DONE"; exit 1; fi
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE" "$d/phase2.tgz"; exit 0\n' > $m/bin/aws
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=r scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok without phase1"; exit 1; fi
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE"; echo x > "$d/phase1.tgz"; echo x > "$d/phase2.tgz"; exit 0\n' > $m/bin/aws
(cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=r scripts/round2_launch.sh collect >/dev/null 2>&1) || { echo "collect failed on complete host"; exit 1; }
echo OK-A4R3
# cloud-init leaves HOME unset; under set -u, sourcing ~/.cargo/env (which uses $HOME) dies unless HOME is exported first
home_ln=$(grep -n '^export HOME=/root$' scripts/round2_user_data.sh | head -1 | cut -d: -f1)
cargo_ln=$(grep -n 'cargo/env' scripts/round2_user_data.sh | head -1 | cut -d: -f1)
[ -n "$home_ln" ] && [ "$home_ln" -lt "$cargo_ln" ]
fake=$(mktemp); echo 'export PATH="$HOME/.cargo/bin:$PATH"' > "$fake"
env -u HOME bash -eu -c "$(sed -n "${home_ln}p" scripts/round2_user_data.sh); source $fake; [ \"\$HOME\" = /root ]"
rm -f "$fake"
# DONE comes from the EXIT trap (survives a failed step) and each trial is uploaded as it finishes.
grep -q 'round2_trial_upload' scripts/round2_user_data.sh
sed -n '/^finish()/,/^}/p' scripts/round2_user_data.sh | grep -q '/DONE'

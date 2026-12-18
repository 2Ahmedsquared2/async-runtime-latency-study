#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export AWS_ENV_FILE=/dev/null   # never read the private values of whoever runs this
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
# a line that begins with a space is refused before the first run, as in round3_trials.py check
for l in " #y|$t/fake|rt|A=1" "$(printf '\t')#y|$t/fake|rt|A=1" "  "; do { cat "$t/trials"; printf '%s\n' "$l"; } > "$t/spaced"; rc=0
  PATH=$t/bin:$PATH TASKSET_LOG=$t/log TRIALS=$t/spaced LABEL=sp RESULTS=$t/res-sp WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null 2>"$t/sp.err" || rc=$?
  [ "$rc" = 2 ] && [ ! -e "$t/res-sp" ] && grep -q 'begins with a space' "$t/sp.err" || { echo "knob_sweep took a line that begins with a space"; exit 1; }; done
# lines are read as in round3_trials.py check: a carriage return is refused, also in a comment, and a last line with no line end is a trial
for l in "y|$t/fake|rt|"$'\r'"#;PROBE_NEVER_REGISTERED=1" "y|$t/fake|rt"$'\r'"|" $'# x\ry' $'#\r'; do { cat "$t/trials"; printf '%s\n' "$l"; } > "$t/cr"; rc=0
  PATH=$t/bin:$PATH TASKSET_LOG=$t/log TRIALS=$t/cr LABEL=cr RESULTS=$t/res-cr WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null 2>"$t/cr.err" || rc=$?
  [ "$rc" = 2 ] && [ ! -e "$t/res-cr" ] && grep -q 'carriage return' "$t/cr.err" || { echo "knob_sweep took a line with a carriage return"; exit 1; }; done
{ cat "$t/trials"; printf 'last|%s|rt|' "$t/fake"; } > "$t/open"
PATH=$t/bin:$PATH TASKSET_LOG=$t/log TRIALS=$t/open LABEL=open RESULTS=$t/res-open WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null
[ "$(wc -l < "$t/res-open/v1/index.csv")" -eq 3 ] || { echo "knob_sweep left out a last line with no line end"; exit 1; }
{ cat "$t/trials"; printf 'gone|%s/nope|rt|' "$t"; } > "$t/open"; rc=0
PATH=$t/bin:$PATH TASKSET_LOG=$t/log TRIALS=$t/open LABEL=open RESULTS=$t/res-gone WORKLOADS=spawn REPS=1 scripts/knob_sweep.sh >/dev/null 2>&1 || rc=$?
[ "$rc" = 2 ] || { echo "knob_sweep did not check the binary of a last line with no line end"; exit 1; }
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
printf 'RESULTS_BUCKET=b\nHOSTS=1\nSTART=0\nHOURLY_USD=1\nBUDGET_USD=15\n' > $m/st/art2-r2-1-1.state
printf '#!/bin/sh\nexit 255\n' > $m/bin/aws; chmod +x $m/bin/aws
if PATH=$m/bin:$PATH STATE_DIR=$m/st AWS_REGION=r RUN_ID=art2-r2-1-1 scripts/round2_launch.sh teardown >$m/td 2>&1; then echo "teardown ok after discovery failure"; exit 1; fi
grep -q 'DISCOVERY FAILED' $m/td || { echo "teardown failed before the lookup: $(cat $m/td)"; exit 1; }
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE"; exit 1\n' > $m/bin/aws
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=art2-r2-1-1 scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok after download failure"; exit 1; fi
echo OK-A4R2
# ---- A4 review r3: stale DONE / missing archives must fail ----
printf '#!/bin/sh\nexit 0\n' > $m/bin/aws
mkdir -p $m/results/round2/art2-r2-1-1/host-0 && touch $m/results/round2/art2-r2-1-1/host-0/DONE
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=art2-r2-1-1 scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok with stale DONE"; exit 1; fi
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE" "$d/phase2.tgz"; exit 0\n' > $m/bin/aws
if (cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=art2-r2-1-1 scripts/round2_launch.sh collect >/dev/null 2>&1); then echo "collect ok without phase1"; exit 1; fi
printf '#!/bin/sh\nfor a; do d=$a; done\nmkdir -p "$d"; touch "$d/DONE"; echo x > "$d/phase1.tgz"; echo x > "$d/phase2.tgz"; exit 0\n' > $m/bin/aws
(cd $m && PATH=$m/bin:$PATH STATE_DIR=$m/st RUN_ID=art2-r2-1-1 scripts/round2_launch.sh collect >/dev/null 2>&1) || { echo "collect failed on complete host"; exit 1; }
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
# ---- round 1 launch: ROUND, PHASES, pass-through values, binary pre-flight, teardown filter ----
fail() { echo "FAIL: $*" >&2; exit 1; }
rc_of() { local rc=0; "$@" >/dev/null 2>&1 || rc=$?; echo "$rc"; }
L=scripts/round2_launch.sh
# defaults: round 2, both phases. 12 full trials x (3x(1+10)+241) + 2 uring-fixed x 11 (echo64 only) = 3310 s/rep/phase
out=$($L plan)
grep -q '^PLAN run_id=art2-r2-' <<<"$out" && grep -q 'Key=round,Value=2}' <<<"$out" || fail "round-2 defaults changed: $out"
grep -q 'trials_file=configs/round2/trials trials=14 workloads="spawn wake timer1ms echo64" reps=10 phases=2 est_s_per_host=66200 est_cost_usd=6.56 ' <<<"$out" || fail "round-2 estimate: $out"
grep -q 'WORKLOADS:-spawn wake timer1ms echo64}' scripts/knob_sweep.sh && grep -q 'WARMUP_S:-1}' scripts/knob_sweep.sh || fail "plan and knob_sweep.sh defaults differ"
# round 1: 78 trials x (2+3 + 2+20) x 4 reps x 1 phase = 8424 s; 2 hosts x 2.34 h x $1
out=$(ROUND=1 PHASES=1 RUNS=4 HOSTS=2 HOURLY_USD=1 WARMUP_S=2 MEASURE_S=3 MEASURE_S_timer1ms=20 WORKLOADS="spawn timer1ms" $L plan)
grep -q '^PLAN run_id=art2-r1-' <<<"$out" && grep -q 'Key=round,Value=1}' <<<"$out" || fail "round-1 id or tag: $out"
grep -q 'trials_file=configs/round1/screening.trials trials=78 workloads="spawn timer1ms" reps=4 phases=1 est_s_per_host=8424 est_cost_usd=4.68 ' <<<"$out" || fail "round-1 estimate: $out"
# an estimate longer than the on-box deadline is cut off: say so
grep -q 'WARNING.*deadline' <<<"$(ROUND=1 MAX_RUN_MIN=10 $L plan 2>&1)" || fail "no warning when the estimate exceeds the deadline"
# strict values: these end up in a root shell on the host
for bad in ROUND=6 ROUND=0 ROUND=33 'ROUND=1;id' PHASES=0 PHASES=3 'MEASURE_S=1;id' MEASURE_S=0 MEASURE_S=1.5 'MEASURE_S_timer1ms=$(id)' MEASURE_S_timer100us=x WARMUP_S=-1 \
  'SEED=1 2' RUNS=x "WORKLOADS=spawn';id;'" 'WORKLOADS=spawn$IFS' 'WORKLOADS= ' $'WORKLOADS=spawn\nid' MAX_RUN_MIN=9 MAX_RUN_MIN=1h MAX_RUN_MIN=999999; do
  [ "$(rc_of env "$bad" $L plan)" = 64 ] || fail "accepted $bad"
done
[ "$(rc_of env HOURLY_USD=1 BUDGET_USD=10 MAX_RUN_MIN=541 $L plan)" = 64 ] || fail "MAX_RUN_MIN above the budget's 540 accepted"
grep -q 'max_run_min=540$' <<<"$(HOURLY_USD=1 BUDGET_USD=10 MAX_RUN_MIN=540 $L plan)" || fail "MAX_RUN_MIN=540 refused"
grep -q 'max_run_min=540$' <<<"$(HOURLY_USD=1 BUDGET_USD=10 $L plan)" || fail "default deadline is not the budget's"
# a launch against a mock aws, from a copy of the repo cut to three trials
q=$(mktemp -d); mkdir -p $q/repo $q/bin $q/st $q/host/{opt,etc/systemd/system,var/lib,usr/local/bin,root/.cargo,tmp,s3}; cp -R scripts configs $q/repo/
grep -E '^(tokio-base|tokio-mimalloc|smol-base)[|]' configs/round1/screening.trials > $q/repo/configs/round1/screening.trials
# launch takes only a commit that is on a branch of the repository the host clones: a local bare one answers for its URL
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
rg() { git -C $q/repo -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
url=https://github.com/2Ahmedsquared2/async-runtime-latency-study
git init -q --bare $q/origin.git; rg init -q; rg remote add origin $url; rg config "url.$q/origin.git.insteadOf" $url
rg add .; rg commit -qm t; rg push -q origin HEAD:refs/heads/main; SHA=$(rg rev-parse HEAD)
cat > $q/bin/aws <<'A'
#!/bin/bash
printf '%s\n' "$@" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 describe-instances") echo inst-of-this-run ;;
  "ec2 run-instances") for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud" ;; esac; done; echo inst-new ;;
  "s3 cp") case "$3" in --recursive) mkdir -p "$5"; cp "$Q"/host/s3/* "$5" ;; *) cp "$3" "$Q/host/s3/${4##*/}" ;; esac ;;
esac
A
chmod +x $q/bin/aws
launch() { env Q=$q PATH=$q/bin:$PATH STATE_DIR=$q/st AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b GIT_SHA=$SHA CONFIRM_LAUNCH=yes "$@" $q/repo/$L launch; }
echo 'smol-old|target/mimalloc/async-runtime-latency|smol|' >> $q/repo/configs/round1/screening.trials
rc=0; launch ROUND=1 >/dev/null 2>$q/err || rc=$?
[ $rc = 2 ] && grep -q 'smol-old: target/mimalloc/async-runtime-latency' $q/err && [ ! -e $q/aws.log ] || fail "pre-flight: rc=$rc, $(cat $q/err)"
sed -i.bak '/^smol-old/d' $q/repo/configs/round1/screening.trials
out=$(launch ROUND=1 PHASES=1 RUNS=2 WORKLOADS="spawn wake" MEASURE_S=7 WARMUP_S=2 SEED=9 MAX_RUN_MIN=30)
id=$(sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' <<<"$out"); [ -s "$q/st/$id.state" ] && [ -s $q/ud ] || fail "mock launch: $out"
grep -qx ROUND=1 "$q/st/$id.state" && grep -qx PHASES=1 "$q/st/$id.state" || fail "ROUND/PHASES not in the state file"
# run that user-data with its paths moved under $q/host and the system commands stubbed
for c in dnf grubby systemctl reboot shutdown sync; do printf '#!/bin/sh\necho "%s $*" >> "$Q/host/cmds"\n' $c > $q/bin/$c; done
printf '#!/bin/sh\necho :\n' > $q/bin/curl; printf '#!/bin/sh\necho 9999999999\n' > $q/bin/date; printf '#!/bin/sh\necho rustc\n' > $q/bin/rustc; touch $q/host/root/.cargo/env
printf '#!/bin/sh\ncase $1 in clone) cp -R "$Q/repo" "$3" ;; rev-parse) echo %s ;; esac\n' $SHA > $q/bin/git
cat > $q/bin/cargo <<'C'
#!/bin/bash
d=target/release; [[ "$*" != *mm-build* ]] || d=target/mm-build/release
mkdir -p $d; printf '#!/bin/sh\necho "$2 $3 $4" >> "$Q/host/runs"\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > $d/async-runtime-latency; chmod +x $d/async-runtime-latency
C
chmod +x $q/bin/*
sed -e "s#/tmp/#$q/host/tmp/#g" -e "s#/opt/#$q/host/opt/#g" -e "s#/etc/#$q/host/etc/#g" -e "s#/var/lib/#$q/host/var/lib/#g" -e "s#/usr/local/bin/#$q/host/usr/local/bin/#g" -e "s#/root#$q/host/root#g" $q/ud > $q/ud.local
host() { rm -rf $q/host/opt/* $q/host/var/lib/* $q/host/s3/* $q/host/cmds $q/host/runs; env Q=$q PATH=$q/bin:$PATH bash $q/ud.local >$q/ud.log 2>&1 || true; }
host
grep -qx 'exit=0' $q/host/s3/DONE && [ -s $q/host/s3/phase1.tgz ] && [ ! -e $q/host/s3/phase2.tgz ] || fail "PHASES=1 host: $(tail -5 $q/ud.log)"
[ "$(grep -E '^(grubby|systemctl|reboot)' $q/host/cmds)" = 'systemctl enable round2-deadline.service' ] && grep -qx 'shutdown -h +30' $q/host/cmds && grep -qx 'shutdown -h now' $q/host/cmds || fail "PHASES=1 host ran: $(cat $q/host/cmds)"
[ "$(sort $q/host/runs | uniq -c | awk '{print $1,$2,$3,$4}')" = $'6 spawn 2 7\n6 wake 2 7' ] || fail "values not passed to the sweep: $(cat $q/host/runs)"
tar xzOf $q/host/s3/phase1.tgz results/round1/index.csv > $q/idx; [ "$(grep -c '^round1,aws-unpinned,.*,9$' $q/idx)" = 12 ] || fail "round1 rows: $(cat $q/idx)"
grep -q '/host-0/trials/aws-unpinned/tokio-mimalloc/spawn/rep1.json$' $q/aws.log || fail "trials not uploaded one by one"
# collect: PHASES=1 needs no phase2.tgz and lands in results/round1; without phase1.tgz it fails
col() { env Q=$q PATH=$q/bin:$PATH STATE_DIR=$q/st RUN_ID=$id $q/repo/$L collect; }
col >/dev/null && [ -s "$q/repo/results/round1/$id/host-0/phase1.tgz" ] || fail "collect PHASES=1"
rm $q/host/s3/phase1.tgz; [ "$(rc_of col)" = 2 ] || fail "collect ok without phase1.tgz"
# second line of defence: a missing binary on the host ends in DONE with exit=2 and shutdown
echo 'smol-old|target/mimalloc/async-runtime-latency|smol|' >> $q/repo/configs/round1/screening.trials
host; grep -qx 'exit=2' $q/host/s3/DONE && [ ! -e $q/host/runs ] && grep -qx 'shutdown -h now' $q/host/cmds || fail "host pre-flight: $(cat $q/host/s3/DONE)"
# teardown selects by run-id only: hosts of other setups also carry project=art2
rm $q/aws.log; env Q=$q PATH=$q/bin:$PATH AWS_REGION=r RUN_ID=$id $L teardown >/dev/null
[ "$(grep '^Name=' $q/aws.log)" = "Name=tag:run-id,Values=$id"$'\n''Name=instance-state-name,Values=pending,running,stopping,stopped' ] || fail "teardown filter: $(cat $q/aws.log)"
! grep -Eq 'tag:(project|round)' $q/aws.log && grep -qx inst-of-this-run $q/aws.log || fail "teardown: $(cat $q/aws.log)"
rm -rf $q
# B21, B22: the one script that starts a host is the launcher whose hosts have a deadline, a pinned commit and an upload
[ "$(grep -l 'run-instances' scripts/*.sh)" = $L ] || fail "other launchers: $(grep -l 'run-instances' scripts/*.sh | tr '\n' ' ')"
echo OK-ROUND1

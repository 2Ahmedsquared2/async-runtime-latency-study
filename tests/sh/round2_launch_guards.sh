#!/usr/bin/env bash
# Guards of scripts/round2_launch.sh, one block per bug of the 2026-12-13 audit (B1 B2 B5 B8 B12 B13).
# Runs on a Mac or Linux with a fake `aws` that keeps a list of live instances. It never reaches AWS.
# Every check runs even after a failure, so one run shows which bugs are open.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
Q=$(mktemp -d "${TMPDIR:-/tmp}/launch-guards.XXXXXX"); export Q; trap 'rm -rf "$Q"' EXIT
mkdir -p "$Q/bin" "$Q/st" "$Q/repo" "$Q/s3"
bad=0
ok() { echo "ok   $1"; }
no() { echo "FAIL $1"; bad=1; }
t() { local name=$1; shift; if "$@"; then ok "$name"; else no "$name"; fi; }

# Fake EC2: $Q/live has one "id run-id" line per running instance.
# $Q/lag: that many tag lookups see nothing. $Q/lookup_fails: every lookup errors. $Q/term_fails: that many terminate calls error.
# $Q/fail_at: the run-instances call that errors. $Q/orphan: that call still creates its instance. $Q/kill: that call ends the launcher.
cat > "$Q/bin/aws" <<'A'
#!/bin/bash
echo "$*" >> "$Q/aws.log"
take() { local n; n=$(cat "$Q/$1" 2>/dev/null || echo 0); [ "$n" -gt 0 ] || return 1; echo $((n-1)) > "$Q/$1"; }
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances")
    n=$(($(cat "$Q/n" 2>/dev/null || echo 0)+1)); echo $n > "$Q/n"
    for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud" ;; *Key=run-id,Value=*) r=${a#*Key=run-id,Value=}; r=${r%%\}*} ;; esac; done
    if [ "$n" = "$(cat "$Q/fail_at" 2>/dev/null)" ]; then
      [ ! -e "$Q/orphan" ] || echo "i-$n $r" >> "$Q/live"
      [ ! -e "$Q/kill" ] || { kill -TERM "$(cat "$Q/pid")"; exit 0; }
      exit 254
    fi
    echo "i-$n $r" >> "$Q/live"; echo "i-$n" ;;
  "ec2 describe-instances")
    [ ! -e "$Q/lookup_fails" ] || exit 255
    ! take lag || exit 0
    for a; do case "$a" in Name=tag:run-id,Values=*) want=${a#*Values=} ;; esac; done
    while read -r id r; do case "$r" in $want) echo "$id" ;; esac; done < "$Q/live" ;;
  "ec2 terminate-instances")
    ! take term_fails || exit 254
    shift 3; for id; do grep -v "^$id " "$Q/live" > "$Q/live.new"; mv "$Q/live.new" "$Q/live"; done ;;
  "s3 cp") [ "$3" = --recursive ] && mkdir -p "$5" && cp -R "$Q/s3/." "$5" ;;
  *) exit 99 ;;
esac
A
printf '#!/bin/sh\necho "$1" >> "$Q/sleeps"\n' > "$Q/bin/sleep"
printf '#!/bin/sh\nf="$Q/tmp.$$"; : > "$f"; echo "$f"\n' > "$Q/bin/mktemp"   # the launcher's temp files stay under $Q
chmod +x "$Q/bin/aws" "$Q/bin/sleep" "$Q/bin/mktemp"
export PATH="$Q/bin:$PATH"
[ "$(command -v aws)" = "$Q/bin/aws" ] || { echo "the fake aws is not first on PATH"; exit 1; }

# A clone with its own origin: one pushed commit, then one that is only local.
cp -R scripts configs "$Q/repo/"
g() { git -C "$Q/repo" -c user.name=t -c user.email=t@example.invalid "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$Q/origin.git"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main; PUSHED=$(g rev-parse HEAD)
g commit -q --allow-empty -m 'branch deleted on origin'; g push -q origin HEAD:refs/heads/gone; GONE=$(g rev-parse HEAD)
git -C "$Q/origin.git" update-ref -d refs/heads/gone      # the clone still has origin/gone
g commit -q --allow-empty -m 'local only'; LOCAL=$(g rev-parse HEAD)

L=$Q/repo/scripts/round2_launch.sh
OTHER="i-other art2-r2-1700000000-11"                     # a live host of an earlier run: nothing here may touch it
reset() { rm -f "$Q"/{n,ud,aws.log,lag,lookup_fails,term_fails,fail_at,orphan,kill,pid,sleeps}; : > "$Q/aws.log"; echo "$OTHER" > "$Q/live"; }
# run VERB [NAME=value ...]: output in $Q/out, exit status in $rc
run() { local verb=$1; shift; rc=0; env STATE_DIR="$Q/st" "$@" bash -c 'echo $$ > "$Q/pid"; exec "$0" "$1"' "$L" "$verb" > "$Q/out" 2>&1 || rc=$?; }
launch() { run launch AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes GIT_SHA="$PUSHED" ROUND=1 PHASES=1 "$@"; }
short() { launch RUNS=1 WORKLOADS=spawn MEASURE_S=1 "$@"; }   # 78 trials x 2 s: fits any deadline
says() { grep -Eq -- "$1" "$Q/out"; }
no_aws() { [ ! -s "$Q/aws.log" ]; }
only_other_live() { [ "$(cat "$Q/live")" = "$OTHER" ]; }
refused() { [ "$rc" != 0 ] && no_aws && says "$1"; }

# ---- a good launch still works ----
reset; short HOSTS=2
t "launch: two hosts start" eval '[ $rc = 0 ] && [ "$(grep -c "^i-[12] art2-r1-" "$Q/live")" = 2 ] && grep -q "GIT_SHA=$PUSHED " "$Q/ud"'

# ---- B1: a run that cannot finish before its deadline does not start ----
reset; launch
t "B1 launch with the default measure times is refused" refused 'REFUSED.*deadline'
reset; short MAX_RUN_MIN=10 RUNS=4
t "B1 launch is refused when MAX_RUN_MIN is too short" refused 'REFUSED.*deadline'
reset; run plan ROUND=1 PHASES=1
t "B1 plan only warns" eval '[ $rc = 0 ] && says "WARNING.*deadline" && says "DRY RUN"'

# ---- B2: the commit must be one the host can check out ----
reset; short GIT_SHA="$LOCAL"
t "B2 a commit that was never pushed is refused" refused 'REFUSED.*origin'
reset; short GIT_SHA=
t "B2 an unpushed HEAD is refused" refused 'REFUSED.*origin'
reset; short GIT_SHA="$GONE"
t "B2 a commit whose branch is gone from origin is refused" refused 'REFUSED.*origin'
reset; short GIT_SHA=0123456789012345678901234567890123456789
t "B2 an unknown commit is refused" refused 'REFUSED'
reset; short GIT_SHA="${PUSHED:0:12}"
t "B2 a short SHA reaches the host in full (it compares with git rev-parse)" eval '[ $rc = 0 ] && grep -q "GIT_SHA=$PUSHED " "$Q/ud"'

# ---- B5: deadline in minutes, rate of the instance type ----
for c in 2:75 3:113 15:567; do
  reset; run plan HOSTS=4 BUDGET_USD="${c%:*}"
  t "B5 4 hosts, ${c%:*} USD: deadline ${c#*:} min" says "max_run_min=${c#*:}\$"
done
reset; short BUDGET_USD=0.3
t "B5 a 45-minute budget can launch" eval '[ $rc = 0 ] && grep -q "MAX_RUN_MIN=45 " "$Q/ud"'
reset; short BUDGET_USD=0.05
t "B5 a budget under 10 minutes is refused" refused 'budget too small'
reset; run plan INSTANCE_TYPE=c7i.4xlarge
t "B5 another instance type needs its own HOURLY_USD" eval '[ $rc = 64 ] && says HOURLY_USD'
reset; run plan INSTANCE_TYPE=c7i.4xlarge HOURLY_USD=1
t "B5 another instance type with its rate is planned" eval '[ $rc = 0 ] && says "rate=.1/h"'
reset; echo "i-5 art2-r1-5-5" >> "$Q/live"; run teardown RUN_ID=art2-r1-5-5 INSTANCE_TYPE=c7i.4xlarge HOURLY_USD=0
t "B5 teardown never depends on the rate" eval '[ $rc = 0 ] && only_other_live'

# ---- B13: a failed launch leaves nothing running ----
reset; echo 2 > "$Q/fail_at"; echo 99 > "$Q/lag"; short HOSTS=3
t "B13 host 2 fails, tags never show: host 1 ends by its id" eval '[ $rc != 0 ] && only_other_live'
reset; echo 1 > "$Q/fail_at"; touch "$Q/orphan"; echo 2 > "$Q/lag"; short HOSTS=1
t "B13 no id came back, tag shows on the third lookup" eval '[ $rc != 0 ] && only_other_live'
reset; echo 2 > "$Q/fail_at"; touch "$Q/orphan"; echo 2 > "$Q/lag"; short HOSTS=3
t "B13 one host by id and one late by tag" eval '[ $rc != 0 ] && only_other_live'
reset; echo 2 > "$Q/fail_at"; echo 99 > "$Q/lag"; echo 2 > "$Q/term_fails"; short HOSTS=3
t "B13 terminate is tried again" eval '[ $rc != 0 ] && only_other_live'
reset; echo 1 > "$Q/fail_at"; touch "$Q/orphan" "$Q/lookup_fails"; short HOSTS=1
t "B13 lookups fail: says unconfirmed, with the run-id" eval '[ $rc != 0 ] && says "UNCONFIRMED.*art2-r1-[0-9]+-[0-9]+"'
reset; echo 2 > "$Q/fail_at"; touch "$Q/kill"; echo 99 > "$Q/lag"; short HOSTS=2
t "B13 a launcher that is killed ends its hosts" eval '[ $rc != 0 ] && only_other_live'

# ---- B12: only a run-id this launcher writes reaches the filter ----
for r in '*' 'art2-r2-*' 'art2-r2-170000000?-11' 'art2-r2-1-1,art2-r2-1700000000-11' 'art2-r3-1-1' 'r' $'art2-r2-1-1\n*'; do
  reset; run teardown RUN_ID="$r"
  t "B12 teardown refuses $(printf %q "$r")" eval '[ $rc = 64 ] && no_aws && only_other_live'
done
printf 'RUN_ID=\\*\nSTART=0\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=1\nRESULTS_BUCKET=b\n' > "$Q/st/x.state"
reset; run status RUN_ID=x
t "B12 status (tears down over budget) refuses a wildcard from the state file" eval '[ $rc = 64 ] && no_aws && only_other_live'
reset; printf 'i-5 art2-r1-5-5\ni-6 art2-r1-5-55\n' >> "$Q/live"; run teardown RUN_ID=art2-r1-5-5
t "B12 teardown ends its own run and no other" eval '[ $rc = 0 ] && [ "$(cut -d" " -f1 "$Q/live" | tr "\n" " ")" = "i-other i-6 " ]'
reset; touch "$Q/lookup_fails"; run teardown RUN_ID=art2-r1-5-5
t "B12 teardown with a valid run-id still fails when the lookup fails" eval '[ $rc = 1 ] && says "DISCOVERY FAILED"'

cp "$Q/st/x.state" "$Q/outside.state"
reset; run collect RUN_ID=../outside
t "B12 collect reads no state file outside STATE_DIR" eval '[ $rc = 64 ] && no_aws'

# ---- values that size the spend or reach the host's root shell (security review of PR 69) ----
for v in HOSTS=1+9 HOSTS=0 HOSTS=x 'RUST_VERSION=1.88.0;id' RUST_VERSION=stable 'RESULTS_BUCKET=b;id' 'RESULTS_BUCKET=$(id)' 'RESULTS_BUCKET=b c'; do
  reset; short "$v"
  t "values: launch refuses $v" eval '[ $rc = 64 ] && no_aws'
done
reset; run plan HOSTS=1+9
t "values: plan refuses HOSTS=1+9" eval '[ $rc = 64 ]'
reset; short GIT_SHA="$PUSHED;id"
t "values: launch refuses a GIT_SHA with a command in it" eval '[ $rc != 0 ] && no_aws'
mkdir "$Q/plain"; cp -R scripts configs "$Q/plain/"; CLONE=$L; L=$Q/plain/scripts/round2_launch.sh   # a copy without .git: nothing to look the SHA up in
reset; short GIT_SHA='abc;id'
t "values: the same from a copy that is not a git checkout" eval '[ $rc = 64 ] && no_aws'
L=$CLONE

# ---- B8: collect keeps what an incomplete host uploaded ----
ID=art2-r1-8-8; O=$Q/repo/results/round1/$ID
printf 'RUN_ID=%s\nSTART=0\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' $ID > "$Q/st/$ID.state"
reset; run collect RUN_ID=$ID
t "B8 nothing uploaded: exit 2, no folder for the host" eval '[ $rc = 2 ] && [ -z "$(ls -A "$O")" ]'
mkdir "$Q/s3/trials"; echo 1 > "$Q/s3/trials/x.json"
reset; run collect RUN_ID=$ID
t "B8 lost host: trials kept, marked partial, exit 2" eval '[ $rc = 2 ] && [ -s "$O/partial-host-0/trials/x.json" ] && [ ! -e "$O/host-0" ] && says "MISSING DONE"'
echo exit=2 > "$Q/s3/DONE"; echo x > "$Q/s3/results.tgz"
reset; run collect RUN_ID=$ID
t "B8 failed phase 1: results.tgz kept and named, exit 2" eval '[ $rc = 2 ] && [ -s "$O/partial-host-0/results.tgz" ] && [ ! -e "$O/host-0" ] && says "host-0: .*results.tgz"'
rm "$Q/s3/results.tgz"; echo exit=0 > "$Q/s3/DONE"; echo x > "$Q/s3/phase1.tgz"
reset; run collect RUN_ID=$ID
t "B8 complete host replaces the partial one" eval '[ $rc = 0 ] && [ -s "$O/host-0/phase1.tgz" ] && [ ! -e "$O/partial-host-0" ]'
rm "$Q/s3/phase1.tgz" "$Q/s3/DONE"
reset; run collect RUN_ID=$ID
t "B8 a complete host is not replaced by a partial one" eval '[ $rc = 2 ] && [ -s "$O/host-0/phase1.tgz" ]'

[ $bad = 0 ] && echo OK-LAUNCH-GUARDS
exit $bad

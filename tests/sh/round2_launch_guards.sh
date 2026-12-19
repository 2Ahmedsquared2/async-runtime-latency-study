#!/usr/bin/env bash
# Guards of scripts/round2_launch.sh, one block per bug of the 2026-12-13 audit (B1 B2 B5 B8 B12 B13).
# Runs on a Mac or Linux with a fake `aws` that keeps a list of live instances. It never reaches AWS.
# Every check runs even after a failure, so one run shows which bugs are open.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
# If the fake `aws` ever went missing, the real one would find no account and no endpoint.
unset AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET AWS_ENV_FILE RETRY_S AWS_PROFILE AWS_DEFAULT_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_IGNORE_CONFIGURED_ENDPOINT_URLS
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/launch-guards.XXXXXX"); export Q; trap 'rm -rf "$Q"' EXIT
mkdir -p "$Q/bin" "$Q/st" "$Q/repo" "$Q/s3"
bad=0
ok() { echo "ok   $1"; }
no() { echo "FAIL $1"; bad=1; }
t() { local name=$1; shift; if "$@"; then ok "$name"; else no "$name"; fi; }

# Fake EC2: $Q/live has one "id run-id" line per running instance.
# $Q/lag: that many tag lookups see nothing. $Q/lookup_fails: every lookup errors. $Q/term_fails: that many terminate calls error.
# $Q/fail_at: the run-instances call that errors. $Q/orphan: that call still creates its instance. $Q/kill: that call ends the launcher.
# $Q/ctrl_c: that call gets a Ctrl-C, which the terminal sends to the whole process group; it ends last, so a `tee` is gone by then.
# $Q/ctrl_c_again: so does the first wait of the cleanup. $Q/s3-done/host-<i>: that host has uploaded DONE.
cat > "$Q/bin/aws" <<'A'
#!/bin/bash
echo "$*" >> "$Q/aws.log"; echo "${AWS_REGION:-none}" >> "$Q/regions"
[ "$AWS_ENDPOINT_URL $AWS_CONFIG_FILE $AWS_SHARED_CREDENTIALS_FILE" = "http://127.0.0.1:1 /dev/null /dev/null" ] || exit 98
take() { local n; n=$(cat "$Q/$1" 2>/dev/null || echo 0); [ "$n" -gt 0 ] || return 1; echo $((n-1)) > "$Q/$1"; }
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances")
    n=$(($(cat "$Q/n" 2>/dev/null || echo 0)+1)); echo $n > "$Q/n"
    for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud" ;; *Key=run-id,Value=*) r=${a#*Key=run-id,Value=}; r=${r%%\}*} ;; esac; done
    if [ "$n" = "$(cat "$Q/fail_at" 2>/dev/null)" ]; then
      [ ! -e "$Q/orphan" ] || echo "i-$n $r" >> "$Q/live"
      [ ! -e "$Q/ctrl_c" ] || { trap '/bin/sleep 0.5; trap - INT; kill -INT $$' INT; kill -INT 0; }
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
  "s3 ls") h=${3%/DONE}; [ -e "$Q/s3-done/${h##*/}" ] ;;
  "s3 cp") [ "$3" = --recursive ] && mkdir -p "$5" && cp -R "$Q/s3/." "$5" ;;
  *) exit 99 ;;
esac
A
printf '#!/bin/sh\necho "$1" >> "$Q/sleeps"\n[ ! -e "$Q/ctrl_c_again" ] || { rm "$Q/ctrl_c_again"; kill -INT 0; }\n' > "$Q/bin/sleep"
printf '#!/bin/sh\nf="$Q/tmp.$$"; : > "$f"; echo "$f"\n' > "$Q/bin/mktemp"   # the launcher's temp files stay under $Q
chmod +x "$Q/bin/aws" "$Q/bin/sleep" "$Q/bin/mktemp"
export PATH="$Q/bin:$PATH"
[ "$(command -v aws)" = "$Q/bin/aws" ] || { echo "the fake aws is not first on PATH"; exit 1; }

# A clone of the repository the host clones, with $Q/origin.git answering for its URL: one pushed commit, then one that is only local.
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
cp -R scripts configs "$Q/repo/"
g() { git -C "$Q/repo" -c user.name=t -c user.email=t@example.invalid "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main; PUSHED=$(g rev-parse HEAD)
g commit -q --allow-empty -m 'branch deleted on origin'; g push -q origin HEAD:refs/heads/gone; GONE=$(g rev-parse HEAD)
git -C "$Q/origin.git" update-ref -d refs/heads/gone      # the clone still has origin/gone
g commit -q --allow-empty -m 'local only'; LOCAL=$(g rev-parse HEAD)

L=$Q/repo/scripts/round2_launch.sh
OTHER="i-other art2-r2-1700000000-11"                     # a live host of an earlier run: nothing here may touch it
reset() { rm -f "$Q"/{regions,n,ud,aws.log,lag,lookup_fails,term_fails,fail_at,orphan,kill,ctrl_c,ctrl_c_again,pid,sleeps}; : > "$Q/aws.log"; echo "$OTHER" > "$Q/live"; }
# run VERB [NAME=value ...]: output in $Q/out, exit status in $rc
run() { local verb=$1; shift; rc=0; env STATE_DIR="$Q/st" "$@" bash -c 'echo $$ > "$Q/pid"; exec "$0" "$1"' "$L" "$verb" > "$Q/out" 2>&1 || rc=$?; }
launch() { run launch AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes GIT_SHA="$PUSHED" ROUND=1 PHASES=1 "$@"; }
short() { launch RUNS=1 WORKLOADS=spawn MEASURE_S=1 "$@"; }   # 78 trials x 2 s: fits any deadline
# The same launch in a process group of its own, so that a Ctrl-C reaches all of it and not this test. It also gets the default
# signal actions back: a test started in the background has INT ignored. $1: what its output goes through.
own_group() { python3 -c 'import os, signal, sys
os.setsid()
for s in (signal.SIGINT, signal.SIGPIPE): signal.signal(s, signal.SIG_DFL)
os.execvp(sys.argv[1], sys.argv[1:])' "$@"; }
ctrl_c_launch() { echo 1 > "$Q/fail_at"; touch "$Q/orphan" "$Q/ctrl_c"; rc=0
  own_group env STATE_DIR="$Q/st" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes GIT_SHA="$PUSHED" ROUND=1 PHASES=1 \
    RUNS=1 WORKLOADS=spawn MEASURE_S=1 bash -c 'bash -c "echo \$\$ > \"\$Q/pid\"; exec \"\$0\" launch" "$0" 2>&1 | '"$1"' "$Q/out"' "$L" >/dev/null 2>&1 || rc=$?
  for _ in {1..100}; do kill -0 "$(cat "$Q/pid")" 2>/dev/null || return 0; /bin/sleep 0.1; done; no "the launcher did not end after Ctrl-C"; }
started_and_ended() { grep -q '^ec2 run-instances' "$Q/aws.log" && only_other_live; }
run_id() { sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' "$Q/out"; }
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
reset; short MEASURE_S=9 MAX_RUN_MIN=13
t "B1 an estimate equal to the deadline (780 s, 13 min) is refused" refused 'REFUSED.*deadline'
reset; short MEASURE_S=9 MAX_RUN_MIN=14
t "B1 the same run with one more minute starts" eval '[ $rc = 0 ] && grep -q "MAX_RUN_MIN=14 " "$Q/ud"'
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
git init -q --bare "$Q/fork.git"; g push -q "$Q/fork.git" "$LOCAL:refs/heads/main"
for u in "$Q/fork.git" https://github.com/someone/async-runtime-latency-study "$URL-old" ""; do
  g config remote.origin.url "$u"; reset; short GIT_SHA="$LOCAL"
  t "B2 launch is refused when origin is '${u##"$Q"/}', not the repository the host clones" refused 'REFUSED.*origin is not'
done
g config --unset remote.origin.url; reset; short
t "B2 launch is refused when there is no origin" refused 'REFUSED.*origin is not'
for u in "$URL.git" git@github.com:2Ahmedsquared2/async-runtime-latency-study.git ssh://git@github.com/2Ahmedsquared2/async-runtime-latency-study; do
  g config remote.origin.url "$u"; reset; short
  t "B2 origin written as $u is the same repository" eval '[ $rc = 0 ] && grep -q "GIT_SHA=$PUSHED " "$Q/ud"'
done
g config remote.origin.url "$URL"
mkdir "$Q/plain"; cp -R scripts configs "$Q/plain/"; CLONE=$L; L=$Q/plain/scripts/round2_launch.sh   # a copy without .git: nothing to look the SHA up in
reset; short
t "B2 launch is refused from a copy that is not a git checkout" refused 'REFUSED.*not a git checkout'
reset; run plan
t "B2 plan still works from such a copy" eval '[ $rc = 0 ] && says "DRY RUN"'
L=$CLONE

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
t "B5 another instance type with its rate is refused (one registered type and rate)" eval '[ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && says "REFUSED: ROUND=2: INSTANCE_TYPE=c7i.4xlarge"'
# the rate sets the deadline and the budget guard: the default round (2) and round 1 take the registered type and rate only
for a in "HOURLY_USD=0.05" "ROUND=1 HOURLY_USD=0.05" "ROUND=2 INSTANCE_TYPE=c7i.48xlarge HOURLY_USD=0.357" "ROUND=1 INSTANCE_TYPE=c7i.48xlarge HOURLY_USD=0.357"; do
  reset; run plan $a; t "plan $a: refused, no aws call" eval '[ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && says REFUSED && ! says "^PLAN"'
done
# a rate below 0.357 stretches the deadline and the budget guard: refused in every round with a plain message, before any aws call (0 was an awk divide by zero, exit 2)
for r in "" ROUND=1 ROUND=2; do for h in 0 0.000001 0.3569; do
  reset; run plan $r HOURLY_USD=$h; t "plan $r HOURLY_USD=$h: below the registered rate, refused, no aws call" eval '[ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && says "HOURLY_USD=$h is below the registered 0.357" && ! says "^PLAN"'
done; done
reset; run plan HOURLY_USD=0.357; t "plan: the registered rate by hand is planned" eval '[ $rc = 0 ] && says "rate=.0.357/h"'
reset; echo "i-5 art2-r1-5-5" >> "$Q/live"; run teardown AWS_REGION=r RUN_ID=art2-r1-5-5 INSTANCE_TYPE=c7i.4xlarge HOURLY_USD=0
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
for n in 1 2 3; do   # the pipe case was a race with tee: several runs
  reset; ctrl_c_launch tee
  t "B13 launch 2>&1 | tee, Ctrl-C: the host ends (run $n)" started_and_ended
done
reset; echo 2 > "$Q/lag"; touch "$Q/ctrl_c_again"; ctrl_c_launch '{ trap "" INT; cat; } >'   # this reader outlives both
t "B13 a second Ctrl-C while the tags show late: the host ends" eval 'started_and_ended && [ ! -e "$Q/ctrl_c_again" ]'

# ---- status: a run under budget is left alone ----
reset; short HOSTS=2; ID=$(run_id); mkdir -p "$Q/s3-done"; touch "$Q/s3-done/host-1"
run status RUN_ID="$ID"
t "status: one of two hosts done, both still up, exit 0" eval '[ $rc = 0 ] && says "^done_hosts=1/2\$" && [ "$(grep -c " $ID\$" "$Q/live")" = 2 ]'

# ---- status: a state file from an earlier launch may carry a rate below 0.357; the guard counts at least 0.357 and does not refuse ----
# 0.05 $/h for 50 h is $2.5, but 0.357 for 50 h is $17.85: over the $15 budget, so the run is torn down
now=$(date +%s)
low_state() { printf 'RUN_ID=%s\nSTART=%s\nHOSTS=1\nHOURLY_USD=%s\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' "$1" "$2" "$3" > "$Q/st/$1.state"; }
ID=art2-r1-7-7; low_state $ID $((now-50*3600)) 0.05
reset; echo "i-7 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state rate of 0.05, 50 h in, trips the guard as at 0.357 and tears the run down" eval '[ $rc = 3 ] && says "budget hit" && says "^terminated $ID" && ! grep -q " $ID\$" "$Q/live"'
low_state $ID $((now-30*3600)) 0.05
reset; echo "i-7 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state rate of 0.05, 30 h in (10.71 at the floor, under 15), is left alone, not refused" eval '[ $rc = 0 ] && says "^done_hosts=0/1" && grep -q " $ID\$" "$Q/live"'
low_state $ID $((now-20*3600)) 1
reset; echo "i-7 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state rate above the floor (1 per hour, 20 h) still counts as written" eval '[ $rc = 3 ] && says "budget hit"'
rm -f "$Q/st/$ID.state"

# ---- status: a state file edited by hand or written before the ceiling. The rate must be a number and the budget is clamped to 50; neither refuses, so the teardown still runs ----
# 999999 clamps to 50: 0.357 * 150 h = 53.55 is over it. Without the clamp the cap stays 999999 and nothing trips.
st() { printf 'RUN_ID=%s\nSTART=%s\nHOSTS=1\n%sBUDGET_USD=%s\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' "$ID" "$1" "$2" "$3" > "$Q/st/$ID.state"; }
tripped() { [ $rc = 3 ] && says "budget hit" && says "^terminated $ID" && ! grep -q " $ID\$" "$Q/live"; }
once() { [ "$(grep -c "^terminated $ID" "$Q/out")" = 1 ] && [ "$(grep -c "terminate-instances" "$Q/aws.log")" = 1 ]; }
ID=art2-r1-8-8
st $((now-150*3600)) "HOURLY_USD=0.357
" 999999
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state budget of 999999, 150 h in, is clamped to 50 and tears the run down once" eval 'tripped && once'
st $((now-50*3600)) "HOURLY_USD=abc
" 15
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state rate of abc is counted as 0.357, 50 h in, and tears the run down once" eval 'tripped && once'
st $((now-50*3600)) "" 15
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a state with no rate line is counted as 0.357, 50 h in, and tears the run down once" eval 'tripped && once'
# the ordinary states are unchanged
st $((now-30*3600)) "HOURLY_USD=0.357
" 15
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: an ordinary state under its budget is left alone" eval '[ $rc = 0 ] && says "^done_hosts=0/1" && grep -q " $ID\$" "$Q/live"'
st $((now-50*3600)) "HOURLY_USD=0.357
" 15
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: an ordinary state over its budget tears down" eval 'tripped'
st $((now-30*3600)) "HOURLY_USD=0.357
" 50
reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r
t "status: a budget of exactly 50 is not clamped further (30 h = 10.71, left alone)" eval '[ $rc = 0 ] && grep -q " $ID\$" "$Q/live"'
rm -f "$Q/st/$ID.state"

# ---- status and collect read the state file as data: a value is never run, only its own key is read, and a value that does not read as it should counts toward the teardown ----
# sf: the state text, with START as a whole line (or none), then HOSTS, the rate and the budget as typed (quotes and blanks included), then more lines.
sf() { printf 'RUN_ID=%s\n%sHOSTS=%s\nHOURLY_USD=%s\nBUDGET_USD=%s\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n%s' "$ID" "$1" "$2" "$3" "$4" "$5" > "$Q/st/$ID.state"; }
go() { reset; echo "i-8 $ID" >> "$Q/live"; run status RUN_ID=$ID AWS_REGION=r; }
H=3600; ID=art2-r1-9-9
sf "START=$((now-45*H))
" 1 0.357 "' 15'" ""; go
t "state: a budget of ' 15' (blank inside the quotes) at 45 h is read as 15 and tears down once, as on main" eval 'tripped && once'
sf "START=$((now-20*H))
" 1 "'1.0 '" 15 ""; go
t "state: a rate of '1.0 ' at 20 h with budget 15 is read as 1.0 and tears down once, as on main" eval 'tripped && once'
sf "START=$((now-50*H))
" 1 '$(touch '"$Q"'/X)' 15 ""; go
t "state: HOURLY_USD=\$(touch X) runs nothing, counts 0.357 and tears down once" eval '[ ! -e "$Q/X" ] && tripped && once'
sf "START=$((now-50*H))
" 1 0.357 15 "BUDGET_USD=\`touch $Q/X\`
touch $Q/X
HOURLY_USD=0.357 touch $Q/X
"; go
t "state: a backtick value, a bare command and a prefixed command run nothing, and the run is torn down once" eval '[ ! -e "$Q/X" ] && tripped && once'
sf "START=$((now-50*H))
" 'a[$(touch '"$Q"'/X)]' 0.357 15 ""; go
t "state: a HOSTS value that is arithmetic with a command runs nothing and tears down once" eval '[ ! -e "$Q/X" ] && tripped && once'
sf "START=$((now-50*H))
" 1 0.357 15 "false
"; go
t "state: a line 'false' does not stop status, the run is torn down once" eval 'tripped && once'
sf "START=$((now-50*H))
" 1 0.357 15 "exit 0
"; go
t "state: a line 'exit 0' does not end status early, the run is torn down once" eval 'tripped && once'
sf "START=$((now-50*H))
" 1 0.357 15 "teardown() { echo fake; }
PATH=/nonexistent
"; go
t "state: a function and a PATH line change nothing, the real teardown runs once" eval 'tripped && once'
sf "START=$((now-50*H))
" 1 0.357 15 "RUN_ID=art2-r2-1700000000-11
"; go
t "state: a RUN_ID line for another run is refused (rc 64), and nothing is terminated, neither run" eval '[ $rc = 64 ] && ! grep -q terminate-instances "$Q/aws.log" && grep -q " $ID\$" "$Q/live" && grep -q " art2-r2-1700000000-11\$" "$Q/live"'
sf "" 1 0.357 15 ""; go
t "state: no START line trips the guard and tears down once" eval 'tripped && once'
sf "START=abc
" 1 0.357 15 ""; go
t "state: a START that is not a number tears down once" eval 'tripped && once'
sf "START=$((now+30*H))
" 1 0.357 15 ""; go
t "state: a START in the future tears down once" eval 'tripped && once'
for h in 0 0.5 -1 ''; do
  sf "START=$((now-5*H))
" "$h" 0.357 15 ""; go
  t "state: HOSTS='$h' is not a positive integer and tears down once" eval 'tripped && once'
done
sf "START=$((now-5*H))
" 1 0.357 'abc' ""; go
t "state: a budget that is not a number counts as 0 and tears down once" eval 'tripped && once'
sf "START=$((now-45*H))
" 1 0.357 50 "BUDGET_USD=15
"; go
t "state: a repeated key is read as its last line (budget 15 at 45 h trips; 50 would not)" eval 'tripped && once'
# A line that is missing is not a key with a default: status runs with HOSTS=1 and BUDGET_USD=15 set by the launcher's own defaults, and must not count them.
printf 'RUN_ID=%s\nSTART=%s\nHOURLY_USD=0.357\nBUDGET_USD=20\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' "$ID" "$((now-20*H))" > "$Q/st/$ID.state"
reset; for i in 8 9 10; do echo "i-$i $ID" >> "$Q/live"; done; run status RUN_ID=$ID AWS_REGION=r
t "state: no HOSTS line, 3 live hosts at 20 h (21.42 against a cap of 20), trips the guard and terminates each host once" eval 'tripped && [ "$(grep -c "^terminated $ID" "$Q/out")" = 1 ] && [ "$(grep -c "terminate-instances" "$Q/aws.log")" = 3 ] && ! grep -q "^done_hosts=0/1" "$Q/out"'
printf 'RUN_ID=%s\nSTART=%s\nHOSTS=1\nHOURLY_USD=0.357\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' "$ID" "$((now-5*H))" > "$Q/st/$ID.state"
go
t "state: no BUDGET_USD line counts as a budget of 0 and tears down once" eval 'tripped && once'
sf "START=$((now-30*H))
" 1 "'0.357'" "'15'" "# a comment

  RESULTS_BUCKET=b
"; go
t "state: the quoted values the launcher writes, with a comment and a blank line, behave as on main (30 h, left alone)" eval '[ $rc = 0 ] && says "^done_hosts=0/1" && grep -q " $ID\$" "$Q/live"'
# collect on a real state file is covered by round2_host_failures.sh (its state files go through this same load_state)
rm -f "$Q/st/$ID.state"

# ---- B12: only a run-id this launcher writes reaches the filter ----
for r in '*' 'art2-r2-*' 'art2-r2-170000000?-11' 'art2-r2-1-1,art2-r2-1700000000-11' 'art2-r5-1-1' 'art2-cmp-1-1' 'art2-rcmp-*' 'art2-rcmp-1-1,art2-rcmp-2-2' 'art2-rcmp-1' 'r' $'art2-r2-1-1\n*'; do
  reset; run teardown RUN_ID="$r"
  t "B12 teardown refuses $(printf %q "$r")" eval '[ $rc = 64 ] && no_aws && only_other_live'
done
printf 'RUN_ID=\\*\nSTART=0\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=1\nRESULTS_BUCKET=b\n' > "$Q/st/x.state"
reset; run status RUN_ID=x
t "B12 status (tears down over budget) refuses a wildcard from the state file" eval '[ $rc = 64 ] && no_aws && only_other_live'
reset; printf 'i-5 art2-r1-5-5\ni-6 art2-r1-5-55\n' >> "$Q/live"; run teardown AWS_REGION=r RUN_ID=art2-r1-5-5
t "B12 teardown ends its own run and no other" eval '[ $rc = 0 ] && [ "$(cut -d" " -f1 "$Q/live" | tr "\n" " ")" = "i-other i-6 " ]'
reset; printf 'i-7 art2-rcmp-5-5\ni-8 art2-rcmp-5-55\n' >> "$Q/live"; run teardown AWS_REGION=r RUN_ID=art2-rcmp-5-5
t "B12 teardown takes an art2-rcmp- run id (the comparison) and ends only that run" eval '[ $rc = 0 ] && [ "$(cut -d" " -f1 "$Q/live" | tr "\n" " ")" = "i-other i-8 " ]'
reset; touch "$Q/lookup_fails"; run teardown AWS_REGION=r RUN_ID=art2-r1-5-5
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
for v in 'BUDGET_USD=15 usd' 'BUDGET_USD=15;id' BUDGET_USD=1e3 BUDGET_USD=-1 BUDGET_USD=0x10 'HOURLY_USD=0.357 touch X' HOURLY_USD=0,357 HOURLY_USD=-1 \
  RETRY_S=abc RETRY_S=-1 RETRY_S=0 'RETRY_S=1 2'; do
  reset; short "$v"
  t "values: launch refuses $v" eval '[ $rc = 64 ] && no_aws && says "bad ${v%%=*}"'
done
reset; short HOSTS=1 BUDGET_USD=12.50 HOURLY_USD=0.357
t "values: the state file holds the budget and the rate in quotes" eval '[ $rc = 0 ] && f=$Q/st/$(run_id).state && grep -qx "BUDGET_USD='"'12.50'"'" "$f" && grep -qx "HOURLY_USD='"'0.357'"'" "$f"'

# ---- B8: collect keeps what an incomplete host uploaded ----
ID=art2-r1-8-8; O=$Q/repo/results/round1/$ID
printf 'RUN_ID=%s\nSTART=0\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=1\nPHASES=1\n' $ID > "$Q/st/$ID.state"
reset; run collect RUN_ID=$ID
t "B8 nothing uploaded: exit 2, no folder for the host, only the count of hosts launched" eval '[ $rc = 2 ] && [ "$(ls -A "$O")" = hosts_launched ]'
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

# ---- C3: collect writes how many hosts were launched, so one that uploaded nothing is not forgotten ----
ID2=art2-r2-9-9; O=$Q/repo/results/round2/$ID2; mv "$Q/s3" "$Q/s3-all"; mkdir "$Q/s3"
printf 'RUN_ID=%s\nSTART=0\nHOSTS=2\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=2\nPHASES=1\n' $ID2 > "$Q/st/$ID2.state"
reset; run collect RUN_ID=$ID2
t "C3 two hosts, nothing uploaded: the run folder says 2" eval '[ $rc = 2 ] && [ "$(cat "$O/hosts_launched")" = 2 ]'
rm -r "$Q/s3"; mv "$Q/s3-all" "$Q/s3"

# ---- private AWS values from a file: KEY=VALUE lines, never run, the environment wins, no value printed ----
# All values are fake. "Zq" is in each one that must not show up in the output.
values() { printf '%s\n' "$@" > "$Q/values"; }
from_file() { run launch CONFIRM_LAUNCH=yes GIT_SHA="$PUSHED" ROUND=1 PHASES=1 RUNS=1 WORKLOADS=spawn MEASURE_S=1 AWS_ENV_FILE="$Q/values" "$@"; }
used() { [ "$rc" = 0 ] && [ "$(sort -u "$Q/regions")" = "$1" ] && grep -q -- "--iam-instance-profile Name=$2 " "$Q/aws.log" && grep -q "RESULTS_BUCKET=$3 " "$Q/ud"; }
silent_refusal() { [ "$rc" = 64 ] && no_aws && only_other_live && says "$1" && ! says Zq; }
GOOD=('# a note' '' AWS_REGION=file-region INSTANCE_PROFILE=file-profile RESULTS_BUCKET=file-bucket AWS_ACCOUNT_ID=000000000000 HOST_ADDRESSES=a,b INSTANCE_IDS=)
values "${GOOD[@]}"
reset; from_file
t "file: launch takes region, profile and bucket from it" used file-region file-profile file-bucket
reset; from_file AWS_REGION=env-region INSTANCE_PROFILE=env-profile RESULTS_BUCKET=env-bucket
t "file: the environment wins" used env-region env-profile env-bucket
reset; from_file RESULTS_BUCKET=env-bucket
t "file: the environment wins name by name" used file-region file-profile env-bucket
reset; from_file RESULTS_BUCKET=
t "file: a name set empty in the environment is not filled in" eval '[ $rc != 0 ] && no_aws && says RESULTS_BUCKET'
printf 'AWS_REGION=file-region\r\nINSTANCE_PROFILE=file-profile\r\nRESULTS_BUCKET=file-bucket' > "$Q/values"
reset; from_file
t "file: CRLF line ends and no newline at the end" used file-region file-profile file-bucket
values AWS_REGION= INSTANCE_PROFILE=file-profile RESULTS_BUCKET=file-bucket
reset; from_file
t "file: a value left empty counts as not set" eval '[ $rc != 0 ] && no_aws && says AWS_REGION'
for l in 'RESULTS_BUCKET=$(touch "$Q/ran")Zq' 'RESULTS_BUCKET=`touch "$Q/ran"`Zq' 'RESULTS_BUCKET=Zq; touch "$Q/ran"' 'RESULTS_BUCKET="Zq"' 'touch "$Q/ran" Zq' \
  'export AWS_REGION=Zq' ' AWS_REGION=Zq' 'AWS_REGION =Zq' PATH=/Zq BASH_ENV=/Zq HOURLY_USD=0Zq CONFIRM_LAUNCH=Zq; do
  values '# first line' "$l"; reset; from_file AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b
  t "file: refuses the line $l" eval 'silent_refusal "line 2" && [ ! -e "$Q/ran" ]'
done
values AWS_REGION=Zqa AWS_REGION=Zqb; reset; from_file
t "file: refuses a name given twice" silent_refusal 'line 2'
K40=Zq$(printf 'x%.0s' {1..38}); KID=$(printf 'Q%.0s' {1..16})   # made here, so that no key-shaped text is in this file
for l in AWS_ACCESS_KEY_ID=Zq AWS_SECRET_ACCESS_KEY=Zq AWS_SESSION_TOKEN=Zq AWS_SECURITY_TOKEN=Zq 'aws_secret_access_key = Zq' '# AWS_SECRET_ACCESS_KEY=Zq' \
  '"SecretAccessKey": "Zq"' "INSTANCE_PROFILE=AKIA$KID" "# ASIA$KID" "INSTANCE_PROFILE=$K40"; do
  values "${GOOD[@]}" "$l"
  for verb in launch plan status collect teardown; do
    reset; run $verb RUN_ID=art2-r1-5-5 CONFIRM_LAUNCH=yes AWS_ENV_FILE="$Q/values"
    t "file: $verb refuses a key or token (${l%%[=:]*})" eval 'silent_refusal "access key, secret key or session token" && ! says "$KID"'
  done
done
values "${GOOD[@]}" RESULTS_BUCKET_=Zq; reset; run teardown RUN_ID=art2-r1-5-5 AWS_ENV_FILE="$Q/values"
t "file: teardown stops at a bad line before any aws call" silent_refusal 'line 9'
values AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=Zq_not_a_bucket; reset; from_file
t "file: a bucket name that cannot be one is refused, not printed" silent_refusal 'bad RESULTS_BUCKET'
for f in "$Q/no-such-file" "$Q"; do
  reset; from_file AWS_ENV_FILE="$f" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b
  t "file: refuses AWS_ENV_FILE that is ${f##"$Q"/}" eval '[ $rc = 64 ] && no_aws'
done
values "${GOOD[@]}"; reset; run teardown RUN_ID=art2-r1-5-5 AWS_ENV_FILE="$Q/values"
t "file: teardown uses its region" eval '[ $rc = 0 ] && [ "$(sort -u "$Q/regions")" = file-region ]'
reset; run status RUN_ID="$ID" AWS_ENV_FILE="$Q/values"
t "file: a run keeps the bucket it was started with" eval 'grep -q "s3 ls s3://b/" "$Q/aws.log" && ! grep -q file-bucket "$Q/aws.log"'

# ---- the region of the run: kept in its state file, and it wins over the environment and the AWS env file ----
in_region() { [ "$(sort -u "$Q/regions")" = "$1" ]; }
values "${GOOD[@]}"
reset; short AWS_REGION=eu-north-9; ID=$(run_id)
t "region: the state file holds it" grep -qx AWS_REGION=eu-north-9 "$Q/st/$ID.state"
for verb in status collect teardown; do
  for e in AWS_REGION=other-1 AWS_ENV_FILE="$Q/values" AWS_REGION=; do
    rm -f "$Q/regions"; echo "i-1 $ID" > "$Q/live"; run $verb RUN_ID="$ID" "$e"
    t "region: $verb looks where the run is, with ${e%%=*}=${e##*[=/]}" in_region eu-north-9
  done
done
t "region: teardown ended the host and says where" eval '[ $rc = 0 ] && [ ! -s "$Q/live" ] && says "terminated $ID in eu-north-9"'
reset; run teardown RUN_ID=art2-r1-5-5
t "region: teardown with no state file and no region is refused" eval '[ $rc = 64 ] && no_aws && says AWS_REGION'
reset; run teardown RUN_ID=art2-r1-5-5 AWS_REGION=other-1
t "region: teardown with no state file says where it looked" eval '[ $rc = 0 ] && in_region other-1 && says "nothing running for art2-r1-5-5 in other-1"'
OLD=art2-r1-8-8   # a state file from before: no region in it
reset; run status RUN_ID=$OLD AWS_REGION=other-1
t "region: an old state file loads, the environment gives the region" eval 'says "^done_hosts=" && in_region other-1'
reset; run teardown RUN_ID=$OLD
t "region: teardown with an old state file and no region is refused" eval '[ $rc = 64 ] && no_aws && says AWS_REGION'
for v in 'r;id' 'r r' '$(id)' R_1; do
  reset; short AWS_REGION="$v"
  t "region: launch refuses $v" eval '[ $rc = 64 ] && no_aws && says "bad AWS_REGION"'
  reset; run teardown RUN_ID=art2-r1-5-5 AWS_REGION="$v"
  t "region: teardown refuses $v" eval '[ $rc = 64 ] && no_aws && says "bad AWS_REGION"'
done

[ $bad = 0 ] && echo OK-LAUNCH-GUARDS
exit $bad

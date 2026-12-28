#!/usr/bin/env bash
# ROUND=timers in scripts/round2_launch.sh (docs/many-timers.md): the plan and what it refuses, then launch, status and collect with a fake EC2.
# The host's side is in timers_host.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
q=$(mktemp -d "${TMPDIR:-/tmp}/timers-launch.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

R=$q/repo; mkdir -p "$q/ec2" "$q/st" "$R/docs"; cp -R scripts configs "$R/"; cp docs/many-timers.md "$R/docs/"
# records its calls and gives ids; every host has uploaded DONE and phase1.tgz
cat > "$q/ec2/aws" <<'A'
#!/bin/bash
echo "$*" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  "ec2 describe-instances"|"s3 ls") ;;
  "s3 cp") mkdir -p "$5"; echo exit=0 > "$5/DONE"; echo records > "$5/phase1.tgz" ;;
  *) exit 99 ;;
esac
A
chmod +x "$q/ec2/aws"
run() { local verb=$1; shift; rm -f "$q"/ud-*; : > "$q/aws.log"; rc=0
  env Q="$q" PATH="$q/ec2:$PATH" STATE_DIR="$q/st" ROUND=timers "$@" bash "$R/scripts/round2_launch.sh" "$verb" > "$q/out" 2> "$q/err" < /dev/null || rc=$?; }
stopped() { [ "$rc" != 0 ] && [ ! -s "$q/aws.log" ] && grep -q "$1" "$q/err"; }   # before any aws call
refused() { stopped "$1" && ! grep -q '^PLAN' "$q/out"; }

# 20 rounds x 300 s = 6000 s; 2 hosts x 1.667 h x $0.357 = $1.19; 4*54/(0.357*2) = 302 min
WLS="timers-100-usual timers-100-mixed timers-1000-usual timers-1000-mixed timers-10000-usual timers-10000-mixed"
run plan
t "plan: 2 c7i.2xlarge at 0.357, 20 rounds of 7 trials, 4 dollars, no deviation and no warning" eval '[ $rc = 0 ] && [ ! -s "$q/err" ] && [ ! -s "$q/aws.log" ] &&
  grep -qE "^PLAN run_id=art2-rtimers-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=2 rate=.0.357/h/host .* cap=.4 total max_hours=5 runs/cell=20\$" "$q/out" &&
  grep -q "^ESTIMATE trials_file=scripts/timers_run.sh trials=7 workloads=\"$WLS\" reps=20 phases=1 est_s_per_host=6000 est_cost_usd=1.19 .* max_run_min=302\$" "$q/out"'
run plan RUNS=40
t "plan: the repeat has 40 rounds and 6 dollars" eval '[ $rc = 0 ] && [ ! -s "$q/err" ] && grep -q "^PLAN .* cap=.6 total .* runs/cell=40\$" "$q/out" &&
  grep -q " reps=40 phases=1 est_s_per_host=12000 est_cost_usd=2.38 .* max_run_min=453\$" "$q/out"'
# A lower one moves the deadline: 1.40 gives 105 minutes, for 100 minutes of runs and the build
for v in 4.01 1.40 2; do run plan BUDGET_USD=$v; t "plan: $v dollars for 20 rounds are refused" refused "BUDGET_USD=$v is not 4"; done
for v in 6.01 4; do run plan RUNS=40 BUDGET_USD=$v; t "plan: $v dollars for 40 rounds are refused" refused "BUDGET_USD=$v is not 6"; done
run launch CONFIRM_LAUNCH=yes AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b BUDGET_USD=5
t "launch: a raised limit is refused too" refused "BUDGET_USD=5 is not 4"
run plan RUNS=30;                    t "plan: another number of rounds is refused" refused "RUNS=30 is not 20, or 40 for the repeat"
run plan HOSTS=3;                    t "plan: a third host is refused" refused "HOSTS=3 is not 2"
run plan PHASES=2;                   t "plan: a second phase is refused" refused "PHASES=2 is not 1"
run plan INSTANCE_TYPE=c7i.4xlarge HOURLY_USD=0.714; t "plan: another type is refused" refused "INSTANCE_TYPE=c7i.4xlarge is not the registered c7i.2xlarge"
run plan HOURLY_USD=0.1;             t "plan: a lower rate, which would stretch the deadline, is refused" refused "HOURLY_USD=0.1 is below"
for v in WORKLOADS=spawn MEASURE_S=5 WARMUP_S=1; do run plan "$v"; t "plan: $v is refused, the host would not read it" refused "${v%%=*} is fixed"; done
for v in "20 101" "20 301" "20 303" "40 302"; do run plan RUNS=${v% *} MAX_RUN_MIN=${v#* }; t "plan: ${v% *} rounds in ${v#* } minutes are refused" refused "MAX_RUN_MIN is fixed"; done
run launch CONFIRM_LAUNCH=yes AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b MAX_RUN_MIN=101
t "launch: a time limit that leaves no time for the build is refused too" refused "MAX_RUN_MIN is fixed"
run plan RUST_VERSION=1.90.0;        t "plan: another compiler is refused" refused "RUST_VERSION is fixed"
run plan MAX_RUN_MIN=302 RUST_VERSION=1.88.0; t "plan: the fixed values themselves are taken" eval '[ $rc = 0 ] && grep -q " max_run_min=302\$" "$q/out"'
run plan RUNS=40 MAX_RUN_MIN=453;    t "plan: and those of the repeat" eval '[ $rc = 0 ] && grep -q " max_run_min=453\$" "$q/out"'

URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main
launch() { run launch CONFIRM_LAUNCH=yes AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b GIT_SHA="$(g rev-parse HEAD)" "$@"; }
header() { bash -c "$(sed -n 2p "$q/ud-$1"); echo \"\$ROUND \$RUNS \$PHASES \$HOST_INDEX \$SEED \$MAX_RUN_MIN\""; }
for f in scripts/timers_run.sh scripts/cpu_state.sh scripts/many_timers_table.py scripts/one_launch.py scripts/round2_verdict.py scripts/round2_user_data.sh scripts/round2_pick_cpus.sh docs/many-timers.md; do
  echo "# changed" >> "$R/$f"; launch
  t "launch: refused when $f is not the committed one" stopped "$f is not the one in"
  g checkout -q -- "$f"
done
launch
t "launch: two hosts that end by terminating, each with its own seed" eval '[ $rc = 0 ] && [ "$(header 0)/$(header 1)" = "timers 20 1 0 1 302/timers 20 1 1 2 302" ] &&
  [ "$(grep -c "^ec2 run-instances .*--instance-initiated-shutdown-behavior terminate " "$q/aws.log")" = 2 ]'
t "launch: the user data has 512 bytes left of EC2's 16384" eval '[ "$(wc -c < "$q/ud-0")" -le 15872 ]'
id=$(sed -n 's/^launched .* run_id=\([^;]*\);.*/\1/p' "$q/out")
run status RUN_ID="${id:-none}"
t "status: takes the run id" eval '[ $rc = 0 ] && grep -q "^done_hosts=2/2" "$q/out"'
run collect RUN_ID="${id:-none}"
t "collect: both hosts are finished ones, under results/many-timers" eval '[ $rc = 0 ] && [ -s "$R/results/many-timers/$id/host-0/phase1.tgz" ] && [ -s "$R/results/many-timers/$id/host-1/DONE" ]'

[ $bad = 0 ] && echo OK-TIMERS-LAUNCH
exit $bad

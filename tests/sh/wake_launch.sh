#!/usr/bin/env bash
# ROUND=wake in scripts/round2_launch.sh (docs/remote-wake.md): the plan and what it refuses, then launch, status and collect with a fake EC2, as in
# timers_launch.sh. The host's side is in wake_host.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
q=$(mktemp -d "${TMPDIR:-/tmp}/wake-launch.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

R=$q/repo; mkdir -p "$q/ec2" "$q/st" "$R/docs"; cp -R scripts configs "$R/"; cp docs/remote-wake.md "$R/docs/"
cat > "$q/ec2/aws" <<'A'
#!/bin/bash
echo "$*" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); [ "$n" != "${NO_HOST:-}" ] || exit 9
    for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  "ec2 describe-instances") echo "${RUNNING:-}" ;;
  "s3 ls"|"ec2 terminate-instances") ;;
  "s3 cp") mkdir -p "$5"; echo exit=0 > "$5/DONE"; echo records > "$5/phase1.tgz" ;;
  *) exit 99 ;;
esac
A
printf '#!/bin/bash\n' > "$q/ec2/sleep"   # between the tries of a teardown
chmod +x "$q/ec2/aws" "$q/ec2/sleep"
run() { local verb=$1; shift; rm -f "$q"/ud-*; : > "$q/aws.log"; rc=0
  env Q="$q" PATH="$q/ec2:$PATH" STATE_DIR="$q/st" ROUND=wake "$@" bash "$R/scripts/round2_launch.sh" "$verb" > "$q/out" 2> "$q/err" < /dev/null || rc=$?; }
stopped() { [ "$rc" != 0 ] && [ ! -s "$q/aws.log" ] && grep -q "$1" "$q/err"; }   # before any aws call
refused() { stopped "$1" && ! grep -q '^PLAN' "$q/out"; }

# 160 runs x 3.5 s x 20 = 11200 s; 2 hosts x 3.111 h x $0.714 = $4.44; 12*54/(0.714*2) = 453 min
WLS=$(echo {ring4,pairs2,pair1,pair1-busy,fanin}-{idle,expected,burst,peak})
run plan
t "plan: 2 c7i.4xlarge at 0.714, 20 rounds of 8 trials in 20 cells, 12 dollars, no deviation and no warning" eval '[ $rc = 0 ] && [ ! -s "$q/err" ] && [ ! -s "$q/aws.log" ] &&
  grep -qE "^PLAN run_id=art2-rwake-[0-9]+-[0-9]+ type=c7i.4xlarge hosts=2 rate=.0.714/h/host .* cap=.12 total max_hours=7 runs/cell=20\$" "$q/out" &&
  grep -q "^ESTIMATE trials_file=configs/remote-wake/trials trials=8 workloads=\"$WLS\" reps=20 phases=1 est_s_per_host=11200 est_cost_usd=4.44 .* max_run_min=453\$" "$q/out"'
for v in 12.01 11.99 2 50; do run plan BUDGET_USD=$v; t "plan: a budget of $v is refused, it would move the deadline" refused "BUDGET_USD=$v is not 12"; done
run launch CONFIRM_LAUNCH=yes AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b BUDGET_USD=2
t "launch: and there too" refused "BUDGET_USD=2 is not 12"
for v in 5 19 21 40; do run plan RUNS=$v; t "plan: $v rounds are refused" refused "RUNS=$v is not 20"; done
run plan HOSTS=1;                    t "plan: one host is refused" refused "HOSTS=1 is not 2"
run plan PHASES=2;                   t "plan: a second phase is refused" refused "PHASES=2 is not 1"
run plan INSTANCE_TYPE=c7i.2xlarge HOURLY_USD=0.714; t "plan: a type with four cores is refused" refused "INSTANCE_TYPE=c7i.2xlarge is not the registered c7i.4xlarge"
run plan HOURLY_USD=0.357;           t "plan: a lower rate, which would stretch the deadline, is refused" refused "HOURLY_USD=0.357 is below"
run plan HOURLY_USD=1;               t "plan: and a higher one" refused "HOURLY_USD=1 is not the registered 0.714"
for v in WORKLOADS=spawn MEASURE_S=5 WARMUP_S=1; do run plan "$v"; t "plan: $v is refused, the host would not read it" refused "${v%%=*} is fixed"; done
for v in 200 452; do run plan MAX_RUN_MIN=$v; t "plan: $v minutes are refused" refused "MAX_RUN_MIN is fixed"; done
run plan RUST_VERSION=1.90.0;        t "plan: another compiler is refused" refused "RUST_VERSION is fixed"
run plan BUDGET_USD=12 RUNS=20 HOSTS=2 PHASES=1 MAX_RUN_MIN=453 RUST_VERSION=1.88.0 INSTANCE_TYPE=c7i.4xlarge HOURLY_USD=0.714
t "plan: the fixed values themselves are taken" eval '[ $rc = 0 ] && grep -q " max_run_min=453\$" "$q/out"'
sed -i.bak 's#^rt2|target/release/remote_wake#rt2|target/release/other#' "$R/configs/remote-wake/trials"
run plan;                            t "plan: a trial with a binary that the host does not build is refused" stopped "binary not built on the host, rt2"
mv "$R/configs/remote-wake/trials.bak" "$R/configs/remote-wake/trials"

URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main
launch() { run launch CONFIRM_LAUNCH=yes AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b GIT_SHA="$(g rev-parse HEAD)" "$@"; }
header() { bash -c "$(sed -n 2p "$q/ud-$1"); echo \"\$ROUND \$RUNS \$PHASES \$HOST_INDEX \$SEED \$MAX_RUN_MIN \$RUST_VERSION \$GIT_SHA\""; }
for f in configs/remote-wake/trials docs/remote-wake.md scripts/{wake_run,cpu_state,knob_sweep,round2_pick_cpus,round2_user_data,round2_launch}.sh scripts/{remote_wake_table,round2_verdict}.py; do
  echo "# changed" >> "$R/$f"; launch
  t "launch: refused when $f is not the committed one" stopped "$f is not the one in"
  g checkout -q -- "$f"
done
launch; sha=$(g rev-parse HEAD)
t "launch: two hosts that end by terminating, each with its own seed" eval '[ $rc = 0 ] && [ "$(header 0)/$(header 1)" = "wake 20 1 0 1 453 1.88.0 $sha/wake 20 1 1 2 453 1.88.0 $sha" ] &&
  [ "$(grep -c "^ec2 run-instances .* --instance-type c7i.4xlarge --instance-initiated-shutdown-behavior terminate " "$q/aws.log")" = 2 ]'
t "launch: the user data has 512 bytes left of EC2's 16384" eval '[ "$(wc -c < "$q/ud-0")" -le 15872 ]'
id=$(sed -n 's/^launched .* run_id=\([^;]*\);.*/\1/p' "$q/out")
run status RUN_ID="${id:-none}"
t "status: counts what both hosts cost" eval '[ $rc = 0 ] && grep -q "^done_hosts=2/2" "$q/out" && grep -q "cap_usd=12 hosts=2" "$q/out"'
run collect RUN_ID="${id:-none}"
t "collect: both hosts are finished ones, under results/remote-wake" eval '[ $rc = 0 ] && [ -s "$R/results/remote-wake/$id/host-0/phase1.tgz" ] && [ -s "$R/results/remote-wake/$id/host-1/DONE" ]'
# 8.5 h of two hosts at 0.714 are 12.14 dollars. A state file with half the rate must not make that 6.07.
sed -i.bak -E "s/^START=.*/START=$(($(date +%s)-30600))/; s/^HOURLY_USD=.*/HOURLY_USD=0.357/" "$q/st/${id:-none}.state" || true
run status RUN_ID="${id:-none}" RUNNING=i-0
t "status: over 12 dollars both hosts are ended, also when the state file has a lower rate" eval '[ $rc = 3 ] && grep -q "^ec2 terminate-instances --instance-ids i-0" "$q/aws.log"'
run teardown RUN_ID="${id:-none}" RUNNING=i-1
t "teardown: takes the run id" eval '[ $rc = 0 ] && grep -q "^ec2 terminate-instances --instance-ids i-1" "$q/aws.log"'
launch SEED=3
t "launch: a repeat can have seeds of its own" eval '[ $rc = 0 ] && [[ "$(header 0)/$(header 1)" = "wake 20 1 0 3 "*"/wake 20 1 1 4 "* ]]'
launch NO_HOST=1
t "launch: when the second host does not start, the first is ended" eval '[ $rc != 0 ] && grep -q "^ec2 terminate-instances --instance-ids i-0" "$q/aws.log"'

[ $bad = 0 ] && echo OK-WAKE-LAUNCH
exit $bad

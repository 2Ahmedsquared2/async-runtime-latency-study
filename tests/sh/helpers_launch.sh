#!/usr/bin/env bash
# Amendment A29: RT2_STAGE=helpers in scripts/round2_launch.sh. The numbers and the money, what is refused, what a host is given and when it ends, and that the other stages of rt2 stay as they were.
# Runs on a Mac or Linux, with a made-up aws first on the path and a local folder as origin: no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S REPS_wake WAKE_ANSWER \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE RUST_VERSION GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/helpers-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin" "$Q/ec2"; bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"; chmod +x "$Q/bin/aws"; export PATH="$Q/bin:$PATH"
plan() { rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" ROUND=rt2 RT2_STAGE=helpers "$@" bash scripts/round2_launch.sh plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out" && grep -q "$1" "$Q/err"; }
# the whole plan but its run id, tags and commits, with nothing on stderr
says() { [ "$rc" = 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -s "$Q/err" ] && [ "$(sed 's/art2-rrt2-[0-9]*-[0-9]*/ID/' "$Q/out" | grep -Ev '^(TAGS|PAIR|DRY RUN)')" = "$1" ]; }
rate='rate=$0.357/h/host (PLACEHOLDER until priced)' low='(lower bound: builds and per-run overhead not counted)'

# ---- plan. 5 trials x 3 tests x 30 runs x 2 passes = 900 runs of 11 s = 9,900 s; + 900 x 2.2115 s + 179 s + 1,800 s of builds = 13,869 s, 232 min ----
# 3 hosts x 13,869 s x $0.357 an hour = $4.13; 6.00 x 54 / (0.357 x 3) = 302 min
plan
t "plan: 3 x c7i.2xlarge, 900 runs a host, \$4.13 expected, \$6.00 at most, nothing on stderr, no aws call" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$6.00 total max_hours=5 runs/cell=30
ESTIMATE trials_file=configs/rt2/helpers.trials trials=5 workloads=\"spawn wake echo64\" reps=30 phases=2 est_s_per_host=9900 est_cost_usd=2.95 $low max_run_min=302
HOST TIME expected_min=232 with the builds, max_run_min=302
RUNS a host: 900; expected cost \$4.13 with the builds, limit \$6.00"
t "plan: no deviation, refusal or warning" eval '[ $rc = 0 ] && ! grep -Eq "DEVIATION|REFUSED|WARNING" "$Q/out" "$Q/err"'
t "plan: the page has the numbers that the launcher prints" eval 'sed -n "/^## Amendment A29:/,/^## How/p" docs/round3-registration.md | tr "\n" " " | grep -Eq "3 x c7i.2xlarge, 30 runs of each trial.*900 runs and 9,900 s .*The limit is .6\.00 and the expected cost about .4\.13\..*about 232 minutes; the limit ends it after 302\."'
less="fewer than 30 are left before the deadline of"
plan MAX_RUN_MIN=262; t "plan: a deadline with 30 minutes to spare is taken" eval '[ $rc = 0 ]'
plan MAX_RUN_MIN=261; t "plan: a deadline with 29 minutes to spare is refused" refused "needs about 232 min with its builds, and $less 261 min"
plan MAX_RUN_MIN=303; t "plan: a deadline that the budget does not pay for is refused" refused "bad MAX_RUN_MIN: 303 (10 to 302"
for b in 6.01 18.50; do plan BUDGET_USD=$b; t "plan: \$$b is refused" refused "BUDGET_USD=$b is above the registered 6.00"; done
plan BUDGET_USD=5; t "plan: a budget that leaves a host too little time is refused" refused "$less 252 min"
for h in 1 2 4; do plan HOSTS=$h; t "plan: $h hosts are refused" refused "HOSTS=$h is not the registered 3"; done
plan INSTANCE_TYPE=c7i.4xlarge; t "plan: another machine type is refused" refused "INSTANCE_TYPE=c7i.4xlarge is not the registered"
for s in helper Helpers ""; do plan RT2_STAGE="$s"; t "plan: the stage '$s' is refused" refused "RT2_STAGE=$s is not latency, t2o, main, rivals or helpers"; done
# the three hosts of the first launch have the seeds 1, 2 and 3
for s in 0 1 2 3; do plan SEED=$s; t "plan: SEED=$s, with an order that a host of the first launch had, is refused" refused "SEED=$s gives a host an order"; done
plan SEED=4; t "plan: SEED=4, the repeat, is taken and is no deviation" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ]'
while IFS='|' read -r v registered; do
  plan "$v"; t "plan: $v is named a deviation" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round rt2: $v (registered: $registered)" "$Q/err"'
done <<'D'
RUNS=29|30
PHASES=1|2
WORKLOADS=spawn wake|spawn wake echo64
WARMUP_S=2|1
MEASURE_S=9|10
RUST_VERSION=1.80.0|1.88.0
D
# macOS has bash 3.2 as /bin/bash, and that one reads a case with bare patterns inside $( ) as a syntax error
old_bash() { rc=0; env STATE_DIR="$Q/state" ROUND=rt2 "$@" /bin/bash scripts/round2_launch.sh plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; [ "$rc" = 0 ] && [ ! -s "$Q/err" ] && grep -q '^PLAN' "$Q/out"; }
for s in latency t2o rivals helpers; do t "plan $s: /bin/bash reads the launcher" old_bash RT2_STAGE=$s; done
t "plan main: /bin/bash reads the launcher" old_bash RT2_STAGE=main WORKLOADS=wake
for s in rivals helpers; do t "plan $s: /bin/bash takes SEED=4" old_bash RT2_STAGE=$s SEED=4; done
# On Linux /bin/bash is a later one, so the checks above cannot fail there. This one finds that fault in the text, on every machine
t "the launcher has no case with a bare pattern inside \$( )" eval '! grep -oE "\\\$\\(case .*esac\\)" scripts/round2_launch.sh | sed "s/;; *esac)//" | grep -E "( in|;;) +[^( ]"'
t "the committed trials files are what scripts/rt2_trials.py writes" python3 scripts/rt2_trials.py check helpers

# ---- the other stages of rt2: every line of their plans as it was before this stage, and nothing on stderr ----
plan RT2_STAGE=rivals; t "plan rivals: as before" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$18.50 total max_hours=15 runs/cell=15
ESTIMATE trials_file=configs/rt2/rivals.trials trials=27 workloads=\"spawn wake timer1ms echo64\" reps=15 phases=2 est_s_per_host=46890 est_cost_usd=13.95 $low max_run_min=932
HOST TIME expected_min=888 with the builds, max_run_min=932"
plan RT2_STAGE=main WORKLOADS=wake; t "plan main, wake: as before" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$2.17 total max_hours=1 runs/cell=12
ESTIMATE trials_file=configs/rt2/main.trials trials=7 workloads=\"wake\" reps=12 REPS_wake=24 phases=2 est_s_per_host=3696 est_cost_usd=1.10 $low max_run_min=109
HOST TIME expected_min=79 with the builds, max_run_min=109"
rest="spawn timer1ms echo64 t2o-steady t2o-burst"
plan RT2_STAGE=main WORKLOADS="$rest"; t "plan main, the other tests: as before" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$5.46 total max_hours=4 runs/cell=12
ESTIMATE trials_file=configs/rt2/main.trials trials=7 workloads=\"$rest\" reps=12 phases=2 est_s_per_host=12600 est_cost_usd=3.75 $low max_run_min=275
HOST TIME expected_min=245 with the builds, max_run_min=275"
plan RT2_STAGE=latency; t "plan latency: as before" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$16.90 total max_hours=14 runs/cell=15
ESTIMATE trials_file=configs/rt2/latency.trials trials=22 workloads=\"spawn wake timer1ms echo64\" reps=15 phases=2 est_s_per_host=42240 est_cost_usd=12.57 $low max_run_min=852"
plan RT2_STAGE=t2o; t "plan t2o: as before" says "PLAN run_id=ID type=c7i.2xlarge hosts=3 $rate cap=\$8 total max_hours=6 runs/cell=20
ESTIMATE trials_file=configs/rt2/t2o.trials trials=21 workloads=\"t2o-steady t2o-burst\" reps=20 phases=2 est_s_per_host=18480 est_cost_usd=5.50 $low max_run_min=403"

# ---- launch, with a fake EC2 that keeps the user data of each host; the launcher runs in a copy, whose origin is a local folder ----
R=$Q/repo; mkdir -p "$R/docs" "$R/src/rt2"; cp -R scripts configs "$R/"; cp docs/round3-registration.md "$R/docs/"
cp Cargo.toml Cargo.lock rust-toolchain.toml "$R/"; echo 1 > "$R/src/rt2/mod.rs"
cat > "$Q/ec2/aws" <<'A'
#!/bin/sh
echo "$@" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  "ec2 describe-instances"|"ec2 terminate-instances") ;;
  *) exit 99 ;;
esac
A
chmod +x "$Q/ec2/aws"; URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
save() { g add -A; g commit -qm "$1"; g push -q origin HEAD:refs/heads/main; }
save start
launch() { rm -rf "$Q"/ud-* "$Q/st"; : > "$Q/aws.log"; rc=0; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RETRY_S=1 AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes ROUND=rt2 RT2_STAGE=helpers \
  GIT_SHA="$(g rev-parse HEAD)" "$@" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
hosts() { ls "$Q" | grep -c '^ud-' || true; }
gets() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\$ROUND/\${RT2_STAGE:-}/\$WORKLOADS/\$RUNS/\$PHASES/\$MAX_RUN_MIN/\$HOST_INDEX/\$SEED/\${WARMUP_S:-}/\${MEASURE_S:-}/\$RUST_VERSION/\$GIT_SHA\""; }
# $1 stage, tests, runs, passes and minutes; $2 the seed of the first host
seeded() { local i; [ $rc = 0 ] && [ "$(hosts)" = 3 ] && [ "$(grep -c '^ec2 run-instances ' "$Q/aws.log")" = 3 ] &&
  for i in 0 1 2; do [ "$(gets $i)" = "rt2/$1/$i/$((i+$2))/1/10/1.88.0/$(g rev-parse HEAD)" ] || return 1; done; }
mine="helpers/spawn wake echo64/30/2/302"
no_host() { [ $rc != 0 ] && [ "$(hosts)" = 0 ] && [ ! -s "$Q/aws.log" ] && grep -q "$1" "$Q/err"; }
tagged() { local i id line; id=$(sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' "$Q/out"); [[ $id == art2-rrt2-* ]] || return 1
  for i in 0 1 2; do line=$(grep '^ec2 run-instances ' "$Q/aws.log" | sed -n "$((i+1))p")
    for v in "=project,Value=art2}" "=round,Value=rt2}" "=run-id,Value=$id}" "=auto-terminate,Value=true}" "=host-index,Value=$i}" "--instance-type c7i.2xlarge "; do [[ $line == *"$v"* ]] || return 1; done; done; }
# What host 0 does about its end, with a clock that puts the deadline at 1000000: the lines of its first boot that set the deadline and the shutdown, then the one
# that ends the sweep. $1: another stage in its place
ends() { rm -f "$Q/deadline"; bash -c "date() { [ \"\$2\" = '+302 min' ] && echo 1000000; }; shutdown() { echo \"shutdown \$*\"; }
$(sed -n 2p "$Q/ud-0"); RT2_STAGE=${1:-helpers} DEADLINE=$Q/deadline
$(grep -E '^  (\[ -s "\$DEADLINE" \] \|\| date|shutdown -h \+\$\{MAX_RUN_MIN)' "$Q/ud-0")
$(grep -E '^case \$ROUND:\$\{RT2_STAGE:-\} in .*END_BY=' "$Q/ud-0")
echo \"\${END_BY:-none} \${TRIAL_GRACE_S:-none}\"" 2>&1 | tr '\n' ' '; }

launch CONFIRM_LAUNCH=no; t "launch: without CONFIRM_LAUNCH=yes it is a plan" eval '[ $rc = 0 ] && [ "$(hosts)" = 0 ] && [ ! -s "$Q/aws.log" ] && grep -q "^DRY RUN: nothing launched" "$Q/out"'
launch
t "launch: exactly three hosts, each with the stage, its numbers, its own seed, the deadline of \$6.00 and the commit" seeded "$mine" 1
t "launch: the type and the tags of every host" tagged
t "launch: prints its commit" grep -qx "commit $(g rev-parse HEAD)" "$Q/out"
t "launch: every host ends itself, by terminating" eval '[ "$(grep -c "^ec2 run-instances .*--instance-initiated-shutdown-behavior terminate " "$Q/aws.log")" = 3 ]'
t "host: it shuts down after 302 minutes, and its sweep ends 300 s before that, 15 s for a hung run" eval '[ "$(ends)" = "shutdown -h +302 999700 15 " ]'
t "host: so does one of rivals" eval '[ "$(ends rivals)" = "shutdown -h +302 999700 15 " ]'
for s in latency t2o main; do t "host: a sweep of $s has no such end, as before" eval '[ "$(ends $s)" = "shutdown -h +302 none none " ]'; done
t "host: below the launcher's line it runs the committed host script" eval 'tail -n +2 scripts/round2_user_data.sh | cmp -s - <(tail -n +3 "$Q/ud-0")'
for s in helpers rivals; do t "host: $s has its folder and its trials file" eval '
  [ "$(ROUND=rt2 RT2_STAGE=$s bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" "$Q/ud-0"); echo \$ROUND_DIR \$TRIALS_FILE")" = "rt2-$s configs/rt2/$s.trials" ]'; done
t "launch: the state file has the stage, its hosts and its budget, for status and collect" eval '[ "$(grep -Ex "RT2_STAGE=helpers|HOSTS=3|BUDGET_USD=.6.00." "$Q"/st/art2-rrt2-*.state | wc -l | tr -d " ")" = 3 ]'
long=$(printf 'b%.0s' {1..63})
launch RESULTS_BUCKET="$long"; t "launch: with a bucket name of 63 characters the user data is under EC2's 16384 bytes" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ] && grep -q "RESULTS_BUCKET=$long " "$Q/ud-2" && [ "$(wc -c < "$Q/ud-2")" -lt 16384 ]'
launch SEED=4; t "launch: a repeat has three orders that no host had" seeded "$mine" 4

# ---- launch: what starts no host ----
launch HOSTS=4; t "launch: four hosts are refused" no_host "HOSTS=4 is not the registered 3"
launch BUDGET_USD=6.01; t "launch: more than 6.00 dollars are refused" no_host "BUDGET_USD=6.01 is above the registered 6.00"
launch RT2_STAGE=helper; t "launch: another stage name is refused" no_host "RT2_STAGE=helper is not latency"
for s in 0 1 2 3; do launch SEED=$s; t "launch: SEED=$s starts no host" no_host "SEED=$s gives a host an order"; done
launch MAX_RUN_MIN=261; t "launch: a deadline that leaves too little time starts no host" no_host "$less 261 min"
launch RUNS=29; t "launch: 29 runs start no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUNS=29 (registered: 30)"
sed -i.bak 's/^## Amendment A29:/## A29:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; save "no A29"
launch; t "launch: refused while the page has no A29" no_host "has no Amendment A29"
cp docs/round3-registration.md "$R/docs/"; save "A29"
# the rule is fixed before the run: the scorer has to be in the commit, not only in the checkout
S=scripts/helpers_verdict.py; cp "$R/$S" "$Q/scorer"; rm "$R/$S"; save "no scorer"
launch; t "launch: refused without a scorer" no_host "REFUSED: $S is not the one in "
cp "$Q/scorer" "$R/$S"; launch; t "launch: refused with a scorer that is not in the commit" no_host "REFUSED: $S is not the one in "
rm "$R/$S"; launch RT2_STAGE=rivals; t "launch rivals: as before, three hosts, and it needs no such scorer" seeded "rivals/spawn wake timer1ms echo64/15/2/932" 1
cp "$Q/scorer" "$R/$S"; save "scorer"
for f in configs/rt2/helpers.trials configs/rt2/helpers-aa.trials; do   # committed, so only the generator can tell
  sed -i.bak '/^smol-old-aa|/d' "$R/$f"; rm "$R/$f.bak"; save "changed $f"; launch
  t "launch: refused with a committed $f that rt2_trials.py does not write" no_host "rt2_trials.py"
  cp "$f" "$R/$f"; save "as before"
done
for f in $S scripts/knob_sweep.sh scripts/round2_verdict.py scripts/rt2_trials.py scripts/round2_host_tune.sh scripts/round2_pick_cpus.sh scripts/round2_user_data.sh scripts/round2_launch.sh docs/round3-registration.md; do
  echo "# changed and not committed" >> "$R/$f"; launch
  t "launch: refused with a $f that is not the one in the commit" no_host "REFUSED: $f is not the one in "
  g checkout -q -- "$f"
done
# the hosts build the commit, so a checkout with another source is refused: a changed file, a new one, and a commit that is not the head
other="src/ or a Cargo or toolchain file is not the one in"
for f in src/rt2/mod.rs Cargo.toml Cargo.lock rust-toolchain.toml src/rt2/new.rs; do
  echo "# 2" >> "$R/$f"; launch; t "launch: refused when $f is not the committed one" no_host "$other"
  rm "$R/$f"; g checkout -q -- src Cargo.toml Cargo.lock rust-toolchain.toml
done
old=$(g rev-parse HEAD); echo 3 > "$R/src/rt2/mod.rs"; g add -A; g commit -qm "not pushed"
launch; t "launch: refused when the commit is on no branch of origin, which the hosts clone" no_host "is on no branch of origin"
g push -q origin HEAD:refs/heads/main
launch GIT_SHA="$old"; t "launch: refused when the commit is an older one than the source here" no_host "$other"
launch; t "launch: with the files of the commit again, three hosts" seeded "$mine" 1
exit $bad

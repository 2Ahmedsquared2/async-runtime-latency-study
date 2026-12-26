#!/usr/bin/env bash
# Amendment A25: RT2_STAGE=rivals in scripts/round2_launch.sh. The numbers, the time a host needs, the seeds, and that the hosts build what this checkout holds.
# Runs on a Mac or Linux. plan needs no credentials and no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE RUST_VERSION GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/rivals-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin" "$Q/ec2"; bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"; chmod +x "$Q/bin/aws"; export PATH="$Q/bin:$PATH"
plan() { rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" ROUND=rt2 RT2_STAGE=rivals "$@" bash scripts/round2_launch.sh plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out" && grep -q "$1" "$Q/err"; }

# ---- plan. 22 trials x (3 x 11 s + 31 s) + 5 x 31 s = 1563 s a round, x 15 runs x 2 passes = 46890 s; 3 hosts x 13.025 h x $0.357 = $13.95 ----
# a host: 2,790 runs x 2.2115 s above warmup and measuring (A22's latency stage) + 179 s = 53,239 s, 888 min; 18.50 x 54 / (0.357 x 3) = 932 min
plan
t "plan: 3 hosts, 15 runs, both passes, \$18.50, no deviation or warning, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err" &&
  grep -Eq "^PLAN run_id=art2-rrt2-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=3 rate=.0.357/.* cap=.18.50 total .* runs/cell=15\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/rivals.trials trials=27 workloads=\"spawn wake timer1ms echo64\" reps=15 phases=2 est_s_per_host=46890 est_cost_usd=13.95 .* max_run_min=932\$" "$Q/out"'
t "plan: says how long a host needs with its build" grep -q "^HOST TIME expected_min=888 with the builds, max_run_min=932\$" "$Q/out"
t "plan: the page has the numbers that the launcher prints" eval 'sed -n "/^## Amendment A25:/,/^## /p" docs/round3-registration.md | tr "\n" " " | grep -q "2,790 runs and 46,890 s .*The limit is .18.50 .*about 887 minutes a host.*.18.50 gives 932"'
less="fewer than 30 are left before the deadline of"
plan MAX_RUN_MIN=918; t "plan: a deadline with 30 minutes to spare is taken" eval '[ $rc = 0 ]'
plan MAX_RUN_MIN=917; t "plan: a deadline with 29 minutes to spare is refused" refused "needs about 888 min with its builds, and $less 917 min"
plan BUDGET_USD=16.90; t "plan: the budget of A22 leaves a host too little time" refused "$less 852 min"
plan RUNS=16; t "plan: one more run of each does not fit" refused "$less 932 min"
plan RUNS=14; t "plan: other runs are named a deviation" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round rt2: RUNS=14 (registered: 15)" "$Q/err"'
plan RUST_VERSION=1.80.0; t "plan: another compiler is named a deviation" grep -qxF "DEVIATION from the registration, round rt2: RUST_VERSION=1.80.0 (registered: 1.88.0)" "$Q/err"
plan BUDGET_USD=18.51; t "plan: more than 18.50 dollars are refused" refused "above the registered 18.50"
for h in 2 4; do plan HOSTS=$h; t "plan: $h hosts are refused" refused "HOSTS=$h is not the registered 3"; done
plan INSTANCE_TYPE=c7i.4xlarge; t "plan: another machine type is refused" refused "INSTANCE_TYPE=c7i.4xlarge is not the registered"
# the three hosts of the first launch have the seeds 1, 2 and 3
for s in 0 1 2 3; do plan SEED=$s; t "plan: SEED=$s, with an order that a host of the first launch had, is refused" refused "SEED=$s gives a host an order"; done
plan SEED=4; t "plan: SEED=4 is taken and is no deviation" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ]'
for s in latency t2o main; do w=(); [ $s != main ] || w=(WORKLOADS=wake); plan RT2_STAGE=$s SEED=1 ${w[@]+"${w[@]}"}; t "plan $s: as before, with no such line and no such refusal" eval '[ $rc = 0 ] && ! grep -q "expected_min=888" "$Q/out"'; done
t "the committed trials files are what scripts/rt2_trials.py writes" python3 scripts/rt2_trials.py check rivals
t "host table: the stage has its folder and its trials file" eval '
  [ "$(ROUND=rt2 RT2_STAGE=rivals bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" scripts/round2_user_data.sh); echo \$ROUND_DIR \$TRIALS_FILE")" = "rt2-rivals configs/rt2/rivals.trials" ]'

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
launch() { rm -f "$Q"/ud-*; : > "$Q/aws.log"; rc=0; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RETRY_S=1 AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes ROUND=rt2 RT2_STAGE=rivals \
  GIT_SHA="$(g rev-parse HEAD)" "$@" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
hosts() { ls "$Q" | grep -c '^ud-' || true; }
gets() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\$ROUND/\${RT2_STAGE:-}/\$WORKLOADS/\$RUNS/\$PHASES/\$MAX_RUN_MIN/\$HOST_INDEX/\$SEED/\${MEASURE_S:-}/\${MEASURE_S_timer1ms:-}/\$GIT_SHA\""; }
seeded() { [ $rc = 0 ] && [ "$(hosts)" = 3 ] && for i in 0 1 2; do [ "$(gets $i)" = "rt2/rivals/spawn wake timer1ms echo64/15/2/932/$i/$((i+$1))/10/30/$(g rev-parse HEAD)" ] || return 1; done; }
no_host() { [ $rc != 0 ] && [ "$(hosts)" = 0 ] && [ ! -s "$Q/aws.log" ] && grep -q "$1" "$Q/err"; }
launch
t "launch: three hosts, each with the stage, its own seed, the deadline of \$18.50 and the commit" seeded 1
t "launch: the user data has 512 bytes left of EC2's 16384" eval '[ "$(wc -c < "$Q/ud-0")" -le 15872 ]'
t "launch: prints its commit" grep -qx "commit $(g rev-parse HEAD)" "$Q/out"
t "launch: every host ends itself, by terminating, at its deadline" eval '[ "$(grep -c "^ec2 run-instances .*--instance-initiated-shutdown-behavior terminate " "$Q/aws.log")" = 3 ]'
t "launch: the state file has the stage, for collect" eval 'grep -qx RT2_STAGE=rivals "$Q"/st/art2-rrt2-*.state'
launch SEED=4; t "launch: a repeat has three orders that no host had" seeded 4
launch SEED=2; t "launch: SEED=2 starts no host" no_host "SEED=2 gives a host an order"
launch RUNS=14; t "launch: 14 runs start no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUNS=14 (registered: 15)"
launch MAX_RUN_MIN=917; t "launch: a deadline that leaves too little time starts no host" no_host "$less 917 min"
sed -i.bak 's/^## Amendment A25:/## A25:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; save "no A25"
launch; t "launch: refused while the page has no A25" no_host "Amendment A25"
cp docs/round3-registration.md "$R/docs/"; save "A25"
for f in configs/rt2/rivals.trials configs/rt2/rivals-aa.trials; do   # committed, so only the generator can tell
  sed -i.bak '/^rt2-aa|/d' "$R/$f"; rm "$R/$f.bak"; save "changed $f"; launch
  t "launch: refused with a committed $f that rt2_trials.py does not write" no_host "rt2_trials.py"
  cp "$f" "$R/$f"; save "as before"
done
for f in scripts/knob_sweep.sh scripts/round2_verdict.py scripts/rt2_trials.py scripts/round2_user_data.sh; do
  echo "# changed and not committed" >> "$R/$f"; launch
  t "launch: refused with a $f that is not the one in the commit" no_host "REFUSED: $f is not the one in "
  g checkout -q -- "$f"
done
# the hosts build the commit, so a checkout with another source is refused: a changed file, a new one, and a commit that is not the head
other="src/ or a Cargo or toolchain file is not the one in"
for f in src/rt2/mod.rs Cargo.toml Cargo.lock rust-toolchain.toml src/rt2/new.rs; do
  echo "# 2" >> "$R/$f"; launch; t "launch: refused when $f is not the committed one" no_host "$other"
  launch RT2_STAGE=t2o; t "launch t2o: as before with another $f" eval '[ $rc = 0 ] && ! grep -q "^commit " "$Q/out"'
  rm "$R/$f"; g checkout -q -- src Cargo.toml Cargo.lock rust-toolchain.toml
done
old=$(g rev-parse HEAD); echo 3 > "$R/src/rt2/mod.rs"; save newer
launch GIT_SHA="$old"; t "launch: refused when the commit is an older one than the source here" no_host "$other"
launch; t "launch: with the files of the commit again, three hosts" seeded 1
exit $bad

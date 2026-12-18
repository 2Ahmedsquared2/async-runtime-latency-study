#!/usr/bin/env bash
# ROUND=next in scripts/round2_launch.sh (the screening-next passes, configs/screening-next/passes): plan, cap, header, status, collect, drift,
# and a GOLDEN comparison: the launcher of OLD_REF (default origin/main) against this one for every other ROUND, byte for byte.
# Runs on a Mac or Linux in a copy of the repository with a fake `aws`. It never reaches AWS. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET RETRY_S \
  ROUND1_REPORT ROUND2_REPORT ROUND3_RUN ROUND4_RUN AWS_PROFILE AWS_DEFAULT_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_IGNORE_CONFIGURED_ENDPOINT_URLS
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
OLD_REF=${OLD_REF:-origin/main}
Q=$(mktemp -d "${TMPDIR:-/tmp}/next-launch.XXXXXX"); export Q; trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin" "$Q/st" "$Q/repo" "$Q/s3"
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

# Fake EC2 and S3: the user-data of each host goes to $Q/ud-<n>; a download is a copy of $Q/s3.
cat > "$Q/bin/aws" <<'A'
#!/bin/bash
echo "$*" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  "ec2 describe-instances") echo i-found ;;
  "ec2 terminate-instances") ;;
  "s3 ls") ;;
  "s3 cp") mkdir -p "$5"; cp -R "$Q/s3/." "$5" ;;
  *) exit 99 ;;
esac
A
printf '#!/bin/sh\nexit 0\n' > "$Q/bin/sleep"; chmod +x "$Q/bin/aws" "$Q/bin/sleep"; export PATH="$Q/bin:$PATH"
[ "$(command -v aws)" = "$Q/bin/aws" ] || { echo "the fake aws is not first on PATH"; exit 1; }

# The old launcher, from the commit named by OLD_REF, goes beside the new one: the same folder, so that both work on the same files.
git show "$OLD_REF:scripts/round2_launch.sh" > "$Q/old.sh" || { echo "no $OLD_REF:scripts/round2_launch.sh"; exit 1; }
R=$Q/repo; cp -R scripts configs "$R/"; cp "$Q/old.sh" "$R/scripts/round2_launch_old.sh"; L=$R/scripts/round2_launch.sh; OLD=$R/scripts/round2_launch_old.sh
B=target/release/async-runtime-latency
# Made-up trials files of rounds 1 and 2: the golden comparison must not depend on the real ones.
printf '%s\n' '# made up' "a|$B|tokio-knob|A=1" "b|$B|smol|" "c|target/release/other|smol|" > "$R/configs/round1/screening.trials"
printf '%s\n' '# made up' "a|$B|tokio-knob|A=1" "b|$B|smol|" "u|$B|uring-fixed|" > "$R/configs/round2/trials"
# The passes file of ROUND=next and its trials files are this test's own fixtures too (same reason: the registered passes change with every round, PR 102 cut
# five passes to two and this test failed on the Linux check host). Five passes, with the trial counts that give the estimates below: 3, 6, 3, 5 trials.
sn=$R/configs/screening-next; rm -rf "$sn"; mkdir -p "$sn"
mk() { local f=$1 n=$2 i; shift 2; : > "$sn/$f.trials"; for ((i=1; i<=n; i++)); do echo "t$i|$B|tokio-knob|" >> "$sn/$f.trials"; done; }
mk screening 3; mk compio-event-interval 6; mk glommio-preempt 3; mk idle-only 5
cat > "$sn/passes" <<'P'
# fixture passes: label|trials file|WORKLOADS|settings
aws-next-tokio|configs/screening-next/screening.trials|spawn wake timer1ms echo64|
aws-next-compio|configs/screening-next/compio-event-interval.trials|spawn|
aws-next-glommio|configs/screening-next/glommio-preempt.trials|echo64|TRIAL_GRACE_S=15
aws-unpinned|configs/screening-next/idle-only.trials|spawn wake timer1ms echo64|
aws-idleonly|configs/screening-next/idle-only.trials|spawn wake timer1ms echo64|TUNE_ONLY=idle
P
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main; SHA=$(g rev-parse HEAD)

reset() { rm -f "$Q"/ud-* "$Q"/st/*.state; : > "$Q/aws.log"; }
run() { local verb=$1; shift; rc=0; env STATE_DIR="$Q/st" "$@" bash "$L" "$verb" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
launch() { run launch AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes GIT_SHA="$SHA" "$@"; }
run_id() { sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' "$Q/out"; }
header() { sed -n 2p "$Q/ud-$1" 2>/dev/null || true; }
refused() { [ "$rc" = 1 ] && [ ! -s "$Q/aws.log" ] && grep -q '^REFUSED' "$Q/err" && grep -Eq -- "$1" "$Q/err"; }
P=configs/screening-next/passes

# ---- the plan: one PASS line per pass, then the estimate ----
reset; run plan ROUND=next
t "plan next: run id, tag, two hosts, one phase, ten runs, the 30 s timer" eval '[ $rc = 0 ] && [[ "$(run_id)" =~ ^art2-rnext-[0-9]+-[0-9]+$ ]] && grep -q "Key=round,Value=next}" "$Q/out" &&
  grep -q "^PLAN .* hosts=2 .* runs/cell=10\$" "$Q/out" && grep -q "^ESTIMATE trials_file=$P .* reps=10 phases=1 est_s_per_host=9310 est_cost_usd=1.85 " "$Q/out"'
n=0; for c in aws-next-tokio:1920 aws-next-compio:660 aws-next-glommio:330 aws-unpinned:3200 aws-idleonly:3200; do n=$((n+1)); l=${c%:*}; s=${c#*:}
  t "plan next: PASS line $n is $l, $s s" eval '[ "$(grep "^PASS " "$Q/out" | sed -n ${n}p | cut -d" " -f2)" = "label=$l" ] && grep "^PASS " "$Q/out" | sed -n ${n}p | grep -q " est_s=$s\$"'
done
t "plan next: five PASS lines, the settings of two of them, no aws call" eval '[ "$(grep -c "^PASS " "$Q/out")" = 5 ] && grep "^PASS label=aws-next-glommio " "$Q/out" | grep -q "TRIAL_GRACE_S=15" &&
  grep "^PASS label=aws-idleonly " "$Q/out" | grep -q "TUNE_ONLY=idle" && [ ! -s "$Q/aws.log" ]'
t "plan next: the PASS lines name the trials file and the workloads of each pass" eval 'grep "^PASS label=aws-next-compio " "$Q/out" | grep -q "trials_file=configs/screening-next/compio-event-interval.trials .*workloads=\"spawn\"" &&
  grep "^PASS label=aws-unpinned " "$Q/out" | grep -q "workloads=\"spawn wake timer1ms echo64\""'
reset; run plan ROUND=next BUDGET_USD=1
t "plan next: refused at BUDGET_USD=1 (the estimate does not fit the cap)" refused "does not fit"
reset; run plan ROUND=next PHASES=2
t "plan next: PHASES=2 is refused" refused 'PHASES=2'
reset; launch ROUND=next PHASES=2
t "launch next: PHASES=2 is refused, nothing started" eval 'refused "PHASES=2" && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ]'
# the rate sets the deadline and the budget guard: HOURLY_USD=0.05 would run ~7 times longer than the cap allows
for h in 0.05 0.1 1; do
  reset; run plan ROUND=next HOURLY_USD=$h; t "plan next: HOURLY_USD=$h is refused" refused "HOURLY_USD=$h .*0[.]357"
  reset; launch ROUND=next HOURLY_USD=$h; t "launch next: HOURLY_USD=$h is refused, nothing started" eval 'refused "HOURLY_USD=$h .*0[.]357" && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ]'
done
reset; run plan ROUND=next INSTANCE_TYPE=c7i.48xlarge HOURLY_USD=0.357; t "plan next: another instance type is refused even with the registered rate" refused "INSTANCE_TYPE=c7i.48xlarge .*c7i.2xlarge"
reset; launch ROUND=next INSTANCE_TYPE=c7i.48xlarge HOURLY_USD=0.357; t "launch next: another instance type is refused, nothing started" eval 'refused "INSTANCE_TYPE=c7i.48xlarge .*c7i.2xlarge" && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ]'
reset; run plan ROUND=next HOURLY_USD=0.357; t "plan next: HOURLY_USD=0.357 given by hand is fine" eval '[ $rc = 0 ]'
reset; run plan ROUND=next PHASES=1 HOSTS=1
t "plan next: PHASES=1 and HOSTS=1 given by hand are fine" eval '[ $rc = 0 ] && grep -q "^PLAN .* hosts=1 " "$Q/out"'

# ---- launch, status, collect ----
reset; launch ROUND=next; ID=$(run_id)
t "launch next: two hosts, the header has ROUND=next, PHASES=1 and the 30 s timer, and no TUNE_ONLY" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] && header 0 | grep -q " ROUND=next PHASES=1 " &&
  header 1 | grep -q " ROUND=next PHASES=1 " && header 1 | grep -q "MEASURE_S_timer1ms=.30." && ! header 0 | grep -q TUNE_ONLY && ! header 1 | grep -q TUNE_ONLY'
t "launch next: the state file holds the round and one phase" eval 'grep -qx "ROUND=next" "$Q/st/${ID:-none}.state" && grep -qx "PHASES=1" "$Q/st/${ID:-none}.state"'
run status RUN_ID="$ID"; t "status next" eval '[ $rc = 0 ] && grep -qx "done_hosts=2/2" "$Q/out"'
pack=$Q/pack; mkdir -p "$pack/results/screening-next"; echo x > "$pack/results/screening-next/index.csv"; touch "$Q/s3/DONE"; tar czf "$Q/s3/phase1.tgz" -C "$pack" results
run collect RUN_ID="$ID"; t "collect next: into results/screening-next/<run id>, one phase is enough" eval '[ $rc = 0 ] && [ -s "$R/results/screening-next/$ID/host-1/phase1.tgz" ] && [ "$(cat "$R/results/screening-next/$ID/hosts_launched")" = 2 ]'
run teardown RUN_ID="$ID" AWS_REGION=r; t "teardown next" eval '[ $rc = 0 ] && grep -q "^terminated $ID" "$Q/out"'

# ---- the run id and the host role: uploads are allowed only under art2-r*, and no old round may own the id ----
# The host role lets s3:PutObject only on a key that starts art2-r, so a run id that does not start so fails its first upload.
t "run id next: starts art2-r (the upload pattern of the host role)" eval '[[ "$ID" == art2-r* ]]'
t "run id next: is not the id of an old round (art2-r<digit>-, art2-cmp-)" eval '[[ "$ID" != art2-r[0-9]-* && "$ID" != art2-cmp-* ]]'
t "run id next: the state file and the user-data header carry the same id" eval 'grep -qx "RUN_ID=$ID" "$Q/st/$ID.state" && header 0 | grep -q "RUN_ID=$ID "'
for r in art2-next-1-1 art2-r6-1-1 art2-rnext-1-1x art2-rnext-1 art2-rnext--1-1 art2-rnext2-1-1 xart2-rnext-1-1 'art2-rnext-*-1'; do
  reset; run teardown RUN_ID="$r" AWS_REGION=r; t "teardown: the run id '$r' is refused" eval '[ $rc = 64 ] && [ ! -s "$Q/aws.log" ] && grep -q "^bad RUN_ID:" "$Q/err"'
done
reset; run status RUN_ID=art2-rnext-9-9; t "status: an unknown art2-rnext run id gets as far as the state file" eval '[ $rc = 1 ] && grep -q "^no state " "$Q/err"'

# ---- the files of the commit: the host measures GIT_SHA, so each file that decides what is measured must be the one checked here ----
no_host() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] && grep -qxF -- "REFUSED: $1 is not the one in $SHA; commit and push it" "$Q/err"; }
for f in $P configs/screening-next/screening.trials configs/screening-next/compio-event-interval.trials configs/screening-next/glommio-preempt.trials configs/screening-next/idle-only.trials \
  scripts/round2_user_data.sh scripts/round2_launch.sh scripts/knob_sweep.sh scripts/round2_host_tune.sh; do
  cp "$R/$f" "$Q/keep"; echo "# changed" >> "$R/$f"; reset; launch ROUND=next; t "launch next: refuses a changed $f" no_host "$f"; cp "$Q/keep" "$R/$f"
done
reset; launch ROUND=next; t "launch next: the unchanged files go through" eval '[ $rc = 0 ]'

# ---- the settings field takes TRIAL_GRACE_S=<n> and TUNE_ONLY=idle, nothing else ----
cp "$R/$P" "$Q/keep"
for s in 'FOO=1' 'TRIAL_GRACE_S=' 'TRIAL_GRACE_S=x' 'TRIAL_GRACE_S=15;id' 'TUNE_ONLY=all' 'PIN_CPUS=0-1' 'TRIAL_GRACE_S=15 FOO=1' 'TRIAL_GRACE_S=15|more'; do
  { grep -v '^aws-idleonly|' "$Q/keep"; echo "aws-idleonly|configs/screening-next/idle-only.trials|spawn|$s"; } > "$R/$P"; reset; run plan ROUND=next
  t "plan next: refuses the setting '$s'" refused "setting"
done
i=configs/screening-next/idle-only.trials
for r in "aws-unpinned|$i|spawn|" 'aws-x|idle-only.trials|spawn|' "aws-x|configs/screening-next/../screening-next/idle-only.trials|spawn|" 'aws-x|configs/screening-next/missing.trials|spawn|' "aws-x|$i|spa;wn|" "aws-x|$i||" "aws-x|$i|spawn" "Aws X|$i|spawn|"; do
  { cat "$Q/keep"; echo "$r"; } > "$R/$P"; reset; run plan ROUND=next; t "plan next: refuses the pass line '$r'" refused "$P"
done
# One strict rule for a passes line, the same one in round2_user_data.sh (round2_next_host.sh has these lines too): blank or comment only when empty or the first
# character is #; label aws-[a-z0-9-]+; a *.trials file of configs/screening-next; WORKLOADS from spawn wake timer1ms echo64; settings TRIAL_GRACE_S=<1 to 4 digits> and TUNE_ONLY=idle.
# Each bad line is refused at plan and at launch, and nothing is started.
bad_line() {
  { cat "$Q/keep"; printf '%s\n' "$1"; } > "$R/$P"
  reset; run plan ROUND=next; t "plan next: refuses the bad line '$1'" refused "^REFUSED: $P, "
  reset; launch ROUND=next; t "launch next: refuses the bad line '$1', nothing started" eval 'refused "^REFUSED: $P, " &&[ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ]'
}
bad_line ' # retired: aws-old|configs/round1/screening.trials|spawn|TRIAL_GRACE_S=1x'
bad_line '   '
bad_line $'\t# a tab before the comment'
bad_line ' '
while IFS= read -r r; do bad_line "$r"; done <<EOF
retired-x|$i|spawn|
aws-|$i|spawn|
aws-X|$i|spawn|
aws-x|configs/round1/screening.trials|spawn|
aws-x|configs/screening-next/passes|spawn|
aws-x|$i|spawn foo|
aws-x|$i|spawn  wake|
aws-x|$i|spawn|TRIAL_GRACE_S=1x
aws-x|$i|spawn|TRIAL_GRACE_S=12345
aws-x|$i|spawn|TUNE_ONLY=idle FOO=1
aws-x|$i|spawn|TUNE_ONLY=idle  TRIAL_GRACE_S=5
EOF
cp "$Q/keep" "$R/$P"

# ---- GOLDEN: every other ROUND behaves byte for byte as it did (stdout and stderr, run id and script name normalised) ----
norm() { sed -E -e 's/art2-(r[0-9]*|cmp)-[0-9]*-[0-9]*/art2-\1-N-N/g' -e 's|user-data[.][A-Za-z0-9]+|user-data.X|g' -e 's|round2_launch_old.sh|round2_launch.sh|g' "$1"; }
golden() {   # golden NAME VERB [NAME=value ...]: the old and the new launcher get the same environment
  local name=$1 verb=$2 rco rcn; shift 2; reset
  rco=0; env STATE_DIR="$Q/st" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b "$@" bash "$OLD" "$verb" > "$Q/o.out" 2> "$Q/o.err" || rco=$?; cp "$Q/aws.log" "$Q/o.aws"; ls "$Q" > /dev/null
  ho=$(sed -n 2p "$Q"/ud-0 2>/dev/null | sed 's/RUN_ID=[^ ]*//' || true); reset
  rcn=0; env STATE_DIR="$Q/st" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b "$@" bash "$L" "$verb" > "$Q/n.out" 2> "$Q/n.err" || rcn=$?
  hn=$(sed -n 2p "$Q"/ud-0 2>/dev/null | sed 's/RUN_ID=[^ ]*//' || true)
  [ "$rco" = "$rcn" ] || echo "  (exit status old $rco, new $rcn)"; [ "$ho" = "$hn" ] || echo "  (user-data header differs)"
  for f in out err; do diff <(norm "$Q/o.$f") <(norm "$Q/n.$f") | head -4 || true; done; diff <(norm "$Q/o.aws") <(norm "$Q/aws.log") | head -4 || true
  t "golden: $name" eval '[ "$rco" = "$rcn" ] && [ -s "$Q/o.out" -o -s "$Q/o.err" ] && [ "$ho" = "$hn" ] && diff <(norm "$Q/o.out") <(norm "$Q/n.out") >/dev/null &&
    diff <(norm "$Q/o.err") <(norm "$Q/n.err") >/dev/null && diff <(norm "$Q/o.aws") <(norm "$Q/aws.log") >/dev/null'
}
golden "plan, ROUND unset" plan
golden "plan, ROUND=2" plan ROUND=2
golden "plan, ROUND=1 (refused: the made-up file names a binary the host does not build)" plan ROUND=1
# The made-up ROUND=1 file above names an unbuilt binary on purpose, so a ROUND=1 plan or launch never got past it. These cases use a second ROUND=1 file without that line.
cp "$R/configs/round1/screening.trials" "$Q/round1.unbuilt"; printf '%s\n' '# made up, built binaries only' "a|$B|tokio-knob|A=1" "b|$B|smol|" > "$R/configs/round1/screening.trials"
golden "plan, ROUND=1, built binaries only" plan ROUND=1
golden "plan, ROUND=1 with settings" plan ROUND=1 RUNS=3 HOSTS=3 MEASURE_S_timer1ms=7 PHASES=1 WORKLOADS="spawn wake"
golden "launch, ROUND=1 with the default number of hosts" launch ROUND=1 PHASES=1 RUNS=1 WORKLOADS=spawn MEASURE_S=1 CONFIRM_LAUNCH=yes GIT_SHA="$SHA"
golden "launch, ROUND=1 and its user-data header" launch ROUND=1 PHASES=1 RUNS=1 HOSTS=2 WORKLOADS=spawn MEASURE_S=1 SEED=40 CONFIRM_LAUNCH=yes GIT_SHA="$SHA"
t "golden: the ROUND=1 launch above reached two user-data headers" eval '[ "$(ls "$Q" | grep -c ^ud-)" = 2 ] && [ "$(sed -n 2p "$Q"/ud-0 | grep -c " ROUND=1 ")" = 1 ]'
cp "$Q/round1.unbuilt" "$R/configs/round1/screening.trials"
golden "plan, ROUND=2 over the budget" plan ROUND=2 BUDGET_USD=1
golden "plan, ROUND=3 (refused)" plan ROUND=3
golden "plan, ROUND=4 (refused)" plan ROUND=4
golden "plan, ROUND=5 (refused)" plan ROUND=5
# ROUND=cmp is no longer refused, so it is no golden case of the old launcher; tests/sh/round3_launch.sh covers it
golden "plan, bad ROUND" plan ROUND=6
golden "plan, bad ROUND next2" plan ROUND=next2
golden "launch, ROUND=2 and its user-data header" launch ROUND=2 RUNS=1 WORKLOADS=spawn MEASURE_S=1 CONFIRM_LAUNCH=yes GIT_SHA="$SHA"
golden "teardown, bad run id" teardown RUN_ID=art2-next-1-1x
golden "usage" nothing

[ $bad = 0 ] && echo OK-ROUND2-NEXT-LAUNCH
exit $bad

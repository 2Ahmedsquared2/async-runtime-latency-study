#!/usr/bin/env bash
# Rounds 3, 4, 5 and cmp (the comparison between runtimes) in scripts/round2_launch.sh: launch of 3, 4 and 5, and collect and report of all four; plan and launch of cmp too (run ids art2-rcmp-*, the run of round 5 needed).
# Runs on a Mac or Linux in a copy of the repository with made-up trials files, a fake `aws` and fakes of scripts/round3_trials.py, finetune_trials.py and round4_trials.py (hashed by the launcher).
# It never reaches AWS. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET RETRY_S ROUND1_REPORT ROUND2_REPORT \
  ROUND1_RUN ROUND2_RUN ROUND3_RUN ROUND4_RUN ROUND5_RUN FAILED_ROUND FAILED_RUNS FAILED_OPENED \
  AWS_PROFILE AWS_DEFAULT_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_IGNORE_CONFIGURED_ENDPOINT_URLS
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/round3.XXXXXX"); export Q; trap 'rm -rf "${Q:?}"' EXIT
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

cp -R scripts configs "$Q/repo/"; mkdir "$Q/repo/docs"; cp docs/round3-registration.md "$Q/repo/docs/"; R=$Q/repo; L=$R/scripts/round2_launch.sh
cat > "$Q/checker" <<'P'
import os, sys
Q, a, me = os.environ["Q"], sys.argv[1:], os.path.basename(sys.argv[0])
verb = "" if a[0] == "make" else f" {a[0]}"     # a script names its verb in the line
open(Q + "/checked", "a").write(" ".join(a) + "\n")
if os.path.exists(Q + "/clash"): sys.exit("made-up reason: two values of one knob")
if a[0].startswith("make"):     # writes what the test put in $Q/made.*, with a new "Made by" line; with no such file, nothing, as when no setting passed
    if os.path.exists(Q + "/no-make"): sys.exit("made-up reason: the report is INCOMPLETE")
    for o, f, mark in (("--out", "made.trials", "#"), ("--decisions", "made.decisions", "-")):
        if os.path.exists(f"{Q}/{f}"):
            with open(a[a.index(o) + 1], "x") as out: out.write(f"{mark} Made by scripts/{me}{verb} at commit new, later.\n" + open(f"{Q}/{f}").read())
P
file_of() { case $1 in cmp) echo configs/comparison/trials ;; *) echo "configs/round$1/trials" ;; esac; }
B=target/release/async-runtime-latency
maker() { case $1 in 3) echo scripts/round3_trials.py ;; *) echo scripts/finetune_trials.py ;; esac; }
verb_of() { case $1 in 3) echo make ;; 4|5) echo make-round$1 ;; cmp) echo make-comparison ;; esac; }
dec_of() { echo "$(dirname "$(file_of "$1")")/decisions.md"; }
check_of() { case $1 in 3) echo "check $(file_of 3)" ;; 4) echo "check round4 $(file_of 4) --round3-trials configs/round3/trials" ;;
  5) echo "check round5 $(file_of 5) --round3-trials configs/round3/trials --round4-trials configs/round4/trials" ;; cmp) echo "check comparison $(file_of cmp)" ;; esac; }
good() { local r f by; rm -f "${Q:?}/clash" "${Q:?}/no-make"; for r in 3 4 5 cmp; do cp "$Q/checker" "$R/$(maker $r)"; done; cp "$Q/checker" "$R/scripts/round4_trials.py"   # round4_trials.py is a file the launcher hashes for rounds 4, 5 and cmp
 
  for r in 3 4 5 cmp; do mkdir -p "$(dirname "$R/$(file_of $r)")"
    printf '%s\n' '# made up' '# contrast: tokio-x|tokio-base' '# contrast: smol-base|tokio-base' "tokio-base|$B|tokio-knob|A=1" "tokio-x|$B|tokio-knob|A=2" "smol-base|$B|smol|" "# NOT RUN (made up): smol-off|$B|smol|" > "$R/$(file_of $r)"; done
  printf '%s\n' '# made up' '# contrast: compio-aa|compio-base' "compio-base|$B|compio|" "compio-aa|$B|compio|" > "$R/$(dirname "$(file_of cmp)")/aa.trials"   # the A/A twins, beside the comparison file
  printf '%s\n' '- made up' '| tokio-x | on |' > "$Q/made.decisions"
  for r in 3 4 5 cmp; do f=$R/$(file_of $r); cp "$f" "$Q/made.trials"; by=" Made by $(maker $r)"; [ $r = 3 ] || by="$by $(verb_of $r)"
    { echo "#$by at commit old, before."; cat "$Q/made.trials"; } > "$f"; { echo "-$by at commit old, before."; cat "$Q/made.decisions"; } > "$R/$(dec_of $r)"; done; }
DEC=configs/round3/decisions.md REP1=results/round1/run/report/VERDICTS.md REP2=results/round2/run/report/VERDICTS.md
for f in $REP1 $REP2; do mkdir -p "$R/$(dirname $f)"; echo "made up" > "$R/$f"; done
good
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main; SHA=$(g rev-parse HEAD)

reset() { rm -f "$Q"/ud-* "$Q/checked" "$Q"/st/*.state; : > "$Q/aws.log"; }
run() { local verb=$1; shift; rc=0; env STATE_DIR="$Q/st" "$@" bash "$L" "$verb" > "$Q/out" 2> "$Q/err" || rc=$?; }
launch() { run launch AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes GIT_SHA="$SHA" ROUND1_REPORT=$REP1 ROUND2_REPORT=$REP2 \
  ROUND1_RUN=runs/1 ROUND2_RUN=runs/2 ROUND3_RUN=runs/3 ROUND4_RUN=runs/4 ROUND5_RUN=runs/5 "$@"; }
run_id_of_launch() { sed -n 's/^launched .* run_id=\([^ ;]*\);.*/\1/p' "$Q/out"; }
run_id() { sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' "$Q/out"; }
header() { sed -n 2p "$Q/ud-$1" 2>/dev/null || true; }
seed() { bash -c "$(header "$1"); echo \"\${SEED:-none}\""; }
deviations() { grep -c '^DEVIATION' "$Q/err" || true; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out" && grep -Eq -- "$1" "$Q/err"; }

# ---- defaults: the registered numbers of each round ----
# 3 trials x (3x(1+10) + 1+30) = 192 s per repetition and phase
for c in 3:r3:10:3840 4:r4:10:3840 5:r5:10:3840; do
  IFS=: read -r r id reps est <<< "$c"; reset; run plan ROUND=$r
  t "plan $r: run id, tag, file, reps, phases, hosts, times" eval '[ $rc = 0 ] && [[ "$(run_id)" =~ ^art2-$id-[0-9]+-[0-9]+$ ]] && grep -q "Key=round,Value=$r}" "$Q/out" &&
    grep -q "^PLAN .* hosts=2 .* runs/cell=$reps\$" "$Q/out" && grep -q "trials_file=$(file_of $r) trials=3 workloads=\"spawn wake timer1ms echo64\" reps=$reps phases=2 est_s_per_host=$est " "$Q/out"'
  t "plan $r: no deviation, no aws call, the checker saw the file" eval '[ "$(deviations)" = 0 ] && [ ! -s "$Q/aws.log" ] && [ "$(cat "$Q/checked")" = "$(check_of $r)" ]'
  reset; run plan ROUND=$r RUNS=$reps PHASES=2 HOSTS=2 MEASURE_S_timer1ms=30 WORKLOADS="spawn wake timer1ms echo64"
  t "plan $r: the registered numbers given by hand are no deviation" eval '[ $rc = 0 ] && [ "$(deviations)" = 0 ]'
done

# ---- a number that differs is named, and the plan goes on ----
reset; run plan ROUND=3 HOURLY_USD=1 RUNS=4 PHASES=1 HOSTS=1 MEASURE_S_timer1ms=240 WORKLOADS=spawn MEASURE_S=3 WARMUP_S=2 SEED=9
for d in 'HOURLY_USD=1 (registered: 0.357)' 'RUNS=4 (registered: 10)' 'PHASES=1 (registered: 2)' 'HOSTS=1 (registered: 2)' 'MEASURE_S_timer1ms=240 (registered: 30)' 'WORKLOADS=spawn (registered: spawn wake timer1ms echo64)' \
  'MEASURE_S=3 (registered: 10)' 'WARMUP_S=2 (registered: 1)' 'SEED=9 (registered: 1)'; do
  t "deviation: $d" grep -qxF "DEVIATION from the registration, round 3: $d" "$Q/err"
done
t "deviation: one line each, and no refusal" eval '[ $rc = 0 ] && [ "$(deviations)" = 9 ]'
reset; run plan ROUND=5 RUNS=30
t "deviation: round 5 is named as itself" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round 5: RUNS=30 (registered: 10)" "$Q/err"'
# the comparison (cmp): the run ids start art2-rcmp- (the host role uploads only under art2-r*), and the launch needs the run of round 5
reset; run plan ROUND=cmp
t "plan cmp: run id art2-rcmp-, tag, file, 30 runs a cell, no deviation, no aws call, the checker saw the file" eval '[ $rc = 0 ] && [[ "$(run_id)" =~ ^art2-rcmp-[0-9]+-[0-9]+$ ]] && grep -q "Key=round,Value=cmp}" "$Q/out" &&
  grep -q "^PLAN .* hosts=3 .* runs/cell=30\$" "$Q/out" && grep -q "cap=\$20 total" "$Q/out" && grep -q "trials_file=$(file_of cmp) trials=3 " "$Q/out" && [ "$(deviations)" = 0 ] && [ ! -s "$Q/aws.log" ] && [ "$(cat "$Q/checked")" = "$(check_of cmp)" ]'
for r in 1 2; do
  reset; run plan ROUND=$r RUNS=3 HOSTS=3 MEASURE_S_timer1ms=7
  t "round $r: no deviation line, no check of the trials file" eval '[ $rc = 0 ] && [ "$(deviations)" = 0 ] && [ ! -e "$Q/checked" ]'
done

# ---- launch: what the hosts get ----
for c in 3:1:1 4:1:1 5:1:1; do
  IFS=: read -r r s0 s1 <<< "$c"; reset; launch ROUND=$r
  t "launch $r: two hosts, ROUND and the 30 s timer reach them" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] && header 0 | grep -q " ROUND=$r " && header 1 | grep -q " ROUND=$r " && header 1 | grep -q "MEASURE_S_timer1ms=.30."'
  t "launch $r: seeds $s0 and $s1, each given once" eval '[ "$(seed 0)/$(seed 1)" = $s0/$s1 ] && [ "$(header 0 | grep -o " SEED=" | wc -l | tr -d " ")" = 1 ]'
  ID=$(run_id); t "launch $r: the state file holds the round" grep -qx "ROUND=$r" "$Q/st/${ID:-none}.state"
  run status RUN_ID="$ID"; t "status $r" eval '[ $rc = 0 ] && grep -qx "done_hosts=2/2" "$Q/out"'
  run teardown RUN_ID="$ID"; t "teardown $r" eval '[ $rc = 0 ] && grep -q "^terminated $ID" "$Q/out"'
done
# A deviation stops a launch, unless the registration page of the commit has the same line.
page=$R/docs/round3-registration.md
no_host() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] && grep -qF -- "$1" "$Q/err"; }
save() { g add .; g commit -qm "$1"; g push -q origin HEAD:refs/heads/main; SHA=$(g rev-parse HEAD); }
reset; launch ROUND=5 SEED=40 HOSTS=3; t "launch: refuses a deviation that the registration does not name" no_host "REFUSED: docs/round3-registration.md does not name this"
# the hourly rate sets the deadline (MAX_RUN_MIN) and the budget guard: a higher one than $0.357 is a registered number too (a lower one is refused, see the end)
for r in 3 4 5 cmp; do for h in 0.5 1; do
  reset; run plan ROUND=$r HOURLY_USD=$h
  t "plan $r: HOURLY_USD=$h is named a deviation" grep -qxF "DEVIATION from the registration, round $r: HOURLY_USD=$h (registered: 0.357)" "$Q/err"
  reset; launch ROUND=$r HOURLY_USD=$h; t "launch $r: HOURLY_USD=$h is refused before any aws call" no_host "REFUSED: docs/round3-registration.md does not name this: DEVIATION from the registration, round $r: HOURLY_USD=$h (registered: 0.357)"
done; reset; run plan ROUND=$r HOURLY_USD=0.357; t "plan $r: HOURLY_USD=0.357 given by hand is no deviation" eval '[ $rc = 0 ] && [ "$(deviations)" = 0 ]'; done
# another instance type is refused in every round, with or without a rate, before any aws call: the registration page cannot unlock it
no_type() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] && grep -q "INSTANCE_TYPE=c7i.8xlarge is not the registered c7i.2xlarge" "$Q/err"; }
for r in 3 4 5 cmp; do
  reset; run plan ROUND=$r INSTANCE_TYPE=c7i.8xlarge; t "plan $r: another instance type without HOURLY_USD is refused" no_type
  reset; launch ROUND=$r INSTANCE_TYPE=c7i.8xlarge; t "launch $r: another instance type without HOURLY_USD is refused, nothing started" no_type
  reset; launch ROUND=$r INSTANCE_TYPE=c7i.8xlarge HOURLY_USD=0.357; t "launch $r: another instance type with the rate is refused, nothing started" no_type
done
reset; launch ROUND=cmp; t "launch cmp: the default rate still launches, 3 hosts, at the registered rate" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 3 ] && grep -qx "HOURLY_USD='"'0.357'"'" "$Q/st/$(run_id_of_launch).state"'
echo "DEVIATION from the registration, round 3: SEED=40 (registered: 1)" >> "$page"; echo "DEVIATION from the registration, round 5: HOSTS=3 (registered: 2)" >> "$page"; save "another round"
reset; launch ROUND=5 SEED=40 HOSTS=3; t "launch: a line of another round does not count" no_host "DEVIATION from the registration, round 5: SEED=40 (registered: 1)"
for l in "Not so: DEVIATION from the registration, round 5: SEED=40 (registered: 1)" "DEVIATION from the registration, round 5: SEED=40 (registered: 1) was refused"; do
  echo "$l" >> "$page"; save "part of a line"
  reset; launch ROUND=5 SEED=40 HOSTS=3; t "launch: a part of a line does not count: ${l:0:9}" no_host "does not name this: DEVIATION from the registration, round 5: SEED=40 (registered: 1)"
done
echo "DEVIATION from the registration, round 5: SEED=40 (registered: 1)" >> "$page"
reset; launch ROUND=5 SEED=40 HOSTS=3; t "launch: a line that is not in the commit does not count" no_host "REFUSED: docs/round3-registration.md is not the one in $SHA"
save named
for f in configs/round1/screening.trials configs/round2/trials configs/round3/incompatible scripts/round3_trials.py scripts/round2_verdict.py scripts/round2_user_data.sh scripts/round2_launch.sh $DEC $REP1 $REP2; do
  mkdir -p "$(dirname "$R/$f")"; cp "$R/$f" "$Q/keep"; echo "# changed" >> "$R/$f"; reset; launch ROUND=3
  t "launch: refuses a changed $f" no_host "REFUSED: $f is not the one in $SHA; commit and push it"; cp "$Q/keep" "$R/$f"; done
for r in 4 5; do for f in scripts/finetune_trials.py scripts/round4_trials.py scripts/round3_trials.py configs/round3/trials $(dec_of $r) $([ $r = 4 ] || echo configs/round4/trials); do
  cp "$R/$f" "$Q/keep"; echo "# changed" >> "$R/$f"; reset; launch ROUND=$r; t "launch $r: refuses a changed $f" no_host "REFUSED: $f is not the one in $SHA; commit and push it"; cp "$Q/keep" "$R/$f"; done; done
# cmp reads the trials and the decisions of rounds 3 to 5 (the trials that name the final setups); each is the one of GIT_SHA
for f in scripts/finetune_trials.py scripts/round4_trials.py configs/round3/trials configs/round4/trials configs/round5/trials configs/round3/decisions.md configs/round4/decisions.md configs/round5/decisions.md $(dec_of cmp); do
  cp "$R/$f" "$Q/keep"; echo "# changed" >> "$R/$f"; reset; launch ROUND=cmp; t "launch cmp: refuses a changed $f" no_host "REFUSED: $f is not the one in $SHA; commit and push it"; cp "$Q/keep" "$R/$f"; done
# cmp also reads configs/screening-next/finals.md (looked up first) and the trials files beside it, once the finals file exists; each is the one of GIT_SHA
mkdir -p "$R/configs/screening-next"; echo "- tokio: made up, so tokio stops and keeps its defaults" > "$R/configs/screening-next/finals.md"; echo "tokio-base|$B|tokio-knob|A=1" > "$R/configs/screening-next/x.trials"; save finals
reset; launch ROUND=cmp; t "launch cmp: takes a committed finals file and trials file beside it" eval '[ $rc = 0 ]'
for f in configs/screening-next/finals.md configs/screening-next/x.trials; do
  cp "$R/$f" "$Q/keep"; echo "# changed" >> "$R/$f"; reset; launch ROUND=cmp; t "launch cmp: refuses a changed $f" no_host "REFUSED: $f is not the one in $SHA; commit and push it"; cp "$Q/keep" "$R/$f"; done
cp "$R/$(file_of 4)" "$Q/keep"; echo "# changed" >> "$R/$(file_of 4)"; reset; launch ROUND=5; t "launch 5: refuses a changed trials file of round 4" no_host "REFUSED: $(file_of 4) is not the one in $SHA"; cp "$Q/keep" "$R/$(file_of 4)"
for r in 4 5; do cp "$R/scripts/round2_user_data.sh" "$Q/keep"; echo "# changed" >> "$R/scripts/round2_user_data.sh"; reset; launch ROUND=$r
  t "launch $r: refuses a changed script for the host" no_host "REFUSED: scripts/round2_user_data.sh is not the one in $SHA"; cp "$Q/keep" "$R/scripts/round2_user_data.sh"; done
# the wrong round's file: the file of the other fine-tuning round is committed in its place
for r in 4 5; do o=$((9-r)); cp "$R/$(file_of $r)" "$Q/keep"; cp "$R/$(file_of $o)" "$R/$(file_of $r)"; save "the file of round $o"; reset; launch ROUND=$r
  t "launch $r: refuses the trials file of round $o" no_host "REFUSED: $(file_of $r) is not what scripts/finetune_trials.py make-round$r writes from these reports"; cp "$Q/keep" "$R/$(file_of $r)"; save back; done

# ---- the committed file is the one that make writes again: round 3 from the committed reports, round 4 and cmp from the run folders ----
made() { grep -F -- "$1 --out " "$Q/checked" | grep -q "^$(verb_of $r) "; }
reset; launch ROUND=3; t "launch 3: make gets the committed reports and the trials files of rounds 1 and 2" eval 'r=3; made "make --round1-report $REP1 --round1-trials configs/round1/screening.trials --round2-report $REP2 --round2-trials configs/round2/trials"'
reset; launch ROUND=4; t "launch 4: make-round4 gets the run of round 3 and its trials file, nothing else" eval 'r=4; made "make-round4 --round3-trials configs/round3/trials --round3-run runs/3"'
reset; launch ROUND=5; t "launch 5: make-round5 gets the run of round 4 and the trials files of rounds 3 and 4, nothing else" eval 'r=5; made "make-round5 --round3-trials configs/round3/trials --round4-run runs/4 --round4-trials configs/round4/trials"'
reset; launch ROUND=cmp
t "launch cmp: three hosts, ROUND=cmp reaches them, one seed each (SEED+i)" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 3 ] && header 0 | grep -q " ROUND=cmp " && header 2 | grep -q " ROUND=cmp " && [ "$(seed 0)/$(seed 1)/$(seed 2)" = 1/2/3 ]'
ID=$(run_id_of_launch); t "launch cmp: the run id of the hosts and of the state file is art2-rcmp-" eval '[[ "$ID" =~ ^art2-rcmp-[0-9]+-[0-9]+$ ]] && header 0 | grep -q "RUN_ID=$ID " && grep -qx "ROUND=cmp" "$Q/st/$ID.state"'
run status RUN_ID="$ID"; t "status cmp: takes the art2-rcmp- id" eval '[ $rc = 0 ] && grep -qx "done_hosts=3/3" "$Q/out"'
run teardown RUN_ID="$ID"; t "teardown cmp: takes the art2-rcmp- id" eval '[ $rc = 0 ] && grep -q "^terminated $ID" "$Q/out"'
reset; launch ROUND=cmp; t "launch cmp: finetune_trials.py make-comparison gets the run of round 5 and nothing else" eval 'r=cmp; made "make-comparison --round5-run runs/5"'
reset; launch ROUND=cmp ROUND5_RUN=; t "launch cmp: refuses without the run of round 5, and says which variable" no_host "REFUSED: set ROUND5_RUN"
reset; launch ROUND=cmp ROUND1_RUN= ROUND2_RUN= ROUND3_RUN= ROUND4_RUN=; t "launch cmp: the runs of rounds 1 to 4 are not needed" eval '[ $rc = 0 ]'
for v in ROUND1_REPORT ROUND2_REPORT; do reset; launch ROUND=3 $v=; t "launch 3: refuses without $v" no_host "REFUSED: set $v"; done
reset; launch ROUND=4 ROUND3_RUN=; t "launch 4: refuses without the finished run before it" no_host "REFUSED: set ROUND3_RUN"
reset; launch ROUND=5 ROUND4_RUN=; t "launch 5: refuses without the finished run before it" no_host "REFUSED: set ROUND4_RUN"
for r in 4 5; do reset; launch ROUND=$r ROUND1_RUN= ROUND2_RUN= ROUND$((r==4?4:3))_RUN=; t "launch $r: the runs of rounds 1 and 2 are not needed" eval '[ $rc = 0 ]'; done
reset; launch ROUND=3 ROUND1_REPORT="$R/$REP1"; t "launch 3: refuses a report that is not a path of the commit" no_host "is not the one in $SHA"
for r in 3 4 5 cmp; do M="$(maker $r) $(verb_of $r)"; T=$R/$(file_of $r) DEC=$(dec_of $r)
  reset; launch ROUND=$r; t "launch $r: another Made by line is no difference" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = $([ $r = cmp ] && echo 3 || echo 2) ]'
  touch "$Q/no-make"; reset; launch ROUND=$r; t "launch $r: refuses when make refuses, with its reason" no_host "made-up reason: the report is INCOMPLETE"; good
  rm "${Q:?}/made.trials"; reset; launch ROUND=$r; t "launch $r: refuses when make writes no trials file" no_host "REFUSED: $M writes no trials file from these reports"; good
  edits() { save edit; reset; launch ROUND=$r; t "launch $r: refuses $1" no_host "REFUSED: $2 is not what $M writes from these reports"; good; }
  sed 's/|A=2$/|/' "$T" > "$Q/x"; cp "$Q/x" "$T";               edits "a setting taken out by hand" "$(file_of $r)"
  echo '# a remark' >> "$T";                                    edits "a comment more" "$(file_of $r)"
  echo '# Made by hand' >> "$T";                                edits "a second line that begins with Made by" "$(file_of $r)"
  sed 's/| on |/| default |/' "$R/$DEC" > "$Q/x"; cp "$Q/x" "$R/$DEC"; edits "a fate changed in the decisions list" $DEC
  echo 'numbers for round 4' >> "$R/$DEC"
  if [ $r = 3 ]; then save edit; reset; launch ROUND=3; t "launch 3: text after the list that make writes is taken" eval '[ $rc = 0 ]'; good; else edits "text after the list" $DEC; fi
  rm "${R:?}/${DEC:?}"; save "no list"; good; reset; launch ROUND=$r; t "launch $r: refuses a decisions list that is not committed" no_host "REFUSED: $DEC is not the one in $SHA; commit and push it"; save back
  mkdir "$Q/tmp-$r"; reset; launch ROUND=$r TMPDIR="$Q/tmp-$r"; touch "$Q/no-make"; launch ROUND=$r TMPDIR="$Q/tmp-$r"; good; t "launch $r: leaves no temporary file" eval '[ -z "$(ls "$Q/tmp-$r")" ]'
done
reset; launch ROUND=1 PHASES=1 RUNS=1 HOSTS=2 WORKLOADS=spawn MEASURE_S=1 SEED=40; t "round 1: the same order on every host, as before" eval '[ "$(seed 0) $(seed 1)" = "40 40" ]'
reset; launch ROUND=2 RUNS=1 WORKLOADS=spawn MEASURE_S=1; t "round 2: no SEED unless it is set, as before" eval '[ $rc = 0 ] && [ "$(seed 0)" = none ]'

# ---- refusals, before any aws call ----
for r in 3 4 5; do f=$R/$(file_of $r); M=$(maker $r); after="rounds 1 and 2"; [ $r = 3 ] || after="the rounds before it"
  for verb in plan launch; do
    try() { reset; if [ $verb = plan ]; then run plan ROUND=$r; else launch ROUND=$r; fi; t "$verb $r: refuses $1" refused "$2"; good; }
    rm "$f";                                              try "a missing trials file" "has no trials file yet: write it with $M after $after are read"
    grep '^#' "$f" > "$Q/x"; cp "$Q/x" "$f";              try "a file with no active trial" 'no active trial'
    grep -v '^# contrast' "$f" > "$Q/x"; cp "$Q/x" "$f";  try "a file with no contrast" 'no line .# contrast: '
    echo '# contrast: tokio-gone|tokio-base' >> "$f";     try "a contrast of a trial that is not there" 'not an active trial.*tokio-gone'
    echo '# contrast: tokio-x|smol-off' >> "$f";          try "a contrast against a trial that is not run" 'not an active trial.*smol-off'
    echo '# contrast: tokio-x' >> "$f";                   try "a contrast with no reference" 'contrast.*tokio-x'
    touch "$Q/clash";                                     try "a file the checker refuses, with its reason" 'made-up reason'
    rm "${R:?}/${M:?}";                                   try "to go on without the checker" "$M is not there"
  done
  # The host measures the file of GIT_SHA, not the one that was checked here. Like the other checks of the commit, this one
  # comes after the plan is printed, so not `refused`: the exact message, and no aws call, host or state file.
  echo "tokio-y|$B|tokio-knob|A=3" >> "$f"; reset; launch ROUND=$r
  t "launch $r: refuses a trials file that is not the one in the commit" eval '[ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] &&
    grep -qxF "REFUSED: $(file_of $r) is not the one in $SHA; commit and push it" "$Q/err"'; good
done
# cmp also needs aa.trials, the A/A twins beside the comparison file: there at plan and launch, and the one of the commit
aa=$R/$(dirname "$(file_of cmp)")/aa.trials
for verb in plan launch; do rm "$aa"; reset; if [ $verb = plan ]; then run plan ROUND=cmp; else launch ROUND=cmp; fi
  t "$verb cmp: refuses without aa.trials" eval '[ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && grep -qF "aa.trials" "$Q/err"'; good; done
echo "# changed" >> "$aa"; reset; launch ROUND=cmp
t "launch cmp: refuses an aa.trials that is not the one in the commit" no_host "REFUSED: $(dirname "$(file_of cmp)")/aa.trials is not the one in $SHA; commit and push it"; good
for r in 6 0 33 55 r3 cmpx 3x '3;id' '3|cmp'; do reset; run plan ROUND="$r"; t "ROUND=$r is refused" eval '[ $rc = 64 ] && refused "bad ROUND"'; done
for r in art2-r6-1-1 art2-r55-1-1 art2-cmp art2-cmp-1 art2-cmp-1-1 art2-rcmp art2-rcmp-1 'art2-rcmp-*' 'art2-rcmp-1-1,art2-rcmp-2-2' art2-comparison-1-1 art2-r3 xart2-cmp-1-1; do
  reset; run teardown AWS_REGION=r RUN_ID="$r"; t "teardown refuses the run id $r" eval '[ $rc = 64 ] && [ ! -s "$Q/aws.log" ]'
done

# ---- collect, then one command for the report. The two Python scripts are stand-ins that write down how they were called ----
printf 'import os, sys\nopen(os.environ["Q"] + "/analysis", "w").write("\\n".join(sys.argv[1:] + [""]))\n' > "$R/scripts/round2_analysis.py"
printf 'import os, sys\nopen(os.environ["Q"] + "/verdict", "a").write(" ".join(sys.argv[1:]) + "\\n")\n' > "$R/scripts/round2_verdict.py"   # one line per call
args() { tr '\n' ' ' < "$Q/$1" 2>/dev/null || true; }
for c in 3:r3:round3:10 4:r4:round4:10 5:r5:round5:10 cmp:rcmp:comparison:30; do
  IFS=: read -r r id dir reps <<< "$c"; ID=art2-$id-7-7; out=results/$dir/$ID; pack=$Q/pack-$r
  rm -f "$Q/s3"/* "$Q/analysis" "$Q/verdict"; mkdir -p "$pack/results/$dir"; echo x > "$pack/results/$dir/index.csv"; touch "$Q/s3/DONE"
  for p in 1 2; do tar czf "$Q/s3/phase$p.tgz" -C "$pack" results; done
  printf 'RUN_ID=%s\nSTART=0\nHOSTS=2\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nAWS_REGION=r\nROUND=%s\nPHASES=2\n' $ID $r > "$Q/st/$ID.state"
  run collect RUN_ID=$ID; t "collect $r: into $out" eval '[ $rc = 0 ] && [ -s "$R/$out/host-1/phase2.tgz" ] && [ "$(cat "$R/$out/hosts_launched")" = 2 ]'
  rc=0; bash "$R/scripts/round2_all.sh" $out > "$Q/out" 2> "$Q/err" || rc=$?
  i=""; for h in 0 1; do for p in 1 2; do i="$i$out/unpacked/host-$h/phase$p/results/$dir/index.csv "; done; done
  aa=""; a7=""; [ $r != cmp ] || { a7="--a7 "; aa="$i--labels aws-unpinned aws-pinned --a7 --trials $(dirname "$(file_of cmp)")/aa.trials --out $out/report-aa "; }   # A7: the A/A contrasts are scored apart, in their own folder; only the comparison gets the floor, tie and host columns (--a7)
  t "report $r: the verdicts get its trials file and both labels" eval '[ $rc = 0 ] && [ "$(args verdict)" = "$i--labels aws-unpinned aws-pinned $a7--trials $(file_of $r) --out $out/report $aa" ]'
  t "report $r: the percentiles get its trials file and $reps runs" eval '[ $rc = 0 ] && [ "$(args analysis)" = "$i--reps $reps --trials $(file_of $r) --out $out/report " ]'
done
rm -f "$Q/verdict"; mkdir -p "$R/mixed/host-0" "$R/mixed/host-1" "$R/odd/host-0" "$Q/pack-odd/results/round9"; echo x > "$Q/pack-odd/results/round9/index.csv"
tar czf "$R/mixed/host-0/phase1.tgz" -C "$Q/pack-3" results; tar czf "$R/mixed/host-1/phase1.tgz" -C "$Q/pack-cmp" results; tar czf "$R/odd/host-0/phase1.tgz" -C "$Q/pack-odd" results
for c in 'mixed:more than one round' 'odd:round9'; do
  rc=0; bash "$R/scripts/round2_all.sh" ${c%%:*} > "$Q/out" 2> "$Q/err" || rc=$?
  t "report: stops, ${c#*:}" eval '[ $rc = 1 ] && grep -q "${c#*:}" "$Q/err" && [ ! -e "$Q/verdict" ]'
done

# a page that names only the type deviation unlocks no rate: the type stays refused, with HOURLY_USD=0.05 or 0.357
for r in 3 4 5 cmp; do echo "DEVIATION from the registration, round $r: INSTANCE_TYPE=c7i.8xlarge (registered: c7i.2xlarge)" >> "$page"; done; save "type deviation named"
for r in 3 4 5 cmp; do for h in 0.05 0.357; do
  reset; launch ROUND=$r INSTANCE_TYPE=c7i.8xlarge HOURLY_USD=$h; t "launch $r: a named type deviation with HOURLY_USD=$h is still refused, nothing started" no_type
done; done
reset; launch ROUND=5; t "launch 5: the default type still launches with the type deviation on the page" eval '[ $rc = 0 ]'

# a rate deviation may only go up: a lower rate stretches the deadline and the budget guard (0.000001: the guard never trips), so no page can name it.
# The page names 0.05 for round 5 and cmp, and 0.5 (a rise) for both; the low rate is refused before any aws call, the rise launches.
for r in 5 cmp; do echo "DEVIATION from the registration, round $r: HOURLY_USD=0.05 (registered: 0.357)" >> "$page"; echo "DEVIATION from the registration, round $r: HOURLY_USD=0.5 (registered: 0.357)" >> "$page"; done; save "rate deviations named"
no_low() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] && grep -qF "HOURLY_USD=$1 is below the registered 0.357" "$Q/err"; }
for r in 5 cmp; do
  reset; launch ROUND=$r HOURLY_USD=0.05; t "launch $r: HOURLY_USD=0.05 named by the page is refused, nothing started" no_low 0.05
  reset; launch ROUND=$r HOURLY_USD=0.5; t "launch $r: HOURLY_USD=0.5 named by the page is still a deviation that launches" eval '[ $rc = 0 ] && grep -qx "HOURLY_USD='"'0.5'"'" "$Q/st/$(run_id_of_launch).state"'
done
for r in 3 4 5 cmp; do for h in 0 0.000001 0.3569; do
  reset; run plan ROUND=$r HOURLY_USD=$h; t "plan $r: HOURLY_USD=$h is refused" no_low $h
  reset; launch ROUND=$r HOURLY_USD=$h; t "launch $r: HOURLY_USD=$h is refused, nothing started" no_low $h
done; done
reset; launch ROUND=5; t "launch 5: the default rate still launches with the low rate on the page" eval '[ $rc = 0 ] && grep -qx "HOURLY_USD='"'0.357'"'" "$Q/st/$(run_id_of_launch).state"'

# the budget sets the deadline (MAX_RUN_MIN) and the guard: rounds 3, 4 and 5 register $15 as cmp registers $20, so another value is a DEVIATION the page must name.
# Above $50 it is refused in every round, before any aws call, and no page line unlocks it (the largest registered budget is 20; the Article 2 total cap is 300).
for r in 3 4 5; do
  reset; run plan ROUND=$r BUDGET_USD=18; t "plan $r: BUDGET_USD=18 is named a deviation" grep -qxF "DEVIATION from the registration, round $r: BUDGET_USD=18 (registered: 15)" "$Q/err"
  reset; run plan ROUND=$r BUDGET_USD=15; t "plan $r: BUDGET_USD=15 given by hand is no deviation" eval '[ $rc = 0 ] && [ "$(deviations)" = 0 ]'
  reset; launch ROUND=$r BUDGET_USD=18; t "launch $r: BUDGET_USD=18 is refused before any aws call, the page does not name it" no_host "REFUSED: docs/round3-registration.md does not name this: DEVIATION from the registration, round $r: BUDGET_USD=18 (registered: 15)"
done
reset; run plan ROUND=cmp BUDGET_USD=25; t "plan cmp: BUDGET_USD=25 is still named against 20" grep -qxF "DEVIATION from the registration, round cmp: BUDGET_USD=25 (registered: 20)" "$Q/err"
reset; run plan ROUND=5 BUDGET_USD=200; t "plan 5: BUDGET_USD=200 is a deviation (and over the ceiling)" grep -qxF "DEVIATION from the registration, round 5: BUDGET_USD=200 (registered: 15)" "$Q/err"
no_ceiling() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ -z "$(ls "$Q" "$Q/st" | grep -E "^ud-|[.]state\$")" ] && grep -qF "BUDGET_USD=$1 is above the ceiling of 50" "$Q/err"; }
ceiling() {
  for r in 1 2 3 4 5 cmp next; do for b in 51 200 999999 999999.999999; do
    reset; run plan ROUND=$r BUDGET_USD=$b; t "plan $r: BUDGET_USD=$b is above the ceiling, refused, no aws call$1" no_ceiling $b
    reset; launch ROUND=$r BUDGET_USD=$b; t "launch $r: BUDGET_USD=$b is above the ceiling, refused, nothing started$1" no_ceiling $b
  done; done; }
ceiling ""
# no line of the page unlocks it: the page names every budget above the ceiling for every round, and the ceiling still refuses
for r in 3 4 5 cmp; do for b in 51 200 999999 999999.999999; do echo "DEVIATION from the registration, round $r: BUDGET_USD=$b (registered: $([ $r = cmp ] && echo 20 || echo 15))" >> "$page"; done; done
echo "DEVIATION from the registration, round 5: BUDGET_USD=18 (registered: 15)" >> "$page"; save "budget deviations named"
ceiling " (the page names it)"
reset; launch ROUND=5 BUDGET_USD=18; t "launch 5: BUDGET_USD=18 named by the page launches" eval '[ $rc = 0 ] && grep -qx "BUDGET_USD='"'18'"'" "$Q/st/$(run_id_of_launch).state"'
reset; launch ROUND=5; t "launch 5: the default budget still launches" eval '[ $rc = 0 ] && grep -qx "BUDGET_USD='"'15'"'" "$Q/st/$(run_id_of_launch).state"'
reset; launch ROUND=cmp; t "launch cmp: the default budget (20) still launches" eval '[ $rc = 0 ] && grep -qx "BUDGET_USD='"'20'"'" "$Q/st/$(run_id_of_launch).state"'

# ---- a collected run is not offered to git ----
for f in round1/art2-r1-1-1 round2/art2-r2-1-1 round3/art2-r3-1-1 round4/art2-r4-1-1 round5/art2-r5-1-1 comparison/art2-rcmp-1-1; do
  t "gitignore: results/$f/" git check-ignore -q --no-index "results/$f/host-0/phase1.tgz"
done
t "gitignore: no tracked result is ignored" eval '[ -z "$(git ls-files -ci --exclude-standard -- results)" ]'

[ $bad = 0 ] && echo OK-ROUND3-LAUNCH
exit $bad

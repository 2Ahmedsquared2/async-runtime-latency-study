#!/usr/bin/env bash
# The paid latency run P1 (docs/p1-registration.md): RT2_STAGE=p1 in scripts/round2_launch.sh.
# Runs on a Mac or Linux. plan needs no credentials and no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE RUST_VERSION GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/p1-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

# ---- the table and the size of what a host is started with ----
t "table: host 4 has the price of the registration, and the comment says so" eval 'grep -qx "4|c8i.2xlarge|6975P|0.375|0.42|15|1440|ordinary,quiet|off" configs/rt2/p1.hosts &&
  grep -q "^# .*0.375 for host 4 is the price of the registration" configs/rt2/p1.hosts'
# the longest header: a bucket name of 63 letters and a process id of 7 digits
{ echo "#!/bin/bash"
  echo "export RUN_ID=art2-rp1-1234567890-1234567 RUNS=16 GIT_SHA=$(printf 'a%.0s' {1..40}) RESULTS_BUCKET=$(printf 'b%.0s' {1..63}) MAX_RUN_MIN=1440 RUST_VERSION=1.88.0 HOST_INDEX=4 ROUND=rt2 PHASES=2 RT2_STAGE='p1' MEASURE_S='10' MEASURE_S_timer1ms='30' WARMUP_S='1' WORKLOADS='spawn wake timer1ms echo64' SEED='15'"
  tail -n +2 scripts/round2_user_data.sh; } > "$Q/ud"
size=$(($(wc -c < "$Q/ud")))
t "user data: $size bytes with the longest header, at least 100 under 15,872" [ "$size" -le 15772 ]

# ---- plan ----
# by hand: a block of a pass is 91 runs of 1 + 10 s and 36 of 1 + 30 s, each 2.11 s longer in truth: 91 x 13.11 + 36 x 33.11 = 2,384.97 s. 16 blocks in two passes are
# 1,271.98 min, with 25 for the builds and 30 for the order cell 1,326.98. (3 x 0.357 + 0.306 + 0.375) x 1,326.98 / 60 = $38.75; (3 x 0.357 + 2 x 0.42) x 24 = $45.86.
# Runs: 127 x 16 x 2 + 3 x 16 = 4,112.
mkdir -p "$Q/bin"; printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"; chmod +x "$Q/bin/aws"; export PATH="$Q/bin:$PATH"
run() { local at=$1 verb=$2; shift 2; rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" ROUND=rt2 RT2_STAGE=p1 "$@" bash "$at/scripts/round2_launch.sh" $verb > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
plan() { run . plan "$@"; }
said() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -e "$Q/state" ] && ! grep -Eq '^(PLAN|HOST|ESTIMATE|LIMIT)' "$Q/out" && grep -qF -- "$1" "$Q/err"; }
page_table() { awk '/^## /{on=($0=="## The hosts, line by line")} on && /^[0-9]+[|]/' "$1"; }

plan
t "plan: passes, and says nothing on stderr" eval '[ $rc = 0 ] && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err"'
t "plan: no aws call and no state" eval '[ ! -s "$Q/aws.log" ] && [ ! -e "$Q/state" ]'
t "plan: 5 hosts, 16 blocks, the limit" grep -Eqx 'PLAN run_id=art2-rp1-[0-9]+-[0-9]+ hosts=5 blocks=16 passes=2 limit=\$46\.00 total' "$Q/out"
sed -n '/^HOST /p' "$Q/out" > "$Q/hosts"
cat > "$Q/want" <<'W'
HOST 0 type=c7i.2xlarge cpu=8488C seed=11 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet idle_states=off
HOST 1 type=c7i.2xlarge cpu=8488C seed=12 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet idle_states=off
HOST 2 type=c7i.2xlarge cpu=8488C seed=13 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet idle_states=off
HOST 3 type=c6a.2xlarge cpu=7R13 seed=14 estimate=$0.306/h limit=$0.42/h max_run_min=1440 passes=ordinary,quiet idle_states=none
HOST 4 type=c8i.2xlarge cpu=6975P seed=15 estimate=$0.375/h limit=$0.42/h max_run_min=1440 passes=ordinary,quiet idle_states=off
W
t "plan: each host with its type, CPU, seed, prices, deadline and idle states" cmp "$Q/want" "$Q/hosts"
t "plan: 4,112 runs and 1,327 minutes a host, \$38.75" grep -qxF 'ESTIMATE trials_file=configs/rt2/p1.trials trials=45 runs_per_host=4112 expected_min=1327 with the builds and the order cell, est_cost_usd=38.75' "$Q/out"
t "plan: at most \$45.86, against \$46.00" grep -qxF 'LIMIT at most $45.86 when all 5 hosts run to their deadline at the limit prices, budget $46.00' "$Q/out"
# 5 x 20 GB x $0.08 a month x 24 h / 730 h = $0.26
t "plan: the disks stand in a line of their own" grep -qxF 'DISK 20 GB gp3 for each host, deleted with it: about $0.26 for all 5 in 24 hours, in neither sum above' "$Q/out"
t "plan: is a dry run" grep -q '^DRY RUN: nothing launched' "$Q/out"

# ---- no other number, by a setting ----
for v in HOSTS=4 HOSTS=6 RUNS=15 RUNS=17 PHASES=1 BUDGET_USD=45 BUDGET_USD=47 WARMUP_S=2 MEASURE_S=11 MEASURE_S_timer1ms=240 RUST_VERSION=1.89.0 \
  "WORKLOADS=spawn wake echo64" "WORKLOADS=spawn wake timer1ms echo64 echo4k"; do
  plan "$v"; t "plan: $v is refused" said "DEVIATION from the registration, round rt2: $v (registered: "; t "plan: $v: no page line can allow it" said "REFUSED: RT2_STAGE=p1: no other number is taken"
done
for v in SEED=11 SEED=16 HOURLY_USD=0.357 HOURLY_USD=0.5 MAX_RUN_MIN=1440 MAX_RUN_MIN=1441 INSTANCE_TYPE=c7i.4xlarge INSTANCE_TYPE=c6a.2xlarge; do
  plan "$v"; t "plan: $v is refused, because the table has it for each host" said "REFUSED: RT2_STAGE=p1: ${v%%=*} comes from configs/rt2/p1.hosts"
done
for v in MEASURE_S_timer100us=150 REPS_wake=24; do plan "$v"; t "plan: $v is refused" said "REFUSED: RT2_STAGE=p1: ${v%%=*} is not used"; done

# ---- one region: the prices of the table are those of us-east-1. The value can come from the private file, so no message shows it ----
region_no="REFUSED: RT2_STAGE=p1: AWS_REGION is not us-east-1"
plan AWS_REGION=us-east-1; t "plan: us-east-1 is taken" eval '[ $rc = 0 ] && cmp -s "$Q/want" <(sed -n "/^HOST /p" "$Q/out")'
for v in sa-east-1 us-east-2 us-east-10 US-EAST-1 "us-east-1 "; do plan AWS_REGION="$v"; t "plan: the region '$v' is refused" said "$region_no"; done
echo AWS_REGION=sa-east-1 > "$Q/region.env"; plan AWS_ENV_FILE="$Q/region.env"
t "plan: another region in the private file is refused too, and not shown" eval 'said "$region_no" && ! grep -q sa-east "$Q/err" "$Q/out"'

# ---- bash 3.2, which macOS has as /bin/bash: nothing is planned or started with it. This bash is newer: a copy is told that it is not ----
mkdir -p "$Q/old/docs"; cp -R scripts configs "$Q/old/"; cp docs/p1-registration.md "$Q/old/docs/"
sed 's/"${BASH_VERSINFO\[0\]}"/3/' scripts/round2_launch.sh > "$Q/old/scripts/round2_launch.sh"
run "$Q/old" plan; t "plan: bash 3 is refused" said "REFUSED: RT2_STAGE=p1: bash 4 or newer is needed"
run "$Q/old" launch CONFIRM_LAUNCH=yes AWS_REGION=us-east-1 INSTANCE_PROFILE=p RESULTS_BUCKET=b; t "launch: bash 3 is refused, before any aws call" said "REFUSED: RT2_STAGE=p1: bash 4 or newer is needed"

# with an empty format bash 3.2 leaves the old value in the variable, so status counted a line that the state file lacks as one that is there
empty_format() { grep -nE "printf -v [^ ]+ (''|\"\")" scripts/*.sh; }
t "no script empties a variable with an empty format" eval '! empty_format'

# ---- no other number, by the table: it is the page's, word for word ----
t "page: its last section has a date and the lines of the table" eval '[ "$(grep "^## " docs/p1-registration.md | tail -1)" = "## The hosts, line by line" ] &&
  sed -n "/^## The hosts, line by line/,\$p" docs/p1-registration.md | grep -Eq "^Added on 2026-12-[0-9]{2}, before any run of P1" &&
  [ "$(page_table docs/p1-registration.md)" = "$(grep -v "^#" configs/rt2/p1.hosts)" ] && [ "$(page_table docs/p1-registration.md | wc -l)" -eq 5 ]'
R=$Q/repo; H=$R/configs/rt2/p1.hosts P=$R/docs/p1-registration.md; mkdir -p "$R/docs"; cp -R scripts configs "$R/"; cp docs/p1-registration.md "$P"
run "$R" plan; t "plan: passes in a copy, so each refusal below has its one cause" [ $rc = 0 ]
# $1 what is changed, $2 its sed script, $3 the refusal; the table alone, or the page with it
back() { cp configs/rt2/p1.hosts "$H"; cp docs/p1-registration.md "$P"; }
table() { sed "$2" configs/rt2/p1.hosts > "$H"; ! cmp -s "$H" configs/rt2/p1.hosts || { echo "FAIL $1: nothing was changed"; bad=1; }
  run "$R" plan; t "table: $1 is refused" said "REFUSED: configs/rt2/p1.hosts is not the table at the end of docs/p1-registration.md"; back; }
both() { sed "$2" configs/rt2/p1.hosts > "$H"; sed "/^## The hosts, line by line/,\$ {
$2
}" docs/p1-registration.md > "$P"; [ "$(page_table "$P")" = "$(grep -v '^#' "$H")" ] || { echo "FAIL $1: the page was not changed with the table"; bad=1; }
  run "$R" plan; t "table and page: $1 is refused" said "$3"; back; }
table "a host less" '/^4|/d'
table "a host more" '$a\
5|c7i.2xlarge|8488C|0.357|0.357|16|1440|ordinary,quiet|off'
table "another type" '/^3|/s/c6a/c7a/'
table "another CPU" '/^4|/s/6975P/8573C/'
table "another estimate price" '/^4|/s/0\.375/0.37484/'
table "another limit price" '/^4|/s/0\.42/0.43/'
table "another seed" '/^0|/s/|11|/|21|/'
table "another deadline" '/^0|/s/|1440|/|1439|/'
table "one pass less" '/^3|/s/,quiet|/|/'
table "another word for the idle states" '/^0|/s/|off$/|none/'
table "two hosts in another order" '/^0|/{h;d;};/^1|/G'
both "a host less" '/^4|/d' "REFUSED: RT2_STAGE=p1: configs/rt2/p1.hosts has 4 hosts and not the registered 5"
both "a limit price that costs more than the budget" '/^4|/s/0\.42/0.43/' 'REFUSED: RT2_STAGE=p1: 5 hosts can cost $46.10 by their deadline, more than $46'
both "one pass less" '/^3|/s/,quiet|/|/' "REFUSED: RT2_STAGE=p1: line 3 of configs/rt2/p1.hosts"
# only the c6a.2xlarge with an EPYC 7R13 was seen to show no idle states (2026-12-29)
for i in 0 4; do both "a host $i that may go without idle states" "/^$i|/s/|off\$/|none/" "REFUSED: RT2_STAGE=p1: line $i of configs/rt2/p1.hosts: only a c6a.2xlarge with a 7R13 can have none"; done
both "a c6a.2xlarge with another CPU that may go without them" '/^3|/s/7R13/9R14/' "REFUSED: RT2_STAGE=p1: line 3 of configs/rt2/p1.hosts: only a c6a.2xlarge with a 7R13 can have none"
both "an unknown word for the idle states" '/^3|/s/|none$/|maybe/' "REFUSED: RT2_STAGE=p1: line 3 of configs/rt2/p1.hosts is not"
both "no word for the idle states" '/^3|/s/|none$//' "REFUSED: RT2_STAGE=p1: line 3 of configs/rt2/p1.hosts is not"
both "another deadline" '/^0|/s/|1440|/|1439|/' "REFUSED: RT2_STAGE=p1: line 0 of configs/rt2/p1.hosts"
both "a command in a line" '/^2|/s/|13|/|$(id)|/' "REFUSED: RT2_STAGE=p1: line 2 of configs/rt2/p1.hosts"
sed 's/^## The hosts, line by line/## Hosts again/' docs/p1-registration.md > "$P"; run "$R" plan; t "page: without its table nothing is planned" said "is not the table at the end of"; back
rm "$H"; run "$R" plan; t "table: none is refused" said "REFUSED: configs/rt2/p1.hosts"; back
sed '/^# awake: tokio-aa|/d' configs/rt2/p1.trials > "$R/configs/rt2/p1.trials"; run "$R" plan
t "trials: a file that scripts/rt2_trials.py does not write is refused" said "does not pass configs/rt2/p1.trials"; cp configs/rt2/p1.trials "$R/configs/rt2/"

# ---- a pretend EC2 and S3. $Q/live has a line for each host that is up: <run id> <index> <instance id> ----
mkdir -p "$Q/ec2"; cat > "$Q/ec2/aws" <<'A'
#!/bin/bash
echo "$@" >> "$Q/aws.log"; echo "${AWS_REGION:-none}" >> "$Q/regions"; all=" $* "; touch "$Q/live"
asked() { local v=${all#*Name=tag:run-id,Values=}; v=${v%% *}; while read -r run i id; do [[ $run != $v ]] || echo "$run $i $id"; done < "$Q/live"; }
case "$1 $2" in
  "ec2 describe-instances") [ -z "${NO_LOOKUP:-}" ] || exit 255
    case $all in *InstanceId*) asked | awk '{printf "%s\t", $3}' ;; *) asked | awk '{print $2 "\trunning"}' ;; esac ;;
  "ec2 terminate-instances") echo "$4" >> "$Q/ended"; awk -v id="$4" '$3!=id' "$Q/live" > "$Q/live.new"; mv "$Q/live.new" "$Q/live" ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); run=${all#*Key=run-id,Value=}; run=${run%%\}*}
    for a; do case $a in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done
    [ "$n" != "${REFUSED_AT:-}" ] || exit 254
    echo "$run $n i-$n" >> "$Q/live"
    [ "$n" != "${LOST_AT:-}" ] || exit 255; [ "$n" != "${NONE_AT:-}" ] || { echo None; exit; }; echo "i-$n" ;;
  "ssm get-parameter") [ -z "${NO_IMAGE:-}" ] || exit 255; echo ami-1 ;;
  "s3api list-objects-v2") [ -z "${NO_LISTING:-}" ] || exit 254; printf '%b\n' "${LISTED-0\tNone}" ;;
  "s3 ls") k=${3%/DONE}; [[ " ${FINISHED:-} " == *" ${k##*-} "* ]] ;;
  "s3 cp") k=${4#s3://b/art2-rp1-1-1/}; [ "$3" = --recursive ] && [ "$k" != "$4" ] || exit 99   # as the CLI: a folder with nothing in it is no error
    [ ! -d "$Q/bucket/$k" ] || cp -R "$Q/bucket/$k." "$5"; [ "$k" != "${BROKEN:-}/" ] ;;
  *) exit 99 ;;
esac
A
chmod +x "$Q/ec2/aws"
verb() { local v=$1; shift; rc=0; : > "$Q/aws.log"; : > "$Q/regions"; : > "$Q/ended"; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RETRY_S=1 "$@" bash scripts/round2_launch.sh "$v" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
ID=art2-rp1-1-1
five() { rm -f "$Q/live"; for i in 0 1 2 3 4; do echo "$ID $i i-$i"; done > "$Q/live"; echo "art2-rrt2-1-1 0 i-other" >> "$Q/live"; }
all_ended() { [ "$(sort "$Q/ended" | paste -sd' ' -)" = "i-0 i-1 i-2 i-3 i-4" ] && [ "$(cat "$Q/live")" = "art2-rrt2-1-1 0 i-other" ]; }
none_ended() { [ ! -s "$Q/ended" ] && [ "$(wc -l < "$Q/live")" -eq 6 ]; }
# $1 seconds since the launch, $2 a sed script for the state file
state() { mkdir -p "$Q/st"; printf "RUN_ID=$ID\nSTART=%s\nHOSTS=5\nHOURLY_USD='1.91100'\nBUDGET_USD='46'\nRESULTS_BUCKET=b\nAWS_REGION=r\nROUND=rt2\nPHASES=2\nRT2_STAGE=p1\n" "$(($(date +%s) - $1))" |
  sed "${2:-}" > "$Q/st/$ID.state"; five; }

# ---- status: 5 hosts cost 1.911 an hour together: 24 h are $45.86, and 46 are reached after 24.07 h ----
state 86400; verb status RUN_ID=$ID FINISHED="1 3"
t "status: 24 h in, five hosts are left alone, at the sum of their prices" eval '[ $rc = 0 ] && none_ended && grep -Eqx "spent_usd=45\.8[67][0-9]* cap_usd=46 hosts=1" "$Q/out"'
t "status: says how many are done and what each host does" eval 'grep -qx "done_hosts=2/5" "$Q/out" && [ "$(grep -c "running" "$Q/out")" = 5 ]'
state 86800; verb status RUN_ID=$ID; t "status: over \$46, all five are ended, and no other host" eval '[ $rc = 3 ] && all_ended'
state 86400 "s/1.91100/9/"; verb status RUN_ID=$ID; t "status: a higher rate in the state counts" eval '[ $rc = 3 ] && all_ended'
for s in "s/1.91100/0.357/" "s/1.91100/1.910/" "/^HOURLY_USD/d" "s/1.91100/abc/"; do
  state 86800 "$s"; verb status RUN_ID=$ID; t "status: with $s in the state it still counts 1.911" eval '[ $rc = 3 ] && all_ended'
  state 86400 "$s"; verb status RUN_ID=$ID; t "status: with $s in the state it counts no more than 1.911" eval '[ $rc = 0 ] && none_ended'
done
for s in "/^HOSTS/d" "/^START/d" "/^BUDGET_USD/d"; do state 60 "$s"; verb status RUN_ID=$ID; t "status: with $s in the state all five are ended" eval '[ $rc = 3 ] && all_ended'; done

# ---- teardown: all five by their tag, also without a state file, and never another run ----
state 60; verb teardown RUN_ID=$ID; t "teardown: ends all five by tag, and no other host" eval '[ $rc = 0 ] && all_ended && grep -qx "terminated $ID in r" "$Q/out"'
verb teardown RUN_ID=$ID; t "teardown: a second time there is nothing left" eval '[ $rc = 0 ] && [ ! -s "$Q/ended" ] && grep -qx "nothing running for $ID in r" "$Q/out"'
state 60; verb teardown RUN_ID=$ID NO_LOOKUP=1; t "teardown: a lookup that fails is no teardown" eval '[ $rc = 1 ] && none_ended && grep -q "DISCOVERY FAILED for run-id $ID" "$Q/err"'
for id in 'art2-rp1-*' art2-rp1- art2-rp1-1 'art2-rp1-1-*' art2-p1-1-1; do state 60; verb teardown RUN_ID="$id" AWS_REGION=us-east-1
  t "teardown: $id is no run, and ends nothing" eval '[ $rc = 64 ] && none_ended && [ ! -s "$Q/aws.log" ]'; done

# ---- when no state file names a region, a run of P1 is in us-east-1: in another one the answer would be "nothing running" with five hosts up ----
in_region() { [ "$(sort -u "$Q/regions")" = "$1" ]; }
# $1 what is lost: d the line, s/=.*/=/ its value, file the whole file; $2 seconds since the launch
lost() { if [ "$1" = file ]; then state "$2"; rm "$Q/st/$ID.state"; else state "$2" "/^AWS_REGION/$1"; fi; }
elsewhere() { [ $rc = 64 ] && none_ended && [ ! -s "$Q/aws.log" ] && grep -qF "REFUSED: $ID is a run of P1" "$Q/err" && ! grep -q sa-east "$Q/err" "$Q/out"; }
state 60; verb teardown RUN_ID=$ID AWS_REGION=sa-east-1; t "teardown: the region of the state file wins over a given one" eval '[ $rc = 0 ] && all_ended && in_region r'
for l in file d 's/=.*/=/'; do
  for v in AWS_REGION= AWS_REGION=us-east-1; do lost "$l" 60; verb teardown RUN_ID=$ID $v; t "teardown: no region in the state ($l), $v: ends all five in us-east-1" eval '[ $rc = 0 ] && all_ended && in_region us-east-1 && grep -qx "terminated $ID in us-east-1" "$Q/out"'; done
  for v in AWS_REGION=sa-east-1 AWS_ENV_FILE="$Q/region.env"; do lost "$l" 60; verb teardown RUN_ID=$ID $v; t "teardown: no region in the state ($l), another one by ${v%%=*}: refused, and not shown" elsewhere; done
done
for v in AWS_REGION= AWS_REGION=us-east-1; do lost d 60; verb status RUN_ID=$ID $v; t "status: no region in the state, $v: looks in us-east-1" eval '[ $rc = 0 ] && none_ended && in_region us-east-1'; done
lost 's/=.*/=/' 60; verb status RUN_ID=$ID; t "status: an empty region in the state: looks in us-east-1" eval '[ $rc = 0 ] && none_ended && in_region us-east-1'
lost d 86800; verb status RUN_ID=$ID; t "status: no region in the state, over \$46: ends all five in us-east-1" eval '[ $rc = 3 ] && all_ended && in_region us-east-1'
for v in AWS_REGION=sa-east-1 AWS_ENV_FILE="$Q/region.env"; do lost d 60; verb status RUN_ID=$ID $v; t "status: no region in the state, another one by ${v%%=*}: refused, and not shown" elsewhere; done

# ---- collect, in the copy, so that nothing lands in this checkout. A host is finished when DONE begins with exit=0 and it sent a tarball for each pass of its line in the table, or with
# exit=8: then its sweep ended itself in time, and results.tgz has the pass it was in. round2_unpack.py takes phase*.tgz only, so that file gets the name of its pass ----
state 60; cp scripts/round2_launch.sh "$R/scripts/round2_launch.sh"; C=$R/results/rt2-p1/$ID
# $1 host, $2 the first line of its DONE (none when empty), the rest the tarballs it sent. Each holds its own name, so that a renamed one is told from another
sent() { local h=$Q/bucket/host-$1 first=$2 x; shift 2; rm -rf "$h"; mkdir -p "$h" "$Q/pack/results/rt2-p1"
  [ -z "$first" ] || printf '%s\nexit=0 phase=phase1\n' "$first" > "$h/DONE"   # the lines of status.txt follow, and only the first one is the host's
  for x; do echo "$x" > "$Q/pack/results/rt2-p1/index.csv"; tar czf "$h/$x.tgz" -C "$Q/pack" results; done; }
fresh() { local h; rm -rf "$Q/bucket" "$R/results"; for h in 0 1 2 3 4; do sent $h exit=0 phase1 phase2; done; }
take() { rc=0; : > "$Q/aws.log"; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RUN_ID=$ID "$@" bash "$R/scripts/round2_launch.sh" collect > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
folders() { [ "$(cd "$C" && ls -d host-* partial-host-* 2>/dev/null | paste -sd' ' -)" = "$1" ]; }
holds() { [ "$(tar xzOf "$C/$1" results/rt2-p1/index.csv 2>/dev/null)" = "$2" ]; }
complete() { [ $rc = 0 ] && folders "host-0 host-1 host-2 host-3 host-4" && [ ! -s "$Q/err" ] &&
  grep -qxF "complete: all 5 hosts are finished; next: python3 scripts/round2_unpack.py results/rt2-p1/$ID" "$Q/out"; }
# $1 the folders that are there, $2 the hosts that are named
short() { [ $rc = 2 ] && folders "$1" && grep -qxF "NOT COMPLETE: $2" "$Q/err" && ! grep -q '^complete' "$Q/out"; }
unpack() { python3 scripts/round2_unpack.py "$C" > /dev/null 2>&1; }
score() { python3 scripts/p1_verdict.py "$C"/unpacked/host-*/phase*/results/rt2-p1/index.csv > "$Q/said" 2>&1 || true; }

fresh; take; t "collect: five finished hosts are complete" complete
t "collect: one download a host, and nothing else is asked" eval '[ "$(wc -l < "$Q/aws.log")" -eq 5 ] && [ "$(grep -c "^s3 cp --recursive s3://b/$ID/host-[0-4]/ " "$Q/aws.log")" = 5 ]'
t "collect: the scorer finds how many were launched" eval '[ "$(cat "$C/hosts_launched")" = 5 ]'

fresh; sent 1 exit=8 phase1 results; sent 2 exit=8 results; take
t "collect: a sweep that ended itself in time is a finished host, in either pass" complete
t "collect: what it left is the second pass when the first is there" eval 'holds host-1/phase1.tgz phase1 && holds host-1/phase2.tgz results && [ ! -e "$C/host-1/results.tgz" ]'
t "collect: and the first pass when nothing is there" eval 'holds host-2/phase1.tgz results && [ ! -e "$C/host-2/phase2.tgz" ] && [ ! -e "$C/host-2/results.tgz" ]'
t "collect: says so for these two, and for no other" eval '[ "$(grep "ended itself" "$Q/out")" = "host-1: its sweep ended itself before the deadline (exit=8); results.tgz is phase2.tgz here
host-2: its sweep ended itself before the deadline (exit=8); results.tgz is phase1.tgz here" ]'
t "collect, then unpack: every pass of every host, where the scorer looks" eval 'unpack && [ "$(cd "$C/unpacked" && ls -d host-*/phase*/results/rt2-p1/index.csv | cut -d/ -f1,2 | paste -sd" " -)" = "host-0/phase1 host-0/phase2 host-1/phase1 host-1/phase2 host-2/phase1 host-3/phase1 host-3/phase2 host-4/phase1 host-4/phase2" ]'
# the made-up files have no env.txt: the scorer gets as far as asking for it, so the hosts and the tarballs were right
score; t "collect, then the scorer: no host and no tarball is missing" eval 'grep -qF "host-0: its env.txt does not name its launch" "$Q/said" && ! grep -Eq "not among the files|not unpacked" "$Q/said"'
take; t "collect: a second time it is the same, beside what was unpacked" eval 'complete && holds host-1/phase2.tgz results && unpack'

fresh; sent 0 "" phase1; rm -r "$Q/bucket/host-1"; sent 3 exit=143 phase1 results; take BROKEN=host-4
t "collect: a host that still runs, one that sent nothing, one that was cut off and one that did not come down are each named" short "host-2 partial-host-0 partial-host-3" "host-0 host-1 host-3 host-4"
t "collect: and why" eval '[ "$(grep -cxE "host-0: MISSING DONE|host-1: MISSING DONE|host-3: DONE says exit=143|host-4: DOWNLOAD FAILED" "$Q/err")" = 4 ]'
t "collect: results.tgz of a host that was cut off keeps its name" eval 'holds partial-host-3/results.tgz results && [ ! -e "$C/partial-host-3/phase2.tgz" ]'
unpack || true; score
t "collect, then the scorer: these four are not among the files" [ "$(sed -n 's/^ *\(host-[0-9]\): launched or registered, and not among the files.*/\1/p' "$Q/said" | paste -sd' ' -)" = "host-0 host-1 host-3 host-4" ]
for x in 0 1 3 4; do sent $x exit=0 phase1 phase2; done; take; t "collect: complete once they are finished, and no part is left" complete

# host 3 sent everything, so only the first line of DONE can tell
for x in "" exit=1 exit=10 exit=66 exit=80 exit=143 exit=8x "exit=0 phase=phase1" "exit 0"; do fresh; sent 3 "$x" phase1 phase2; take
  t "collect: DONE with '$x' is no finished host" short "host-0 host-1 host-2 host-4 partial-host-3" host-3; done
fresh; : > "$Q/bucket/host-3/DONE"; take; t "collect: an empty DONE is no finished host" short "host-0 host-1 host-2 host-4 partial-host-3" host-3
for x in "exit=0 phase1" "exit=0 phase2" "exit=0 phase1 results" "exit=0" "exit=8 phase1" "exit=8 phase1 phase2" "exit=8 phase1 phase2 results" "exit=8 phase2 results" "exit=8"; do fresh; sent 3 $x; take
  t "collect: DONE and tarballs '$x' are no finished host" short "host-0 host-1 host-2 host-4 partial-host-3" host-3; done
fresh; : > "$Q/bucket/host-3/phase2.tgz"; take; t "collect: an empty tarball is none" short "host-0 host-1 host-2 host-4 partial-host-3" host-3

# the passes are those of the table
sed '/^3|/s/,quiet|/|/' configs/rt2/p1.hosts > "$H"
fresh; sent 3 exit=0 phase1; take; t "collect: a host with the ordinary pass alone needs no phase2.tgz" complete
sent 4 exit=0 phase1; take; t "collect: the others still do" eval '[ $rc = 2 ] && grep -qxF "NOT COMPLETE: host-4" "$Q/err"'
fresh; sent 3 exit=8 results; take; t "collect: such a host can end itself too" eval 'complete && holds host-3/phase1.tgz results'
fresh; sent 3 exit=8 phase1 results; take; t "collect: it has no second pass that could be left" short "host-0 host-1 host-2 host-4 partial-host-3" host-3
sed '/^3|/s/ordinary,quiet|/quiet|/' configs/rt2/p1.hosts > "$H"   # its first boot sends phase1.tgz all the same, without a run in it
fresh; sent 3 exit=0 phase1; take; t "collect: a host with the quiet pass alone needs phase2.tgz" short "host-0 host-1 host-2 host-4 partial-host-3" host-3; back

# refused before anything is fetched or written
none() { [ $rc = 1 ] && [ ! -s "$Q/aws.log" ] && [ ! -e "$R/results" ] && grep -qF "REFUSED: RT2_STAGE=p1: $1" "$Q/err"; }
fresh; sed '/^4|/d' configs/rt2/p1.hosts > "$H"; take; t "collect: refused with a table of four" none "configs/rt2/p1.hosts has 4 hosts, and 5 were launched"
sed '/^2|/s/ordinary,quiet|/loud|/' configs/rt2/p1.hosts > "$H"; take; t "collect: refused with a pass that does not exist" none "line 2 of configs/rt2/p1.hosts"
sed '/^0|/{h;d;};/^1|/G' configs/rt2/p1.hosts > "$H"; take; t "collect: refused with a table in another order" none "line 0 of configs/rt2/p1.hosts"
rm "$H"; take; t "collect: refused without the table" none "configs/rt2/p1.hosts cannot be read"; back
state 60 "s/HOSTS=5/HOSTS=4/"; take; t "collect: refused when the state has four hosts" none "configs/rt2/p1.hosts has 5 hosts, and 4 were launched"
for s in "s/RT2_STAGE=p1/RT2_STAGE=main/" "s/ROUND=rt2/ROUND=5/"; do state 60 "$s"; take; t "collect: refused when the state is of another round: $s" none "the state file of $ID is not one of P1"; done
rm -rf "$R/results" "$Q/bucket"

# ---- launch, in the copy. Its origin is a local folder, and the five commits that a host builds are made up there ----
cp scripts/round2_launch.sh "$R/scripts/round2_launch.sh"
mkdir -p "$R/src/rt2"; cp Cargo.toml Cargo.lock rust-toolchain.toml "$R/"; URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
save() { g add -A; g commit -qm "$1"; g push -q origin HEAD:refs/heads/main; }
echo 0 > "$R/src/rt2/mod.rs"; save start; first=$(g rev-parse HEAD); k=0
for c in $(bash scripts/p1_build.sh list | cut -d'|' -f2); do
  k=$((k+1)); echo $k > "$R/src/rt2/mod.rs"; save "build $k"; sed -i.bak "s/$c/$(g rev-parse HEAD)/" "$R/scripts/p1_build.sh"; rm "$R/scripts/p1_build.sh.bak"; done
save "the builds of the copy"; good=$(g rev-parse HEAD)
t "copy: five commits of its own" eval '[ $k = 5 ] && ! grep -qF "$(bash scripts/p1_build.sh list | cut -d"|" -f2)" "$R/scripts/p1_build.sh"'

go() { rm -f "$Q"/ud-*; rc=0; : > "$Q/aws.log"; : > "$Q/ended"; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RETRY_S=1 AWS_REGION=us-east-1 INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes \
  ROUND=rt2 RT2_STAGE=p1 "$@" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
launch() { rm -rf "$Q/st"; : > "$Q/live"; go "$@"; }   # with nothing before it
calls() { grep -c "^$1" "$Q/aws.log" || true; }
no_call() { [ $rc != 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -s "$Q/live" ] && [ ! -e "$Q/st" ] && grep -qF -- "$1" "$Q/err"; }   # refused before any aws call
no_host() { [ $rc != 0 ] && [ "$(calls 'ec2 run-instances')" = 0 ] && [ "$(calls 'ec2 terminate-instances')" = 0 ] && grep -qF -- "$1" "$Q/err"; }   # refused after it has looked
gets() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\$HOST_INDEX/\$SEED/\$MAX_RUN_MIN/\$ROUND/\$RT2_STAGE/\$RUNS/\$PHASES/\$WORKLOADS/\$WARMUP_S/\$MEASURE_S/\$MEASURE_S_timer1ms/\$RUST_VERSION/\$RESULTS_BUCKET/\$GIT_SHA\""; }
# $1 the seed of host 0
started() { local i; [ $rc = 0 ] && [ "$(calls 'ec2 run-instances')" = 5 ] && [ "$(wc -l < "$Q/live")" -eq 5 ] && [ ! -s "$Q/ended" ] || return 1
  [ "$(sed -n 's/^ec2 run-instances .*--instance-type \([^ ]*\) .*/\1/p' "$Q/aws.log" | paste -sd' ' -)" = "c7i.2xlarge c7i.2xlarge c7i.2xlarge c6a.2xlarge c8i.2xlarge" ] || return 1
  for i in 0 1 2 3 4; do [ "$(gets $i)" = "$i/$(($1+i))/1440/rt2/p1/16/2/spawn wake timer1ms echo64/1/10/30/1.88.0/b/$(g rev-parse HEAD)" ] || return 1; done; }
each() { [ "$(grep -c -- "^ec2 run-instances .*$1" "$Q/aws.log")" = 5 ]; }

launch CONFIRM_LAUNCH=no; t "launch: without the confirmation it is a plan, and no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -e "$Q/st" ] && grep -q "^DRY RUN: nothing launched" "$Q/out" && sed -n "/^HOST /p" "$Q/out" | cmp -s - "$Q/want"'
for v in AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET; do launch $v=; t "launch: without $v no aws call" no_call "$v"; done
# status, collect and teardown are not asked for a region of their own: above they work for a run in the region r
for v in sa-east-1 us-east-2; do launch AWS_REGION=$v; t "launch: in $v nothing is started, and no aws call is made" no_call "$region_no"; done
launch
t "launch: the five hosts, each with its type, its seed, 1,440 minutes and the commit" started 11
t "launch: says what it will cost first, and names its commit" eval 'grep -qF "est_cost_usd=38.75" "$Q/out" && grep -qF "LIMIT at most \$45.86" "$Q/out" && grep -qx "commit $good" "$Q/out" && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err"'
t "launch: looks for hosts that are up, then in the bucket, and only then asks for the image" [ "$(awk '{print $1, $2}' "$Q/aws.log" | head -4 | paste -sd, -)" = "ec2 describe-instances,s3api list-objects-v2,ssm get-parameter,ec2 run-instances" ]
t "launch: these two ask for every run of P1" eval 'sed -n 1p "$Q/aws.log" | grep -qF "Name=tag:run-id,Values=art2-rp1-* " && sed -n 2p "$Q/aws.log" | grep -qF -- "--bucket b --prefix art2-rp1- --delimiter / --no-paginate "'
t "launch: every host ends itself by terminating" each '--instance-initiated-shutdown-behavior terminate '
t "launch: every host has a root disk of 20 GB, gp3, that goes with it" each '--block-device-mappings DeviceName=/dev/xvda,Ebs={VolumeSize=20,VolumeType=gp3,DeleteOnTermination=true} '
run_id=$(awk 'NR==1 {print $1}' "$Q/live")
t "launch: one run id, art2-rp1-, on every host" eval '[[ $run_id =~ ^art2-rp1-[0-9]+-[0-9]+$ ]] && [ "$(cut -d" " -f1 "$Q/live" | sort -u)" = "$run_id" ] && grep -q "^launched 5 host(s) run_id=$run_id;" "$Q/out"'
t "launch: the state has the summed limit price, the budget and the stage" eval '[ "$(grep -v ^START= "$Q/st/$run_id.state" | paste -sd" " -)" = "RUN_ID=$run_id HOSTS=5 HOURLY_USD='"'1.91100'"' BUDGET_USD='"'46'"' RESULTS_BUCKET=b AWS_REGION=us-east-1 ROUND=rt2 PHASES=2 RT2_STAGE=p1" ]'
verb status RUN_ID="$run_id"; t "launch, then status: reads that state, and leaves the hosts alone" eval '[ $rc = 0 ] && [ ! -s "$Q/ended" ] && grep -Eq "^spent_usd=0\.[0-9]+ cap_usd=46 hosts=1\$" "$Q/out"'
go; t "launch: refused while the hosts of another one are up" eval 'no_host "REFUSED: RT2_STAGE=p1: hosts of another launch are up" && [ "$(wc -l < "$Q/live")" -eq 5 ]'
verb teardown RUN_ID="$run_id"; t "launch, then teardown: all five are ended" eval '[ $rc = 0 ] && [ ! -s "$Q/live" ] && [ "$(wc -l < "$Q/ended")" -eq 5 ]'
go; t "launch: refused after another one, by its state file" no_host "REFUSED: RT2_STAGE=p1: $run_id was launched before, and docs/p1-registration.md has no dated line"
launch RESULTS_BUCKET="$(printf 'b%.0s' {1..63})"
t "launch: the user data of a host, with the longest bucket name, has 512 bytes left of EC2's 16,384" eval '[ $rc = 0 ] && [ "$(wc -c < "$Q/ud-4")" -le 15872 ]'

# ---- a host that does not start ends all of them ----
undone() { [ $rc != 0 ] && [ ! -s "$Q/live" ] && [ "$(sort -u "$Q/ended" | paste -sd' ' -)" = "$1" ] && ! ls "$Q"/st/*.state > /dev/null 2>&1 && ! grep -q '^launched' "$Q/out"; }
launch REFUSED_AT=2; t "launch: the third host does not start, the two before it are ended, and no fourth is asked for" eval 'undone "i-0 i-1" && [ "$(calls "ec2 run-instances")" = 3 ]'
launch LOST_AT=2; t "launch: the third host starts and its answer is lost: it is found by its tag, and all three are ended" undone "i-0 i-1 i-2"
launch NONE_AT=4; t "launch: the fifth host starts and has no id: all five are ended" undone "i-0 i-1 i-2 i-3 i-4"
launch NO_IMAGE=1; t "launch: without the image no host is started" eval '[ $rc != 0 ] && [ "$(calls "ec2 run-instances")" = 0 ] && [ ! -e "$Q/st" ]'

# ---- one launch: another one needs a dated line for each before it, and new seeds ----
launch NO_LOOKUP=1; t "launch: refused when it cannot tell whether hosts are up" no_host "REFUSED: RT2_STAGE=p1: cannot tell whether hosts of another launch are up"
launch NO_LISTING=1; t "launch: refused when the bucket cannot be listed" no_host "REFUSED: RT2_STAGE=p1: the bucket cannot be listed"
for l in '' 'None\tNone' 'null' '1\tNone' '0\tart2-rp1-1-1/' '2\tart2-rp1-1-1/' '-1\tNone' '1000\tart2-rp1-1-1/'; do
  launch LISTED="$l"; t "launch: refused when the bucket answers '$l'" no_host "REFUSED: RT2_STAGE=p1: the listing of the bucket cannot be read"; done
launch LISTED='1\tart2-rp1-1-1/'; t "launch: refused after another one, by the bucket alone" no_host "REFUSED: RT2_STAGE=p1: art2-rp1-1-1 was launched before"
launch LISTED='1\tart2-rp1-old/'; t "launch: refused when the bucket has a folder that is no run id" no_host "left something that is no run id"
: > "$Q/file"; launch STATE_DIR="$Q/file"; t "launch: refused when the state folder is no folder" no_host "cannot be read"
# without a state file five hosts would have to be ended again, and their first files in the bucket would stand in the way of the next launch
launch CONFIRM_LAUNCH=no; mkdir -p "$Q/st"; chmod 555 "$Q/st"; go; chmod 755 "$Q/st"
t "launch: refused when the state folder cannot be written, before the first host" no_host "REFUSED: RT2_STAGE=p1: the state folder $Q/st cannot be written"
launch; t "launch: the try to write there leaves nothing behind" eval 'started 11 && [ "$(ls -A "$Q/st" | wc -l)" -eq 1 ]'
# $1 lines for the end of the page; with $2=new the seeds are 21 to 25, in the table and on the page. Committed, because the launch reads the commit
page() { local s='s/|1\([1-5]\)|1440|/|2\1|1440|/'; [ "${2:-}" = new ] || s=''; sed "$s" configs/rt2/p1.hosts > "$H"; { sed "$s" docs/p1-registration.md; printf '\n%b\n' "$1"; } > "$P"; save "another page"; }
after() { echo "another launch after $1, which had the seeds 11 12 13 14 15. The first one was stopped."; }
one='1\tart2-rp1-1-1/' dated="Added on 2026-12-30: "
page "$dated$(after art2-rp1-1-1)" new
launch LISTED="$one"; t "launch: a dated line and new seeds allow another one" started 21
launch LISTED="$one"; rm -f "$Q/live"; go LISTED="$one"; t "launch: that line does not allow a third" no_host "was launched before, and docs/p1-registration.md has no dated line"
launch LISTED='2\tart2-rp1-1-1/\tart2-rp1-2-2/'; t "launch: refused when one of two runs before it has no line" no_host "REFUSED: RT2_STAGE=p1: art2-rp1-2-2 was launched before"
launch LISTED='1\tart2-rp1-1-11/'; t "launch: a line for art2-rp1-1-1 is none for art2-rp1-1-11" no_host "REFUSED: RT2_STAGE=p1: art2-rp1-1-11 was launched before"
page "$dated$(after art2-rp1-1-1)"; launch LISTED="$one"; t "launch: refused with a dated line and the old seeds" no_host "REFUSED: RT2_STAGE=p1: another launch needs new seeds, and art2-rp1-1-1 had 11"
page "$(after art2-rp1-1-1)" new; launch LISTED="$one"; t "launch: refused with a line that has no date" no_host "has no dated line"
page "${dated}another launch after art2-rp1-1-1." new; launch LISTED="$one"; t "launch: refused with a line that does not name the seeds before" no_host "has no dated line"
back; save "the page again"; launch; t "launch: with the page as it was, the five hosts" started 11

# ---- no other number: as for plan, and before any aws call ----
for v in HOSTS=4 HOSTS=6 RUNS=15 PHASES=1 BUDGET_USD=45 BUDGET_USD=47 WARMUP_S=2 MEASURE_S=11 MEASURE_S_timer1ms=240 RUST_VERSION=1.89.0 "WORKLOADS=spawn wake echo64" SEED=11 SEED=21 \
  HOURLY_USD=0.357 MAX_RUN_MIN=1440 INSTANCE_TYPE=c6a.2xlarge MEASURE_S_timer100us=150 REPS_wake=24; do launch "$v"; t "launch: $v starts nothing" no_call "REFUSED: RT2_STAGE=p1: "; done
sed '/^4|/s/|15|/|16|/' configs/rt2/p1.hosts > "$H"; save "another table"; launch; t "launch: a table that is not the page's starts nothing, also when it is committed" no_call "is not the table at the end of"; back; save "the table again"

# ---- every file that the hosts run or that scores them is the one of the commit ----
for f in docs/p1-registration.md configs/rt2/p1.hosts scripts/{rt2_trials,p1_verdict,latency_tables,one_launch,round2_verdict,rt2_next_verdict,round2_unpack}.py \
  scripts/{p1_host,p1_build,built_from,knob_sweep,host_state,cpu_state,round2_host_tune,round2_pick_cpus,round2_user_data,round2_launch,round2_budget_guard}.sh; do
  echo "# changed and not committed" >> "$R/$f"; launch; t "launch: refused with a $f that is not the one in the commit" no_call "REFUSED: $f is not the one in $(g rev-parse HEAD)"; g checkout -q -- "$f"; done
echo "# changed" >> "$R/configs/rt2/p1.trials"; launch; t "launch: refused with trials that scripts/rt2_trials.py does not write" no_call "does not pass configs/rt2/p1.trials"; g checkout -q -- configs
t "the scorer imports no script that this list lacks" [ "$(sed -n 's/^from \([a-z0-9_]*\) import.*/\1/p' scripts/{p1_verdict,latency_tables,one_launch,round2_verdict,rt2_next_verdict}.py |
  while read -r m; do [ ! -e "scripts/$m.py" ] || echo "$m"; done | sort -u | paste -sd' ' -)" = "latency_tables one_launch round2_verdict rt2_next_verdict" ]
for f in src/rt2/mod.rs Cargo.toml Cargo.lock rust-toolchain.toml src/rt2/new.rs; do
  echo "# 2" >> "$R/$f"; launch; t "launch: refused when $f is not the committed one" no_call "src/ or a Cargo or toolchain file is not the one in"; rm "$R/$f"; g checkout -q -- src Cargo.toml Cargo.lock rust-toolchain.toml; done
launch GIT_SHA="$first"; t "launch: refused with an older commit" no_call "is not the one in $first"

# ---- the commit and the five others are on main ----
head=$(g rev-parse HEAD)
echo 9 > "$R/src/rt2/mod.rs"; g commit -qam side; side=$(g rev-parse HEAD); launch; t "launch: refused with a commit that is not pushed" no_call "$side is on no branch of origin"
g push -q origin HEAD:refs/heads/side; launch; t "launch: refused with a commit that is on another branch and not on main" no_call "REFUSED: $side is not on main of origin"
g reset -q --hard "$head"
sed -i.bak "s/^\(rt2-at229|\)[0-9a-f]*/\1$side/" "$R/scripts/p1_build.sh"; rm "$R/scripts/p1_build.sh.bak"; save "a build from the side"; launch; t "launch: refused when one of the five builds is not on main" no_call "REFUSED: $side is not on main of origin"
sed -i.bak "s/^\(rt2-at229|\)[0-9a-f]*/\1${side:0:12}/" "$R/scripts/p1_build.sh"; rm "$R/scripts/p1_build.sh.bak"; save "a short commit"; launch; t "launch: refused when one of the five is no whole commit" no_call "does not list five commits"
g checkout -q "$head" -- scripts/p1_build.sh; save "the builds again"; launch; t "launch: with everything as it was, the five hosts" started 11
exit $bad

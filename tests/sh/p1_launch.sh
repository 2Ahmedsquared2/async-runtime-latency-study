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
t "table: host 4 has the price of the registration, and the comment says so" eval 'grep -qx "4|c8i.2xlarge|6975P|0.375|0.42|15|1440|ordinary,quiet" configs/rt2/p1.hosts &&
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
HOST 0 type=c7i.2xlarge cpu=8488C seed=11 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet
HOST 1 type=c7i.2xlarge cpu=8488C seed=12 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet
HOST 2 type=c7i.2xlarge cpu=8488C seed=13 estimate=$0.357/h limit=$0.357/h max_run_min=1440 passes=ordinary,quiet
HOST 3 type=c6a.2xlarge cpu=7R13 seed=14 estimate=$0.306/h limit=$0.42/h max_run_min=1440 passes=ordinary,quiet
HOST 4 type=c8i.2xlarge cpu=6975P seed=15 estimate=$0.375/h limit=$0.42/h max_run_min=1440 passes=ordinary,quiet
W
t "plan: each host with its type, CPU, seed, prices and deadline" cmp "$Q/want" "$Q/hosts"
t "plan: 4,112 runs and 1,327 minutes a host, \$38.75" grep -qxF 'ESTIMATE trials_file=configs/rt2/p1.trials trials=45 runs_per_host=4112 expected_min=1327 with the builds and the order cell, est_cost_usd=38.75' "$Q/out"
t "plan: at most \$45.86, against \$46.00" grep -qxF 'LIMIT at most $45.86 when all 5 hosts run to their deadline at the limit prices, budget $46.00' "$Q/out"
t "plan: says that launch is not there yet" grep -q '^NOT READY: .*launch' "$Q/out"

# ---- no other number, by a setting ----
for v in HOSTS=4 HOSTS=6 RUNS=15 RUNS=17 PHASES=1 BUDGET_USD=45 BUDGET_USD=47 WARMUP_S=2 MEASURE_S=11 MEASURE_S_timer1ms=240 RUST_VERSION=1.89.0 \
  "WORKLOADS=spawn wake echo64" "WORKLOADS=spawn wake timer1ms echo64 echo4k"; do
  plan "$v"; t "plan: $v is refused" said "DEVIATION from the registration, round rt2: $v (registered: "; t "plan: $v: no page line can allow it" said "REFUSED: RT2_STAGE=p1: no other number is taken"
done
for v in SEED=11 SEED=16 HOURLY_USD=0.357 HOURLY_USD=0.5 MAX_RUN_MIN=1440 MAX_RUN_MIN=1441 INSTANCE_TYPE=c7i.4xlarge INSTANCE_TYPE=c6a.2xlarge; do
  plan "$v"; t "plan: $v is refused, because the table has it for each host" said "REFUSED: RT2_STAGE=p1: ${v%%=*} comes from configs/rt2/p1.hosts"
done
for v in MEASURE_S_timer100us=150 REPS_wake=24; do plan "$v"; t "plan: $v is refused" said "REFUSED: RT2_STAGE=p1: ${v%%=*} is not used"; done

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
5|c7i.2xlarge|8488C|0.357|0.357|16|1440|ordinary,quiet'
table "another type" '/^3|/s/c6a/c7a/'
table "another CPU" '/^4|/s/6975P/8573C/'
table "another estimate price" '/^4|/s/0\.375/0.37484/'
table "another limit price" '/^4|/s/0\.42/0.43/'
table "another seed" '/^0|/s/|11|/|21|/'
table "another deadline" '/^0|/s/|1440|/|1439|/'
table "one pass less" '/^3|/s/,quiet$//'
table "two hosts in another order" '/^0|/{h;d;};/^1|/G'
both "a host less" '/^4|/d' "REFUSED: RT2_STAGE=p1: configs/rt2/p1.hosts has 4 hosts and not the registered 5"
both "a limit price that costs more than the budget" '/^4|/s/0\.42/0.43/' 'REFUSED: RT2_STAGE=p1: 5 hosts can cost $46.10 by their deadline, more than $46'
both "one pass less" '/^3|/s/,quiet$//' "REFUSED: RT2_STAGE=p1: line 3 of configs/rt2/p1.hosts"
both "another deadline" '/^0|/s/|1440|/|1439|/' "REFUSED: RT2_STAGE=p1: line 0 of configs/rt2/p1.hosts"
both "a command in a line" '/^2|/s/|13|/|$(id)|/' "REFUSED: RT2_STAGE=p1: line 2 of configs/rt2/p1.hosts"
sed 's/^## The hosts, line by line/## Hosts again/' docs/p1-registration.md > "$P"; run "$R" plan; t "page: without its table nothing is planned" said "is not the table at the end of"; back
rm "$H"; run "$R" plan; t "table: none is refused" said "REFUSED: configs/rt2/p1.hosts"; back
sed '/^# awake: tokio-aa|/d' configs/rt2/p1.trials > "$R/configs/rt2/p1.trials"; run "$R" plan
t "trials: a file that scripts/rt2_trials.py does not write is refused" said "does not pass configs/rt2/p1.trials"; cp configs/rt2/p1.trials "$R/configs/rt2/"

# ---- launch is not built yet: with every setting it could ask for it starts nothing, and it does not get as far as a plan ----
for c in no yes; do
  run . launch CONFIRM_LAUNCH=$c AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b
  t "launch: refused with CONFIRM_LAUNCH=$c, no aws call" said "REFUSED: RT2_STAGE=p1: launch is not built yet, only plan"
done
exit $bad

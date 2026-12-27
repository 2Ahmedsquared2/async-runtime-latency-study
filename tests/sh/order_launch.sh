#!/usr/bin/env bash
# ROUND=order (docs/order-burst.md) in scripts/round2_launch.sh, and what the host does with it. Runs on a Mac or Linux, with no network
# and no credentials: aws is a stub, and git answers the two questions about the remote from here.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us "${!MEASURE_S_order_@}" TPUT_STAGE RT2_STAGE RUST_VERSION GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET \
  AWS_PROFILE AWS_DEFAULT_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_IGNORE_CONFIGURED_ENDPOINT_URLS
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/order-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin"; bad=0; export Q; REAL_GIT=$(command -v git); export REAL_GIT
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
cat > "$Q/bin/aws" <<'A'
#!/usr/bin/env bash
echo "$@" >> "$Q/aws.log"
# What a real aws in its place would have had: only an address that answers nothing, and no login.
[ "${AWS_ENDPOINT_URL:-}" = http://127.0.0.1:1 ] && [ "${AWS_CONFIG_FILE:-}" = /dev/null ] && [ "${AWS_SHARED_CREDENTIALS_FILE:-}" = /dev/null ] && [ "${AWS_EC2_METADATA_DISABLED:-}" = true ] &&
  [ -z "${AWS_PROFILE:-}${AWS_DEFAULT_PROFILE:-}${AWS_ACCESS_KEY_ID:-}${AWS_SECRET_ACCESS_KEY:-}${AWS_SESSION_TOKEN:-}${AWS_IGNORE_CONFIGURED_ENDPOINT_URLS:-}" ] || echo open >> "$Q/login"
case "$1 $2" in
  "ssm get-parameter") echo ami-0 ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  *) exit 99 ;;
esac
A
cat > "$Q/bin/git" <<'G'
#!/usr/bin/env bash
case "$*" in
  "config --get remote.origin.url") echo https://github.com/2Ahmedsquared2/async-runtime-latency-study ;;
  "ls-remote "*) printf '%s\trefs/heads/x\n' "$("$REAL_GIT" rev-parse HEAD)" ;;
  "show "*"$CHANGED") echo changed ;;
  *) exec "$REAL_GIT" "$@" ;;
esac
G
chmod +x "$Q/bin/aws" "$Q/bin/git"; export PATH="$Q/bin:$PATH" CHANGED=nothing
run() { local verb=$1; shift; rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" ROUND=order "$@" bash scripts/round2_launch.sh "$verb" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && grep -q "$1" "$Q/err"; }

# By hand: 17 trials x 20 runs x (6 calm + 7 x 12 for the floods and their controls) s = 30600 s, and part A 7 x 20 x 6 + 2 x 20 x 12 = 1320 s: 31920 s,
# on 2 hosts at $0.714 an hour = $12.66. Part A and 2 of the trials: 1320 + 3600 = 4920 s, $1.95. Runs: 180 + 17 x 20 x 8 = 2900. With 2.1 s more for
# each and 30 minutes of build: (31920 + 6090 + 1800) / 60 = 663.5 minutes.
all="order-calm order-alone-10 order-alone-200 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200"
run plan
t "plan: 2 hosts, 20 runs, one phase, \$20, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -s "$Q/err" ] &&
  grep -Eq "^PLAN run_id=art2-rorder-[0-9]+-[0-9]+ type=c7i.4xlarge hosts=2 rate=.0.714/.* cap=.20 total .* runs/cell=20\$" "$Q/out" &&
  grep -qx "STAGES idle states on, then first: trials=2 est_s_per_host=4920 est_cost_usd=1.95; the other 15 trials run only if plain is within 1.5 times its control" "$Q/out" &&
  grep -q "trials=17 workloads=\"$all\" reps=20 phases=1 est_s_per_host=31920 est_cost_usd=12.66 .* max_run_min=730\$" "$Q/out"'
t "plan: 2,900 runs a host, and the minutes they need" grep -qx "RUNS a host: 2900, of these 180 with the idle states on; expected_min=664 with the build, max_run_min=730" "$Q/out"
# 65 of 350 runs of glommio-latency hung in the worst trial so far (docs/order-burst.md), and a host has 160 of them. Each is stopped at the grace, and
# killed 5 s later when it does not end then. Without a grace in order_run.sh it is the 60 s of knob_sweep.sh.
est=$(sed -n 's/^ESTIMATE .* est_s_per_host=\([0-9]*\) .*/\1/p' "$Q/out"); grace=$(sed -n 's/^[^#]*TRIAL_GRACE_S=\([0-9]*\).*/\1/p' scripts/order_run.sh); grace=${grace:-60}
t "plan: with 2.1 s more for each of the 2,900 runs and 30 hung ones, half an hour is left for the build" eval '[ $((${est:-99999} + 2900 * 21 / 10 + 30 * (grace + 5) + 1800)) -lt $((730 * 60)) ]'
t "both hosts for the whole limit cost under 17.50 dollars" awk 'BEGIN { exit !(730 / 60 * 2 * 0.714 < 17.5) }'
# The seeds 1 and 2 are those of the first run.
for v in RUNS=10 HOSTS=3 BUDGET_USD=18 BUDGET_USD=21 PHASES=2 MEASURE_S=5 MEASURE_S=10 WARMUP_S=2 SEED=1 SEED=2 SEED=4 WORKLOADS=order-calm INSTANCE_TYPE=c7i.2xlarge HOURLY_USD=0.8 \
  "WORKLOADS=order-calm order-alone-10 order-alone-200 order-burst-8x10 order-burst-32x10 order-burst-64x10 order-burst-32x200"; do
  run plan "$v"; t "plan: $v is refused" refused "takes no other numbers"
done
# 600 minutes pass the check of the time and leave too little for the build, and 756 is what the budget alone would give; the toolchain is the one that the page and the tests know
for v in MAX_RUN_MIN=600 MAX_RUN_MIN=729 MAX_RUN_MIN=731 MAX_RUN_MIN=756 RUST_VERSION=1.89.0; do run plan "$v"; t "plan: $v is refused" refused "${v%%=*} is fixed"; done
for v in SEED=3 BUDGET_USD=20 MAX_RUN_MIN=730 RUST_VERSION=1.88.0; do run plan "$v"; t "plan: $v, the number itself, is taken" [ "$rc" = 0 ]; done
for v in ${all//-/_} timer1ms timer100us; do
  run plan "MEASURE_S_$v=7"; t "plan: another length for $v is refused" refused "MEASURE_S_$v is fixed"
done
# A "# only:" line of part A that is wrong: the plan, in a copy, ends there and prints no price. Each is added after the good lines.
mkdir "$Q/copy"; cp -R scripts configs "$Q/copy/"; here=$(git rev-parse --absolute-git-dir)
in_copy() { cp configs/order-burst/idle-on.trials "$Q/copy/configs/order-burst/"; [ -z "$1" ] || echo "$1" >> "$Q/copy/configs/order-burst/idle-on.trials"
  cd "$Q/copy"; run plan GIT_DIR="$here"; cd "$OLDPWD"; }
in_copy ""; t "plan: the copy is planned as it is" eval '[ $rc = 0 ] && grep -q "est_s_per_host=31920 " "$Q/out"'
for v in "# only: tokio-one order-calm=not of the form" "# only: gone|order-calm=gone is not a trial of this file" "# only: tokio-one|order-burst-8x10=order-burst-8x10 is not one of the workloads" \
  "# only: plain|order-calm=plain has such a line already"; do
  in_copy "${v%%=*}"; t "plan: part A with the line \"${v%%=*}\" is refused" eval 'refused "REFUSED: ${v%%=*}: ${v#*=}" && ! grep -q "^PLAN\|^ESTIMATE" "$Q/out"'
done

# the longest name that the launcher takes for a bucket, because it is in the user data whose size is checked below
L=(CONFIRM_LAUNCH=yes AWS_REGION=us-east-1 INSTANCE_PROFILE=p RESULTS_BUCKET="$(printf 'b%.0s' {1..63})")
for f in configs/order-burst/trials configs/order-burst/idle-on.trials scripts/order_run.sh scripts/round2_host_tune.sh scripts/cpu_state.sh; do
  run launch "${L[@]}" CHANGED=":$f"; t "launch: $f is not the one of the commit: refused" refused "$f is not the one in"
done
run launch "${L[@]}"
t "launch: two hosts that end when they shut down, each with its own seed" eval '[ $rc = 0 ] && [ "$(grep -c "run-instances .*--instance-type c7i.4xlarge .*shutdown-behavior terminate" "$Q/aws.log")" = 2 ] &&
  sed -n 2p "$Q/ud-0" | grep -q "MAX_RUN_MIN=730 .*ROUND=order PHASES=1.*SEED=.3." && sed -n 2p "$Q/ud-1" | grep -q "HOST_INDEX=1 .*SEED=.4."'
t "launch: the commit is printed" [ "$(grep '^commit ' "$Q/out")" = "commit $(git rev-parse HEAD)" ]
t "no login or setting of the caller reaches aws" [ ! -e "$Q/login" ]
t "the user data is within the 16384 bytes of EC2, with a bucket name of 63 letters" eval '[ "$(sed -n 2p "$Q/ud-0" | grep -o "RESULTS_BUCKET=b\{63\} " | wc -l)" -eq 1 ] && [ "$(wc -c < "$Q/ud-0")" -le 16384 ]'

# ---- the host ----
t "host table: the same folder and trials file" eval '[ "$(ROUND=order bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" scripts/round2_user_data.sh); echo \$ROUND_DIR \$TRIALS_FILE")" = "order-burst configs/order-burst/trials" ]'
t "host: order_burst is built with rt2" eval 'grep "ROUND. = order \]" scripts/round2_user_data.sh | grep -q "then cargo build --release --locked --features mini-knob,rt2"'
mkdir -p "$Q/h/scripts" "$Q/h/configs/order-burst"
cp scripts/order_run.sh scripts/cpu_state.sh scripts/round2_host_tune.sh "$Q/h/scripts/"; cp configs/order-burst/{trials,idle-on.trials} "$Q/h/configs/order-burst/"
# One idle state beside polling on each measured CPU. What a host does with others is in order_host.sh.
for c in 2 3 4; do mkdir -p "$Q/sys/devices/system/cpu/cpu$c/cpuidle/state1"; echo 0 > "$Q/sys/devices/system/cpu/cpu$c/cpuidle/state1/disable"; done
# The sweep and the table are stubs: which trials they get, and with what. PLAIN is the answer of the first stage, TABLE_RC the status of the table.
printf '#!/bin/sh\necho "$(grep -v "^#" "$TRIALS" | cut -d"|" -f1 | tr "\\n" " ")$LABEL $VERSION $REPS $MEASURE_S calm $MEASURE_S_order_calm grace $TRIAL_GRACE_S $WORKLOADS"\n: > "results/$VERSION/order-$LABEL-seed${SEED:-1}.txt"\nexit "${SWEEP_RC:-0}"\n' > "$Q/h/scripts/knob_sweep.sh"
printf 'import os, sys\nassert sys.argv[1:] == ["results/order-burst/index.csv", "--first-stage"], sys.argv\nprint(os.environ["PLAIN"])\nsys.exit(int(os.environ.get("TABLE_RC", "0")))\n' > "$Q/h/scripts/order_burst_table.py"
# The upload fails the first PUT_FAILS times. Each try and each sleep is written down, and the sleeps take no time.
printf '#!/bin/sh\necho "$2" >> "$Q/h/tries"\n[ "$(wc -l < "$Q/h/tries")" -gt "${PUT_FAILS:-0}" ] || exit 1\necho "sent $2: $(cat "$1")"\n' > "$Q/h/put"
printf '#!/bin/sh\necho "$1" >> "$Q/h/sleeps"\n' > "$Q/bin/sleep"; printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$Q/bin/taskset"; chmod +x "$Q/bin/taskset" "$Q/h/scripts/knob_sweep.sh" "$Q/h/put" "$Q/bin/sleep"
tries() { [ "$(grep -c '^STAGE1$' "$Q/h/tries")" = "$1" ] && [ "$(tr '\n' ' ' < "$Q/h/sleeps")" = "$2" ]; }
host() { rm -rf "$Q/h/results"; : > "$Q/h/tries"; : > "$Q/h/sleeps"; (cd "$Q/h"; env ROUND=order ROUND_DIR=order-burst TRIALS_FILE=configs/order-burst/trials RUNS=20 WORKLOADS=w SEED=2 PUT="$Q/h/put" SYSFS="$Q/sys" "$@" bash -c "set -eu; trap 'echo \$? \${PHASE_KEY:-}' EXIT; $HOSTPART" 2>"$Q/h/err") || true; }
HOSTPART=$(sed -n '/^  if \[ "$ROUND" = order \]/,/exit 0; fi$/p' "$PWD/scripts/round2_user_data.sh")
with="aws order-burst 20 11 calm 5 grace 20 w"
idle_on="tokio-one smol-one glommio-one monoio-one compio-one rt2-park plain aws-idle-on order-burst 20 11 calm 5 grace 20 order-calm order-alone-10"
first="$idle_on
plain plain-held $with"
rest="$(grep -vE '^(#|$|plain)' configs/order-burst/trials | cut -d'|' -f1 | tr '\n' ' ')$with"
t "stages: together they are the whole trials file, each trial once" eval '[ "$( (scripts/order_run.sh first configs/order-burst/trials; scripts/order_run.sh rest configs/order-burst/trials) | sort)" = "$(grep -vE "^(#|\$)" configs/order-burst/trials | sort)" ]'
t "part A: seven lines of the trials file" eval '[ "$(grep -vE "^(#|\$)" configs/order-burst/idle-on.trials | grep -cxFf configs/order-burst/trials)" = 7 ] && [ "$(grep -vcE "^(#|\$)" configs/order-burst/idle-on.trials)" = 7 ]'
t "host: part A, plain and plain-held, and then the rest when plain is within its limit" eval '[ "$(host PLAIN="go on: x")" = "$first
go on: x
sent STAGE1: go on: x
$rest
0 phase1" ]'
t "host: an answer that is sent at the first try is sent once" tries 1 ""
t "host: the order of each stage is kept" eval '[ "$(ls "$Q/h/results/order-burst" | grep ^order- | tr "\n" " ")" = "order-aws-idle-on-seed2-idle-on.txt order-aws-seed2-first.txt order-aws-seed2-rest.txt order-state-after.txt order-state-before.txt order-state-end.txt order-tune.txt " ]'
t "host: a plain that is above its limit ends the host as a finished one, and nothing more is run" eval '[ "$(host PLAIN="stop: NONE: x")" = "$first
stop: NONE: x
sent STAGE1: stop: NONE: x
0 phase1" ]'
t "host: a plain without a figure ends it too" eval '[ "$(host PLAIN="stop: NO RESULT: x" | tail -1)" = "0 phase1" ] && [ ! -e "$Q/h/results/order-burst/rest.trials" ]'
t "host: an answer that is neither is a failure, and nothing more is run" eval '[ "$(host PLAIN=what | tail -1 | tr -d " ")" = 1 ] && [ ! -e "$Q/h/results/order-burst/rest.trials" ]'
t "host: a first stage that cannot be judged is a failure, and nothing more is run" eval '[ "$(host PLAIN="go on: x" TABLE_RC=1 | tail -1 | tr -d " ")" = 1 ] && [ ! -e "$Q/h/results/order-burst/rest.trials" ]'
t "host: an answer that is sent only at the third try is sent, and the run goes on" eval '[ "$(host PLAIN="go on: x" PUT_FAILS=2)" = "$first
go on: x
sent STAGE1: go on: x
$rest
0 phase1" ] && tries 3 "5 5 "'
t "host: an answer that cannot be sent does not end a good run" eval '[ "$(host PLAIN="go on: x" PUT_FAILS=9)" = "$first
go on: x
$rest
0 phase1" ]'
t "host: an answer that cannot be sent is tried three times" tries 3 "5 5 "
host SYSFS="$Q/none" PUT_FAILS=9 > /dev/null
t "host: the message about an answer that cannot be sent names no stage, because it can come before the first one" grep -qx "order_run: the answer could not be sent in 3 tries" "$Q/h/err"
t "host: a host without idle states sends that as its answer, at the third try too" eval '[ "$(host SYSFS="$Q/none" PUT_FAILS=2)" = "sent STAGE1: stop: NO RESULT: idle states: CPU 2 shows none but polling
1" ] && tries 3 "5 5 "'
t "host: a sweep that fails is no finished phase" eval '[ "$(host PLAIN="go on: x" SWEEP_RC=7 | tail -1 | tr -d " ")" = 7 ]'

# ---- status: one stopped host ends the run ----
# $1: what host 0 has, $2: what host 1 has: a letter for the answer of the first stage (s stop, g go on, - none) and d when it is done
cat > "$Q/bin/aws" <<'A'
#!/usr/bin/env bash
echo "$@" >> "$Q/aws.log"
h=$H0; [[ "$*" != */host-1/* ]] || h=$H1
case "$1 $2" in
  "s3 cp") case $h in s*) echo "stop: NONE: x" ;; g*) echo "go on: x" ;; *) exit 1 ;; esac ;;
  "s3 ls") [[ $h = *d ]] ;;
  "ec2 describe-instances") echo i-0 ;;
  "ec2 terminate-instances") ;;
  *) exit 99 ;;
esac
A
mkdir -p "$Q/state"
printf 'RUN_ID=art2-rorder-1-1\nSTART=%s\nHOSTS=2\nHOURLY_USD=0.714\nBUDGET_USD=20\nRESULTS_BUCKET=b\nAWS_REGION=us-east-1\nROUND=order\nPHASES=1\n' "$(($(date +%s) - 60))" > "$Q/state/art2-rorder-1-1.state"
status() { run status RUN_ID=art2-rorder-1-1 H0="$1" H1="$2"; ended=$(grep -c terminate-instances "$Q/aws.log" || true); }
for x in "sd g" "g sd" "sd d" "sd sd"; do
  # shellcheck disable=SC2086
  status $x; t "status: $x ends the run" eval '[ $rc = 4 ] && [ "$ended" -gt 0 ]'
done
# in "s g" and "sd s" a host that stopped still sends its results
for x in "- -" "g g" "sd -" "s g" "sd s" "gd g" "d g"; do
  # shellcheck disable=SC2086
  status $x; t "status: $x leaves the run up" eval '[ $rc = 0 ] && [ "$ended" = 0 ]'
done
# A host that ended without an answer may have failed, and it does not stop the other one: a person has to look.
warned() { [ "$(grep -o '^WARNING: host-[0-9]* is done' "$Q/err" | tr -dc '0-9\n' | tr '\n' ' ')" = "$1" ]; }
for x in "d g:0 " "g d:1 " "d d:0 1 " "gd g:" "- -:" "g -:" "sd s:"; do
  # shellcheck disable=SC2086
  status ${x%%:*}; t "status: ${x%%:*} warns of these hosts: ${x#*:}" warned "${x#*:}"
done
[ $bad = 0 ] && echo "ok: order launch" || exit 1

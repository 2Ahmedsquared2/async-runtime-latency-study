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

# 19 trials x 20 runs x (11 calm + 6 and 11 alone + 6, 11, 16 and 21 floods) s = 31160 s, on 2 hosts at $0.714 an hour = $12.36
run plan
t "plan: 2 hosts, 20 runs, one phase, \$18, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && [ ! -s "$Q/err" ] &&
  grep -Eq "^PLAN run_id=art2-rorder-[0-9]+-[0-9]+ type=c7i.4xlarge hosts=2 rate=.0.714/.* cap=.18 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials=19 workloads=\"order-calm order-alone-10 order-alone-200 order-burst-8x10 order-burst-32x10 order-burst-64x10 order-burst-32x200\" reps=20 phases=1 est_s_per_host=31160 est_cost_usd=12.36 .* max_run_min=680\$" "$Q/out"'
t "plan: with 2.1 s more for each of the 2,660 runs, half an hour is left for the build" eval '[ $((31160 + 2660 * 21 / 10 + 1800)) -lt $((680 * 60)) ]'
t "both hosts for the whole limit cost under 18 dollars" awk 'BEGIN { exit !(680 / 60 * 2 * 0.714 < 18) }'
for v in RUNS=10 HOSTS=3 BUDGET_USD=19 PHASES=2 MEASURE_S=5 WARMUP_S=2 SEED=2 WORKLOADS=order-calm INSTANCE_TYPE=c7i.2xlarge HOURLY_USD=0.8; do
  run plan "$v"; t "plan: $v is refused" refused "takes no other numbers"
done
# 540 minutes pass the check of the time and leave 100 s for the build; the toolchain is the one that the page and the tests know
for v in MAX_RUN_MIN=540 MAX_RUN_MIN=679 MAX_RUN_MIN=681 RUST_VERSION=1.89.0; do run plan "$v"; t "plan: $v is refused" refused "${v%%=*} is fixed"; done
for v in MAX_RUN_MIN=680 RUST_VERSION=1.88.0; do run plan "$v"; t "plan: $v, the number itself, is taken" [ "$rc" = 0 ]; done
for v in calm alone_10 alone_200 burst_8x10 burst_32x10 burst_64x10 burst_32x200; do
  run plan "MEASURE_S_order_$v=7"; t "plan: another length for order_$v is refused" refused "MEASURE_S_order_$v is fixed"
done

L=(CONFIRM_LAUNCH=yes AWS_REGION=us-east-1 INSTANCE_PROFILE=p RESULTS_BUCKET=b)
run launch "${L[@]}" CHANGED=:configs/order-burst/trials
t "launch: a trials file that is not the one of the commit is refused" refused "configs/order-burst/trials is not the one in"
run launch "${L[@]}"
t "launch: two hosts that end when they shut down, each with its own seed" eval '[ $rc = 0 ] && [ "$(grep -c "run-instances .*--instance-type c7i.4xlarge .*shutdown-behavior terminate" "$Q/aws.log")" = 2 ] &&
  sed -n 2p "$Q/ud-0" | grep -q "MAX_RUN_MIN=680 .*ROUND=order PHASES=1.*SEED=.1." && sed -n 2p "$Q/ud-1" | grep -q "HOST_INDEX=1 .*SEED=.2."'
t "no login or setting of the caller reaches aws" [ ! -e "$Q/login" ]
t "the user data is under EC2's 16384 bytes" eval '[ -f "$Q/ud-0" ] && [ "$(wc -c < "$Q/ud-0")" -le 16384 ]'

# ---- the host ----
t "host table: the same folder and trials file" eval '[ "$(ROUND=order bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" scripts/round2_user_data.sh); echo \$ROUND_DIR \$TRIALS_FILE")" = "order-burst configs/order-burst/trials" ]'
t "host: order_burst is built with rt2" eval 'grep "ROUND. = order \]" scripts/round2_user_data.sh | grep -q "then cargo build --release --locked --features mini-knob,rt2"'
mkdir -p "$Q/h/scripts"
printf '#!/bin/sh\necho "$TRIALS $LABEL $VERSION $REPS $MEASURE_S $MEASURE_S_order_alone_10 $MEASURE_S_order_burst_8x10 $MEASURE_S_order_burst_64x10 $MEASURE_S_order_burst_32x200 $WORKLOADS"; exit "${SWEEP_RC:-0}"\n' > "$Q/h/scripts/knob_sweep.sh"; chmod +x "$Q/h/scripts/knob_sweep.sh"
host() { (cd "$Q/h"; ROUND=order ROUND_DIR=order-burst TRIALS_FILE=configs/order-burst/trials RUNS=20 WORKLOADS=w SWEEP_RC=$1 bash -c "trap 'echo \$? \$PHASE_KEY' EXIT; $HOSTPART"); }
HOSTPART=$(sed -n '/^  if \[ "$ROUND" = order \]/,/exit 0; fi$/p' "$PWD/scripts/round2_user_data.sh")
t "host: one sweep with the lengths of the plan, then phase1 and the end" eval '[ "$(host 0)" = "configs/order-burst/trials aws order-burst 20 10 5 5 15 20 w
0 phase1" ]'
t "host: a sweep that fails is no finished phase" eval '[ "$(host 7 2>/dev/null | tail -1 | tr -d " ")" = 7 ]'
[ $bad = 0 ] && echo "ok: order launch" || exit 1

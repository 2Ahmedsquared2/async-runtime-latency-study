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
exit $bad

#!/usr/bin/env bash
# Round-1 and round-2 launcher, detached. Verbs:
#   plan (default)  print plan and cost; touches nothing
#   launch          start HOSTS instances (needs CONFIRM_LAUNCH=yes AND Ahmed's approval, AWS-1), write state, return
#   status          instance states, per-host DONE, budget summed across hosts; over budget -> teardown
#   collect         download every host block (s3://BUCKET/RUN_ID/host-<i>/) into results/round<ROUND>/RUN_ID/
#   teardown        terminate every instance tagged with RUN_ID
# Each host is one block: it runs the full randomized trial matrix and uploads under host-<i>.
# Env: AWS_REGION, INSTANCE_PROFILE, RESULTS_BUCKET, INSTANCE_TYPE (c7i.2xlarge), HOURLY_USD (PLACEHOLDER 0.357),
#      BUDGET_USD (15, total across hosts), HOSTS (1), RUNS (10), RUST_VERSION (1.88.0), STATE_DIR (.round2), RUN_ID (status/collect/teardown)
#      ROUND (2; 1 = configs/round1/screening.trials), PHASES (2; 1 = unpinned only, no reboot), MAX_RUN_MIN (on-box deadline, at most the budget's),
#      passed to the host when set: MEASURE_S, MEASURE_S_timer1ms, MEASURE_S_timer100us, WARMUP_S, WORKLOADS, SEED
set -euo pipefail
cd "$(dirname "$0")/.."
VERB=${1:-plan}
INSTANCE_TYPE=${INSTANCE_TYPE:-c7i.2xlarge}; HOURLY_USD=${HOURLY_USD:-0.357}; BUDGET_USD=${BUDGET_USD:-15}
RUNS=${RUNS:-10}; HOSTS=${HOSTS:-1}; STATE_DIR=${STATE_DIR:-.round2}
MAX_HOURS=$(awk -v b="$BUDGET_USD" -v r="$HOURLY_USD" -v h="$HOSTS" 'BEGIN{printf "%d", b/(r*h)*0.9}')   # 10% headroom, all hosts
load_state() { : "${RUN_ID:?set RUN_ID}"; f="$STATE_DIR/$RUN_ID.state"; [ -f "$f" ] || { echo "no state $f" >&2; exit 1; }; ROUND=2; PHASES=2; source "$f"; }   # older state files have neither
# These values reach a root shell on the host through user-data: accept only plain integers and workload names.
check() { local LC_ALL=C; [[ "${!1}" =~ ^$2$ ]] || { echo "bad $1: '${!1}'" >&2; exit 64; }; }
ids_by_tag() { aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" \
  "Name=instance-state-name,Values=pending,running,stopping,stopped" --query 'Reservations[].Instances[].InstanceId' --output text; }
teardown() { ids=$(ids_by_tag) || { echo "DISCOVERY FAILED for run-id $RUN_ID: cannot confirm teardown" >&2; return 1; }; [ -n "$ids" ] && [ "$ids" != None ] || { echo "nothing running for $RUN_ID"; return 0; }
  for _ in 1 2 3 4 5; do aws ec2 terminate-instances --instance-ids $ids >/dev/null && { echo "terminated $RUN_ID"; return 0; }; sleep 10; done
  echo "TERMINATE FAILED for run-id $RUN_ID" >&2; return 1; }
case "$VERB" in
  plan|launch)
    ROUND=${ROUND:-2}; PHASES=${PHASES:-2}; POS='[1-9][0-9]{0,5}'; PASS=""
    check ROUND '[12]'; check PHASES '[12]'; check RUNS "$POS"
    for v in MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us WARMUP_S WORKLOADS SEED; do
      [ -n "${!v:-}" ] || continue
      case $v in MEASURE_S*) check $v "$POS" ;; WORKLOADS) check $v '[a-z0-9 ]*[a-z0-9][a-z0-9 ]*' ;; *) check $v "(0|$POS)" ;; esac
      PASS="$PASS $v='${!v}'"
    done
    CAP_MIN=$((MAX_HOURS*60)); MAX_RUN_MIN=${MAX_RUN_MIN:-$CAP_MIN}
    if [ "$MAX_RUN_MIN" != "$CAP_MIN" ]; then
      check MAX_RUN_MIN "$POS"
      [ "$MAX_RUN_MIN" -ge 10 ] && [ "$MAX_RUN_MIN" -le "$CAP_MIN" ] || { echo "bad MAX_RUN_MIN: $MAX_RUN_MIN (10 to $CAP_MIN, the budget's limit)" >&2; exit 64; }
    fi
    TRIALS=configs/round2/trials; [ "$ROUND" != 1 ] || TRIALS=configs/round1/screening.trials
    # The host builds these two binaries and no other (round2_user_data.sh).
    awk -F'|' '$1=="" || /^#/ {next} $2!="target/release/async-runtime-latency" && $2!="target/release-mimalloc/async-runtime-latency" {
      print "binary not built on the host, " $1 ": " $2; bad=1} END{exit bad*2}' "$TRIALS" >&2
    # Same cells as knob_sweep.sh (uring-fixed: echo only) and the same defaults as it and round2_user_data.sh.
    WLS=${WORKLOADS:-spawn wake timer1ms echo64}
    read -r N EST_S < <(awk -F'|' -v wls="$WLS" -v w="${WARMUP_S:-1}" -v m="${MEASURE_S:-10}" -v t1="${MEASURE_S_timer1ms:-240}" \
      -v t100="${MEASURE_S_timer100us:-150}" -v k=$((PHASES*RUNS)) 'BEGIN{c=split(wls,wl," ")} $1=="" || /^#/ {next} {n++
      for(i=1;i<=c;i++) if($3!="uring-fixed" || wl[i]=="echo64" || wl[i]=="echo4k") s+=w+(wl[i]=="timer1ms"?t1:wl[i]=="timer100us"?t100:m)}
      END{printf "%d %d\n",n,s*k}' "$TRIALS")
    EST_USD=$(awk -v s="$EST_S" -v h="$HOSTS" -v r="$HOURLY_USD" 'BEGIN{printf "%.2f",h*s/3600*r}')
    RUN_ID="art2-r$ROUND-$(date +%s)-$$"
    TAGS="Key=project,Value=art2},{Key=round,Value=$ROUND},{Key=run-id,Value=$RUN_ID},{Key=auto-terminate,Value=true"
    echo "PLAN run_id=$RUN_ID type=$INSTANCE_TYPE hosts=$HOSTS rate=\$$HOURLY_USD/h/host (PLACEHOLDER until priced) cap=\$$BUDGET_USD total max_hours=$MAX_HOURS runs/cell=$RUNS"
    echo "ESTIMATE trials_file=$TRIALS trials=$N workloads=\"$WLS\" reps=$RUNS phases=$PHASES est_s_per_host=$EST_S est_cost_usd=$EST_USD (measuring only, builds not counted) max_run_min=$MAX_RUN_MIN"
    [ "$EST_S" -lt $((MAX_RUN_MIN*60)) ] || echo "WARNING: the estimate is longer than the on-box deadline; the run will be cut off" >&2
    echo "TAGS {$TAGS}"
    if [ "$VERB" = plan ] || [ "${CONFIRM_LAUNCH:-no}" != yes ]; then echo "DRY RUN: nothing launched (verb launch + CONFIRM_LAUNCH=yes after Ahmed approves)"; exit 0; fi
    : "${AWS_REGION:?}"; : "${INSTANCE_PROFILE:?}"; : "${RESULTS_BUCKET:?}"
    [ "$MAX_HOURS" -ge 1 ] || { echo "budget too small for $HOSTS hosts" >&2; exit 1; }
    GIT_SHA=${GIT_SHA:-$(git rev-parse HEAD)}
    trap 'rc=$?; [ $rc -eq 0 ] || { echo "launch failed: tearing down" >&2; teardown || true; }' EXIT
    AMI=$(aws ssm get-parameter --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-x86_64 --query Parameter.Value --output text)
    mkdir -p "$STATE_DIR"; IDS=""
    for ((i=0; i<HOSTS; i++)); do
      UD=$(mktemp); trap 'rc=$?; rm -f "$UD"; [ $rc -eq 0 ] || { echo "launch failed: tearing down" >&2; teardown || true; }' EXIT; { echo "#!/bin/bash"; echo "export RUN_ID=$RUN_ID RUNS=$RUNS GIT_SHA=$GIT_SHA RESULTS_BUCKET=$RESULTS_BUCKET MAX_RUN_MIN=$MAX_RUN_MIN RUST_VERSION=${RUST_VERSION:-1.88.0} HOST_INDEX=$i ROUND=$ROUND PHASES=$PHASES$PASS"; tail -n +2 scripts/round2_user_data.sh; } > "$UD"
      id=$(aws ec2 run-instances --image-id "$AMI" --instance-type "$INSTANCE_TYPE" --instance-initiated-shutdown-behavior terminate \
        --metadata-options HttpTokens=required --iam-instance-profile Name="$INSTANCE_PROFILE" \
        --tag-specifications "ResourceType=instance,Tags=[{$TAGS},{Key=host-index,Value=$i}]" \
        --user-data "file://$UD" --query 'Instances[0].InstanceId' --output text)
      IDS="$IDS $id"; rm -f "$UD"
    done
    printf 'RUN_ID=%s\nSTART=%s\nHOSTS=%s\nHOURLY_USD=%s\nBUDGET_USD=%s\nRESULTS_BUCKET=%s\nROUND=%s\nPHASES=%s\n' \
      "$RUN_ID" "$(date +%s)" "$HOSTS" "$HOURLY_USD" "$BUDGET_USD" "$RESULTS_BUCKET" "$ROUND" "$PHASES" > "$STATE_DIR/$RUN_ID.state"
    trap - EXIT
    echo "launched $HOSTS host(s) run_id=$RUN_ID; next: RUN_ID=$RUN_ID $0 status|collect|teardown" ;;
  status)
    load_state
    aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" \
      --query 'Reservations[].Instances[].[Tags[?Key==`host-index`]|[0].Value,State.Name]' --output text
    done_n=0; for ((i=0; i<HOSTS; i++)); do aws s3 ls "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/DONE" >/dev/null 2>&1 && done_n=$((done_n+1)); done
    echo "done_hosts=$done_n/$HOSTS"
    scripts/round2_budget_guard.sh "$START" "$HOURLY_USD" "$BUDGET_USD" "$(date +%s)" "$HOSTS" || { echo "budget hit: tearing down"; teardown; exit 3; } ;;
  collect)
    load_state; out="results/round$ROUND/$RUN_ID"; mkdir -p "$out"; miss=0
    need="DONE phase1.tgz phase2.tgz"; [ "$PHASES" != 1 ] || need="DONE phase1.tgz"
    for ((i=0; i<HOSTS; i++)); do
      stg="$out/.staging-host-$i"; rm -rf "$stg"; mkdir -p "$stg"
      if ! aws s3 cp --recursive "s3://$RESULTS_BUCKET/$RUN_ID/host-$i/" "$stg/" >/dev/null; then echo "host-$i: DOWNLOAD FAILED" >&2; miss=1; rm -rf "$stg"; continue; fi
      ok=1; for f in $need; do [ -s "$stg/$f" ] || [ "$f" = DONE -a -f "$stg/$f" ] || { echo "host-$i: MISSING $f" >&2; ok=0; }; done
      if [ $ok = 1 ]; then rm -rf "$out/host-$i"; mv "$stg" "$out/host-$i"; else miss=1; rm -rf "$stg"; fi
    done
    echo "collected into $out"; exit $((miss*2)) ;;
  teardown)
    : "${RUN_ID:?set RUN_ID}"; teardown ;;
  *) echo "usage: $0 [plan|launch|status|collect|teardown]" >&2; exit 64 ;;
esac

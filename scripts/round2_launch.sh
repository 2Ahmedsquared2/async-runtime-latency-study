#!/usr/bin/env bash
# One-command round-2 launch. DEFAULT IS DRY RUN: prints the plan and cost, touches nothing.
# Real launch needs CONFIRM_LAUNCH=yes AND Ahmed's explicit approval (AWS-1). Needs AWS creds in env.
# Env: AWS_REGION, INSTANCE_PROFILE, INSTANCE_TYPE (c7i.2xlarge), HOURLY_USD (PLACEHOLDER 0.357),
#      BUDGET_USD (15), MAX_HOURS (derived from the budget; becomes MAX_RUN_MIN), RUNS (10)
set -euo pipefail
INSTANCE_TYPE=${INSTANCE_TYPE:-c7i.2xlarge}; HOURLY_USD=${HOURLY_USD:-0.357}; BUDGET_USD=${BUDGET_USD:-15}; RUNS=${RUNS:-10}
MAX_HOURS=$(awk -v b="$BUDGET_USD" -v r="$HOURLY_USD" 'BEGIN{printf "%d", b/r*0.9}')   # 10% headroom
RUN_ID="art2-r2-$(date +%s)-$$"
TAGS="Key=project,Value=art2},{Key=round,Value=2},{Key=run-id,Value=$RUN_ID},{Key=auto-terminate,Value=true"
echo "PLAN run_id=$RUN_ID type=$INSTANCE_TYPE rate=\$$HOURLY_USD/h (PLACEHOLDER until priced) cap=\$$BUDGET_USD max_hours=$MAX_HOURS runs/cell=$RUNS"
echo "TAGS {$TAGS}"
if [ "${CONFIRM_LAUNCH:-no}" != yes ]; then echo "DRY RUN: nothing launched (set CONFIRM_LAUNCH=yes after Ahmed approves)"; exit 0; fi
: "${AWS_REGION:?}"; : "${INSTANCE_PROFILE:?}"; : "${RESULTS_BUCKET:?}"
GIT_SHA=${GIT_SHA:-$(git rev-parse HEAD)}
UD=$(mktemp); { echo "#!/bin/bash"; echo "export RUN_ID=$RUN_ID RUNS=$RUNS GIT_SHA=$GIT_SHA RESULTS_BUCKET=$RESULTS_BUCKET MAX_RUN_MIN=$((MAX_HOURS*60)) RUST_VERSION=${RUST_VERSION:-1.83.0}"; tail -n +2 scripts/round2_user_data.sh; } > "$UD"
ID=""
cleanup() { rc=$?; ids="$ID"
  [ -n "$ids" ] || ids=$(aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" "Name=instance-state-name,Values=pending,running,stopping,stopped" --query 'Reservations[].Instances[].InstanceId' --output text 2>/dev/null || true)
  [ -n "$ids" ] && [ "$ids" != None ] || exit "$rc"
  for _ in 1 2 3 4 5; do aws ec2 terminate-instances --instance-ids $ids >/dev/null && { echo terminated; exit "$rc"; }; sleep 10; done
  echo "TERMINATE FAILED for run-id $RUN_ID" >&2; exit 1; }
trap cleanup EXIT
AMI=$(aws ssm get-parameter --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-x86_64 --query Parameter.Value --output text)
ID=$(aws ec2 run-instances --image-id "$AMI" --instance-type "$INSTANCE_TYPE" --instance-initiated-shutdown-behavior terminate \
  --metadata-options HttpTokens=required --iam-instance-profile Name="$INSTANCE_PROFILE" \
  --tag-specifications "ResourceType=instance,Tags=[{$TAGS}]" \
  --user-data file://$UD --query 'Instances[0].InstanceId' --output text)
START=$(date +%s)
while :; do
  st=$(aws ec2 describe-instances --instance-ids "$ID" --query 'Reservations[0].Instances[0].State.Name' --output text || true)
  [ "$st" = terminated ] && break
  scripts/round2_budget_guard.sh "$START" "$HOURLY_USD" "$BUDGET_USD" || { echo "budget hit: terminating"; break; }
  sleep "${POLL_S:-60}"
done
aws s3 ls "s3://$RESULTS_BUCKET/$RUN_ID/results.tgz" >/dev/null || { echo "RESULTS NOT UPLOADED for $RUN_ID" >&2; exit 2; }
echo "results at s3://$RESULTS_BUCKET/$RUN_ID/"

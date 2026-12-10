#!/usr/bin/env bash
# Launch one on-demand instance, let user_data.sh run the matrix, ALWAYS terminate.
# Needs AWS credentials from the environment (OIDC role / SSO); nothing is stored in this repo.
# Env: AWS_REGION, INSTANCE_PROFILE (SSM access), INSTANCE_TYPE (c7i.2xlarge)
# Known gap: results stay on the instance; pulling them back (S3 or SSM) is not written yet.
set -euo pipefail
: "${AWS_REGION:?set AWS_REGION}"; INSTANCE_TYPE=${INSTANCE_TYPE:-c7i.2xlarge}
: "${INSTANCE_PROFILE:?set INSTANCE_PROFILE (SSM access)}"
case "$INSTANCE_TYPE" in c7g*|c8g*|m7g*) ARCH=arm64;; *) ARCH=x86_64;; esac
ID=""; RUN_ID="art2-$(date +%s)-$$-$RANDOM"
# Cleanup runs on every exit. If run-instances created a box but its id never reached
# us (interrupt/failure inside the command substitution), find it by the unique run-id tag.
# Limit: if AWS itself keeps refusing terminate, we cannot guarantee it; we retry, exit
# non-zero and print TERMINATE FAILED so a human checks the console.
cleanup() {
  rc=$?
  ids="$ID"; lookup_failed=0
  # retry the tag lookup: EC2 is eventually consistent and calls can fail transiently
  if [ -z "$ids" ]; then
    for _ in 1 2 3 4 5; do
      if out=$(aws ec2 describe-instances --filters "Name=tag:run-id,Values=$RUN_ID" \
          "Name=instance-state-name,Values=pending,running,stopping,stopped" \
          --query 'Reservations[].Instances[].InstanceId' --output text 2>/dev/null); then
        [ -n "$out" ] && [ "$out" != None ] && { ids=$out; break; }
      else
        lookup_failed=1
      fi
      sleep "${RETRY_S:-10}"
    done
    # any failed lookup with nothing found = we cannot confirm no instance exists
    if [ -z "$ids" ] && [ "$lookup_failed" = 1 ]; then
      echo "CLEANUP UNCONFIRMED: could not look up run-id tag $RUN_ID; check the console" >&2; exit 1
    fi
  fi
  [ -n "$ids" ] || exit "$rc"
  for _ in 1 2 3 4 5; do
    # shellcheck disable=SC2086
    if aws ec2 terminate-instances --instance-ids $ids >/dev/null; then echo terminated; exit "$rc"; fi
    sleep "${RETRY_S:-10}"
  done
  echo "TERMINATE FAILED for run-id tag $RUN_ID: terminate it by hand" >&2
  exit 1
}
trap cleanup EXIT
AMI=$(aws ssm get-parameter --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-$ARCH --query Parameter.Value --output text)
TAG="art2-bench-$$"
ID=$(aws ec2 run-instances --image-id "$AMI" --instance-type "$INSTANCE_TYPE" \
  --instance-initiated-shutdown-behavior terminate --metadata-options HttpTokens=required \
  --tag-specifications "ResourceType=instance,Tags=[{Key=Name,Value=$TAG},{Key=project,Value=art2},{Key=run-id,Value=$RUN_ID}]" \
  --iam-instance-profile Name="$INSTANCE_PROFILE" \
  --user-data file://scripts/user_data.sh --query 'Instances[0].InstanceId' --output text)
aws ec2 wait instance-running --instance-ids "$ID"
echo "running $INSTANCE_TYPE; waiting for user_data to finish and shut down"
# the old version exited here, so the trap killed the box before any run happened
# `aws ec2 wait` gives up after ~40 min and the matrix takes hours, so poll with our own deadline
deadline=$(( $(date +%s) + ${MAX_WAIT_S:-32400} ))
while [ "$(date +%s)" -lt "$deadline" ]; do
  state=$(aws ec2 describe-instances --instance-ids "$ID" --query 'Reservations[0].Instances[0].State.Name' --output text) || true
  [ "$state" = terminated ] && break
  sleep "${POLL_S:-60}"
done

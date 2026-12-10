#!/usr/bin/env bash
# Launch one on-demand instance, run the matrix, pull data back, ALWAYS terminate.
# Needs AWS credentials from the environment (OIDC role / SSO); nothing is stored in this repo.
# Env: INSTANCE_TYPE (c7i.2xlarge), AWS_REGION, AMI_SSM (al2023 param for arch), RUNS...
set -euo pipefail
: "${AWS_REGION:?set AWS_REGION}"; INSTANCE_TYPE=${INSTANCE_TYPE:-c7i.2xlarge}
case "$INSTANCE_TYPE" in c7g*|c8g*|m7g*) ARCH=arm64;; *) ARCH=x86_64;; esac
AMI=$(aws ssm get-parameter --name /aws/service/ami-amazon-linux-latest/al2023-ami-kernel-default-$ARCH --query Parameter.Value --output text)
TAG="art2-bench-$$"
ID=$(aws ec2 run-instances --image-id "$AMI" --instance-type "$INSTANCE_TYPE" \
  --instance-initiated-shutdown-behavior terminate --metadata-options HttpTokens=required \
  --tag-specifications "ResourceType=instance,Tags=[{Key=Name,Value=$TAG},{Key=project,Value=art2}]" \
  --iam-instance-profile Name="${INSTANCE_PROFILE:?set INSTANCE_PROFILE (SSM access)}" \
  --user-data file://scripts/user_data.sh --query 'Instances[0].InstanceId' --output text)
trap 'aws ec2 terminate-instances --instance-ids "$ID" >/dev/null; echo terminated' EXIT
aws ec2 wait instance-running --instance-ids "$ID"
echo "running $INSTANCE_TYPE; results are pulled through SSM, see README"

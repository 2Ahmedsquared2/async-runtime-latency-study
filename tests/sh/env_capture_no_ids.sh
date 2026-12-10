# env_capture.sh must never emit account, instance, AMI, volume or bucket ids,
# even when the metadata service would hand them out.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/curl" <<'C'
#!/bin/sh
case "$*" in
  *api/token*) echo tok ;;
  *instance-type*) echo c7i.2xlarge ;;
  *placement/region*) echo us-east-1 ;;
  *) echo "i-0123456789abcdef0 ami-0123456789abcdef0 123456789012 arn:aws:s3:::my-bench-bucket" ;;
esac
C
chmod +x "$t/curl"
out=$(PATH="$t:$PATH" AWS_ACCOUNT_ID=123456789012 BUCKET=my-bench-bucket HOSTNAME=ip-10-0-0-1 scripts/env_capture.sh)
echo "$out" | python3 -c 'import json,sys; json.load(sys.stdin)' || { echo "not json"; exit 1; }
if echo "$out" | grep -Eq '\b(i|vol|ami|sg|subnet|vpc|eni)-[0-9a-f]{8,17}\b|\b[0-9]{12}\b|arn:aws|bucket|ip-10-'; then
  echo "identifier leaked:"; echo "$out"; exit 1; fi
echo "$out" | grep -q '"instance_type": "c7i.2xlarge"' || { echo "instance type missing"; exit 1; }
# off AWS, with no metadata service, it must say so
out=$(PATH="$t/none:/usr/bin:/bin" ENV_LABEL="local, not AWS" bash -c 'curl(){ return 7; }; export -f curl; scripts/env_capture.sh')
echo "$out" | grep -q '"label": "local, not AWS"' || { echo "label missing"; echo "$out"; exit 1; }
echo ok

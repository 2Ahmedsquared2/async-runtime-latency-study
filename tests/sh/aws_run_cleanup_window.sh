# aws_run.sh must still terminate an instance whose id never reached the script
# (run-instances interrupted/failed after creating it), found by its unique tag,
# and must retry and report loudly when terminate-instances itself fails.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/aws" <<'A'
#!/bin/sh
echo "$*" >> "$AWS_LOG"
case "$*" in
  *get-parameter*) echo ami-00000000 ;;
  *run-instances*) exit 255 ;;
  *describe-instances*tag:run-id*) echo i-00000001 ;;
  *terminate-instances*) [ "${TERM_FAIL:-0}" = 1 ] && exit 255; exit 0 ;;
esac
A
chmod +x "$t/aws"
: > "$t/log"
PATH="$t:$PATH" AWS_LOG="$t/log" POLL_S=0 MAX_WAIT_S=1 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh >/dev/null 2>&1 || true
grep -q 'terminate-instances --instance-ids i-00000001' "$t/log" || { echo "orphan not terminated"; cat "$t/log"; exit 1; }
: > "$t/log"
set +e; err=$(PATH="$t:$PATH" AWS_LOG="$t/log" TERM_FAIL=1 RETRY_S=0 POLL_S=0 MAX_WAIT_S=1 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh 2>&1 >/dev/null); rc=$?; set -e
[ "$rc" -ne 0 ] || { echo "terminate failure exited 0"; exit 1; }
[ "$(grep -c terminate-instances "$t/log")" -ge 3 ] || { echo "terminate not retried"; cat "$t/log"; exit 1; }
echo "$err" | grep -q 'TERMINATE FAILED' || { echo "failure not reported"; echo "$err"; exit 1; }
echo ok
# round 2: the tag lookup must be retried (EC2 eventual consistency / transient errors)
cat > "$t/aws" <<'A'
#!/bin/sh
echo "$*" >> "$AWS_LOG"
case "$*" in
  *get-parameter*) echo ami-00000000 ;;
  *run-instances*) exit 255 ;;
  *describe-instances*tag:run-id*)
    n=$(grep -c tag:run-id "$AWS_LOG")
    [ "${LOOKUP_FAIL:-0}" = 1 ] && exit 255
    [ "$n" -lt 3 ] && { [ "$n" = 1 ] && exit 255; echo ""; exit 0; }
    echo i-00000002 ;;
  *terminate-instances*) exit 0 ;;
esac
A
: > "$t/log"
PATH="$t:$PATH" AWS_LOG="$t/log" RETRY_S=0 POLL_S=0 MAX_WAIT_S=1 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh >/dev/null 2>&1 || true
grep -q 'terminate-instances --instance-ids i-00000002' "$t/log" || { echo "delayed orphan not terminated"; cat "$t/log"; exit 1; }
: > "$t/log"
set +e; err=$(PATH="$t:$PATH" AWS_LOG="$t/log" LOOKUP_FAIL=1 RETRY_S=0 POLL_S=0 MAX_WAIT_S=1 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh 2>&1 >/dev/null); rc=$?; set -e
[ "$rc" -ne 0 ] || { echo "unconfirmed lookup exited 0"; exit 1; }
echo "$err" | grep -q 'CLEANUP UNCONFIRMED' || { echo "lookup failure not reported"; echo "$err"; exit 1; }
echo ok2
# round 3: an empty lookup followed by lookup errors is NOT confirmation that no instance exists
cat > "$t/aws" <<'A'
#!/bin/sh
echo "$*" >> "$AWS_LOG"
case "$*" in
  *get-parameter*) echo ami-00000000 ;;
  *run-instances*) exit 255 ;;
  *describe-instances*tag:run-id*)
    n=$(grep -c tag:run-id "$AWS_LOG"); [ "$n" = 1 ] && { echo ""; exit 0; }; exit 255 ;;
  *terminate-instances*) exit 0 ;;
esac
A
: > "$t/log"
set +e; err=$(PATH="$t:$PATH" AWS_LOG="$t/log" RETRY_S=0 POLL_S=0 MAX_WAIT_S=1 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh 2>&1 >/dev/null); rc=$?; set -e
[ "$rc" -ne 0 ] || { echo "empty-then-errors exited 0"; exit 1; }
echo "$err" | grep -q 'CLEANUP UNCONFIRMED' || { echo "empty-then-errors not reported"; echo "$err"; exit 1; }
echo ok3

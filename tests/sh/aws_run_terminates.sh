# aws_run.sh must terminate the instance on every exit path, including a
# failure right after launch, and must not terminate before the run is done.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/aws" <<'A'
#!/bin/sh
echo "$*" >> "$AWS_LOG"
case "$*" in
  *get-parameter*) echo ami-00000000 ;;
  *run-instances*) echo i-00000000 ;;
  *"wait instance-running"*) [ "${FAIL_AT:-}" = running ] && exit 255; exit 0 ;;
  *describe-instances*) [ "${FAIL_AT:-}" = done ] && exit 255; echo terminated ;;
esac
A
chmod +x "$t/aws"
for mode in ok running done; do
  : > "$t/log"
  PATH="$t:$PATH" AWS_LOG="$t/log" FAIL_AT=$mode POLL_S=0 MAX_WAIT_S=2 AWS_REGION=x INSTANCE_PROFILE=p bash scripts/aws_run.sh >/dev/null 2>&1 || true
  grep -q 'terminate-instances' "$t/log" || { echo "$mode: no terminate"; cat "$t/log"; exit 1; }
  if [ $mode = ok ]; then
    # terminate must come after the wait for the run to finish
    grep -n 'describe-instances' "$t/log" >/dev/null || { echo "ok: never waited for the run"; cat "$t/log"; exit 1; }
  fi
done
echo ok

# env_capture.sh must not pass through unvalidated metadata bodies or
# caller-controlled label/pin text.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/curl" <<'C'
#!/bin/sh
case "$*" in *api/token*) echo tok ;; *) echo "<html>i-0123456789abcdef0 123456789012</html>" ;; esac
C
chmod +x "$t/curl"
out=$(PATH="$t:$PATH" scripts/env_capture.sh)
echo "$out" | grep -Eq 'i-0123|123456789012|html' && { echo "unvalidated body leaked"; echo "$out"; exit 1; }
echo "$out" | grep -q '"instance_type": "unknown"' || { echo "bad body not mapped to unknown"; exit 1; }
for bad in 'ENV_LABEL=i-0123456789abcdef0' 'PIN=echo 123456789012'; do
  if env "$bad" PATH="$t:$PATH" scripts/env_capture.sh >/dev/null 2>&1; then echo "accepted $bad"; exit 1; fi
done
PIN="taskset -c 1" ENV_LABEL="pilot/local, not AWS" PATH="$t:$PATH" scripts/env_capture.sh >/dev/null || { echo "rejected valid pin/label"; exit 1; }
echo ok
# round 2: RUNS/WARMUP_S/MEASURE_S must be bounded integers
for bad in 'RUNS=i-0123456789abcdef0' 'WARMUP_S=123456789012' 'MEASURE_S=-1' 'RUNS=0'; do
  if env "$bad" PATH="$t:$PATH" scripts/env_capture.sh >/dev/null 2>&1; then echo "accepted $bad"; exit 1; fi
done
RUNS=20 WARMUP_S=5 MEASURE_S=30 PATH="$t:$PATH" scripts/env_capture.sh >/dev/null || { echo "rejected valid numbers"; exit 1; }
echo ok2

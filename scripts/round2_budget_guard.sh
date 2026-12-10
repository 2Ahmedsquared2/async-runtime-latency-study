#!/usr/bin/env bash
# Budget guard: elapsed_hours * HOURLY_USD >= BUDGET_USD  ->  exit 3 (caller terminates).
# Usage: round2_budget_guard.sh START_EPOCH HOURLY_USD [BUDGET_USD=15] [NOW_EPOCH]
set -euo pipefail
start=${1:?start epoch}; rate=${2:?hourly usd}; cap=${3:-15}; now=${4:-$(date +%s)}
spent=$(awk -v s="$start" -v n="$now" -v r="$rate" 'BEGIN{printf "%.4f",(n-s)/3600*r}')
echo "spent_usd=$spent cap_usd=$cap"
awk -v a="$spent" -v c="$cap" 'BEGIN{exit !(a>=c)}' && { echo "BUDGET EXCEEDED" >&2; exit 3; } || exit 0

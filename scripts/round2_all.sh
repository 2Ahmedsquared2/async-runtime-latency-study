#!/usr/bin/env bash
# One command: dry-run launch plan (cost guard inside, self-terminating instance) then analysis of any results.
# Never launches unless CONFIRM_LAUNCH=yes (needs Ahmed's approval). Usage: scripts/round2_all.sh [results_dir]
set -euo pipefail; cd "$(dirname "$0")/.."
scripts/round2_launch.sh
d=${1:-results/round2}; f=$(ls "$d"/*/index.csv "$d"/index.csv 2>/dev/null | sort -u || true)
python3 scripts/round2_analysis.py $f --reps "${RUNS:-10}" --out "$d/report"

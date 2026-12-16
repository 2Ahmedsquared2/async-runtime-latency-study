#!/usr/bin/env bash
# One command: stats + figures + draft .docx. Usage: scripts/article2/make_all.sh DATA_DIR [OUT_DIR [--label L] [--host H]]
# Point DATA_DIR at the 10-rep Tokyo batch now and at the 30-run round when it lands; nothing else changes.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
data="${1:?usage: make_all.sh DATA_DIR [OUT_DIR]}"; out="${2:-results/article2}"
python3 "$here/analyze.py" "$data" --out "$out" --final-reps "${FINAL_REPS:-30}" "${@:3}"
python3 "$here/draft_docx.py" "$out"

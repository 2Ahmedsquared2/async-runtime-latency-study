#!/usr/bin/env bash
# One command: dry-run launch plan (cost guard inside, self-terminating instance) then analysis of any results.
# Never launches unless CONFIRM_LAUNCH=yes (needs Ahmed's approval). Usage: scripts/round2_all.sh [results_dir]
# After `round2_launch.sh collect`: scripts/round2_all.sh results/round2/<run> unpacks every host-<i>/phase*.tgz into
# <run>/unpacked (scripts/round2_unpack.py) and writes <run>/report; it skips the launch script. Then the verdicts:
#   python3 scripts/round2_verdict.py results/round2/<run>/unpacked/host-*/phase*/results/round2/index.csv --labels "aws-unpinned aws-pinned"
set -euo pipefail; cd "$(dirname "$0")/.."
d=${1:-results/round2}; shopt -s nullglob
tgz=("$d"/host-*/phase*.tgz); runs=("$d"/*/host-*/phase*.tgz)
silent=()   # hosts that were launched and have no finished host-<i> folder; hosts_launched is written by collect, older runs have none
if [ -e "$d/hosts_launched" ]; then
  n=$(cat "$d/hosts_launched"); [[ "$n" =~ ^[1-9][0-9]{0,5}$ ]] || { echo "error: $d/hosts_launched is not a number of hosts" >&2; exit 1; }
  for ((i=0; i<n; i++)); do t=("$d/host-$i"/phase*.tgz); [ ${#t[@]} -gt 0 ] || silent+=("host-$i"); done
fi
say_silent() { for h in ${silent[@]+"${silent[@]}"}; do echo "error: $h: launched, but no finished results of it are here" >&2; done; }
if [ ${#tgz[@]} -gt 0 ]; then
  python3 scripts/round2_unpack.py "$d"
  say_silent; bad=0; [ ${#silent[@]} = 0 ] || bad=1  # a host that is left out would make the report read as a run with fewer hosts
  for t in "${tgz[@]}"; do
    h=$(basename "$(dirname "$t")"); p=$(basename "$t" .tgz)
    [ -f "$d/unpacked/$h/$p/results/round2/index.csv" ] || { echo "error: $h: no index.csv in $p.tgz" >&2; bad=1; }
  done
  [ $bad = 0 ] || exit 1
  f=("$d"/unpacked/host-*/phase*/results/round2/index.csv)
elif [ ${#silent[@]} -gt 0 ]; then say_silent; exit 1
elif [ ${#runs[@]} -gt 0 ]; then
  echo "error: $d holds collected runs; pass one of them:" >&2
  for r in "${runs[@]}"; do dirname "$(dirname "$r")"; done | sort -u >&2; exit 64
else
  scripts/round2_launch.sh
  f=("$d"/*/index.csv); [ ! -f "$d/index.csv" ] || f+=("$d/index.csv")
fi
python3 scripts/round2_analysis.py ${f[@]+"${f[@]}"} --reps "${RUNS:-10}" --out "$d/report"

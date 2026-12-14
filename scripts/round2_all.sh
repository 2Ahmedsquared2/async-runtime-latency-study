#!/usr/bin/env bash
# One command: dry-run launch plan (cost guard inside, self-terminating instance) then analysis of any results.
# Never launches unless CONFIRM_LAUNCH=yes (needs Ahmed's approval). Usage: scripts/round2_all.sh [results_dir]
# After `round2_launch.sh collect`: scripts/round2_all.sh results/round2/<run> unpacks every host-<i>/phase*.tgz into
# <run>/unpacked (scripts/round2_unpack.py) and writes <run>/report; it skips the launch script. A round-1 run (results/round1/<run>) gets
# both its tables there, PERCENTILES.md and VERDICTS.md, from its own trials file. Round 2: then the verdicts:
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
  f=(); say_silent; bad=0; [ ${#silent[@]} = 0 ] || bad=1  # a host that is left out would make the report read as a run with fewer hosts
  for t in "${tgz[@]}"; do
    h=$(basename "$(dirname "$t")"); p=$(basename "$t" .tgz)
    i=("$d/unpacked/$h/$p"/results/round[12]/index.csv)   # a host packs results/round<ROUND>
    [ ${#i[@]} -gt 0 ] || { echo "error: $h: no index.csv in $p.tgz" >&2; bad=1; continue; }
    f+=("${i[@]}")
  done
  [ $bad = 0 ] || exit 1
  one=0; for i in "${f[@]}"; do [[ "$i" != */results/round1/index.csv ]] || one=$((one+1)); done
  if [ $one -gt 0 ]; then
    [ $one = ${#f[@]} ] || { echo "error: $d holds results of more than one round" >&2; exit 1; }
    t=(--trials configs/round1/screening.trials --out "$d/report")
    python3 scripts/round2_analysis.py "${f[@]}" --reps "${RUNS:-10}" "${t[@]}"
    python3 scripts/round2_verdict.py "${f[@]}" --labels aws-unpinned "${t[@]}"; exit
  fi
elif [ ${#silent[@]} -gt 0 ]; then say_silent; exit 1
elif [ ${#runs[@]} -gt 0 ]; then
  echo "error: $d holds collected runs; pass one of them:" >&2
  for r in "${runs[@]}"; do dirname "$(dirname "$r")"; done | sort -u >&2; exit 64
else
  scripts/round2_launch.sh
  f=("$d"/*/index.csv); [ ! -f "$d/index.csv" ] || f+=("$d/index.csv")
fi
python3 scripts/round2_analysis.py ${f[@]+"${f[@]}"} --reps "${RUNS:-10}" --out "$d/report"

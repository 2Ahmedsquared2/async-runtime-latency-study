#!/usr/bin/env bash
# One command: dry-run launch plan (cost guard inside, self-terminating instance) then analysis of any results.
# Never launches unless CONFIRM_LAUNCH=yes (needs Ahmed's approval). Usage: scripts/round2_all.sh [results_dir]
# After `round2_launch.sh collect`: scripts/round2_all.sh results/round2/<run> unpacks every host-<i>/phase*.tgz into
# <run>/unpacked (scripts/round2_unpack.py) and writes <run>/report; it skips the launch script. A round-1 run (results/round1/<run>) gets
# both its tables there, PERCENTILES.md and VERDICTS.md, from its own trials file; so do rounds 3 and 4 and the comparison
# (results/comparison/<run>), with both labels; the comparison also gets <run>/report-aa, the verdicts of its A/A contrasts
# (configs/comparison/aa.trials), kept apart from the main ones. A22 (results/rt2-latency/<run>, results/rt2-t2o/<run>) gets the same and RT2.md:
# who keeps a core awake in each trial and the CPU time it took. A25 (results/rt2-rivals/<run>): the same, and in VERDICTS.md the outcome over both passes.
# A29 (results/rt2-helpers/<run>): report/HELPERS.md alone, from scripts/helpers_verdict.py; exit 0 with an outcome for every claim, 1 for no result or refused records. Round 2: then the verdicts:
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
    i=("$d/unpacked/$h/$p"/results/*/index.csv)   # a host packs the one folder of its round
    [ ${#i[@]} -gt 0 ] || { echo "error: $h: no index.csv in $p.tgz" >&2; bad=1; continue; }
    f+=("${i[@]}")
  done
  [ $bad = 0 ] || exit 1
  r=$(for i in "${f[@]}"; do basename "$(dirname "$i")"; done | sort -u); labels="aws-unpinned aws-pinned"; reps=10
  case $r in
    *$'\n'*) echo "error: $d holds results of more than one round" >&2; exit 1 ;;
    round1) t=configs/round1/screening.trials; labels=aws-unpinned ;;
    round2) t="" ;;
    round[345]) t=configs/$r/trials ;;
    comparison) t=configs/comparison/trials; reps=30 ;;
    rt2-latency) t=configs/rt2/latency.trials; reps=15 ;;
    rt2-t2o) t=configs/rt2/t2o.trials; reps=20 ;;
    rt2-rivals) t=configs/rt2/rivals.trials; reps=15
      # A25: the scorer reads the sweep's list of planned runs beside index.csv, and without it cannot tell a trial that failed as a whole from one that was never planned
      for i in "${f[@]}"; do p=${i#"$d/unpacked/"}; h=${p%%/*}; p=${p#*/}; p=${p%%/*}; want=aws-unpinned; [ "$p" = phase1 ] || want=$labels
        for l in $want; do o=("$(dirname "$i")/order-$l-seed"*.txt); [ ${#o[@]} -gt 0 ] || { echo "error: $h: $p.tgz has no order-$l-seed*.txt beside its index.csv" >&2; bad=1; }; done; done
      [ $bad = 0 ] || exit 1 ;;
    rt2-helpers) python3 scripts/helpers_verdict.py "${f[@]}" --out "$d/report"; exit ;;   # A29: a rule and a scorer of its own, none of the tables below
    *) echo "error: $d holds results of an unknown round: $r" >&2; exit 1 ;;
  esac
  if [ -n "$t" ]; then
    t=(--trials "$t" --out "$d/report")
    if [[ $r == rt2-* ]]; then   # A22: the floors come from the twins of tokio and rt2, and each stage has its own workloads
      how=--a22; [ "$r" != rt2-rivals ] || how=--a25; a25=${how#--a22}
      wls="spawn wake timer1ms echo64"; [ "$r" != rt2-t2o ] || wls="t2o-steady t2o-burst"
      python3 scripts/round2_analysis.py "${f[@]}" --reps "${RUNS:-$reps}" --workloads "$wls" "${t[@]}"
      python3 scripts/round2_verdict.py "${f[@]}" --labels "$labels" --workloads "$wls" $how "${t[@]}"
      python3 scripts/round2_verdict.py "${f[@]}" --labels "$labels" --workloads "$wls" $how --trials "${t[1]%.trials}-aa.trials" --out "$d/report-aa"
      python3 scripts/rt2_table.py "${f[@]}" --trials "${t[1]}" $a25 > "$d/report/RT2.md"
      exit
    fi
    python3 scripts/round2_analysis.py "${f[@]}" --reps "${RUNS:-$reps}" "${t[@]}"
    a7=(); [ "$r" != comparison ] || a7=(--a7)   # A7: only the comparison's tables get the floor, tie and host columns; the other rounds' reports stay as they were
    python3 scripts/round2_verdict.py "${f[@]}" --labels "$labels" ${a7[@]+"${a7[@]}"} "${t[@]}"
    # A7: the comparison's A/A contrasts are scored by their own run, so they never join the Holm family of the main trials
    [ "$r" != comparison ] || python3 scripts/round2_verdict.py "${f[@]}" --labels "$labels" --a7 --trials configs/comparison/aa.trials --out "$d/report-aa"
    exit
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

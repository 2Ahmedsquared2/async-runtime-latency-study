#!/usr/bin/env bash
# One-change-per-test knob sweep (docs/knob-sweep-plan.md).
# TRIALS file: one line per trial: name|binary|runtime|ENV=VAL;ENV2=VAL2 (env optional).
# Writes raw JSON to $RESULTS/$VERSION/$LABEL/<trial>/<workload>/rep<k>.json and one
# row per run to $RESULTS/$VERSION/index.csv. LABEL is "local" or "aws"; never mix.
set -euo pipefail
: "${TRIALS:?} ${LABEL:?}"
RESULTS="${RESULTS:-results}"; VERSION="${VERSION:-v1}"; REPS="${REPS:-5}"; SEED="${SEED:-1}"
WORKLOADS="${WORKLOADS:-spawn wake timer1ms echo64}"; WARMUP_S="${WARMUP_S:-1}"; MEASURE_S="${MEASURE_S:-3}"
idx="$RESULTS/$VERSION/index.csv"; mkdir -p "$RESULTS/$VERSION"
[ -f "$idx" ] || echo "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file" > "$idx"
host="$(uname -m)-$(nproc)cpu-$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | tr -s ' ' | tr ',' ' ' | sed 's/^ //' || echo unknown)"
# Full SHA of the measured tree; "-dirty" marks uncommitted source changes (CI/CD r1, PR #26).
commit="$(git rev-parse HEAD 2>/dev/null || echo unknown)"
[ "$commit" = unknown ] || git diff --quiet HEAD -- src Cargo.toml Cargo.lock scripts || commit="$commit-dirty"
cells=()
while IFS='|' read -r name bin rt envs; do
  [ -z "$name" ] || [ "${name:0:1}" = "#" ] && continue
  for wl in $WORKLOADS; do for r in $(seq 1 "$REPS"); do cells+=("$name|$bin|$rt|$envs|$wl|$r"); done; done
done < "$TRIALS"
mapfile -t order < <(printf '%s\n' "${cells[@]}" | awk -v s="$SEED" 'BEGIN{srand(s)}{print rand()"\t"$0}' | sort -n | cut -f2-)
printf '%s\n' "${order[@]}" > "$RESULTS/$VERSION/order-$LABEL-seed$SEED.txt"
for c in "${order[@]}"; do
  IFS='|' read -r name bin rt envs wl r <<< "$c"
  d="$RESULTS/$VERSION/$LABEL/$name/$wl"; mkdir -p "$d"; f="$d/rep$r.json"
  pin=(); [ -z "${PIN_CPUS:-}" ] || pin=(taskset -c "$PIN_CPUS")
  ( IFS=';'; for kv in $envs; do [ -n "$kv" ] && export "$kv"; done
    "${pin[@]}" "$bin" "$rt" "$wl" "$WARMUP_S" "$MEASURE_S" "$f" ) >/dev/null 2>"$d/rep$r.err" || { echo "trial $name/$wl/rep$r failed" >&2; continue; }
  read -r p50 p99 p999 n < <(python3 -c "import json,sys;d=json.load(open(sys.argv[1]));print(d['p50'],d['p99'],d['p999'],d['count'])" "$f")
  s="${envs//\"/\"\"}"
  echo "$VERSION,$LABEL,$name,$rt,$wl,$r,\"$s\",$p50,$p99,$p999,$n,\"$host\",$commit,$f" >> "$idx"
done
echo "done: $(($(wc -l < "$idx") - 1)) rows in $idx"

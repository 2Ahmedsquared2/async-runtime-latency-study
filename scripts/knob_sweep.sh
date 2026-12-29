#!/usr/bin/env bash
# One-change-per-test knob sweep (docs/knob-sweep-plan.md).
# TRIALS file: one line per trial: name|binary|runtime|ENV=VAL;ENV2=VAL2 (env optional). A line "# only: <trial>|<workload>[,<workload>...]" keeps a trial to these workloads.
# Writes raw JSON to $RESULTS/$VERSION/$LABEL/<trial>/<workload>/rep<k>.json and one
# row per run to $RESULTS/$VERSION/index.csv. LABEL is "local" or "aws"; never mix.
# A3: MEASURE_S_<workload> overrides MEASURE_S for that workload (size it from measured rates of the slowest runtime for >=100,000
# samples); each row records the measure_s used and the sha256 of the binary that ran.
# A27: REPS_<workload> overrides REPS in the same way. A workload with more repeats than the others has the last blocks to itself.
# A24: with BINARIES set (the list that scripts/before_after_build.sh writes) each row's commit is the one its binary was built from, and a
# binary that is not on the list ends the sweep with exit 5 before the run.
# A27: every run of a sweep gets the same arguments apart from the binary and the test. All write to one file, $RESULTS/$VERSION/run.out, which goes to its
# place after a good run. Until then the program got rep<k>.json itself, whose length depends on the trial's name and on k, and that length alone moved
# the times of wake (docs/round3-registration.md, A27). A failed run leaves no record, with one exception: see keep_reason.
set -euo pipefail
: "${TRIALS:?} ${LABEL:?}"
RESULTS="${RESULTS:-results}"; VERSION="${VERSION:-v1}"; REPS="${REPS:-5}"; SEED="${SEED:-1}"
WORKLOADS="${WORKLOADS:-spawn wake timer1ms echo64}"; WARMUP_S="${WARMUP_S:-1}"; MEASURE_S="${MEASURE_S:-3}"
# A trial that runs longer than warmup + measure + TRIAL_GRACE_S is stopped and recorded as FAILED.
TRIAL_GRACE_S="${TRIAL_GRACE_S:-60}"; KILL_S=5   # KILL_S: a trial that ignores the first signal is killed this much later
[[ "${END_BY:-0}" =~ ^[0-9]+$ ]] || { echo "END_BY='$END_BY' is not a number of seconds" >&2; exit 2; }
# A planted wait belongs to the trials whose line has it. In the environment of the sweep it would be in every run, also those it is compared with.
[ -z "${ARL_PLANT_NS+set}" ] || { echo "ARL_PLANT_NS is set to '$ARL_PLANT_NS' around the sweep: only a trial's own line may set it" >&2; exit 2; }
# Every trial's binary must be there before the first run (2026-12-10: the mimalloc one was not, 0 rows).
# A line that begins with white space or holds a carriage return is refused, also a comment or an empty one, as scripts/round3_trials.py does.
# Both loops also read a last line that has no line end.
missing=0
while IFS='|' read -r name bin rest || [ -n "$name" ]; do
  [[ "$name$bin$rest" != *$'\r'* ]] || { echo "$TRIALS: a line with a carriage return: ${name//$'\r'/ }" >&2; missing=1; continue; }
  [[ "$name" != [[:space:]]* ]] || { echo "$TRIALS: a line that begins with a space: $name" >&2; missing=1; continue; }
  [ -z "$name" ] || [ "${name:0:1}" = "#" ] && continue
  [ -f "$bin" ] && [ -x "$bin" ] || { echo "missing binary, $name: $bin" >&2; missing=1; }
done < "$TRIALS"
# "# only: <trial>|<workload>[,<workload>...]" (A25): that trial runs in these workloads alone; one line a trial. A line that is nearly one is refused,
# because read as a comment it would run the trial everywhere. A sweep may run a part of the workloads of a file: a line may also name one of KNOWN that this
# sweep does not run, and its trial runs in those that are left, or not at all. As soon as a line names an order-burst-* workload, these run only in the
# trials that name them: P1 has three such trials beside 42 for the other tests. estimate() in scripts/round2_launch.sh has the same rules: change both.
KNOWN="spawn wake timer1ms echo64 order-burst-32x200"
declare -A only=() names=(); named_burst=""   # only: the workloads of a trial, with a space before and after each
# The workloads of one line, separated by commas, into $list, or what is wrong with them into $why.
read_list() { local wl; list=" "
  [[ ",$1," != *,,* ]] || { why="an empty name between its commas"; return; }
  while IFS= read -r wl; do
    [[ "$list" != *" $wl "* ]] || { why="$wl is in it twice"; return; }
    [[ " $WORKLOADS $KNOWN " = *" $wl "* ]] || { why="$wl is not one of the workloads of this run ($WORKLOADS) and no other known one"; return; }
    [[ "$wl" != order-burst-* ]] || named_burst=yes
    list+="$wl "
  done <<< "${1//,/$'\n'}"; }
while IFS= read -r line || [ -n "$line" ]; do
  case $line in ''|'#'*|'|'*) ;; *) names["${line%%|*}"]=1 ;; esac
done < "$TRIALS"
while IFS= read -r line || [ -n "$line" ]; do
  [[ "${line,,}" =~ ^#+[[:space:]]*only([^a-z]|$) ]] || continue
  why=""
  if [[ ! "$line" =~ ^'# only: '([^|[:space:]]+)'|'([^|[:space:]]+)$ ]]; then why="not of the form '# only: trial|workload,workload'"
  else name=${BASH_REMATCH[1]} wls=${BASH_REMATCH[2]}
    if [ -z "${names["$name"]:-}" ]; then why="$name is not a trial of this file"
    elif [ -n "${only["$name"]:-}" ]; then why="$name has such a line already"
    else read_list "$wls"; [ -n "$why" ] || only["$name"]=$list; fi
  fi
  [ -z "$why" ] || { echo "$TRIALS: $line: $why" >&2; missing=1; }
done < "$TRIALS"
[ "$missing" = 0 ] || exit 2
cells=()
while IFS='|' read -r name bin rt envs || [ -n "$name" ]; do
  [ -z "$name" ] || [ "${name:0:1}" = "#" ] && continue
  for wl in $WORKLOADS; do
    # uring-fixed is a raw echo pair: it refuses spawn/wake/timer*, so only echo64/echo4k cells exist.
    if [ "$rt" = uring-fixed ]; then case "$wl" in echo64|echo4k) ;; *) continue ;; esac; fi
    if [ -n "${only["$name"]:-}" ]; then [[ "${only["$name"]}" = *" $wl "* ]] || continue
    elif [ -n "$named_burst" ] && [[ "$wl" = order-burst-* ]]; then continue; fi
    rv="REPS_${wl//-/_}"
    for r in $(seq 1 "${!rv:-$REPS}"); do cells+=("$name|$bin|$rt|$envs|$wl|$r"); done; done
done < "$TRIALS"
[ "${#cells[@]}" -gt 0 ] || { echo "$TRIALS: no trial of this file runs in $WORKLOADS" >&2; exit 2; }
idx="$RESULTS/$VERSION/index.csv"; mkdir -p "$RESULTS/$VERSION"
# A record only: without it the runs go on. One for each pass, also those of ROUND=next, which have labels of their own. The pinned pass has tune.txt,
# and must leave the env.txt of the first pass as it is. The label aws alone, of the wake round and of the order round after its first part, gets none: these
# rounds keep a record of the host themselves. The first part of the order round is aws-idle-on, and gets one.
[[ "$LABEL" != aws-?* || "$LABEL" = aws-pinned ]] || [ ! -f "$RESULTS/$VERSION/env.txt" ] || { scripts/host_state.sh "$LABEL" >> "$RESULTS/$VERSION/env.txt"; } 2> /dev/null || true
# STATUS_FILE gets one "FAILED <trial>/<wl>/rep<k>" line per failed trial; the sweep still exits 0.
# TRIAL_HOOK (optional) runs after every trial as: $TRIAL_HOOK <dir> <rep>; its failure never stops the sweep.
STATUS_FILE="${STATUS_FILE:-$RESULTS/$VERSION/status-$LABEL.txt}"; : >> "$STATUS_FILE"
hook() { [ -z "${TRIAL_HOOK:-}" ] || "$TRIAL_HOOK" "$1" "$2" || echo "trial hook failed for $1 rep$2" >&2; }
hdr="version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"
[ -f "$idx" ] || echo "$hdr" > "$idx"
# Review r1 (PR #40): never append 19-column rows under an older header.
[ "$(head -1 "$idx")" = "$hdr" ] || { echo "index header mismatch in $idx: use a new VERSION or move the old index" >&2; exit 2; }
host="$(uname -m)-$(nproc)cpu-$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | tr -s ' ' | tr ',' ' ' | sed 's/^ //' || echo unknown)"
# Full SHA of the measured tree; "-dirty" marks uncommitted source changes (CI/CD r1, PR #26).
commit="$(git rev-parse HEAD 2>/dev/null || echo unknown)"
[ "$commit" = unknown ] || git diff --quiet HEAD -- src Cargo.toml Cargo.lock scripts || commit="$commit-dirty"
# Randomised complete blocks: block r runs every trial x workload once (rep r), each block
# shuffled from one seeded stream; the seed is in the order file name and every index row.
mapfile -t order < <(printf '%s\n' "${cells[@]}" | awk -F'|' -v s="$SEED" 'BEGIN{srand(s)}{print $NF"\t"rand()"\t"$0}' | sort -k1,1n -k2,2g | cut -f3-)
printf '%s\n' "${order[@]}" > "$RESULTS/$VERSION/order-$LABEL-seed$SEED.txt"
# STOP_WITHOUT (optional, names of trials): a whole round without a good run of one of them ends the sweep with exit 6, so that a host that broke is not paid for any longer.
whole_round() { local t; for t in ${STOP_WITHOUT:-}; do
  grep -q "^$VERSION,$LABEL,$t,[^,]*,[^,]*,$1," "$idx" || { echo "STOPPED after round $1: no good run of $t in it" | tee -a "$STATUS_FILE" >&2; exit 6; }; done; }
run="$RESULTS/$VERSION/run.out"   # not .json: scripts/remote_wake_table.py takes every .json file for a record
trap 'rm -f "$run" || true' EXIT
clear_run() { rm -f "$run" "$1" || { echo "STOPPED: cannot remove $run or $1, which the next run would leave in its place" | tee -a "$STATUS_FILE" >&2; exit 7; }; }
# The one record that a failed run leaves: remote_wake ends with 1 and writes the reason in `failed`, and docs/remote-wake.md has it kept and printed.
keep_reason() { [ "$rc" = 1 ] && python3 -c "import json,sys;d=json.load(open(sys.argv[1]));w=isinstance(d,dict) and d.get('failed');sys.exit(not (w and isinstance(w,str)))" "$run" 2>/dev/null && mv "$run" "$1" || true; }
# A25: END_BY (optional, a time in seconds since 1970): a run starts only when it is over by then even if it hangs, and the first one that has no time left ends the
# sweep with exit 8. So a host ends itself, with time to send what it has, and is not cut off by its deadline in the middle of that.
in_time() { awk -v now="$(date +%s)" -v lim="$1" -v kill="$KILL_S" -v end="$END_BY" 'BEGIN{exit (now + lim + kill > end)}'; }
last=1
for c in "${order[@]}"; do
  IFS='|' read -r name bin rt envs wl r <<< "$c"
  [ "$r" = "$last" ] || { whole_round "$last"; last=$r; }
  mv="MEASURE_S_${wl//-/_}"; ms="${!mv:-$MEASURE_S}"
  lim="$(awk -v w="$WARMUP_S" -v m="$ms" -v g="$TRIAL_GRACE_S" 'BEGIN{print w+m+g}')"
  [ -z "${END_BY:-}" ] || in_time "$lim" || { m="STOPPED before $name/$wl/rep$r: it may take ${lim}s and ${KILL_S}s more, and the sweep has to end by second $END_BY"; echo "$m" >> "$STATUS_FILE"; echo "$m" >&2; exit 8; }
  d="$RESULTS/$VERSION/$LABEL/$name/$wl"; mkdir -p "$d"; f="$d/rep$r.json"
  if [ -n "${BINARIES:-}" ]; then
    made="$(scripts/built_from.sh "$bin")" || { echo "FAILED $name/$wl/rep$r (another binary)" >> "$STATUS_FILE"; exit 5; }
    read -r commit bsha <<< "$made"
  else bsha="$(sha256sum "$bin" | cut -d' ' -f1)"; fi
  clear_run "$f"
  pin=(); [ -z "${PIN_CPUS:-}" ] || pin=(taskset -c "$PIN_CPUS")
  rc=0
  ( IFS=';'; for kv in $envs; do [ -n "$kv" ] && export "$kv"; done
    timeout --foreground -k "$KILL_S" "$lim" "${pin[@]}" "$bin" "$rt" "$wl" "$WARMUP_S" "$ms" "$run" ) >/dev/null 2>"$d/rep$r.err" || rc=$?
  if [ "$rc" != 0 ]; then
    why=""; case $rc in 124) why=" (stopped after ${lim}s)" ;; 137) why=" (killed: over ${lim}s, or out of memory)" ;; esac
    echo "trial $name/$wl/rep$r failed$why" >&2; echo "FAILED $name/$wl/rep$r$why" >> "$STATUS_FILE"; keep_reason "$f"; hook "$d" "$r"; continue
  fi
  if ! read -r p50 p99 p999 n < <(python3 -c "import json,sys;d=json.load(open(sys.argv[1]));print(d['p50'],d['p99'],d['p999'],d['count'])" "$run"); then
    echo "FAILED $name/$wl/rep$r (unreadable json)" >> "$STATUS_FILE"; hook "$d" "$r"; continue
  fi
  mv "$run" "$f"
  s="${envs//\"/\"\"}"
  echo "$VERSION,$LABEL,$name,$rt,$wl,$r,\"$s\",$p50,$p99,$p999,$n,\"$host\",$commit,$f,$ms,$bsha,$(( n >= 100000 ? 1 : 0 )),$r,$SEED" >> "$idx"
  hook "$d" "$r"
done
whole_round "$last"
echo "done: $(($(wc -l < "$idx") - 1)) rows in $idx; $(grep -c ^FAILED "$STATUS_FILE" || true) failed (see $STATUS_FILE)"
exit 0

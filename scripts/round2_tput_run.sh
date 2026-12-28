#!/usr/bin/env bash
# ROUND=tput on the host: pinned one-core runs. Server CPU 3; generator on the six other physical cores from round2_pick_cpus.sh;
# siblings stay idle. Its own file because EC2 takes at most 16384 bytes of user data. Called by round2_user_data.sh, which sets
# ROUND_DIR, TRIALS_FILE, HOST_INDEX, TPUT_STAGE, WORKLOADS, RUNS and SEED. TPUT_STAGE=cal runs both workloads and then the knob tests.
# Time of a run at most: mst 2 s of probe, 12 steps of 3.5 s, and 2 s of drain on the 8 of them that can fail = 60 s, limit 90 s;
# full adds 10 points of 4.5 s and 2 s of drain each = 125 s, limit 180 s. TPUT_STAGE=nagle (A20) is full with one more point, the burst at
# the second ladder rate = 132 s. TPUT_STAGE=rounds (A23) is mst, as t0; rt2 (A22) is full, as t1.
# TPUT_STAGE=options (A26) is as nagle, with the burst, on echo64r only. Each line of its host file also has rep, the round.
# TPUT_STAGE=floor is mst, and then scripts/floor_run.sh takes the profiles.
# TPUT_STAGE=main (A24) is full too, with two commits of rt2: it needs BINARIES, the list that scripts/before_after_build.sh writes. Each line of
# the host file then also has rep, commit and bin_sha256, and a binary that is not on the list ends the host with exit 5 before the run.
# TPUT_STAGE=joined (A28) has no search: a run is five programs, one for each of the rates below, 4 s measured each, limit 30 s each. A line of its
# host file is {"rep": n, "steps": [what each program printed]}. A step that fails is left out and costs its own rate only.
set -euo pipefail
ladder=""; rates=""; burst=""
RATES="350000 500000 650000 800000 950000"   # joined, requests a second: the ones of Amendment A28
case ${TPUT_STAGE:-} in t0|cal|rounds|floor) mode=mst lim=90 ;; t1|nagle|rt2|main|options) mode=full lim=180 ;; joined) mode=fixed lim=30 ;; *) echo "round2: TPUT_STAGE=${TPUT_STAGE:-} is not cal, t0, t1, nagle, rounds, rt2, floor, options, joined or main" >&2; exit 64 ;; esac
case $TPUT_STAGE:${WORKLOADS:-} in t[01]:echo64r|t[01]:echo4kr|nagle:echo64r|nagle:echo4kr|rounds:echo64r|rounds:echo4kr|rt2:echo64r|rt2:echo4kr|floor:echo64r|main:echo64r|options:echo64r|joined:echo64r|cal:"echo64r echo4kr") ;; *) echo "round2: WORKLOADS=${WORKLOADS:-} is not what TPUT_STAGE=$TPUT_STAGE takes" >&2; exit 64 ;; esac
[ "$TPUT_STAGE" != main ] || [ -n "${BINARIES:-}" ] || { echo "round2: TPUT_STAGE=main needs BINARIES, the list of the two binaries" >&2; exit 64; }
eval "$(scripts/round2_pick_cpus.sh)"
gen=""
IFS=, read -ra pins <<< "$PIN"
for c in "${pins[@]}"; do [ "$c" = 3 ] && continue; gen="${gen:+$gen,}$c"; done
[ "$(awk -F, '{print NF}' <<< "$gen")" = 6 ] || { echo "round2: need six generator CPUs beside server CPU 3, PIN=$PIN" >&2; exit 64; }
if [ "$mode" = full ]; then
  [ -f configs/throughput/ladder ] || { echo "round2: configs/throughput/ladder is not there" >&2; exit 64; }
  while IFS= read -r line || [ -n "$line" ]; do
    case $line in ''|'#'*) continue ;; esac
    [ "${line%%|*}" = "$WORKLOADS" ] || continue
    rates=${line#*|}; break
  done < configs/throughput/ladder
  [[ "$rates" =~ ^[1-9][0-9]*,[1-9][0-9]*,[1-9][0-9]*,[1-9][0-9]*$ ]] || { echo "round2: configs/throughput/ladder has no line for $WORKLOADS" >&2; exit 64; }
  ladder=$rates
  case $TPUT_STAGE in nagle|options) IFS=, read -r _ burst _ <<< "$rates" ;; esac
fi
mkdir -p results/$ROUND_DIR
{ scripts/host_state.sh tput >> results/$ROUND_DIR/env.txt; } 2> /dev/null || true   # a record only: without it the runs go on
# Every repeat runs each trial once, in an order shuffled from one seeded stream, as scripts/knob_sweep.sh does: a host
# that drifts then moves all trials alike, not one trial's whole block.
out=results/$ROUND_DIR; host=$out/host-$HOST_INDEX.jsonl
order=$out/order-tput-seed${SEED:-1}.txt
while IFS='|' read -r name bin rt envs || [ -n "$name" ]; do
  case $name in ''|'#'*) continue ;; esac
  for wl in $WORKLOADS; do for r in $(seq 1 "${RUNS:-10}"); do echo "$name|$bin|$rt|$envs|$wl|$r"; done; done
done < "$TRIALS_FILE" | awk -F'|' -v s="${SEED:-1}" 'BEGIN{srand(s)}{print $NF"\t"rand()"\t"$0}' | sort -k1,1n -k2,2g | cut -f3- > "$order"
: > "$host"   # one line a good run: the input of scripts/tput_verdict.py
# options: without 20 good runs of each of these nothing in A26 has a result, so a round without one ends the host with exit 6, as in scripts/knob_sweep.sh
need=""; [ "$TPUT_STAGE" != options ] || need="rt2-base rt2-twin smol-final smol-final-twin"
# joined: a rate at which one of these had a step that is not valid has no result on this host. The other rates go on; without any left the host ends.
floor=" rt2-buffered rt2-buffered-twin smol-buffered smol-buffered-twin "
stopped() { local m="STOPPED after round $last: $1"; echo "$m" >> $out/status.txt; echo "$m" >&2; exit 6; }
all_lost() { local rate v m=""   # lost_<rate>: which trial lost it, and in which round
  for rate in $RATES; do v=lost_$rate; [ -n "${!v:-}" ] || return 0; m="$m${m:+, }$rate lost by ${!v}"; done
  stopped "no rate left ($m)"; }
# One program, with the settings of the trial. $1: the rate of a step of joined, else empty.
# || exit: set -e is off on the left of ||, and a run without its settings would be measured as its base
measure() { ( IFS=';'; for kv in $envs; do [ -z "$kv" ] || export "$kv" || exit 64; done
      export ARL_TPUT_SERVER_CPU=3 ARL_TPUT_GEN_CPUS=$gen ARL_TPUT_MODE=$mode ARL_TRIAL=$name
      [ -z "$ladder" ] || export ARL_TPUT_LADDER=$ladder
      [ -z "$burst" ] || export ARL_TPUT_BURST=$burst
      [ -z "$1" ] || export ARL_TPUT_RATE=$1 ARL_TPUT_SECS=4 || exit 64
      exec timeout --foreground -k 5 "$lim" taskset -c "3,$gen" "$bin" "$rt" "$wl" ); }
failed_why() { why=""; case $rc in 124) why=" (stopped after ${lim}s)" ;; 137) why=" (killed: over ${lim}s, or out of memory)" ;; esac; }
# between two runs, so nothing is sent during a measurement; a failed upload never stops the runs
upload() { [ -z "${TRIAL_HOOK:-}" ] || "$TRIAL_HOOK" "$d" "$r" < /dev/null || echo "trial hook failed for $d rep$r" >&2; }
# The five steps of a run of joined. rep<r>.json gets what the good ones printed, one a line; what a bad one printed goes to rep<r>.err.
five_steps() { local rate rc why v
  : > "$d/rep$r.json"; : > "$d/rep$r.err"
  for rate in $RATES; do
    rc=0 v=0; measure "$rate" > "$d/step" 2>> "$d/rep$r.err" < /dev/null || rc=$?
    [ "$rc" != 143 ] || exit 143   # ended from outside, by the deadline: the run that was cut has no line
    failed_why
    # exit 3: a good record of a step whose senders were late (lag p99 over 50 us). Lost requests, with no lag then, are a result and not a fault.
    [ "$rc" != 0 ] || python3 -c 'import json,sys
s = open(sys.argv[1]).read().strip()
o = json.loads(s)
if "\n" in s or not isinstance(o, dict) or not isinstance(o.get("valid"), bool): sys.exit(1)
print(s)
lag = o.get("lag_p99")
sys.exit(0 if o["valid"] and (lag is None or lag <= 50000) else 3)' "$d/step" >> "$d/rep$r.json" 2>/dev/null || v=$?
    case $v in 0|3) ;; *) rc=1 why=" (not one line of json)" ;; esac
    [ "$rc" = 0 ] || { cat "$d/step" >> "$d/rep$r.err"; echo "FAILED $name/$wl/rep$r at $rate$why" >> $out/status.txt; }
    if [ "$rc:$v" != 0:0 ] && [[ $floor = *" $name "* ]]; then v=lost_$rate
      [ -n "${!v:-}" ] || { printf -v "$v" %s "$name in round $r"; echo "LOST $rate: $name had no valid step at it in round $r" >> $out/status.txt; }; fi
  done
  rm -f "$d/step"
  [ ! -s "$d/rep$r.json" ] || python3 -c 'import json,sys
print(json.dumps({"rep": int(sys.argv[2]), "steps": [json.loads(l) for l in open(sys.argv[1])]}))' "$d/rep$r.json" "$r" >> "$host"; }
good=" " last=1
while IFS='|' read -r name bin rt envs wl r; do
  [ "$r" = "$last" ] || { for t in $need; do
    [[ $good = *" $t:$last "* ]] || stopped "no good run of $t in it"; done
    [ "$TPUT_STAGE" != joined ] || all_lost; last=$r; }
  d=$out/$name/$wl; mkdir -p "$d"
  [ "$TPUT_STAGE" != joined ] || { five_steps; upload; continue; }
  made=(); [ "$TPUT_STAGE" != options ] || made=("$r")   # the scorer counts whole rounds when the deadline cut a host off
  if [ -n "${BINARIES:-}" ]; then
    m=$(scripts/built_from.sh "$bin") || { echo "FAILED $name/$wl/rep$r (another binary)" >> $out/status.txt; exit 5; }
    made=("$r" $m)
  fi
  rc=0; measure "" > "$d/rep$r.json" 2> "$d/rep$r.err" < /dev/null || rc=$?
  [ "$TPUT_STAGE:$rc" != options:143 ] || exit 143   # ended from outside, by the deadline: not a run that failed
  failed_why
  # one bad line in the host file would stop the scorer, so only one line that is a JSON object goes in
  if [ "$rc" = 0 ] && ! python3 -c 'import json,sys
s = open(sys.argv[1]).read().strip()
if "\n" in s or not isinstance(json.loads(s), dict): sys.exit(1)
if len(sys.argv) > 2:
    s = json.dumps({**json.loads(s), "rep": int(sys.argv[2]), **dict(zip(("commit", "bin_sha256"), sys.argv[3:]))})
print(s)' "$d/rep$r.json" "${made[@]}" >> "$host" 2>/dev/null; then rc=1 why=" (not one line of json)"; fi
  if [ "$rc" = 0 ]; then good="$good$name:$r "; else echo "FAILED $name/$wl/rep$r$why" >> $out/status.txt; fi
  upload
done < "$order"
[ -s "$host" ] || { echo "round2: every run failed, see $out/status.txt" >&2; exit 1; }
[ "$TPUT_STAGE" != floor ] || { GEN_CPUS=$gen scripts/floor_run.sh profile "$host" "$out/floor"; exit; }
[ "$TPUT_STAGE" = cal ] || exit 0
# cal only, after the measuring: this builds the binary again without mini-knob. The outcome is for the reader and does not change the status of
# the host. No --foreground: at the limit the test processes must stop too, not only cargo.
# 480 s, so that a slow build here does not take a good calibration past the host's 40 minute deadline.
rc=0; timeout -k 5 480 cargo test --release --locked --test w2_knobs > $out/w2_knobs.txt 2>&1 < /dev/null || rc=$?
echo "exit=$rc" >> $out/w2_knobs.txt

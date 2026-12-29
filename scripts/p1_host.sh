#!/usr/bin/env bash
# The parts of a host of the paid latency run P1 (docs/p1-registration.md) that no other round has. Called by round2_user_data.sh from the root of the checkout.
#   table   the lines of configs/rt2/p1.hosts, without its comments. round2_launch.sh reads the hosts through this too.
#   check   prints the passes of host HOST_INDEX: both, ordinary or quiet. Exit 66, before any build, when its CPU is not the one of the table, or
#           when SEED or MAX_RUN_MIN, which the launcher took from its own copy of the table, are others, or when the CPUs of the quiet pass do not show the
#           idle states that its line says. It only reads.
#   no_idle <cpu>...   status 0 only when the line of host HOST_INDEX says that it has no idle states and none of these CPUs shows one. For scripts/round2_host_tune.sh
#   env     lines for env.txt: glibc (before 2.35 the notifier's CPU count costs more, outside the timed span), and whether CPUs 1 and 2 (the feeds of
#           the order cell) and 3 (the program) are free in the quiet pass. When they are not, that is on record and the host goes on. The free disk space after the builds.
#   rest    second boot, after the quiet pass and in its state: the order cell, then the counters of spawn before and after #229
# Env of rest: PIN, RUNS, END_BY, BINARIES. The counters are outside index.csv, and whatever goes wrong with them is written down and costs the host nothing.
set -euo pipefail
HOSTS_FILE=configs/rt2/p1.hosts TRIALS=configs/rt2/p1.trials OUT=results/rt2-p1/counters
CPUS=${SYSFS_CPU:-/sys/devices/system/cpu}
table() { grep -v '^#' "$HOSTS_FILE"; }

# Does the line of this host say that it goes without idle states? Only the word "none" on a c6a.2xlarge does. Another word, or no word, means that they have to be there.
may_lack_idle() { local type idle
  IFS='|' read -r _ type _ _ _ _ _ _ idle < <(table | grep "^${HOST_INDEX:?}|") && [ "$type|$idle" = "c6a.2xlarge|none" ]; }
no_idle() { local c s
  [ $# -gt 0 ] && may_lack_idle || return 1
  for c; do [ -d "$CPUS/cpu$c" ] || return 1
    for s in "$CPUS/cpu$c"/cpuidle/state*; do [ ! -e "$s" ] || return 1; done; done; }

check() { local type want have seed min passes PIN="" c s n
  no() { echo "host ${HOST_INDEX:-}: $1; nothing was built or measured" >&2; exit 66; }
  IFS='|' read -r _ type want _ _ seed min passes _ < <(table | grep "^${HOST_INDEX:?}|") || no "not in $HOSTS_FILE"
  have=$(grep -m1 'model name' "${CPUINFO:-/proc/cpuinfo}" | cut -d: -f2 | tr -s ' ') || have=""
  [ -n "$want" ] && [[ "$have" == *"$want"* ]] || no "a $type has to have a $want, and this one has:${have:- no model name}"
  [ "${SEED:-}/${MAX_RUN_MIN:-}" = "$seed/$min" ] || no "started with seed ${SEED:-} and ${MAX_RUN_MIN:-} minutes, and the table has $seed and $min"
  # Now, and not in the second boot: a host that cannot have the quiet pass of its line would only find out after the ordinary one is paid for.
  eval "$(scripts/round2_pick_cpus.sh)"; [ -n "$PIN" ] || no "the CPUs of the quiet pass cannot be told"
  if may_lack_idle; then no_idle ${PIN//,/ } || no "one of the CPUs $PIN shows idle states, and its line in the table says that there are none"
  else for c in ${PIN//,/ }; do n=0
    for s in "$CPUS/cpu$c"/cpuidle/state[1-9]*/disable; do [ ! -e "$s" ] || n=$((n+1)); done
    [ $n -gt 0 ] || no "CPU $c shows no idle state that can be turned off, and its line in the table does not allow that"; done; fi
  case $passes in ordinary,quiet) echo both ;; ordinary|quiet) echo "$passes" ;; *) no "the table has no such passes: $passes" ;; esac; }

env_lines() { local PIN="" c free=free
  echo "glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d' ' -f2)"
  eval "$(scripts/round2_pick_cpus.sh)"
  for c in 1 2 3; do [[ ",$PIN," == *",$c,"* ]] || free="NOT FREE"; done
  echo "quiet_pass_cpus=$PIN"; echo "cpus_1_2_3=$free"
  echo "disk_free_gb=$(df -Pk . | awk 'NR==2 {printf "%.1f", $4*1024/1e9}')"; }

# Five runs of each, one after the other in the order a b b a a b b a a b. At worst 10 runs of 1 + 10 + 15 + 5 s and 125 s for the installation.
# Every run writes its record to one file, which then gets its name, as in scripts/knob_sweep.sh: the length of that argument alone can move the times.
counters() { local n k bin rt env got=0 all=0 need=435 a=rt2-pre229 b=rt2-at229 run=$OUT/run.out
  note() { echo "counters: $1"; echo "$1" >> "$OUT/notes.txt"; }
  mkdir -p "$OUT" || return 0
  [ $(($(date +%s) + need)) -le "${END_BY:?}" ] || { note "not run: no time for them before second $END_BY"; return 0; }
  timeout -k 5 120 dnf install -y perf > /dev/null 2>&1 || { note "not run: perf cannot be installed"; return 0; }
  for n in $a $b $b $a $a $b $b $a $a $b; do
    all=$((all+1)); k=$(( (all+1)/2 ))
    IFS='|' read -r _ bin rt env < <(grep "^$n|" "$TRIALS") || { note "$n is not in $TRIALS"; return 0; }
    scripts/built_from.sh "$bin" > /dev/null || { note "stopped: $bin is another program than the one that was built"; return 0; }
    rm -f "$run"
    if env "$env" timeout -k 5 26 taskset -c "$PIN" perf stat -x, -e cycles,instructions,branches,branch-misses,L1-dcache-load-misses -o "$OUT/$n-$k.txt" -- \
      "$bin" "$rt" spawn 1 10 "$run" > /dev/null 2> "$OUT/$n-$k.err" && mv "$run" "$OUT/$n-$k.json"; then got=$((got+1)); else echo "$n-$k failed" >> "$OUT/notes.txt"; fi
  done
  rm -f "$run"; note "$got of $all runs"
  ! grep -hv '^#' "$OUT"/rt2-*.txt 2>/dev/null | grep -q '^<not ' || note "this host gives no counters, or not all of them"; }

case ${1:-} in
  table) table ;;
  check) check ;;
  no_idle) shift; no_idle "$@" ;;
  env) env_lines ;;
  rest)
    TRIALS=$TRIALS WORKLOADS=order-burst-32x200 LABEL=aws-order MEASURE_S=32 REPS=${RUNS:?} VERSION=rt2-p1 PIN_CPUS=${PIN:?} scripts/knob_sweep.sh
    counters || true ;;
  *) echo "usage: $0 table|check|no_idle|env|rest" >&2; exit 64 ;;
esac

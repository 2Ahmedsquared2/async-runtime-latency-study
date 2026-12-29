#!/usr/bin/env bash
# Pinned-host tuning for round 2 (root, on the benchmark instance only). Never run on a laptop.
# Run it from a unit in bench.slice, whose AllowedCPUs are the isolated CPUs (see round2_user_data.sh). It turns that
# slice into a cpuset partition of type root: no other process runs there, and inside it the scheduler still balances
# threads over the CPUs. With isolcpus it does not, and a multi-thread runtime stays on one CPU.
# https://docs.kernel.org/admin-guide/cgroup-v2.html (cpuset.cpus.partition). DRY_RUN=1 prints only.
# Env: ISOLATED_CPUS, PIN_CPUS (lists from round2_pick_cpus.sh); TUNE_FILE (record of the result, optional); SYSFS (default /sys) for tests.
# TUNE_ONLY=idle turns off the idle states on PIN_CPUS and does nothing else: no partition, workqueue mask, governor or irqbalance stop.
# It is for a pass that separates the idle states from the rest of the pinned pass (docs/screening-next-registration.md, idea 3).
set -euo pipefail
run() { if [ "${DRY_RUN:-0}" = 1 ]; then echo "DRY: $*"; else "$@"; fi; }
cpulist() { tr , '\n' <<< "$1" | awk -F- '{for (i = $1; i <= $NF; i++) print i}'; }   # 1-3,5 -> one CPU a line
ISO=${ISOLATED_CPUS:-2-5}; PIN=${PIN_CPUS:-$ISO}; SYS=${SYSFS:-/sys}; CPU=$SYS/devices/system/cpu
# A CPU list is digits, ranges and commas. Anything else makes cpulist's awk count to infinity, as root, so refuse it first.
# At most 4 digits a number (a range of 99999999999 would keep cpulist busy for hours) and a range runs upward (5-3 gives no CPU).
LIST='^[0-9]{1,4}(-[0-9]{1,4})?(,[0-9]{1,4}(-[0-9]{1,4})?)*$'
bad_list() { echo "bad CPU list: PIN_CPUS='$PIN' ISOLATED_CPUS='$ISO' (want up to 4 digits a number, ranges that go up, commas, such as 1-3,5)" >&2; exit 2; }
[[ $PIN =~ $LIST && $ISO =~ $LIST ]] || bad_list
for part_ in ${PIN//,/ } ${ISO//,/ }; do
  # 10# stops a leading zero from being read as octal
  [[ $part_ != *-* ]] || [ $((10#${part_%-*})) -le $((10#${part_#*-})) ] || bad_list
done
[ -n "$(cpulist "$PIN")" ] && [ -n "$(cpulist "$ISO")" ] || bad_list
ONLY=${TUNE_ONLY:-all}; [ "$ONLY" = all ] || [ "$ONLY" = idle ] || { echo "TUNE_ONLY must be idle or unset, not '$ONLY'" >&2; exit 2; }
part=$SYS/fs/cgroup/bench.slice/cpuset.cpus.partition; wq=$SYS/devices/virtual/workqueue/cpumask
# TUNE_FILE gets what the host has when this script ends, also after a failure: every value is read back, none is what was written.
rd() { local v; v=$(cat "$1" 2>/dev/null) || v=""; echo "${v:-unreadable}"; }
record() { local c s off=0 all=0
  for c in $(cpulist "$PIN"); do for s in "$CPU/cpu$c"/cpuidle/state[1-9]*/disable; do
    [ -e "$s" ] || continue; all=$((all+1)); [ "$(rd "$s")" != 1 ] || off=$((off+1))
  done; done
  echo "tune_exit=$1"; [ "$ONLY" = all ] || echo "tune_only=$ONLY"; echo "isolated_cpus=$ISO"; echo "pinned_cpus=$PIN"
  echo "partition=$(rd "$part")"; echo "effective_cpus=$(rd "${part%.partition}.effective")"; echo "workqueue_cpumask=$(rd "$wq")"
  echo "idle_states_off=$off of $all on the pinned CPUs"; [ -z "$MISSING" ] || echo "idle_states_missing=$MISSING"
  echo "governors=$(for c in "$CPU"/cpu*/cpufreq/scaling_governor; do [ ! -e "$c" ] || rd "$c"; done | sort | uniq -c | awk '{printf "%s%s x%s", (NR > 1 ? "," : ""), $2, $1} END {if (!NR) printf "none"}')"
}
on_exit() { local rc=$?; set +e
  [ -n "${TUNE_FILE:-}" ] && [ "${DRY_RUN:-0}" != 1 ] || exit $rc
  # a pinned pass whose settings are not on record is not worth paying for
  { mkdir -p "$(dirname "$TUNE_FILE")" && record $rc > "$TUNE_FILE"; } || { echo "cannot write $TUNE_FILE" >&2; [ $rc != 0 ] || rc=1; }
  exit $rc; }
MISSING=""   # why a pass without a single idle state is allowed, for the record
p1() { [ "${ROUND:-}:${RT2_STAGE:-}:$ONLY" = rt2:p1:all ]; }   # the quiet pass of P1 (docs/p1-registration.md)
# A record of an earlier boot: the machine went down in the quiet pass. From its start again the index would have runs twice, and scripts/p1_verdict.py neither reads such a host
# nor lets it be given up. Before the trap, so that the record of the first start stays.
! p1 || [ -z "${TUNE_FILE:-}" ] || [ ! -e "$TUNE_FILE" ] || { echo "the quiet pass was started before, in an earlier boot; it is not run twice" >&2; exit 1; }
trap on_exit EXIT
if [ "$ONLY" = all ]; then
run sh -c "echo root > $part"
if [ "${DRY_RUN:-0}" != 1 ]; then
  # The kernel takes the write also when the partition cannot be made; only reading it back tells.
  [ "$(cat "$part")" = root ] || { echo "bench.slice is not a partition root: $(cat "$part")" >&2; exit 1; }
  n=$(taskset -c "$PIN" nproc)
  [ "$n" = "$(cpulist "$PIN" | wc -l | tr -d ' ')" ] || { echo "only $n of the CPUs $PIN can be used from here" >&2; exit 1; }
fi
# Kernel work that is not bound to a CPU: a root partition leaves it alone, so keep it on the other CPUs.
# The mask is hex, in words of 32 bits, highest first.
iso=" $(cpulist "$ISO" | tr '\n' ' ')"; words=(); top=0; mask=""
for d in "$CPU"/cpu[0-9]*; do
  c=${d##*cpu}; [[ $c =~ ^[0-9]+$ && $iso != *" $c "* ]] || continue
  words[c/32]=$(( ${words[c/32]:-0} | 1 << c % 32 )); [ $((c/32)) -le $top ] || top=$((c/32))
done
for ((i=top; i>=0; i--)); do mask+=${mask:+,}$(printf '%08x' "${words[i]:-0}"); done
run sh -c "echo $mask > $wq"
for g in "$CPU"/cpu*/cpufreq/scaling_governor; do [ -e "$g" ] || [ "${DRY_RUN:-0}" = 1 ] || continue; run sh -c "echo performance > $g"; done
fi
# C-states off: every idle state but state0, which is polling, on each CPU the benchmark runs on. Not on their SMT siblings:
# a sibling that polls instead of sleeping takes time from the same core. Some instance types do not show the states.
# Without a single one that reads back as off the pass is not a pinned one, so the script fails.
# One exception: a host of P1 whose line in configs/rt2/p1.hosts says that its guest shows none, and whose pinned CPUs do show none. States that are there and stay on still end it.
n=0; off=0
for c in $(cpulist "$PIN"); do for s in "$CPU/cpu$c"/cpuidle/state[1-9]*/disable; do
  [ -e "$s" ] || continue; run sh -c "echo 1 > $s"; n=$((n+1)); [ "$(rd "$s")" != 1 ] || off=$((off+1))
done; done
echo "C-states: $n idle states turned off on CPUs $PIN"
# shellcheck disable=SC2046 # one argument a CPU
if [ $n = 0 ] && p1 && SYSFS_CPU=$CPU "$(dirname "$0")/p1_host.sh" no_idle $(cpulist "$PIN"); then
  MISSING="allowed for host $HOST_INDEX by configs/rt2/p1.hosts"; echo "C-states: none found, $MISSING"
else
[ "$off" != 0 ] || [ "${DRY_RUN:-0}" = 1 ] || { echo "no idle state is off on the CPUs $PIN ($n found)" >&2; exit 1; }
# In P1 all of them have to be off. The c7i.2xlarge (9 states on three CPUs) and the c8i.2xlarge (12) looked at so far turned all of theirs off.
! p1 || [ "$off" = "$n" ] || [ "${DRY_RUN:-0}" = 1 ] || { echo "only $off of $n idle states are off on the CPUs $PIN" >&2; exit 1; }
fi
# busy_poll sysctls intentionally NOT set here: they belong only to a wired nic-busypoll trial (one change per comparison).
[ "$ONLY" != all ] || run systemctl stop irqbalance || true

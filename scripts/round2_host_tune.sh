#!/usr/bin/env bash
# Pinned-host tuning for round 2 (root, on the benchmark instance only). Never run on a laptop.
# Run it from a unit in bench.slice, whose AllowedCPUs are the isolated CPUs (see round2_user_data.sh). It turns that
# slice into a cpuset partition of type root: no other process runs there, and inside it the scheduler still balances
# threads over the CPUs. With isolcpus it does not, and a multi-thread runtime stays on one CPU.
# https://docs.kernel.org/admin-guide/cgroup-v2.html (cpuset.cpus.partition). DRY_RUN=1 prints only.
# Env: ISOLATED_CPUS, PIN_CPUS (lists from round2_pick_cpus.sh); SYSFS (default /sys) for tests.
set -euo pipefail
run() { if [ "${DRY_RUN:-0}" = 1 ]; then echo "DRY: $*"; else "$@"; fi; }
cpulist() { tr , '\n' <<< "$1" | awk -F- '{for (i = $1; i <= $NF; i++) print i}'; }   # 1-3,5 -> one CPU a line
ISO=${ISOLATED_CPUS:-2-5}; PIN=${PIN_CPUS:-$ISO}; SYS=${SYSFS:-/sys}; CPU=$SYS/devices/system/cpu
part=$SYS/fs/cgroup/bench.slice/cpuset.cpus.partition; wq=$SYS/devices/virtual/workqueue/cpumask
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
# C-states off: every idle state but state0, which is polling, on each CPU the benchmark runs on. Not on their SMT siblings:
# a sibling that polls instead of sleeping takes time from the same core. Some instance types do not show the states.
n=0
for c in $(cpulist "$PIN"); do for s in "$CPU/cpu$c"/cpuidle/state[1-9]*/disable; do
  [ -e "$s" ] || continue; run sh -c "echo 1 > $s"; n=$((n+1))
done; done
echo "C-states: $n idle states turned off on CPUs $PIN"
# busy_poll sysctls intentionally NOT set here: they belong only to a wired nic-busypoll trial (one change per comparison).
run systemctl stop irqbalance || true

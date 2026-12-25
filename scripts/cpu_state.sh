#!/usr/bin/env bash
# cpu_state.sh <cpu>...: the CPU model, and of each CPU the governor and the idle states, where 1 means that a state is turned off.
# For the reader of env.txt only. Nothing is tuned, and a file that is missing or cannot be read stops nothing.
set -euo pipefail
sys=${SYSFS_CPU:-/sys/devices/system/cpu}
m=$(grep -m1 '^model name' "${CPUINFO:-/proc/cpuinfo}" 2> /dev/null) || m=": unknown"; echo "cpu_model=${m#*: }"
for c; do
  g=$(cat "$sys/cpu$c/cpufreq/scaling_governor" 2> /dev/null) || g=none
  idle=""; for s in "$sys/cpu$c"/cpuidle/state*; do [ ! -r "$s/disable" ] || idle="$idle,$(cat "$s/name" 2> /dev/null || echo unknown):$(cat "$s/disable" 2> /dev/null || echo unknown)"; done
  idle=${idle#,}; echo "cpu$c governor=$g idle_off=${idle:-none}"
done

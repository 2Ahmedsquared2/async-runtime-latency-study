#!/usr/bin/env bash
# Sibling-aware CPU choice. Core 0 (and its SMT sibling) stays for housekeeping.
# ISOLATE = every hardware thread of the other cores (so no unpinned work shares a core with the benchmark);
# PIN     = one thread per isolated core (the benchmark never shares a physical core with itself).
# Env: SYSFS_CPU (default /sys/devices/system/cpu) for tests.
set -euo pipefail
root=${SYSFS_CPU:-/sys/devices/system/cpu}
declare -A seen; iso=(); pin=()
expand() { local p a b; IFS=, read -ra p <<< "$1"; for a in "${p[@]}"; do
  if [[ $a == *-* ]]; then for ((b=${a%-*}; b<=${a#*-}; b++)); do echo $b; done; else echo "$a"; fi; done; }
cpus=$(for d in "$root"/cpu[0-9]*; do echo "${d##*cpu}"; done | sort -n)
house=$(expand "$(cat "$root/cpu0/topology/thread_siblings_list")" | tr '\n' ' ')
for c in $cpus; do
  sib=$(cat "$root/cpu$c/topology/thread_siblings_list" 2>/dev/null) || continue  # offline CPU
  [[ " $house " == *" $c "* ]] && continue
  iso+=("$c")
  [ -n "${seen[$sib]:-}" ] && continue
  seen[$sib]=1; pin+=("$c")
done
[ ${#pin[@]} -gt 0 ] || { echo "no cores left after housekeeping core" >&2; exit 1; }
(IFS=,; echo "ISOLATE=${iso[*]}"; echo "PIN=${pin[*]}")

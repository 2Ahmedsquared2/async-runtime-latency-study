#!/usr/bin/env bash
# host_state.sh <label>: clock source, turbo, CPU model, and governor and idle states of every CPU, for the reader of env.txt. It reads and sets nothing.
# no_turbo=0 or boost=1 means that turbo is allowed; a host shows one of the two files, or none. A pinned pass has tune.txt instead.
set -euo pipefail
sys=${SYSFS_CPU:-/sys/devices/system/cpu}
one() { local v; v=$(cat "$1" 2> /dev/null) || v=none; echo "${v:-none}"; }
echo "host_state=$1"
echo "clocksource=$(one "${sys%/*}/clocksource/clocksource0/current_clocksource")"
echo "no_turbo=$(one "$sys/intel_pstate/no_turbo")"
echo "boost=$(one "$sys/cpufreq/boost")"
cpus=$(for d in "$sys"/cpu[0-9]*; do [ ! -d "$d" ] || echo "${d##*cpu}"; done | sort -n)
# shellcheck disable=SC2086 # one argument a CPU
exec "$(dirname "$0")/cpu_state.sh" $cpus

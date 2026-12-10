#!/usr/bin/env bash
# Pinned-host tuning for round 2 (root, on the benchmark instance only). Never run on a laptop.
# isolcpus is a boot parameter: set it via GRUB before this script (see docs/round2-plan.md);
# this script verifies it and applies the runtime-settable parts. DRY_RUN=1 prints only.
set -euo pipefail
run() { if [ "${DRY_RUN:-0}" = 1 ]; then echo "DRY: $*"; else "$@"; fi; }
ISO=${ISOLATED_CPUS:-2-5}
if [ "${DRY_RUN:-0}" != 1 ]; then
  grep -q "isolcpus=.*$ISO" /proc/cmdline || { echo "isolcpus=$ISO missing from /proc/cmdline" >&2; exit 1; }
fi
for g in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do [ -e "$g" ] || [ "${DRY_RUN:-0}" = 1 ] || continue; run sh -c "echo performance > $g"; done
run sh -c 'echo 1 > /sys/devices/system/cpu/cpu0/cpuidle/state1/disable' || true   # C-states off (best effort; Nitro may not expose)
# busy_poll sysctls intentionally NOT set here: they belong only to a wired nic-busypoll trial (one change per comparison).
run systemctl stop irqbalance || true

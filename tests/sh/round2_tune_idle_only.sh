# round2_host_tune.sh with TUNE_ONLY=idle: only the CPU idle states are turned off (idea 3 of docs/screening-next-registration.md).
# The partition, the workqueue mask, the governor and irqbalance are left alone, and the tune record says so.
# Runs on a fake sysfs under a temp folder; systemctl and taskset are stubs that log any call.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/idleonly.XXXXXX"); trap 'rm -rf "$q"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
mkdir -p "$q/bin"
for s in systemctl taskset; do printf '#!/bin/sh\necho "%s $*" >> "%s/calls"\n' "$s" "$q" > "$q/bin/$s"; chmod +x "$q/bin/$s"; done
cpu="$q/sys/devices/system/cpu"
for c in 0 1 2 3; do
  mkdir -p "$cpu/cpu$c/cpufreq"; echo powersave > "$cpu/cpu$c/cpufreq/scaling_governor"
  for s in 0 1 2; do mkdir -p "$cpu/cpu$c/cpuidle/state$s"; echo 0 > "$cpu/cpu$c/cpuidle/state$s/disable"; done
done
mkdir -p "$q/sys/fs/cgroup/bench.slice" "$q/sys/devices/virtual/workqueue"
echo member > "$q/sys/fs/cgroup/bench.slice/cpuset.cpus.partition"; echo ffff > "$q/sys/devices/virtual/workqueue/cpumask"
idle() { for s in 0 1 2; do cat "$cpu/cpu$1/cpuidle/state$s/disable"; done | tr -d '\n'; }
run() { env PATH="$q/bin:$PATH" SYSFS="$q/sys" TUNE_FILE="$q/tune.txt" "$@" scripts/round2_host_tune.sh; }

# 1. idle only, on CPUs 1 and 2: states 1 and 2 off there, state 0 (polling) and the other CPUs untouched.
run TUNE_ONLY=idle PIN_CPUS=1-2 ISOLATED_CPUS=1-2 > "$q/out" 2>&1 || { cat "$q/out"; fail "idle-only tune exited non-zero"; }
[ "$(idle 0)|$(idle 1)|$(idle 2)|$(idle 3)" = "000|011|011|000" ] || fail "idle states: $(idle 0)|$(idle 1)|$(idle 2)|$(idle 3)"
[ "$(cat "$q/sys/fs/cgroup/bench.slice/cpuset.cpus.partition")" = member ] || fail "the partition was written"
[ "$(cat "$q/sys/devices/virtual/workqueue/cpumask")" = ffff ] || fail "the workqueue mask was written"
for c in 0 1 2 3; do [ "$(cat "$cpu/cpu$c/cpufreq/scaling_governor")" = powersave ] || fail "the governor of cpu$c was written"; done
[ ! -e "$q/calls" ] || fail "a stub was called (irqbalance stop or taskset): $(cat "$q/calls")"
grep -q '^tune_only=idle$' "$q/tune.txt" || fail "the record does not say tune_only=idle: $(cat "$q/tune.txt")"
grep -q '^tune_exit=0$' "$q/tune.txt" && grep -q '^idle_states_off=4 of 4 on the pinned CPUs$' "$q/tune.txt" || fail "record: $(cat "$q/tune.txt")"
grep -q 'C-states: 4 idle states turned off on CPUs 1-2' "$q/out" || fail "output: $(cat "$q/out")"

# 2. a value other than idle is refused before anything is written.
if run TUNE_ONLY=everything PIN_CPUS=3 ISOLATED_CPUS=3 > "$q/out2" 2>&1; then fail "TUNE_ONLY=everything was accepted"; fi
[ "$(idle 3)" = 000 ] || fail "a refused run still wrote idle states"
grep -q 'TUNE_ONLY' "$q/out2" || fail "the refusal does not name TUNE_ONLY: $(cat "$q/out2")"

# 3. DRY_RUN prints the idle writes and none of the other steps.
DRY_RUN=1 TUNE_ONLY=idle PIN_CPUS=1 SYSFS="$q/sys" scripts/round2_host_tune.sh > "$q/dry" 2>&1
grep -q 'DRY: sh -c echo 1 > .*cpu1/cpuidle/state1/disable' "$q/dry" || fail "dry run does not show the idle write: $(cat "$q/dry")"
if grep -qE 'performance|irqbalance|cpuset|workqueue' "$q/dry"; then fail "dry run shows another step: $(cat "$q/dry")"; fi
echo ok

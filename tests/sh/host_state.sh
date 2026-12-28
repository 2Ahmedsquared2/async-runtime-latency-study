#!/usr/bin/env bash
# scripts/host_state.sh, and that a throughput stage and the unpinned pass save it in env.txt. It is a record only: without it the runs go on.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d "${TMPDIR:-/tmp}/host-state.XXXXXX"); trap 'rm -rf "${t:?}"' EXIT
fail() { echo "FAIL $*" >&2; exit 1; }
sys="$t/sys/cpu"; clock="$t/sys/clocksource/clocksource0"
for c in 0 2 10; do mkdir -p "$sys/cpu$c/cpufreq" "$sys/cpu$c/cpuidle/state1"; echo powersave > "$sys/cpu$c/cpufreq/scaling_governor"
  echo C1 > "$sys/cpu$c/cpuidle/state1/name"; echo 0 > "$sys/cpu$c/cpuidle/state1/disable"; done
mkdir -p "$clock" "$sys/intel_pstate" "$sys/cpufreq"; echo tsc > "$clock/current_clocksource"; echo 0 > "$sys/intel_pstate/no_turbo"
printf 'model name\t: Made Up CPU\n' > "$t/cpuinfo"
export SYSFS_CPU=$sys CPUINFO=$t/cpuinfo
want="host_state=here
clocksource=tsc
no_turbo=0
boost=none
cpu_model=Made Up CPU
cpu0 governor=powersave idle_off=C1:0
cpu2 governor=powersave idle_off=C1:0
cpu10 governor=powersave idle_off=C1:0"
[ "$(scripts/host_state.sh here)" = "$want" ] || fail "the state is: $(scripts/host_state.sh here)"
[ "$(SYSFS_CPU=$t/none scripts/host_state.sh here | tr '\n' ' ')" = "host_state=here clocksource=none no_turbo=none boost=none cpu_model=Made Up CPU " ] || fail "a host that shows nothing: $(SYSFS_CPU=$t/none scripts/host_state.sh here)"

# The unpinned pass of a host. The pinned one has tune.txt, and a second phase must leave the env.txt of the first as it is. A run elsewhere has no env.txt.
printf '#!/bin/sh\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > "$t/fake"; chmod +x "$t/fake"; echo "base|$t/fake|tokio-knob|" > "$t/trials"
sweep() { TRIALS="$t/trials" WORKLOADS=spawn REPS=1 SEED=1 RESULTS="$t/r" VERSION=v LABEL=$1 WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh > /dev/null; }
sweep aws-unpinned; [ ! -e "$t/r/v/env.txt" ] || fail "an env.txt out of nothing"
echo sha=x > "$t/r/v/env.txt"; sweep aws-pinned; [ "$(cat "$t/r/v/env.txt")" = sha=x ] || fail "the pinned pass changed env.txt"
sweep aws; [ "$(cat "$t/r/v/env.txt")" = sha=x ] || fail "a round that keeps its own record of the host got a second one"
sweep aws-unpinned; [ "$(cat "$t/r/v/env.txt")" = "sha=x
${want/here/aws-unpinned}" ] || fail "env.txt after the unpinned pass: $(cat "$t/r/v/env.txt")"
# The passes of ROUND=next run one after the other on a host, each under a label of its own.
echo sha=x > "$t/r/v/env.txt"; sweep aws-tokio-r4; sweep aws-smol-r4; [ "$(cat "$t/r/v/env.txt")" = "sha=x
${want/here/aws-tokio-r4}
${want/here/aws-smol-r4}" ] || fail "env.txt after two passes of ROUND=next: $(cat "$t/r/v/env.txt")"
# A state that cannot be saved ends no pass.
rm -r "$t/r"; mkdir -p "$t/r/v"; echo sha=x > "$t/r/v/env.txt"; chmod 444 "$t/r/v/env.txt"
sweep aws-unpinned || fail "the pass ended because its state was not saved"
[ "$(wc -l < "$t/r/v/index.csv")" -eq 2 ] || fail "no run without the state"

# A throughput stage: the state is there also when no run was good, and a host without the script still runs.
h="$t/host"; mkdir -p "$h/scripts" "$h/configs/throughput" "$h/results/throughput" "$h/bin"; cp scripts/round2_tput_run.sh scripts/host_state.sh scripts/cpu_state.sh "$h/scripts/"
printf '#!/bin/sh\necho PIN=1,2,3,4,5,6,7\n' > "$h/scripts/round2_pick_cpus.sh"; printf '#!/bin/sh\necho ran >> ran\nexit 1\n' > "$h/bin/timeout"; chmod +x "$h/scripts/round2_pick_cpus.sh" "$h/bin/timeout"
echo "a|fake|tokio|" > "$h/configs/throughput/t0.trials"
stage() { echo sha=x > "$h/results/throughput/env.txt"; rm -f "$h/ran"
  ( cd "$h" && PATH="$h/bin:$PATH" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=t0 WORKLOADS=echo64r RUNS=1 SEED=1 TRIALS_FILE=configs/throughput/t0.trials bash scripts/round2_tput_run.sh ) > /dev/null 2>&1 || true
  [ -s "$h/ran" ] || fail "the stage did not run"; }
stage; [ "$(cat "$h/results/throughput/env.txt")" = "sha=x
${want/here/tput}" ] || fail "env.txt of a throughput stage: $(cat "$h/results/throughput/env.txt")"
rm "$h/scripts/host_state.sh"; stage; [ "$(cat "$h/results/throughput/env.txt")" = sha=x ] || fail "env.txt without the script"
echo ok

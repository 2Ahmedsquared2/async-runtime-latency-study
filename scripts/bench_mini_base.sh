#!/usr/bin/env bash
# Does the mini-knob branch slow mini's base path? Same Linux host, same workloads, main's `mini` against this branch's.
# Arms (each a release build of its own commit, built here one after the other, then run in randomised blocks by knob_sweep.sh):
#   main-a, main-b   BASE_SHA, `mini` MINI_STEP=1 (main-b is the A/A twin of main-a: its ratio is the noise of this run)
#   branch           HEAD_SHA, `mini` MINI_STEP=1 (the base path, knobs not in play)
#   knob-empty       HEAD_SHA, `mini-knob` ARL_KNOBS={} (the new runtime with every switch off)
# Loads (the workloads are closed loops, one request in flight, so load here is what else the host is doing):
#   idle      nothing else running
#   expected  one busy neighbour on another CPU
#   peak      a busy neighbour on every CPU of HOG_CPUS
#   burst     the same neighbours, 100 ms on and 100 ms off
# Everything runs on BENCH_CPUS (taskset, the same for every arm), neighbours on HOG_CPUS.
#   scripts/bench_mini_base.sh plan          print what would run, the time and the cost; nothing is built or run
#   CONFIRM_RUN=yes scripts/bench_mini_base.sh run    build both commits and measure (Linux, 8 CPUs; without CONFIRM_RUN it is a dry run)
#   scripts/bench_mini_base.sh read [OUT]    judge OUT again: exit 1 if the branch is slower than main beyond the A/A noise
# Env: BASE_SHA (4deaa92, main when the PR was opened), HEAD_SHA (HEAD), REPS (10), MEASURE_S (5; timer1ms: TIMER_S, 30),
#   LOADS ("idle expected peak burst"), BENCH_CPUS (2,3), HOG_CPUS (4 5 6 7), OUT (bench-mini-out), SEED (1), HOURLY_USD (0.357).
# MINI_STEP=1 is the base: `mini` refuses to start without a MINI_STEP.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE_SHA=${BASE_SHA:-4deaa92e601e0111e2c98f9b347fb0e55bfb3610}; HEAD_SHA=${HEAD_SHA:-$(git rev-parse HEAD)}
REPS=${REPS:-10}; MEASURE_S=${MEASURE_S:-5}; WARMUP_S=${WARMUP_S:-1}; TIMER_S=${TIMER_S:-30}; SEED=${SEED:-1}
LOADS=${LOADS:-idle expected peak burst}; BENCH_CPUS=${BENCH_CPUS:-2,3}; HOG_CPUS=${HOG_CPUS:-4 5 6 7}
OUT=${OUT:-bench-mini-out}; case $OUT in /*) ;; *) OUT=$PWD/$OUT ;; esac
for v in REPS MEASURE_S WARMUP_S TIMER_S SEED; do [[ "${!v}" =~ ^[0-9]+$ ]] || { echo "REFUSED: $v=${!v} is not a number" >&2; exit 64; }; done
for l in $LOADS; do case $l in idle|expected|peak|burst) ;; *) echo "REFUSED: no load $l" >&2; exit 64 ;; esac; done
[[ "$BENCH_CPUS" =~ ^[0-9,]+$ && "$HOG_CPUS" =~ ^[0-9\ ]+$ ]] || { echo "REFUSED: CPU lists" >&2; exit 64; }
# Run time: per load, 4 arms x REPS x (3 workloads x (WARMUP+MEASURE) + timer1ms (WARMUP+TIMER) + 4 s of start and stop).
n_loads=$(wc -w <<<"$LOADS"); per_run=$(( 3*(WARMUP_S+MEASURE_S) + WARMUP_S + TIMER_S + 4 ))
est_s=$(( n_loads * 4 * REPS * per_run )); build_s=900
cost() { awk -v s="$1" -v r="${HOURLY_USD:-0.357}" 'BEGIN{printf "%.2f h, $%.2f at $%s/h", s/3600, s/3600*r, r}'; }
hogs=()
stop_hogs() { for p in ${hogs[@]+"${hogs[@]}"}; do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; hogs=(); }
trap stop_hogs EXIT
start_hogs() {  # $1 = load; neighbours are taken from HOG_CPUS in order
  local n=0 c; case $1 in idle) return ;; expected) n=1 ;; *) n=$(wc -w <<<"$HOG_CPUS") ;; esac
  for c in $HOG_CPUS; do [ $n -gt 0 ] || break; n=$((n-1))
    if [ "$1" = burst ]; then
      taskset -c "$c" bash -c 'while :; do timeout 0.1 bash -c "while :; do :; done"; sleep 0.1; done' &
    else
      taskset -c "$c" bash -c 'while :; do :; done' &
    fi
    hogs+=($!)
  done
}
case ${1:-} in
plan)
  echo "base=$BASE_SHA head=$HEAD_SHA loads=[$LOADS] reps=$REPS bench_cpus=$BENCH_CPUS hog_cpus=[$HOG_CPUS] seed=$SEED"
  echo "arms: main-a main-b (A/A) branch knob-empty; workloads: spawn wake echo64 (${MEASURE_S}s) timer1ms (${TIMER_S}s)"
  echo "estimate: $(cost $est_s) measuring + $((build_s/60)) min for two builds = $(cost $((est_s+build_s)))" ;;
run)
  [ "$(uname -s)" = Linux ] || { echo "REFUSED: needs Linux (epoll, timerfd, taskset)" >&2; exit 1; }
  [ "$(nproc)" -ge 8 ] || { echo "REFUSED: needs 8 CPUs (bench 2,3 and neighbours 4-7)" >&2; exit 1; }
  [ "${CONFIRM_RUN:-}" = yes ] || { echo "dry run (CONFIRM_RUN=yes runs it):"; "$0" plan; exit 0; }
  mkdir -p "$OUT/bin" "$OUT/src"
  for a in main:$BASE_SHA branch:$HEAD_SHA; do
    name=${a%%:*}; sha=${a#*:}; [ -d "$OUT/src/$name" ] || git worktree add --detach "$OUT/src/$name" "$sha" >/dev/null
    [ "$(git -C "$OUT/src/$name" rev-parse HEAD)" = "$(git rev-parse "$sha^{commit}")" ] || { echo "REFUSED: $OUT/src/$name is not at $sha" >&2; exit 1; }
    ( cd "$OUT/src/$name" && cargo build --release --locked ) >&2
    cp "$OUT/src/$name/target/release/async-runtime-latency" "$OUT/bin/$name"
  done
  # The two commits must give different binaries, or the run measures nothing.
  [ "$(sha256sum < "$OUT/bin/main")" != "$(sha256sum < "$OUT/bin/branch")" ] || { echo "REFUSED: both builds are the same binary" >&2; exit 1; }
  t=$OUT/arms.trials
  { echo "mini-main-a|$OUT/bin/main|mini|MINI_STEP=1"; echo "mini-main-b|$OUT/bin/main|mini|MINI_STEP=1"
    echo "mini-branch|$OUT/bin/branch|mini|MINI_STEP=1"; echo "mini-knob-empty|$OUT/bin/branch|mini-knob|ARL_KNOBS={}"; } > "$t"
  cp /proc/cpuinfo "$OUT/cpuinfo.txt" 2>/dev/null || true; uname -a > "$OUT/uname.txt"; echo "base=$BASE_SHA head=$HEAD_SHA" > "$OUT/shas.txt"
  for l in $LOADS; do
    echo "== load $l $(date +%s)" >&2; start_hogs "$l"; sleep 2
    RESULTS=$OUT/results VERSION=bench-mini LABEL=$l TRIALS=$t REPS=$REPS SEED=$SEED WORKLOADS="spawn wake echo64 timer1ms" WARMUP_S=$WARMUP_S \
      MEASURE_S=$MEASURE_S MEASURE_S_timer1ms=$TIMER_S PIN_CPUS=$BENCH_CPUS scripts/knob_sweep.sh >&2
    stop_hogs
  done
  python3 scripts/bench_mini_base_read.py "$OUT/results/bench-mini/index.csv" | tee "$OUT/summary.txt" ;;
read)
  python3 scripts/bench_mini_base_read.py "${2:-$OUT}/results/bench-mini/index.csv" ;;
*) echo "usage: $0 plan | run | read [OUT]" >&2; exit 64 ;;
esac

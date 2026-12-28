#!/usr/bin/env bash
# rt2 at two commits against each other on one machine: orders in a burst of feeds, lighter loads, spawn, wake, timer, echo. Linux, and a core with two CPUs beside another core.
#   burst_before_after.sh build <commit before> <commit after>   the programs of both commits, into target/burst-bin; removes the results of an earlier comparison
#   burst_before_after.sh bursts | basics | tput | turns         measure one group (about 15, 7, 8 and 5 minutes)
#   burst_before_after.sh table                                  medians, ranges and what got worse
# How to run it: build, then the groups one after the other on a machine that does nothing else, then table. Settings: see burst_before_after.py.
set -euo pipefail
cd "$(dirname "$0")/.."
case ${1:-}:$# in
build:3)
  bin=$PWD/target/burst-bin
  # A mistyped commit must not cost the results of the last comparison.
  for commit in "$2" "$3"; do
    git rev-parse --verify --quiet "$commit^{commit}" >/dev/null || { echo "no such commit: $commit" >&2; exit 64; }
  done
  # Before anything is built, or a table could mix the runs, or a run the programs, of two comparisons.
  python3 scripts/burst_before_after.py clear
  rm -rf "$bin"
  mkdir -p "$bin"
  for side in before after; do
    commit=$2
    [ "$side" = before ] || commit=$3
    # The same folder for both, so that no path differs between the two builds.
    rm -rf target/burst-src
    mkdir -p target/burst-src
    git archive "$commit" | tar -x -C target/burst-src
    # An archive has the time of its commit, and cargo would take an older file for one it has built.
    find target/burst-src -type f -exec touch {} +
    # The program of this checkout on both runtimes: an older commit does not have it.
    cp src/bin/task_turns.rs target/burst-src/src/bin/task_turns.rs
    (cd target/burst-src && CARGO_TARGET_DIR=../burst-target cargo build --release --locked --features rt2 --bin order_burst --bin async-runtime-latency --bin task_turns)
    for program in order_burst async-runtime-latency task_turns; do cp "target/burst-target/release/$program" "$bin/$program.$side"; done
    echo "BUILT $side $commit"
  done
  sha256sum "$bin"/*
  for program in order_burst async-runtime-latency task_turns; do
    if cmp -s "$bin/$program.before" "$bin/$program.after"; then echo "$program: both builds are the same" >&2; exit 1; fi
  done
  lscpu | grep -E 'Model name|^CPU\(s\)|Thread' || true
  python3 scripts/burst_before_after.py cpus ;;
bursts:1 | basics:1 | tput:1 | turns:1 | table:1) python3 scripts/burst_before_after.py "$1" ;;
*) echo "usage: $0 build <before> <after> | bursts | basics | tput | turns | table" >&2; exit 64 ;;
esac

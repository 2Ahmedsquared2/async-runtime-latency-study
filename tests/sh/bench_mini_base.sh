#!/usr/bin/env bash
# scripts/bench_mini_base.sh: plan and refusals work anywhere; the judge passes noise and fails a real slowdown (synthetic rows).
set -euo pipefail
cd "$(dirname "$0")/../.."
fail() { echo "FAIL: $*" >&2; exit 1; }
out=$(scripts/bench_mini_base.sh plan); grep -q 'estimate: .*\$' <<<"$out" || fail "plan prints no cost"
grep -q 'arms: main-a main-b (A/A) branch knob-empty' <<<"$out" || fail "plan names no arms"
LOADS=heavy scripts/bench_mini_base.sh plan 2>/dev/null && fail "an unknown load was accepted"
REPS=x scripts/bench_mini_base.sh plan 2>/dev/null && fail "a bad REPS was accepted"
[ "$(uname -s)" = Linux ] || { scripts/bench_mini_base.sh run 2>/dev/null && fail "run accepted a non-Linux host"; }
d=$(mktemp -d "${TMPDIR:-/tmp}/bench.XXXXXX");trap 'rm -rf "$d"' EXIT
mk() {  # $1 = branch p99 for spawn, the rest of the rows are equal across arms
  echo "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"
  for t in mini-main-a mini-main-b mini-branch mini-knob-empty; do for r in 1 2 3; do
    p=1000; case $t in mini-branch) p=$1 ;; esac
    echo "v,idle,$t,mini,spawn,$r,\"\",500,$p,2000,1000000,h,c,f,5,s,1,$r,1"
  done; done
}
mk 1010 > "$d/ok.csv"; python3 scripts/bench_mini_base_read.py "$d/ok.csv" | grep -q '^RESULT: PASS' || fail "1% noise did not pass"
mk 1500 > "$d/slow.csv"; if python3 scripts/bench_mini_base_read.py "$d/slow.csv" >/dev/null; then fail "a 50% slowdown passed"; fi
echo "ok: bench_mini_base"

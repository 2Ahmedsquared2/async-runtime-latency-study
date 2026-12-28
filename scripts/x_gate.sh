#!/usr/bin/env bash
# Scratch: the head as it is, or with one fault. usage: x_gate.sh <head-plain|head-rt2|probe|pieces|fault>
set -uo pipefail
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
git diff --stat 3fafd801d7d618fafbe8928ffdf26784cf9a35d4 -- src tests docs scripts/ci Cargo.toml Cargo.lock
echo "SAME AS HEAD: $(git diff --quiet 3fafd801d7d618fafbe8928ffdf26784cf9a35d4 -- src tests docs scripts/ci Cargo.toml Cargo.lock && echo yes || echo no)"
lscpu | grep -E 'Model name|^CPU\(s\)|Thread'
last=$(($(nproc) - 1))
one() { # <label> <runtime> <workload>, the environment is the caller's
  rm -f o.json
  if timeout 60 target/release/async-runtime-latency "$2" "$3" 0.2 0.5 o.json 2> err.txt; then
    python3 -c 'import json; r = json.load(open("o.json")); print("PROBE", *__import__("sys").argv[1:], "p50", r["p50"], "count", r["count"], "planted", r.get("planted_ns"), "cpus", r.get("notifier_wakes_per_cpu"))' "$@"
  else
    echo "PROBE $* exit $? record $([ -e o.json ] && echo yes || echo no): $(tail -1 err.txt | cut -c1-200)"
  fi
}
case "$1" in
  head-plain) cargo test --release --locked --test measured_thread -- --nocapture ;;
  head-rt2) cargo test --release --locked --features rt2 --test measured_thread -- --nocapture ;;
  pieces)
    git checkout -q 3fafd801d7d618fafbe8928ffdf26784cf9a35d4 -- .github
    bash tests/sh/ci_pieces.sh; echo "PIECES as it is: exit $?"
    python3 scripts/x_gate.py no-row
    bash tests/sh/ci_pieces.sh; echo "PIECES without the row: exit $?" ;;
  probe)
    cargo build --release --locked --features mini-knob,rt2 --bin async-runtime-latency || exit 1
    for plant in "" 5000000; do
      [ -z "$plant" ] || export ARL_PLANT_NS="$plant"
      for wl in wake timer1ms; do
        for uc in u1 u2 u3 u4 u5 u6; do TUNED_UC=$uc one "$uc" tokio-tuned "$wl"; done
        ARL_KNOBS='{}' one knobs mini-knob "$wl"
        ARL_KNOBS='{}' one knobs uring-fixed "$wl"
        ARL_KNOBS="{\"pin_core\":$last,\"awake\":\"turn\"}" one awake-turn monoio-knob "$wl"
        ARL_KNOBS="{\"pin_core\":$last,\"awake\":\"op\"}" one awake-op monoio-knob "$wl"
        ARL_KNOBS="{\"pin_core\":$last,\"awake\":\"turn\"}" one awake-turn compio-knob "$wl"
        ARL_KNOBS="{\"pin_core\":$last,\"awake\":\"op\"}" one awake-op compio-knob "$wl"
        ARL_KNOBS='{}' ARL_SMOL_PIN_CORE=$last one smol-knob smol-knob "$wl"
        ARL_KNOBS='{"local_executor":true}' ARL_SMOL_PIN_CORE=$last one local smol "$wl"
        ARL_KNOBS='{"local_executor":true,"awake":"helper"}' ARL_SMOL_PIN_CORE=$last one helper smol "$wl"
        for step in 0 1 2 3 4 5 6 7 8; do MINI_STEP=$step MINI_CORE=$last one "step$step" mini "$wl"; done
      done
      ARL_KNOBS='{"flavor":"multi_thread","worker_threads":1,"driven":true,"timer":"timerfd"}' one driven-timerfd tokio-knob timer1ms
    done ;;
  *)
    python3 scripts/x_gate.py "$1" || exit 1
    cargo test --release --locked --test measured_thread > out.txt 2>&1
    echo "FAULT $1: exit $?"
    grep -E '^test |^error|panicked at|not in the timed|far more|wakes counted|no counts in|no .*in ' out.txt | cut -c1-500 ;;
esac
code=$?
echo "END $1 $code"
exit "$code"

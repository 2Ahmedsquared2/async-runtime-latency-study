#!/usr/bin/env bash
# mini-knob smoke: the base ("{}") and every single switch must run every workload and say so in the
# output JSON. A switch that is accepted but not recorded would measure the base under another name,
# so a missing record fails as hard as a non-zero exit. Linux only for the switches (epoll, timerfd,
# epoll_pwait2). The default release binary leaves mini-knob out, so with no binary argument this
# script builds with `--features mini-knob`.
# Timer slack is W1's ARL_TIMERSLACK_NS, not a mini-knob switch.
#
# usage: tests/sh/mini_knob_smoke.sh [binary]      (or BIN=...; default target/mini-knob/release/async-runtime-latency)
#   WARMUP_S (0.1), MEASURE_S (0.2), WORKLOADS ("spawn wake timer1ms echo64"), PIN_CORE (3; 1 on a host with fewer than 4 CPUs)
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ -z "${1:-}" ] && [ -z "${BIN:-}" ]; then
  # Own target dir: building the feature binary into target/release would replace the default binary
  # that the other shell checks and any local bench use.
  cargo build --release --locked --features mini-knob --target-dir target/mini-knob
fi
bin="${1:-${BIN:-target/mini-knob/release/async-runtime-latency}}"
[ -f "$bin" ] && [ -x "$bin" ] || { echo "mini_knob_smoke: no executable binary at $bin" >&2; exit 2; }
warm="${WARMUP_S:-0.1}"; meas="${MEASURE_S:-0.2}"
workloads="${WORKLOADS:-spawn wake timer1ms echo64}"
cpus="$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN)"
pin="${PIN_CORE:-3}"; [ "$cpus" -gt "$pin" ] || pin=1
t="$(mktemp -d "${TMPDIR:-/tmp}/mini_knob_smoke.XXXXXX")"; trap 'rm -rf "$t"' EXIT

# name|ARL_KNOBS|field that must also be present in the output (empty: none)
cases=(
  'base|{}|'
  'timer-pwait2|{"timer":"pwait2"}|'
  'timer-timerfd|{"timer":"timerfd"}|'
  'event_interval-61|{"event_interval":61}|'
  'event_interval-256|{"event_interval":256}|'
  'spin_us-10|{"spin_us":10}|'
  'spin_us-50|{"spin_us":50}|'
  "pin_core|{\"pin_core\":$pin}|"
  'cached_wakers|{"cached_wakers":true}|'
  'never_park|{"never_park":true}|'
)

# Prints why the output is wrong, or nothing. Args: file workload knobs field=value
check_json() {
  python3 -I - "$@" <<'PY'
import json, sys
path, wl, knobs, want = sys.argv[1:5]
try:
    o = json.load(open(path))
except Exception as e:
    print(f"not JSON: {e}"); sys.exit(0)
if o.get("runtime") != "mini-knob": print(f"runtime is {o.get('runtime')!r}, not 'mini-knob'")
elif o.get("workload") != wl: print(f"workload is {o.get('workload')!r}")
elif not isinstance(o.get("count"), int) or o["count"] <= 0: print(f"count is {o.get('count')!r}")
else:
    rec = o.get("mini_knobs")
    if isinstance(rec, str):
        try: rec = json.loads(rec)
        except ValueError: pass
    if rec != json.loads(knobs): print(f"mini_knobs is {rec!r}, wanted {knobs}")
    elif want:
        k, v = want.split("=")
        if str(o.get(k)) != v: print(f"{k} is {o.get(k)!r}, wanted {v}")
PY
}

fail=0; n=0
for c in "${cases[@]}"; do
  IFS='|' read -r name knobs want <<<"$c"
  for wl in $workloads; do
    n=$((n + 1)); out="$t/$name.$wl.json"; rc=0
    ARL_KNOBS="$knobs" "$bin" mini-knob "$wl" "$warm" "$meas" "$out" >/dev/null 2>"$t/err" || rc=$?
    if [ "$rc" -ne 0 ]; then
      echo "FAIL $name $wl: exit $rc: $(head -c 300 "$t/err")"; fail=1; continue
    fi
    why="$(check_json "$out" "$wl" "$knobs" "$want")"
    [ -z "$why" ] || { echo "FAIL $name $wl: $why"; fail=1; }
  done
done

# A key the runtime does not know is refused with exit 2 and no output file.
rc=0; ARL_KNOBS='{"driver":"uring"}' "$bin" mini-knob spawn "$warm" "$meas" "$t/bad.json" >/dev/null 2>&1 || rc=$?
[ "$rc" -eq 2 ] || { echo "FAIL unknown key: exit $rc, wanted 2"; fail=1; }
[ ! -e "$t/bad.json" ] || { echo "FAIL unknown key: wrote an output file"; fail=1; }

# timer_slack_ns is not a switch: timer slack is ARL_TIMERSLACK_NS.
rc=0; ARL_KNOBS='{"timer_slack_ns":1}' "$bin" mini-knob spawn "$warm" "$meas" "$t/slack.json" >/dev/null 2>&1 || rc=$?
[ "$rc" -eq 2 ] || { echo "FAIL timer_slack_ns: exit $rc, wanted 2"; fail=1; }
[ ! -e "$t/slack.json" ] || { echo "FAIL timer_slack_ns: wrote an output file"; fail=1; }

[ "$fail" -eq 0 ] || exit 1
echo "mini_knob_smoke: $n runs ok"

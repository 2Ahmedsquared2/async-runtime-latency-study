#!/usr/bin/env bash
# The parts of ROUND=order on a mock host (docs/order-burst.md, "Three parts on each host"): the line of round2_user_data.sh that runs it, with the real
# scripts/order_run.sh, knob_sweep.sh, cpu_state.sh and round2_host_tune.sh, a made-up /sys, a fake order_burst and a fake table. What must hold:
#   - part A runs with the idle states on, then they go off, and every other run has them off;
#   - a host that shows no idle states on a measured CPU measures nothing, and one where a state stays on measures nothing after part A;
#   - each of the three CPUs is used once between the switch-off and the first run of part B;
#   - a host that ends because of its idle states sends that as its answer, once;
#   - part A has its own label, order file and status file, and the small archive holds every order-*.txt.
# The answers of the first stage and the launcher's side are in order_launch.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/order-host.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

mkdir -p "$q/bin" "$q/repo/target/release"; cp -R scripts configs "$q/repo/"
cpu=$q/sys/devices/system/cpu
# 16 CPUs with polling and three idle states each, as a host shows them before the tuning
sys() { local c k; rm -rf "$q/sys"; for c in {0..15}; do for k in 0 1 2 3; do
  mkdir -p "$cpu/cpu$c/cpuidle/state$k"; echo 0 > "$cpu/cpu$c/cpuidle/state$k/disable"; echo "S$k" > "$cpu/cpu$c/cpuidle/state$k/name"; done; done; }
cat > "$q/bin/stub" <<'S'
#!/bin/bash
case ${0##*/} in
  git) [ "$1" != rev-parse ] || printf 'a%.0s' {1..40} ;;
  sha256sum) printf '1%.0s' {1..64}; echo "  $1" ;;
  nproc) echo 16 ;;
  timeout) [ "$1" != --foreground ] || shift; [ "$1" = -k ] || exit 99; shift 3; exec "$@" ;;
  # which states were off, the CPU, and how many runs came before
  taskset) [ "$1" = -c ] || exit 99; echo "$(cat "$SYSFS"/devices/system/cpu/cpu[234]/cpuidle/state[1-9]*/disable | tr -d '\n') $2 $(wc -l < "$Q/steps" | tr -d ' ')" >> "$Q/used"
    [ "$2" != "${BAD_CPU:-}" ] || exit 1; shift 2; exec "$@" ;;
esac
S
printf '#!/bin/bash\necho "$2 $(cat "$1")" >> "$Q/sent"\n' > "$q/put"
# order_burst: writes down what it got and which idle states of CPUs 2, 3 and 4 are off at that moment. FAIL is a runtime that ends with 1.
cat > "$q/repo/target/release/order_burst" <<'B'
#!/bin/bash
off=$(cat "$SYSFS"/devices/system/cpu/cpu[234]/cpuidle/state[1-9]*/disable | tr -d '\n')
echo "$off $2 $3 $4 $ARL_ORDER_CPUS $1" >> "$Q/steps"
[ "$1" != "${FAIL:-}" ] || exit 1
echo '{"p50":1,"p99":2,"p999":3,"count":4}' > "$5"
B
printf 'import os\nopen(os.environ["Q"] + "/steps", "a").write("table\\n")\nprint(os.environ["PLAIN"])\n' > "$q/repo/scripts/order_burst_table.py"
chmod +x "$q/put" "$q/bin/stub" "$q/repo/target/release/order_burst"; for c in git sha256sum nproc timeout taskset; do ln -s stub "$q/bin/$c"; done
cp scripts/round2_host_tune.sh "$q/tune.real"

line=$(sed -n '/^  if \[ "$ROUND" = order \]/,/exit 0; fi$/p' scripts/round2_user_data.sh)
pack=$(sed -n 's/^cd \/opt\/b && tar czf \/tmp\/partial.tgz \(\$(ls .*)\) &&.*/tar czf "$Q\/partial.tgz" \1/p' scripts/round2_user_data.sh)
O=$q/repo/results/order-burst
host() { # [VAR=value...]
  rc=0; rm -rf "$q/repo/results"; : > "$q/steps"; : > "$q/used"; : > "$q/sent"; mkdir -p "$O"
  (cd "$q/repo"; env Q="$q" PATH="$q/bin:$PATH" SYSFS="$q/sys" CPUINFO=/dev/null ROUND=order ROUND_DIR=order-burst TRIALS_FILE=configs/order-burst/trials RUNS=1 SEED=4 \
    WORKLOADS="order-calm order-alone-64x10" STATUS_FILE="$O/status.txt" PUT="$q/put" PLAIN="stop: NONE: x" "$@" \
    bash -c "set -eu; $line; exit 97") > "$q/log" 2>&1 < /dev/null || rc=$?; }
on=000000000 off=111111111
runs() { grep -c "^$1 " "$q/steps" || true; }                       # with these idle states
rows() { grep -c "^order-burst,$1," "$O/index.csv" || true; }       # with this label
sent() { [ "$(cat "$q/sent")" = "STAGE1 stop: NO RESULT: idle states: $1" ]; }   # this answer, and no other
files() { (cd "$O"; echo order-*.txt); }
all="order-aws-idle-on-seed4-idle-on.txt order-aws-seed4-first.txt order-aws-seed4-rest.txt order-state-after.txt order-state-before.txt order-state-end.txt order-status-idle-on.txt order-tune.txt"

t "the line of the host script and that of the archive are found" eval '[ -n "$line" ] && [ -n "$pack" ]'
sys; host RUNS=2 PLAIN="go on: x"
t "a good host ends with 0" [ "$rc" = 0 ]
# 7 trials in order-calm and 2 of them in order-alone-10, twice each: with 20 runs that is 180
t "part A: these nine cells, with every idle state on, before all the rest" eval '[ "$(runs $on)" = 18 ] && [ "$(head -18 "$q/steps" | grep -c "^$on ")" = 18 ] &&
  [ "$(cut -d, -f3,5 "$O/index.csv" | sed -n 2,19p | sort -u | tr "\n" " ")" = "compio-one,order-calm glommio-one,order-calm monoio-one,order-calm plain,order-calm rt2-park,order-calm smol-one,order-alone-10 smol-one,order-calm tokio-one,order-alone-10 tokio-one,order-calm " ]'
t "parts B and C: every run with the states off, and the table between them" eval '[ "$(runs $off)" = 68 ] && [ "$(wc -l < "$q/steps" | tr -d " ")" = 87 ] &&
  [ "$(grep -n ^table "$q/steps")" = 27:table ] && [ "$(sed -n 19,26p "$q/steps" | cut -d" " -f6 | sort -u | tr "\n" " ")" = "plain plain-held " ] &&
  [ "$(tail -60 "$q/steps" | grep -c " plain")" = 0 ]'
t "each measured CPU is used once with the states off, after part A and before the first run of part B" [ "$(tr '\n' ';' < "$q/used")" = "$off 2 18;$off 3 18;$off 4 18;" ]
t "part A has a label of its own" eval '[ "$(rows aws-idle-on)" = 18 ] && [ "$(rows aws)" = 68 ]'
t "all three parts have the same lengths" eval '[ "$(grep -v ^table "$q/steps" | cut -d" " -f2-5 | sort -u | tr "\n" ";")" = "order-alone-10 1 11 2,4;order-alone-64x10 1 11 2,4;order-calm 1 5 2,4;" ]'
t "the files of the host are there, and no other order-*.txt" [ "$(files)" = "$all" ]
t "the order of part A is the one that ran" eval '[ "$(cut -d"|" -f1,5,6 "$O/order-aws-idle-on-seed4-idle-on.txt" | tr "|" ,)" = "$(sed -n 2,19p "$O/index.csv" | cut -d, -f3,5,6)" ]'
t "the states are on before, off after and off at the end, and the siblings keep theirs" eval '
  [ "$(grep -c "^cpu[0-9]* .*idle_off=S0:0,S1:0,S2:0,S3:0\$" "$O/order-state-before.txt")" = 6 ] &&
  for f in after end; do [ "$(grep -c "^cpu[234] .*idle_off=S0:0,S1:1,S2:1,S3:1\$" "$O/order-state-$f.txt")" = 3 ] && [ "$(grep -c "^cpu1[012] .*S1:0,S2:0,S3:0\$" "$O/order-state-$f.txt")" = 3 ] || exit 1; done'
t "the tuning says that all of them are off" eval 'grep -qx tune_exit=0 "$O/order-tune.txt" && grep -qx "idle_states_off=9 of 9 on the pinned CPUs" "$O/order-tune.txt" && grep -qx tune_only=idle "$O/order-tune.txt"'
t "nothing else of the host is tuned" [ -z "$(find "$q/sys" -name 'cpumask' -o -name '*partition')" ]
(cd "$q/repo"; ROUND_DIR=order-burst Q="$q" bash -c "$pack" 2> /dev/null) || true
t "the small archive has every order-*.txt" [ "$(tar tzf "$q/partial.tgz" | sed -n 's|.*/\(order-[^/]*\)$|\1|p' | sort | tr '\n' ' ')" = "$all " ]

sys; host
t "a host that stops after the first stage has the states of its end too, and ran no other trial" eval '[ $rc = 0 ] && [ -s "$O/order-state-end.txt" ] && [ "$(runs $off)" = 4 ] && [ ! -e "$O/order-aws-seed4-rest.txt" ]'

# A run that fails in part A must not look like one of the same trial in part C.
sys; host FAIL=rt2
t "a failed run of part A is in the status file of part A only" eval '[ $rc = 0 ] && [ "$(cat "$O/order-status-idle-on.txt")" = "FAILED rt2-park/order-calm/rep1" ] && ! grep -q ^FAILED "$O/status.txt"'

for c in 2 3 4; do
  sys; rm -rf "$cpu/cpu$c"/cpuidle/state[1-9]; host
  t "CPU $c shows no state but polling: the host ends before it measures" eval '[ $rc = 1 ] && [ ! -s "$q/steps" ] && grep -q "^NO RESULT: idle states: CPU $c " "$O/status.txt" && [ -s "$O/order-state-before.txt" ]'
  t "CPU $c shows no state but polling: that is sent as the answer, once" sent "CPU $c shows none but polling"
done
host PUT=
t "without a place to send it the host ends the same way" eval '[ $rc = 1 ] && [ ! -s "$q/steps" ] && [ ! -s "$q/sent" ] && grep -q "^NO RESULT: idle states: CPU 4 " "$O/status.txt" && ! grep -q "could not be sent" "$q/log"'
sys; host PUT= PLAIN="go on: x"
t "without a place to send it a good host runs all its parts, and tries nothing" eval '[ $rc = 0 ] && [ "$(runs $off)" = 34 ] && ! grep -q "could not be sent" "$q/log"'
ended() { [ "$rc" = 1 ] && [ "$(runs $on)" = 9 ] && [ "$(wc -l < "$q/steps" | tr -d ' ')" = 9 ] && grep -q '^NO RESULT: idle states: ' "$O/status.txt" && [ -s "$O/order-state-after.txt" ] && [ -s "$O/order-state-end.txt" ]; }
# a file that takes the 1 and does not keep it
sys; ln -sf /dev/null "$cpu/cpu3/cpuidle/state2/disable"; on=00000000; host
t "a state that stays on ends the host after part A" eval 'ended && grep -qx tune_exit=0 "$O/order-tune.txt" && grep -q ": 8 of 9 on the pinned CPUs" "$O/status.txt"'
t "a state that stays on: that is sent as the answer, once" sent "not all are off after the tuning: 8 of 9 on the pinned CPUs, tune_exit=0"
on=000000000
for c in 2 3 4; do
  sys; host BAD_CPU=$c
  t "CPU $c cannot be used after the tuning: the host ends after part A and says so" eval 'ended && sent "CPU $c could not be used after the tuning"'
done
# what the tuning may leave behind when it goes wrong
tune() { printf '#!/bin/bash\n%s\n' "$1" > "$q/repo/scripts/round2_host_tune.sh"; sys; host; }
tune 'printf "tune_exit=1\nidle_states_off=9 of 9 on the pinned CPUs\n" > "$TUNE_FILE"; exit 1'; t "a tuning that failed ends the host after part A" ended
tune 'printf "tune_exit=0\nidle_states_off=0 of 0 on the pinned CPUs\n" > "$TUNE_FILE"'; t "a tuning that found no state ends the host after part A" ended
tune 'exit 0'; t "a tuning without a record ends the host after part A" ended
tune 'printf "tune_exit=0\nidle_states_off=9 of 9 on the pinned CPUs\n" > "$TUNE_FILE"'; t "the same record without a fault is taken" [ "$rc" = 0 ]
cp "$q/tune.real" "$q/repo/scripts/round2_host_tune.sh"
[ $bad = 0 ] && echo "ok: order host" || { tail -5 "$q/log"; exit 1; }

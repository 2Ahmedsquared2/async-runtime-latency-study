# knob_sweep.sh with END_BY (A25): a run starts only when it is over by then even if it hangs, and a sweep that has no time left says so and exits 8.
# What it has until then is whole: the rows, the records, the list of planned runs, and one call of the upload hook a run. The clock is a file that each run moves.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
mkdir "$t/bin"
printf '#!/bin/bash\n[ "$*" = +%%s ] || exit 9\ncat "$T/clock"\n' > "$t/bin/date"
cat > "$t/fake" <<'B'
#!/bin/bash
echo "$2" >> "$T/ran"; echo $(( $(cat "$T/clock") + ${TAKES:-10} )) > "$T/clock"
[ "$1" != broken ] || exit 1
echo '{"p50":1,"p99":2,"p999":3,"count":9}' > "$5"
B
printf '#!/bin/bash\necho "$1 $2" >> "$T/hook.log"\n' > "$t/hook"
chmod +x "$t/bin/date" "$t/fake" "$t/hook"
sweep() { # <trials> <VAR=value>...: 5 runs of wake, from second 1000; each may take 1 + 4 + 60 s, and 5 more until it is killed
  rm -rf "$t/r" "$t/ran" "$t/hook.log"; : > "$t/ran"; : > "$t/hook.log"; echo 1000 > "$t/clock"; printf '%s\n' "$1" > "$t/trials"; shift; rc=0
  env T="$t" PATH="$t/bin:$PATH" TRIALS="$t/trials" WORKLOADS=wake REPS=5 RESULTS="$t/r" VERSION=v LABEL=local WARMUP_S=1 MEASURE_S=4 TRIAL_HOOK="$t/hook" "$@" scripts/knob_sweep.sh > "$t/log" 2>&1 || rc=$?; }
n() { wc -l < "$1" | tr -d ' '; }
rows() { tail -n +2 "$t/r/v/index.csv" | wc -l | tr -d ' '; }
status="$t/r/v/status-local.txt"; stopped() { grep -c '^STOPPED' "$status" || true; }
one="a|$t/fake|x|"

sweep "$one"
t "without END_BY every run is made" eval '[ $rc = 0 ] && [ "$(n "$t/ran")" = 5 ] && [ "$(stopped)" = 0 ]'
sweep "$one" END_BY=1110
t "the last run may end exactly at END_BY" eval '[ $rc = 0 ] && [ "$(n "$t/ran")" = 5 ] && [ "$(stopped)" = 0 ]'
sweep "$one" END_BY=1109
t "one second less, and the fifth run does not start" eval '[ $rc = 8 ] && [ "$(n "$t/ran")" = 4 ]'
t "the status file says before which run it stopped" eval '[ "$(stopped)" = 1 ] && [ "$(tail -1 "$status" | cut -d: -f1)" = "STOPPED before a/wake/rep5" ]'
t "nothing counts as FAILED, for that run was never made" eval '! grep -q "^FAILED" "$status"'
t "the four before it are whole" eval '[ "$(rows)" = 4 ] && [ "$(n "$t/hook.log")" = 4 ] && [ "$(find "$t/r/v/local" -name "rep*.json" | wc -l | tr -d " ")" = 4 ] && [ "$(n "$t/r/v/order-local-seed1.txt")" = 5 ] && [ ! -e "$t/r/v/run.out" ]'
sweep "$one" END_BY=1069
t "no time for the first run: no run, and still exit 8" eval '[ $rc = 8 ] && [ "$(n "$t/ran")" = 0 ] && [ "$(rows)" = 0 ] && [ "$(stopped)" = 1 ]'
sweep "a|$t/fake|broken|" END_BY=1089
t "a run that failed takes its time too" eval '[ $rc = 8 ] && [ "$(n "$t/ran")" = 2 ] && [ "$(grep -c "^FAILED a/wake/" "$status")" = 2 ]'
sweep "$one" END_BY=1100 WORKLOADS=timer1ms MEASURE_S_timer1ms=30
t "the time of a run is that of its own workload" eval '[ $rc = 8 ] && [ "$(n "$t/ran")" = 1 ]'
sweep "$one" END_BY=1070 WARMUP_S=0.5 MEASURE_S=4.5 REPS=1
t "times with a fraction, exactly at END_BY" eval '[ $rc = 0 ] && [ "$(n "$t/ran")" = 1 ]'
sweep "$one" END_BY=1070 WARMUP_S=0.6 MEASURE_S=4.5 REPS=1
t "times with a fraction, a tenth of a second too long" eval '[ $rc = 8 ] && [ "$(n "$t/ran")" = 0 ]'
for e in -300 soon "1e9" "1000 "; do
  sweep "$one" END_BY="$e"
  t "END_BY='$e' is refused before the first run" eval '[ $rc = 2 ] && [ "$(n "$t/ran")" = 0 ] && grep -q "END_BY" "$t/log"'
done
[ $bad = 0 ] && echo ok
exit $bad

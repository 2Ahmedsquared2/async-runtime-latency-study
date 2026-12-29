#!/usr/bin/env bash
# "# only: <trial>|<test>[,<test>...]" in a trials file: that trial runs in these tests alone. scripts/knob_sweep.sh runs by it and estimate() of
# scripts/round2_launch.sh counts by it, so both are asked here about the same files. A line that is nearly one must stop both:
# read as a comment it would run the trial everywhere.
# Expected numbers, by hand: spawn, wake, echo64 take 1 + 10 s and timer1ms 1 + 30 s, so a trial takes 64 s a run and a scoped one 31 s.
set -euo pipefail
cd "$(dirname "$0")/../.."
Q=$(mktemp -d "${TMPDIR:-/tmp}/scope.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
printf '#!/bin/sh\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > "$Q/bin"; chmod +x "$Q/bin"
ALL="spawn wake timer1ms echo64"
# sweep <trials file> [workloads] [runs]: exit status in rc, the cells in $Q/cells, what it said in $Q/err
sweep() { rc=0; rm -rf "${Q:?}/r"; : > "$Q/cells"
  TRIALS="$1" WORKLOADS="${2:-$ALL}" REPS="${3:-2}" RESULTS="$Q/r" LABEL=local WARMUP_S=0 MEASURE_S=0 bash scripts/knob_sweep.sh > /dev/null 2> "$Q/err" || rc=$?
  [ ! -f "$Q/r/v1/index.csv" ] || awk -F, 'NR > 1 {print $3 "/" $5 "/" $6}' "$Q/r/v1/index.csv" | sort > "$Q/cells"; }
# plan <trials file> [workloads] [runs]: only what the sweep would run, in $Q/plan. Every program is the made-up one, and there is no time for the first run: exit 8
plan() { rc=0; rm -rf "${Q:?}/r"; : > "$Q/plan"; sed -E "s@[|]target/[^|]*[|]@|$Q/bin|@" "$1" > "$Q/planned"
  END_BY=1 TRIALS="$Q/planned" WORKLOADS="${2:-$ALL}" REPS="${3:-1}" RESULTS="$Q/r" LABEL=local bash scripts/knob_sweep.sh > /dev/null 2> "$Q/err" || rc=$?
  [ ! -f "$Q/r/v1/order-local-seed1.txt" ] || cp "$Q/r/v1/order-local-seed1.txt" "$Q/plan"; }
# est <trials file> [workloads]: the function alone, with the numbers of the latency stage: 15 runs in 2 passes
fn=$(sed -n '/^estimate()/,/"\$2"; }$/p' scripts/round2_launch.sh)
est() { rc=0; out=$(PHASES=2 RUNS=15 MEASURE_S_timer1ms=30 WLS="${2:-$ALL}" F="$1" bash -c "set -euo pipefail; $fn
  estimate \"\$WLS\" \"\$F\"" 2> "$Q/err") || rc=$?; }
row() { printf '%s|%s|%s|\n' "$1" "$Q/bin" "${2:-smol}"; }
stopped() { [ "$rc" != 0 ] && grep -qF -- "$1" "$Q/err"; }

{ row plain; row scoped; echo '# only: scoped|timer1ms'; row last; } > "$Q/after"
{ echo '# only: scoped|timer1ms'; row plain; row scoped; row last; } > "$Q/before"
for t in plain last; do for w in $ALL; do printf '%s\n' "$t/$w/1" "$t/$w/2"; done; done > "$Q/w"; printf '%s\n' scoped/timer1ms/1 scoped/timer1ms/2 >> "$Q/w"; sort "$Q/w" > "$Q/want"
for f in before after; do
  sweep "$Q/$f"; t "sweep, the line $f its trial: 18 cells, the scoped trial in timer1ms alone" eval '[ $rc = 0 ] && diff "$Q/want" "$Q/cells" >&2'
  est "$Q/$f"; t "estimate, the line $f its trial: 3 trials, (64 + 31 + 64) x 30 s" eval '[ $rc = 0 ] && [ "$out" = "3 4770" ] || { echo "$out" >&2; false; }'
done
rc=0; out=$(PHASES=2 RUNS=15 MEASURE_S_timer1ms=30 F="$Q/after" ALL="$ALL" bash -c "set -euo pipefail; $fn
  estimate \"\$ALL\" <(cat \"\$F\")") || rc=$?
t "estimate reads a pipe as well" eval '[ "$out" = "3 4770" ]'
sweep "$Q/after" timer1ms; t "sweep of the one workload: all three trials" eval '[ $rc = 0 ] && [ "$(wc -l < "$Q/cells")" -eq 6 ]'

# uring-fixed keeps its own rule, and the order of a file without a scope is the old one
{ row u uring-fixed; row plain; } > "$Q/uring"
sweep "$Q/uring"; t "sweep without a scope: uring-fixed in echo64, the other everywhere" eval '[ $rc = 0 ] && [ "$(wc -l < "$Q/cells")" -eq 10 ]'
est "$Q/uring"; t "estimate without a scope: (11 + 64) x 30 s" eval '[ "$out" = "2 2250" ]'
est "$Q/uring" spawn; t "estimate of spawn: uring-fixed has no run and is still counted as a trial, as before" eval '[ "$out" = "2 330" ] || { echo "$out" >&2; false; }'
{ row u uring-fixed; echo '# only: u|echo64'; } > "$Q/both"
est "$Q/both"; t "estimate: a scope and the rule of uring-fixed together" eval '[ "$out" = "1 330" ]'

# two tests in one line, in either order: the trial runs in both and in no other. A trial takes 64 s a run, this one 11 + 31 s
for line in 'scoped|wake,timer1ms' 'scoped|timer1ms,wake'; do
  { row plain; echo "# only: $line"; row scoped; } > "$Q/two"
  sweep "$Q/two" "$ALL" 1; t "sweep of $line: in these two tests" eval '[ $rc = 0 ] && [ "$(grep scoped "$Q/cells" | tr "\n" " ")" = "scoped/timer1ms/1 scoped/wake/1 " ] && [ "$(grep -c plain "$Q/cells")" = 4 ]'
  est "$Q/two"; t "estimate of $line: (64 + 42) x 30 s" eval '[ "$out" = "2 3180" ] || { echo "$out" >&2; false; }'
done
{ row plain; row scoped; echo '# only: scoped|spawn,wake,timer1ms,echo64'; } > "$Q/two"
sweep "$Q/two" "$ALL" 1; t "sweep: a line with all four tests changes nothing" eval '[ $rc = 0 ] && [ "$(wc -l < "$Q/cells")" -eq 8 ]'
est "$Q/two"; t "estimate: the same" eval '[ "$out" = "2 3840" ]'

# a run of a part of the tests: a known test that is not in it is no fault, and the trial runs in those that are left, or not at all
{ row plain; row two; row gone; echo '# only: two|wake,timer1ms'; echo '# only: gone|echo64'; } > "$Q/part"
sweep "$Q/part" "spawn wake" 1; t "sweep of spawn and wake: a trial with one of its two tests, and one with none" eval '[ $rc = 0 ] && [ "$(tr "\n" " " < "$Q/cells")" = "plain/spawn/1 plain/wake/1 two/wake/1 " ]'
est "$Q/part" "spawn wake"; t "estimate: the same, 2 trials, 3 x 11 x 30 s" eval '[ "$out" = "2 990" ] || { echo "$out" >&2; false; }'
for w in spawn echo64r; do
  { row gone; echo '# only: gone|echo64'; } > "$Q/none"
  sweep "$Q/none" "$w"; t "sweep of $w stops when no trial is left" eval '[ $rc = 2 ] && [ ! -e "$Q/r" ] && stopped "no trial of this file runs in"'
  est "$Q/none" "$w"; t "estimate of $w: the same" eval 'stopped "no trial of this file runs in" && [ -z "$out" ]'
done

# order-burst-*: as soon as a line names one, only the trials that name it run in it, whichever of them the line names. The other tests stay as they were
{ row plain; row cell; echo '# only: cell|order-burst-32x200'; } > "$Q/cell"
sweep "$Q/cell" "wake order-burst-32x200 order-burst-8x10" 1; t "sweep: an order-burst test runs in the trials that name it" eval '[ $rc = 0 ] && [ "$(tr "\n" " " < "$Q/cells")" = "cell/order-burst-32x200/1 plain/wake/1 " ]'
est "$Q/cell" "wake order-burst-32x200 order-burst-8x10"; t "estimate: the same, 2 x 11 x 30 s" eval '[ "$out" = "2 660" ] || { echo "$out" >&2; false; }'
sweep "$Q/cell" order-burst-32x200 1; t "sweep of the order test alone: one trial" eval '[ $rc = 0 ] && [ "$(cat "$Q/cells")" = cell/order-burst-32x200/1 ]'
est "$Q/cell" order-burst-32x200; t "estimate: the same" eval '[ "$out" = "1 330" ] || { echo "$out" >&2; false; }'
{ row plain; row cell; echo '# only: cell|order-calm'; } > "$Q/cell"
sweep "$Q/cell" "order-calm order-burst-32x200" 1; t "sweep: without such a line every trial runs in it that has no line, as before" eval '[ $rc = 0 ] && [ "$(tr "\n" " " < "$Q/cells")" = "cell/order-calm/1 plain/order-burst-32x200/1 plain/order-calm/1 " ]'
est "$Q/cell" "order-calm order-burst-32x200"; t "estimate: the same, (6 + 6 + 11) x 30 s" eval '[ "$out" = "2 690" ] || { echo "$out" >&2; false; }'

# nearly a scope line: both stop, name it, and nothing runs
while IFS= read -r line; do
  { row plain; row scoped; printf '%s\n' "$line"; } > "$Q/near"
  sweep "$Q/near"; t "sweep stops at: $line" eval '[ $rc = 2 ] && [ ! -s "$Q/cells" ] && [ ! -e "$Q/r" ] && stopped "$line"'
  est "$Q/near"; t "estimate stops at: $line" eval 'stopped "$line" && [ -z "$out" ]'
done <<'N'
#only: scoped|timer1ms
# only scoped|timer1ms
# Only: scoped|timer1ms
## only: scoped|timer1ms
#  only: scoped|timer1ms
# only:scoped|timer1ms
# only : scoped|timer1ms
# only:
# only
# only: scoped
# only: scoped|
# only: |timer1ms
# only: scoped|timer1ms|
# only: scoped|timer1ms wake
# only: scoped|timer1ms, wake
# only: scoped|timer1ms,
# only: scoped|,timer1ms
# only: scoped|timer1ms,,wake
# only: scoped|,
# only: scoped|wake,wake
# only: scoped|wake,timer1ms,wake
# only: scoped|wake,timer1m
# only: scoped|t2o-steady,wake
# only: scoped,plain|wake
# only: scoped|wake|timer1ms
# only: scoped|*
# only: scoped |timer1ms
# only: scoped|timer1m
# only: scoped|t2o-steady
# only: gone|timer1ms
N
{ row plain; row scoped; echo '# only: scoped|timer1ms'; echo '# only: scoped|wake'; } > "$Q/near"
sweep "$Q/near"; t "sweep stops at a second line for one trial" eval '[ $rc = 2 ] && [ ! -e "$Q/r" ] && stopped "# only: scoped|wake"'
est "$Q/near"; t "estimate stops at a second line for one trial" stopped "# only: scoped|wake"
{ row plain; echo "# off|$Q/bin|smol|"; echo '# only: off|timer1ms'; } > "$Q/near"
sweep "$Q/near"; t "sweep stops at the scope of a trial that is commented out" eval '[ $rc = 2 ] && stopped "# only: off|timer1ms"'
est "$Q/near"; t "estimate stops at the scope of a trial that is commented out" stopped "# only: off|timer1ms"
{ row plain; printf '# only: plain|timer1ms'; } > "$Q/noend"
sweep "$Q/noend"; t "sweep: a scope in a last line without a line end" eval '[ $rc = 0 ] && [ "$(cat "$Q/cells")" = "plain/timer1ms/1"$'"'\n'"'"plain/timer1ms/2" ]'
est "$Q/noend"; t "estimate: the same" eval '[ "$out" = "1 930" ]'
{ row plain; echo '# onlyness and "the only one" are words of a comment'; echo '# this trial only: no'; } > "$Q/words"
sweep "$Q/words"; t "sweep: a comment with the word in it is a comment" eval '[ $rc = 0 ] && [ "$(wc -l < "$Q/cells")" -eq 8 ]'
est "$Q/words"; t "estimate: the same" eval '[ "$out" = "1 1920" ]'

# the stage itself: 22 x 1920 s + 5 x 930 s = 46890 s of measuring a host, 13.03 h, and 13.95 dollars for three hosts at 0.357 an hour
est configs/rt2/rivals.trials
t "stage rivals: 27 trials, 46890 s a host" eval '[ "$out" = "27 46890" ] || { echo "$out" >&2; false; }'
echo "stage rivals: $(awk '{printf "%d trials, %.2f h a host, %.2f dollars for three hosts", $1, $2/3600, 3*$2/3600*.357}' <<<"$out")"
sed "s@target/release/async-runtime-latency@$Q/bin@" configs/rt2/rivals.trials > "$Q/rivals"
sweep "$Q/rivals" "$ALL" 1; t "stage rivals: the sweep runs 22 trials in four workloads and 5 in timer1ms" eval '[ $rc = 0 ] && [ "$(wc -l < "$Q/cells")" -eq 93 ] && [ "$(grep -c /timer1ms/ "$Q/cells")" -eq 27 ]'
# part A of the order burst has workloads of its own: two trials in both (1 + 5 and 1 + 10 s a run), five in order-calm alone, 30 runs: 2 x 510 + 5 x 180 s
est configs/order-burst/idle-on.trials "order-calm order-alone-10"
t "part A of the order burst: 7 trials, 1920 s" eval '[ "$out" = "7 1920" ] || { echo "$out" >&2; false; }'
# the next order launch, at the lengths of the first one: 29 trials in all seven workloads (1 + 5 and 6 times 1 + 10 s), four in order-calm alone and one in
# order-alone-10 alone, 30 runs: 29 x 2160 + 4 x 180 + 330 s
est configs/rt2/next-order.trials "order-calm order-alone-10 order-alone-64x10 order-alone-32x200 order-burst-8x10 order-burst-64x10 order-burst-32x200"
t "the next order launch: 34 trials, 63690 s" eval '[ "$out" = "34 63690" ] || { echo "$out" >&2; false; }'
# the paid run P1 (tests/sh/knob_sweep_p1.sh has its numbers): three of its trials are for a test that is not in this run, and that is no fault
est configs/rt2/p1.trials; t "estimate takes p1.trials: 42 of its 45 trials run in the four tests" eval '[ $rc = 0 ] && [ "${out% *}" = 42 ] || { echo "$out" >&2; false; }'
plan configs/rt2/p1.trials; t "sweep takes p1.trials" eval '[ $rc = 8 ] && [ "$(cut -d"|" -f1 "$Q/plan" | sort -u | wc -l)" -eq 42 ]'
# every other file: no line of them reads as a scope
for f in $(git ls-files 'configs/*.trials' 'configs/*/trials'); do
  case $f in configs/rt2/rivals.trials | configs/order-burst/idle-on.trials | configs/rt2/next-order.trials | configs/rt2/p1.trials) continue ;; esac
  est "$f"; t "estimate takes $f" [ "$rc" = 0 ]
done
exit $bad

#!/usr/bin/env bash
# The paid run P1 (docs/p1-registration.md): configs/rt2/p1.trials as it is, through scripts/knob_sweep.sh and estimate() of scripts/round2_launch.sh.
# Expected, by hand from the page: a block of a pass has 127 runs, 91 of 1 + 10 s and 36 of 1 + 30 s, together 2117 s. 16 blocks in two passes are 4,064 runs and
# 67,744 s. The order cell has 3 trials in 16 blocks, 48 runs of 1 + 32 s, 1,584 s. Together 4,112 runs a host.
# The plans that the sweep writes are held to the trials of scripts/p1_verdict.py, line by line. The programs are made up and stand where the file has them.
set -euo pipefail
cd "$(dirname "$0")/../.."
repo=$PWD
Q=$(mktemp -d "${TMPDIR:-/tmp}/p1.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
FILE=configs/rt2/p1.trials; ALL="spawn wake timer1ms echo64"; CELL=order-burst-32x200
mkdir -p "$Q/w/configs/rt2"; ln -s "$repo/scripts" "$Q/w/scripts"; cp "$FILE" "$Q/w/$FILE"
printf '#!/bin/sh\necho "$0 $1 $2 $3 $4 cpus=${ARL_ORDER_CPUS-none}" >> "$Q/ran"\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > "$Q/program"; chmod +x "$Q/program"
for b in $(grep -v '^#' "$FILE" | cut -d'|' -f2 | sort -u); do mkdir -p "$Q/w/${b%/*}"; cp "$Q/program" "$Q/w/$b"; done
# sweep <label> <VAR=value>...: exit status in rc. All parts write to one folder, as on a host
# END_BY=1 leaves no time for the first run, so the sweep ends with 8 when its plan is written; the order cell sets END_BY to nothing and runs
sweep() { rc=0; (cd "$Q/w" && env END_BY=1 Q="$Q" TRIALS="$FILE" LABEL="$1" VERSION=p1 SEED=11 REPS=16 STATUS_FILE=results/p1/status.txt "${@:2}" bash scripts/knob_sweep.sh) > /dev/null 2> "$Q/err" || rc=$?; }
R=$Q/w/results/p1

# a planted wait belongs to the trials whose line has it. One in the sweep's own environment would be in every run: nothing starts, whatever it is set to
for v in 200 0 ""; do
  sweep aws-unpinned WORKLOADS="$ALL" ARL_PLANT_NS="$v"
  t "ARL_PLANT_NS='$v' around the sweep is refused" eval '[ $rc = 2 ] && [ ! -e "$R" ] && [ ! -e "$Q/ran" ] && grep -q "ARL_PLANT_NS is set" "$Q/err"'
  rm -rf "${R:?}" "$Q/ran"
done

# the two passes, planned only
for label in aws-unpinned aws-pinned; do
  sweep $label WORKLOADS="$ALL" MEASURE_S=10 MEASURE_S_timer1ms=30
  t "$label: planned, and no run" eval '[ $rc = 8 ] && [ ! -e "$Q/ran" ] || { cat "$Q/err" >&2; false; }'
done
sweep aws-order END_BY= WORKLOADS=$CELL MEASURE_S=32
t "the order cell: ran" eval '[ $rc = 0 ] || { cat "$Q/err" >&2; false; }'
t "the order cell: 48 runs of 32 s, each with the CPUs of its own line" eval '[ "$(wc -l < "$Q/ran")" -eq 48 ] && [ "$(cut -d" " -f2- "$Q/ran" | sort -u)" = "rt2 $CELL 1 32 cpus=1,2" ]'
t "the order cell: 48 rows, three trials with 16 blocks" eval '[ "$(awk -F, "NR > 1 {print \$2, \$3, \$5}" "$R/index.csv" | sort | uniq -c | tr -s " " | tr "\n" ";")" = " 16 aws-order biased-at229 $CELL; 16 aws-order biased-at229-aa $CELL; 16 aws-order biased-pre229 $CELL;" ]'
t "three plans in one folder, and no other" eval '[ "$(cd "$R" && ls order-*)" = "order-aws-order-seed11.txt
order-aws-pinned-seed11.txt
order-aws-unpinned-seed11.txt" ]'
cat > "$Q/plans.py" <<'P'
import sys
sys.path.insert(0, "scripts")
import p1_verdict as v
runs = 0
for label, tests in (("aws-unpinned", v.TESTS), ("aws-pinned", v.TESTS), ("aws-order", (v.ORDER,))):
    block = {"|".join((name, t.binary, t.runtime, t.settings, test)) for name, t in v.TRIALS.items() for test in t.tests if test in tests}
    assert len(block) == (3 if label == "aws-order" else 127), (label, len(block))
    with open(f"{sys.argv[1]}/order-{label}-seed11.txt") as f:
        plan = f.read().splitlines()
    assert len(plan) == 16 * len(block), (label, len(plan))
    for b in range(16):
        cells = [ln.rsplit("|", 1) for ln in plan[b * len(block):(b + 1) * len(block)]]
        assert {n for _, n in cells} == {str(b + 1)} and {c for c, _ in cells} == block, (label, b + 1)
    runs += len(plan)
assert runs == 4112, runs
P
t "the plans are those of the scorer, block by block: 2 x 2,032 + 48 = 4,112 runs" python3 "$Q/plans.py" "$R"

# estimate(): the seconds, and the runs with a run of 1 s
fn=$(sed -n '/^estimate()/,/"\$2"; }$/p' scripts/round2_launch.sh)
est() { env "${@:2}" WLS="$1" F="$FILE" bash -c "set -euo pipefail; $fn
  estimate \"\$WLS\" \"\$F\""; }
is() { [ "$1" = "$2" ] || { echo "$1, not $2" >&2; false; }; }
t "estimate, the passes: 67,744 s" is "$(est "$ALL" PHASES=2 RUNS=16 MEASURE_S=10 MEASURE_S_timer1ms=30)" "42 67744"
t "estimate, the passes: 4,064 runs" is "$(est "$ALL" PHASES=2 RUNS=16 MEASURE_S=0 MEASURE_S_timer1ms=0)" "42 4064"
t "estimate, a block of a pass: 127 runs, 2,117 s" is "$(est "$ALL" PHASES=1 RUNS=1 MEASURE_S=0 MEASURE_S_timer1ms=0) $(est "$ALL" PHASES=1 RUNS=1 MEASURE_S=10 MEASURE_S_timer1ms=30)" "42 127 42 2117"
t "estimate, the order cell: 1,584 s" is "$(est $CELL PHASES=1 RUNS=16 MEASURE_S=32)" "3 1584"
t "estimate, the order cell: 48 runs" is "$(est $CELL PHASES=1 RUNS=16 MEASURE_S=0)" "3 48"
exit $bad

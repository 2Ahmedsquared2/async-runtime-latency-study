#!/usr/bin/env bash
# Local dry run of every wired round-2 trial with a fake binary + analysis pipeline; nothing touches AWS.
set -euo pipefail; cd "$(dirname "$0")/.."
t=$(mktemp -d); printf '#!/bin/sh\nfor a; do f=$a; done\necho "{\\"p50\\":1000,\\"p99\\":2000,\\"p999\\":3000,\\"count\\":4}" > "$f"\n' > $t/fake; chmod +x $t/fake
grep -v '^#' configs/round2/trials | awk -F'|' -v b=$t/fake 'NF>=3{print $1"|"b"|"$3"|"$4}' > $t/trials
n=$(wc -l < $t/trials); [ "$n" -ge 8 ]
TRIALS=$t/trials LABEL=local RESULTS=$t/res WORKLOADS=spawn REPS=3 MEASURE_S=1 scripts/knob_sweep.sh >/dev/null
# uring-fixed is an echo-only pair: knob_sweep.sh skips it for the spawn workload (PR #60), so it adds no rows here.
m=$(awk -F'|' '$3!="uring-fixed"' $t/trials | wc -l)
[ "$(wc -l < $t/res/v1/index.csv)" -eq $((m*3+1)) ]
python3 scripts/round2_analysis.py $t/res/v1/index.csv --out $t/rep > $t/o.md
grep -q 'tokio-base' $t/o.md && grep -q 'NOT RUN' $t/o.md && grep -q '<svg' $t/rep/p99.svg
python3 scripts/round2_analysis.py --out $t/empty | grep -q 'placeholder'
DRY=$(scripts/round2_all.sh $t/none); echo "$DRY" | grep -q 'DRY RUN'
# missing/partial cell + label separation
head -1 $t/res/v1/index.csv > $t/p.csv
grep ',local,tokio-base,' $t/res/v1/index.csv | head -2 >> $t/p.csv
sed 's/,local,/,aws,/' <(grep ',local,tokio-base,' $t/res/v1/index.csv) >> $t/p.csv
python3 scripts/round2_analysis.py $t/p.csv --reps 3 --workloads spawn > $t/p.md
grep -q 'partial 2/3' $t/p.md && grep -q '| aws | tokio-base | spawn | ok' $t/p.md && grep -q '| local | smol-base | spawn | NOT RUN' $t/p.md || { cat $t/p.md; exit 1; }
cmp <(python3 scripts/round2_analysis.py $t/p.csv --out $t/r1 >/dev/null; cat $t/r1/p99.svg) <(python3 scripts/round2_analysis.py $t/p.csv --out $t/r2 >/dev/null; cat $t/r2/p99.svg)
python3 -m pytest -q tests/round2_analysis_test.py tests/round2_verdict_test.py
echo OK

#!/usr/bin/env bash
# Local dry run of every wired round-2 trial with a fake binary + analysis pipeline; nothing touches AWS.
set -euo pipefail; cd "$(dirname "$0")/.."
t=$(mktemp -d); printf '#!/bin/sh\nfor a; do f=$a; done\necho "{\\"p50\\":1000,\\"p99\\":2000,\\"p999\\":3000,\\"count\\":4}" > "$f"\n' > $t/fake; chmod +x $t/fake
grep -v '^#' configs/round2/trials | awk -F'|' -v b=$t/fake 'NF>=3{print $1"|"b"|"$3"|"$4}' > $t/trials
n=$(wc -l < $t/trials); [ "$n" -ge 8 ]
TRIALS=$t/trials LABEL=local RESULTS=$t/res WORKLOADS=spawn REPS=3 MEASURE_S=1 scripts/knob_sweep.sh >/dev/null
[ "$(wc -l < $t/res/v1/index.csv)" -eq $((n*3+1)) ]
python3 scripts/round2_analysis.py $t/res/v1/index.csv --out $t/rep > $t/o.md
grep -q 'tokio-base' $t/o.md && grep -q 'NOT RUN' $t/o.md && grep -q '<svg' $t/rep/p99.svg
python3 scripts/round2_analysis.py --out $t/empty | grep -q 'placeholder'
DRY=$(scripts/round2_all.sh $t/none); echo "$DRY" | grep -q 'DRY RUN'
echo OK

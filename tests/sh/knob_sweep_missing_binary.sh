# knob_sweep.sh checks every trial's binary before the first run. 2026-12-10: the mimalloc
# binary was missing on the hosts, every rep FAILED, the sweep exited 0 and the trials had 0 rows.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
printf '#!/bin/sh\ntouch "%s/ran"\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' "$t" > "$t/fake"; chmod +x "$t/fake"
touch "$t/noexec"
printf '# c|%s/commented|smol|\nok|%s/fake|smol|\ngone|%s/nope|smol|\nnoexec|%s/noexec|smol|\ndir|%s|smol|\n' "$t" "$t" "$t" "$t" "$t" > "$t/trials"
rc=0; TRIALS="$t/trials" WORKLOADS=spawn REPS=1 RESULTS="$t/r" LABEL=local WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null 2>"$t/err" || rc=$?
[ "$rc" -eq 2 ] || { echo "expected exit 2, got $rc"; exit 1; }
[ "$(grep -c "$t" "$t/err")" -eq 3 ] || { echo "expected one line per missing trial:"; cat "$t/err"; exit 1; }
for want in "gone: $t/nope" "noexec: $t/noexec" "dir: $t"; do grep -q "$want\$" "$t/err" || { echo "missing line '$want'"; exit 1; }; done
[ ! -e "$t/ran" ] || { echo "a trial ran before the check"; exit 1; }
[ ! -e "$t/r/v1/index.csv" ] || { echo "index written"; exit 1; }
# All binaries present: the sweep runs as before.
grep '^ok' "$t/trials" > "$t/good"
TRIALS="$t/good" WORKLOADS=spawn REPS=1 RESULTS="$t/r" LABEL=local WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null
[ "$(wc -l < "$t/r/v1/index.csv")" -eq 2 ] || { echo "good trial did not run"; exit 1; }
echo ok

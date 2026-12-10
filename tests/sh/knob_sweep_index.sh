# knob_sweep.sh must run every trial x workload REPS times in shuffled order,
# save each raw JSON under results/<version>/<label>/<trial>/<workload>/ and
# append one index.csv row per run with runtime, settings, percentiles, host, commit, label.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
printf '#!/bin/sh\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > "$t/fake"; chmod +x "$t/fake"
printf 'base|%s|tokio-knob|ARL_KNOBS={"flavor":"multi_thread"}\nei1|%s|tokio-knob|ARL_KNOBS={"flavor":"multi_thread","event_interval":1}\n' "$t/fake" "$t/fake" > "$t/trials"
TRIALS="$t/trials" WORKLOADS="spawn wake" REPS=2 SEED=3 RESULTS="$t/r" VERSION=v1 LABEL=local WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null
idx="$t/r/v1/index.csv"
head -1 "$idx" | grep -q '^version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file$' || { echo "bad header"; exit 1; }
[ "$(($(wc -l < "$idx") - 1))" -eq 8 ] || { echo "expected 8 rows"; exit 1; }
grep -q ',local,ei1,tokio-knob,wake,' "$idx" || { echo "missing row"; exit 1; }
[ "$(ls "$t"/r/v1/local/*/*/rep*.json | wc -l)" -eq 8 ] || { echo "missing raw files"; exit 1; }
# CI/CD r1 (PR #26): provenance = full 40-hex SHA of the measured tree, "-dirty" if uncommitted changes.
want="$(git rev-parse HEAD)"; git diff --quiet HEAD -- src Cargo.toml Cargo.lock scripts || want="$want-dirty"
awk -F, "NR>1{print \$(NF-1)}" "$idx" | sort -u | grep -qx "$want" || { echo "bad commit column: $(awk -F, "NR==2{print \$(NF-1)}" "$idx") want $want"; exit 1; }
echo ok

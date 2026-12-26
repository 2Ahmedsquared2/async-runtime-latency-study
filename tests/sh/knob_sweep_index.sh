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
head -1 "$idx" | grep -q '^version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed$' || { echo "bad header"; exit 1; }
[ "$(($(wc -l < "$idx") - 1))" -eq 8 ] || { echo "expected 8 rows"; exit 1; }
grep -q ',local,ei1,tokio-knob,wake,' "$idx" || { echo "missing row"; exit 1; }
[ "$(ls "$t"/r/v1/local/*/*/rep*.json | wc -l)" -eq 8 ] || { echo "missing raw files"; exit 1; }
# CI/CD r1 (PR #26): provenance = full 40-hex SHA of the measured tree, "-dirty" if uncommitted changes.
want="$(git rev-parse HEAD)"; git diff --quiet HEAD -- src Cargo.toml Cargo.lock scripts || want="$want-dirty"
awk -F, "NR>1{print \$(NF-6)}" "$idx" | sort -u | grep -qx "$want" || { echo "bad commit column: $(awk -F, "NR==2{print \$(NF-6)}" "$idx") want $want"; exit 1; }
# A3: binary hash per run (sha256 of the exact binary executed) and per-workload measure time.
bh="$(sha256sum "$t/fake" | cut -d' ' -f1)"
awk -F, 'NR>1{print $(NF-3)}' "$idx" | sort -u | grep -qx "$bh" || { echo "bad bin_sha256 column"; exit 1; }
rm -rf "$t/r"; printf '#!/bin/sh\necho "$2 $4 $ARL_KNOBS" >> "%s/m"; echo "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' "$t" > "$t/fake"; chmod +x "$t/fake"
TRIALS="$t/trials" WORKLOADS="spawn timer1ms" REPS=1 SEED=3 RESULTS="$t/r" VERSION=v1 LABEL=local WARMUP_S=0 MEASURE_S=3 MEASURE_S_timer1ms=110 scripts/knob_sweep.sh >/dev/null
[ "$(grep -c '^timer1ms 110 ' "$t/m")" = 2 ] || { echo "timer1ms measure_s override not passed"; exit 1; }
[ "$(grep -c '^spawn 3 ' "$t/m")" = 2 ] && [ "$(wc -l < "$t/m")" -eq 4 ] || { echo "spawn should use MEASURE_S"; exit 1; }
grep -q ',local,base,tokio-knob,timer1ms,.*,110,[0-9a-f]\{64\},0,1,3$' "$t/r/v1/index.csv" || { echo "measure_s column missing"; exit 1; }
# Coordinator scope: randomised complete blocks. Block r = every trial x workload once
# (rep r), shuffled with the recorded seed; tail_ok = count >= 100,000.
rm -rf "$t/r"; printf '#!/bin/sh\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":100000}" > "$5"\n' > "$t/fake"
TRIALS="$t/trials" WORKLOADS="spawn wake timer1ms" REPS=3 SEED=5 RESULTS="$t/r" VERSION=v1 LABEL=local WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null
o="$t/r/v1/order-local-seed5.txt"
for b in 1 2 3; do blk=$(sed -n "$(( (b-1)*6+1 )),$(( b*6 ))p" "$o")
  [ "$(echo "$blk" | awk -F'|' '{print $NF}' | sort -u)" = "$b" ] || { echo "block $b mixes reps"; exit 1; }
  [ "$(echo "$blk" | awk -F'|' '{print $1,$5}' | sort -u | wc -l)" -eq 6 ] || { echo "block $b incomplete"; exit 1; }; done
[ "$(for b in 0 6 12; do sed -n "$((b+1)),$((b+6))p" "$o" | awk -F'|' '{print $1,$5}' | md5sum; done | sort -u | wc -l)" -gt 1 ] || { echo "blocks not reshuffled"; exit 1; }
[ "$(awk -F, 'NR>1{print $(NF-2)","$(NF-1)","$NF}' "$t/r/v1/index.csv" | sort -u | grep -c '^1,[123],5$')" -eq 3 ] || { echo "tail_ok/block/seed columns wrong"; exit 1; }
# Review r1 (PR #40): an index with an older header must be refused, not appended to.
rm -rf "$t/r"; mkdir -p "$t/r/v1"; echo "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file" > "$t/r/v1/index.csv"
if TRIALS="$t/trials" WORKLOADS="spawn" REPS=1 RESULTS="$t/r" VERSION=v1 LABEL=local WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null 2>"$t/err"; then echo "old header accepted"; exit 1; fi
grep -q "header" "$t/err" || { echo "no header message"; exit 1; }
[ "$(wc -l < "$t/r/v1/index.csv")" -eq 1 ] || { echo "rows appended to old index"; exit 1; }
# Review r1: round-2 timer durations sized from measured rates of the slowest runtime
# (tokio-knob timer1ms ~470/s, timer100us ~830/s locally) with margin, not nominal periods.
grep -q 'MEASURE_S_timer1ms=${MEASURE_S_timer1ms:-240}' scripts/round2_user_data.sh || { echo "timer1ms not calibrated"; exit 1; }
grep -q 'MEASURE_S_timer100us=${MEASURE_S_timer100us:-150}' scripts/round2_user_data.sh || { echo "timer100us not calibrated"; exit 1; }
echo ok

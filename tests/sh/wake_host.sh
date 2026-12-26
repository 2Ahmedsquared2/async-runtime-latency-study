#!/usr/bin/env bash
# ROUND=wake (docs/remote-wake.md) on a mock host: the lines of round2_user_data.sh that build and run it, with the real scripts/wake_run.sh and
# scripts/knob_sweep.sh and a fake remote_wake. What a host leaves goes to the real scorer. How a host uploads, stops at its deadline and shuts down is
# the same for every round, see timers_host.sh. The launcher's side is in wake_launch.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/wake-host.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

mkdir -p "$q/bin" "$q/repo"; cp -R scripts configs "$q/repo/"
sys() { rm -rf "$q/sys"; for ((c=0; c<2*$1; c++)); do mkdir -p "$q/sys/cpu$c/topology"; echo "$((c%$1)),$((c%$1+$1))" > "$q/sys/cpu$c/topology/thread_siblings_list"; done; }   # <cores>
printf 'model name\t: Some CPU\n' > "$q/cpuinfo"
cat > "$q/bin/stub" <<'S'
#!/bin/bash
case ${0##*/} in
  cargo) echo "$*" >> "$Q/cargo"; [ -z "${NO_BUILD:-}" ] || exit 101; mkdir -p target/release; cp "$Q/fakebin" target/release/remote_wake ;;
  git) [ "$1" != rev-parse ] || printf 'a%.0s' {1..40} ;;
  sha256sum) printf '1%.0s' {1..64}; echo "  $1" ;;
  nproc) echo 16 ;;
  timeout) [ "$1" != --foreground ] || shift; [ "$1" = -k ] || exit 99; LIMIT=$3; export LIMIT; shift 3; exec "$@" ;;
  taskset) [ -z "${NO_TASKSET:-}" ] || exit 1; [ "$1" = -c ] || exit 99; ONLY=$2; export ONLY; shift 2; exec "$@" ;;
  round2_put) echo "$2" >> "$Q/put"; cp "$1" "$Q/last.tgz" ;;
esac
S
# remote_wake: logs its arguments and writes a record as the real one does. BAD is a list of <runtime>:<exit code>:<first round it is bad in>, where the
# tries after the build are round 0 and rt2 that parks is rt2-park. Exit 1 leaves a record with the reason in it.
cat > "$q/fakebin" <<'B'
#!/bin/bash
knobs=${ARL_KNOBS:-} park=; [ -z "$knobs" ] || park=-park
echo "$1$park $2 $3 $4 $ARL_WAKE_CPUS $ONLY $LIMIT" >> "$Q/runs"
n=$(wc -l < "$Q/runs"); r=$(( n <= 8 ? 0 : (n - 9) / 160 + 1 ))   # 8 tries, then rounds of 160 runs
rc=0; for b in ${BAD:-}; do IFS=: read -r name code first <<< "$b"; if [ "$name" = "$1$park" ] &&[ "$r" -ge "$first" ]; then rc=$code; fi; done
[ "$rc" -le 1 ] || exit "$rc"
failed=null; [ "$rc" = 0 ] || failed='"told to"'
case $1 in floor) ns=100 ;; rt2) ns=280 ;; *) ns=9000 ;; esac
[ -n "$knobs" ] || knobs='{}'
hops=100000 cpus=1,2,3,4,5 n="{\"hops\":100000,\"hop_p50_ns\":$ns.$r}"
case $2 in pair1-busy-*) ;; pair1-*) cpus=1,2,5 ;; esac
echo "{\"runtime\":\"$1\",\"layout\":\"${2%-*}\",\"load\":\"${2##*-}\",\"warmup_s\":$3,\"measure_s\":$4,\"knobs\":$knobs,\"cpus\":[$cpus],\"shared_core\":false,\"failed\":$failed,
\"count\":$hops,\"p50\":$ns.$r,\"p99\":$((2*ns)),\"p999\":$((3*ns)),\"hops_per_s\":$((1000000000/ns)).$r,\"wake_mean_ns\":50,\"wake_p50_ns\":50,\"wake_p99_ns\":60,\"send_late_p99_ns\":300,
\"clock_read_ns\":20.$RANDOM$RANDOM,\"nodes\":[$n,$n]}" > "$5"
exit "$rc"
B
chmod +x "$q/bin/stub" "$q/fakebin"; for c in cargo git sha256sum nproc timeout taskset round2_put; do ln -s stub "$q/bin/$c"; done

# the lines of the host script: its table, the build and the run
table=$(sed -n '/^case .ROUND in/,/^esac/p' scripts/round2_user_data.sh)
build=$(sed -n 's/^ *elif \(\[ "$ROUND" = timers \].*\); then \(.*\)$/if \1; then \2; else exit 98; fi/p' scripts/round2_user_data.sh)
paid=$(grep -E '^ *if \[ "\$ROUND" = timers \]' scripts/round2_user_data.sh)
printf '%s\n' "set -eu; trap 'echo \"\${PHASE_KEY:-}\" > \"\$Q/end\"' EXIT" "$table" 'export ROUND_DIR STATUS_FILE=$PWD/results/$ROUND_DIR/status.txt' \
  "$build" 'mkdir -p results/$ROUND_DIR; echo sha=x > results/$ROUND_DIR/env.txt' "$paid" 'exit 97' > "$q/host.sh"
host() { # <rounds> <host index> [VAR=value...]
  local runs=$1 i=$2; shift 2; rc=0
  rm -rf "$q/repo/results" "$q/repo/target" "$q"/{runs,cargo,put,last.tgz,end}; touch "$q"/{runs,cargo,put}
  (cd "$q/repo"; env Q="$q" PATH="$q/bin:$PATH" SYSFS_CPU="$q/sys" CPUINFO="$q/cpuinfo" ROUND=wake RUNS="$runs" HOST_INDEX="$i" SEED=$((i+1)) \
    TRIAL_HOOK="$q/bin/round2_trial_upload" "$@" bash "$q/host.sh") > "$q/log" 2>&1 < /dev/null || rc=$?
  O=$q/repo/results/remote-wake; }
tries=8
paid_runs() { tail -n +$((tries+1)) "$q/runs"; }
count() { paid_runs | wc -l | tr -d ' '; }
ends() { [ "$rc" = "$1" ] && [ "$(cat "$q/end")" = "${2:-}" ]; }

sys 8; host 2 0; mkdir -p "$q/scored"; cp -R "$O" "$q/scored/host-0" || true
t "a good host ends with 0 and as a finished one" eval 'ends 0 phase1 && [ "$(count)" = 320 ] && [ "$(wc -l < "$O/index.csv")" -eq 321 ] && ! grep -q ^FAILED "$O/status.txt"'
t "it builds the one program, once, as the page says" eval '[ "$(cat "$q/cargo")" = "build --release --locked --features rt2 --bin remote_wake" ]'
t "each of the eight trials is tried once before the paid runs" eval '[ "$(head -$tries "$q/runs" | cut -d" " -f1 | sort | tr "\n" " ")" = "compio floor glommio monoio rt2 rt2-park smol tokio " ]'
t "every round has each of the 160 runs once, and the rounds differ in order" eval '[ "$(paid_runs | awk "{b=int((NR-1)/160); if (seen[b,\$0]++) bad=1} END{print bad+0, NR}")" = "0 320" ] &&
  [ "$(paid_runs | sort -u | wc -l)" -eq 160 ] && [ "$(paid_runs | head -160 | cksum)" != "$(paid_runs | sed -n 161,320p | cksum)" ]'
# CPUs 8 to 15 are the second hardware threads of cores 0 to 7
t "0.5 s and 3 s, five CPUs of five cores, the program on one thread of each core, and a limit from outside" eval '[ "$(paid_runs | cut -d" " -f3- | sort -u)" = "0.5 3 1,2,3,4,5 0,1,2,3,4,5,6,7 28.5" ]'
t "env.txt names the CPU and the state of the five" eval 'grep -qx "cpu_model=Some CPU" "$O/env.txt" && [ "$(grep -c "^cpu[1-5] governor=none idle_off=none\$" "$O/env.txt")" = 5 ] && grep -q ^sha= "$O/env.txt"'
t "every row of the index has the commit and the seed" eval '[ "$(tail -n +2 "$O/index.csv" | grep -c ",a\{40\},.*,1\$")" = 320 ]'
t "what there is goes up once a round, not after each run" eval '[ "$(cat "$q/put")" = "partial.tgz
partial.tgz" ] && [ "$(tar tzf "$q/last.tgz" | grep -c "/rep[0-9]*.json\$")" = 320 ]'
paid_runs | sed -n 1,160p > "$q/order-0"   # not head, see order-1 in timers_host.sh
host 2 1; cp -R "$O" "$q/scored/host-1" || true
t "two hosts have two orders" eval '[ "$(count)" = 320 ] && ! cmp -s "$q/order-0" <(paid_runs | head -160)'
# Two rounds are too few for a decision, and that is all the scorer may say. tests/remote_wake_table_test.py has the decisions.
rc=0; python3 scripts/remote_wake_table.py --runs 2 --hosts 2 "$q/scored/host-0" "$q/scored/host-1" > "$q/table" 2> "$q/err" || rc=$?
t "the scorer takes the folders of the two hosts as they are, with every run" eval '[ $rc = 1 ] && ! grep -q "^FAILED" "$q/table" && [ "$(grep -c "| 2, 2, 2, 2 of 2, 2, 2, 2 |" "$q/table")" = 80 ] &&
  [ "$(grep "^DECISION host" "$q/table" | tr ";" "\n" | grep -vcE "^(DECISION host-[01]: NO RESULT:)? .* has 2 runs in .*, under 5\$|^ and [0-9]+ more\$")" = 0 ] &&
  [ "$(grep -c "^host-[01]: commit a\{40\}, binary 1\{64\}, seed [12]\$" "$q/table")" = 2 ]'

host 2 0 BAD="tokio:1:1 smol:137:2"
t "failed runs of another runtime stop nothing" eval 'ends 0 phase1 && [ "$(count)" = 320 ] && [ "$(grep -c "^FAILED tokio/" "$O/status.txt")" = 40 ] && [ "$(grep -c "^FAILED smol/.*/rep2 (killed" "$O/status.txt")" = 20 ] && [ "$(wc -l < "$q/put")" -eq 2 ]'
rc=0; python3 scripts/remote_wake_table.py --runs 2 --hosts 1 "$O" > "$q/table" 2> "$q/err" || rc=$?
t "and the scorer names them" eval '[ $rc = 1 ] && [ "$(grep -c "^FAILED tokio .*, 2 of 2 runs: \"told to\"" "$q/table")" = 20 ] && [ "$(grep -c "^FAILED smol .*, 1 of 2 runs: no record" "$q/table")" = 20 ]'
for v in rt2:4:2:3 floor:1:1:1; do IFS=: read -r trial code first rounds <<< "$v"
  host "$rounds" 0 BAD="$trial:$code:$first"
  t "of $rounds rounds, number $first is without a good run of $trial: the host ends there and says so" eval 'ends 6 && [ "$(count)" = $((first*160)) ] && grep -qx "STOPPED after round $first: no good run of $trial in it" "$O/status.txt"'
done

# before the paid runs
host 1 0 NO_BUILD=1;          t "a failed build ends the host" eval 'ends 101 && [ ! -s "$q/runs" ]'
host 1 0 NO_TASKSET=1;        t "a taskset that cannot set the CPUs ends the host" eval 'ends 1 && [ -s "$q/cargo" ] && [ ! -s "$q/runs" ]'
for v in rt2:3 monoio:3 floor:2 compio:124; do host 1 0 BAD="$v:0"
  t "${v%:*} that ends its try with ${v#*:} ends the host" eval 'ends "${v#*:}" && [ "$(wc -l < "$q/runs")" -le $tries ] && grep -q "${v%:*} cannot run here" "$q/log"'; done
sys 4; host 1 0;              t "a host with too few cores ends before the build" eval 'ends 64 && [ ! -s "$q/cargo" ]'
sys 8; cp -R "$q/scored/host-0" "$q/old"
again=0; (cd "$q/repo"; mkdir -p results; rm -rf results/remote-wake; mv "$q/old" results/remote-wake
  env Q="$q" PATH="$q/bin:$PATH" SYSFS_CPU="$q/sys" RUNS=1 SEED=9 ROUND_DIR=remote-wake scripts/wake_run.sh run) > "$q/log" 2>&1 || again=$?
t "records that are there already are not added to" eval '[ $again = 64 ] && [ "$(wc -l < "$O/index.csv")" -eq 321 ]'

[ $bad = 0 ] && echo OK-WAKE-HOST
exit $bad

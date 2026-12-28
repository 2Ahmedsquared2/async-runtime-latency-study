#!/usr/bin/env bash
# Amendment A22: ROUND=rt2 (latency and tick to order) and TPUT_STAGE=rt2 in scripts/round2_launch.sh, the trials files, the host's table and the report.
# Runs on a Mac or Linux. plan needs no credentials and no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset REPS_wake WAKE_ANSWER RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE RUST_VERSION GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/rt2-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin"; bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"; chmod +x "$Q/bin/aws"; export PATH="$Q/bin:$PATH"
run() { local verb=$1; shift; rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" "$@" bash scripts/round2_launch.sh "$verb" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out"; }
fits() { [ $(( $(sed -n 's/.* est_s_per_host=\([0-9]*\) .*/\1/p' "$Q/out") + 1800 )) -lt $(( $(sed -n 's/.* max_run_min=\([0-9]*\)$/\1/p' "$Q/out") * 60 )) ]; }
# the estimate and the limit that the launcher itself printed for the plan
cheap() { awk -v e="$(sed -n 's/.* est_cost_usd=\([0-9.]*\) .*/\1/p' "$Q/out")" -v c="$(sed -n 's/^PLAN .* cap=.\([0-9.]*\) total .*/\1/p' "$Q/out")" 'BEGIN { exit !(e > 0 && c > 0 && e <= .9 * c) }'; }

# 22 trials x 15 runs x 2 passes x (3 x 11 s + 31 s) = 42240 s;  21 x 20 x 2 x 2 x 11 s = 18480 s;  15 x 20 x 86 s = 25800 s
run plan ROUND=rt2 RT2_STAGE=latency
t "plan latency: 3 hosts, 15 runs, both passes, \$16.90, no deviation, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q DEVIATION "$Q/err" &&
  grep -Eq "^PLAN run_id=art2-rrt2-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=3 rate=.0.357/.* cap=.16.90 total .* runs/cell=15\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/latency.trials trials=22 workloads=\"spawn wake timer1ms echo64\" reps=15 phases=2 est_s_per_host=42240 est_cost_usd=12.57 .* max_run_min=852\$" "$Q/out"'
t "plan latency: half an hour is left for the builds and the reboot" fits
# a run takes about 2 s more than its nominal time (file times of an earlier launch), and the estimate leaves that out
t "plan latency: with 2.1 s more for each of the 2,640 runs, 40 minutes are left" eval '[ $(( 42240 + 2640 * 21 / 10 + 40 * 60 )) -lt $(( 852 * 60 )) ]'
t "plan latency: the estimate is at most 90% of the limit" cheap
run plan ROUND=rt2 RT2_STAGE=t2o
t "plan t2o: 3 hosts, 20 runs, both passes, \$8, no deviation" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && grep -q "cap=.8 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/t2o.trials trials=21 workloads=\"t2o-steady t2o-burst\" reps=20 phases=2 est_s_per_host=18480 est_cost_usd=5.50 .* max_run_min=403\$" "$Q/out"'
t "plan t2o: half an hour is left for the builds and the reboot" fits
t "plan t2o: the estimate is at most 90% of the limit" cheap
for wl in echo64r echo4kr; do
  run plan ROUND=tput TPUT_STAGE=rt2 WORKLOADS=$wl
  t "plan throughput $wl: 2 hosts, 20 runs of 15 trials, \$12.50" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && grep -q "type=c7i.4xlarge hosts=2 .* cap=.12.50 total .* runs/cell=20\$" "$Q/out" &&
    grep -q "trials_file=configs/throughput/rt2.trials trials=15 .* est_s_per_host=25800 est_cost_usd=10.23 .* max_run_min=472\$" "$Q/out"'
  t "plan throughput $wl: half an hour is left for the build" fits
  t "plan throughput $wl: the estimate is at most 90% of the limit" cheap
done
t "the four limits together are under 50 dollars" eval 'awk "BEGIN{exit !(16.90+8+2*12.5<50)}"'
t "the registration has the estimates that the launcher prints" eval 'tr "\n" " " < docs/round3-registration.md | grep -q "estimates of the measuring time are .12.57, .5.50 and twice .10.23, .38.53 together"'
for st in '' tput Latency; do run plan ROUND=rt2 RT2_STAGE="$st"; t "plan rt2: RT2_STAGE='$st' is refused" refused; done
run plan ROUND=rt2 RT2_STAGE=t2o HOSTS=4; t "plan rt2: a fourth host is refused" eval 'refused && grep -q "HOSTS=4 is not the registered 3" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=latency BUDGET_USD=16.91; t "plan latency: more than 16.90 dollars are refused" eval 'refused && grep -q "above the registered 16.90" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=t2o BUDGET_USD=8.01; t "plan t2o: more than 8 dollars are refused" eval 'refused && grep -q "above the registered 8" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r BUDGET_USD=12.51; t "plan throughput: more than 12.50 are refused" eval 'refused && grep -q "above the registered 12.50" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=t2o RUNS=10; t "plan t2o: other runs are named a deviation" grep -qxF "DEVIATION from the registration, round rt2: RUNS=10 (registered: 20)" "$Q/err"
while IFS='|' read -r s wl; do
  w=(); [ -z "$wl" ] || w=("WORKLOADS=$wl")
  # rivals and helpers take another seed for a repeat; their own tests have that
  case $s in latency|t2o|main) run plan ROUND=rt2 RT2_STAGE=$s SEED=2 ${w[@]+"${w[@]}"}
    t "plan $s${wl:+, $wl}: another seed is named a deviation" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round rt2: SEED=2 (registered: 1)" "$Q/err"' ;; esac
  for n in 150 999999; do run plan ROUND=rt2 RT2_STAGE=$s MEASURE_S_timer100us=$n ${w[@]+"${w[@]}"}
    t "plan $s${wl:+, $wl}: MEASURE_S_timer100us=$n is refused" eval 'refused && grep -q "MEASURE_S_timer100us" "$Q/err"'; done
done <<'D'
latency|
t2o|
main|wake
main|spawn timer1ms echo64 t2o-steady t2o-burst
rivals|
helpers|
D
run plan ROUND=rt2 RT2_STAGE=t2o INSTANCE_TYPE=c7i.4xlarge; t "plan rt2: another machine type is refused" refused

# ---- the stage main, two commits of rt2 on one host, with the numbers of A27: those of A24 with 24 runs of wake ----
# wake is a launch of its own: 7 trials x 2 passes x 24 x 11 s = 3696 s; the others 7 x 2 x 12 x (4 x 11 s + 31 s) = 12600 s;  4 x 20 x 86 s = 6880 s
FIVE="spawn timer1ms echo64 t2o-steady t2o-burst"
prest() { run plan ROUND=rt2 RT2_STAGE=main WORKLOADS="$FIVE" "$@"; }
pwake() { run plan ROUND=rt2 RT2_STAGE=main WORKLOADS=wake "$@"; }
prest
t "plan main, the other tests: 3 hosts, 12 runs, both passes, the five workloads, \$5.46, no deviation or warning, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err" &&
  grep -Eq "^PLAN run_id=art2-rrt2-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=3 rate=.0.357/.* cap=.5.46 total .* runs/cell=12\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/main.trials trials=7 workloads=\"$FIVE\" reps=12 phases=2 est_s_per_host=12600 est_cost_usd=3.75 .* max_run_min=275\$" "$Q/out"'
t "plan main, the other tests: the estimate is at most 90% of the limit" cheap
t "plan main, the other tests: 245 minutes a host, and 30 to spare" eval 'grep -qx "HOST TIME expected_min=245 with the builds, max_run_min=275" "$Q/out"'
pwake
t "plan main, wake: 3 hosts, 24 runs of wake, both passes, \$2.17, no deviation or warning, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err" &&
  grep -Eq "^PLAN run_id=art2-rrt2-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=3 rate=.0.357/.* cap=.2.17 total .* runs/cell=12\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/main.trials trials=7 workloads=\"wake\" reps=12 REPS_wake=24 phases=2 est_s_per_host=3696 est_cost_usd=1.10 .* max_run_min=109\$" "$Q/out"'
for wl in '' "spawn wake timer1ms echo64 t2o-steady t2o-burst" "wake spawn" "spawn timer1ms echo64 t2o-steady" "wake $FIVE"; do
  run plan ROUND=rt2 RT2_STAGE=main WORKLOADS="$wl"; t "plan main: WORKLOADS='$wl' is neither of the two launches" eval 'refused && grep -q "RT2_STAGE=main has two launches" "$Q/err"'; done
prest REPS_wake=24; t "plan main, the other tests: repeats of wake reach no host" eval '[ $rc = 0 ] && ! grep -q REPS_wake "$Q/out"'
AFTER=$(sed -n 's/^after=//p' scripts/before_after_build.sh)
t "plan main: says NOT READY exactly while the commit of the new version is the placeholder" eval '[ "$(grep -c "^NOT READY: after is a placeholder" "$Q/out" || true)" = "$([[ $AFTER =~ [1-9a-f] ]] && echo 0 || echo 1)" ]'
for n in 12 23; do pwake REPS_wake=$n
  t "plan main: $n runs of wake are named a deviation" grep -qxF "DEVIATION from the registration, round rt2: REPS_wake=$n (registered: 24)" "$Q/err"; done
pwake REPS_wake='24;x'; t "plan main: runs of wake that are no number are refused" eval 'refused && grep -q "bad REPS_wake" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=latency REPS_wake=24; t "plan latency: runs of wake that are set do not count in another stage" eval 'grep -q " reps=15 phases=2 est_s_per_host=42240 " "$Q/out"'
pwake
t "plan main: the estimate is at most 90% of the limit" cheap
t "plan main: names both commits" eval 'grep -Eq "^PAIR before=[0-9a-f]{40} after=[0-9a-f]{40}\$" "$Q/out"'
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r
t "plan throughput main: 2 hosts, 20 runs of 4 trials, \$3.97, no deviation or warning, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -Eq "DEVIATION|WARNING|REFUSED" "$Q/err" &&
  grep -q "type=c7i.4xlarge hosts=2 .* cap=.3.97 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/throughput/main.trials trials=4 workloads=\"echo64r\" reps=20 phases=1 est_s_per_host=6880 est_cost_usd=2.73 .* max_run_min=150\$" "$Q/out"'
t "plan throughput main: the estimate is at most 90% of the limit" cheap
# The whole time of a host: the measuring, 2.1 s more for each run of the first stage (the 86 s of a run of the second hold that), and 5 minutes for the builds.
# (3696 + 336 x 2.1 + 300) / 60 = 78.4, (12600 + 840 x 2.1 + 300) / 60 = 244.4 and (6880 + 300) / 60 = 119.7, rounded up. 30 minutes have to be left.
whole() { grep -qx "HOST TIME expected_min=$1 with the builds, max_run_min=$2" "$Q/out"; }
late() { refused && grep -q "a host needs about $1 min with its builds, and fewer than 30 are left before the deadline of $2 min" "$Q/err"; }
t "plan throughput main: says the whole time of a host, with 30 minutes to spare" whole 120 150
pwake; t "plan main, wake: says the whole time of a host, with 30 minutes to spare" whole 79 109
pwake MAX_RUN_MIN=108; t "plan main, wake: 29 minutes to spare are refused" late 79 108
prest MAX_RUN_MIN=274; t "plan main, the other tests: 29 minutes to spare are refused" late 245 274
# a cent less leaves less than half an hour, so $2.17, $5.46 and $3.97 are the smallest limits in whole cents
pwake BUDGET_USD=2.16; t "plan main, wake: \$2.16 is refused" late 79 108
prest BUDGET_USD=5.45; t "plan main, the other tests: \$5.45 is refused" late 245 274
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r BUDGET_USD=3.96; t "plan throughput main: \$3.96 is refused" late 120 149
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r MAX_RUN_MIN=149; t "plan throughput main: 29 minutes to spare are refused" late 120 149
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r BUDGET_USD=3.75; t "plan throughput main: the limit of A24 is refused, it leaves 21 minutes" late 120 141
pwake REPS_wake=48; t "plan main, wake: runs that are added count in the whole time" late 152 109   # (7392 + 672 x 2.1 + 300) / 60 = 151.7
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r
t "plan throughput main: names both commits" eval 'grep -Eq "^PAIR before=[0-9a-f]{40} after=[0-9a-f]{40}\$" "$Q/out"'
run plan ROUND=rt2 RT2_STAGE=t2o; t "plan t2o: no pair of commits in another stage" eval '[ $rc = 0 ] && ! grep -q "^PAIR" "$Q/out"'
pwake RUST_VERSION=1.80.0; t "plan main: another compiler is named a deviation" grep -qxF "DEVIATION from the registration, round rt2: RUST_VERSION=1.80.0 (registered: 1.88.0)" "$Q/err"
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r RUST_VERSION=1.80.0; t "plan throughput main: another compiler is named a deviation" grep -qxF "DEVIATION from the registration, round tput: RUST_VERSION=1.80.0 (registered: 1.88.0)" "$Q/err"
pwake HOSTS=4; t "plan main: a fourth host is refused" eval 'refused && grep -q "HOSTS=4 is not the registered 3" "$Q/err"'
pwake BUDGET_USD=2.18; t "plan main, wake: more than 2.17 dollars are refused" eval 'refused && grep -q "above the registered 2.17\$" "$Q/err"'
prest BUDGET_USD=5.47; t "plan main, the other tests: more than 5.46 dollars are refused" eval 'refused && grep -q "above the registered 5.46\$" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r HOSTS=3; t "plan throughput main: a third host is refused" eval 'refused && grep -q "HOSTS=3 is not the registered 2" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r BUDGET_USD=3.98; t "plan throughput main: more than 3.97 are refused" eval 'refused && grep -q "above the registered 3.97\$" "$Q/err"'
for wl in echo4kr "echo64r echo4kr" ''; do run plan ROUND=tput TPUT_STAGE=main WORKLOADS="$wl"; t "plan throughput main: WORKLOADS='$wl' is refused" eval 'refused && grep -q "is not echo64r" "$Q/err"'; done
# which binaries a trials file may name: the pair in the stage main and nothing else there, and nowhere else
unb() { ROUND=$1 RT2_STAGE=$2 TPUT_STAGE=$2 bash -c "set -euo pipefail; $(sed -n '/^pair_stage()/p; /^unbuilt()/,/END{exit bad/p' scripts/round2_launch.sh); unbuilt \"\$0\"" "$Q/bins" 2>/dev/null; }
echo 'before-x|target/release-before/async-runtime-latency|rt2|' > "$Q/bins"
t "binaries: release-before is built in the stage main only" eval 'unb rt2 main && unb tput main && ! unb rt2 t2o && ! unb tput rt2 && ! unb cmp main'
for b in release release-mimalloc release-other; do echo "x|target/$b/async-runtime-latency|rt2|" > "$Q/bins"
  t "binaries: target/$b is not built in the stage main" eval '! unb rt2 main && ! unb tput main'; done

# ---- the trials files ----
for s in latency t2o tput main tput-main; do t "$s: the committed trials files are what scripts/rt2_trials.py writes" python3 scripts/rt2_trials.py check $s; done
cp configs/rt2/t2o.trials configs/rt2/t2o-aa.trials "$Q/"; sed -i.bak 's/"pin_core":3/"pin_core":1/' "$Q/t2o.trials"
t "check: a changed setting is refused" eval '! python3 scripts/rt2_trials.py check t2o "$Q/t2o.trials" 2>/dev/null'
finals() { grep -E '^(tokio|smol|glommio|monoio|compio)-(base|final)\|' "$1" | sort; }
t "latency: defaults and tuned setups are the lines of the comparison" eval '[ "$(finals configs/rt2/latency.trials)" = "$(finals configs/comparison/trials | grep -v "^smol-final")" ]'
t "throughput: defaults and tuned setups are lines of T1" eval '[ -z "$(finals configs/throughput/rt2.trials | grep -vxFf configs/throughput/t1.trials)" ]'
# but for the stage helpers (A29), which repeats smol's tuned setup with it off: tests/rt2_helpers_test.py has its lines word for word
t "TCP_NODELAY is off in no trial, but for the stage helpers" eval '! grep -Eq "NODELAY=0|nodelay" $(ls configs/rt2/*.trials | grep -v "/helpers") configs/throughput/rt2.trials'
# The generator writes these lines, so its own check cannot see a mistake in them: here they stand as A22 point 2 has them.
settings() { awk -F'|' '$1=="" || /^#/ {next} {sub(/;?ARL_T2O_CPU=2$/, "", $4); print $1, $3 ($4=="" ? "" : " " $4)}' "$1" | grep -Ev '^(tokio|smol|glommio|monoio|compio)-(base|final) ' || true; }
cat > "$Q/want" <<'N'
tokio-aa tokio-knob ARL_KNOBS={"flavor":"multi_thread"}
tokio-worker tokio-knob TOKIO_FINAL,"driven":true}
tokio-awake tokio-knob TOKIO_FINAL,"driven":true,"spinner_us":"forever"}
smol-pin smol SMOL_PIN
smol-awake smol SMOL_PIN;ARL_KNOBS={"spinner_us":"forever"}
glommio-awake glommio-knob ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}
compio-awake compio-knob COMPIO_FINAL,"spinner_us":"forever"}
rt2-base rt2 ARL_KNOBS={"pin_core":3}
rt2-aa rt2 ARL_KNOBS={"pin_core":3}
rt2-park rt2 ARL_KNOBS={"idle":"park","pin_core":3}
busypoll busypoll ARL_KNOBS={"pin_core":3}
N
of_cmp() { awk -F'|' -v t="$1" '$1==t {print $4}' configs/comparison/trials; }
python3 - "$Q/want" "$(of_cmp tokio-final)" "$(of_cmp smol-final)" "$(of_cmp compio-final)" <<'P'
import sys
p, tokio, smol, compio = sys.argv[1:]
s = open(p).read().replace("TOKIO_FINAL", tokio[:-1]).replace("COMPIO_FINAL", compio[:-1]).replace("SMOL_PIN", ";".join(x for x in smol.split(";") if x != "ARL_SMOL_NODELAY=0"))
open(p, "w").write(s)
P
NOAHEAD='rt2-noahead rt2 ARL_KNOBS={"pin_core":3,"read_ahead":false}'
PARKED='rt2-park-noahead rt2 ARL_KNOBS={"idle":"park","pin_core":3,"read_ahead":false}'
awk -v n="$NOAHEAD" -v p="$PARKED" '{print} /^rt2-aa/ {print n} /^rt2-park/ {print p}' "$Q/want" > "$Q/want-off"
t "latency: the trials that cmp does not have are those of A22, with the two that do not read ahead" eval 'settings configs/rt2/latency.trials | diff "$Q/want-off" - >&2'
t "t2o: the same trials without compio-awake" eval 'settings configs/rt2/t2o.trials | diff <(grep -v "^compio-awake" "$Q/want-off") - >&2'
printf '%s\n' 'tokio-twin tokio ARL_KNOBS={"flavor":"multi_thread"}' 'smol-pin smol ARL_KNOBS={"pin_core":3}' 'glommio-awake glommio ARL_KNOBS={"pin_core":3,"spin_before_park_us":1000000}' \
  'rt2-base rt2 ARL_KNOBS={"pin_core":3}' 'rt2-twin rt2 ARL_KNOBS={"pin_core":3}' "$NOAHEAD" 'rt2-park rt2 ARL_KNOBS={"idle":"park","pin_core":3}' > "$Q/want-tput"
t "throughput: the trials that T1 does not have are those of A22" eval 'settings configs/throughput/rt2.trials | diff "$Q/want-tput" - >&2'
says() { sed -n 's/^# awake: \([^|]*\)|\([a-z ]*\):.*/\1 \2/p' "$1" | grep -v ' never$' | sort | tr '\n' ','; }
t "awake: who never rests, as A22 point 2 has it; all others sleep" eval '
  [ "$(says configs/rt2/latency.trials)" = "busypoll always,compio-awake always,glommio-awake always,glommio-final at times,rt2-aa always,rt2-base always,rt2-noahead always,smol-awake always,tokio-awake always," ] &&
  [ "$(says configs/rt2/t2o.trials)" = "busypoll always,glommio-awake always,glommio-final at times,rt2-aa always,rt2-base always,rt2-noahead always,smol-awake always,tokio-awake always," ] &&
  [ "$(says configs/throughput/rt2.trials)" = "glommio-awake always,glommio-final at times,rt2-base always,rt2-noahead always,rt2-twin always," ]'
{ for x in tokio-awake smol-awake glommio-awake compio-awake tokio-worker tokio-final smol-pin glommio-final monoio-final compio-final {tokio,smol,glommio,monoio,compio}-base; do echo "rt2-base|$x"; done
  for x in tokio-worker tokio-final smol-pin glommio-final monoio-final compio-final rt2-base; do echo "rt2-park|$x"; done; } | sort > "$Q/pairs"
pairs() { sed -n 's/^# contrast: //p' "$1" | sort; }
# each trial without read_ahead stands over every trial of another runtime that its twin stands over
off() { sed "p; /|rt2-base/d; s/^rt2-base/rt2-noahead/; s/^rt2-park/rt2-park-noahead/" | sort; }
t "pairs: the 43 of the latency stage and the 41 of tick to order (A22 point 4)" eval '[ "$(wc -l < "$Q/pairs")" -eq 22 ] &&
  [ "$(pairs configs/rt2/latency.trials | wc -l)" -eq 43 ] && pairs configs/rt2/latency.trials | cmp -s <(off < "$Q/pairs") - &&
  [ "$(pairs configs/rt2/t2o.trials | wc -l)" -eq 41 ] && pairs configs/rt2/t2o.trials | cmp -s <(grep -v "|compio-awake" "$Q/pairs" | off) -'
t "pairs: the A/A files hold the two twins" eval '(for s in latency t2o; do [ "$(pairs configs/rt2/$s-aa.trials | tr "\n" ,)" = "rt2-aa|rt2-base,tokio-aa|tokio-base," ] || exit 1; done)'
t "t2o: the exchange has its own CPU in every trial" eval '
  [ "$(grep -v "^#" configs/rt2/t2o.trials | grep -c "ARL_T2O_CPU=2\$")" = 21 ]'

# the stage main, written out from A24
P=target/release-before/async-runtime-latency N=target/release-after/async-runtime-latency
D='rt2|ARL_KNOBS={"pin_core":3}' E='rt2|ARL_KNOBS={"pin_core":3,"direct_sockets":0}' K='rt2|ARL_KNOBS={"idle":"park","pin_core":3}' X=';ARL_T2O_CPU=2'
lines() { grep -v '^#' "$1"; }
t "main: seven trials, each version with its own binary, and the exchange on its own CPU" eval 'printf "%s\n" "before-direct|$P|$D$X" "after-direct|$N|$D$X" "after-direct-aa|$N|$D$X" "before-epoll|$P|$E$X" "after-epoll|$N|$E$X" "before-park|$P|$K$X" "after-park|$N|$K$X" |
  diff - <(lines configs/rt2/main.trials) >&2'
t "main: three pairs, and the twin apart from them" eval '[ "$(pairs configs/rt2/main.trials | tr "\n" ,)" = "after-direct|before-direct,after-epoll|before-epoll,after-park|before-park," ] &&
  [ "$(pairs configs/rt2/main-aa.trials)" = "after-direct-aa|after-direct" ] && [ "$(lines configs/rt2/main-aa.trials)" = "$(lines configs/rt2/main.trials | grep "^after-direct")" ]'
t "throughput main: four trials" eval 'printf "%s\n" "before-spin|$P|$D" "after-spin|$N|$D" "before-park|$P|$K" "after-park|$N|$K" | diff - <(lines configs/throughput/main.trials) >&2'
sed 's/release-after/release-before/' configs/rt2/main.trials > "$Q/main.trials"; cp configs/rt2/main-aa.trials "$Q/"
t "check: the old binary under the name of the new one is refused" eval '! python3 scripts/rt2_trials.py check main "$Q/main.trials" 2>/dev/null'
t "main: the build script has the two commits that A27 registers, and no others" eval '[ "$(sed -n "/^## Amendment A27:/,/^## How/p" docs/round3-registration.md | sed -nE "s/^[|] .(before|after). [|] .([0-9a-f]+). [|].*/\1=\2/p" | sort)" = "$(grep -E "^(before|after)=" scripts/before_after_build.sh | sort)" ]'
t "main: the registration has the estimates and the limits that the launcher prints" eval 'tr "\n" " " < docs/round3-registration.md | grep -q "The limits are .2.17, .5.46 and .3.97, ..\$11.60 together.*estimates of the measuring time are .1.10, .3.75 and .2.73, .7.58 together"'
t "main: the three limits are no more than the \$11.60 of the page" eval 'awk "BEGIN { exit !(2.17 + 5.46 + 3.97 <= 11.60 + 1e-9) }"'

# ---- the host, and the state of a run ----
for s in latency t2o main; do
  t "host table: stage $s has its folder and its trials file" eval '
    [ "$(ROUND=rt2 RT2_STAGE=$s bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" scripts/round2_user_data.sh); echo \$ROUND_DIR \$TRIALS_FILE")" = "rt2-$s configs/rt2/$s.trials" ]'
done
t "host: rt2 is in the binary" grep -q '= rt2 \]; then cargo build --release --locked --features mini-knob,rt2' scripts/round2_user_data.sh
t "host: a workload with a dash has a valid name for its own length" grep -qF 'mv="MEASURE_S_${wl//-/_}"' scripts/knob_sweep.sh
t "collect: the state file names the stage" eval 'grep -q "echo \"RT2_STAGE=" scripts/round2_launch.sh && grep -q "PHASES|RT2_STAGE) printf" scripts/round2_launch.sh'

# ---- launch, with a fake EC2 that keeps the user data of each host; the launcher runs in a copy, whose origin is a local folder ----
R=$Q/repo; mkdir -p "$R/docs" "$Q/ec2"; cp -R scripts configs "$R/"; cp docs/round3-registration.md "$R/docs/"
cat > "$Q/ec2/aws" <<'A'
#!/bin/sh
echo "$@" >> "$Q/aws.log"
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  "ec2 describe-instances"|"ec2 terminate-instances") ;;
  *) exit 99 ;;
esac
A
chmod +x "$Q/ec2/aws"; URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
save() { g add -A; g commit -qm "$1"; g push -q origin HEAD:refs/heads/main; }
save start
launch() { rm -f "$Q"/ud-*; : > "$Q/aws.log"; rc=0; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RETRY_S=1 AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes \
  GIT_SHA="$(g rev-parse HEAD)" "$@" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
hosts() { ls "$Q" | grep -c '^ud-' || true; }
gets() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\$ROUND/\${RT2_STAGE:-}\${TPUT_STAGE:-}/\$WORKLOADS/\$RUNS/\$PHASES/\$MAX_RUN_MIN/\$HOST_INDEX/\$SEED/\${MEASURE_S:-}/\${MEASURE_S_timer1ms:-}\""; }
no_host() { [ $rc != 0 ] && [ "$(hosts)" = 0 ] && [ ! -s "$Q/aws.log" ] && grep -q "$1" "$Q/err"; }
launch ROUND=rt2 RT2_STAGE=latency
t "launch latency: three hosts, each with the stage, its own seed and the deadline of \$16.90" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ] &&
  (for i in 0 1 2; do [ "$(gets $i)" = "rt2/latency/spawn wake timer1ms echo64/15/2/852/$i/$((i+1))/10/30" ] || exit 1; done)'
launch ROUND=rt2 RT2_STAGE=t2o
t "launch t2o: three hosts, each with the stage, its own seed and the deadline of \$8" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ] &&
  (for i in 0 1 2; do [ "$(gets $i)" = "rt2/t2o/t2o-steady t2o-burst/20/2/403/$i/$((i+1))/10/30" ] || exit 1; done)'
t "launch t2o: every host ends itself, by terminating, at its deadline" eval '[ "$(grep -c "^ec2 run-instances .*--instance-initiated-shutdown-behavior terminate " "$Q/aws.log")" = 3 ]'
t "launch t2o: the state file has the stage, for collect" grep -qx RT2_STAGE=t2o "$Q"/st/art2-rrt2-*.state
for wl in echo64r echo4kr; do
  launch ROUND=tput TPUT_STAGE=rt2 WORKLOADS=$wl
  t "launch throughput $wl: two hosts, each with the stage, its own seed and the deadline of \$12.50" eval '[ $rc = 0 ] && [ "$(hosts)" = 2 ] &&
    (for i in 0 1; do [ "$(gets $i)" = "tput/rt2/$wl/20/1/472/$i/$((i+1))//" ] || exit 1; done)'
done
rt2_launches() { launch ROUND=rt2 RT2_STAGE=t2o; no_host "$1" || return 1; launch ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r; no_host "$1"; }
sed -i.bak 's/^## Amendment A22:/## A22:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; save "no A22"
t "launch: refused while the page has no A22" rt2_launches "Amendment A22"
cp docs/round3-registration.md "$R/docs/"
for f in configs/rt2/t2o.trials configs/rt2/t2o-aa.trials configs/throughput/rt2.trials; do   # committed, so only the generator can tell
  sed -i.bak 's/"idle":"park",//; s/tokio-aa|tokio-base/rt2-aa|tokio-base/' "$R/$f"; rm "$R/$f.bak"; save "changed $f"
  case $f in *throughput*) launch ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r ;; *) launch ROUND=rt2 RT2_STAGE=t2o ;; esac
  t "launch: refused with a committed $f that rt2_trials.py does not write" no_host "is not what rt2_trials.py make writes"
  cp "$f" "$R/$f"
done
save "as before"
# other numbers than the registered ones, which the page does not name, and files that are not those of the commit: no host
launch ROUND=rt2 RT2_STAGE=t2o RUNS=10
t "launch t2o: 10 runs start no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUNS=10 (registered: 20)"
launch ROUND=rt2 RT2_STAGE=latency RUNS=14
t "launch latency: 14 runs start no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUNS=14 (registered: 15)"
launch ROUND=rt2 RT2_STAGE=latency MEASURE_S_timer100us=999999
t "launch latency: MEASURE_S_timer100us starts no host" no_host "MEASURE_S_timer100us"
launch ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r RUNS=10
t "launch throughput: 10 runs start no host" no_host "does not name this: DEVIATION from the registration, round tput: RUNS=10 (registered: 20)"
for f in scripts/knob_sweep.sh scripts/round2_verdict.py scripts/round2_tput_run.sh; do
  echo "# changed and not committed" >> "$R/$f"
  case $f in *tput*) launch ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r ;; *) launch ROUND=rt2 RT2_STAGE=t2o ;; esac
  t "launch: refused with a $f that is not the one in the commit" no_host "REFUSED: $f is not the one in "
  g checkout -q -- "$f"
done
launch ROUND=rt2 RT2_STAGE=t2o; t "launch t2o: with the files of the commit again, three hosts" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ]'

# ---- launch of the stage main: the pair is read from the build script, which here names two commits of the made-up origin ----
[ -f "$R/scripts/rt2_before_after.py" ] || echo "# stand-in for the scorer" > "$R/scripts/rt2_before_after.py"
build() { sed -i.bak "s/^before=.*/before=$1/; s/^after=.*/after=$2/" "$R/scripts/before_after_build.sh"; rm "$R/scripts/before_after_build.sh.bak"; }
page() { sed "/^## Amendment A27:/,/^## How/{s/^| .before. | .[0-9a-f]*. |/| \`before\` | \`$1\` |/;s/^| .after. | .[0-9a-f]*. |/| \`after\` | \`$2\` |/;}" docs/round3-registration.md > "$R/docs/round3-registration.md"; }
pair() { build "$1" "$2"; page "$1" "$2"; }   # the build script and the table of A27 name the same two
wakes() { bash -c "$(sed -n 2p "$Q/ud-$1"); env" | sed -n 's/^REPS_wake=//p'; }   # as the sweep gets it, in both boots: the host starts its second one from a copy of the same file
main1() { launch ROUND=rt2 RT2_STAGE=main WORKLOADS=wake "$@"; }
# the answer about the launch of wake, as scripts/rt2_before_after.py --first writes it; $1 the word, $2 the run, $3 the commit
says() { printf 'answer=%s\nrun_id=%s\ncommit=%s\n' "$1" "${2:-art2-rrt2-7-7}" "${3:-$(g rev-parse HEAD)}" > "$Q/answer"; }
mkdir -p "$Q/st"; echo A27_LAUNCH=wake > "$Q/st/art2-rrt2-7-7.state"; echo RT2_STAGE=main > "$Q/st/art2-rrt2-8-8.state"
rest_now() { launch ROUND=rt2 RT2_STAGE=main WORKLOADS="$FIVE" WAKE_ANSWER="$Q/answer" "$@"; }   # with the answer that is there
tput_now() { launch ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r WAKE_ANSWER="$Q/answer" "$@"; }
main2() { says "go on"; tput_now "$@"; }
both_no() { main1; no_host "$1" || return 1; main2; no_host "$1"; }
OLD=$(g rev-parse HEAD); echo 1 > "$R/one"; save one; NEW=$(g rev-parse HEAD)
pair "$OLD" 0000000000000000000000000000000000000000; save "the placeholder"
t "launch main: the placeholder for the new version starts no host" both_no "after is a placeholder"
pair "$OLD" "$NEW"; save "the pair"
main1
t "launch main, wake: three hosts with no answer yet, each with the stage, its own seed and the deadline of \$2.17" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ] &&
  (for i in 0 1 2; do [ "$(gets $i)" = "rt2/main/wake/12/2/109/$i/$((i+1))/10/30" ] || exit 1; done)'
W1=$(sed -n 's/^launched .* run_id=\([^;]*\);.*/\1/p' "$Q/out")
t "launch main: every host gets the 24 runs of wake" eval '(for i in 0 1 2; do [ "$(wakes $i)" = 24 ] || exit 1; done)'
t "launch main: the user data is under the 16384 bytes of EC2" eval '[ "$(wc -c < "$Q/ud-0")" -le 15872 ]'
t "launch main: the state file has the stage, for collect" eval 'grep -qx RT2_STAGE=main "$Q"/st/art2-rrt2-*.state'
main2
t "launch throughput main: two hosts, each with the stage, its own seed and the deadline of \$3.97" eval '[ $rc = 0 ] && [ "$(hosts)" = 2 ] &&
  (for i in 0 1; do [ "$(gets $i)" = "tput/main/echo64r/20/1/150/$i/$((i+1))//" ] || exit 1; done)'
# the second and the third launch start only on a "go on" about a launch of wake that was started here
rest_no() { rest_now; no_host "$1" || return 1; tput_now; no_host "$1"; }
says "go on" "$W1"; rest_now
t "launch main, the other tests: go on about the launch above starts three hosts, with the five tests and the deadline of \$5.46" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ] &&
  (for i in 0 1 2; do [ "$(gets $i)" = "rt2/main/$FIVE/12/2/275/$i/$((i+1))/10/30" ] && [ -z "$(wakes $i)" ] || exit 1; done)'
W2=$(sed -n 's/^launched .* run_id=\([^;]*\);.*/\1/p' "$Q/out")
says "go on" "$W2"; t "launch main: an answer about the launch of the other tests starts no host" rest_no "is not a launch of wake that was started from here"
says "go on" art2-rrt2-8-8; t "launch main: an answer about a launch that was not of wake starts no host" rest_no "is not a launch of wake that was started from here"
says "go on" art2-rrt2-9-9; t "launch main: an answer about a run that this machine does not know starts no host" rest_no "is not a launch of wake that was started from here"
for w in stop rehearsal; do says $w; t "launch main: the answer $w starts no host" rest_no "the answer is $w, not go on"; done
rm "$Q/answer"; t "launch main: no answer file starts no host" rest_no "this launch needs the file"
launch ROUND=rt2 RT2_STAGE=main WORKLOADS="$FIVE"; t "launch main: no WAKE_ANSWER starts no host" no_host "this launch needs the file"
for a in '' 'go on' "answer=go on"; do echo "$a" > "$Q/answer"; t "launch main: a file that is no answer starts no host: '$a'" rest_no "is not an answer of the scorer"; done
says "go on"; echo "answer=stop" >> "$Q/answer"; t "launch main: an answer with a line too many starts no host" rest_no "is not an answer of the scorer"
says "go on" "" "$(printf '%040d' 0)"; t "launch main: an answer about a commit that is not known starts no host" rest_no "differs from that in more than docs"
WAS=$(g rev-parse HEAD); echo "a dated line" >> "$R/docs/round3-registration.md"; save "a line on the page"
says "go on" "" "$WAS"; rest_now; t "launch main: a line on the page after the first launch stops nothing" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ]'
echo "# another sweep" >> "$R/scripts/knob_sweep.sh"; save "another sweep"; t "launch main: an answer about another sweep starts no host" rest_no "differs from that in more than docs"
cp scripts/knob_sweep.sh "$R/scripts/"; pair "$OLD" "$NEW"; save "as before"
main1 RUNS=10; t "launch main: 10 runs start no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUNS=10 (registered: 12)"
main1 REPS_wake=12; t "launch main: 12 runs of wake start no host" no_host "does not name this: DEVIATION from the registration, round rt2: REPS_wake=12 (registered: 24)"
main2 SEED=7; t "launch throughput main: another seed starts no host, its scorer takes only 1 and 2" no_host "does not name this: DEVIATION from the registration, round tput: SEED=7 (registered: 1)"
main2 RUNS=10; t "launch throughput main: 10 runs start no host" no_host "does not name this: DEVIATION from the registration, round tput: RUNS=10 (registered: 20)"
main1 MAX_RUN_MIN=108; t "launch main: a deadline that leaves 29 minutes starts no host" no_host "fewer than 30 are left before the deadline of 108 min"
main2 MAX_RUN_MIN=149; t "launch throughput main: a deadline that leaves 29 minutes starts no host" no_host "fewer than 30 are left before the deadline of 149 min"
main1 MAX_RUN_MIN=110; t "launch main: a deadline above the budget's starts no host" no_host "bad MAX_RUN_MIN: 110"
main2 MAX_RUN_MIN=151; t "launch throughput main: a deadline above the budget's starts no host" no_host "bad MAX_RUN_MIN: 151"
sed -i.bak 's/^## Amendment A27:/## A27:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; save "no A27"
t "launch main: refused while the page has no A27, though it has A24" both_no "Amendment A27"
pair "$OLD" "$NEW"; save "A27"
for c in "$NEW $NEW" "$OLD $OLD" "$NEW $OLD"; do page $c; save "a page with $c"; t "launch main: refused when A27 names other commits than the build script" both_no "are not the two that Amendment A27"; done
page "$NEW" "$OLD"; awk -v b="| \`before\` | \`$OLD\` |" -v a="| \`after\` | \`$NEW\` |" '/^## Amendment A27:/ {print b; print a} {print}' "$R/docs/round3-registration.md" > "$Q/page"; cp "$Q/page" "$R/docs/round3-registration.md"; save "the right rows above A27"
t "launch main: rows outside A27 do not count" both_no "are not the two that Amendment A27"
pair "$OLD" "$NEW"; save "A27 again"
main1 RUST_VERSION=1.80.0; t "launch main: another compiler starts no host" no_host "does not name this: DEVIATION from the registration, round rt2: RUST_VERSION=1.80.0 (registered: 1.88.0)"
main2 RUST_VERSION=1.80.0; t "launch throughput main: another compiler starts no host" no_host "does not name this: DEVIATION from the registration, round tput: RUST_VERSION=1.80.0 (registered: 1.88.0)"
for f in scripts/before_after_build.sh scripts/built_from.sh scripts/rt2_before_after.py scripts/rt2_trials.py scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py; do   # the last three are imported by the scorer
  echo "# changed and not committed" >> "$R/$f"
  t "launch main: refused with a $f that is not the one in the commit" both_no "REFUSED: $f is not the one in "
  g checkout -q -- "$f"
done
for f in configs/rt2/main.trials configs/rt2/main-aa.trials configs/throughput/main.trials; do   # committed, so only the generator can tell
  sed -i.bak 's/release-after/release-before/' "$R/$f"; rm "$R/$f.bak"; save "changed $f"
  case $f in *throughput*) main2 ;; *) main1 ;; esac
  t "launch main: refused with a committed $f that gives the new version the old binary" no_host "is not what rt2_trials.py make writes"
  cp "$f" "$R/$f"; save "as before"
done
# a commit that no main has: on another branch of origin, and nowhere on it
g checkout -q -b side; echo 2 > "$R/two"; g add -A; g commit -qm side; SIDE=$(g rev-parse HEAD); g push -q origin side; g checkout -q -
for c in "$SIDE $NEW" "$OLD $SIDE"; do pair $c; save "pair $c"; t "launch main: refused with a commit of the pair that is on a branch and not on main" both_no "is not on main of origin"; done
for c in "${OLD:0:12} $NEW" "$OLD main" "$OLD "; do pair $c ''; save "pair $c"; t "launch main: refused when the pair is not two whole commits: '$c'" both_no "names no whole commit"; done
pair "$OLD" "$OLD"; save "one twice"; t "launch main: refused when both versions are one commit" both_no "the same commit"
pair "$OLD" "$NEW"; save "the pair again"; main1; t "launch main: with the right pair again, three hosts" eval '[ $rc = 0 ] && [ "$(hosts)" = 3 ]'

# ---- the report, from made-up runs in which rt2 is twice as fast ----
python3 - "$Q" <<'P'
import csv, json, os, random, sys, tarfile
q = sys.argv[1]; rng = random.Random(1)
names = [l.split("|") for l in open("configs/rt2/t2o.trials") if l.strip() and l[0] != "#"]
head = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed".split(",")
for h in range(3):
    os.makedirs(f"{q}/run/host-{h}")
    d = f"{q}/tmp/{h}/results/rt2-t2o"; os.makedirs(d)   # a host packs its whole results folder after each pass, so phase2.tgz holds the first pass again
    with open(f"{d}/index.csv", "w", newline="") as f: csv.writer(f).writerow(head)
    for p, label in ((1, "aws-unpinned"), (2, "aws-pinned")):
        with open(f"{d}/index.csv", "a", newline="") as f:
            w = csv.writer(f)
            for t, _, rt, _ in names:
                for wl in ("t2o-steady", "t2o-burst"):
                    for r in range(1, 21):
                        x = (5000 if rt == "rt2" else 10000) * rng.uniform(0.99, 1.01); at = f"{label}/{t}/{wl}/rep{r}.json"
                        os.makedirs(os.path.dirname(f"{d}/{at}"), exist_ok=True)
                        json.dump({"cpu_ms": 10000 if "awake" in t or rt == "rt2" else 2500, "count": 14000, "t2o_ticks": 100000, "measured_thread_vcsw": 7000, "t2o_send_lag_p99_ns": 12000 if t == "smol-pin" else 900}, open(f"{d}/{at}", "w"))
                        w.writerow(["rt2-t2o", label, t, rt, wl, r, "", x / 2, x, x * 2, 14000, "h", "c", f"results/rt2-t2o/{at}", 10, "b", 0, r, 1 + h])
        with tarfile.open(f"{q}/run/host-{h}/phase{p}.tgz", "w:gz") as z: z.add(f"{q}/tmp/{h}/results", "results")
    open(f"{q}/run/host-{h}/DONE", "w").close()
open(f"{q}/run/hosts_launched", "w").write("3\n")
P
rc=0; bash scripts/round2_all.sh "$Q/run" > "$Q/out" 2> "$Q/err" || rc=$?
V=$Q/run/report/VERDICTS.md
t "report: exit 0, with verdicts, percentiles, the A/A pairs and the CPU table" eval '[ $rc = 0 ] && [ -s "$V" ] && [ -s "$Q/run/report/PERCENTILES.md" ] && [ -s "$Q/run/report-aa/VERDICTS.md" ] && [ -s "$Q/run/report/RT2.md" ]'
t "report: rt2 is ranked over a sleeping and an always-awake trial on three hosts" eval '
  [ "$(grep -c "| aws-pinned | rt2-base | tokio-final | t2o-steady | .* BETTER .* ranked BETTER |" "$V")" = 3 ] && [ "$(grep -c "| rt2-base | tokio-awake | t2o-burst | .* ranked BETTER |" "$V")" = 6 ]'
t "report: rt2 asleep and awake have the same made-up numbers, so that pair is a tie" eval '[ "$(grep -c "| rt2-park | rt2-base | .* tie |\$" "$V")" -ge 1 ] && ! grep -Eq "\| rt2-park \| rt2-base .*ranked" "$V"'
t "report: the A/A pairs are apart from the others" eval 'grep -q "| tokio-aa | tokio-base |" "$Q/run/report-aa/VERDICTS.md" && ! grep -q "tokio-aa" "$V"'
t "CPU table: every trial says who keeps a core awake, the cores used, and the sleeps per tick" eval '
  grep -q "^| rt2-base | always: the runtime itself, its default | 20 | .* | 1.00 | 0.070 | 0.9 |\$" "$Q/run/report/RT2.md" && grep -q "^| tokio-final | never: .* | 0.25 | 0.070 | 0.9 |\$" "$Q/run/report/RT2.md"'
t "CPU table: the first pass, which the second archive of a host holds again, is counted once: 20 runs in all 252 rows, as in the verdicts" eval '
  [ "$(grep -c "^| .* | 20 | " "$Q/run/report/RT2.md")" = 252 ] && [ "$(grep -c "^| [a-z0-9-]* | [a-z].* | [0-9]* | " "$Q/run/report/RT2.md")" = 252 ] &&
  [ "$(grep -c "| aws-unpinned | rt2-base | tokio-final | t2o-steady | 20/20 | " "$V")" = 3 ]'
t "CPU table: a trial whose exchange was late has no result" eval '[ "$(grep -c "NO RESULT" "$Q/run/report/RT2.md")" = 12 ] && [ "$(grep "^| smol-pin" "$Q/run/report/RT2.md" | grep -c "12.0: NO RESULT |\$")" = 12 ]'
t "report: no pair with that trial has a verdict or is ranked, and the others are" eval '[ "$(grep -c "| smol-pin | t2o-.* NO RESULT: smol-pin, ticks sent late | .* no rank | no rank |\$" "$V")" = 48 ] &&
  [ "$(grep -c "| smol-pin | t2o-" "$V")" = 48 ] && [ "$(grep -c "NO RESULT: " "$V")" = 48 ]'
t "report: every table says who reads ahead, which trials are pinned and what was not given; the one lead held back is the one over smol-awake" eval '[ "$(grep -c "^Reading: rt2-base and rt2-park " "$V")" = 3 ] && [ "$(grep -c "^Pinning: rt2-base, rt2-park, rt2-noahead and rt2-park-noahead are pinned to core 3; of the trials they are paired with, tokio-awake, tokio-worker, tokio-final, tokio-base, smol-base, glommio-base, monoio-base and compio-base are not pinned to a core by their settings\.\$" "$V")" = 3 ] &&
  [ "$(grep -Ec "^(Reading|Pinning|Not given): " "$Q/run/report/RT2.md")" = 3 ] && [ "$(grep -c "^Not given: .*smol-awake in t2o-steady, t2o-burst: " "$V")" = 3 ] &&
  [ "$(grep -c "not ahead: " "$V")" = 24 ] && ! grep -q "read buffer" "$V" &&
  [ "$(grep -Ec "^\| aws-(un)?pinned \| rt2-(base|noahead) \| smol-awake \| t2o-.* \| BETTER, not ahead \(last column\) \| .* \| not ahead: the lead over smol-awake cannot be claimed, because smol-awake was not given a way to stay awake " "$V")" = 24 ]'
sed '/^# awake: busypoll/d' configs/rt2/t2o.trials > "$Q/silent.trials"
t "CPU table: a trial that does not say it is refused" eval '! python3 scripts/rt2_table.py "$Q"/run/unpacked/host-0/phase1/results/rt2-t2o/index.csv --trials "$Q/silent.trials" >/dev/null 2>"$Q/err" && grep -q "no awake line for busypoll" "$Q/err"'
I=$Q/run/unpacked/host-0/phase1/results/rt2-t2o/index.csv; mkdir -p "$Q/twice/host-0"; cp -R "$(dirname "$I")" "$Q/twice/host-0/a"
sed -n 2p "$I" | awk -F, -v OFS=, '{$9 = $9 + 1; print}' >> "$Q/twice/host-0/a/index.csv"   # the first run once more, with another p99
t "CPU table: a run that is there twice with different figures stops the table" eval '! python3 scripts/rt2_table.py "$Q/twice/host-0/a/index.csv" --trials configs/rt2/t2o.trials >/dev/null 2>"$Q/err" &&
  grep -q "duplicate run .* with different data" "$Q/err"'
exit $bad

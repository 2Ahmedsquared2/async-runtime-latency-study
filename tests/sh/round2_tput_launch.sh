#!/usr/bin/env bash
# ROUND=tput in scripts/round2_launch.sh: plan of T0 and T1, refusals, and one existing round whose plan is unchanged.
# Runs on a Mac or Linux. plan needs no credentials and no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/tput-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin"
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }

# A fake aws that records a call: plan must not make one.
printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"
chmod +x "$Q/bin/aws"
export PATH="$Q/bin:$PATH"
[ "$(command -v aws)" = "$Q/bin/aws" ] || { echo "the fake aws is not first on PATH"; exit 1; }

L=scripts/round2_launch.sh
run() { local verb=$1; shift; rc=0; : > "$Q/aws.log"; env "$@" bash "$L" "$verb" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
run_id() { sed -n 's/^PLAN run_id=\([^ ]*\) .*/\1/p' "$Q/out"; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out"; }

# ---- t0 plan: registered numbers, mst estimate, one workload ----
# t0: 11 trials (base and twin of five runtimes, plus null) x 5 runs x 40 s = 2200 s; 2 hosts x 0.611 h x $0.714 = $0.87
# cap 1.50*54/(0.714*2) = 56 min, max_hours=0
for wl in echo64r echo4kr; do
  run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=$wl
  t "plan t0 $wl: run id art2-rtput-, hosts 2, budget 1.50, 5 runs, c7i.4xlarge at 0.714" eval '[ $rc = 0 ] && [[ "$(run_id)" =~ ^art2-rtput-[0-9]+-[0-9]+$ ]] &&
    grep -q "Key=round,Value=tput}" "$Q/out" && grep -q "^PLAN .* type=c7i.4xlarge hosts=2 rate=\$0.714/h/host (PLACEHOLDER until priced) cap=\$1.50 total max_hours=0 runs/cell=5\$" "$Q/out"'
  t "plan t0 $wl: estimate 11 trials, 2200 s, mst 40 s a run" eval '[ $rc = 0 ] &&
    grep -q "trials_file=configs/throughput/t0.trials trials=11 workloads=\"$wl\" reps=5 phases=1 est_s_per_host=2200 est_cost_usd=0.87 " "$Q/out" &&
    grep -q "DRY RUN: nothing launched" "$Q/out" && [ ! -s "$Q/aws.log" ]'
done

# ---- t1 is refused while the ladder has no line for the workload; in a copy, because the committed file has its lines since T0 ----
R=$Q/repo; mkdir -p "$R"; cp -R scripts configs "$R/"
echo '# no line yet' > "$R/configs/throughput/ladder"
for wl in echo64r echo4kr; do
  rc=0; : > "$Q/aws.log"
  env ROUND=tput TPUT_STAGE=t1 WORKLOADS=$wl bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
  t "plan t1: refused while configs/throughput/ladder has no line for $wl" eval 'refused && grep -q "ladder" "$Q/err"'
done
printf '%s\n' 'echo64r|1000,2000,3000,4000' 'echo4kr|500,1000,1500,2000' > "$R/configs/throughput/ladder"
# t1: 17 trials (t0 plus five finals and mini-knob) x 10 runs x 86 s = 14620 s; 2 hosts x 4.061 h x $0.714 = $5.80
for wl in echo64r echo4kr; do
  rc=0; : > "$Q/aws.log"
  env ROUND=tput TPUT_STAGE=t1 WORKLOADS=$wl bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
  t "plan t1 $wl: 10 runs, 17 trials, 14620 s, full 86 s a run" eval '[ $rc = 0 ] && [[ "$(run_id)" =~ ^art2-rtput-[0-9]+-[0-9]+$ ]] &&
    grep -q "^PLAN .* hosts=2 .* cap=\$10 total .* runs/cell=10\$" "$Q/out" &&
    grep -q "trials_file=configs/throughput/t1.trials trials=17 workloads=\"$wl\" reps=10 phases=1 est_s_per_host=14620 est_cost_usd=5.80 " "$Q/out" &&
    [ ! -s "$Q/aws.log" ]'
done

# ---- nagle (A20): eleven trials x 20 runs x 92 s = 20240 s; 2 hosts x 5.622 h x $0.714 = $8.03; 20 runs and $10 are its own registered numbers ----
for wl in echo64r echo4kr; do
  run plan ROUND=tput TPUT_STAGE=nagle WORKLOADS=$wl
  t "plan nagle $wl: 11 trials, 20 runs, 92 s a run, 2 hosts, \$10, no deviation, and it fits the deadline" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ] && [ ! -s "$Q/aws.log" ] &&
    grep -q "^PLAN .* type=c7i.4xlarge hosts=2 .* cap=\$10 total .* runs/cell=20\$" "$Q/out" &&
    grep -q "trials_file=configs/throughput/nagle.trials trials=11 workloads=\"$wl\" reps=20 phases=1 est_s_per_host=20240 est_cost_usd=8.03 .* max_run_min=378\$" "$Q/out"'
done
run plan ROUND=tput TPUT_STAGE=nagle WORKLOADS="echo64r echo4kr"
t "plan nagle: both workloads in one launch are refused" refused
run plan ROUND=tput TPUT_STAGE=nagle WORKLOADS=echo64r BUDGET_USD=10.01
t "plan nagle: more than 10 dollars are refused" eval 'refused && grep -q "above the registered 10" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=nagle WORKLOADS=echo64r HOSTS=3
t "plan nagle: a third host is refused" eval 'refused && grep -q "HOSTS=3 is not the registered 2" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=nagle WORKLOADS=echo64r RUNS=10
t "plan nagle: RUNS=10 is named a deviation from 20" eval 'grep -qxF "DEVIATION from the registration, round tput: RUNS=10 (registered: 20)" "$Q/err"'
echo '# no line yet' > "$Q/no-ladder"; cp "$R/configs/throughput/ladder" "$Q/ladder"; cp "$Q/no-ladder" "$R/configs/throughput/ladder"
rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=nagle WORKLOADS=echo64r bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan nagle: refused without a ladder line" eval 'refused && grep -q "ladder" "$Q/err"'
cp "$Q/ladder" "$R/configs/throughput/ladder"
grep -Ev '^(#|$)' configs/throughput/nagle.trials > "$Q/nagle" || true
cat > "$Q/want" <<'N'
smol-base|BIN|smol|
smol-twin|BIN|smol|
smol-nagle|BIN|smol|ARL_KNOBS={"nodelay":false}
smol-pin|BIN|smol|ARL_KNOBS={"pin_core":3}
smol-final|BIN|smol|ARL_KNOBS={"pin_core":3,"nodelay":false}
tokio-base|BIN|tokio|ARL_KNOBS={"flavor":"multi_thread"}
tokio-twin|BIN|tokio|ARL_KNOBS={"flavor":"multi_thread"}
tokio-nagle|BIN|tokio|ARL_KNOBS={"flavor":"multi_thread","nodelay":false}
glommio-base|BIN|glommio|ARL_KNOBS={}
glommio-twin|BIN|glommio|ARL_KNOBS={}
glommio-nagle|BIN|glommio|ARL_KNOBS={"nodelay":false}
N
sed -i.bak 's#BIN#target/release/async-runtime-latency#' "$Q/want"
t "nagle.trials: the eleven trials of A20 with their settings" cmp -s "$Q/want" "$Q/nagle"
t "nagle.trials: a trial that T1 has too is the same line there" eval '[ "$(grep -cxFf configs/throughput/t1.trials "$Q/nagle")" = 7 ]'

# ---- rounds (A23): 25 trials x 20 runs x 40 s = 20000 s; 2 hosts x 5.556 h x $0.714 = $7.93; the search only, so no ladder is needed ----
cp "$Q/no-ladder" "$R/configs/throughput/ladder"
for wl in echo64r echo4kr; do
  rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=rounds WORKLOADS=$wl bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
  t "plan rounds $wl: 25 trials, 20 runs, 40 s a run, 2 hosts, \$10, no deviation, no ladder, and it fits the deadline" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ] && [ ! -s "$Q/aws.log" ] &&
    grep -q "^PLAN .* type=c7i.4xlarge hosts=2 .* cap=\$10 total .* runs/cell=20\$" "$Q/out" &&
    grep -q "trials_file=configs/throughput/rounds.trials trials=25 workloads=\"$wl\" reps=20 phases=1 est_s_per_host=20000 est_cost_usd=7.93 .* max_run_min=378\$" "$Q/out"'
done
cp "$Q/ladder" "$R/configs/throughput/ladder"
run plan ROUND=tput TPUT_STAGE=rounds WORKLOADS="echo64r echo4kr"
t "plan rounds: both workloads in one launch are refused" refused
run plan ROUND=tput TPUT_STAGE=rounds WORKLOADS=echo64r BUDGET_USD=10.01
t "plan rounds: more than 10 dollars are refused" eval 'refused && grep -q "above the registered 10" "$Q/err"'
# ---- floor (docs/floor-profile.md): 10 trials x 20 runs x 40 s + 4800 s of counts and profiles = 12800 s; 2 hosts x 3.556 h x $0.714 = $5.08; 8*54/(0.714*2) = 302 min ----
cp "$Q/no-ladder" "$R/configs/throughput/ladder"
rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=floor WORKLOADS=echo64r bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan floor: 10 trials, 20 runs, 80 minutes of counts and profiles, 2 hosts, \$8, no deviation, no ladder, and it fits the deadline" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ] && [ ! -s "$Q/aws.log" ] &&
  grep -q "^PLAN run_id=art2-rtput-.* type=c7i.4xlarge hosts=2 .* cap=\$8 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/throughput/floor.trials trials=10 workloads=\"echo64r\" reps=20 phases=1 est_s_per_host=12800 est_cost_usd=5.08 .* max_run_min=302\$" "$Q/out"'
cp "$Q/ladder" "$R/configs/throughput/ladder"
for wl in echo4kr "echo64r echo4kr"; do
  run plan ROUND=tput TPUT_STAGE=floor WORKLOADS="$wl"
  t "plan floor: '$wl' is refused" eval 'refused && grep -q "is not echo64r, the one workload of floor" "$Q/err"'
done
run plan ROUND=tput TPUT_STAGE=floor WORKLOADS=echo64r BUDGET_USD=8.01
t "plan floor: more than 8 dollars are refused" eval 'refused && grep -q "above the registered 8" "$Q/err"'
# ---- options (A26): 16 trials x 20 runs x 95 s = 30400 s; 2 hosts x 8.444 h x $0.714 = $12.06; 14*54/(0.714*2) = 529 min ----
for s in 0 1 2; do
  run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r SEED=$s
  t "plan options: SEED=$s, which an earlier host had, is refused" eval 'refused && grep -q "SEED=$s gives a host an order" "$Q/err"'
done
run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r SEED=3
t "plan options: SEED=3 is taken" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ]'
run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r
t "plan options: 16 trials, 20 runs, 95 s a run, 2 hosts, \$14, no deviation, and it fits the deadline" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ] && [ ! -s "$Q/aws.log" ] &&
  grep -q "^PLAN run_id=art2-rtput-.* type=c7i.4xlarge hosts=2 .* cap=\$14 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/throughput/options.trials trials=16 workloads=\"echo64r\" reps=20 phases=1 est_s_per_host=30400 est_cost_usd=12.06 .* max_run_min=529\$" "$Q/out"'
for wl in echo4kr "echo64r echo4kr" ''; do
  run plan ROUND=tput TPUT_STAGE=options WORKLOADS="$wl"
  t "plan options: WORKLOADS='$wl' is refused" eval 'refused && grep -q "is not echo64r, the one workload of the stage options" "$Q/err"'
done
for b in 14.01 15; do
  run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r BUDGET_USD=$b
  t "plan options: BUDGET_USD=$b is refused" eval 'refused && grep -q "BUDGET_USD=$b is above the registered 14\$" "$Q/err"'
done
run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r HOSTS=3
t "plan options: a third host is refused" eval 'refused && grep -q "HOSTS=3 is not the registered 2" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r RUNS=10
t "plan options: RUNS=10 is named a deviation from 20" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round tput: RUNS=10 (registered: 20)" "$Q/err"'
opt_plan() { rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
cp "$Q/no-ladder" "$R/configs/throughput/ladder"; opt_plan
t "plan options: refused without a ladder line" eval 'refused && grep -q "ladder" "$Q/err"'
cp "$Q/ladder" "$R/configs/throughput/ladder"
sed -i.bak '/^smol-buffered|/s#target/release/#target/release-before/#' "$R/configs/throughput/options.trials"; opt_plan
t "plan options: a trial with a binary that the host does not build is refused" eval 'refused && grep -q "binary not built on the host, smol-buffered: target/release-before/" "$Q/err"'
mv "$R/configs/throughput/options.trials.bak" "$R/configs/throughput/options.trials"
# ---- joined (A28): 8 trials x 20 runs x 28 s = 4480 s; 2 hosts x 1.244 h x $0.714 = $1.78; 4*54/(0.714*2) = 151 min ----
jp() { run plan ROUND=tput TPUT_STAGE=joined WORKLOADS=echo64r "$@"; }
jp
t "plan joined: 8 trials, 20 runs, 28 s a run, 2 hosts, \$4, no deviation, and it fits the deadline" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ] && [ ! -s "$Q/aws.log" ] &&
  grep -q "^PLAN run_id=art2-rtput-.* type=c7i.4xlarge hosts=2 .* cap=\$4 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/throughput/joined.trials trials=8 workloads=\"echo64r\" reps=20 phases=1 est_s_per_host=4480 est_cost_usd=1.78 .* max_run_min=151\$" "$Q/out"'
for s in 0 1 2; do
  jp SEED=$s; t "plan joined: SEED=$s, which an earlier host had, is refused" eval 'refused && grep -q "SEED=$s gives a host an order" "$Q/err"'
done
jp SEED=3; t "plan joined: SEED=3 is the registered one" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ]'
jp SEED=5; t "plan joined: another seed is named a deviation" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round tput: SEED=5 (registered: 3)" "$Q/err"'
for wl in echo4kr "echo64r echo4kr" ''; do
  jp WORKLOADS="$wl"; t "plan joined: WORKLOADS='$wl' is refused" eval 'refused && grep -q "is not echo64r, the one workload of the stage joined" "$Q/err"'
done
# nobody watches this launch, so another number is refused at once and no page line allows it: less money or time cuts the hosts off
for c in RUNS=10 RUNS=21 HOSTS=1 HOSTS=3 BUDGET_USD=3.99 BUDGET_USD=4.01 BUDGET_USD=14 MAX_RUN_MIN=60 MAX_RUN_MIN=150 MAX_RUN_MIN=152 HOURLY_USD=0.8; do
  jp "$c"; t "plan joined: $c is refused" eval 'refused && grep -q "^REFUSED: ROUND=tput: $c is not the registered " "$Q/err"'
done
jp MAX_RUN_MIN=151; t "plan joined: the minutes of the budget may be named" eval '[ $rc = 0 ] && [ ! -s "$Q/err" ]'
[ ! -f "$R/configs/throughput/joined.trials" ] || sed -i.bak '/^smol-buffered|/s#target/release/#target/release-before/#' "$R/configs/throughput/joined.trials"
rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=joined WORKLOADS=echo64r bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan joined: a trial with a binary that the host does not build is refused" eval 'refused && grep -q "binary not built on the host, smol-buffered: target/release-before/" "$Q/err"'
[ ! -f "$R/configs/throughput/joined.trials.bak" ] || mv "$R/configs/throughput/joined.trials.bak" "$R/configs/throughput/joined.trials"
t "joined.trials: the two pairs of twins and every rival, each with the server and settings of A26" eval '[ "$(grep -Ev "^(#|\$)" configs/throughput/joined.trials | cut -d"|" -f1 | tr "\n" " ")" = \
    "rt2-buffered rt2-buffered-twin smol-buffered smol-buffered-twin tokio-joined glommio-buffered monoio-buffered compio-buffered " ] &&
  [ "$(grep -Ev "^(#|\$)" configs/throughput/joined.trials | sed "s/^\([a-z0-9-]*\)-twin|/\1|/" | sort -u)" = "$(grep -E "^[a-z0-9]*-(buffered|joined)[|]" configs/throughput/options.trials | sort)" ]'
grep -Ev '^(#|$)' configs/throughput/rounds.trials > "$Q/rounds" || true
# trial, runtime, settings; the names are also those of the pairs in scripts/tput_verdict.py
cat > "$Q/want" <<'N'
tokio-base tokio ARL_KNOBS={"flavor":"multi_thread"}
tokio-twin tokio ARL_KNOBS={"flavor":"multi_thread"}
tokio-ct tokio ARL_KNOBS={"flavor":"current_thread"}
tokio-workers4 tokio ARL_KNOBS={"flavor":"multi_thread","worker_threads":4}
tokio-ei255 tokio ARL_KNOBS={"flavor":"multi_thread","event_interval":255}
smol-base smol
smol-twin smol
smol-threads4 smol SMOL_THREADS=4
monoio-base monoio ARL_KNOBS={}
monoio-twin monoio ARL_KNOBS={}
monoio-legacy monoio ARL_KNOBS={"driver":"legacy"}
monoio-sqpoll monoio ARL_KNOBS={"sqpoll_idle_ms":0}
glommio-base glommio ARL_KNOBS={}
glommio-twin glommio ARL_KNOBS={}
glommio-preempt1ms glommio ARL_KNOBS={"preempt_timer_us":1000}
compio-base compio ARL_KNOBS={}
compio-twin compio ARL_KNOBS={}
compio-ei1 compio ARL_KNOBS={"event_interval":1}
glommio-spin10 glommio ARL_KNOBS={"spin_before_park_us":10}
tokio-gqi127 tokio ARL_KNOBS={"flavor":"multi_thread","global_queue_interval":127}
monoio-defer monoio ARL_KNOBS={"defer_taskrun":true}
glommio-spin32 glommio ARL_KNOBS={"spin_before_park_us":32}
compio-ei512 compio ARL_KNOBS={"event_interval":512}
monoio-entries4096 monoio ARL_KNOBS={"entries":4096}
compio-ei153 compio ARL_KNOBS={"event_interval":153}
N
t "rounds.trials: the 25 trials of A23 with their settings" eval 'awk -F"|" "{print \$1, \$3 (\$4==\"\" ? \"\" : \" \" \$4)}" "$Q/rounds" | cmp -s "$Q/want" - && ! grep -qv "|target/release/async-runtime-latency|" "$Q/rounds"'
t "rounds.trials: the bases and twins are the lines of T1" eval '[ "$(grep -cxFf configs/throughput/t1.trials "$Q/rounds")" = 10 ]'

# ---- refusals: another instance type, another workload, another stage, unregistered words ----
run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r INSTANCE_TYPE=c7i.2xlarge
t "plan tput: another instance type is refused" eval 'refused && grep -q "INSTANCE_TYPE=c7i.2xlarge is not the registered c7i.4xlarge" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r INSTANCE_TYPE=c7i.8xlarge HOURLY_USD=0.714
t "plan tput: another instance type with the registered rate is still refused" eval 'refused && grep -q "c7i.4xlarge" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r HOURLY_USD=0.357
t "plan tput: the rate of the smaller type is refused" eval 'refused && grep -q "HOURLY_USD=0.357 is below the registered 0.714" "$Q/err"'
for wl in echo64 spawn 'echo64r echo4kr' feed64 ''; do
  run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS="$wl"
  t "plan tput: WORKLOADS='$wl' is refused" refused
done
run plan ROUND=tput TPUT_STAGE=t0
t "plan tput: missing WORKLOADS is refused" refused
for st in t2 T0 t0a full mst ''; do
  run plan ROUND=tput TPUT_STAGE="$st" WORKLOADS=echo64r
  t "plan tput: TPUT_STAGE='$st' is refused" refused
done
run plan ROUND=tput WORKLOADS=echo64r
t "plan tput: missing TPUT_STAGE is refused" refused

# HOSTS and the budget are not deviations here: no line on the registration page may start a third host or lift the cap of the stage (A14, point 8)
for h in 1 3 4; do
  run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r HOSTS=$h
  t "plan tput: HOSTS=$h is refused" eval 'refused && grep -q "HOSTS=$h is not the registered 2" "$Q/err"'
done
for c in t0:1.51:1.50 t0:10:1.50 t0:50:1.50 t1:10.01:10 t1:11:10 t1:20:10 t1:50:10; do
  IFS=: read -r st b m <<< "$c"; run plan ROUND=tput TPUT_STAGE=$st WORKLOADS=echo64r BUDGET_USD=$b
  t "plan $st: BUDGET_USD=$b is refused" eval 'refused && grep -q "BUDGET_USD=$b is above the registered $m\$" "$Q/err"'
done
run plan ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r HOSTS=2 BUDGET_USD=1.50
t "plan tput: HOSTS=2 and BUDGET_USD=1.50, typed out, are taken" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && grep -q "^PLAN .* hosts=2 .* cap=\$1.50 total" "$Q/out"'
# MAX_RUN_MIN may shorten the deadline and not stretch it: 56 min is what $1.50 pays for on two hosts, 41 min what $0.55 pays for on one
deadline() { run plan ROUND=tput TPUT_STAGE=$1 WORKLOADS="$2" MAX_RUN_MIN=$3; }
for wl in echo64r echo4kr; do
  deadline t0 $wl 54
  t "plan t0 $wl: MAX_RUN_MIN=54 is taken, and the estimate fits it" eval '[ $rc = 0 ] && grep -q "^ESTIMATE .* max_run_min=54\$" "$Q/out" && [ ! -s "$Q/err" ]'
done
deadline t0 echo64r 57
t "plan t0: MAX_RUN_MIN=57 is over the budget" eval 'refused && grep -q "bad MAX_RUN_MIN: 57 (10 to 56," "$Q/err"'
deadline cal "echo64r echo4kr" 40
t "plan cal: MAX_RUN_MIN=40 is taken, and the estimate fits it" eval '[ $rc = 0 ] && grep -q "^ESTIMATE .* max_run_min=40\$" "$Q/out" && [ ! -s "$Q/err" ]'
deadline cal "echo64r echo4kr" 42
t "plan cal: MAX_RUN_MIN=42 is over the budget" eval 'refused && grep -q "bad MAX_RUN_MIN: 42 (10 to 41," "$Q/err"'

# ---- cal (A14, point 6): one host, one run of each T0 trial, both workloads in one launch, at most $0.55 ----
# 11 trials x 2 workloads x 1 run x 40 s = 880 s; 1 host x 0.244 h x $0.714 = $0.17; cap 0.55*54/0.714 = 41 min
BOTH="echo64r echo4kr"
run plan ROUND=tput TPUT_STAGE=cal WORKLOADS="$BOTH"
t "plan cal: 1 host, 1 run, t0.trials, both workloads, \$0.55" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && [ ! -s "$Q/aws.log" ] &&
  grep -q "^PLAN .* type=c7i.4xlarge hosts=1 .* cap=\$0.55 total max_hours=0 runs/cell=1\$" "$Q/out" &&
  grep -q "trials_file=configs/throughput/t0.trials trials=11 workloads=\"$BOTH\" reps=1 phases=1 est_s_per_host=880 est_cost_usd=0.17 .* max_run_min=41\$" "$Q/out"'
for wl in echo64r echo4kr "echo4kr echo64r" "echo64r echo4kr echo64r" ''; do
  run plan ROUND=tput TPUT_STAGE=cal WORKLOADS="$wl"
  t "plan cal: WORKLOADS='$wl' is refused" refused
done
run plan ROUND=tput TPUT_STAGE=cal WORKLOADS="$BOTH" HOSTS=2
t "plan cal: HOSTS=2 is refused" eval 'refused && grep -q "HOSTS=2 is not the registered 1" "$Q/err"'
for b in 0.56 1 10; do
  run plan ROUND=tput TPUT_STAGE=cal WORKLOADS="$BOTH" BUDGET_USD=$b
  t "plan cal: BUDGET_USD=$b is refused" eval 'refused && grep -q "BUDGET_USD=$b is above the registered 0.55\$" "$Q/err"'
done
run plan ROUND=tput TPUT_STAGE=cal WORKLOADS="$BOTH" RUNS=5
t "plan cal: RUNS=5 is named a deviation from 1" eval 'grep -qxF "DEVIATION from the registration, round tput: RUNS=5 (registered: 1)" "$Q/err"'

# RUNS=20 for t1 is a deviation (registered 10), as the script already does for other registered numbers
rc=0; env ROUND=tput TPUT_STAGE=t1 WORKLOADS=echo64r RUNS=20 bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan t1: RUNS=20 is named a deviation from 10" eval '[ $rc = 0 ] && grep -qxF "DEVIATION from the registration, round tput: RUNS=20 (registered: 10)" "$Q/err"'
# A17: 20 runs take 29240 s, which the $10 of 10 runs does not cover, so the budget is $20, and no more than that
t "plan t1: 20 runs get a budget of 20 and fit" eval '! grep -q "BUDGET_USD" "$Q/err" && grep -q "^PLAN .* cap=\$20 total .* runs/cell=20\$" "$Q/out" && grep -q "est_s_per_host=29240 " "$Q/out"'
rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=t1 WORKLOADS=echo64r RUNS=20 BUDGET_USD=20.01 bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan t1: 20 runs with more than 20 dollars are refused" eval 'refused && grep -q "above the registered 20" "$Q/err"'
rc=0; : > "$Q/aws.log"; env ROUND=tput TPUT_STAGE=t1 WORKLOADS=echo64r RUNS=19 BUDGET_USD=11 bash "$R/scripts/round2_launch.sh" plan > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "plan t1: only 20 runs lift the budget" eval 'refused && grep -q "above the registered 10" "$Q/err"'

# ---- trials files: t0/t1 names, no rt2, no uring-base; host table knows tput ----
t "t0.trials: base and twin of the five runtimes, plus null" eval '
  grep -q "^tokio-base|" configs/throughput/t0.trials && grep -q "^tokio-twin|" configs/throughput/t0.trials &&
  grep -q "^smol-base|" configs/throughput/t0.trials && grep -q "^smol-twin|" configs/throughput/t0.trials &&
  grep -q "^monoio-base|" configs/throughput/t0.trials && grep -q "^monoio-twin|" configs/throughput/t0.trials &&
  grep -q "^glommio-base|" configs/throughput/t0.trials && grep -q "^glommio-twin|" configs/throughput/t0.trials &&
  grep -q "^compio-base|" configs/throughput/t0.trials && grep -q "^compio-twin|" configs/throughput/t0.trials &&
  grep -q "^null|" configs/throughput/t0.trials'
t "t0.trials: no rt2, no uring-base, no final, no mini-knob" eval '
  [ -f configs/throughput/t0.trials ] && ! grep -Eq "^(rt2|uring-base|tokio-final|mini-knob)" configs/throughput/t0.trials'
t "t1.trials: t0 trials plus the comparison finals and mini-knob" eval '
  grep -q "^tokio-base|" configs/throughput/t1.trials && grep -q "^tokio-final|" configs/throughput/t1.trials &&
  grep -q "^smol-final|" configs/throughput/t1.trials && grep -q "^monoio-final|" configs/throughput/t1.trials &&
  grep -q "^glommio-final|" configs/throughput/t1.trials && grep -q "^compio-final|" configs/throughput/t1.trials &&
  grep -q "^mini-knob|" configs/throughput/t1.trials && grep -q "^null|" configs/throughput/t1.trials'
t "t1.trials: no rt2, no uring-base" eval '[ -f configs/throughput/t1.trials ] && ! grep -Eq "^(rt2|uring-base)" configs/throughput/t1.trials'
# The throughput servers take their settings from ARL_KNOBS only; an ARL_SMOL_* variable would be read by nobody and the final would run as a base
t "trials: every setting is one ARL_KNOBS map" eval '
  ! awk -F"|" '\''$1=="" || /^#/ {next} $4!="" && $4!~/^ARL_KNOBS=[{][^;]*[}]$/ {bad=1} END{exit !bad}'\'' configs/throughput/t0.trials configs/throughput/t1.trials'
t "t1.trials: smol-final is pin_core 3 and nodelay off, as the comparison final" grep -qxF 'smol-final|target/release/async-runtime-latency|smol|ARL_KNOBS={"pin_core":3,"nodelay":false}' configs/throughput/t1.trials
t "one binary for every trial" eval '
  [ "$(awk -F"|" '\''$1=="" || /^#/ {next} {print $2}'\'' configs/throughput/t0.trials | sort -u)" = "target/release/async-runtime-latency" ] &&
  [ "$(awk -F"|" '\''$1=="" || /^#/ {next} {print $2}'\'' configs/throughput/t1.trials | sort -u)" = "target/release/async-runtime-latency" ]'
t "host floor: the scripts that are called by their path can be run" eval '[ -x scripts/floor_run.sh ] && [ -x scripts/perf_profile.sh ]'
t "host floor: it builds with its own script" grep -q '= tput:floor \]; then scripts/floor_run.sh build$' scripts/round2_user_data.sh
t "host table: ROUND=tput is wired like cmp" grep -q 'tput)' scripts/round2_user_data.sh
t "host: mini-knob feature, server CPU 3, pick_cpus, ARL_TPUT_MODE, ladder" eval '
  grep -q "mini-knob" scripts/round2_user_data.sh && grep -q "scripts/round2_tput_run.sh" scripts/round2_user_data.sh &&
  grep -q "ARL_TPUT_SERVER_CPU=3" scripts/round2_tput_run.sh && grep -q "round2_pick_cpus.sh" scripts/round2_tput_run.sh &&
  grep -q "ARL_TPUT_MODE" scripts/round2_tput_run.sh && grep -q "configs/throughput/ladder" scripts/round2_tput_run.sh'
t "host script leaves room for the launcher's header under EC2's 16384 bytes of user data" eval '[ "$(wc -c < scripts/round2_user_data.sh)" -le 15872 ]'

# ---- host: round2_tput_run.sh itself, with a fake binary: order of the runs, failed runs, the file the scorer reads ----
H=$Q/host; mkdir -p "$H/scripts" "$H/configs/throughput" "$H/bin"
cp scripts/round2_tput_run.sh scripts/round2_pick_cpus.sh "$H/scripts/"
# a c7i.4xlarge: 16 CPUs on 8 cores, siblings n and n+8. sys8 is the c7i.2xlarge of the other rounds
sysfs() { local c; for ((c=0; c<$2; c++)); do mkdir -p "$1/cpu$c/topology"; echo "$((c%($2/2))),$((c%($2/2)+$2/2))" > "$1/cpu$c/topology/thread_siblings_list"; done; }
sysfs "$H/sys" 16; sysfs "$H/sys8" 8; export SYSFS_CPU=$H/sys
t "c7i.4xlarge: one thread of each core but the housekeeping one" eval '[ "$(scripts/round2_pick_cpus.sh | grep ^PIN)" = PIN=1,2,3,4,5,6,7 ]'
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$H/bin/taskset"
printf '#!/bin/sh\ncat > /dev/null\necho "$ARL_TRIAL" >> calls; echo "$ARL_TRIAL ${ARL_KNOBS-none}" >> knobs\n[ "$ARL_TRIAL" != b ] || [ "$(grep -c "^b$" calls)" != 2 ] || exit 1\necho "{\\"trial\\":\\"$ARL_TRIAL\\",\\"cpus\\":\\"$ARL_TPUT_GEN_CPUS\\"}"\n' > "$H/bin/fake"
printf '#!/bin/sh\nshift 4\nexec "$@"\n' > "$H/bin/timeout"   # macOS has none
chmod +x "$H/bin/taskset" "$H/bin/fake" "$H/bin/timeout"
printf '# trials\na|fake|tokio|ARL_KNOBS={"x":1}\nb|fake|smol|\nc|fake|null|\n' > "$H/configs/throughput/t0.trials"
rc=0; ( cd "$H" && PATH="$H/bin:$PATH" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=t0 WORKLOADS=echo64r RUNS=4 SEED=1 \
  TRIALS_FILE=configs/throughput/t0.trials bash scripts/round2_tput_run.sh ) > "$Q/out" 2> "$Q/err" || rc=$?
t "host: 4 repeats of 3 trials are 12 runs" eval '[ $rc = 0 ] && [ "$(wc -l < "$H/calls")" -eq 12 ]'
t "host: ARL_KNOBS of a trial is in the environment of its own runs only" eval '[ "$(sort "$H/knobs" | uniq -c | awk "{\$1=\$1; print}")" = "4 a {\"x\":1}
4 b none
4 c none" ]'
t "host: every repeat runs each trial once before any trial runs again" eval '
  [ "$(awk "{b=int((NR-1)/3); if (seen[b,\$1]++) bad=1} END{print bad+0}" "$H/calls")" = 0 ]'
t "host: the order file is what ran" eval 'cut -d"|" -f1 "$H/results/throughput/order-tput-seed1.txt" | cmp -s - "$H/calls"'
t "host: a failed run is named in status.txt and left out of host-0.jsonl" eval '
  [ "$(grep -c "^FAILED b/echo64r/rep" "$H/results/throughput/status.txt")" = 1 ] && [ "$(wc -l < "$H/results/throughput/host-0.jsonl")" -eq 11 ]'

# ---- host: the time limit of a run, and output that is not one line of JSON ----
# macOS has no timeout: this fake logs its arguments and gives the code in $H/late for trial a, else it runs the command
cat > "$H/bin/timeout" <<'F'
#!/bin/sh
echo "$*" >> limits
echo "$ARL_TPUT_MODE ${ARL_TPUT_LADDER:-none} ${ARL_TPUT_BURST-none}" >> stage
[ "$ARL_TRIAL" != a ] || [ ! -s late ] || exit "$(cat late)"
[ "$1 $2 $3" = "--foreground -k 5" ] || exit 99
shift 4; exec "$@"
F
chmod +x "$H/bin/timeout"
printf 'echo64r|1000,2000,3000,4000\n' > "$H/configs/throughput/ladder"; cp "$H/configs/throughput/t0.trials" "$H/configs/throughput/t1.trials"; cp "$H/configs/throughput/t0.trials" "$H/configs/throughput/nagle.trials"; cp "$H/configs/throughput/t0.trials" "$H/configs/throughput/rounds.trials"; cp "$H/configs/throughput/t0.trials" "$H/configs/throughput/options.trials"
cat > "$H/bin/fake" <<'F'
#!/bin/sh
case "$ARL_TRIAL:$(cat say 2>/dev/null)" in b:empty) ;; b:text) echo "no json" ;; b:two) echo '{"x":1}'; echo '{"x":2}' ;; b:cut) printf '{"x":' ;; b:number) echo 7 ;; *) echo '{"x":1}' ;; esac
F
host() { rm -rf "$H/results" "$H/limits" "$H/stage" "$H/late" "$H/say"; [ -z "$2" ] || echo "$2" > "$H/$3"
  rc=0; ( cd "$H" && PATH="$H/bin:$PATH" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=$1 WORKLOADS=echo64r RUNS=1 SEED=1 \
    TRIALS_FILE=configs/throughput/$1.trials bash scripts/round2_tput_run.sh ) > "$Q/out" 2> "$Q/err" || rc=$?; S=$H/results/throughput/status.txt; J=$H/results/throughput/host-0.jsonl; }
for c in t0:90 t1:180 nagle:180 rounds:90 options:180; do
  host ${c%:*} "" ""
  t "host ${c%:*}: every run has a limit of ${c#*:} s" eval '[ $rc = 0 ] && [ "$(grep -c "^--foreground -k 5 ${c#*:} taskset -c 3,1,2,4,5,6,7 fake " "$H/limits")" = 3 ] && [ "$(wc -l < "$J")" -eq 3 ] && [ ! -e "$S" ]'
  case $c in t0*|rounds*) want="mst none none" ;; t1*) want="full 1000,2000,3000,4000 none" ;; *) want="full 1000,2000,3000,4000 2000" ;; esac
  t "host ${c%:*}: mode, ladder and common burst are '$want'" eval '[ "$(sort -u "$H/stage")" = "$want" ]'
  line='{"x":1}'; [ $c != options:180 ] || line='{"x": 1, "rep": 1}'
  t "host ${c%:*}: a record goes into the host file as the binary printed it (options adds the round, main also the commit)" eval '[ "$(sort -u "$J")" = "$line" ]'
done
# floor: the runs of t0, and then its own script gets the host file, a folder beside it and the generator's CPUs
cp "$H/configs/throughput/t0.trials" "$H/configs/throughput/floor.trials"
floor_says() { printf '#!/bin/sh\necho "$* gen=$GEN_CPUS after $(wc -l < "$2" | tr -d " ") runs" > floor-said\nexit %s\n' "$1" > "$H/scripts/floor_run.sh"; chmod +x "$H/scripts/floor_run.sh"; rm -f "$H/floor-said"; }
floor_says 0; host t0 "" ""
t "host t0: no profiles" eval '[ $rc = 0 ] && [ ! -e "$H/floor-said" ]'
floor_says 0; host floor "" ""
t "host floor: the search only, 90 s a run, then the profiles" eval '[ $rc = 0 ] && [ "$(sort -u "$H/stage")" = "mst none none" ] && [ "$(grep -c "^--foreground -k 5 90 " "$H/limits")" = 3 ] &&
  [ "$(cat "$H/floor-said")" = "profile results/throughput/host-0.jsonl results/throughput/floor gen=1,2,4,5,6,7 after 3 runs" ]'
floor_says 7; host floor "" ""
t "host floor: profiles that fail give the host their status, and the runs stay" eval '[ $rc = 7 ] && [ "$(wc -l < "$J")" -eq 3 ]'
cp "$H/configs/throughput/t0.trials" "$Q/t0.keep"
printf 'a|fake|tokio|bad-name=1\nc|fake|null|\n' > "$H/configs/throughput/t0.trials"; host t0 "" ""
t "host: a run whose settings cannot be exported does not start and is a failed run" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "FAILED a/echo64r/rep1" ] && [ "$(wc -l < "$J")" -eq 1 ] && [ "$(wc -l < "$H/limits")" -eq 1 ]'
printf 'a|fake|tokio|bad-name=1\n' > "$H/configs/throughput/t0.trials"; host t0 "" ""
t "host: when every run failed the host fails too" eval '[ $rc = 1 ] && [ ! -s "$J" ] && grep -q "every run failed" "$Q/err"'
cp "$Q/t0.keep" "$H/configs/throughput/t0.trials"
printf '#!/bin/sh\ncat > /dev/null; echo "$1 $2 $(wc -c < "$1/rep$2.json" | tr -d " ")" >> hooks; exit 1\n' > "$H/bin/hook"; chmod +x "$H/bin/hook"
rm -f "$H/hooks"; export TRIAL_HOOK=$H/bin/hook; host t0 "" ""; unset TRIAL_HOOK
t "host: each run is handed to the upload hook when its record is there, and a failed upload stops nothing" eval '[ $rc = 0 ] && [ "$(wc -l < "$J")" -eq 3 ] &&
  [ "$(sort "$H/hooks" | tr "\n" ";")" = "results/throughput/a/echo64r 1 8;results/throughput/b/echo64r 1 8;results/throughput/c/echo64r 1 8;" ]'
host t0 124 late
t "host: a run over the limit is named with the reason, and the loop goes on" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "FAILED a/echo64r/rep1 (stopped after 90s)" ] && [ "$(wc -l < "$J")" -eq 2 ]'
host t1 137 late
t "host: a killed run is named with the reason" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "FAILED a/echo64r/rep1 (killed: over 180s, or out of memory)" ] && [ "$(wc -l < "$J")" -eq 2 ]'
for o in empty text two cut number; do
  host t0 $o say
  t "host: exit 0 with output that is not one line of JSON is a failed run: $o" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "FAILED b/echo64r/rep1 (not one line of json)" ] && [ "$(sort -u "$J")" = "{\"x\":1}" ] && [ "$(wc -l < "$J")" -eq 2 ]'
done
rc=0; ( cd "$H" && rm -rf results limits && SYSFS_CPU=$H/sys8 PATH="$H/bin:$PATH" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=t0 WORKLOADS=echo64r RUNS=1 SEED=1 \
  TRIALS_FILE=configs/throughput/t0.trials bash scripts/round2_tput_run.sh ) > "$Q/out" 2> "$Q/err" || rc=$?
t "host: another number of generator CPUs than six is refused before any run" eval '[ $rc = 64 ] && grep -q "need six generator CPUs beside server CPU 3, PIN=1,2,3" "$Q/err" && [ ! -e "$H/limits" ]'

# ---- host, cal: both workloads into one host file, then the knob tests, whose result does not decide the host's status ----
cat > "$H/bin/fake" <<'F'
#!/bin/sh
echo "{\"trial\":\"$ARL_TRIAL\",\"workload\":\"$2\"}"
F
cat > "$H/bin/timeout" <<'F'
#!/bin/sh
echo "$*" >> limits
[ "$1" != --foreground ] || shift
shift 3; exec "$@"
F
cat > "$H/bin/cargo" <<'F'
#!/bin/sh
echo "cargo $* after $(wc -l < results/throughput/host-0.jsonl | tr -d ' ') runs"; echo "test x ... FAILED" >&2; exit "$(cat cargo-exit)"
F
chmod +x "$H/bin/cargo"
cal() { rm -rf "$H/results" "$H/limits"; echo "$1" > "$H/cargo-exit"; rc=0; ( cd "$H" && PATH="$H/bin:$PATH" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=$2 WORKLOADS=$3 RUNS=1 SEED=1 \
  TRIALS_FILE=configs/throughput/t0.trials bash scripts/round2_tput_run.sh ) > "$Q/out" 2> "$Q/err" || rc=$?; W=$H/results/throughput/w2_knobs.txt; J=$H/results/throughput/host-0.jsonl; }
for x in 0 101; do
  cal $x cal "$BOTH"
  t "host cal: every trial on both workloads is in the one host file" eval '[ $rc = 0 ] && [ "$(wc -l < "$J")" -eq 6 ] && [ "$(sort -u "$J" | wc -l)" -eq 6 ] &&
    [ "$(grep -c "\"workload\":\"echo4kr\"" "$J")" = 3 ] && [ "$(grep -c "^--foreground -k 5 90 " "$H/limits")" = 6 ]'
  t "host cal: the knob tests run last, their output and exit status $x are kept, and the host still ends with 0" eval '[ $rc = 0 ] &&
    grep -qx "cargo test --release --locked --test w2_knobs after 6 runs" "$W" && grep -q "FAILED" "$W" && [ "$(tail -1 "$W")" = "exit=$x" ] &&
    [ "$(tail -1 "$H/limits")" = "-k 5 480 cargo test --release --locked --test w2_knobs" ]'
done
cal 0 t0 echo64r
t "host t0: no knob tests" eval '[ $rc = 0 ] && [ ! -e "$W" ] && [ "$(wc -l < "$J")" -eq 3 ]'
for c in "t0:$BOTH" "t1:$BOTH" cal:echo64r cal:echo4kr options:echo4kr "options:$BOTH"; do
  cal 0 "${c%%:*}" "${c#*:}"
  t "host: stage ${c%%:*} with WORKLOADS='${c#*:}' is refused" eval '[ $rc = 64 ] && [ ! -e "$H/limits" ] && grep -q "is not what TPUT_STAGE=${c%%:*} takes" "$Q/err"'
done

# ---- host, joined: five fixed steps a run, each a program of its own, in one line {"rep": n, "steps": [the lines of the program]} ----
printf 'rt2-buffered|fake|rt2-buffered|\nrt2-buffered-twin|fake|rt2-buffered|\nsmol-buffered|fake|smol-buffered|\nsmol-buffered-twin|fake|smol-buffered|\ncompio-buffered|fake|compio-buffered|ARL_KNOBS={"x":1}\n' > "$H/configs/throughput/joined.trials"
cat > "$H/bin/timeout" <<'F'
#!/bin/sh
echo "$*" >> limits
[ "$1 $2 $3" = "--foreground -k 5" ] || exit 99
shift 4; exec "$@"
F
# say holds lines `trial rate nth what`: what the program does at the nth run of that trial at that rate
cat > "$H/bin/fake" <<'F'
#!/bin/sh
r=$ARL_TPUT_RATE; echo "$ARL_TRIAL $r $ARL_TPUT_MODE $ARL_TPUT_SECS ${ARL_TPUT_LADDER-none} ${ARL_TPUT_BURST-none}" >> steps
n=$(grep -c "^$ARL_TRIAL $r " steps); lag=900 valid=true lost=0
case "$(sed -n "s/^$ARL_TRIAL $r $n //p" say 2>/dev/null)" in
  late) lag=50001 valid=false ;; lag) lag=50001 ;; invalid) valid=false ;; limit) lag=50000 ;; behind) lag=null lost=9 ;; text) echo "no json"; exit ;; two) echo '{"valid":true}' ;; bare) echo '{}'; exit ;;
  exit*) echo "why it failed" >&2; exit "$(sed -n "s/^$ARL_TRIAL $r $n exit//p" say)" ;; esac
echo "{\"kind\":\"tput-fixed\",\"trial\":\"$ARL_TRIAL\",\"knobs\":\"$(echo "${ARL_KNOBS-none}" | tr -d '"')\",\"offered\":$r,\"lost\":$lost,\"p99\":18446744073709551615,\"lag_p99\":$lag,\"valid\":$valid}"
F
printf '#!/bin/sh\ncat > /dev/null; echo "$1 $2 $(wc -l < "$1/rep$2.json" | tr -d " ") lines, $(wc -l < steps | tr -d " ") steps" >> hooks; exit 1\n' > "$H/bin/hook"; chmod +x "$H/bin/hook"
joined() { rm -rf "$H/results" "$H/limits" "$H/steps" "$H/hooks" "$H/say"; [ -z "${1:-}" ] || printf '%b' "$1" > "$H/say"
  rc=0; ( cd "$H" && PATH="$H/bin:$PATH" TRIAL_HOOK="$H/bin/hook" ROUND_DIR=throughput HOST_INDEX=0 TPUT_STAGE=joined WORKLOADS=echo64r RUNS=${ROUNDS:-2} SEED=3 \
    TRIALS_FILE=configs/throughput/joined.trials bash scripts/round2_tput_run.sh ) > "$Q/out" 2> "$Q/err" || rc=$?; S=$H/results/throughput/status.txt; J=$H/results/throughput/host-0.jsonl; }
# "<round> <trial> <rates of its steps> <only rep and steps>" for each line of the host file, sorted
lines() { python3 -c '
import json, sys
for l in sorted((r["rep"], r["steps"][0]["trial"], " ".join(str(s["offered"]) for s in r["steps"]), sorted(r) == ["rep", "steps"]) for r in map(json.loads, open(sys.argv[1]))): print(*l)' "$J"; }
FIVE="350000 500000 650000 800000 950000"
joined
t "host joined: a run is five steps of 4 s at the five rates, each with a program and a limit of 30 s of its own, without ladder or burst" eval '[ $rc = 0 ] && [ ! -e "$S" ] &&
  [ "$(grep -c "^--foreground -k 5 30 taskset -c 3,1,2,4,5,6,7 fake .* echo64r\$" "$H/limits")" = 50 ] && [ "$(wc -l < "$H/limits" | tr -d " ")" = 50 ] &&
  [ "$(cut -d" " -f3- "$H/steps" | sort -u)" = "fixed 4 none none" ] && [ "$(head -5 "$H/steps" | cut -d" " -f2 | tr "\n" " ")" = "$FIVE " ]'
want=$(for r in 1 2; do for x in compio-buffered rt2-buffered rt2-buffered-twin smol-buffered smol-buffered-twin; do echo "$r $x $FIVE True"; done; done)
t "host joined: one line a run, with its round and the five steps, and nothing else" eval '[ "$(lines)" = "$want" ]'
t "host joined: a step is what the program printed, also its largest number, and the settings reach their own trial only" eval '
  [ "$(grep -c "\"p99\": 18446744073709551615" "$J")" = 10 ] && [ "$(grep -c "\"knobs\": \"{x:1}\"" "$J")" = 2 ] && [ "$(grep -c "\"knobs\": \"none\"" "$J")" = 8 ]'
t "host joined: a run is uploaded after its fifth step and before the next run, and a failed upload stops nothing" eval '[ "$(wc -l < "$H/hooks" | tr -d " ")" = 10 ] &&
  [ "$(sed "s/.* \([0-9]* lines, .*\)/\1/" "$H/hooks" | head -2 | tr "\n" ";")" = "5 lines, 5 steps;5 lines, 10 steps;" ]'
t "host joined: the order file is what ran" eval '[ -s "$H/steps" ] && [ "$(cut -d"|" -f1 "$H/results/throughput/order-tput-seed3.txt")" = "$(awk "NR%5==1 {print \$1}" "$H/steps")" ]'
# a step that fails costs its own rate only
for c in 'exit101:' 'exit124: (stopped after 30s)' 'exit137: (killed: over 30s, or out of memory)' 'text: (not one line of json)' 'two: (not one line of json)' 'bare: (not one line of json)'; do
  joined "compio-buffered 800000 1 ${c%%:*}\n"
  t "host joined: a step that ends with ${c%%:*} is a FAILED line, the other four steps stay and the host goes on" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "FAILED compio-buffered/echo64r/rep1 at 800000${c#*:}" ] &&
    [ "$(wc -l < "$H/steps" | tr -d " ")" = 50 ] && [ "$(wc -l < "$J" | tr -d " ")" = 10 ] && lines | grep -qx "1 compio-buffered 350000 500000 650000 950000 True"'
done
joined "$(for x in $FIVE; do echo "compio-buffered $x 1 exit1"; done)\n"
t "host joined: a run without any good step has no line, and the host goes on" eval '[ $rc = 0 ] && [ "$(grep -c "^FAILED compio-buffered/echo64r/rep1 at " "$S")" = 5 ] && [ "$(wc -l < "$J" | tr -d " ")" = 9 ]'
t "host joined: what a failed step said is kept" grep -q "why it failed" "$H/results/throughput/compio-buffered/echo64r/rep1.err"
# a floor trial without a valid step at one rate: that rate has no result on this host, and the others go on
for x in rt2-buffered rt2-buffered-twin smol-buffered smol-buffered-twin; do for c in late lag invalid exit1; do   # lag and invalid: each half of the rule on its own
  joined "$x 950000 1 $c\n"; lost="LOST 950000: $x had no valid step at it in round 1"; [ $c != exit1 ] || lost="FAILED $x/echo64r/rep1 at 950000"$'\n'"$lost"
  t "host joined: $x with '$c' at one rate loses that rate, which the status file names, and does not end the host" eval '[ $rc = 0 ] && [ "$(wc -l < "$H/steps" | tr -d " ")" = 50 ] &&
    [ "$(wc -l < "$J" | tr -d " ")" = 10 ] && [ "$(cat "$S")" = "$lost" ]'
done; done
joined "rt2-buffered 350000 1 late\nrt2-buffered 500000 1 exit143\n"
t "host joined: a rate is named at the moment it is lost, before the next step" eval '[ $rc = 143 ] && [ "$(cat "$S")" = "LOST 350000: rt2-buffered had no valid step at it in round 1" ]'
joined "rt2-buffered 950000 1 late\nsmol-buffered 950000 2 late\n"
t "host joined: a rate that is lost already is not named again" eval '[ $rc = 0 ] && [ "$(cat "$S")" = "LOST 950000: rt2-buffered had no valid step at it in round 1" ]'
# no rate left: the host ends after that round, not in it
ROUNDS=3 joined "smol-buffered 350000 1 late\nrt2-buffered-twin 500000 1 exit1\nrt2-buffered 650000 2 late\nsmol-buffered-twin 800000 2 late\nrt2-buffered 950000 2 late\n"
t "host joined: five rates lost by different floor trials in two rounds end the host after the second, with its records" eval '[ $rc = 6 ] && [ "$(wc -l < "$H/steps" | tr -d " ")" = 50 ] &&
  [ "$(wc -l < "$J" | tr -d " ")" = 10 ] && [ "$(wc -l < "$H/hooks" | tr -d " ")" = 10 ] && [ "$(grep -c "^LOST " "$S")" = 5 ] && [ "$(tail -1 "$S")" = "STOPPED after round 2: no rate left (350000 lost by smol-buffered in round 1, 500000 lost by rt2-buffered-twin in round 1, 650000 lost by rt2-buffered in round 2, 800000 lost by smol-buffered-twin in round 2, 950000 lost by rt2-buffered in round 2)" ]'
ROUNDS=3 joined "smol-buffered 350000 1 late\nrt2-buffered-twin 500000 1 exit1\nrt2-buffered 650000 2 late\nsmol-buffered-twin 800000 2 late\n"
t "host joined: four rates lost do not end the host" eval '[ $rc = 0 ] && [ "$(wc -l < "$H/steps" | tr -d " ")" = 75 ] && [ "$(wc -l < "$J" | tr -d " ")" = 15 ] && ! grep -q STOPPED "$S"'
joined "rt2-buffered 950000 1 limit\nsmol-buffered 950000 1 behind\n"
t "host joined: a step at the lag limit, and one that the server did not hold, are valid" eval '[ $rc = 0 ] && [ ! -e "$S" ] && [ "$(wc -l < "$J" | tr -d " ")" = 10 ]'
joined "compio-buffered 950000 1 late\n"
t "host joined: a late step of a trial that the floor does not need stays in the record and stops nothing" eval '[ $rc = 0 ] && [ ! -e "$S" ] && grep -q "\"valid\": false" "$J"'
joined "compio-buffered 650000 2 exit143\n"
t "host joined: ended from outside in a step: 143, no FAILED line, and no line for the run that was cut" eval '[ $rc = 143 ] && [ ! -e "$S" ] && [ "$(lines | grep -c "^2 compio")" = 0 ] && [ "$(lines | grep -c "^1 ")" = 5 ]'
page=$(awk '/^## /{on=/^## Amendment A28:/} on' docs/round3-registration.md)
t "page: A28 names the rates of the host script, the hosts, the rounds, the seeds and the limit" eval '
  [ "$(grep -oE "[0-9]{3},000(, [0-9]{3},000)+ and [0-9]{3},000 requests a second" <<< "$page" | sed "s/,000/000/g" | tr -d "a-z," | xargs)" = "$FIVE" ] && grep -qF "$FIVE" scripts/round2_tput_run.sh &&
  grep -qF "\`echo64r\`, 2 x c7i.4xlarge, 20 rounds" <<< "$page" && grep -q "seeds 3 and 4" <<< "$page" && grep -qF "the limit \$4" <<< "$page"'
for w in echo4kr "$BOTH"; do
  cal 0 joined "$w"; t "host: stage joined with WORKLOADS='$w' is refused" eval '[ $rc = 64 ] && [ ! -e "$H/limits" ] && grep -q "is not what TPUT_STAGE=joined takes" "$Q/err"'
done

# ---- launch with a fake EC2, as tests/sh/round3_launch.sh does: each host has its own seed, so its own trial order ----
mkdir -p "$Q/ec2" "$R/docs"; cp docs/round3-registration.md "$R/docs/"
cat > "$Q/ec2/aws" <<'A'
#!/bin/bash
case "$1 $2" in
  "ssm get-parameter") echo ami ;;
  "ec2 run-instances") n=$(ls "$Q" | grep -c '^ud-' || true); for a; do case "$a" in file://*) cp "${a#file://}" "$Q/ud-$n" ;; esac; done; echo "i-$n" ;;
  *) exit 99 ;;
esac
A
chmod +x "$Q/ec2/aws"
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
g() { git -C "$R" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
git init -q --bare "$Q/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$Q/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main
# A20 has to be on the page of the launched commit
nag() { rm -f "$Q"/ud-*; rc=0; env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" ROUND=tput TPUT_STAGE=nagle WORKLOADS=echo4kr AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b \
  CONFIRM_LAUNCH=yes GIT_SHA="$(g rev-parse HEAD)" "$@" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
nag
t "launch nagle: two hosts, which get the stage and the workload" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
  [ "$(bash -c "$(sed -n 2p "$Q/ud-0"); echo \"\$TPUT_STAGE \$WORKLOADS \$RUNS\"")" = "nagle echo4kr 20" ]'
sed -i.bak 's/^## Amendment A20:/## A20:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; g commit -qam "no A20"; g push -q origin HEAD:refs/heads/main
nag
t "launch nagle: refused while the page has no A20" eval '[ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "Amendment A20" "$Q/err"'
cp docs/round3-registration.md "$R/docs/"; g commit -qam "A20"; g push -q origin HEAD:refs/heads/main
# and A23 for the stage rounds
nag TPUT_STAGE=rounds
t "launch rounds: two hosts, which get the stage and the workload" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
  [ "$(bash -c "$(sed -n 2p "$Q/ud-0"); echo \"\$TPUT_STAGE \$WORKLOADS \$RUNS\"")" = "rounds echo4kr 20" ]'
sed -i.bak 's/^## Amendment A23:/## A23:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; g commit -qam "no A23"; g push -q origin HEAD:refs/heads/main
nag TPUT_STAGE=rounds
t "launch rounds: refused while the page has no A23" eval '[ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "Amendment A23" "$Q/err"'
cp docs/round3-registration.md "$R/docs/"; g commit -qam "A23"; g push -q origin HEAD:refs/heads/main
# floor is on no registration page, but every file that measures must be the one of the launched commit
nag TPUT_STAGE=floor WORKLOADS=echo64r
t "launch floor: two hosts, which get the stage and the workload" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
  [ "$(bash -c "$(sed -n 2p "$Q/ud-0"); echo \"\$TPUT_STAGE \$WORKLOADS \$RUNS\"")" = "floor echo64r 20" ]'
for f in floor_run.sh perf_profile.sh perf_table.py floor_table.py one_launch.py; do
  echo "# changed" >> "$R/scripts/$f"; nag TPUT_STAGE=floor WORKLOADS=echo64r
  t "launch floor: refused when scripts/$f is not the committed one" eval '[ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "scripts/$f is not the one in" "$Q/err"'
  g checkout -q -- "scripts/$f"
done
# A26 for the stage options, and its scorer, which decides the verdict, is the one of the launched commit
nag TPUT_STAGE=options WORKLOADS=echo64r
t "launch options: two hosts, which get the stage and the workload" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
  [ "$(bash -c "$(sed -n 2p "$Q/ud-0"); echo \"\$TPUT_STAGE \$WORKLOADS \$RUNS \$MAX_RUN_MIN\"")" = "options echo64r 20 529" ]'
t "launch options: prints its commit" grep -qx "commit $(g rev-parse HEAD)" "$Q/out"
# the host builds the commit, so a checkout with another source is refused: a changed file, a new one, and a commit that is not the head
mkdir -p "$R/src/tput"; echo 1 > "$R/src/tput/a.rs"; echo 1 > "$R/Cargo.toml"; g add src Cargo.toml; g commit -qm src; g push -q origin HEAD:refs/heads/main
nag TPUT_STAGE=options WORKLOADS=echo64r; t "launch options: a clean source is taken" eval '[ $rc = 0 ]'
source_refused() { nag TPUT_STAGE=options WORKLOADS=echo64r "$@"; [ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "src/ or a Cargo or toolchain file is not the one in" "$Q/err"; }
for f in src/tput/a.rs Cargo.toml src/tput/new.rs; do
  echo 2 >> "$R/$f"; t "launch options: refused when $f is not the committed one" source_refused
  nag TPUT_STAGE=rounds; t "launch rounds: as before with another $f" eval '[ $rc = 0 ] && ! grep -q "^commit " "$Q/out"'
  rm "$R/$f"; g checkout -q -- src Cargo.toml
done
old=$(g rev-parse HEAD); echo 3 > "$R/src/tput/a.rs"; g commit -qam newer; g push -q origin HEAD:refs/heads/main
t "launch options: refused when the commit is an older one than the source here" source_refused GIT_SHA="$old"
for f in configs/throughput/options.trials scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py; do
  echo "# changed" >> "$R/$f"; nag TPUT_STAGE=options WORKLOADS=echo64r
  t "launch options: refused when $f is not the committed one" eval '[ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "$f is not the one in" "$Q/err"'
  g checkout -q -- "$f"
done
sed -i.bak 's/^## Amendment A26:/## A26:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; g commit -qam "no A26"; g push -q origin HEAD:refs/heads/main
nag TPUT_STAGE=options WORKLOADS=echo64r
t "launch options: refused while the page has no A26" eval '[ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "Amendment A26" "$Q/err"'
cp docs/round3-registration.md "$R/docs/"; g commit -qam "A26"; g push -q origin HEAD:refs/heads/main
# joined: A28, seeds 3 and 4 without being told, the source of the commit, and its scorer in the commit
[ -f "$R/scripts/tput_fixed_verdict.py" ] || { echo "# stand-in" > "$R/scripts/tput_fixed_verdict.py"; g add scripts; g commit -qm scorer; g push -q origin HEAD:refs/heads/main; }
jl() { nag TPUT_STAGE=joined WORKLOADS=echo64r "$@"; }
no_host() { [ $rc != 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 0 ] && grep -q "$1" "$Q/err"; }
says() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\$TPUT_STAGE \$WORKLOADS \$RUNS \$MAX_RUN_MIN \$SEED\""; }
jl
t "launch joined: two hosts, which get the stage, the workload, the deadline and the seeds 3 and 4" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
  [ "$(says 0)" = "joined echo64r 20 151 3" ] && [ "$(says 1)" = "joined echo64r 20 151 4" ]'
t "launch joined: prints its commit" grep -qx "commit $(g rev-parse HEAD)" "$Q/out"
t "launch joined: the user data has 512 bytes left of EC2's 16384" eval '[ -f "$Q/ud-0" ] && [ "$(wc -c < "$Q/ud-0")" -le 15872 ]'
jl SEED=5; t "launch joined: a seed that the page does not name is refused" no_host "does not name this: DEVIATION .* SEED=5"
for f in configs/throughput/joined.trials scripts/round2_tput_run.sh scripts/tput_fixed_verdict.py scripts/tput_verdict.py scripts/round2_verdict.py scripts/one_launch.py; do
  echo "# changed" >> "$R/$f"; jl; t "launch joined: refused when $f is not the committed one" no_host "$f is not the one in"; g checkout -q -- "$f" || rm -f "$R/$f"
done
echo 4 >> "$R/src/tput/a.rs"; jl; t "launch joined: refused with another source" no_host "src/ or a Cargo or toolchain file is not the one in"; g checkout -q -- src
g mv scripts/tput_fixed_verdict.py scripts/away.py; g commit -qm "no scorer"; g push -q origin HEAD:refs/heads/main
jl; t "launch joined: refused while the commit has no scorer" no_host "scripts/tput_fixed_verdict.py is not the one in"
g mv scripts/away.py scripts/tput_fixed_verdict.py; g commit -qm scorer; g push -q origin HEAD:refs/heads/main
sed -i.bak 's/^## Amendment A28:/## A28:/' "$R/docs/round3-registration.md"; rm "$R"/docs/*.bak; g commit --allow-empty -qam "no A28"; g push -q origin HEAD:refs/heads/main
jl; t "launch joined: refused while the page has no A28" no_host "has no Amendment A28"
cp docs/round3-registration.md "$R/docs/"; g commit --allow-empty -qam "A28"; g push -q origin HEAD:refs/heads/main
seed() { bash -c "$(sed -n 2p "$Q/ud-$1"); echo \"\${SEED:-none}\""; }
for c in :1/2 40:40/41; do
  rm -f "$Q"/ud-*; rc=0
  env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" ROUND=tput TPUT_STAGE=t0 WORKLOADS=echo64r SEED="${c%:*}" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b \
    CONFIRM_LAUNCH=yes GIT_SHA="$(g rev-parse HEAD)" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
  t "launch tput, SEED='${c%:*}': two hosts, one seed each (SEED+i), given once" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 2 ] &&
    [ "$(seed 0)/$(seed 1)" = ${c#*:} ] && [ "$(sed -n 2p "$Q/ud-1" | grep -o " SEED=" | wc -l | tr -d " ")" = 1 ]'
done

rm -f "$Q"/ud-*; rc=0
env Q="$Q" PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" ROUND=tput TPUT_STAGE=cal WORKLOADS="$BOTH" AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b \
  CONFIRM_LAUNCH=yes GIT_SHA="$(g rev-parse HEAD)" bash "$R/scripts/round2_launch.sh" launch > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?
t "launch cal: one host, which gets the stage and both workloads" eval '[ $rc = 0 ] && [ "$(ls "$Q" | grep -c ^ud-)" = 1 ] &&
  [ "$(bash -c "$(sed -n 2p "$Q/ud-0"); echo \"\$TPUT_STAGE/\$WORKLOADS/\$RUNS/\$MAX_RUN_MIN\"")" = "cal/$BOTH/1/41" ]'
# the ROUND table of the user data, as the host reads it
table() { bash -c "ROUND=tput TPUT_STAGE=$1; $(sed -n '/^case $ROUND in/,/^esac/p' scripts/round2_user_data.sh)"'; echo "$ROUND_DIR $TRIALS_FILE"'; }
t "host table: cal reads t0.trials, t0 and t1 their own" eval '[ "$(table cal)" = "throughput configs/throughput/t0.trials" ] &&
  [ "$(table floor)" = "throughput configs/throughput/floor.trials" ] && [ "$(table t0)" = "throughput configs/throughput/t0.trials" ] && [ "$(table t1)" = "throughput configs/throughput/t1.trials" ] && [ "$(table t2)" = "unknown " ]'
t "host table: main reads main.trials" eval '[ "$(table main)" = "throughput configs/throughput/main.trials" ]'
t "host table: options reads options.trials" eval '[ "$(table options)" = "throughput configs/throughput/options.trials" ]'
t "host table: joined reads joined.trials" eval '[ "$(table joined)" = "throughput configs/throughput/joined.trials" ]'

# ---- status: an unreadable rate counts as the registered one of the type that was launched, 0.714 ----
printf 'RUN_ID=art2-rtput-1-1\nSTART=%s\nHOSTS=1\nHOURLY_USD=abc\nBUDGET_USD=1\nRESULTS_BUCKET=b\nAWS_REGION=r\nROUND=tput\nPHASES=1\n' $(($(date +%s)-3600)) > "$Q/st/art2-rtput-1-1.state"
printf '#!/bin/sh\nexit 0\n' > "$Q/ec2/aws"
env PATH="$Q/ec2:$PATH" STATE_DIR="$Q/st" RUN_ID=art2-rtput-1-1 bash "$R/scripts/round2_launch.sh" status > "$Q/out" 2> "$Q/err" < /dev/null || true
t "status tput: an unreadable rate counts as 0.714 an hour" grep -q '^spent_usd=0\.71' "$Q/out"

# ---- existing rounds print the same plan as before ----
run plan
t "ROUND=2 plan is unchanged" eval '[ $rc = 0 ] && grep -q "^PLAN run_id=art2-r2-" "$Q/out" && grep -q "Key=round,Value=2}" "$Q/out" &&
  grep -q "trials_file=configs/round2/trials trials=14 workloads=\"spawn wake timer1ms echo64\" reps=10 phases=2 est_s_per_host=66200 est_cost_usd=6.56 " "$Q/out"'
run plan ROUND=cmp
t "ROUND=cmp plan is unchanged" eval '[ $rc = 0 ] && grep -q "^PLAN run_id=art2-rcmp-" "$Q/out" && grep -q "Key=round,Value=cmp}" "$Q/out" &&
  grep -q "^PLAN .* hosts=3 .* cap=\$20 total .* runs/cell=30\$" "$Q/out" &&
  grep -q "trials_file=configs/comparison/trials trials=13 workloads=\"spawn wake timer1ms echo64\" reps=30 phases=2 est_s_per_host=46740 est_cost_usd=13.91 " "$Q/out"'

[ $bad = 0 ] && echo OK-ROUND2-TPUT-LAUNCH
exit $bad

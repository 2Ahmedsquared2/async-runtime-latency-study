#!/usr/bin/env bash
# Amendment A22: ROUND=rt2 (latency and tick to order) and TPUT_STAGE=rt2 in scripts/round2_launch.sh, the trials files, the host's table and the report.
# Runs on a Mac or Linux. plan needs no credentials and no network. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset RUN_ID ROUND PHASES RUNS HOSTS BUDGET_USD HOURLY_USD INSTANCE_TYPE MAX_RUN_MIN GIT_SHA CONFIRM_LAUNCH WORKLOADS SEED WARMUP_S \
  MEASURE_S MEASURE_S_timer1ms MEASURE_S_timer100us TPUT_STAGE RT2_STAGE GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE AWS_REGION INSTANCE_PROFILE RESULTS_BUCKET
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null AWS_ENV_FILE=/dev/null
export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null AWS_EC2_METADATA_DISABLED=true
Q=$(mktemp -d "${TMPDIR:-/tmp}/rt2-launch.XXXXXX"); trap 'rm -rf "${Q:?}"' EXIT
mkdir -p "$Q/bin"; bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
printf '#!/bin/sh\necho "$@" >> "%s/aws.log"\nexit 99\n' "$Q" > "$Q/bin/aws"; chmod +x "$Q/bin/aws"; export PATH="$Q/bin:$PATH"
run() { local verb=$1; shift; rc=0; : > "$Q/aws.log"; env STATE_DIR="$Q/state" "$@" bash scripts/round2_launch.sh "$verb" > "$Q/out" 2> "$Q/err" < /dev/null || rc=$?; }
refused() { [ "$rc" != 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q '^PLAN' "$Q/out"; }
fits() { [ $(( $(sed -n 's/.* est_s_per_host=\([0-9]*\) .*/\1/p' "$Q/out") + 1800 )) -lt $(( $(sed -n 's/.* max_run_min=\([0-9]*\)$/\1/p' "$Q/out") * 60 )) ]; }

# 20 trials x 15 runs x 2 passes x (3 x 11 s + 31 s) = 38400 s;  19 x 20 x 2 x 2 x 11 s = 16720 s
run plan ROUND=rt2 RT2_STAGE=latency
t "plan latency: 3 hosts, 15 runs, both passes, \$16, no deviation, no aws call" eval '[ $rc = 0 ] && [ ! -s "$Q/aws.log" ] && ! grep -q DEVIATION "$Q/err" &&
  grep -Eq "^PLAN run_id=art2-rrt2-[0-9]+-[0-9]+ type=c7i.2xlarge hosts=3 rate=.0.357/.* cap=.16 total .* runs/cell=15\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/latency.trials trials=20 workloads=\"spawn wake timer1ms echo64\" reps=15 phases=2 est_s_per_host=38400 est_cost_usd=11.42 " "$Q/out"'
t "plan latency: half an hour is left for the builds and the reboot" fits
run plan ROUND=rt2 RT2_STAGE=t2o
t "plan t2o: 3 hosts, 20 runs, both passes, \$8, no deviation" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && grep -q "cap=.8 total .* runs/cell=20\$" "$Q/out" &&
  grep -q "trials_file=configs/rt2/t2o.trials trials=19 workloads=\"t2o-steady t2o-burst\" reps=20 phases=2 est_s_per_host=16720 est_cost_usd=4.97 " "$Q/out"'
t "plan t2o: half an hour is left for the builds and the reboot" fits
for wl in echo64r echo4kr; do
  run plan ROUND=tput TPUT_STAGE=rt2 WORKLOADS=$wl
  t "plan throughput $wl: 2 hosts, 20 runs of 14 trials, \$12.50" eval '[ $rc = 0 ] && ! grep -q DEVIATION "$Q/err" && grep -q "type=c7i.4xlarge hosts=2 .* cap=.12.50 total .* runs/cell=20\$" "$Q/out" &&
    grep -q "trials_file=configs/throughput/rt2.trials trials=14 .* est_s_per_host=24080 est_cost_usd=9.55 " "$Q/out"'
  t "plan throughput $wl: half an hour is left for the build" fits
done
t "the four limits together are under 50 dollars" eval 'awk "BEGIN{exit !(16+8+2*12.5<50)}"'
for st in '' tput Latency; do run plan ROUND=rt2 RT2_STAGE="$st"; t "plan rt2: RT2_STAGE='$st' is refused" refused; done
run plan ROUND=rt2 RT2_STAGE=t2o HOSTS=4; t "plan rt2: a fourth host is refused" eval 'refused && grep -q "HOSTS=4 is not the registered 3" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=t2o BUDGET_USD=8.01; t "plan t2o: more than 8 dollars are refused" eval 'refused && grep -q "above the registered 8" "$Q/err"'
run plan ROUND=tput TPUT_STAGE=rt2 WORKLOADS=echo64r BUDGET_USD=12.51; t "plan throughput: more than 12.50 are refused" eval 'refused && grep -q "above the registered 12.50" "$Q/err"'
run plan ROUND=rt2 RT2_STAGE=t2o RUNS=10; t "plan t2o: other runs are named a deviation" grep -qxF "DEVIATION from the registration, round rt2: RUNS=10 (registered: 20)" "$Q/err"
run plan ROUND=rt2 RT2_STAGE=t2o INSTANCE_TYPE=c7i.4xlarge; t "plan rt2: another machine type is refused" refused

# ---- the trials files ----
for s in latency t2o tput; do t "$s: the committed trials files are what scripts/rt2_trials.py writes" python3 scripts/rt2_trials.py check $s; done
cp configs/rt2/t2o.trials configs/rt2/t2o-aa.trials "$Q/"; sed -i.bak 's/"pin_core":3/"pin_core":1/' "$Q/t2o.trials"
t "check: a changed setting is refused" eval '! python3 scripts/rt2_trials.py check t2o "$Q/t2o.trials" 2>/dev/null'
finals() { grep -E '^(tokio|smol|glommio|monoio|compio)-(base|final)\|' "$1" | sort; }
t "latency: defaults and tuned setups are the lines of the comparison" eval '[ "$(finals configs/rt2/latency.trials)" = "$(finals configs/comparison/trials | grep -v "^smol-final")" ]'
t "throughput: defaults and tuned setups are lines of T1" eval '[ -z "$(finals configs/throughput/rt2.trials | grep -vxFf configs/throughput/t1.trials)" ]'
t "TCP_NODELAY is off in no trial of the four launches" eval '! grep -Eq "NODELAY=0|nodelay" configs/rt2/*.trials configs/throughput/rt2.trials'
t "t2o: the exchange has its own CPU in every trial" eval '
  [ "$(grep -v "^#" configs/rt2/t2o.trials | grep -c "ARL_T2O_CPU=2\$")" = 19 ]'

# ---- the host, and the state of a run ----
for s in latency t2o; do
  t "host table: stage $s has its folder and its trials file" eval '
    [ "$(ROUND=rt2 RT2_STAGE=$s bash -c "$(sed -n "/^case .ROUND in/,/^esac/p" scripts/round2_user_data.sh); echo \$ROUND_DIR \$TRIALS_FILE")" = "rt2-$s configs/rt2/$s.trials" ]'
done
t "host: rt2 is in the binary" grep -q '= rt2 \]; then cargo build --release --locked --features mini-knob,rt2' scripts/round2_user_data.sh
t "host: a workload with a dash has a valid name for its own length" grep -qF 'mv="MEASURE_S_${wl//-/_}"' scripts/knob_sweep.sh
t "collect: the state file names the stage" eval 'grep -q "echo \"RT2_STAGE=" scripts/round2_launch.sh && grep -q "PHASES|RT2_STAGE) printf" scripts/round2_launch.sh'

# ---- the report, from made-up runs in which rt2 is twice as fast ----
python3 - "$Q" <<'P'
import csv, json, os, random, sys, tarfile
q = sys.argv[1]; rng = random.Random(1)
names = [l.split("|") for l in open("configs/rt2/t2o.trials") if l.strip() and l[0] != "#"]
head = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed".split(",")
for h in range(3):
    os.makedirs(f"{q}/run/host-{h}")
    for p, label in ((1, "aws-unpinned"), (2, "aws-pinned")):
        d = f"{q}/tmp/{h}{p}/results/rt2-t2o"; os.makedirs(d)
        with open(f"{d}/index.csv", "w", newline="") as f:
            w = csv.writer(f); w.writerow(head)
            for t, _, rt, _ in names:
                for wl in ("t2o-steady", "t2o-burst"):
                    for r in range(1, 21):
                        x = (5000 if rt == "rt2" else 10000) * rng.uniform(0.99, 1.01); at = f"{label}/{t}/{wl}/rep{r}.json"
                        os.makedirs(os.path.dirname(f"{d}/{at}"), exist_ok=True)
                        json.dump({"cpu_ms": 10000 if "awake" in t or rt == "rt2" else 2500, "count": 14000, "measured_thread_vcsw": 7000, "t2o_send_lag_p99_ns": 12000 if t == "smol-pin" else 900}, open(f"{d}/{at}", "w"))
                        w.writerow(["rt2-t2o", label, t, rt, wl, r, "", x / 2, x, x * 2, 14000, "h", "c", f"results/rt2-t2o/{at}", 10, "b", 0, r, 1 + h])
        with tarfile.open(f"{q}/run/host-{h}/phase{p}.tgz", "w:gz") as z: z.add(f"{q}/tmp/{h}{p}/results", "results")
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
t "CPU table: every trial says who keeps a core awake, and the cores used" eval '
  grep -q "^| rt2-base | always: the runtime itself, its default | 20 | .* | 1.00 | 0.500 | 0.9 |\$" "$Q/run/report/RT2.md" && grep -q "^| tokio-final | never: .* | 0.25 | 0.500 | 0.9 |\$" "$Q/run/report/RT2.md" &&
  [ "$(grep -c "^| .* | 20 | " "$Q/run/report/RT2.md")" = 228 ]'
t "CPU table: a trial whose exchange was late has no result" eval '[ "$(grep -c "NO RESULT" "$Q/run/report/RT2.md")" = 12 ] && [ "$(grep "^| smol-pin" "$Q/run/report/RT2.md" | grep -c "12.0: NO RESULT |\$")" = 12 ]'
sed '/^# awake: busypoll/d' configs/rt2/t2o.trials > "$Q/silent.trials"
t "CPU table: a trial that does not say it is refused" eval '! python3 scripts/rt2_table.py "$Q"/run/unpacked/host-0/phase1/results/rt2-t2o/index.csv --trials "$Q/silent.trials" >/dev/null 2>"$Q/err" && grep -q "no awake line for busypoll" "$Q/err"'
exit $bad

#!/bin/bash
# Instance bootstrap of every round. Launcher prepends: RUN_ID RUNS GIT_SHA RESULTS_BUCKET MAX_RUN_MIN RUST_VERSION HOST_INDEX ROUND PHASES, and the sweep settings that were set.
# Two phases: phase 1 (unpinned) -> reboot -> phase 2 (pinned, via systemd unit) -> upload -> shutdown.
# PHASES=1 stops after phase 1: upload, shutdown, no reboot. ROUND picks the trials file and the results folder.
# No set -x, and every upload goes through round2_put: this log is copied to the console output, and set -x or a message of
# aws would write the bucket name and run id there.
set -eu
# Before anything else: the host ends itself, also when a line below fails. Until 2026-12-27 the exit trap and the timed shutdown were set some
# 90 lines down, and a failure above them (a helper that could not be written, say) left a host on that nothing ended. `finish` takes the trap
# over once it exists. A MAX_RUN_MIN that shutdown does not take ends the host at once. After a reboot the deadline is set again from its file.
trap 'shutdown -h now' EXIT
shutdown -h +"${MAX_RUN_MIN:-600}"
# cloud-init runs user-data with HOME unset; under set -u the rustup env file would abort the script
export HOME=/root
export ROUND=${ROUND:-} PHASES=${PHASES:-2} ROUND_DIR
# Lines cloud-init had written to its log before this script started (its network table, host-key fingerprints): the FAILED marker leaves them out.
log0=$({ wc -l < /var/log/cloud-init-output.log; } 2>/dev/null || echo 0); log0=${log0//[!0-9]/}; : "${log0:=0}"
P2=   # set in the second boot, where the output goes to the journal of the phase-2 unit and not to that log
# The same table as round_files in round2_launch.sh. A ROUND that is not in it stops the host below, once DONE and the shutdown are set up.
case $ROUND in
  1) ROUND_DIR=round1 TRIALS_FILE=configs/round1/screening.trials ;;
  [2345]) ROUND_DIR=round$ROUND TRIALS_FILE=configs/round$ROUND/trials ;;
  cmp) ROUND_DIR=comparison TRIALS_FILE=configs/comparison/trials ;;
  rt2) case ${RT2_STAGE:-} in latency|t2o|main|rivals|helpers) ROUND_DIR=rt2-$RT2_STAGE TRIALS_FILE=configs/rt2/$RT2_STAGE.trials ;; *) ROUND_DIR=unknown TRIALS_FILE="" ;; esac ;;
  next) ROUND_DIR=screening-next TRIALS_FILE=configs/screening-next/passes ;;
  order) ROUND_DIR=order-burst TRIALS_FILE=configs/order-burst/trials ;;
  timers) ROUND_DIR=many-timers TRIALS_FILE=scripts/timers_run.sh ;;
  wake) ROUND_DIR=remote-wake TRIALS_FILE=configs/remote-wake/trials ;;
  tput) case ${TPUT_STAGE:-} in t0|t1|nagle|rounds|rt2|floor|options|joined|main) ROUND_DIR=throughput TRIALS_FILE=configs/throughput/$TPUT_STAGE.trials ;; cal) ROUND_DIR=throughput TRIALS_FILE=configs/throughput/t0.trials ;; *) ROUND_DIR=unknown TRIALS_FILE="" ;; esac ;;
  *) ROUND_DIR=unknown TRIALS_FILE="" ;;
esac
# A24, two commits on one host: the runners check every binary against this list, in both boots.
case $TRIALS_FILE in */main.trials) export BINARIES=results/$ROUND_DIR/binaries.txt ;; esac
MARK=/var/lib/round2.phase1.done
DEADLINE=/var/lib/round2.deadline
ENVF=/opt/round2.env
# round2_put FILE KEY: the one way to the bucket, also for the trial hook. It needs PutObject and nothing else (no list, get or head).
# What aws says on a failure holds the s3 URL, so only the kind of error is passed on.
PUT=/usr/local/bin/round2_put
cat > "$PUT" <<'PUTEOF'
#!/bin/bash
. /opt/round2.env 2>/dev/null || true
e=$(aws s3 cp "$1" "s3://$RESULTS_BUCKET/$RUN_ID/host-$HOST_INDEX/$2" --only-show-errors 2>&1 >/dev/null) && exit 0
rc=$?; kind="unknown (aws exit $rc)"; re='An error occurred \(([A-Za-z0-9]{1,40})\) when calling'
if [[ $e =~ $re ]]; then kind=${BASH_REMATCH[1]}
elif [[ $e == *redentials* ]]; then kind=NoCredentials
elif [[ $e == *onnect* ]]; then kind=ConnectionError
fi
echo "round2: upload of $2 failed: $kind" >&2
exit 1
PUTEOF
chmod +x "$PUT"
upload() {
  # Status 1 is "file changed as we read it". Anything above (a full disk) is a cut-off archive: do not send it.
  tar czf /tmp/results.tgz -C /opt/b results/$ROUND_DIR 2>/dev/null || [ $? = 1 ] || { echo "round2: TAR FAILED, no upload" >&2; return 1; }
  for i in 1 2 3; do "$PUT" /tmp/results.tgz "${PHASE_KEY:-results}.tgz" && return 0; sleep 5; done
  echo "round2: UPLOAD FAILED after 3 tries" | tee /dev/console | logger -t round2
  return 1
}
# Per-trial upload: knob_sweep.sh and round2_tput_run.sh call this after each trial so a lost host loses at most one trial.
# partial.tgz holds the small files (index, status, order, env): the final upload races the deadline shutdown.
# Keys are trials/<label>/<trial>/<workload>/rep<n>.json; runs up to 2026-12-14 have trials/results/round<N>/<label>/...
# An empty .err is not sent, so a good trial still costs two uploads.
cat > /usr/local/bin/round2_trial_upload <<'HOOK'
#!/bin/bash
d=$1; r=$2; PUT=/usr/local/bin/round2_put
for x in "$d/rep$r.json" "$d/rep$r.err"; do
  [ -s "$x" ] && "$PUT" "$x" "trials/${x#*results/$ROUND_DIR/}" || true
done
# a failed tar is not sent: the good partial.tgz from the trial before stays
cd /opt/b && tar czf /tmp/partial.tgz $(ls results/$ROUND_DIR/{index.csv,status.txt,env.txt} results/$ROUND_DIR/order-*.txt 2>/dev/null) &&   # tput has no index.csv
  "$PUT" /tmp/partial.tgz partial.tgz || true
HOOK
chmod +x /usr/local/bin/round2_trial_upload
export TRIAL_HOOK=/usr/local/bin/round2_trial_upload STATUS_FILE=/opt/b/results/$ROUND_DIR/status.txt
# Called by the EXIT trap, so a failed step (set -e) still sends results and DONE with its status.
finish() {
  rc=$?; set +e; trap '' TERM  # a deadline that comes now must not stop the upload and DONE
  # only the header after both boots (tput has none)
  [ $rc != 0 ] || [ $(($(wc -l 2>/dev/null </opt/b/results/$ROUND_DIR/index.csv))) != 1 ] || { rc=10; echo "round2: no good run"; }
  mkdir -p /opt/b/results/$ROUND_DIR; echo "exit=$rc phase=${PHASE_KEY:-results}" >> "$STATUS_FILE"
  # Any failure, also before the build, leaves a FAILED marker in the bucket, or if that cannot be sent, one line on the console. Only what this
  # script printed goes in: phase 1, the cloud-init log after log0 (above it: address, MAC, key fingerprints); phase 2, the journal of
  # its unit without the host name (-o cat). Neither has a bucket name (see the top).
  if [ "$rc" != 0 ]; then
    { echo "exit=$rc phase=${PHASE_KEY:-start} host_index=${HOST_INDEX:-unset}"
      if [ -n "$P2" ]; then journalctl -u round2-phase2.service --no-pager -n 40 -o cat 2>/dev/null
      else tail -n +"$((log0+1))" /var/log/cloud-init-output.log 2>/dev/null | tail -n 40; fi; } > /tmp/FAILED
    "$PUT" /tmp/FAILED FAILED || { m="round2: FAILED exit=$rc; the marker could not be uploaded"; echo "$m" >&2; echo "$m" > /dev/console; logger -t round2 "$m"; }
  fi
  upload
  { echo "exit=$rc"; cat "$STATUS_FILE" 2>/dev/null; } > /tmp/DONE
  "$PUT" /tmp/DONE DONE || true
  shutdown -h now
}
trap finish EXIT
trap 'exit 143' TERM  # the deadline shutdown; without it DONE says exit=0 for a sweep that was cut off
[ -n "$TRIALS_FILE" ] || { echo "round2: unknown ROUND '$ROUND'; stopping before any work" >&2; exit 64; }
if [ ! -f "$MARK" ]; then
  [ -s "$DEADLINE" ] || date -d "+${MAX_RUN_MIN:-600} min" +%s > "$DEADLINE"  # never moved once set
  shutdown -h +${MAX_RUN_MIN:-600}
  # shutdown -h +N does not survive a reboot, planned or not. This unit sets the deadline again and needs nothing of phase 2: it starts early,
  # stays on if the boot ends in emergency mode, and without a readable deadline it shuts down at once.
  cat > /usr/local/bin/round2_deadline <<'DL'
#!/bin/bash
# Runs only after a reboot. Without the phase-1 mark that reboot was not ours and nothing goes on: do not pay for an idle host.
[ -e /var/lib/round2.phase1.done ] || { echo "round2: reboot during phase 1; shutting down"; shutdown -h now; exit; }
left=$(($(cat /var/lib/round2.deadline || echo 0) - $(date +%s) ))
[ "$left" -le 0 ] || sleep "$left"
shutdown -h now
DL
  cat > /etc/systemd/system/round2-deadline.service <<'UNIT'
[Unit]
Description=shut the host down at the round2 deadline
DefaultDependencies=no
Conflicts=shutdown.target
Before=shutdown.target
IgnoreOnIsolate=yes
[Service]
ExecStart=/bin/bash /usr/local/bin/round2_deadline
[Install]
WantedBy=sysinit.target
UNIT
  systemctl enable round2-deadline.service
  sync  # an unclean reboot must not lose it
  mkdir -p /opt
  { for v in RUN_ID RUNS GIT_SHA RESULTS_BUCKET MAX_RUN_MIN RUST_VERSION HOST_INDEX; do echo "$v=${!v}"; done; } > "$ENVF"
  cp "$0" /opt/round2_user_data.sh
else
  P2=1
  left=$(( ( $(cat "$DEADLINE") - $(date +%s) ) / 60 ))
  [ "$left" -gt 1 ] || { echo "deadline passed" >&2; exit 0; }
  shutdown -h +"$left"
fi
# A25, A29: the sweep ends 300 s before the deadline (exit 8): no upload races the shutdown. A hung run gets 15 s.
case $ROUND:${RT2_STAGE:-} in rt2:rivals|rt2:helpers) END_BY=$(( $(cat "$DEADLINE") - 300 )); export END_BY TRIAL_GRACE_S=15 ;; esac
source /root/.cargo/env 2>/dev/null || true
if [ ! -f "$MARK" ]; then
  # Prove the bucket is writable before any paid work. Up to a minute: the role can lag behind the boot.
  echo "host_index=$HOST_INDEX sha=$GIT_SHA" > /tmp/STARTED; ok=0
  for i in 1 2 3 4 5 6; do "$PUT" /tmp/STARTED STARTED && { ok=1; break; }; sleep 10; done
  [ $ok = 1 ] || { echo "round2: cannot write to the results bucket; stopping before the build" >&2; exit 3; }
  dnf install -y git gcc python3 util-linux
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "${RUST_VERSION:-1.88.0}"
  source /root/.cargo/env
  # One command per line: under set -e a failure before the last && of a list does not stop the script.
  git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b
  cd /opt/b
  git checkout "$GIT_SHA"
  head=$(git rev-parse HEAD)
  [ "$head" = "$GIT_SHA" ]
  # tput, rt2 and order: one build for every trial, with mini-knob and rt2; no mimalloc build. Other rounds keep the two binaries below.
  if [ -n "${BINARIES:-}" ]; then TRIALS_FILE=$TRIALS_FILE scripts/before_after_build.sh
  elif [ "$ROUND:${TPUT_STAGE:-}" = tput:floor ]; then scripts/floor_run.sh build
  elif [ "$ROUND:${TPUT_STAGE:-}" = tput:joined ] || [ "$ROUND:${TPUT_STAGE:-}" = tput:options ]; then cargo build --release --locked --features mini-knob,rt2,floor
  elif [ "$ROUND" = timers ] || [ "$ROUND" = wake ]; then scripts/${ROUND}_run.sh build
  elif [ "$ROUND" = tput ] || [ "$ROUND" = order ] || [ "$ROUND" = rt2 ]; then cargo build --release --locked --features mini-knob,rt2
  else
    cargo build --release --locked
    cargo build --release --locked --features mimalloc --target-dir target/mm-build
    mkdir -p target/release-mimalloc
    cp target/mm-build/release/async-runtime-latency target/release-mimalloc/
  fi
  mkdir -p results/$ROUND_DIR; { printf '%s\n' "sha=$head" "host_index=$HOST_INDEX" "run_id=$RUN_ID"; rustc -V; uname -r; } > results/$ROUND_DIR/env.txt
  [ -z "${BINARIES:-}" ] || cat "$BINARIES" >> results/$ROUND_DIR/env.txt
  # ROUND=next: the passes file has one line a pass, label|trials file|WORKLOADS|settings, the trials file as a path from the repo root. The settings field is TRIAL_GRACE_S=<n> or
  # TUNE_ONLY=idle. Each pass runs in a subshell, so a setting reaches that pass only. A failed tune or sweep stops the host with its status.
  # The rule for a line is the one written above read_passes in scripts/round2_launch.sh. The whole file is checked before the first pass: a line that breaks it ends the host with exit 64.
  check_passes() {
    local line label tf wl settings word='(TRIAL_GRACE_S=[0-9]{1,4}|TUNE_ONLY=idle)' wlw='(spawn|wake|timer1ms|echo64)' n=0 labels=" "
    while IFS= read -r line || [ -n "$line" ]; do
      n=$((n+1))
      case $line in ''|'#'*) continue ;; esac
      IFS='|' read -r label tf wl settings <<<"$line"
      if [[ "$line" =~ ^[^|]*\|[^|]*\|[^|]*\|[^|]*$ && "$label" =~ ^aws-[a-z0-9-]+$ && "$labels" != *" $label "* && "$tf" =~ ^configs/screening-next/[a-z0-9-]+[.]trials$ &&
        "$wl" =~ ^$wlw( $wlw)*$ && "$settings" =~ ^($word( $word)*)?$ ]]; then labels="$labels$label "; else
        echo "round2: passes file line $n is not label|trials file|WORKLOADS|settings as the rule allows; nothing was run" >&2; exit 64
      fi
    done < "$TRIALS_FILE"
  }
  run_passes() {
    local label tf wl settings
    check_passes
    while IFS='|' read -r label tf wl settings || [ -n "$label" ]; do
      case $label in ''|'#'*) continue ;; esac
      (
        tune_only=""
        for kv in $settings; do
          case $kv in
            TRIAL_GRACE_S=*) export "$kv" ;;
            TUNE_ONLY=idle) tune_only=idle ;;
            *) echo "round2: pass $label: setting '$kv' is not allowed" >&2; exit 64 ;;
          esac
        done
        if [ "$tune_only" = idle ]; then
          last=$(( $(nproc) - 1 ))
          TUNE_ONLY=idle TUNE_FILE=results/$ROUND_DIR/tune.txt PIN_CPUS=0-$last ISOLATED_CPUS=0-$last scripts/round2_host_tune.sh || exit $?
        fi
        TRIALS=$tf WORKLOADS="$wl" MEASURE_S=${MEASURE_S:-10} MEASURE_S_timer1ms=${MEASURE_S_timer1ms:-240} MEASURE_S_timer100us=${MEASURE_S_timer100us:-150} LABEL=$label VERSION=$ROUND_DIR REPS=${RUNS:-10} scripts/knob_sweep.sh || exit $?
      ) || exit $?
    done < "$TRIALS_FILE"
  }
  if [ "$ROUND" = next ]; then run_passes; PHASE_KEY=phase1; exit 0; fi
  if [ "$ROUND" = timers ] || [ "$ROUND" = wake ]; then HOST_INDEX=$HOST_INDEX RUNS=$RUNS SEED=${SEED:-1} scripts/${ROUND}_run.sh run || exit $?; PHASE_KEY=phase1; exit 0; fi
  if [ "$ROUND" = tput ]; then ROUND_DIR=$ROUND_DIR TRIALS_FILE=$TRIALS_FILE HOST_INDEX=$HOST_INDEX TPUT_STAGE=${TPUT_STAGE:-} WORKLOADS=${WORKLOADS:-} \
    RUNS=${RUNS:-} SEED=${SEED:-1} scripts/round2_tput_run.sh || exit $?; PHASE_KEY=phase1; exit 0; fi
  # The trials name their own CPUs. Two stages: the host ends after plain and plain-held when plain is not within its limit.
  if [ "$ROUND" = order ]; then TRIALS=$TRIALS_FILE VERSION=$ROUND_DIR REPS=${RUNS:-20} STAGE_HOOK=$PUT scripts/order_run.sh run || exit $?; PHASE_KEY=phase1; exit 0; fi
  TRIALS=$TRIALS_FILE MEASURE_S=${MEASURE_S:-10} MEASURE_S_timer1ms=${MEASURE_S_timer1ms:-240} MEASURE_S_timer100us=${MEASURE_S_timer100us:-150} LABEL=aws-unpinned VERSION=$ROUND_DIR REPS=${RUNS:-10} scripts/knob_sweep.sh
  # Only after the sweep: collect takes a host with phase1.tgz for a finished one. A sweep that was cut off leaves results.tgz.
  if [ "$PHASES" = 1 ]; then PHASE_KEY=phase1; exit 0; fi  # finish (EXIT trap) uploads phase1.tgz and DONE, then shuts down
  eval "$(scripts/round2_pick_cpus.sh)"; echo "ISOLATE=$ISOLATE" >> "$ENVF"; echo "PIN=$PIN" >> "$ENVF"
  # Phase 2 runs in bench.slice, which owns the isolated CPUs; round2_host_tune.sh makes it a partition root.
  # The sweep's own steps run there too, but only between trials.
  cat > /etc/systemd/system/bench.slice <<UNIT
[Slice]
AllowedCPUs=$ISOLATE
UNIT
  cat > /etc/systemd/system/round2-phase2.service <<UNIT
[Unit]
Description=round2 phase 2
After=network-online.target
[Service]
Type=oneshot
Slice=bench.slice
EnvironmentFile=$ENVF
ExecStart=/bin/bash /opt/round2_user_data.sh
[Install]
WantedBy=multi-user.target
UNIT
  systemctl enable round2-phase2.service
  # The trap stays until the upload is through: if it fails, finish writes DONE and shuts down instead of idling.
  PHASE_KEY=phase1; upload
  touch "$MARK"; trap - EXIT; reboot || finish
  exit 0
fi
cd /opt/b
# A failed tune ends here: finish writes its status in DONE and sends results.tgz, not the phase2.tgz that collect asks for.
# tune.txt, the settings read back, is in both.
TUNE_FILE=results/$ROUND_DIR/tune.txt ISOLATED_CPUS=$ISOLATE PIN_CPUS=$PIN scripts/round2_host_tune.sh || { rc=$?; echo "host tune failed; pinned pass skipped" >&2; exit $rc; }
MEASURE_S=${MEASURE_S:-10} MEASURE_S_timer1ms=${MEASURE_S_timer1ms:-240} MEASURE_S_timer100us=${MEASURE_S_timer100us:-150} PIN_CPUS=$PIN TRIALS=$TRIALS_FILE LABEL=aws-pinned VERSION=$ROUND_DIR REPS=${RUNS:-10} scripts/knob_sweep.sh
PHASE_KEY=phase2  # finish (EXIT trap) uploads phase2.tgz and DONE

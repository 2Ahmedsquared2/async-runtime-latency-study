#!/bin/bash
# Sourced on a check host by round2_user_data.sh, at the place scripts/host_check.sh marks, on every boot.
# HOST_CHECK comes from the launcher on the first boot and from /opt/host_check after it. See scripts/host_check.sh.
[ -s /opt/host_check ] || echo "$HOST_CHECK" > /opt/host_check
HOST_CHECK=$(cat /opt/host_check)
probe_send() { aws s3 cp "$1" "s3://$RESULTS_BUCKET/$RUN_ID/host-$HOST_INDEX/$2" --only-show-errors 2>/dev/null; }
probe_put() { probe_send "$@" || echo "probe: upload of $2 failed"; }
# Where the `wake` notifier runs on this kernel: one short run per runtime, with the CPUs each thread may use and is on.
# `host_check.sh read gate` judges it. The tokio pair shows that a pinned tokio and its base give the notifier the same CPUs.
notifier_step() (
  set +e; b=target/release/async-runtime-latency; echo "cpus=$(nproc)"
  wk() {
    local n=$1 p s; shift; echo "## $n $*"
    timeout 15 env ARL_REPORT_THREADS=1 "$@" wake 0.2 2 /tmp/notifier.json 2>&1 & p=$!; sleep 1
    for s in /proc/"$(pgrep -P $p | head -1)"/task/*; do
      echo "thread $(cat "$s/comm") allowed=$(awk '/Cpus_allowed_list/{print $2}' "$s/status") cpu=$(awk '{print $39}' "$s/stat")"; done 2>/dev/null
    wait $p; echo "exit=$?"
  }
  for r in glommio compio monoio; do wk $r-pin1 'ARL_KNOBS={"pin_core":1}' $b $r-knob; done
  wk busypoll-pin1 'ARL_KNOBS={"pin_core":1}' $b busypoll
  wk smol-pin1 ARL_SMOL_PIN_CORE=1 $b smol
  wk tokio-base 'ARL_KNOBS={"flavor":"multi_thread"}' $b tokio-knob
  wk tokio-pinned 'ARL_KNOBS={"flavor":"multi_thread","pinned":true}' $b tokio-knob
  for r in tokio-ct tokio-mt smol; do wk $r-taskset1 taskset -c 1 $b $r; done
  for r in glommio compio; do wk $r-taskset1 'ARL_KNOBS={}' taskset -c 1 $b $r-knob; done
)
if [ ! -f /etc/systemd/system/host-check.service ]; then
  # Runs on every boot, in system.slice: writes what it sees to probe-boot<n>.txt and sends it every 30 s.
  cat > /usr/local/bin/host_check_watch <<'W'
#!/bin/bash
. /opt/round2.env
n=$(( $(cat /opt/host_check.boot 2>/dev/null || echo 0) + 1 )); echo $n > /opt/host_check.boot; o=/opt/probe-boot$n.txt
put() { aws s3 cp $o "s3://$RESULTS_BUCKET/$RUN_ID/host-$HOST_INDEX/probe-boot$n.txt" --only-show-errors 2>/dev/null; }
say() { echo "## $*"; "$@" 2>&1; echo "rc=$?"; }
{ echo "check=$(cat /opt/host_check) boot=$n now=$(date +%s) up=$(cut -d' ' -f1 /proc/uptime)"
  say cat /var/lib/round2.deadline; say ls /var/lib/round2.phase1.done
  say systemctl is-active round2-deadline
  say systemd-analyze verify round2-deadline.service
  [ ! -f /etc/systemd/system/round2-phase2.service ] || say systemd-analyze verify round2-phase2.service bench.slice; } > $o
put
bench=/sys/fs/cgroup/bench.slice; tuned=0; last=0
while sleep 1; do
  # A few seconds after the partition is there, the tune has finished.
  if [ $tuned = 0 ] && [ "$(cat $bench/cpuset.cpus.partition 2>/dev/null)" = root ]; then
    sleep 5; tuned=1
    { say grep . $bench/cpuset.cpus.partition $bench/cpuset.cpus.effective /sys/fs/cgroup/system.slice/cpuset.cpus.effective
      say cat /sys/devices/virtual/workqueue/cpumask; grep -E '^(ISOLATE|PIN)=' /opt/round2.env
      say sh -c 'grep . /sys/devices/system/cpu/cpu*/cpuidle/state*/disable'; } >> $o; put
  fi
  # THREAD <phase> <runtime> <workload> <thread name> <cpu>: one line per thread seen
  for p in $(pgrep -f 'release[^ ]*/async-runtime-latency' ); do
    [ "$(cat /proc/$p/comm 2>/dev/null)" != timeout ] || continue
    a=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null | cut -d' ' -f2,3)
    ps -L -o comm=,psr= -p "$p" 2>/dev/null | sed "s|^|THREAD phase$((tuned+1)) $a |"
  done >> $o
  now=$(date +%s); [ $((now-last)) -lt 30 ] || { last=$now; put; }
done
W
  chmod +x /usr/local/bin/host_check_watch
  cat > /etc/systemd/system/host-check.service <<'U'
[Unit]
After=network-online.target
Wants=network-online.target
[Service]
ExecStart=/usr/local/bin/host_check_watch
[Install]
WantedBy=multi-user.target
U
  systemctl enable host-check.service; systemctl start --no-block host-check.service
  case $HOST_CHECK in
    gate)
      dnf install -y git gcc make util-linux procps-ng python3.11 python3.11-pip
      curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION"; . /root/.cargo/env
      v=8.28.0; f=gitleaks_${v}_linux_x64.tar.gz; u=https://github.com/gitleaks/gitleaks/releases/download/v$v
      (cd /tmp && curl -sSfLO "$u/$f" && curl -sSfL "$u/gitleaks_${v}_checksums.txt" | grep " $f\$" | sha256sum -c - && tar xzf "$f" -C /usr/local/bin gitleaks)
      git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b; cd /opt/b; git checkout "$GIT_SHA"
      rustup component add clippy
      python3.11 -m venv /opt/venv; /opt/venv/bin/pip -q install -r requirements-dev.txt; export PATH=/opt/venv/bin:$PATH
      # Clean environment: this shell exports STATUS_FILE, TRIAL_HOOK and the short-run settings, and the tests would use them.
      # The log goes up every half minute while the checks run and once more on TERM, so a hang shows its last step (2026-12-18: the
      # gate hung for 80 minutes and gate.txt, sent only at the end, never existed). 100 minutes leave 20 of the 120 for the setup
      # above and for the notifier step; timeout ends the checks with 124 (137 when it has to kill) and gate.txt still goes up.
      send_gate() { cp /tmp/gate.txt /tmp/sent; probe_put /tmp/sent gate.txt; }
      trap 'send_gate; exit 143' TERM
      echo "gate: started $(date +%s)" > /tmp/gate.txt
      ( env -i HOME=/root PATH="$PATH" LANG=C.UTF-8 timeout -k 30 100m scripts/local-checks.sh ) >> /tmp/gate.txt 2>&1 & p=$!
      while kill -0 $p 2>/dev/null; do send_gate; sleep 30; done
      rc=0; wait $p || rc=$?
      [ $rc != 124 ] && [ $rc != 137 ] || echo "gate: the checks timed out after 100 minutes (exit $rc)" >> /tmp/gate.txt
      echo "sha=$(git rev-parse HEAD) exit=$rc" >> /tmp/gate.txt; probe_put /tmp/gate.txt gate.txt
      notifier_step > /tmp/notifier.txt 2>&1 || true; probe_put /tmp/notifier.txt notifier.txt
      exit $rc ;;
    combos)
      log=/tmp/combos.txt; echo "combos: started $(date +%s)" > $log
      # Up to a minute, as in the host script: without the bucket nothing would be left of three paid hours.
      for i in 1 2 3 4 5 6; do ! probe_send $log combos.txt || break; [ $i != 6 ] || { echo "probe: cannot write to the bucket; stopping before the build" >&2; exit 3; }; sleep 10; done
      # What there is so far, every half minute and once more when the deadline ends the host. A copy, because the files grow.
      send() { for f in allowed.csv refused.csv combos.txt; do [ ! -s /tmp/$f ] || { cp /tmp/$f /tmp/sent; probe_put /tmp/sent $f; }; done; }
      trap 'send; exit 143' TERM
      # The same two builds as in the host script. The clean environment is for the same reason as above.
      ( dnf install -y -q git gcc python3 util-linux
        curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION"; . /root/.cargo/env
        git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b; cd /opt/b; git checkout "$GIT_SHA"
        head=$(git rev-parse HEAD); [ "$head" = "$GIT_SHA" ]
        cargo build --release --locked
        cargo build --release --locked --features mimalloc --target-dir target/mm-build
        mkdir -p target/release-mimalloc; cp target/mm-build/release/async-runtime-latency target/release-mimalloc/
        bad=0
        for part in refused allowed; do   # the short one first
          o=--refused; [ $part = refused ] || o=""
          echo "== $part"; env -i HOME=/root PATH="$PATH" LANG=C.UTF-8 OUT=/tmp/$part.csv bash scripts/round3_combo_check.sh $o || bad=$?
        done
        echo "sha=$head exit=$bad"; exit $bad ) >> $log 2>&1 & p=$!
      while kill -0 $p 2>/dev/null; do send; sleep 30; done
      rc=0; wait $p || rc=$?; send; exit $rc ;;
    unclean)   # no phase-1 mark: the next boot must end at once
      sync; sleep 45; sync; echo 1 > /proc/sys/kernel/sysrq; echo b > /proc/sysrq-trigger; sleep 60 ;;
    nophase2)  # no phase-2 unit: the host must still end at the deadline
      touch "$MARK"; sync; sleep 45; trap - EXIT; reboot; sleep 60 ;;
    past)      # the deadline has passed: the host must end during the boot
      touch "$MARK"; echo $(( $(date +%s) - 60 )) > "$DEADLINE"; sync; sleep 45; trap - EXIT; reboot; sleep 60 ;;
  esac
elif [ "$HOST_CHECK" = tunefail ]; then
  sed -i '2i echo "host check: made to fail" >&2; exit 9' /opt/b/scripts/round2_host_tune.sh
fi

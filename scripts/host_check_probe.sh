#!/bin/bash
# Sourced on a check host by round2_user_data.sh, at the place scripts/host_check.sh marks, on every boot.
# HOST_CHECK comes from the launcher on the first boot and from /opt/host_check after it. See scripts/host_check.sh.
[ -s /opt/host_check ] || echo "$HOST_CHECK" > /opt/host_check
HOST_CHECK=$(cat /opt/host_check)
probe_put() { aws s3 cp "$1" "s3://$RESULTS_BUCKET/$RUN_ID/host-$HOST_INDEX/$2" --only-show-errors 2>/dev/null || echo "probe: upload of $2 failed"; }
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
      rc=0; scripts/local-checks.sh > /tmp/gate.txt 2>&1 || rc=$?; echo "sha=$(git rev-parse HEAD) exit=$rc" >> /tmp/gate.txt
      probe_put /tmp/gate.txt gate.txt; exit $rc ;;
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

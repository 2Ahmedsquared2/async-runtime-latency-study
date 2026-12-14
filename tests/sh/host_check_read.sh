#!/usr/bin/env bash
# scripts/host_check.sh: a dry run starts nothing, and `read` passes a good host folder and fails a bad one.
set -euo pipefail
cd "$(dirname "$0")/../.."
fail() { echo "FAIL: $*" >&2; exit 1; }
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
out=$(CONFIRM_LAUNCH=no HOURLY_USD=0.357 scripts/host_check.sh launch 2>&1) || fail "dry run: $out"
[ "$(grep -c '^DRY RUN' <<<"$out")" = 6 ] || fail "not six dry runs: $out"
d=$t/h; mkdir -p "$d"; echo exit=0 > "$d/DONE"
for p in "phase1 aws-unpinned" "phase2 aws-pinned"; do set -- $p
  for i in $(seq 50); do mkdir -p "$t/x/$2/t$i/w"; echo 1 > "$t/x/$2/t$i/w/rep1.json"; done
  tar czf "$d/$1.tgz" -C "$t" x/$2; done
{ printf '## systemctl is-active round2-deadline\nactive\nrc=0\n## systemd-analyze verify round2-deadline.service\nrc=0\n'
  printf '/sys/fs/cgroup/bench.slice/cpuset.cpus.partition:root\n/sys/fs/cgroup/bench.slice/cpuset.cpus.effective:1-3,5-7\nISOLATE=1-3,5-7\n'
  echo /sys/devices/system/cpu/cpu1/cpuidle/state1/disable:1
  for r in "tokio-knob spawn" "smol spawn" "compio-knob wake" "glommio-knob wake" "monoio-knob wake"; do echo "THREAD phase2 $r x 1"; echo "THREAD phase2 $r x 2"; done
} > "$d/probe-boot2.txt"
scripts/host_check.sh read normal "$d" > "$t/o" || fail "good folder: $(cat "$t/o")"
sed -i.b 's/partition:root/partition:member/; s/^\(THREAD phase2 smol spawn x\) 2/\1 1/' "$d/probe-boot2.txt"
! scripts/host_check.sh read normal "$d" > "$t/o" || fail "bad folder passed"
[ "$(grep -c ^FAIL "$t/o")" = 2 ] || fail "expected two FAIL lines: $(cat "$t/o")"
! scripts/host_check.sh read tunefail "$d" >/dev/null || fail "tunefail passed on a good run"
echo "ALL CHECKS PASSED (8/8)" > "$d/gate.txt"; echo "sha=x exit=0" >> "$d/gate.txt"
! scripts/host_check.sh read gate "$d" > "$t/o" || fail "gate passed with no notifier.txt"   # its content: host_check_probe_env.sh
grep -q "^PASS gate: local checks" "$t/o" || fail "gate: $(cat "$t/o")"
echo ok

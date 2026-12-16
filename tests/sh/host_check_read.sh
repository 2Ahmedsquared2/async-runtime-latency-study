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
# One value of the good folder changed: which line of `read normal` fails, and no other. Prints every wrong case before it stops.
b=$d/probe-boot2.txt; cp "$b" "$t/good"; wrong=0
passes() { scripts/host_check.sh read normal "$d" > "$t/o" 2>&1 || { echo "should pass: $1: $(grep ^FAIL "$t/o")" >&2; wrong=1; }; }
fails() { ! scripts/host_check.sh read normal "$d" > "$t/o" 2>&1 && [ "$(grep ^FAIL "$t/o")" = "FAIL normal: $2" ] || { echo "should fail: $1" >&2; wrong=1; }; }
for v in 1,2,3,5,6,7 1-3,5-7 7,6,5,1-3; do sed "s/^ISOLATE=.*/ISOLATE=$v/" "$t/good" > "$b"; passes "ISOLATE=$v"; done
for v in 1,2,3,5,6 1,2,3,4,5,6,7 "" x; do sed "s/^ISOLATE=.*/ISOLATE=$v/" "$t/good" > "$b"; fails "ISOLATE=$v" "bench.slice has the isolated CPUs"; done
sed 's/\(cpuset.cpus.effective:\).*/\1/; s/^ISOLATE=.*/ISOLATE=/' "$t/good" > "$b"; fails "both CPU lists empty" "bench.slice has the isolated CPUs"
# Messages of systemd-analyze: one known notice about a unit of the distribution is left out, everything else counts.
acpid='/usr/lib/systemd/system/acpid.socket:6: ListenStream= references a path below legacy directory /var/run/, updating /var/run/acpid.socket → /run/acpid.socket; please update the unit file accordingly.'
verify() { cp "$t/good" "$b"; { echo '## systemd-analyze verify round2-phase2.service bench.slice'; printf '%s\n' "$@"; } >> "$b"; }
verify "$acpid" rc=0; passes "the known notice about acpid.socket"
for u in round2-deadline.service round2-phase2.service bench.slice; do
  verify "/etc/systemd/system/$u:3: Unknown key name 'X' in section 'Service', ignoring." rc=0; fails "a message about $u" "units load without a message"
  verify "$acpid" "/etc/systemd/system/$u:3: ListenStream= references a path below legacy directory /var/run/" rc=0; fails "the notice, then a message about $u" "units load without a message"
done
verify "${acpid/legacy directory/other}" rc=0; fails "another message about acpid.socket" "units load without a message"
verify rc=1; fails "systemd-analyze ended with 1" "units load without a message"
[ $wrong = 0 ] || fail "read normal"
cp "$t/good" "$b"
sed -i.b 's/partition:root/partition:member/; s/^\(THREAD phase2 smol spawn x\) 2/\1 1/' "$d/probe-boot2.txt"
! scripts/host_check.sh read normal "$d" > "$t/o" || fail "bad folder passed"
[ "$(grep -c ^FAIL "$t/o")" = 2 ] || fail "expected two FAIL lines: $(cat "$t/o")"
! scripts/host_check.sh read tunefail "$d" >/dev/null || fail "tunefail passed on a good run"
echo "ALL CHECKS PASSED (8/8)" > "$d/gate.txt"; echo "sha=x exit=0" >> "$d/gate.txt"
! scripts/host_check.sh read gate "$d" > "$t/o" || fail "gate passed with no notifier.txt"   # its content: host_check_probe_env.sh
grep -q "^PASS gate: local checks" "$t/o" || fail "gate: $(cat "$t/o")"

# The CPU lists in notifier.txt come from the collected folder: never run as shell, and anything but digits, commas and dashes fails.
notifier() { # PIN1 TOKIO TASKSET1: the three values, in 12 runs that ended with 0
  local r
  for r in glommio compio monoio busypoll smol; do printf '## %s-pin1 x\nnotifier_affinity=%s\nexit=0\n' "$r" "$1"; done
  for r in tokio-base tokio-pinned; do printf '## %s x\nnotifier_affinity=%s\nexit=0\n' "$r" "$2"; done
  for r in tokio-ct tokio-mt smol glommio compio; do printf '## %s-taskset1 x\nnotifier_affinity=%s\nexit=0\n' "$r" "$3"; done
}
notifier 0,2-7 0-7 1 > "$d/notifier.txt"
scripts/host_check.sh read gate "$d" > "$t/o" || fail "good notifier.txt: $(cat "$t/o")"
for v in "0'\$(touch $t/ran)'0" "0' ]; touch $t/ran; [ 'a" "\$(touch $t/ran)" '0;1' '0 2' x; do
  notifier "$v" "$v" "$v" > "$d/notifier.txt"
  ! scripts/host_check.sh read gate "$d" > "$t/o" 2>&1 || fail "gate passed with the CPU list $v"
  [ ! -e "$t/ran" ] || fail "read ran a command from notifier.txt: $v"
  [ "$(grep -c '^FAIL gate: ' "$t/o")" = 11 ] || fail "expected 11 FAIL lines for the CPU list $v: $(cat "$t/o")"
done

# A relative STATE_DIR is a folder of this checkout, not of the temp copy that the launcher runs from and that is then deleted.
# A clone with a bare repository answering for the URL the host clones, and a fake `aws`: nothing reaches AWS.
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
mkdir -p "$t/repo" "$t/bin"; cp -R scripts configs "$t/repo/"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
g() { git -C "$t/repo" -c user.name=t -c user.email=t@example.invalid "$@"; }
git init -q --bare "$t/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$t/origin.git.insteadOf" "$URL"
g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main
printf '#!/bin/sh\ncase "$1 $2" in "ssm get-parameter") echo ami ;; "ec2 run-instances") echo i-1 ;; *) exit 99 ;; esac\n' > "$t/bin/aws"
chmod +x "$t/bin/aws"; export PATH="$t/bin:$PATH"
[ "$(command -v aws)" = "$t/bin/aws" ] || fail "the fake aws is not first on PATH"
unset AWS_ENV_FILE; export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b
for s in .round2 "$t/abs"; do
  out=$(STATE_DIR=$s CONFIRM_LAUNCH=yes HOURLY_USD=0.357 "$t/repo/scripts/host_check.sh" launch gate 2>&1) || fail "launch with STATE_DIR=$s: $out"
  case $s in /*) at=$s ;; *) at=$t/repo/$s ;; esac
  n=0; for f in "$at"/*.state; do [ ! -s "$f" ] || n=$((n+1)); done
  [ $n = 1 ] || fail "STATE_DIR=$s: $n state files left after the launch, not 1"
done
echo ok

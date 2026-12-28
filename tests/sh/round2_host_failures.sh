# round2_user_data.sh on a mock host: a step that fails must end in DONE with its exit status and a shutdown,
# never in a silent carry-on or an idle host. Bug numbers: the 2026-12-13 audit.
# The script under test shuts its host down. It runs here only as a copy with every path moved under $q and
# every system command a stub; the checks before the first run stop the test if either is not so.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/r2host.XXXXXX"); trap 'rm -rf "$q"' EXIT
bad=0; fail() { echo "FAIL: $*" >&2; bad=1; }
die() { echo "STOP: $*" >&2; exit 1; }

mkdir -p "$q/bin" "$q/repo"; cp -R scripts configs "$q/repo/"
grep -E '^(tokio-base|tokio-mimalloc)[|]' configs/round1/screening.trials > "$q/repo/configs/round1/screening.trials"
for c in 0 1 2 3; do mkdir -p "$q/sys/cpu$c/topology"; echo "$((c%2)),$((c%2+2))" > "$q/sys/cpu$c/topology/thread_siblings_list"; done

# Stubs. Each logs one line to cmds, so the order of steps can be checked. FAIL is a pattern of calls that fail.
# CUT is a call, or trial<n>, during which the whole host script gets SIGTERM, as in a shutdown at the deadline.
# TAR_CUT is a pattern of tar calls that leave a cut-off archive, as on a full disk, once a partial.tgz is in the bucket.
STUBS="aws shutdown reboot grubby systemctl dnf curl git cargo rustc date sleep logger tee tar sudo poweroff halt init taskset nproc sync journalctl"
TAR=$(command -v tar); export TAR
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|tee|logger|tar|nproc) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || { [ "$me" != aws ] ||
  echo "${AWS_ERR:-upload failed: ../x to s3://b/r/host-0/x An error occurred (AccessDenied) when calling the PutObject operation: Access Denied}" >&2; exit 9; }
[[ -z "${CUT:-}" || ! "$me $*" =~ $CUT ]] || kill -TERM -- "-$(cat "$H/pgid")"
case $me in
  aws) [ "$1 $2" = "s3 cp" ] || exit 9
    if [ "$3" = --recursive ]; then cp -R "$H/s3/." "$5"; exit; fi
    k=${4#s3://b/r/host-0/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k"; [[ "$*" == *--only-show-errors* ]] || echo "upload: $3 to $4" ;;
  curl) echo : ;;
  date) [ "$1" = -d ] && echo "${NEXT_DEADLINE:-9999999999}" || echo $(( ${NOW:-9999990000} + ${RUN_TAKES:-0} * $(wc -l < "$H/runs") )) ;;   # RUN_TAKES: seconds of each run of this boot
  taskset) shift 2; exec "$@" ;;
  nproc) echo "${NPROC:-1}" ;;
  tee) cat ;;
  tar) if [[ -n "${TAR_CUT:-}" && -e "$H/s3/partial.tgz" && "$*" =~ $TAR_CUT ]]; then echo cut > "$2"; exit 2; fi
    exec "$TAR" "$@" ;;
  logger) cat > /dev/null ;;
  journalctl) cat "$H/log" ;;   # the phase-2 unit's output goes to the journal; in the mock that is the second boot's log
  git) at=$H; [ "$1" != -C ] || { at=$2; shift 2; }   # each checkout has its own head
    case $1 in
    clone) cp -R "$Q/repo" "$3"; echo default-branch > "$H/head" ;;
    worktree) mkdir -p "$4"; echo "$5" > "$4/head" ;;
    checkout) echo "${!#}" > "$at/head" ;;
    rev-parse) [ "$at" = "$H" ] || [ -z "${WRONG_HEAD:-}" ] || { echo "$WRONG_HEAD"; exit; }; cat "$at/head" ;;
    status) [ "$at" = "$H" ] || [ -z "${DIRTY:-}" ] || echo "$DIRTY" ;;
  esac ;;
  cargo) d=target p=""; for a; do [ "$p" != --target-dir ] || d=$a; p=$a; done; d=$d/release
    mkdir -p $d; cp "$Q/fakebin" $d/async-runtime-latency
    [ ! -f head ] || [ -n "${EQUAL:-}" ] || echo "# built from $(cat head)" >> $d/async-runtime-latency ;;   # in the checkout of the pair: another binary per commit
esac
S
cat > "$q/fakebin" <<'B'
#!/bin/bash
echo "$1 $2" >> "$Q/host/runs"; n=$(wc -l < "$Q/host/runs" | tr -d ' ')
# SWAP=<n>: during run n both binaries of the pair become others
[ "${SWAP:-}" != "$n" ] || for b in target/release-before target/release-after; do { cat $b/async-runtime-latency; echo "# swapped"; } > $b/new; chmod +x $b/new; mv -f $b/new $b/async-runtime-latency; done
[ "${BREAK:-}" != all ] && [ "${BREAK:-}" != "$n" ] || exit 1   # every run fails, or run n
[[ -z "${FAIL_KNOBS:-}" || "${ARL_KNOBS:-}" != *"$FAIL_KNOBS"* ]] || exit 1   # every run with these settings fails; no argument names the trial (A27)
[ "${CUT:-}" != "trial$n" ] || kill -TERM -- "-$(cat "$Q/host/pgid")"
[ -n "${5:-}" ] || { echo "{\"trial\":\"$ARL_TRIAL\",\"valid\":true,\"lag_p99\":9,\"built\":\"$(sed -n 's/^# built from //p' "$0")\"}"; exit; }   # a throughput run prints its record
echo '{"p50":1,"p99":2,"p999":3,"count":9}' > "$5"
B
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done

# The launcher's header, then the script with its absolute paths moved under $q/host.
{ echo '#!/bin/bash'; echo 'export RUN_ID=r RUNS=1 GIT_SHA=abc RESULTS_BUCKET=b MAX_RUN_MIN=30 RUST_VERSION=1.88.0 HOST_INDEX=0 ROUND=1 WORKLOADS=spawn'
  tail -n +2 scripts/round2_user_data.sh; } > "$q/ud"
paths='/tmp/ /opt /var/lib/ /var/log/ /usr/local/bin/ /etc/ /root /dev/console'
sedargs=(); for p in $paths; do sedargs+=(-e "s#(^|[^A-Za-z0-9_./-])$p#\\1@H@$p#g"); done
sed -E "${sedargs[@]}" "$q/ud" | sed "s#@H@#$q/host#g" > "$q/ud.local"

# Safety: no absolute path is left outside $q, and every stub is the first hit on the PATH the script gets.
left=$(tail -n +2 "$q/ud.local" | sed "s#$q##g" | grep -v '^ *#' | grep -oE '(^|[ "=>])/(tmp|opt|var|usr|etc|root|dev|sbin|bin)[^ ";]*' | grep -vE '/dev/null|/bin/bash' || true)
[ -z "$left" ] || die "paths not moved to the mock host: $left"
for c in $STUBS; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || die "$c is not the stub"; done

# host [VAR=value...]: one boot on an empty mock host; prints nothing, leaves cmds, runs, s3/ and log.
host() {
  rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,var/log,usr/local/bin,etc/systemd/system,root/.cargo,dev,s3}
  echo : > "$q/host/root/.cargo/env"; : > "$q/host/cmds"; : > "$q/host/runs"
  boot "${UD:-$q/ud.local}" PHASES=1 "$@"
}
boot() {
  local ud=$1; shift
  # from inside the mock host: a script that misses its cd must not write into this checkout
  # set -m: the script gets its own process group, so that CUT reaches it and its children and not this test
  (cd "$q/host"; set -m; env Q="$q" SYSFS_CPU="$q/sys" SYSFS="$q/sysfs" PATH="$q/bin:$PATH" "$@" sh -c 'echo $$ > pgid; exec bash "$0"' "$ud" < /dev/null > "$q/host/log" 2>&1 &
    wait $!) 2>/dev/null || true
}
# collected PHASES: what the launcher's collect makes of the mock bucket: finished, partial or the exit status.
mkdir -p "$q/col/.round2"; cp -R scripts "$q/col/"
collected() {
  local rc=0 out="$q/col/results/round1/r"; rm -rf "$q/col/results"
  printf 'RUN_ID=r\nSTART=1\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=1\nPHASES=%s\n' "$1" > "$q/col/.round2/r.state"
  env Q="$q" PATH="$q/bin:$PATH" RUN_ID=r STATE_DIR=.round2 bash "$q/col/scripts/round2_launch.sh" collect > "$q/col/log" 2>&1 || rc=$?
  if [ $rc = 0 ] && [ -s "$out/host-0/phase1.tgz" ]; then echo finished; elif [ $rc = 2 ] && [ ! -e "$out/host-0" ]; then echo partial; else echo "exit $rc"; fi
}
ran() { grep -Eq "$1" "$q/host/cmds"; }
done_is() { [ "$(head -1 "$q/host/s3/DONE" 2>/dev/null)" = "exit=$1" ]; }
why() { echo "DONE='$(head -1 "$q/host/s3/DONE" 2>/dev/null)' runs=$(wc -l < "$q/host/runs" | tr -d ' ') log: $(tail -2 "$q/host/log")"; }

# A good PHASES=1 boot, so that the failures below are the injected ones.
host
done_is 0 && ran '^shutdown -h now$' && [ -s "$q/host/s3/phase1.tgz" ] && [ "$(wc -l < "$q/host/runs")" -eq 2 ] || die "mock host does not work: $(why)"
tar xzOf "$q/host/s3/phase1.tgz" results/round1/env.txt > "$q/env"; grep -qx 'sha=abc' "$q/env" && grep -qx 'host_index=0' "$q/env" && grep -qx 'run_id=r' "$q/env" || fail "env.txt does not hold the measured commit, the host and its launch"
[ "$(collected 1)" = finished ] || fail "collect does not take a finished host: $(cat "$q/col/log")"
# Every run fails: the host still sends what it has and shuts down, and DONE does not say 0. One good run is enough for a 0.
host BREAK=all
done_is 10 && ran '^shutdown -h now$' && [ -s "$q/host/s3/phase1.tgz" ] && [ "$(wc -l < "$q/host/runs")" -eq 2 ] && grep -qx "round2: no good run" "$q/host/log" && [ -s "$q/host/s3/FAILED" ] && [ "$(collected 1)" = finished ] || fail "every run failed: $(why)"
host BREAK=1; done_is 0 && [ ! -e "$q/host/s3/FAILED" ] && grep -q '^FAILED ' "$q/host/s3/DONE" || fail "one of two runs failed: $(why)"

# The host ends itself whatever fails first: the timed shutdown and the exit trap stand before every other step. Here the folder of the upload
# helper is missing, so the script fails at its first write, long before DONE can be set up.
[ "$(head -1 "$q/host/cmds")" = "shutdown -h +30" ] || fail "the timed shutdown is not the first call of a boot: $(head -1 "$q/host/cmds")"
rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,var/log,etc/systemd/system,root/.cargo,dev,s3}; : > "$q/host/cmds"; : > "$q/host/runs"
boot "$q/ud.local" PHASES=1
[ "$(head -1 "$q/host/cmds")" = "shutdown -h +30" ] && ran '^shutdown -h now$' && ! ran '^(git|cargo)' || fail "a failure before DONE is set up leaves the host on: cmds: $(tr '\n' ';' < "$q/host/cmds") log: $(tail -2 "$q/host/log")"

# B2: the commit cannot be checked out. Nothing may be built or measured on the default branch.
host FAIL='^git checkout'
! ran '^cargo' && [ ! -s "$q/host/runs" ] || fail "B2: built or measured after a failed checkout: $(why)"
done_is 9 && ran '^shutdown -h now$' || fail "B2: no DONE with the checkout's status: $(why)"
host FAIL='^git clone'
! ran '^cargo' && done_is 9 && ran '^shutdown -h now$' || fail "B2: failed clone: $(why)"

# B3: the mimalloc build fails. The script stops there, with cargo's status, not later in the sweep.
host FAIL='^cargo .*mimalloc'
done_is 9 && ran '^shutdown -h now$' && ! grep -q 'missing binary' "$q/host/log" || fail "B3: carried on after a failed mimalloc build: $(why)"

# B9: two phases. A good phase 1 reboots without DONE; when its upload or the reboot fails the host does not idle.
host PHASES=2
ran '^reboot' && [ -s "$q/host/s3/phase1.tgz" ] && [ ! -e "$q/host/s3/DONE" ] && ! ran '^shutdown -h now$' && [ -e "$q/host/var/lib/round2.phase1.done" ] || fail "B9: good phase 1: $(why)"
host PHASES=2 FAIL='^aws .*phase1[.]tgz'
done_is 1 && ran '^shutdown -h now$' && ! ran '^reboot' || fail "B9: host left idle after a failed phase-1 upload: $(why)"
host PHASES=2 FAIL='^reboot'
done_is 9 && ran '^shutdown -h now$' || fail "B9: host left idle after a failed reboot: $(why)"

# B6: a bucket the host cannot write to is found before anything is installed or built; a short wait is ridden out.
host
[ "$(grep -nE '^aws s3 cp .*/host-0/STARTED' "$q/host/cmds" | head -1 | cut -d: -f1)" -lt "$(grep -n '^dnf' "$q/host/cmds" | head -1 | cut -d: -f1)" ] 2>/dev/null \
  && [ -s "$q/host/s3/STARTED" ] || fail "B6: no STARTED marker before dnf install"
host FAIL='^aws'
! ran '^(dnf|git|cargo)' && [ ! -s "$q/host/runs" ] && ran '^shutdown -h now$' || fail "B6: worked on without a writable bucket: $(why)"
[ "$(grep -cE '^aws s3 cp .*/STARTED' "$q/host/cmds")" -gt 1 ] || fail "B6: gave up on the bucket after one try"

# B7: the machine goes down before the final upload. The index, status, order and env are already in the bucket.
host FAIL='^aws .*/(phase1[.]tgz|DONE)'
mkdir -p "$q/part"; tar xzf "$q/host/s3/partial.tgz" -C "$q/part" 2>/dev/null || true; p="$q/part/results/round1"
[ "$(grep -c '^round1,' "$p/index.csv" 2>/dev/null)" = 2 ] && [ -e "$p/status.txt" ] && [ -s "$p/order-aws-unpinned-seed1.txt" ] && grep -qx 'sha=abc' "$p/env.txt" \
  || fail "B7: without the final upload the bucket has only: $(cd "$q/host/s3" && find . -type f | tr '\n' ' ')"
# the uploads take time between trials: an empty .err is not sent, so it is still two calls a trial
[ "$(grep -cE '^aws .*/host-0/(trials/|partial[.]tgz)' "$q/host/cmds")" = 4 ] || fail "B7: uploads per trial: $(grep '^aws' "$q/host/cmds")"

# A tar that fails must not replace the good partial.tgz, or pass a cut-off phase1.tgz for a finished host.
host TAR_CUT='/partial[.]tgz'
[ "$(tar xzOf "$q/host/s3/partial.tgz" results/round1/index.csv 2>/dev/null | grep -c '^round1,')" = 1 ] || fail "tar: a failed tar replaced the good partial.tgz"
host TAR_CUT='/results[.]tgz'
ran '^shutdown -h now$' && [ "$(collected 1)" = partial ] || fail "tar: a cut-off phase1.tgz was uploaded; collect: $(collected 1)"

# F4 and the review of PR 72: with PHASES=1 only a sweep that ran to its end leaves the phase1.tgz that collect asks for.
# One that ended early or was cut off leaves results.tgz and a status other than 0, and collect must not take it for a finished host.
cp "$q/repo/configs/round1/screening.trials" "$q/keep"; echo 'gone|target/none/x|smol|' >> "$q/repo/configs/round1/screening.trials"
host; cp "$q/keep" "$q/repo/configs/round1/screening.trials"
early() { done_is "$1" && ran '^shutdown -h now$' && [ -s "$q/host/s3/results.tgz" ] && [ ! -e "$q/host/s3/phase1.tgz" ] && [ "$(collected 1)" = partial ]; }
early 2 || fail "F4: a sweep that ended early looks finished: $(why); collect: $(collected 1)"
host CUT=trial2
[ "$(wc -l < "$q/host/runs")" -eq 2 ] && [ "$(tar xzOf "$q/host/s3/partial.tgz" results/round1/index.csv | grep -c '^round1,')" = 1 ] || die "the cut did not come during the second trial: $(why)"
early 143 || fail "cut: a sweep cut off by the deadline looks finished: $(why); collect: $(collected 1)"
host FAIL='^cargo'
early 9 || fail "F4: a failed build looks like a phase 1: $(why); collect: $(collected 1)"
# The sweep is through and the deadline comes during the last upload: the host still gets to DONE and the shutdown.
host CUT='^aws .*/phase1[.]tgz'
done_is 0 && ran '^shutdown -h now$' && [ "$(collected 1)" = finished ] || fail "cut: SIGTERM during the last upload: $(why); collect: $(collected 1)"

# The second boot. boot2 [VAR=value...] starts the script that a good first boot left, on the same mock host, the way the
# phase-2 unit does. The fake /sys has the mock CPUs 0 to 3 (cores 0,2 and 1,3) with three idle states each.
sysfs() {
  rm -rf "$q/sysfs"; mkdir -p "$q"/sysfs/{devices/virtual/workqueue,devices/system,fs/cgroup/bench.slice}; cp -R "$q/sys" "$q/sysfs/devices/system/cpu"
  for c in 0 1 2 3; do for s in 0 1 2; do mkdir -p "$q/sysfs/devices/system/cpu/cpu$c/cpuidle/state$s"; echo 0 > "$q/sysfs/devices/system/cpu/cpu$c/cpuidle/state$s/disable"; done; done
  for c in 0 1 2 3; do mkdir "$q/sysfs/devices/system/cpu/cpu$c/cpufreq"; echo powersave > "$q/sysfs/devices/system/cpu/cpu$c/cpufreq/scaling_governor"; done
  echo 1,3 > "$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.effective"
  echo f > "$q/sysfs/devices/virtual/workqueue/cpumask"; echo member > "$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.partition"
}
boot2() { : > "$q/host/cmds"; : > "$q/host/runs"; boot "$q/host/opt/round2_user_data.sh" $(cat "$q/host/opt/round2.env") PHASES=2 "$@"; }
units="$q/host/etc/systemd/system"; part="$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.partition"
idle() { cat "$q/sysfs/devices/system/cpu/cpu$1"/cpuidle/state*/disable | tr -d '\n'; }

# B10: the deadline has its own unit, on before the reboot, and it needs nothing of the phase-2 unit.
sysfs; host PHASES=2; u="$units/round2-deadline.service"
[ "$(grep -n '^systemctl enable round2-deadline.service' "$q/host/cmds" | cut -d: -f1)" -lt "$(grep -n '^reboot' "$q/host/cmds" | cut -d: -f1)" ] 2>/dev/null \
  && [ -s "$u" ] && ! grep -q phase2 "$u" || fail "B10: no deadline unit of its own before the reboot"
! ran '^grubby' && ! grep -v '^ *#' scripts/round2_user_data.sh | grep -q isolcpus || fail "B15: isolcpus is still set: $(grep '^grubby' "$q/host/cmds")"
d="$(sed -n 's/^ExecStart=.bin.bash //p' "$u" 2>/dev/null || true)"
deadline() { : > "$q/host/cmds"; [ -s "$d" ] && env Q="$q" PATH="$q/bin:$PATH" "$@" bash "$d" > /dev/null 2>&1 || true; tr '\n' ';' < "$q/host/cmds"; }
[ "$(deadline NOW=9999999000)" = 'sleep 999;shutdown -h now;' ] || fail "B10: before the deadline the unit ran: $(deadline NOW=9999999000)"
[ "$(deadline NOW=9999999999)" = 'shutdown -h now;' ] || fail "B10: past the deadline the unit ran: $(deadline NOW=9999999999)"
mv "$q/host/var/lib/round2.deadline" "$q/keep"; [ "$(deadline)" = 'shutdown -h now;' ] || fail "B10: without a deadline file the unit ran: $(deadline)"
mv "$q/keep" "$q/host/var/lib/round2.deadline"

# An unplanned reboot during phase 1 also ends `shutdown -h +N`, and cloud-init does not run user-data again. So the unit is on,
# and on the disk, before the first upload, also with PHASES=1. The deadline is a time of day: starting again does not move it.
line() { grep -nE "$1" "$q/host/cmds" | head -1 | cut -d: -f1; }
for p in 1 2; do
  host PHASES=$p FAIL='^dnf'
  [ "$(line '^systemctl enable round2-deadline[.]service')" -lt "$(line '^sync')" ] 2>/dev/null && [ "$(line '^sync')" -lt "$(line '^aws')" ] 2>/dev/null && [ -s "$u" ] \
    || fail "B10: PHASES=$p: a reboot during phase 1 loses the deadline: $(tr '\n' ';' < "$q/host/cmds" | cut -c1-200)"
  # Nothing goes on after such a reboot, so the host does not stay up until the deadline. On the first boot the unit is not started.
  [ "$(deadline NOW=9999999000)" = 'shutdown -h now;' ] && [ "$(deadline NOW=9999999999)" = 'shutdown -h now;' ] \
    || fail "reboot in phase 1, PHASES=$p: the host stays up: $(deadline NOW=9999999000) and past the deadline: $(deadline NOW=9999999999)"
  ! grep -Eq '^systemctl .*(start|--now)' "$q/host/cmds" || fail "PHASES=$p: the deadline unit is started on the first boot"
  boot "$q/ud.local" PHASES=$p FAIL='^dnf' NEXT_DEADLINE=10000009999
  [ "$(cat "$q/host/var/lib/round2.deadline")" = 9999999999 ] || fail "B10: PHASES=$p: a second start moved the deadline to $(cat "$q/host/var/lib/round2.deadline")"
done
host FAIL='^systemctl enable round2-deadline'
done_is 9 && ran '^shutdown -h now$' && ! ran '^dnf' || fail "B10: worked on without the deadline unit: $(why)"
sysfs; host PHASES=2

# B15: the pinned pass runs in a cpuset partition of type root (load is balanced inside it), not on isolcpus CPUs (it is not).
grep -qx 'Slice=bench.slice' "$units/round2-phase2.service" && grep -qx 'AllowedCPUs=1,3' "$units/bench.slice" 2>/dev/null || fail "B15: phase 2 does not run in a slice that owns the isolated CPUs"
boot2
done_is 0 && [ -s "$q/host/s3/phase2.tgz" ] && [ "$(grep -c '^taskset -c 1 .*async-runtime-latency' "$q/host/cmds")" = 2 ] && [ "$(wc -l < "$q/host/runs")" -eq 2 ] && [ "$(collected 2)" = finished ] \
  || fail "good phase 2: $(why); collect: $(collected 2)"
# both boots count: with every run of one of them failed the host has good runs, with every run of both it has none
for b in all:none:0 none:all:0 all:all:10; do IFS=: read -r one two want <<< "$b"
  sysfs; host PHASES=2 BREAK=$one; boot2 BREAK=$two
  done_is "$want" && ran '^shutdown -h now$' && [ -s "$q/host/s3/phase2.tgz" ] && [ "$(collected 2)" = finished ] || fail "two boots, runs that fail $one and $two: $(why); collect: $(collected 2)"; done
sysfs; host PHASES=2; boot2
[ "$(cat "$part")" = root ] || fail "B15: bench.slice is '$(cat "$part")', not a partition root"
[ "$(cat "$q/sysfs/devices/virtual/workqueue/cpumask")" = 00000005 ] || fail "B15: unbound kernel work is not kept on CPUs 0,2: $(cat "$q/sysfs/devices/virtual/workqueue/cpumask")"
# B16: every idle state but state0 (polling) is off on the CPU the benchmark runs on, and only there.
[ "$(idle 0) $(idle 1) $(idle 2) $(idle 3)" = '000 011 000 000' ] || fail "B16: idle states off, CPU 0 to 3: $(idle 0) $(idle 1) $(idle 2) $(idle 3)"
# Tune record: what the host really had, read back after the writes, travels with the results.
tuned() { tar xzOf "$q/host/s3/$1" results/round1/tune.txt 2>/dev/null | tr '\n' ';'; }
want='tune_exit=0;isolated_cpus=1,3;pinned_cpus=1;partition=root;effective_cpus=1,3;workqueue_cpumask=00000005;idle_states_off=2 of 2 on the pinned CPUs;governors=performance x4;'
[ "$(tuned phase2.tgz)" = "$want" ] || fail "tune record in phase2.tgz: '$(tuned phase2.tgz)'"
# Writes that are lost: the record shows what is there, not what was asked for.
sysfs; host PHASES=2; cpus="$q/sysfs/devices/system/cpu"; ln -sf /dev/null "$cpus/cpu1/cpuidle/state2/disable"; ln -sf /dev/null "$cpus/cpu0/cpufreq/scaling_governor"
ln -sf /dev/null "$q/sysfs/devices/virtual/workqueue/cpumask"; rm "$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.effective"; boot2
want='tune_exit=0;isolated_cpus=1,3;pinned_cpus=1;partition=root;effective_cpus=unreadable;workqueue_cpumask=unreadable;idle_states_off=1 of 2 on the pinned CPUs;governors=performance x3,unreadable x1;'
[ "$(tuned phase2.tgz)" = "$want" ] || fail "tune record is not read back: '$(tuned phase2.tgz)'"

# B14: a tune that fails ends in a status other than 0 and no phase2.tgz, and collect does not take the host. Two ways to fail:
# the kernel takes the write but the partition is not valid, and the pinned CPUs are not all usable.
untuned() { ! done_is 0 && [ -s "$q/host/s3/DONE" ] && ran '^shutdown -h now$' && [ ! -s "$q/host/runs" ] && [ ! -e "$q/host/s3/phase2.tgz" ] && [ "$(collected 2)" = partial ]; }
sysfs; host PHASES=2; rm "$part"; ln -s /dev/null "$part"; boot2
untuned || fail "B14: a failed host tune looks finished: $(why); collect: $(collected 2)"
# What the kernel says then, word for word: it starts with "root", so only an exact match will do.
real=$(command -v cat); printf '#!/bin/bash\n[[ "$*" != *cpuset.cpus.partition ]] || { echo "root invalid (Cpu list in cpuset.cpus not exclusive)"; exit; }\nexec %s "$@"\n' "$real" > "$q/bin/cat"; chmod +x "$q/bin/cat"
sysfs; host PHASES=2; boot2; rm "$q/bin/cat"
untuned && grep -q 'not a partition root: root invalid' "$q/host/log" || fail "B15: a partition that reads 'root invalid' passed: $(why); collect: $(collected 2)"
[[ "$(tuned results.tgz)" = 'tune_exit=1;'*';partition=root invalid (Cpu list in cpuset.cpus not exclusive);'*'idle_states_off=0 of 2 on the pinned CPUs;governors=powersave x4;' ]] \
  || fail "tune record of a failed tune in results.tgz: '$(tuned results.tgz)'"
# A process outside the slice cannot have the isolated CPUs: taskset fails, and the tune with it.
sysfs; host PHASES=2; boot2 FAIL='^taskset .*nproc'
untuned || fail "B15: a pinned pass outside the partition was not noticed: $(why); collect: $(collected 2)"
sysfs; host PHASES=2; boot2 NPROC=2
untuned || fail "B14: pinned CPUs that are not usable were not noticed: $(why); collect: $(collected 2)"

# B1 of the review of PR 99: a failure in phase 2 leaves a FAILED marker with the phase-2 unit's own output (the journal), not cloud-init's log,
# which holds the second boot's network table and host name (built from pieces: no address in this file).
ip4="10.0.0."5; mac="0a:1b:2c:3d:""4e:5f"; hname="ip-10-0-0-"5
sysfs; host PHASES=2
printf '%s\n' "ci-info: | ens5 | True | $ip4 | $mac |" "root@$hname.eu-west-1.compute.internal" > "$q/host/var/log/cloud-init-output.log"
boot2 NPROC=2
f="$q/host/s3/FAILED"
[ "$(head -1 "$f" 2>/dev/null)" = "exit=1 phase=start host_index=0" ] && grep -qF 'host tune failed; pinned pass skipped' "$f" && ran '^journalctl -u round2-phase2[.]service --no-pager -n 40' \
  || fail "B1: the marker of a failed phase 2 has not the phase-2 error: $(cat "$f" 2>/dev/null)"
! grep -qF -e "$ip4" -e "$mac" -e "$hname" "$f" || fail "B1: the marker of a failed phase 2 holds lines of cloud-init: $(cat "$f")"

# More than 32 CPUs: the workqueue mask is written in words of 32 bits.
sysfs; for c in 32 33; do mkdir "$q/sysfs/devices/system/cpu/cpu$c"; done
env Q="$q" PATH="$q/bin:$PATH" SYSFS="$q/sysfs" ISOLATED_CPUS=1-3,33 PIN_CPUS=1-2 NPROC=2 scripts/round2_host_tune.sh > /dev/null 2>&1 || true
[ "$(cat "$q/sysfs/devices/virtual/workqueue/cpumask") $(idle 1) $(idle 2) $(idle 3)" = '00000001,00000001 011 011 000' ] || fail "B15: tune with CPU ranges: $(cat "$q/sysfs/devices/virtual/workqueue/cpumask") $(idle 1) $(idle 2) $(idle 3)"

# B17: one key per trial, trials/<label>/<trial>/<workload>/rep<n>.json. Runs from before the fix have a longer key: collect still brings them.
host; [ -s "$q/host/s3/trials/aws-unpinned/tokio-base/spawn/rep1.json" ] && [ ! -e "$q/host/s3/trials/results" ] || fail "B17: trial keys: $(cd "$q/host/s3" && find trials -type f | tr '\n' ' ')"
old=trials/results/round1/aws-unpinned/tokio-base/spawn/rep1.json; mkdir -p "$(dirname "$q/host/s3/$old")"; echo '{}' > "$q/host/s3/$old"
[ "$(collected 1)" = finished ] && [ -s "$q/col/results/round1/r/host-0/$old" ] || fail "B17: collect lost a trial with the old key"

# B18: the log, which cloud-init copies to the console output, has no bucket name and no run id. Both boots.
leak() { grep -E 's3://|amazonaws|(RESULTS_BUCKET|RUN_ID)=' "$q/host/log" | head -2; }
[ -z "$(leak)" ] || fail "B18: first boot: $(leak)"
# The host's role may only put objects and abort an upload: every call is one local file to one key.
host   # collect, above, logs its own calls
ran '^aws' && ! grep '^aws' "$q/host/cmds" | grep -vqE '^aws s3 cp [^ :]+ s3://b/r/host-0/[^ ]+ --only-show-errors$' || fail "an upload step needs more than PutObject: $(grep '^aws' "$q/host/cmds")"
# A failed upload says which file and what kind of error, and not the bucket, which is in the message of aws.
said() { grep -qE "^round2: upload of $1 failed: $2\$" "$q/host/log" && [ -z "$(leak)" ]; }
for k in STARTED phase1.tgz trials/aws-unpinned/tokio-base/spawn/rep1.json partial.tgz DONE; do
  host FAIL="^aws .*/$k "; said "$k" AccessDenied || fail "failed upload of $k: $(leak) $(why)"
done
host FAIL='^aws .*/DONE' AWS_ERR='Could not connect to the endpoint URL: "https://b.s3.eu-west-1.amazonaws.com/r/host-0/DONE"'
said DONE ConnectionError || fail "failed upload, no connection: $(leak) $(why)"
host FAIL='^aws .*/DONE' AWS_ERR='upload failed: ../x to s3://b/r/host-0/DONE Unable to locate credentials'
said DONE NoCredentials || fail "failed upload, no credentials: $(leak) $(why)"
host FAIL='^aws .*/DONE' AWS_ERR='upload failed: ../x to s3://b/r/host-0/DONE (b) something new'
said DONE 'unknown [(]aws exit 9[)]' || fail "failed upload, unknown error: $(leak) $(why)"
sysfs; host PHASES=2; boot2; [ -z "$(leak)" ] || fail "B18: second boot: $(leak)"

# Rounds 3, 4, 5 and cmp: each has its own trials file and results folder, in both boots, and what comes back goes through collect and the
# real report scripts. The tmp folder of each is the one of the mock host.
cp -R configs "$q/col/"; line3='target/release/async-runtime-latency|tokio-knob|A=1'
for c in 3:round3 4:round4 5:round5 cmp:comparison; do
  r=${c%%:*}; dir=${c#*:}; tf=configs/$dir/trials; UD=$q/ud.$dir; sed "s/ ROUND=1 / ROUND=$r /" "$q/ud.local" > "$UD"
  for w in repo col; do mkdir -p "$q/$w/configs/$dir"; printf '%s\n' "# contrast: tokio-$dir|tokio-base" "tokio-base|$line3" "tokio-$dir|$line3" > "$q/$w/$tf"; done
  [ $r != cmp ] || cp "$q/col/$tf" "$q/col/configs/$dir/aa.trials"   # A7: the A/A file; a stand-in with the same two trials, so the host's rows fit it
  sysfs; host PHASES=2; part1=$(tar tzf "$q/host/s3/phase1.tgz" 2>/dev/null || true); boot2
  done_is 0 && grep -qx "results/$dir/index.csv" <<< "$part1" && [ "$(wc -l < "$q/host/runs")" -eq 2 ] || fail "round $r: two boots: $(why)"
  [ "$(tar xzOf "$q/host/s3/phase2.tgz" "results/$dir/index.csv" 2>/dev/null | grep -cE "^$dir,aws-(un)?pinned,tokio-(base|$dir),")" = 4 ] || fail "round $r: rows of both phases and both of its trials"
  [ -s "$q/host/s3/trials/aws-pinned/tokio-$dir/spawn/rep1.json" ] && tar tzf "$q/host/s3/partial.tgz" | grep -qx "results/$dir/tune.txt\|results/$dir/status.txt" || fail "round $r: trial uploads: $(cd "$q/host/s3" && find . -type f | tr '\n' ' ')"
  printf 'RUN_ID=art2-x\nSTART=1\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=%s\nPHASES=2\n' "$r" > "$q/col/.round2/art2-x.state"
  env Q="$q" PATH="$q/bin:$PATH" RUN_ID=art2-x STATE_DIR=.round2 bash "$q/col/scripts/round2_launch.sh" collect > "$q/col/log" 2>&1 &&
    bash "$q/col/scripts/round2_all.sh" "results/$dir/art2-x" >> "$q/col/log" 2>&1 || fail "round $r: collect and report: $(tail -3 "$q/col/log")"
  for l in aws-unpinned aws-pinned; do grep -q "^| $l | tokio-$dir | tokio-base | spawn | 1/1 " "$q/col/results/$dir/art2-x/report/VERDICTS.md" 2>/dev/null || fail "round $r: $l is not in the report"; done
  # A7: only the comparison has the A/A scoring, in report-aa beside report
  if [ $r = cmp ]; then grep -q "^| aws-pinned | tokio-$dir | tokio-base | spawn | 1/1 " "$q/col/results/$dir/art2-x/report-aa/VERDICTS.md" 2>/dev/null || fail "round cmp: no A/A verdicts in report-aa"
  else [ ! -e "$q/col/results/$dir/art2-x/report-aa" ] || fail "round $r: has a report-aa"; fi
done
# A ROUND the host does not know, or none at all: nothing is measured, the log says why, and the host goes down with DONE.
for r in 7 '' 'cmp2'; do
  UD=$q/ud.odd; sed "s/ ROUND=1 / ROUND=$r /" "$q/ud.local" > "$UD"; host
  done_is 64 && ran '^shutdown -h now$' && ! ran '^(dnf|git|cargo)' && [ ! -s "$q/host/runs" ] && grep -qF "round2: unknown ROUND '$r'" "$q/host/log" || fail "ROUND='$r' on the host: $(why)"
done
UD=""

# A25, the stage rivals: all 27 trials in both boots, then collect and the report. The sweep's list of planned runs (order-<pass>-seed<n>.txt) comes back beside
# index.csv: from it the scorer knows a trial that was planned and failed as a whole, which is NO RESULT and never a missing trial.
UDR=$q/ud.rivals; sed "s/ ROUND=1 WORKLOADS=spawn/ ROUND=rt2 RT2_STAGE=rivals SEED=2/" "$q/ud.local" > "$UDR"
hostr() { sysfs; UD=$UDR; host PHASES=2 "$@"; UD=""; }
RV=$q/col/results/rt2-rivals/art2-x
# report1: collect the mock host as a run of one host and make its report
report1() { rm -rf "$RV"; printf 'RUN_ID=art2-x\nSTART=1\nHOSTS=1\nHOURLY_USD=1\nBUDGET_USD=15\nRESULTS_BUCKET=b\nROUND=rt2\nPHASES=2\nRT2_STAGE=rivals\n' > "$q/col/.round2/art2-x.state"
  env Q="$q" PATH="$q/bin:$PATH" RUN_ID=art2-x STATE_DIR=.round2 bash "$q/col/scripts/round2_launch.sh" collect > "$q/col/log" 2>&1 && again; }
again() { rm -rf "$RV/unpacked"; bash "$q/col/scripts/round2_all.sh" results/rt2-rivals/art2-x >> "$q/col/log" 2>&1; }
cp -R configs "$q/col/"
hostr; runs1=$(wc -l < "$q/host/runs" | tr -d ' '); boot2
done_is 0 && [ "$runs1" = 93 ] && [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 93 ] || fail "A25: two boots of 22 trials in four tests and 5 in one: $runs1 $(why)"
[ "$(tar tzf "$q/host/s3/phase2.tgz" | grep 'order-' | sort)" = "$(printf 'results/rt2-rivals/order-aws-%s-seed2.txt\n' pinned unpinned)" ] ||
  fail "A25: the lists of planned runs are not in phase2.tgz: $(tar tzf "$q/host/s3/phase2.tgz" | grep order- | tr '\n' ' ')"
report1 || fail "A25: collect and report: $(tail -3 "$q/col/log")"
grep -q '^## Both passes: rt2 against each runtime (A25, point 3)' "$RV/report/VERDICTS.md" 2>/dev/null && [ -s "$RV/report/RT2.md" ] && [ -s "$RV/report/PERCENTILES.md" ] && [ -s "$RV/report-aa/VERDICTS.md" ] || fail "A25: the report has no summary over both passes, or a part of it is missing"
# without the lists the report stops before any verdict, and says which one is missing
for l in unpinned pinned; do
  report1 || true; [ -e "$RV/host-0/phase2.tgz" ] || fail "A25: no phase2.tgz of the host"
  rm -rf "$q/cut" "$RV/report"; mkdir "$q/cut"; tar xzf "$RV/host-0/phase2.tgz" -C "$q/cut"; rm -f "$q/cut/results/rt2-rivals/order-aws-$l-seed2.txt"; tar czf "$RV/host-0/phase2.tgz" -C "$q/cut" results
  ! again && [ ! -e "$RV/report/VERDICTS.md" ] && grep -q "^error: host-0: phase2.tgz has no order-aws-$l-seed\*.txt beside its index.csv" "$q/col/log" || fail "A25: a report without the list of the $l pass: $(tail -2 "$q/col/log")"
done
# a trial of which every run failed is still in the lists: the report is made, and its runtime has no result
hostr FAIL_KNOBS='"awake":"helper"'; boot2 FAIL_KNOBS='"awake":"helper"'; tar xzOf "$q/host/s3/phase2.tgz" results/rt2-rivals/index.csv > "$q/rows" || true
done_is 0 && [ "$(grep -c '^rt2-rivals,' "$q/rows")" = 178 ] && ! grep -q ',smol-spin-helper,' "$q/rows" && [ "$(grep -c '^FAILED smol-spin-helper/' "$q/host/s3/DONE")" = 8 ] || fail "A25: the failed trial has rows: $(why)"
report1 && [ "$(sed -n '/^### rt2-base/,/^### rt2-park/p' "$RV/report/VERDICTS.md" | grep -cE '^\| (spawn|wake|timer1ms|echo64) \| smol \| NO RESULT \|.*smol-spin-helper')" = 4 ] || fail "A25: a trial that failed as a whole: $(tail -2 "$q/col/log")"
# Hosts of two launches, or a host in the folder of another one, get no verdict: the scorer reads the env.txt that came back.
for l in 's/^run_id=.*//' 's/^host_index=0$/host_index=1/'; do
  report1 || true; rm -rf "$q/cut" "$RV/report"; mkdir "$q/cut"; tar xzf "$RV/host-0/phase2.tgz" -C "$q/cut"; e=$q/cut/results/rt2-rivals/env.txt
  sed "$l" "$e" > "$q/env"; ! cmp -s "$q/env" "$e" || fail "A25: env.txt has no line for $l"; cp "$q/env" "$e"; tar czf "$RV/host-0/phase2.tgz" -C "$q/cut" results
  ! again && [ ! -e "$RV/report/VERDICTS.md" ] && grep -q '^error: host-0: its env.txt .*No decision' "$q/col/log" || fail "A25: a report with env.txt changed by $l: $(tail -2 "$q/col/log")"
done
# The sweep ends itself 300 s before the deadline, in either boot: exit 8, and what was measured until then is in the bucket. Each run may take 1 + 10 + 15 + 5 s here
# (the grace of 15 s is that of this stage) and takes 10, so from 491 s before the deadline the 17th run is the last one that may start, and it has not a second to spare.
late="NOW=9999999508 RUN_TAKES=10 MEASURE_S=10 MEASURE_S_timer1ms=10"
early_end() { # <pass> <runs of it> <rows in all>
  done_is 8 && ran '^shutdown -h now$' && ! ran '^reboot' && [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = "$2" ] && [ ! -e "$q/host/s3/phase2.tgz" ] && grep -q '^STOPPED before .*: it may take 26s and 5s more' "$q/host/s3/DONE" || fail "A25: the end before the deadline, $1: $(why)"
  local a; for a in results partial; do [ "$(tar xzOf "$q/host/s3/$a.tgz" results/rt2-rivals/index.csv | tail -n +2 | wc -l | tr -d ' ')" = "$3" ] || fail "A25: the end before the deadline, $1: $a.tgz does not have the $3 rows"; done
  [ "$(find "$q/host/s3/trials/$1" -name 'rep*.json' | wc -l | tr -d ' ')" = "$2" ] || fail "A25: the end before the deadline, $1: not every record is in the bucket"
}
hostr $late; early_end aws-unpinned 17 17; [ ! -e "$q/host/s3/phase1.tgz" ] || fail "A25: a first pass that was not finished left phase1.tgz"
hostr; boot2 $late; early_end aws-pinned 17 110
# A29, the stage helpers: its five trials in three tests in both boots, from one build, and round2_all.sh hands what came back to its own scorer. One repeat on one
# host is far too little, so the scorer reads every row, finds the settings registered, and gives no result.
UDH=$q/ud.helpers; sed 's/ ROUND=1 WORKLOADS=spawn/ ROUND=rt2 RT2_STAGE=helpers SEED=4 WORKLOADS="spawn wake echo64"/' "$q/ud.local" > "$UDH"
hosth() { sysfs; UD=$UDH; host PHASES=2 "$@"; UD=""; }
hosth; runs1=$(wc -l < "$q/host/runs" | tr -d ' '); boot2
done_is 0 && [ "$runs1" = 15 ] && [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 15 ] || fail "A29: two boots of five trials in three tests: $runs1 $(why)"
[ "$(tar tzf "$q/host/s3/phase2.tgz" | grep 'order-' | sort)" = "$(printf 'results/rt2-helpers/order-aws-%s-seed4.txt\n' pinned unpinned)" ] || fail "A29: the lists of planned runs are not in phase2.tgz"
HV=$q/helpers; rm -rf "$HV"; mkdir -p "$HV/host-0"; cp "$q"/host/s3/phase[12].tgz "$HV/host-0/"; echo 1 > "$HV/hosts_launched"
rc=0; bash scripts/round2_all.sh "$HV" > "$q/col/log" 2>&1 || rc=$?
[ $rc = 1 ] && grep -q '^NO RESULT: 90 of 90 cells ' "$HV/report/HELPERS.md" 2>/dev/null && [ "$(grep -c '^- host-0, .*: 1 good runs$' "$HV/report/HELPERS.md")" = 30 ] && [ ! -e "$HV/report/VERDICTS.md" ] ||
  fail "A29: the report of what the host sent: exit $rc, $(tail -2 "$q/col/log")"
# The same early end as in rivals: from 371 s before the deadline the 5th run is the last one that may start, and it has not a second to spare.
hosth NOW=9999999628 RUN_TAKES=10 MEASURE_S=10
done_is 8 && ran '^shutdown -h now$' && ! ran '^reboot' && [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 5 ] && [ ! -e "$q/host/s3/phase1.tgz" ] && grep -q '^STOPPED before .*: it may take 26s and 5s more' "$q/host/s3/DONE" ||
  fail "A29: the end before the deadline: $(why)"
# the other stages have no such end
host NOW=9999999990; done_is 0 && [ "$(wc -l < "$q/host/runs")" -eq 2 ] || fail "another stage ends itself before the deadline: $(why)"

# A24, the stage main: two commits of rt2 on one host. Every record names the commit and the sha256 of the binary that made it, and a
# host with another binary than it built ends there.
OLD=$(sed -n 's/^before=//p' scripts/before_after_build.sh 2>/dev/null || true); NEW=$(sed -n 's/^after=//p' scripts/before_after_build.sh 2>/dev/null || true)
[[ "$OLD$NEW" =~ ^[0-9a-f]{80}$ && "$OLD" != "$NEW" ]] || fail "A24: the build script does not name two commits"
UDM=$q/ud.main; sed "s/ ROUND=1 / ROUND=rt2 RT2_STAGE=main /" "$q/ud.local" > "$UDM"
UDT=$q/ud.tmain; sed "s/ ROUND=1 WORKLOADS=spawn/ ROUND=tput TPUT_STAGE=main WORKLOADS=echo64r/" "$q/ud.local" > "$UDT"
for ((c=0; c<16; c++)); do mkdir -p "$q/sys16/cpu$c/topology"; echo "$((c%8)),$((c%8+8))" > "$q/sys16/cpu$c/topology/thread_siblings_list"; done
hostm() { UD=$UDM; host PHASES=2 "$@"; UD=""; }
hostt() { UD=$UDT; host SYSFS_CPU="$q/sys16" "$@"; UD=""; }
nruns() { wc -l < "$q/host/runs" | tr -d ' '; }
sha() { sha256sum "$q/host/opt/b/target/release-$1/async-runtime-latency" | cut -d' ' -f1; }
# rows of the index as "<version> <commit> <sha256>", each kind once, with their number; the columns are counted from the end, because the settings hold commas
kinds() { tar xzOf "$q/host/s3/$1" results/rt2-main/index.csv 2>/dev/null | awk -F, 'NR>1 {split($3, v, "-"); print v[1], $(NF-6), $(NF-3)}' | sort | uniq -c | awk '{$1=$1; print}'; }
ended() { done_is "$1" && ran '^shutdown -h now$' && [ ! -e "$q/host/s3/phase$2.tgz" ]; }
sysfs; hostm
want="4 after $NEW $(sha after 2>/dev/null || true)
3 before $OLD $(sha before 2>/dev/null || true)"
[ "$(nruns)" = 7 ] && [ "$(kinds phase1.tgz)" = "$want" ] && [ "$(sha before)" != "$(sha after)" ] || fail "A24: first boot: $(kinds phase1.tgz) $(why)"
for v in before:$OLD after:$NEW; do grep -qx "# built from ${v#*:}" "$q/host/opt/b/target/release-${v%:*}/async-runtime-latency" 2>/dev/null || fail "A24: release-${v%:*} is not built from ${v#*:}"; done
pairf="target/release-before/async-runtime-latency|$OLD|$(sha before 2>/dev/null || true)
target/release-after/async-runtime-latency|$NEW|$(sha after 2>/dev/null || true)"
[ "$(tar xzOf "$q/host/s3/phase1.tgz" results/rt2-main/binaries.txt 2>/dev/null)" = "$pairf" ] || fail "A24: binaries.txt does not hold both"
[ "$(tar xzOf "$q/host/s3/phase1.tgz" results/rt2-main/env.txt 2>/dev/null | grep -F 'target/release-')" = "$pairf" ] || fail "A24: env.txt does not hold both binaries"
[ "$(grep -c '^cargo build --release --locked --features mini-knob,rt2 --target-dir ' "$q/host/cmds")" = 2 ] && [ "$(grep -c '^cargo' "$q/host/cmds")" = 2 ] || fail "A24: not two builds with the same features: $(grep '^cargo' "$q/host/cmds")"
boot2
want="8 after $NEW $(sha after 2>/dev/null || true)
6 before $OLD $(sha before 2>/dev/null || true)"
done_is 0 && [ "$(nruns)" = 7 ] && ! ran '^cargo' && [ "$(kinds phase2.tgz)" = "$want" ] || fail "A24: second boot: $(kinds phase2.tgz) $(why)"
# A27: more repeats of wake than of the other tests, in both boots, from the one line that the launcher writes above the script
sed 's/ WORKLOADS=spawn/ WORKLOADS="spawn wake" REPS_wake=2/' "$UDM" > "$q/ud.wake"; keep=$UDM; UDM=$q/ud.wake; sysfs; hostm
reps() { tar xzOf "$q/host/s3/$1" results/rt2-main/index.csv 2>/dev/null | awk -F, 'NR>1 {print $2, $5, $6}' | sort | uniq -c | awk '{$1=$1; print}' | tr '\n' ,; }
one="7 aws-unpinned spawn 1,7 aws-unpinned wake 1,7 aws-unpinned wake 2,"
[ "$(reps phase1.tgz)" = "$one" ] || fail "A27: first boot: $(reps phase1.tgz) $(why)"
boot2; done_is 0 && [ "$(reps phase2.tgz)" = "${one//un}$one" ] || fail "A27: second boot: $(reps phase2.tgz) $(why)"
UDM=$keep
hostt
rows() { tar xzOf "$q/host/s3/phase1.tgz" results/throughput/host-0.jsonl 2>/dev/null | python3 -c 'import json,sys
for d in sorted((json.loads(l) for l in sys.stdin), key=lambda d: d["trial"]): print(d["trial"], d.get("rep"), d.get("commit"), d.get("bin_sha256"), d["built"] == d.get("commit"))'; }
S0=$(sha before 2>/dev/null || true) S1=$(sha after 2>/dev/null || true)
done_is 0 && [ "$(nruns)" = 4 ] && [ "$(rows)" = "after-park 1 $NEW $S1 True
after-spin 1 $NEW $S1 True
before-park 1 $OLD $S0 True
before-spin 1 $OLD $S0 True" ] || fail "A24: throughput host: $(rows) $(why)"
for h in hostm hostt; do
  $h FAIL='^cargo .*build-after'; ended 9 1 && [ "$(nruns)" = 0 ] || fail "A24: $h: a failed second build: $(why)"
  $h FAIL='^cargo .*build-before'; ended 9 1 && [ "$(nruns)" = 0 ] || fail "A24: $h: a failed first build: $(why)"
  $h EQUAL=1; ended 65 1 && [ "$(nruns)" = 0 ] && grep -q 'the same binary' "$q/host/log" || fail "A24: $h: two equal binaries were measured: $(why)"
  $h WRONG_HEAD=$OLD; ended 65 1 && [ "$(nruns)" = 0 ] && grep -q 'is not at' "$q/host/log" || fail "A24: $h: a checkout at another commit was built: $(why)"
  $h DIRTY=' M src/rt2/mod.rs'; ended 65 1 && [ "$(nruns)" = 0 ] && ! ran '^cargo' || fail "A24: $h: a changed checkout was built: $(why)"
  $h SWAP=2; ended 5 1 && [ "$(nruns)" = 2 ] && grep -q 'is not the binary' "$q/host/log" && grep -q '^FAILED .*(another binary)' "$q/host/s3/DONE" || fail "A24: $h: a swapped binary was measured: $(why)"
done
sysfs; hostm
for v in before after; do echo "# other" >> "$q/host/opt/b/target/release-$v/async-runtime-latency"; done
boot2; ended 5 2 && [ "$(nruns)" = 0 ] || fail "A24: a binary changed between the boots was measured: $(why)"
sysfs; hostm; rm "$q/host/opt/b/results/rt2-main/binaries.txt"; boot2; ended 5 2 && [ "$(nruns)" = 0 ] || fail "A24: measured without the list of binaries: $(why)"
# a trials file that gives a version the binary of the other, or one that is not of the pair, or that holds one version only
for c in 'hostm rt2 s/release-after/release-before/' 'hostm rt2 s/release-before/release/' 'hostt throughput s/release-before/release-after/' 'hostm rt2 /^before-/d' 'hostt throughput /^after-/d'; do
  read -r h d e <<< "$c"; cp "$q/repo/configs/$d/main.trials" "$q/keep"; sed "$e" "$q/keep" > "$q/repo/configs/$d/main.trials"
  $h; cp "$q/keep" "$q/repo/configs/$d/main.trials"
  ended 64 1 && [ "$(nruns)" = 0 ] && ! ran '^cargo' || fail "A24: $c: $(why)"
done

# A26, the stage options: one build of the launched commit, which holds the servers of all 16 trials, and nothing of the pair of A24.
UDO=$q/ud.options; sed "s/ ROUND=1 WORKLOADS=spawn/ ROUND=tput TPUT_STAGE=options WORKLOADS=echo64r/" "$q/ud.local" > "$UDO"
hosto() { UD=$UDO; host SYSFS_CPU="$q/sys16" "$@"; UD=""; }
hosto
done_is 0 && ran '^shutdown -h now$' && [ "$(nruns)" = 16 ] && [ "$(grep '^cargo' "$q/host/cmds")" = "cargo build --release --locked --features mini-knob,rt2,floor" ] || fail "A26: host: $(grep '^cargo' "$q/host/cmds") $(why)"
trials() { sed -n 's/^\([a-z0-9-]*\)|.*/\1/p' "$q/repo/configs/throughput/options.trials" | sort; }
[ "$(rows | cut -d' ' -f1)" = "$(trials)" ] && [ "$(trials | wc -l | tr -d ' ')" = 16 ] || fail "A26: the host file does not hold each trial once: $(rows)"
! grep -qF "${OLD:0:8}" "$q/host/cmds" || fail "A26: the old commit of A24 was used"
hosto FAIL='^cargo'; ended 9 1 && [ "$(nruns)" = 0 ] || fail "A26: a failed build: $(why)"
# Two rounds. A round without a good run of a trial that the floor needs ends the host; one without another trial does not.
sed "s/ RUNS=1 / RUNS=2 /" "$UDO" > "$UDO.2"; UDO=$UDO.2
reps() { tar xzOf "$q/host/s3/$1" results/throughput/host-0.jsonl | python3 -c 'import json, sys; from collections import Counter; print(*(f"{r}:{n}" for r, n in sorted(Counter(json.loads(l)["rep"] for l in sys.stdin).items())))'; }
hosto; done_is 0 && [ "$(nruns)" = 32 ] && [ "$(reps phase1.tgz)" = "1:16 2:16" ] || fail "A26: two rounds: $(why)"
hosto FAIL='^taskset .* smol echo64r'; done_is 6 && ran '^shutdown -h now$' && [ "$(nruns)" = 14 ] && grep -qx 'STOPPED after round 1: no good run of smol-final in it' "$q/host/s3/DONE" || fail "A26: went on without a floor: $(why)"
hosto FAIL='^taskset .* tokio echo64r'; done_is 0 && [ "$(nruns)" = 30 ] || fail "A26: stopped for a trial that the floor does not need: $(why)"
# The deadline in the second round: DONE says 143, the run that it ended is no failed run, and the records so far are there with their round.
hosto CUT=trial20; done_is 143 && ! grep -q FAILED "$q/host/s3/DONE" && [ "$(reps results.tgz)" = "1:16 2:3" ] || fail "A26: cut off: $(cat "$q/host/s3/DONE") $(why)"

# A28, the stage joined: the build of A26, five steps a run in one line, and the same ways to end.
UDJ=$q/ud.joined; sed "s/ RUNS=1 / RUNS=2 /; s/ ROUND=1 WORKLOADS=spawn/ ROUND=tput TPUT_STAGE=joined WORKLOADS=echo64r/" "$q/ud.local" > "$UDJ"
hostj() { UD=$UDJ; host SYSFS_CPU="$q/sys16" "$@"; UD=""; }
hostj
done_is 0 && ran '^shutdown -h now$' && [ "$(nruns)" = 80 ] && [ "$(reps phase1.tgz)" = "1:8 2:8" ] && [ "$(grep '^cargo' "$q/host/cmds")" = "cargo build --release --locked --features mini-knob,rt2,floor" ] || fail "A28: host: $(grep '^cargo' "$q/host/cmds") $(why)"
[ "$(find "$q/host/s3" -path '*/trials/*' -name 'rep*.json' | wc -l | tr -d ' ')" = 16 ] && [ "$(find "$q/host/s3" -path '*/trials/*' -name 'rep*.json' -exec cat {} + | wc -l | tr -d ' ')" = 80 ] || fail "A28: the bucket does not have the five steps of each run"
hostj FAIL='^cargo'; ended 9 1 && [ "$(nruns)" = 0 ] || fail "A28: a failed build: $(why)"
hostj FAIL='^taskset .* smol-buffered echo64r'; done_is 6 && ran '^shutdown -h now$' && [ "$(nruns)" = 30 ] && grep -qE '^STOPPED after round 1: no rate left \(350000 lost by smol-buffered(-twin)? in round 1, 500000 .*, 950000 lost by smol-buffered(-twin)? in round 1\)$' "$q/host/s3/DONE" || fail "A28: went on without a floor: $(why)"
hostj FAIL='^taskset .* tokio-joined echo64r'; done_is 0 && [ "$(nruns)" = 70 ] || fail "A28: stopped for a trial that the floor does not need: $(why)"
hostj CUT=trial58; done_is 143 && ! grep -q FAILED "$q/host/s3/DONE" && [ "$(reps results.tgz)" = "1:8 2:3" ] || fail "A28: cut off: $(cat "$q/host/s3/DONE") $(why)"

# A24: the runs of the two versions are mixed. Each repeat is a block that holds every cell once, the runs go in the order of the file, and
# over the pairs of a host the old version comes first in 20 to 80%.
M=$q/mix; mkdir -p "$M"; cp -R scripts configs "$M/"
for v in before:$OLD after:$NEW; do d=$M/target/release-${v%:*}; mkdir -p "$d"; { cat "$q/fakebin"; echo "# built from ${v#*:}"; } > "$d/async-runtime-latency"; chmod +x "$d/async-runtime-latency"
  echo "target/release-${v%:*}/async-runtime-latency|${v#*:}|$(sha256sum "$d/async-runtime-latency" | cut -d' ' -f1)" >> "$M/binaries.txt"; done
cat > "$q/mixed.py" <<'P'
import csv, json, re, sys
order, ran, cells, reps = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
rows = [l.rstrip("\n").split("|") for l in open(order)]
rows = [(r[0], r[4], int(r[5])) for r in rows]
if ran.endswith(".csv"): got = [(r["trial"], r["workload"], int(r["rep"])) for r in csv.DictReader(open(ran))]
else: got = [(d["trial"], "echo64r", d["rep"]) for d in map(json.loads, open(ran))]
if got != rows: sys.exit("the runs did not go in the order of the file")
if len(rows) != cells * reps: sys.exit(f"{len(rows)} runs, not {cells * reps}")
first = pairs = 0
for i in range(reps):
    block = rows[i * cells:(i + 1) * cells]
    if {r for _, _, r in block} != {i + 1} or len({b[:2] for b in block}) != cells: sys.exit(f"block {i + 1} does not hold every cell once")
    at = {b[:2]: n for n, b in enumerate(block)}
    for (t, wl), n in at.items():
        if t.startswith("before-"):
            pairs += 1; first += n < at[t.replace("before", "after"), wl]
if not 0.2 <= first / pairs <= 0.8: sys.exit(f"the old version came first in {first} of {pairs} pairs")
P
mix() { env Q="$q" PATH="$q/bin:$PATH" SYSFS_CPU="$q/sys16" BINARIES=binaries.txt "$@" > "$q/mix.log" 2>&1; }
: > "$q/host/runs"
for s in 1 2 3; do
  (cd "$M"; mix TRIALS=configs/rt2/main.trials LABEL=aws-unpinned VERSION=m$s REPS=12 SEED=$s WORKLOADS="spawn wake" scripts/knob_sweep.sh) || fail "A24: sweep with seed $s: $(tail -2 "$q/mix.log")"
  python3 "$q/mixed.py" "$M/results/m$s/order-aws-unpinned-seed$s.txt" "$M/results/m$s/index.csv" 14 12 || fail "A24: the sweep with seed $s is not mixed"
done
# A27: wake has blocks of its own after the others, and REPS_<workload> changes no other test
(cd "$M"; mix TRIALS=configs/rt2/main.trials LABEL=aws-unpinned VERSION=m27 REPS=3 REPS_wake=5 REPS_t2o_burst=1 WORKLOADS="spawn wake t2o-burst" scripts/knob_sweep.sh) || fail "A27: sweep: $(tail -2 "$q/mix.log")"
[ "$(awk -F'|' '{print $6, $5}' "$M/results/m27/order-aws-unpinned-seed1.txt" | sort | uniq -c | awk '{$1=$1; print}' | tr '\n' ,)" = "7 1 spawn,7 1 t2o-burst,7 1 wake,7 2 spawn,7 2 wake,7 3 spawn,7 3 wake,7 4 wake,7 5 wake," ] &&
  cut -d'|' -f6 "$M/results/m27/order-aws-unpinned-seed1.txt" | sort -nc && [ "$(wc -l < "$M/results/m27/index.csv" | tr -d ' ')" = 64 ] || fail "A27: the repeats of the sweep"
for s in 1 2; do
  (cd "$M"; mix ROUND_DIR=t$s HOST_INDEX=0 TPUT_STAGE=main WORKLOADS=echo64r RUNS=20 SEED=$s TRIALS_FILE=configs/throughput/main.trials scripts/round2_tput_run.sh) || fail "A24: throughput with seed $s: $(tail -2 "$q/mix.log")"
  python3 "$q/mixed.py" "$M/results/t$s/order-tput-seed$s.txt" "$M/results/t$s/host-0.jsonl" 4 20 || fail "A24: throughput with seed $s is not mixed"
done
rc=0; (cd "$M"; env Q="$q" PATH="$q/bin:$PATH" SYSFS_CPU="$q/sys16" ROUND_DIR=t9 HOST_INDEX=0 TPUT_STAGE=main WORKLOADS=echo64r RUNS=1 TRIALS_FILE=configs/throughput/main.trials scripts/round2_tput_run.sh) > "$q/mix.log" 2>&1 || rc=$?
[ $rc = 64 ] && [ ! -e "$M/results/t9" ] || fail "A24: throughput of the stage main without the list of binaries: exit $rc"

# B4: a hung binary is stopped and recorded, also one that ignores SIGTERM, and the sweep goes on. Real sleep and timeout here.
printf '#!/bin/bash\n[ "$1" != deaf ] || trap "" TERM\n[ "$1" = good ] || exec sleep 20\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":4}" > "$5"\n' > "$q/hang"; chmod +x "$q/hang"
printf 'h|%s|hung|\nd|%s|deaf|\ng|%s|good|\n' "$q/hang" "$q/hang" "$q/hang" > "$q/trials"
SECONDS=0
TRIALS="$q/trials" LABEL=t RESULTS="$q/res" WORKLOADS=spawn REPS=1 WARMUP_S=0 MEASURE_S=1 TRIAL_GRACE_S=1 scripts/knob_sweep.sh > "$q/sweep.log" 2>&1 || fail "B4: sweep exit $?"
# d is the one that ignores SIGTERM: after SIGKILL, timeout --foreground gives 137 on the Mac and 124 on the Linux check host
[ $SECONDS -lt 18 ] || fail "B4: the sweep waited ${SECONDS}s for hung trials"
grep -qx 'FAILED h/spawn/rep1 (stopped after 2s)' "$q/res/v1/status-t.txt" && grep -qxE 'FAILED d/spawn/rep1 [(](stopped after 2s|killed: over 2s, or out of memory)[)]' "$q/res/v1/status-t.txt" || fail "B4: status: $(cat "$q/res/v1/status-t.txt")"
[ "$(grep -c '^v1,t,g,' "$q/res/v1/index.csv")" = 1 ] && [ "$(wc -l < "$q/res/v1/index.csv")" -eq 2 ] || fail "B4: index: $(cat "$q/res/v1/index.csv")"

[ "$bad" = 0 ] || exit 1
echo ok

# round2_user_data.sh with ROUND=next on a mock host: the passes of configs/screening-next/passes run in order, each with only the
# settings it names, and a failed tune or sweep ends in DONE with its exit status (docs/screening-next-registration.md).
# Same mock host as round2_host_failures.sh: the script under test runs as a copy with every path moved under $q and every system
# command a stub; the checks before the first run stop the test if either is not so. The passes file here is a fixture of five passes.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/r2next.XXXXXX"); trap 'rm -rf "$q"' EXIT
bad=0; fail() { echo "FAIL: $*" >&2; bad=1; }
die() { echo "STOP: $*" >&2; exit 1; }

mkdir -p "$q/bin" "$q/repo"; cp -R scripts configs "$q/repo/"
sn="$q/repo/configs/screening-next"; mkdir -p "$sn"
B=target/release/async-runtime-latency
printf '%s\n' "tokio-a|$B|tokio-knob|" > "$sn/screening.trials"
printf '%s\n' "compio-a|$B|compio-knob|" > "$sn/compio-event-interval.trials"
printf '%s\n' "glommio-a|$B|glommio-knob|" > "$sn/glommio-preempt.trials"
printf '%s\n' "tokio-base|$B|tokio-knob|" "smol-base|$B|smol|" > "$sn/idle-only.trials"
cat > "$sn/passes" <<'P'
aws-next-tokio|configs/screening-next/screening.trials|spawn wake timer1ms echo64|
aws-next-compio|configs/screening-next/compio-event-interval.trials|spawn|
aws-next-glommio|configs/screening-next/glommio-preempt.trials|echo64|TRIAL_GRACE_S=15
aws-unpinned|configs/screening-next/idle-only.trials|spawn wake timer1ms echo64|
aws-idleonly|configs/screening-next/idle-only.trials|spawn wake timer1ms echo64|TUNE_ONLY=idle
P
cp "$sn/passes" "$q/passes.good"
for c in 0 1 2 3; do mkdir -p "$q/sys/cpu$c/topology"; echo "$((c%2)),$((c%2+2))" > "$q/sys/cpu$c/topology/thread_siblings_list"; done

# Stubs. Each logs one line to cmds. FAIL is a pattern of calls that fail.
STUBS="aws shutdown reboot grubby systemctl dnf curl git cargo rustc date sleep logger tee tar sudo poweroff halt init taskset nproc sync"
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|tee|logger|tar|nproc) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || { [ "$me" != aws ] || echo "upload failed: An error occurred (AccessDenied) when calling the PutObject operation" >&2; exit 9; }
case $me in
  aws) [ "$1 $2" = "s3 cp" ] || exit 9
    k=${4#s3://b/r/host-0/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k" ;;
  curl) echo : ;;
  date) [ "$1" = -d ] && echo 9999999999 || echo 9999990000 ;;
  taskset) shift 2; exec "$@" ;;
  nproc) echo "${NPROC:-4}" ;;
  tee) cat ;;
  tar) exec "$TAR" "$@" ;;
  logger) cat > /dev/null ;;
  git) case $1 in
    clone) cp -R "$Q/repo" "$3"; echo default-branch > "$H/head" ;;
    checkout) echo "$2" > "$H/head" ;;
    rev-parse) cat "$H/head" ;;
  esac ;;
  cargo) d=target/release; [[ "$*" != *mm-build* ]] || d=target/mm-build/release
    mkdir -p $d; cp "$Q/fakebin" $d/async-runtime-latency ;;
esac
S
TAR=$(command -v tar); export TAR
# The measured binary logs, for every run: the output path (it holds the label), the settings it was given, whether tune.txt was there
# and whether the idle state of CPU 0 was off. HANG is a runtime that does not come back (a real sleep: the sleep stub is not used).
cat > "$q/fakebin" <<'B'
#!/bin/bash
idle=$(cat "$SYSFS/devices/system/cpu/cpu0/cpuidle/state1/disable")
echo "$5 grace=${TRIAL_GRACE_S:-unset} tune_only=${TUNE_ONLY:-unset} pin=${PIN_CPUS:-unset} tune_file=$([ -e results/screening-next/tune.txt ] && echo yes || echo no) idle_off=$idle" >> "$Q/host/runs"
[ "$1" != "${HANG:-}" ] || exec /bin/sleep 30
echo '{"p50":1,"p99":2,"p999":3,"count":9}' > "$5"
B
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done

# The launcher's header, then the script with its absolute paths moved under $q/host.
{ echo '#!/bin/bash'; echo 'export RUN_ID=r RUNS=1 GIT_SHA=abc RESULTS_BUCKET=b MAX_RUN_MIN=30 RUST_VERSION=1.88.0 HOST_INDEX=0 ROUND=next PHASES=1 WORKLOADS=spawn'
  tail -n +2 scripts/round2_user_data.sh; } > "$q/ud"
paths='/tmp/ /opt /var/lib/ /usr/local/bin/ /etc/ /root /dev/console'
sedargs=(); for p in $paths; do sedargs+=(-e "s#(^|[^A-Za-z0-9_./-])$p#\\1@H@$p#g"); done
sed -E "${sedargs[@]}" "$q/ud" | sed "s#@H@#$q/host#g" > "$q/ud.local"
left=$(tail -n +2 "$q/ud.local" | sed "s#$q##g" | grep -v '^ *#' | grep -oE '(^|[ "=>])/(tmp|opt|var|usr|etc|root|dev|sbin|bin)[^ ";]*' | grep -vE '/dev/null|/bin/bash' || true)
[ -z "$left" ] || die "paths not moved to the mock host: $left"
for c in $STUBS; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || die "$c is not the stub"; done

sysfs() {
  rm -rf "$q/sysfs"; mkdir -p "$q"/sysfs/{devices/virtual/workqueue,devices/system,fs/cgroup/bench.slice}; cp -R "$q/sys" "$q/sysfs/devices/system/cpu"
  for c in 0 1 2 3; do for s in 0 1 2; do mkdir -p "$q/sysfs/devices/system/cpu/cpu$c/cpuidle/state$s"; echo 0 > "$q/sysfs/devices/system/cpu/cpu$c/cpuidle/state$s/disable"; done; done
}
# host [VAR=value...]: one boot on an empty mock host; leaves cmds, runs, s3/ and log.
host() {
  sysfs; rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,usr/local/bin,etc/systemd/system,root/.cargo,dev,s3}
  echo : > "$q/host/root/.cargo/env"; : > "$q/host/cmds"; : > "$q/host/runs"
  (cd "$q/host"; set -m; env Q="$q" SYSFS="$q/sysfs" PATH="$q/bin:$PATH" "$@" sh -c 'echo $$ > pgid; exec bash "$0"' "$q/ud.local" < /dev/null > "$q/host/log" 2>&1 &
    wait $!) 2>/dev/null || true
}
ran() { grep -Eq "$1" "$q/host/cmds"; }
done_is() { [ "$(head -1 "$q/host/s3/DONE" 2>/dev/null)" = "exit=$1" ]; }
why() { echo "DONE='$(head -1 "$q/host/s3/DONE" 2>/dev/null)' runs=$(wc -l < "$q/host/runs" | tr -d ' ') log: $(tail -2 "$q/host/log")"; }
inpack() { tar xzOf "$q/host/s3/$1" "results/screening-next/$2" 2>/dev/null; }
# label of each run, in the order they ran, one per pass
labels() { sed -E 's#^[^ ]*/screening-next/(aws-[a-z-]+)/.*#\1#; s# .*##' "$q/host/runs" | uniq | tr '\n' ' '; }
# the runs of one pass
pass() { grep "/screening-next/$1/" "$q/host/runs"; }

# A good boot.
host
done_is 0 && ran '^shutdown -h now$' && [ -s "$q/host/s3/phase1.tgz" ] || die "mock host does not work: $(why)"

[ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 22 ] || fail "runs: want 22 (4+1+1+8+8), got $(wc -l < "$q/host/runs"): $(why)"
want='aws-next-tokio aws-next-compio aws-next-glommio aws-unpinned aws-idleonly '
[ "$(labels)" = "$want" ] || fail "passes are not in order: '$(labels)'"

# TRIAL_GRACE_S=15 reaches only the glommio pass.
[ "$(grep -c 'grace=15 ' "$q/host/runs")" = 1 ] && pass aws-next-glommio | grep -q 'grace=15 ' || fail "TRIAL_GRACE_S=15 is not in the glommio pass alone: $(grep -c 'grace=15 ' "$q/host/runs") runs have it"
[ "$(grep -c 'grace=unset ' "$q/host/runs")" = 21 ] || fail "TRIAL_GRACE_S leaked into another pass"

# TUNE_ONLY is only the tune's: no run sees it. PIN_CPUS is never passed to knob_sweep.sh, and nothing is pinned.
! grep -q 'tune_only=idle' "$q/host/runs" || fail "TUNE_ONLY=idle reached the measured binary"
! grep -qv 'pin=unset' "$q/host/runs" || fail "PIN_CPUS reached knob_sweep.sh: $(grep -v 'pin=unset' "$q/host/runs" | head -1)"
! ran '^taskset' || fail "something was pinned: $(grep '^taskset' "$q/host/cmds" | head -1)"

# tune.txt, and the idle states, appear only before the idle-only pass starts.
[ "$(grep -c 'tune_file=yes' "$q/host/runs")" = 8 ] && [ "$(pass aws-idleonly | grep -c 'tune_file=yes')" = 8 ] || fail "tune.txt before the idle-only pass: $(grep 'tune_file=yes' "$q/host/runs" | grep -v aws-idleonly | head -1)"
[ "$(grep -c 'idle_off=1$' "$q/host/runs")" = 8 ] && [ "$(pass aws-idleonly | grep -c 'idle_off=1$')" = 8 ] || fail "idle states were off before the idle-only pass"
t=$(inpack phase1.tgz tune.txt | tr '\n' ';' || true)
[ "$t" = 'tune_exit=0;tune_only=idle;isolated_cpus=0-3;pinned_cpus=0-3;partition=unreadable;effective_cpus=unreadable;workqueue_cpumask=unreadable;idle_states_off=8 of 8 on the pinned CPUs;governors=none;' ] \
  || fail "tune.txt: '$t'"
[ -z "$(inpack phase1.tgz status.txt | grep '^FAILED' || true)" ] || fail "a good boot has FAILED runs"
for k in aws-next-tokio/tokio-a/spawn aws-idleonly/smol-base/echo64; do [ -s "$q/host/s3/trials/$k/rep1.json" ] || fail "no upload of $k"; done

# A hung run is stopped after warm-up + measure + grace, recorded as FAILED, and the passes go on.
host HANG=glommio-knob WARMUP_S=0 MEASURE_S=1
s=$(inpack phase1.tgz status.txt || true)
grep -qx 'FAILED glommio-a/echo64/rep1 (stopped after 16s)' <<< "$s" || fail "a hung run is not recorded as FAILED: '$s'"
[ "$(labels)" = "$want" ] && done_is 0 || fail "the passes did not go on after a hang: $(why)"

# A failed tune stops the host with its exit status. A stand-in for the tune, with its status 7, in the clone only.
cp "$q/repo/scripts/round2_host_tune.sh" "$q/tune.keep"; printf '#!/bin/bash\nexit 7\n' > "$q/repo/scripts/round2_host_tune.sh"
host
cp "$q/tune.keep" "$q/repo/scripts/round2_host_tune.sh"
done_is 7 && ran '^shutdown -h now$' && [ ! -e "$q/host/s3/phase1.tgz" ] && [ -s "$q/host/s3/results.tgz" ] && [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 14 ] \
  || fail "a failed tune: $(why)"

# A failed sweep (the second pass has a trial whose binary is not there: knob_sweep.sh exits 2) stops the host: no later pass runs.
cp "$sn/compio-event-interval.trials" "$q/compio.keep"; echo "gone|target/none/x|smol|" >> "$sn/compio-event-interval.trials"
host
cp "$q/compio.keep" "$sn/compio-event-interval.trials"
done_is 2 && ran '^shutdown -h now$' && [ ! -e "$q/host/s3/phase1.tgz" ] && [ "$(labels)" = 'aws-next-tokio ' ] \
  || fail "a failed sweep: labels '$(labels)' $(why)"

# A settings field that is not one of the two is refused, and nothing runs after it.
sed -i.bak 's/TRIAL_GRACE_S=15/FOO=1/' "$sn/passes"; rm -f "$sn/passes.bak"
host
cp "$q/passes.good" "$sn/passes"
! done_is 0 && [ -s "$q/host/s3/DONE" ] && [ "$(labels)" = 'aws-next-tokio aws-next-compio ' ] || fail "a bad settings field: labels '$(labels)' $(why)"

[ "$bad" = 0 ] || exit 1
echo ok

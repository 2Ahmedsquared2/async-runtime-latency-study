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
STUBS="aws shutdown reboot grubby systemctl dnf curl git cargo rustc date sleep logger tee"
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|tee|logger) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || exit 9
case $me in
  aws) [ "$1 $2" = "s3 cp" ] || exit 9; k=${4#s3://b/r/host-0/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k" ;;
  curl) echo : ;;
  date) echo 9999999999 ;;
  tee) cat ;;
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
cat > "$q/fakebin" <<'B'
#!/bin/bash
echo "$1 $2" >> "$Q/host/runs"
echo '{"p50":1,"p99":2,"p999":3,"count":9}' > "$5"
B
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done

# The launcher's header, then the script with its absolute paths moved under $q/host.
{ echo '#!/bin/bash'; echo 'export RUN_ID=r RUNS=1 GIT_SHA=abc RESULTS_BUCKET=b MAX_RUN_MIN=30 RUST_VERSION=1.88.0 HOST_INDEX=0 ROUND=1 WORKLOADS=spawn'
  tail -n +2 scripts/round2_user_data.sh; } > "$q/ud"
paths='/tmp/ /opt /var/lib/ /usr/local/bin/ /etc/ /root /dev/console'
sedargs=(); for p in $paths; do sedargs+=(-e "s#(^|[^A-Za-z0-9_./-])$p#\\1@H@$p#g"); done
sed -E "${sedargs[@]}" "$q/ud" | sed "s#@H@#$q/host#g" > "$q/ud.local"

# Safety: no absolute path is left outside $q, and every stub is the first hit on the PATH the script gets.
left=$(tail -n +2 "$q/ud.local" | sed "s#$q##g" | grep -v '^ *#' | grep -oE '(^|[ "=>])/(tmp|opt|var|usr|etc|root|dev|sbin|bin)[^ ";]*' | grep -vE '/dev/null|/bin/bash' || true)
[ -z "$left" ] || die "paths not moved to the mock host: $left"
for c in $STUBS; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || die "$c is not the stub"; done

# host [VAR=value...]: one boot on an empty mock host; prints nothing, leaves cmds, runs, s3/ and log.
host() {
  rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,usr/local/bin,etc/systemd/system,root/.cargo,dev,s3}
  echo : > "$q/host/root/.cargo/env"; : > "$q/host/cmds"; : > "$q/host/runs"
  # from inside the mock host: a script that misses its cd must not write into this checkout
  (cd "$q/host" && env Q="$q" SYSFS_CPU="$q/sys" PATH="$q/bin:$PATH" PHASES=1 "$@" bash "$q/ud.local" > "$q/host/log" 2>&1) || true
}
ran() { grep -Eq "$1" "$q/host/cmds"; }
done_is() { [ "$(head -1 "$q/host/s3/DONE" 2>/dev/null)" = "exit=$1" ]; }
why() { echo "DONE='$(head -1 "$q/host/s3/DONE" 2>/dev/null)' runs=$(wc -l < "$q/host/runs" | tr -d ' ') log: $(tail -2 "$q/host/log")"; }

# A good PHASES=1 boot, so that the failures below are the injected ones.
host
done_is 0 && ran '^shutdown -h now$' && [ -s "$q/host/s3/phase1.tgz" ] && [ "$(wc -l < "$q/host/runs")" -eq 2 ] || die "mock host does not work: $(why)"
tar xzOf "$q/host/s3/phase1.tgz" results/round1/env.txt | grep -qx 'sha=abc' || fail "env.txt does not hold the measured commit"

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

# F4 (review of PR 69): with PHASES=1 a sweep that ends early still leaves the phase1.tgz that collect asks for;
# a host that never got to the sweep must not.
cp "$q/repo/configs/round1/screening.trials" "$q/keep"; echo 'gone|target/none/x|smol|' >> "$q/repo/configs/round1/screening.trials"
host; cp "$q/keep" "$q/repo/configs/round1/screening.trials"
done_is 2 && [ -s "$q/host/s3/phase1.tgz" ] || fail "F4: no phase1.tgz after a sweep that ended early: $(why)"
host FAIL='^cargo'
done_is 9 && [ ! -e "$q/host/s3/phase1.tgz" ] && [ -s "$q/host/s3/results.tgz" ] || fail "F4: a failed build looks like a phase 1: $(why)"

# B4: a hung binary is stopped and recorded, also one that ignores SIGTERM, and the sweep goes on. Real sleep and timeout here.
printf '#!/bin/bash\n[ "$1" != deaf ] || trap "" TERM\n[ "$1" = good ] || exec sleep 20\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":4}" > "$5"\n' > "$q/hang"; chmod +x "$q/hang"
printf 'h|%s|hung|\nd|%s|deaf|\ng|%s|good|\n' "$q/hang" "$q/hang" "$q/hang" > "$q/trials"
SECONDS=0
TRIALS="$q/trials" LABEL=t RESULTS="$q/res" WORKLOADS=spawn REPS=1 WARMUP_S=0 MEASURE_S=1 TRIAL_GRACE_S=1 scripts/knob_sweep.sh > "$q/sweep.log" 2>&1 || fail "B4: sweep exit $?"
[ $SECONDS -lt 18 ] || fail "B4: the sweep waited ${SECONDS}s for hung trials"
grep -qx 'FAILED h/spawn/rep1 (stopped after 2s)' "$q/res/v1/status-t.txt" && grep -qx 'FAILED d/spawn/rep1 (killed: over 2s, or out of memory)' "$q/res/v1/status-t.txt" || fail "B4: status: $(cat "$q/res/v1/status-t.txt")"
[ "$(grep -c '^v1,t,g,' "$q/res/v1/index.csv")" = 1 ] && [ "$(wc -l < "$q/res/v1/index.csv")" -eq 2 ] || fail "B4: index: $(cat "$q/res/v1/index.csv")"

[ "$bad" = 0 ] || exit 1
echo ok

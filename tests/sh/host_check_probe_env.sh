#!/usr/bin/env bash
# scripts/host_check_probe.sh, check `gate`, on a mock host: the host script exports STATUS_FILE, TRIAL_HOOK and the
# short-run settings, and local-checks.sh must not see them (PR 79's first host run failed three tests that way).
# Then the notifier step: its output is uploaded, and `host_check.sh read gate` judges it.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/probe.XXXXXX"); trap 'rm -rf "$q"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
stubs="aws systemctl dnf curl git rustup python3.11 sha256sum tar gitleaks nproc sleep timeout taskset"
mkdir -p "$q"/{bin,s3,repo/scripts,repo/target/release} "$q"/h/{tmp,opt,etc/systemd/system,usr/local/bin,root/.cargo,opt/venv/bin}
echo : > "$q/h/root/.cargo/env"; echo : > "$q/h/opt/venv/bin/pip"; chmod +x "$q/h/opt/venv/bin/pip"
cat > "$q/bin/stub" <<S
#!/bin/bash
case "\${0##*/} \$1" in
  "aws s3") cp "\$3" "$q/s3/\${4##*/}"
    # every upload of gate.txt is kept; the one that shows "step one" lets the mock local-checks.sh go on
    if [ "\${4##*/}" = gate.txt ]; then { cat "\$3"; echo "-----"; } >> "$q/gate.hist"; ! grep -q "step one" "\$3" || touch "$q/go"; fi ;;
  "git clone") cp -R "$q/repo" "\$3" ;;
  "git rev-parse") echo abc ;;
  nproc*) echo 4 ;;
  timeout*) echo "timeout \$*" >> "$q/timeout.log"
    if [ -e "$q/fake-timeout" ] && [ "\$1" = -k ]; then echo "timeout: killed" >&2; exit 124; fi
    if [ "\$1" = -k ]; then shift 3; else shift; fi; exec "\$@" ;;
  taskset*) shift 2; exec "\$@" ;;
esac
S
chmod +x "$q/bin/stub"; for c in $stubs; do ln -s stub "$q/bin/$c"; done
# "step one" goes into the log first; the run goes on only after an upload of the log has shown it (the uploads while it runs)
printf '#!/bin/bash\necho "step one"\ni=0; until [ -e "%s" ] || [ $((i++)) -gt 300000 ]; do :; done\nenv\necho "ALL CHECKS PASSED (8/8)"\n' "$q/go" > "$q/repo/scripts/local-checks.sh"
printf '#!/bin/bash\necho notifier_affinity=0,2,3\n' > "$q/repo/target/release/async-runtime-latency"
chmod +x "$q/repo/scripts/local-checks.sh" "$q/repo/target/release/async-runtime-latency"
# every absolute path moves under $q/h; stop if one is left
sed -E "s#(^|[^A-Za-z0-9_./-])/(tmp|opt|etc|root|usr/local/bin)(/|[^A-Za-z0-9])#\1$q/h/\2\3#g" scripts/host_check_probe.sh > "$q/probe"
! sed "s#$q##g" "$q/probe" | grep -nE '(^|[ "=>])/(tmp|opt|etc|root)/' || fail "a path is not moved to the mock host"
for c in $stubs; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || fail "$c is not the stub"; done
rc=0; ( cd "$q"; export PATH="$q/bin:$PATH" HOME="$q/h/root" HOST_CHECK=gate RESULTS_BUCKET=b RUN_ID=r HOST_INDEX=0 GIT_SHA=abc RUST_VERSION=1
  export STATUS_FILE="$q/status" TRIAL_HOOK="$q/hook" ROUND=2 PHASES=2 RUNS=1 WARMUP_S=1 MEASURE_S=3 MEASURE_S_timer1ms=5 MAX_RUN_MIN=120
  bash -eu "$q/probe" ) > "$q/log" 2>&1 || rc=$?
[ $rc = 0 ] || fail "the probe ended with $rc: $(tail -5 "$q/log")"
seen=$(grep -E '^(STATUS_FILE|TRIAL_HOOK|ROUND|PHASES|RUNS|WARMUP_S|MEASURE_S[^=]*|MAX_RUN_MIN|RUN_ID|RESULTS_BUCKET|HOST_[A-Z]+)=' "$q/s3/gate.txt" || true)
[ -z "$seen" ] || fail "local-checks.sh sees the host script's settings:" $seen
grep -q '^HOME=.' "$q/s3/gate.txt" && grep -q '^PATH=.*venv/bin' "$q/s3/gate.txt" || fail "no HOME, or no venv on the PATH"
tail -1 "$q/s3/gate.txt" | grep -qx 'sha=abc exit=0' || fail "last line of gate.txt"
# While local-checks.sh ran, its log went up with what it had so far, before the final upload.
awk 'BEGIN{RS="-----\n"} /step one/ && !/ALL CHECKS PASSED/ {f=1} END{exit !f}' "$q/gate.hist" || fail "no partial gate.txt was uploaded while the checks ran: $(head -5 "$q/gate.hist")"
grep -qE '^timeout -k 30 100m ' "$q/timeout.log" || fail "local-checks.sh is not run under timeout -k 30 100m: $(cat "$q/timeout.log")"

n=$q/s3/notifier.txt; [ -s "$n" ] || fail "no notifier.txt"
for r in glommio compio smol monoio busypoll; do grep -q "^## $r-pin1 " "$n" || fail "$r-pin1 not run"; done
grep -q '^## tokio-pinned ' "$n" || fail "tokio-pinned not run"
# read: the sample has one line per run, as on a host with 4 CPUs
awk '/^## /{r=$2} /^notifier_affinity=/{$0="notifier_affinity=" (r~/-pin1$/ ? "0,2,3" : r~/-taskset1$/ ? "1" : "0,1,2,3")} {print}' "$n" > "$q/good"
cp "$q/good" "$n"; scripts/host_check.sh read gate "$q/s3" > "$q/o" || fail "good notifier.txt: $(cat "$q/o")"
bad() { ! scripts/host_check.sh read gate "$q/s3" > "$q/o" || fail "read passed: $1"; }
awk '/^## /{r=$2} r=="smol-pin1" && /^notifier_affinity=/{$0="notifier_affinity=0,1,2,3"} {print}' "$q/good" > "$n"; bad "smol notifier on the runtime's core"
awk '/^## /{r=$2} !(r=="busypoll-pin1" && /^notifier_affinity=/)' "$q/good" > "$n"; bad "no placement line for busypoll"
awk '/^## /{r=$2} r=="compio-pin1" && /^exit=/{$0="exit=3"} {print}' "$q/good" > "$n"; bad "a run that failed"
rm "$n"; bad "no notifier.txt"

# A hang: the timeout kills local-checks.sh (exit 124). gate.txt is still uploaded, with the exit code, and the notifier step still runs.
rm -rf "$q/h/etc/systemd/system/host-check.service" "$q/h/opt/b" "$q/s3" "$q/gate.hist" "$q/go"; mkdir "$q/s3"; touch "$q/fake-timeout"   # the checks run under env -i, so the stub cannot read this from a variable
rc=0; ( cd "$q"; export PATH="$q/bin:$PATH" HOME="$q/h/root" HOST_CHECK=gate RESULTS_BUCKET=b RUN_ID=r HOST_INDEX=0 GIT_SHA=abc RUST_VERSION=1
  bash -eu "$q/probe" ) > "$q/log" 2>&1 || rc=$?
[ $rc = 124 ] || fail "the probe ended with $rc, not the 124 of the timeout: $(tail -5 "$q/log")"
tail -1 "$q/s3/gate.txt" | grep -qx 'sha=abc exit=124' || fail "gate.txt after a timeout: $(tail -3 "$q/s3/gate.txt")"
grep -qi 'timed out' "$q/s3/gate.txt" || fail "gate.txt does not say that the checks timed out"
[ -s "$q/s3/notifier.txt" ] || fail "no notifier.txt after a timeout"
echo ok

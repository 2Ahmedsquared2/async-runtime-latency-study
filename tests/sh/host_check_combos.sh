#!/usr/bin/env bash
# The check `combos` of scripts/host_check.sh: its launch plan, its part of host_check_probe.sh on a mock host (a whole run, a run
# that is cut off, a bucket that takes nothing), and `read combos` on good and bad folders. No AWS, no real runtime.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/combos.XXXXXX"); trap 'rm -rf "$q"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
sha=0123456789abcdef0123456789abcdef01234567

# 1. The dry run of `gate` (120 min) and `combos` (180 min): both plans, the hours and dollars of both deadlines, within $2, and no aws call.
mkdir -p "$q/no"; printf '#!/bin/sh\necho "$*" >> "%s"\nexit 99\n' "$q/aws-called" > "$q/no/aws"; chmod +x "$q/no/aws"
out=$(unset CONFIRM_LAUNCH; PATH="$q/no:$PATH" HOURLY_USD=0.357 scripts/host_check.sh launch gate combos 2>&1) || fail "dry run: $out"
[ ! -e "$q/aws-called" ] || fail "the dry run called aws: $(cat "$q/aws-called")"
[ "$(grep -c '^DRY RUN' <<<"$out")" = 2 ] && [ "$(grep -c '^PLAN ' <<<"$out")" = 2 ] || fail "not two plans: $out"
[ "$(grep -o 'max_run_min=[0-9]*' <<<"$out" | tr '\n' ' ')" = "max_run_min=120 max_run_min=180 " ] || fail "deadlines: $out"
grep -qF 'combos: the host ends itself after 180 min = 3.0 h, at most $1.07' <<<"$out" || fail "no hours and dollars for combos: $out"
grep -qF 'TOTAL: 2 host(s), 5.0 h, at most $1.78' <<<"$out" || fail "no total: $out"
# The launcher's own caps (status ends a host that reaches its cap) stay within $2 together: 0.8 and 1.2 since the gate got 120 min.
sed -n 's/^PLAN .* cap=\$\([0-9.]*\) total.*/\1/p' <<<"$out" | awk '{s+=$1} END{exit !(NR==2 && s<=2)}' || fail "the caps are not within \$2 together: $out"

# 2. A launch against a fake aws: the host is told 180 minutes and the check `combos`.
URL=https://github.com/2Ahmedsquared2/async-runtime-latency-study
mkdir -p "$q/l/repo" "$q/l/bin"; cp -R scripts configs "$q/l/repo/"
cat > "$q/l/bin/aws" <<S
#!/bin/bash
case "\$1 \$2" in "ssm get-parameter") echo ami ;; "ec2 run-instances") for a; do case \$a in file://*) cp "\${a#file://}" "$q/ud" ;; esac; done; echo i-1 ;; *) exit 99 ;; esac
S
chmod +x "$q/l/bin/aws"
( export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null PATH="$q/l/bin:$PATH"; unset AWS_ENV_FILE
  g() { git -C "$q/l/repo" -c user.name=t -c user.email=t@example.invalid "$@"; }
  git init -q --bare "$q/l/origin.git"; g init -q; g remote add origin "$URL"; g config "url.$q/l/origin.git.insteadOf" "$URL"
  g add .; g commit -qm pushed; g push -q origin HEAD:refs/heads/main
  export AWS_ENDPOINT_URL=http://127.0.0.1:1 AWS_REGION=r INSTANCE_PROFILE=p RESULTS_BUCKET=b CONFIRM_LAUNCH=yes HOURLY_USD=0.357
  "$q/l/repo/scripts/host_check.sh" launch combos ) > "$q/o" 2>&1 || fail "launch combos: $(cat "$q/o")"
grep -q '^export RUN_ID=.* MAX_RUN_MIN=180 ' "$q/ud" || fail "the host does not get 180 minutes"
grep -qF 'HOST_CHECK=${HOST_CHECK:-combos}; . /opt/probe.sh' "$q/ud" || fail "the host does not get the check combos"

# 3. The mock host. Its repository holds the real scripts and a few settings of monoio and uring-fixed, so that a run is short.
mkdir -p "$q"/{bin,s3,repo/configs/round1,repo/configs/round2,repo/configs/round3}; cp -R scripts "$q/repo/"
few() { awk -F'|' '/^#/ || $0=="" || $3=="uring-fixed" || $1 ~ /^monoio-(base|pin1|sqpoll|coop|defer|legacy)$/' "$1" > "$q/repo/$1"; }
few configs/round1/screening.trials; few configs/round2/trials
awk -F'|' '$1=="monoio-knob" && $2 ~ /^monoio-(sqpoll|coop|defer|legacy)$/ && $3 ~ /^monoio-(sqpoll|coop|defer|legacy)$/' configs/round3/incompatible > "$q/repo/configs/round3/incompatible"
echo '# the mock has no glommio, so nothing to skip' > "$q/repo/configs/round3/skip"
# The fake binary refuses as the code (2) and the kernel (3) do. $q/accept: it takes everything. $q/cut: the deadline comes at that run.
# The first run of the allowed part waits until allowed.csv was uploaded once (10 s at most): the mock runs take 3 ms, not 1 s, so
# the whole part can fit between two uploads. A probe that uploads only at the end sends nothing during the wait, and the check fails.
cat > "$q/fake" <<S
#!/bin/bash
echo run >> "$q/runs"
case "\${OUT:-}" in */allowed.csv) if [ ! -e "$q/h/waited" ]; then
  touch "$q/h/waited"; for _ in {1..100}; do ! grep -qx allowed.csv "$q/uploads" || break; /bin/sleep 0.1; done; fi ;; esac
if [ -e "$q/cut" ] && [ "\$(wc -l < "$q/runs")" -ge "\$(cat "$q/cut")" ]; then kill -TERM -- "-\$(cat "$q/pid")"; sleep 5; fi
if [ ! -e "$q/accept" ]; then case "\${ARL_KNOBS:-}" in
  *legacy*sqpoll*|*sqpoll*legacy*|*legacy*taskrun*|*taskrun*legacy*|*sqpoll*defer*|*defer*sqpoll*|*sqpoll*coop*|*coop*sqpoll*) echo refused >&2; exit 2 ;;
  esac; fi
echo '{}' > "\$5"
S
cat > "$q/bin/stub" <<S
#!/bin/bash
case "\${0##*/} \$1" in
  "aws s3") [ ! -e "$q/nobucket" ] || exit 1; echo "\${4##*/}" >> "$q/uploads"; cp "\$3" "$q/s3/\${4##*/}" ;;
  "git clone") echo cloned >> "$q/cloned"; cp -R "$q/repo" "\$3" ;;
  "git rev-parse") echo $sha ;;
  "cargo build") d=target; case "\$*" in *mm-build*) d=target/mm-build ;; esac; mkdir -p \$d/release; cp "$q/fake" \$d/release/async-runtime-latency ;;
  sleep*) exec /bin/sleep 0.1 ;;
esac
S
chmod +x "$q/fake" "$q/bin/stub"; for c in aws systemctl dnf curl git cargo sleep; do ln -s stub "$q/bin/$c"; done
# every absolute path moves under $q/h; stop if one is left
sed -E "s#(^|[^A-Za-z0-9_./-])/(tmp|opt|etc|root|usr/local/bin)(/|[^A-Za-z0-9])#\1$q/h/\2\3#g" scripts/host_check_probe.sh > "$q/probe"
! sed "s#$q##g" "$q/probe" | grep -nE '(^|[ "=>])/(tmp|opt|etc|root)/' || fail "a path is not moved to the mock host"
# host: one boot, in its own process group, because a shutdown ends every process of the host script. Sets rc.
host() { rm -rf "$q/h" "$q"/s3/* "$q/runs" "$q/uploads" "$q/cloned"; mkdir -p "$q"/h/{tmp,opt,etc/systemd/system,usr/local/bin,root/.cargo}; echo : > "$q/h/root/.cargo/env"
  rc=0; ( cd "$q"; export PATH="$q/bin:$PATH" HOME="$q/h/root" HOST_CHECK=combos RESULTS_BUCKET=b RUN_ID=r HOST_INDEX=0 GIT_SHA=$sha RUST_VERSION=1 RUNTIMES=glommio-knob
    set -m; bash -eu "$q/probe" & echo $! > "$q/pid"; wait $! ) > "$q/log" 2>&1 || rc=$?; }
mkdir "$q/g"; printf '#!/bin/sh\necho %s\n' $sha > "$q/g/git"; chmod +x "$q/g/git"   # the small checkout is no git repository: this says its commit
r() { PATH="$q/g:$PATH" "$q/repo/scripts/host_check.sh" read combos "$q/s3" > "$q/o" 2>&1; }   # the judge of the same small checkout

host; [ $rc = 0 ] || fail "the probe ended with $rc: $(tail -n 5 "$q/log" "$q/h/tmp/combos.txt" 2>&1)"
for f in combos.txt allowed.csv refused.csv; do [ -s "$q/s3/$f" ] || fail "$f was not uploaded"; done
[ "$(tail -1 "$q/s3/combos.txt")" = "sha=$sha exit=0" ] || fail "last line of combos.txt: $(tail -1 "$q/s3/combos.txt")"
[ "$(grep -c '^allowed.csv$' "$q/uploads")" -ge 2 ] || fail "allowed.csv is only sent at the end, so a lost host leaves nothing"
listed=$(($(wc -l < "$q/s3/refused.csv") - 1))   # these run first
r || fail "read does not pass the folder of a good run: $(cat "$q/o")"

# The table is wrong about this kernel: both parts still run, the exit status and the judge say so.
touch "$q/accept"; host; rm "$q/accept"
[ $rc = 1 ] && [ "$(tail -1 "$q/s3/combos.txt")" = "sha=$sha exit=1" ] || fail "a listed pair was taken, but the probe ended with $rc"
! r || fail "read passed a listed pair that was taken"
grep -q 'monoio-sqpoll + monoio-coop on spawn' "$q/o" || fail "the pair is not named: $(cat "$q/o")"

# The deadline comes half way: what was done so far is in the uploaded folder, pair by pair, and the judge fails it.
echo $((listed + 14)) > "$q/cut"; host; rm "$q/cut"
[ $rc = 143 ] || fail "cut off, but the probe ended with $rc"
n=$(wc -l < "$q/s3/allowed.csv" | tr -d ' '); [ "$n" -ge 13 ] || fail "cut off at run 14 of that part, but only $n lines of allowed.csv were kept"
grep -Eq '^\[12/[0-9]+, [0-9]+ s\] done: monoio-knob ' "$q/s3/combos.txt" || fail "the log does not say which pairs were done: $(cat "$q/s3/combos.txt")"
! grep -q '^sha=' "$q/s3/combos.txt" || fail "a cut-off run has a last line"
! r || fail "read passed a cut-off run"

# A bucket that takes nothing: stop before anything is built.
touch "$q/nobucket"; host; rm "$q/nobucket"
[ $rc = 3 ] && [ ! -e "$q/cloned" ] || fail "no upload possible, but the probe ended with $rc and went on"

# 4. read, against the real table: 1 file per part, exactly the rows this checkout expects.
d=$q/r; mkdir "$d"; c=scripts/round3_combo_check.sh
bash $c --expect > "$q/a"; bash $c --refused --expect > "$q/b"; other=$sha; sha=$(git rev-parse HEAD); { echo started; echo "sha=$sha exit=0"; } > "$q/c"
runs=$(bash $c --plan | sed -n 's/^\([0-9]*\) runs.*/\1/p'); [ "$runs" -gt 1000 ] || fail "only $runs runs planned"
good() { cp "$q/a" "$d/allowed.csv"; cp "$q/b" "$d/refused.csv"; cp "$q/c" "$d/combos.txt"; }
wrong=0
bad() { ! scripts/host_check.sh read combos "$d" > "$q/o" 2>&1 && grep -q '^FAIL combos: ' "$q/o" || { echo "should fail: $1" >&2; wrong=1; }
  [ ! -e "$q/ran" ] || fail "read ran a command from a collected file: $1"; good; }
good; scripts/host_check.sh read combos "$d" > "$q/o" || fail "good folder: $(cat "$q/o")"
grep -q "^PASS combos: .*$runs runs" "$q/o" && ! grep -q ^FAIL "$q/o" || fail "the number of runs is not in the output: $(cat "$q/o")"
for f in allowed.csv refused.csv combos.txt; do rm "$d/$f"; bad "no $f"; : > "$d/$f"; bad "empty $f"; done
sed '$d' "$q/a" > "$d/allowed.csv"; bad "one run short"
head -c 5000 "$q/a" > "$d/allowed.csv"; bad "cut off in a line"
sed '$d' "$q/b" > "$d/refused.csv"; bad "one listed pair short"
sed '1d' "$q/a" > "$d/allowed.csv"; bad "no header"
{ cat "$q/a"; tail -1 "$q/a"; } > "$d/allowed.csv"; bad "one run twice"
{ sed '$d' "$q/a"; sed -n 2p "$q/a"; } > "$d/allowed.csv"; bad "the right number of rows, one twice and one missing"
sed '2s/,0,accepted$/,3,refused/' "$q/a" > "$d/allowed.csv"; bad "an allowed pair refused"
sed '2s/,[23],refused$/,0,accepted/' "$q/b" > "$d/refused.csv"; bad "a listed pair accepted"
sed '2s/,[23],refused$/,124,refused/' "$q/b" > "$d/refused.csv"; bad "a listed pair that hung"
cp "$q/b" "$d/allowed.csv"; bad "the wrong file"
{ echo started; echo "sha=$sha exit=1"; } > "$d/combos.txt"; bad "exit 1"
{ echo started; echo "sha=$other exit=0"; } > "$d/combos.txt"; bad "another commit than this checkout"
{ echo "sha=$sha exit=0"; echo more; } > "$d/combos.txt"; bad "the end is not the last line"
for v in "\$(touch $q/ran)" "'; touch $q/ran; '" "\`touch $q/ran\`"; do
  { cat "$q/a"; echo "$v,$v,$v,$v,$v,$v"; } > "$d/allowed.csv"; bad "a command in allowed.csv"
  sed "2s#,[^,]*,[^,]*\$#,$v,$v#" "$q/b" > "$d/refused.csv"; bad "a command in refused.csv"
  { echo started; echo "sha=$v exit=0"; } > "$d/combos.txt"; bad "a command in combos.txt"
done
[ $wrong = 0 ] || fail "read combos"
echo ok
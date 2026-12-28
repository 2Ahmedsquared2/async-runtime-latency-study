#!/usr/bin/env bash
# ROUND=timers (docs/many-timers.md) on a mock host: the whole of round2_user_data.sh with scripts/timers_run.sh and a fake many_timers. As in
# round2_next_host.sh, the script runs as a copy with every path moved under $q/host and every system command a stub. What the hosts
# upload goes to the real scorer. The launcher's side is in timers_launch.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
q=$(mktemp -d "${TMPDIR:-/tmp}/timers-host.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
die() { echo "STOP: $*" >&2; exit 1; }

mkdir -p "$q/bin" "$q/clone"; cp -R scripts "$q/clone/"
for c in 0 1 2 3 4 5 6 7; do mkdir -p "$q/sys/cpu$c/topology"; echo "$((c%4)),$((c%4+4))" > "$q/sys/cpu$c/topology/thread_siblings_list"; done   # a c7i.2xlarge
mkdir -p "$q"/sys/cpu1/{cpufreq,cpuidle/state0,cpuidle/state1}; echo powersave > "$q/sys/cpu1/cpufreq/scaling_governor"   # CPU 2 has neither
for s in 0:POLL:0 1:C1:1; do IFS=: read -r n name off <<< "$s"; echo "$name" > "$q/sys/cpu1/cpuidle/state$n/name"; echo "$off" > "$q/sys/cpu1/cpuidle/state$n/disable"; done
printf 'processor\t: 0\nmodel name\t: Some CPU (R) @ 2.0GHz\nprocessor\t: 1\nmodel name\t: Some CPU (R) @ 2.0GHz\n' > "$q/cpuinfo"
STUBS="aws shutdown reboot systemctl dnf curl git cargo rustc date sleep logger sync journalctl timeout taskset"
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|logger|timeout|taskset) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || exit "${FAIL_RC:-9}"
case $me in
  aws) k=${4#s3://b/r/host-*/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k" ;;
  curl) echo : ;;
  date) [ "$1" = -d ] && echo 9999999999 || echo 9999990000 ;;
  logger) cat > /dev/null ;;
  git) case $1 in clone) cp -R "$Q/clone" "$3" ;; rev-parse) echo abc ;; esac ;;
  cargo) mkdir -p target/release; cp "$Q/fakebin" target/release/many_timers ;;
  timeout) [ "$1" != --foreground ] || shift
    [ "$1 $2 $3" = "-k 5 60" ] || exit 99
    shift 3; LIMITED=1 exec "$@" ;;
  taskset) [ "$1" = -c ] || exit 99; ONLY=$2; export ONLY; shift 2; exec "$@" ;;
esac
S
# many_timers: logs its arguments and writes a record as the real one does. compio breaks a check (exit 1). BAD, a list of <runtime>:<exit code>, is
# done at BAD_AT timers (1000, or a list). With :cut half a record is left, with :old the good one of an earlier run. 124 and 137 are what timeout gives for a
# run over the limit, 4 is the program's own exit code for one that hangs. A run without a limit from outside ends with 97.
# After GOOD_RUNS runs the kernel refuses io_uring (exit 3). In run TERM_AT every process of the host gets a TERM, as at the deadline.
cat > "$q/fakebin" <<'B'
#!/bin/bash
echo "$1 $2 $3 $4 $ARL_KNOBS sender=$ARL_TIMERS_CPU cpus=${ONLY:-any}" >> "$Q/host/runs"
[ -n "${LIMITED:-}" ] || exit 97
[ "$(wc -l < "$Q/host/runs")" -le "${GOOD_RUNS:-9999}" ] || exit 3
[ "$(wc -l < "$Q/host/runs" | tr -d " ")" != "${TERM_AT:-}" ] || kill -TERM "$(cat "$Q/host/pid")" "$PPID" $$
n=${2#timers-}; o=${n#*-}; n=${n%-*}; rc=0; failed=null; old=
[ "$1" != compio ] || { rc=1; failed='"1 fired early"'; }
for b in ${BAD:-}; do
  [ "$1" = "${b%%:*}" ] && [[ " ${BAD_AT:-1000} " = *" $n "* ]] || continue
  rc=${b#*:}; rc=${rc%%:*}; failed='"told to"'
  case $b in *:cut) printf '{"runtime":' > "$5"; exit "$rc" ;; *:old) old=1 failed=null ;; esac
done
[ "$rc" -le 1 ] || [ "$rc" = 124 ] || [ -n "$old" ] || exit "$rc"
echo "{\"runtime\":\"$1\",\"knobs\":$ARL_KNOBS,\"order\":\"$o\",\"timers\":$n,\"failed\":$failed,\"rearm_ns\":$((100 + RANDOM % 5)).$RANDOM$RANDOM,\"warmup_s\":$3,\"measure_s\":$4,\"sender_cpu\":$ARL_TIMERS_CPU,
\"count\":64000,\"delay_control_count\":64000,\"flood_messages\":900000,\"send_late_p99_ns\":1000,\"p50\":20000,\"p99\":40000,\"delay_control_p99_ns\":40000,\"inside_timed_max_ns\":50000,\"inside_control_max_ns\":20000}" > "$5"
exit "$rc"
B
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done
paths='/tmp/ /opt /var/lib/ /var/log/ /usr/local/bin/ /etc/ /root /dev/console'
sedargs=(); for p in $paths; do sedargs+=(-e "s#(^|[^A-Za-z0-9_./-])$p#\\1@H@$p#g"); done
sed -E "${sedargs[@]}" scripts/round2_user_data.sh | sed "s#@H@#$q/host#g" > "$q/ud.local"
left=$(tail -n +2 "$q/ud.local" | sed "s#$q##g" | grep -v '^ *#' | grep -oE '(^|[ "=>])/(tmp|opt|var|usr|etc|root|dev|sbin|bin)[^ ";]*' | grep -vE '/dev/null|/bin/bash' || true)
[ -z "$left" ] || die "paths not moved to the mock host: $left"
for c in $STUBS; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || die "$c is not the stub"; done
host() { # <rounds> <host index> [VAR=value...]: one boot
  local runs=$1 i=$2; shift 2
  rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,var/log,usr/local/bin,etc/systemd/system,root/.cargo,dev,s3}
  echo : > "$q/host/root/.cargo/env"; : > "$q/host/cmds"; : > "$q/host/runs"
  env -u TRIAL_HOOK Q="$q" SYSFS_CPU="$q/sys" CPUINFO="$q/cpuinfo" PATH="$q/bin:$PATH" RUN_ID=r RUNS="$runs" GIT_SHA=abc RESULTS_BUCKET=b MAX_RUN_MIN=302 RUST_VERSION=1.88.0 HOST_INDEX="$i" \
    ROUND=timers PHASES=1 SEED=$((i+1)) "$@" bash -c 'echo $$ > "$Q/host/pid"; exec bash "$Q/ud.local"' < /dev/null > "$q/host/log" 2>&1 || true
  rm -rf "$q/got"; mkdir -p "$q/got"; for f in phase1 results; do [ ! -s "$q/host/s3/$f.tgz" ] || tar xzf "$q/host/s3/$f.tgz" -C "$q/got"; done
  O=$q/got/results/many-timers; S=$O/status.txt; }
ends() { [ "$(head -1 "$q/host/s3/DONE" 2>/dev/null)" = "exit=$1" ] && [ "$(tail -1 "$q/host/cmds")" = "shutdown -h now" ] && grep -qx 'shutdown -h +302' "$q/host/cmds" && ! grep -q ^reboot "$q/host/cmds"; }
records() { find "$O/host-$1" -name '*.json' | wc -l | tr -d ' '; }
paid() { tail -n +2 "$q/host/runs"; }   # the first run is the try after the build
failed() { grep -c "^FAILED $1" "$S" || true; }
mkdir -p "$q/scored"; keep() { cp -R "$O/host-$1" "$q/scored/" 2>/dev/null || true; }

host 5 1; keep 1
t "DONE says 0, phase1.tgz is there and the host shuts down" eval 'ends 0 && [ -s "$q/host/s3/phase1.tgz" ]'
t "a compio run that ends with 1 is no failure and stops nothing: 210 runs, 210 records" eval '[ "$(failed "")" = 0 ] && [ "$(paid | wc -l)" -eq 210 ] && [ "$(records 1)" = 210 ]'
t "it builds the one program, once, as the page says" eval '[ "$(grep ^cargo "$q/host/cmds")" = "cargo build --release --locked --features rt2 --bin many_timers" ]'
t "every round has each of the 42 runs once, and the rounds differ in order" eval '[ "$(paid | awk "{b=int((NR-1)/42); if (seen[b,\$0]++) bad=1} END{print bad+0, NR}")" = "0 210" ] &&
  [ "$(paid | sort -u | wc -l)" -eq 42 ] && [ "$(paid | head -42 | cksum)" != "$(paid | sed -n 43,84p | cksum)" ]'
# CPUs 4 to 7 are the second hardware threads of cores 0 to 3. Without 0 and 3 the helper threads would have to share the CPU of the runtime.
t "0.5 s and 2 s, the runtime and the sender on CPUs of two cores, the others on CPU 0 or 3, the same in all runs" eval '[ "$(paid | cut -d" " -f3- | sort -u)" = "0.5 2 {\"pin_core\":1,\"idle\":\"park\"} sender=2 cpus=0,1,2,3
0.5 2 {\"pin_core\":1} sender=2 cpus=0,1,2,3" ] && [ "$(paid | grep -c "^rt2 .*park")" = 30 ]'
t "the try after the build has the same CPUs" eval 'head -1 "$q/host/runs" | grep -q " sender=2 cpus=0,1,2,3\$"'
t "env.txt says which CPU it was, and the governor and the idle states of the two CPUs" eval 'grep -q ^sha=abc "$O/env.txt" && [ "$(tail -3 "$O/env.txt")" = "cpu_model=Some CPU (R) @ 2.0GHz
cpu1 governor=powersave idle_off=POLL:0,C1:1
cpu2 governor=none idle_off=none" ]'
t "the records are alone in their folder, which is named after the host" eval '[ -d "$O/host-1" ] && [ -z "$(find "$O" -name "*.json" -not -path "$O/host-1/*")" ] && [ "$(ls "$O" | grep -c ^host-)" = 1 ]'
t "a record is uploaded when its run ends" eval '[ "$(find "$q/host/s3/trials" -name "rep*.json" | wc -l)" -eq 210 ]'
rc=0; python3 scripts/many_timers_table.py --runs 5 --hosts 1 "$q/scored/host-1" > "$q/table" 2> "$q/err" || rc=$?
t "the scorer reads the host and decides" eval '[ $rc = 0 ] && grep -q "^DECISION ALL: NO WHEEL" "$q/table" && grep -q "^| rt2 idle=park | 5 of 5, 5 of 5, 5 of 5 |" "$q/table" && grep -q "^| compio | 0 of 5" "$q/table"'
paid | sed -n 1,42p | cut -d' ' -f1,2,5 > "$q/order-1"   # not head: it stops reading at line 42, tail then fails now and then, and pipefail ends the script

# runs that go wrong at one size: a line each, and the rest goes on
host 1 0 BAD="smol:1 tokio:2 glommio:3 monoio:124 compio:3"; keep 0
paid | cut -d' ' -f1,2,5 > "$q/order-0"
t "two hosts have two orders" eval '[ "$(wc -l < "$q/order-0")" -eq 42 ] && ! cmp -s "$q/order-0" "$q/order-1"'
t "failed runs stop nothing: 42 runs, DONE says 0" eval 'ends 0 && [ "$(paid | wc -l)" -eq 42 ] && [ "$(failed "")" = 10 ]'
for c in smol:1 tokio:2 glommio:3 monoio:124 compio:3; do
  t "${c%:*} that ends with ${c#*:} is a FAILED line for each run" eval '[ "$(failed "${c%:*}/timers-1000-[a-z]*/rep1 (exit ${c#*:}[,)]")" = 2 ]'
done
t "a run that broke a check keeps its record, one that did not come to its end has none" eval '[ "$(records 0)" = 34 ] && [ "$(find "$O/host-0/smol" -name "*.json" | wc -l)" -eq 6 ]'
rc=0; python3 scripts/many_timers_table.py --runs 5 --hosts 2 "$q/scored/host-0" "$q/scored/host-1" > "$q/table" 2> "$q/err" || rc=$?
t "the scorer takes the folders of two hosts, also with failed runs in one" eval '[ $rc = 1 ] && grep -q "^DECISION host-0, usual: NO RESULT" "$q/table" && grep -q "^DECISION host-1, usual: NO WHEEL" "$q/table"'

host 1 0 BAD="smol:0:cut compio:1:cut" CPUINFO="$q/none"
t "half a record is a failure and is set aside, because the scorer would refuse the host" eval 'ends 0 && [ "$(failed "")" = 4 ] && [ "$(records 0)" = 38 ] &&
  [ "$(failed "smol/timers-1000-[a-z]*/rep1 (exit 0, no whole record)")" = 2 ] && [ "$(failed "compio/timers-1000-[a-z]*/rep1 (exit 1, no whole record)")" = 2 ]'
t "a host that does not name its CPU is no failure" grep -qx cpu_model=unknown "$O/env.txt"

# an old record is never one of this run
host 1 0 BAD="rt2:4:old smol:137:old" BAD_AT=10000
t "a run that hangs or is killed is a failure, and an old record in its place is set aside" eval 'ends 0 && [ "$(records 0)" = 36 ] && [ "$(failed "")" = 6 ] &&
  [ "$(failed "rt2[a-z-]*/timers-10000-[a-z]*/rep1 (exit 4, no whole record)")" = 4 ] && [ "$(failed "smol/timers-10000-[a-z]*/rep1 (exit 137, no whole record)")" = 2 ]'
rc=0; python3 scripts/many_timers_table.py --runs 1 --hosts 1 "$O/host-0" > "$q/table" 2> "$q/err" || rc=$?
t "and the scorer sees that it is missing" eval '[ $rc = 1 ] && grep -q "^DECISION host-0, mixed: NO RESULT: .*smol is missing.*rt2 is missing" "$q/table"'
t "it names the commit, from the env.txt that the host wrote beside the folder" grep -qx "Commit: abc" "$q/table"
mkdir -p "$q/clone/results/many-timers/host-0"; host 1 0; rm -rf "$q/clone/results"
t "a folder that holds records already ends the host before the paid runs" eval 'ends 64 && [ "$(wc -l < "$q/host/runs")" -eq 1 ]'

# whatever goes wrong, the host ends
host 1 0 FAIL='^taskset' FAIL_RC=1
t "a taskset that cannot set the CPUs ends the host before the paid runs" eval 'ends 1 && [ ! -s "$q/host/runs" ] && ! grep -q ^FAILED "$q/host/s3/DONE"'
rm "$q/sys/cpu1/cpuidle/state1/disable"; mkdir "$q/sys/cpu1/cpuidle/state1/disable"; host 1 0
t "an idle state that cannot be read stops nothing" eval 'ends 0 && grep -qx "cpu1 governor=powersave idle_off=POLL:0,C1:unknown" "$O/env.txt"'
host 1 0 FAIL='^cargo'
t "a failed build ends the host before any run" eval 'ends 9 && [ ! -s "$q/host/runs" ] && [ ! -e "$q/host/s3/phase1.tgz" ]'
host 1 0 GOOD_RUNS=0
t "a kernel without io_uring ends the host at the try, before the paid runs" eval 'ends 3 && [ "$(wc -l < "$q/host/runs")" -eq 1 ]'
# 3 rounds, of which only the first is paid for
all="100 1000 10000" none="^FAILED the host: no run of the first round was good"
host 3 0 GOOD_RUNS=1
t "when every run of the first round fails the host ends there, and DONE says why" eval 'ends 1 && [ "$(paid | wc -l)" -eq 42 ] && [ "$(failed "")" = 43 ] &&
  grep -q "$none" "$q/host/s3/DONE" && [ ! -e "$q/host/s3/phase1.tgz" ]'
host 3 0 BAD="tokio:4 smol:4 glommio:4 monoio:4 rt2:1" BAD_AT="$all"
t "the records that compio leaves do not make a round good" eval 'ends 1 && [ "$(paid | wc -l)" -eq 42 ] && [ "$(find "$O/host-0/compio" -name "*.json" | wc -l)" -eq 6 ] && grep -q "$none" "$S"'
host 2 0 BAD="rt2:1" BAD_AT="$all"
t "one runtime that always fails does not stop the host" eval 'ends 0 && [ "$(paid | wc -l)" -eq 84 ] && [ "$(failed rt2)" = 24 ] && [ "$(failed "")" = 24 ]'
host 2 0 BAD="smol:4 glommio:4 monoio:4 rt2:1" BAD_AT="$all"
t "nor do all but one" eval 'ends 0 && [ "$(paid | wc -l)" -eq 84 ] && [ "$(failed "")" = 60 ]'
host 1 0 TERM_AT=10
t "a host that is cut off in its 9th paid run says 143 and sends what it has, and is no finished host" eval 'ends 143 && [ "$(paid | wc -l)" -eq 9 ] && [ "$(records 0)" = 8 ] &&
  [ -s "$q/host/s3/results.tgz" ] && [ ! -e "$q/host/s3/phase1.tgz" ]'

[ $bad = 0 ] && echo OK-TIMERS-HOST
exit $bad

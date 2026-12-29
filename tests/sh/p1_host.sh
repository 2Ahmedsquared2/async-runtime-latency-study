#!/usr/bin/env bash
# A host of the paid latency run P1 (docs/p1-registration.md) on a mock machine: round2_user_data.sh with RT2_STAGE=p1, scripts/p1_build.sh and scripts/p1_host.sh.
# The script under test shuts its host down. It runs here only as a copy with every path moved under $q and every system command a stub; the checks
# before the first boot stop the test if either is not so. Runs on a Mac or Linux. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset BINARIES TRIALS_FILE END_BY TRIAL_GRACE_S PIN ISOLATE STATUS_FILE TRIAL_HOOK HOST_INDEX ROUND RT2_STAGE RUNS SEED WORKLOADS WARMUP_S MEASURE_S MEASURE_S_timer1ms ARL_PLANT_NS
q=$(mktemp -d "${TMPDIR:-/tmp}/p1-host.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
# The parts need nothing of each other. Without an argument all of them run side by side, each with a mock machine of its own.
parts="builds hosts boots cpu idle ends counters passes sweep"
if [ $# = 0 ]; then
  for p in $parts; do { rc=0; bash tests/sh/p1_host.sh "$p" > "$q/$p.log" 2>&1 || rc=$?; echo $rc > "$q/$p.rc"; } & done; wait
  for p in $parts; do cat "$q/$p.log"; [ "$(cat "$q/$p.rc")" = 0 ] || { echo "FAIL part $p"; bad=1; }; done
  exit $bad
fi
[[ " $parts " == *" $1 "* ]] || { echo "usage: $0 [$parts]" >&2; exit 64; }
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
die() { echo "STOP: $*" >&2; exit 1; }
sha() { sha256sum "$1" 2>/dev/null | cut -d' ' -f1; }
SHA=$(printf 'c%.0s' {1..40}); export SHA   # the launch commit
mkdir -p "$q/bin" "$q/repo"; cp -R scripts configs "$q/repo/"

# ---- the commits: whole ones, in one place, the same as on the page and in the scorer ----
list=$(bash scripts/p1_build.sh list 2>/dev/null || true)
if [ "$1" = builds ]; then
t "builds: five names, each with a whole commit" eval '[ "$(grep -cE "^rt2-(pre|at)[0-9]{3}[|][0-9a-f]{40}\$" <<< "$list")" = 5 ] && [ "$(wc -l <<< "$list" | tr -d " ")" = 5 ]'
t "builds: they are the commits of the page" eval '[ "$(sed -E "s/[|](.{8}).*/ \1/" <<< "$list")" = "$(sed -nE "s/^[|] .(rt2-(pre|at)[0-9]+). [|] .([0-9a-f]{8}). [|].*/\1 \3/p" docs/p1-registration.md)" ]'
t "builds: they are the commits of the scorer" eval '[ "$(sed -E "s/[|](.{8}).*/ \1/" <<< "$list")" = "$(cd scripts && python3 -c "import p1_verdict as p; print(*(f\"{n} {c}\" for n, c in p.COMMITS.items() if n.startswith(\"rt2-\")), sep=\"\n\")")" ]'
t "builds: no other script or launcher names one of them" eval '! grep -lE "$(cut -d"|" -f2 <<< "$list" | paste -sd"|" -)" scripts/*.sh scripts/*.py | grep -v "^scripts/p1_build.sh\$"'

fi

# ---- stubs. Each logs one line to cmds. FAIL is a pattern of calls that fail ----
STUBS="aws shutdown reboot systemctl dnf curl git cargo rustc date sleep logger tee tar taskset nproc sync journalctl perf timeout getconf df"
TAR=$(command -v tar); export TAR
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|tee|logger|tar|nproc|getconf|df) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || { echo "$me: failed" >&2; exit 9; }
case $me in
  aws) [ "$1 $2" = "s3 cp" ] || exit 9; k=${4#s3://b/r/host-*/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k" ;;
  curl) echo : ;;
  date) [ "$1" = -d ] && echo 9999999999 || echo "${NOW:-9999900000}" ;;
  taskset) shift 2; exec "$@" ;;
  timeout) while [[ "$1" = -* ]]; do [ "$1" != -k ] || shift; shift; done; shift; exec "$@" ;;
  nproc) echo "${NPROC:-3}" ;;
  getconf) echo "glibc 2.34" ;;
  df) printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/x 20000000 8500000 11500000 43%% /\n' ;;   # 11,500,000 x 1024 = 11.8 GB
  tee) cat ;;
  tar) exec "$TAR" "$@" ;;
  logger) cat > /dev/null ;;
  journalctl) cat "$H/log" ;;
  perf) while [ "$1" != -o ]; do shift; done; out=$2; while [ "$1" != -- ]; do shift; done; shift
    echo "${PERF_SAYS:-123,,cycles}" > "$out"; exec "$@" ;;
  git) at=$PWD; [ "$1" != -C ] || { at=$2; shift 2; }   # each checkout has its own head
    case $1 in
    clone) cp -R "$Q/repo" "$3" ;;
    worktree) mkdir -p "$4"; echo "$5" > "$4/head" ;;
    checkout) echo "${!#}" > "$at/head" ;;
    rev-parse) case $at in *b-builds) [ -z "${WRONG_HEAD:-}" ] || { echo "$WRONG_HEAD"; exit; } ;; esac; cat "$at/head" ;;
    status) case $at in *b-builds) echo "${DIRTY:-}" ;; esac ;;
  esac ;;
  cargo) d=target p=""; for a; do [ "$p" != --target-dir ] || d=$a; p=$a; done
    [ ! -e "$d" ] || { echo "the build folder is not empty" >&2; exit 9; }
    head=$(cat head); [[ -z "${FAIL_BUILD:-}" || $head != "$FAIL_BUILD"* ]] || { echo "error: could not compile" >&2; exit 101; }
    echo "$PWD $d $head" >> "$H/builds"; mkdir -p "$d/release"
    for b in async-runtime-latency order_burst remote_wake; do cp "$Q/fakebin" "$d/release/$b"; [ "${EQUAL:-}" = $b ] || echo "# $b from $head" >> "$d/release/$b"; done
    [ -z "${NO_ORDER:-}" ] || rm "$d/release/order_burst" ;;
esac
S
printf '#!/bin/bash\necho "$0 $* ${ARL_KNOBS:-}" >> "$Q/host/runs"\n[ -z "${FAIL_RUN:-}" ] || exit 3\necho "{\\"p50\\":1,\\"p99\\":2,\\"p999\\":3,\\"count\\":9}" > "$5"\n' > "$q/fakebin"
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done

# ---- scripts/p1_build.sh in a checkout of its own ----
B=$q/host/opt/b
build() { rm -rf "$q/host"; mkdir -p "$q/host/opt"; cp -R "$q/repo" "$B"; echo "$SHA" > "$B/head"; : > "$q/host/builds"; rc=0
  (cd "$B"; ${EDIT:-:}; env Q="$q" PATH="$q/bin:$PATH" TRIALS_FILE=configs/rt2/p1.trials BINARIES=results/x/binaries.txt "$@" bash scripts/p1_build.sh) > "$q/log" 2>&1 || rc=$?; }
binaries() { cat "$B/results/x/binaries.txt" 2>/dev/null; }
if [ "$1" = builds ]; then
build
t "build: six builds, the launch commit first, each once" eval '[ $rc = 0 ] && [ "$(cut -d" " -f3 "$q/host/builds")" = "$SHA"$'\''\n'\''"$(cut -d"|" -f2 <<< "$list")" ]'
t "build: all in one folder and into one target folder, which is empty each time" eval '[ "$(cut -d" " -f1,2 "$q/host/builds" | sort -u | wc -l | tr -d " ")" = 1 ] && [ ! -e "$(head -1 "$q/host/builds" | cut -d" " -f2)" ]'
t "build: the same features for all" eval '[ "$(grep "^cargo" "$q/host/cmds" | sort -u | wc -l | tr -d " ")" = 1 ] && [ "$(grep -c "^cargo build --release --locked --features mini-knob,rt2 --target-dir " "$q/host/cmds")" = 6 ]'
named() { awk -F'|' '$0!="" && !/^#/ {print $2}' configs/rt2/p1.trials | sort -u; }
all_there() { local f; for f in $(named); do [ -x "$B/$f" ] || return 1; done; }
found() { local f; for f in $(named); do (cd "$B" && BINARIES=results/x/binaries.txt bash scripts/built_from.sh "$f" > /dev/null) || return 1; done; }
t "build: every program that the trials name is there and on the list, and nothing else" eval '[ "$(binaries | cut -d"|" -f1 | sort)" = "$(named)" ] && [ "$(named | wc -l | tr -d " ")" = 8 ] && all_there'
right() { local p c s n d; while IFS='|' read -r p c s; do d=${p%/*}; n=${d#target/release}; n=${n#-}
  [ "$c" = "$( [ -n "$n" ] && sed -n "s/^$n[|]//p" <<< "$list" || echo "$SHA")" ] && [ "$s" = "$(sha "$B/$p")" ] && grep -qx "# ${p##*/} from $c" "$B/$p" || return 1; done < "$B/results/x/binaries.txt"; }
t "build: each line has the commit and the hash of its own program" right
t "build: scripts/built_from.sh finds each of them" found
stops() { [ $rc = "$1" ] && [ ! -e "$B/results/x/binaries.txt" ] && grep -q "$2" "$q/log"; }
build EQUAL=async-runtime-latency; t "build: two equal programs of two commits stop it" stops 65 "the same async-runtime-latency"
build EQUAL=order_burst; t "build: two equal order_burst stop it" stops 65 "the same order_burst"
build FAIL_BUILD=24403d16; t "build: a build that fails stops it, and there is no list" stops 101 "could not compile"
build NO_ORDER=1; t "build: a program that the build did not make stops it" stops 1 "order_burst"
build WRONG_HEAD="$(printf 'd%.0s' {1..40})"; t "build: a checkout at another commit is not built" eval 'stops 65 "is not at" && [ ! -s "$q/host/builds" ]'
build DIRTY=' M src/main.rs'; t "build: a changed checkout is not built" eval 'stops 65 "changes on top" && [ ! -s "$q/host/builds" ]'
early() { stops 64 "$1" && [ ! -s "$q/host/builds" ]; }
trials() { sed "$1" configs/rt2/p1.trials > configs/rt2/p1.new; mv configs/rt2/p1.new configs/rt2/p1.trials; }
other() { trials 's/release-rt2-at225/release-rt2-at999/'; }; EDIT=other build; t "build: a trial with a build that has no commit stops it before any build" early "release-rt2-at999"
other() { trials 's#release-rt2-at229/order_burst#release-rt2-at229/remote_wake#'; }; EDIT=other build; t "build: a trial with another program stops it before any build" early "remote_wake"
other() { trials '/^rt2-pre223|/d'; }; EDIT=other build; t "build: a commit without a trial stops it before any build" early "no trial runs .*rt2-pre223"
fi

# ---- the machines: one table, the CPU models of the scorer, and CPUs 1, 2 and 3 in the quiet pass ----
H=scripts/p1_host.sh
table() { bash $H table 2>/dev/null; }
if [ "$1" = hosts ]; then
t "hosts: five, of the types of the page" [ "$(table | cut -d'|' -f1,2 | tr '\n' ' ')" = "0|c7i.2xlarge 1|c7i.2xlarge 2|c7i.2xlarge 3|c6a.2xlarge 4|c8i.2xlarge " ]
t "hosts: their CPU models and seeds are those of the scorer" [ "$(table | cut -d'|' -f1,3,6)" = "$(cd scripts && python3 -c 'import p1_verdict as p; print(*(f"{h}|{m}|{p.FIRST_SEED + h}" for h, m in p.MODELS.items()), sep="\n")')" ]
t "hosts: each runs both passes and ends itself after 1,440 minutes" [ "$(table | cut -d'|' -f7,8 | sort -u)" = "1440|ordinary,quiet" ]
t "hosts: the c6a.2xlarge alone may go without idle states" [ "$(table | cut -d'|' -f2,9 | paste -sd' ' -)" = "c7i.2xlarge|off c7i.2xlarge|off c7i.2xlarge|off c6a.2xlarge|none c8i.2xlarge|off" ]
fi
# made-up machines with 8 CPUs on 4 cores: the siblings of a core are 4 apart, or beside each other
cores() { local c; rm -rf "$q/sys"; for c in {0..7}; do mkdir -p "$q/sys/cpu$c/topology"
  if [ "$1" = apart ]; then echo "$((c%4)),$((c%4+4))"; else echo "$((c/2*2))-$((c/2*2+1))"; fi > "$q/sys/cpu$c/topology/thread_siblings_list"; done; }
# the idle states of that machine: $1 the CPUs, the rest the numbers of the states, all of them on. Without a number the CPU has no cpuidle folder, as on the c6a.2xlarge
states() { local c s on=$1; shift; for c in $on; do rm -rf "$q/sys/cpu$c/cpuidle"; for s; do mkdir -p "$q/sys/cpu$c/cpuidle/state$s"; echo 0 > "$q/sys/cpu$c/cpuidle/state$s/disable"; done; done; }
says() { PATH="$q/bin:$PATH" Q=$q SYSFS_CPU=$q/sys bash $H env 2>&1; }
if [ "$1" = hosts ]; then
cores apart
t "env: glibc and the free disk space are named, and CPUs 1, 2 and 3 are free in the quiet pass when siblings are 4 apart" [ "$(says)" = $'glibc=2.34\nquiet_pass_cpus=1,2,3\ncpus_1_2_3=free\ndisk_free_gb=11.8' ]
cores beside
t "env: it is said when siblings lie beside each other, and nothing is refused" [ "$(says)" = $'glibc=2.34\nquiet_pass_cpus=2,4,6\ncpus_1_2_3=NOT FREE\ndisk_free_gb=11.8' ]
fi
cores apart

# ---- round2_user_data.sh with the header that the launcher writes. The sweep and the tuning only write down what they were given ----
cat > "$q/repo/scripts/knob_sweep.sh" <<'S'
#!/bin/bash
echo "$LABEL|$TRIALS|$VERSION|$WORKLOADS|reps=$REPS|seed=$SEED|warm=$WARMUP_S|s=$MEASURE_S|t=${MEASURE_S_timer1ms:-}|end=${END_BY:-}|grace=${TRIAL_GRACE_S:-}|pin=${PIN_CPUS:-}|$BINARIES" >> "$Q/host/sweeps"
for f in $(awk -F'|' '$0!="" && !/^#/ {print $2}' "$TRIALS" | sort -u); do [ -x "$f" ] || exit 2; done
d=results/$VERSION; [ -f $d/index.csv ] || echo head > $d/index.csv
echo "$LABEL" >> $d/index.csv; echo plan > "$d/order-$LABEL-seed$SEED.txt"
[ "${STOP_IN:-}" != "$LABEL" ] || { echo "STOPPED before x/y/rep9: too late" >> "$STATUS_FILE"; exit 8; }
S
[ "$1" = idle ] || printf '#!/bin/bash\necho tune >> "$Q/host/sweeps"; echo tuned > "$TUNE_FILE"\n' > "$q/repo/scripts/round2_host_tune.sh"   # the part "idle" has the real one
# what the real one needs of /sys beside the CPUs
mkdir -p "$q/sysfs/devices/system" "$q/sysfs/devices/virtual/workqueue" "$q/sysfs/fs/cgroup/bench.slice"; ln -s "$q/sys" "$q/sysfs/devices/system/cpu"
{ echo '#!/bin/bash'; echo "export RUN_ID=r RUNS=\${BLOCKS:-16} GIT_SHA=$SHA RESULTS_BUCKET=b MAX_RUN_MIN=\${MINUTES:-1440} RUST_VERSION=1.88.0 HOST_INDEX=\${AS:-3} ROUND=rt2 PHASES=2 RT2_STAGE='p1' MEASURE_S='10' MEASURE_S_timer1ms='30' WARMUP_S='1' WORKLOADS='spawn wake timer1ms echo64' SEED=\${SEEDED:-\$((11+\${AS:-3}))}"
  tail -n +2 scripts/round2_user_data.sh; } > "$q/ud"
sedargs=(); for p in /tmp/ /opt /var/lib/ /var/log/ /usr/local/bin/ /etc/ /root /dev/console; do sedargs+=(-e "s#(^|[^A-Za-z0-9_./-])$p#\\1@H@$p#g"); done
sed -E "${sedargs[@]}" "$q/ud" | sed "s#@H@#$q/host#g" > "$q/ud.local"
left=$(tail -n +2 "$q/ud.local" | sed "s#$q##g" | grep -v '^ *#' | grep -oE '(^|[ "=>])/(tmp|opt|var|usr|etc|root|dev|sbin|bin)[^ ";]*' | grep -vE '/dev/null|/bin/bash' || true)
[ -z "$left" ] || die "paths not moved to the mock host: $left"
for c in $STUBS; do [ "$(PATH="$q/bin:$PATH" command -v "$c")" = "$q/bin/$c" ] || die "$c is not the stub"; done
cpu() { printf 'processor : 0\nmodel name\t: %s\n' "$1" > "$q/cpuinfo"; }
boot() { local ud=$1; shift
  (cd "$q/host"; env Q="$q" CPUINFO="$q/cpuinfo" SYSFS_CPU="$q/sys" SYSFS="$q/sysfs" PATH="$q/bin:$PATH" "$@" bash "$ud" < /dev/null > "$q/host/log" 2>&1) || true; }
host() { rm -rf "$q/host"; mkdir -p "$q"/host/{tmp,opt,var/lib,var/log,usr/local/bin,etc/systemd/system,root/.cargo,dev,s3}
  echo : > "$q/host/root/.cargo/env"; : > "$q/host/cmds"; : > "$q/host/runs"; : > "$q/host/sweeps"; : > "$q/host/builds"; boot "$q/ud.local" "$@"; }
boot2() { : > "$q/host/cmds"; boot "$q/host/opt/round2_user_data.sh" $(cat "$q/host/opt/round2.env") "$@"; }
ran() { grep -Eq "$1" "$q/host/cmds"; }
done_is() { [ "$(head -1 "$q/host/s3/DONE" 2>/dev/null)" = "exit=$1" ] && ran '^shutdown -h now$'; }
from() { tar xzOf "$q/host/s3/$1" "results/rt2-p1/$2" 2>/dev/null; }
none() { [ ! -s "$q/host/sweeps" ] && [ ! -s "$q/host/builds" ]; }
amd="AMD EPYC 7R13 Processor"; cpu "$amd"
common="reps=16|seed=14|warm=1"; end=9999999699   # the deadline of the mock clock is 9999999999
T=configs/rt2/p1.trials; list_at=results/rt2-p1/binaries.txt; C=$q/host/opt/b/results/rt2-p1/counters
tuned="tune
aws-pinned|$T|rt2-p1|spawn wake timer1ms echo64|$common|s=10|t=30|end=$end|grace=15|pin=1,2,3|$list_at
aws-order|$T|rt2-p1|order-burst-32x200|$common|s=32|t=30|end=$end|grace=15|pin=1,2,3|$list_at"
ten() { [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 10 ]; }

if [ "$1" = boots ]; then
host
t "first boot: checks the CPU, builds, runs the ordinary pass and reboots" eval 'ran "^reboot" && [ ! -e "$q/host/s3/DONE" ] && [ "$(wc -l < "$q/host/builds" | tr -d " ")" = 6 ] &&
  [ "$(cat "$q/host/sweeps")" = "aws-unpinned|$T|rt2-p1|spawn wake timer1ms echo64|$common|s=10|t=30|end=$end|grace=15|pin=|$list_at" ]'
t "first boot: env.txt has glibc, the CPUs of the quiet pass and all eight programs" eval 'from phase1.tgz env.txt | grep -qx glibc=2.34 && from phase1.tgz env.txt | grep -qx cpus_1_2_3=free && [ "$(from phase1.tgz env.txt | grep -c "^target/release")" = 8 ]'
t "first boot: env.txt has the disk space that the builds left" eval 'from phase1.tgz env.txt | grep -qx disk_free_gb=11.8'
t "first boot: env.txt names the launch,its commit and the host once" eval '[ "$(from phase1.tgz env.txt | grep -E "^(run_id|sha|host_index)=" | sort | tr "\n" " ")" = "host_index=3 run_id=r sha=$SHA " ]'
: > "$q/host/sweeps"; boot2
t "second boot: tunes, then the quiet pass, then the order cell in the same state" eval 'done_is 0 && [ -s "$q/host/s3/phase2.tgz" ] && [ "$(cat "$q/host/sweeps")" = "$tuned" ]'
t "second boot: builds nothing" eval '! ran "^cargo"'
five() { local n k; for n in rt2-pre229 rt2-at229; do [ "$(grep -c "target/release-$n/async-runtime-latency rt2 spawn 1 10 .* {\"pin_core\":3}\$" "$q/host/runs")" = 5 ] || return 1
  for k in 1 2 3 4 5; do [ -s "$C/$n-$k.txt" ] || return 1; done; done; [ "$(wc -l < "$q/host/runs" | tr -d ' ')" = 10 ]; }
t "counters: five spawn runs of each of the two, with the settings of their trials" five
t "counters: under perf with the five counters, on the CPUs of the quiet pass" eval '[ "$(grep -c "^perf stat .*-e cycles,instructions,branches,branch-misses,L1-dcache-load-misses " "$q/host/cmds")" = 10 ] && [ "$(grep -c "^taskset -c 1,2,3 perf stat" "$q/host/cmds")" = 10 ]'
# the length of that name alone moves a program's times (A27), and "pre" is a letter longer than "at"
t "counters: all ten write their record to one name, and each record is kept under its own" eval '[ "$(sed -n "s/^.* rt2 spawn 1 10 \([^ ]*\) .*/\1/p" "$q/host/runs" | sort | uniq -c | awk "{print \$1}")" = 10 ] &&
  [ "$(cd "$C" && ls *.json | paste -sd" " -)" = "$(for n in rt2-at229 rt2-pre229; do for k in 1 2 3 4 5; do echo $n-$k.json; done; done | paste -sd" " -)" ]'
t "counters: neither of the two always goes first" eval '[ "$(sed -n "s#^.*target/release-rt2-\([a-z]*\)229/.*#\1#p" "$q/host/runs" | paste -sd" " -)" = "pre at at pre pre at at pre pre at" ]'
t "counters: they are in phase2.tgz and not in index.csv, and no file of them looks like a record" eval '[ "$(tar tzf "$q/host/s3/phase2.tgz" | grep -c "/counters/rt2-.*txt\$")" = 10 ] && [ "$(from phase2.tgz index.csv | wc -l | tr -d " ")" = 4 ] && [ -z "$(find "$C" -name "rep*")" ]'
t "counters: the note says that they are there" grep -qx "10 of 10 runs" "$C/notes.txt"
fi

# The table says which passes a host runs. Another plan is another table: the page has both passes on each host.
if [ "$1" = passes ]; then
has() { sed -E "s/^(3[|].*[|])[a-z,]*[|]none\$/\1$1|none/" configs/rt2/p1.hosts > "$q/repo/configs/rt2/p1.hosts"; }
has ordinary; host
t "ordinary alone: the ordinary pass, then the host is finished, with no reboot" eval 'done_is 0 && ! ran "^reboot" && [ -s "$q/host/s3/phase1.tgz" ] && [ "$(cut -d"|" -f1 "$q/host/sweeps")" = aws-unpinned ] && [ ! -s "$q/host/runs" ]'
has quiet; host
t "quiet alone: builds and reboots, and runs nothing before that" eval 'ran "^reboot" && [ "$(wc -l < "$q/host/builds" | tr -d " ")" = 6 ] && [ ! -s "$q/host/sweeps" ] && [ -s "$q/host/s3/phase1.tgz" ] && [ ! -e "$q/host/s3/DONE" ]'
boot2; t "quiet alone: after the reboot the tuning, the quiet pass, the order cell and the counters" eval 'done_is 0 && [ -s "$q/host/s3/phase2.tgz" ] && [ "$(cat "$q/host/sweeps")" = "$tuned" ] && ten'
has ordinary,quiet; host; boot2; t "both: the ordinary pass before the others" eval 'done_is 0 && [ "$(cut -d"|" -f1 "$q/host/sweeps" | tr "\n" " ")" = "aws-unpinned tune aws-pinned aws-order " ] && ten'
has quiet,ordinary; host; t "other words for the passes end the host before any build" eval 'done_is 66 && none'
fi

if [ "$1" = cpu ]; then
# a host whose CPU is not the one of the table ends before any build, and says so
for c in "0|$amd" "2|Intel(R) Xeon(R) Platinum 8375C CPU" "3|Intel(R) Xeon(R) Platinum 8488C" "4|Intel(R) Xeon(R) Platinum 8488C" "3|"; do
  cpu "${c#*|}"; host AS="${c%%|*}"
  t "host ${c%%|*} with '${c#*|}': ends before any build, with a clear line" eval 'done_is 66 && none && ! ran "^reboot" && grep -q "host ${c%%|*}: a .* has to have a .* nothing was built or measured" "$q/host/log" && [ -s "$q/host/s3/FAILED" ] && [ ! -e "$q/host/s3/phase1.tgz" ]'
done
cpu "$amd"; host AS=5; t "a host that is not in the table ends before any build" eval 'done_is 66 && none'
for c in "0|Intel(R) Xeon(R) Platinum 8488C" "4|Intel(R) Xeon(R) 6975P-C"; do cpu "${c#*|}"; states "0 1 2 3 4 5 6 7" 0 1 2; host AS="${c%%|*}"; t "host ${c%%|*} with '${c#*|}' runs" eval 'ran "^reboot" && [ -s "$q/host/s3/phase1.tgz" ]'; done
cpu "$amd"; states "0 1 2 3 4 5 6 7"
for w in SEEDED=11 MINUTES=1300; do host $w; t "a host that was started with $w, which is not in the table, ends before any build" eval 'done_is 66 && none'; done
fi

# The idle states, with the real scripts/round2_host_tune.sh. Host 3, a c6a.2xlarge, shows none (read on 2026-12-29) and runs its quiet pass without turning any off. The four others have
# to turn theirs off. Looked at before the build, so that no host pays for an ordinary pass that has no quiet one after it.
if [ "$1" = idle ]; then
xeon="Intel(R) Xeon(R) Platinum 8488C" granite="Intel(R) Xeon(R) 6975P-C" all="0 1 2 3 4 5 6 7" hosts=$q/repo/configs/rt2/p1.hosts
fresh() { cp configs/rt2/p1.hosts "$hosts"; echo member > "$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.partition"; echo ff > "$q/sysfs/devices/virtual/workqueue/cpumask"; }
word() { sed -E "s/^($1[|].*[|]ordinary,quiet)[|](off|none)\$/\1$2/" configs/rt2/p1.hosts; }   # $1 host, $2 what stands after its passes
early66() { done_is 66 && none && ! ran "^reboot" && grep -qF "$1" "$q/host/log" && grep -q "nothing was built or measured" "$q/host/log"; }
paid() { ran "^reboot" && [ "$(cut -d"|" -f1 "$q/host/sweeps")" = aws-unpinned ]; }   # the first boot went through
tune_txt() { from "$1" tune.txt; }
quiet_ran() { done_is 0 && [ "$(cut -d"|" -f1 "$q/host/sweeps" | paste -sd" " -)" = "aws-unpinned aws-pinned aws-order" ]; }
no_quiet() { done_is 1 && [ "$(cut -d"|" -f1 "$q/host/sweeps")" = aws-unpinned ] && [ ! -e "$q/host/s3/phase2.tgz" ] && tune_txt results.tgz | grep -qx tune_exit=1 && ! tune_txt results.tgz | grep -q "^idle_states_missing="; }

# early
fresh; cpu "$amd"; states "$all"; host; t "early: host 3 without idle states goes on" paid
boot2; t "tune: host 3 without idle states runs its quiet pass and the order cell" quiet_ran
t "tune: tune.txt says plainly that none was found and none turned off, and why that is allowed" eval 'tune_txt phase2.tgz | grep -qx tune_exit=0 && tune_txt phase2.tgz | grep -qx "idle_states_off=0 of 0 on the pinned CPUs" &&
  tune_txt phase2.tgz | grep -qx "idle_states_missing=allowed for host 3 by configs/rt2/p1.hosts"'
t "tune: the other settings of the quiet pass are made on it all the same" eval 'tune_txt phase2.tgz | grep -qx partition=root && tune_txt phase2.tgz | grep -qx workqueue_cpumask=00000011 && ran "^systemctl stop irqbalance"'
cp "$q/host/opt/b/results/rt2-p1/tune.txt" "$q/tune.first" || : > "$q/tune.first"; boot2   # no quiet pass, no file: the check is red, and those after it still run
t "a reboot in the quiet pass ends the host, and no run is made twice" eval 'done_is 1 && [ "$(wc -l < "$q/host/sweeps")" -eq 3 ] && grep -q "the quiet pass was started before" "$q/host/log" && cmp -s "$q/tune.first" "$q/host/opt/b/results/rt2-p1/tune.txt"'
for s in "0 1 2" 0; do fresh; states "$all" $s; host; t "early: host 3 that shows the states $s ends before any build" early66 "shows idle states"; done
states "$all"; states 2 1; host; t "early: host 3 with a state on one of the three CPUs ends too" early66 "shows idle states"
for h in "0|$xeon" "4|$granite"; do cpu "${h#*|}"
  states "$all"; host AS="${h%%|*}"; t "early: host ${h%%|*} without idle states ends before any build" early66 "shows no idle state that can be turned off"
  states "$all" 0; host AS="${h%%|*}"; t "early: host ${h%%|*} with state0 alone, which is polling, ends too" early66 "shows no idle state that can be turned off"
  states "$all" 0 1 2; states 3; host AS="${h%%|*}"; t "early: host ${h%%|*} without them on CPU 3 alone ends too" early66 "CPU 3 shows no idle state that can be turned off"
done
cpu "$xeon"; states "$all"; word 0 "|none" > "$hosts"; host AS=0; t "early: a c7i.2xlarge may not go without them, whatever its line says" early66 "shows no idle state that can be turned off"
cpu "$amd"; for w in "|off" "|maybe" "|None" "|none|none" ""; do word 3 "$w" > "$hosts"; host; t "early: host 3 with '$w' in its line needs idle states" early66 "shows no idle state that can be turned off"; done
fresh; cpu "$granite"; states "$all" 0 1 2; host AS=4
t "early: it only reads: after the ordinary pass every idle state is as it was, and so are the partition and the workqueues" eval 'paid && [ "$(cat "$q"/sys/cpu*/cpuidle/state*/disable | paste -sd" " - | tr -d " 0")" = "" ] &&
  [ "$(cat "$q/sysfs/fs/cgroup/bench.slice/cpuset.cpus.partition" "$q/sysfs/devices/virtual/workqueue/cpumask" | paste -sd" " -)" = "member ff" ]'

# the tuning, for a host that got through the first boot and is another one after it
boot2 AS=4; t "tune: host 4 turns its states off, and tune.txt has nothing about an exception" eval 'quiet_ran && tune_txt phase2.tgz | grep -qx "idle_states_off=6 of 6 on the pinned CPUs" && ! tune_txt phase2.tgz | grep -q "^idle_states_missing="'
fresh; states "$all" 0 1 2; host AS=4; states "$all"; boot2 AS=4; t "tune: host 4 without states has no quiet pass" no_quiet
fresh; states "$all" 0 1 2; host AS=4; ln -sf /dev/null "$q/sys/cpu2/cpuidle/state2/disable"; boot2 AS=4
t "tune: host 4 with one state of six that stays on has none either" eval 'no_quiet && tune_txt results.tgz | grep -qx "idle_states_off=5 of 6 on the pinned CPUs" && grep -q "only 5 of 6 idle states are off on the CPUs 1,2,3" "$q/host/log"'
fresh; cpu "$xeon"; states "$all" 0 1 2; host AS=0; states "$all"; word 0 "|none" > "$q/host/opt/b/configs/rt2/p1.hosts"; boot2 AS=0; t "tune: nor has a c7i.2xlarge whose line says that it may" no_quiet
cpu "$amd"; states "$all"
for w in "|off" "|maybe" ""; do fresh; host; word 3 "$w" > "$q/host/opt/b/configs/rt2/p1.hosts"; boot2; t "tune: nor has host 3 with '$w' in its line" no_quiet; done
fresh; host; states "1 2 3" 0 1 2; for c in 1 2 3; do for s in 1 2; do ln -sf /dev/null "$q/sys/cpu$c/cpuidle/state$s/disable"; done; done; boot2
t "tune: host 3 with states that stay on has no quiet pass" eval 'no_quiet && tune_txt results.tgz | grep -qx "idle_states_off=0 of 6 on the pinned CPUs"'
fresh; states "$all"; host; states 2 0; boot2; t "tune: host 3 with state0 on one CPU is not one without idle states" no_quiet
# no other round and no other stage. The table is there for all of them
other() { rc=0; rm -f "$q/tune.other"; fresh; (cd "$q/repo"; env -u ROUND Q="$q" SYSFS="$q/sysfs" PATH="$q/bin:$PATH" HOST_INDEX=3 PIN_CPUS=1,2,3 ISOLATED_CPUS=1,2,3,5,6,7 TUNE_FILE="$q/tune.other" "$@" bash scripts/round2_host_tune.sh) > "$q/log" 2>&1 || rc=$?; }
states "$all"; other ROUND=rt2 RT2_STAGE=p1; t "tune: host 3 of P1, asked directly" [ $rc = 0 ]
for v in "ROUND=rt2 RT2_STAGE=main" "ROUND=rt2" "ROUND=5" "ROUND=order RT2_STAGE=p1" "HOST_INDEX=3" "ROUND=rt2 RT2_STAGE=p1 TUNE_ONLY=idle" "ROUND=rt2 RT2_STAGE=p1 HOST_INDEX=" "ROUND=rt2 RT2_STAGE=p1 HOST_INDEX=5"; do other $v
  t "tune: no exception for '$v'" eval '[ $rc = 1 ] && grep -q "no idle state is off on the CPUs 1,2,3 (0 found)" "$q/log" && grep -qx tune_exit=1 "$q/tune.other"'; done
states "$all" 0 1 2; ln -sf /dev/null "$q/sys/cpu2/cpuidle/state2/disable"; for v in "ROUND=rt2 RT2_STAGE=main" "ROUND=5" "ROUND=rt2 RT2_STAGE=p1 TUNE_ONLY=idle"; do other $v
  t "tune: one state that stays on ends no other pass, as before: '$v'" eval '[ $rc = 0 ] && grep -qx "idle_states_off=5 of 6 on the pinned CPUs" "$q/tune.other"'; done
fi

if [ "$1" = ends ]; then
host FAIL_BUILD=12ad8bf8; t "a build that fails ends the host before the first run" eval 'done_is 101 && [ ! -s "$q/host/sweeps" ] && [ ! -e "$q/host/s3/phase1.tgz" ]'
host EQUAL=order_burst; t "two equal programs end the host before the first run" eval 'done_is 65 && [ ! -s "$q/host/sweeps" ]'
host STOP_IN=aws-unpinned; t "an ordinary pass that ends itself: exit 8, results.tgz and no reboot" eval 'done_is 8 && ! ran "^reboot" && [ -s "$q/host/s3/results.tgz" ] && [ ! -e "$q/host/s3/phase1.tgz" ]'
for l in aws-pinned aws-order; do host; : > "$q/host/sweeps"; boot2 STOP_IN=$l
  t "$l ends itself: exit 8, results.tgz with its line, nothing after it" eval 'done_is 8 && [ -s "$q/host/s3/phase1.tgz" ] && [ ! -e "$q/host/s3/phase2.tgz" ] && from results.tgz status.txt | grep -q "^STOPPED " && [ "$(tail -1 "$q/host/sweeps" | cut -d"|" -f1)" = $l ] && [ ! -s "$q/host/runs" ]'
done
fi

# Both boots once more with the real scripts/knob_sweep.sh and one block: 127 runs a pass, 3 of the order cell, then the 10 of the counters.
if [ "$1" = sweep ]; then
cp scripts/knob_sweep.sh "$q/repo/scripts/knob_sweep.sh"
D=$q/host/opt/b/results/rt2-p1
rows() { python3 - "$D/index.csv" "$D/binaries.txt" "$q/repo/$T" <<'P'
import collections, csv, sys
rows = list(csv.DictReader(open(sys.argv[1])))
built = {p: (c, s) for p, c, s in (ln.strip().split("|") for ln in open(sys.argv[2]))}
binary = {ln.split("|")[0]: ln.split("|")[1] for ln in open(sys.argv[3]) if ln.strip() and ln[0] != "#"}
wrong = [r["trial"] for r in rows if (r["commit"], r["bin_sha256"]) != built[binary[r["trial"]]] or r["seed"] != "14"]
print(*(f"{k}={n}" for k, n in sorted(collections.Counter(r["label"] for r in rows).items())), *(f"wrong={t}" for t in wrong))
P
}
timed() { [ "$(sed -E 's/^.* (spawn|wake|timer1ms|echo64|order-burst-32x200) ([0-9]+ [0-9]+) .*/\1 \2/' "$q/host/runs" | sort -u | paste -sd, -)" = "$1" ]; }
host BLOCKS=1
t "real sweep, first boot: a block of the ordinary pass, each row with the commit and hash of its own build" eval 'ran "^reboot" && [ ! -e "$q/host/s3/DONE" ] && [ "$(rows)" = "aws-unpinned=127" ]'
t "real sweep, first boot: 10 s a run, 30 s for timer1ms" timed "echo64 1 10,spawn 1 10,timer1ms 1 30,wake 1 10"
boot2 BLOCKS=1
t "real sweep, second boot: a block of the quiet pass and of the order cell, and no run failed" eval 'done_is 0 && [ "$(rows)" = "aws-order=3 aws-pinned=127 aws-unpinned=127" ] && ! grep -q "^FAILED" "$D/status.txt"'
t "real sweep, second boot: 32 s for the order cell, and the counters after it" eval 'timed "echo64 1 10,order-burst-32x200 1 32,spawn 1 10,timer1ms 1 30,wake 1 10" && [ "$(wc -l < "$q/host/runs" | tr -d " ")" = 267 ] && grep -qx "10 of 10 runs" "$C/notes.txt"'
t "real sweep: phase2.tgz has the three plans and all 257 rows" eval '[ "$(tar tzf "$q/host/s3/phase2.tgz" | grep -cE "/order-aws-(unpinned|pinned|order)-seed14[.]txt\$")" = 3 ] && [ "$(from phase2.tgz index.csv | wc -l | tr -d " ")" = 258 ]'
fi

if [ "$1" = counters ]; then
# the counters never cost the host its results
quiet() { host; boot2 "$@"; }
without() { done_is 0 && [ -s "$q/host/s3/phase2.tgz" ] && grep -q "$1" "$C/notes.txt"; }
quiet FAIL='^dnf .*perf'; t "no perf: said, and the host is a finished one" eval 'without "perf cannot be installed" && [ ! -s "$q/host/runs" ]'
quiet PERF_SAYS='<not supported>,,cycles'; t "no counters: said, and the host is a finished one" without "this host gives no counters"
# the EPYC 7R13 of host 3 gives none (seen on 2026-12-29). perf then writes words where the number stands, and nothing may turn them into a zero
t "no counters: each file keeps perf's words and has no number" eval '[ "$(cat "$C"/rt2-*.txt | sort -u)" = "<not supported>,,cycles" ] && [ "$(ls "$C"/rt2-*.txt | wc -l)" -eq 10 ]'
t "no counters: no script reads these files. One that does has to tell <not supported> from 0, and gets its test here" eval '! grep -lE "[^a-z_]counters([/\"]|$)" scripts/*.py && [ "$(grep -lE "p1/counters|OUT/rt2-" scripts/*.sh)" = scripts/p1_host.sh ]'
quiet FAIL_RUN=1; t "runs that fail under perf: said, and the host is a finished one" without "^0 of 10 runs"
# all ten and the installation may take 435 s: they start only when that is over 300 s before the deadline
quiet NOW=$((end-435)); t "counters: start when they just end in time" eval 'without "10 of 10 runs" && [ "$(wc -l < "$q/host/runs" | tr -d " ")" = 10 ]'
quiet NOW=$((end-434)); t "counters: not one second later" eval 'without "no time" && [ ! -s "$q/host/runs" ]'
fi
[ $bad = 0 ] || { echo "the last runs: $(tail -3 "$q/host/runs" 2>/dev/null)"; echo "the last log: $(tail -3 "$q/host/log" 2>/dev/null)"; }
exit $bad

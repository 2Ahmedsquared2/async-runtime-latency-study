#!/usr/bin/env bash
# A host of the paid latency run P1 (docs/p1-registration.md) on a mock machine: round2_user_data.sh with RT2_STAGE=p1, scripts/p1_build.sh and scripts/p1_host.sh.
# The script under test shuts its host down. It runs here only as a copy with every path moved under $q and every system command a stub; the checks
# before the first boot stop the test if either is not so. Runs on a Mac or Linux. Every check runs even after a failure.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset BINARIES TRIALS_FILE END_BY TRIAL_GRACE_S PIN ISOLATE STATUS_FILE TRIAL_HOOK HOST_INDEX ROUND RT2_STAGE RUNS SEED WORKLOADS WARMUP_S MEASURE_S MEASURE_S_timer1ms ARL_PLANT_NS
q=$(mktemp -d "${TMPDIR:-/tmp}/p1-host.XXXXXX"); trap 'rm -rf "${q:?}"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
die() { echo "STOP: $*" >&2; exit 1; }
sha() { sha256sum "$1" 2>/dev/null | cut -d' ' -f1; }
SHA=$(printf 'c%.0s' {1..40}); export SHA   # the launch commit
mkdir -p "$q/bin" "$q/repo"; cp -R scripts configs "$q/repo/"

# ---- the commits: whole ones, in one place, the same as on the page and in the scorer ----
list=$(bash scripts/p1_build.sh list 2>/dev/null || true)
t "builds: five names, each with a whole commit" eval '[ "$(grep -cE "^rt2-(pre|at)[0-9]{3}[|][0-9a-f]{40}\$" <<< "$list")" = 5 ] && [ "$(wc -l <<< "$list" | tr -d " ")" = 5 ]'
t "builds: they are the commits of the page" eval '[ "$(sed -E "s/[|](.{8}).*/ \1/" <<< "$list")" = "$(sed -nE "s/^[|] .(rt2-(pre|at)[0-9]+). [|] .([0-9a-f]{8}). [|].*/\1 \3/p" docs/p1-registration.md)" ]'
t "builds: they are the commits of the scorer" eval '[ "$(sed -E "s/[|](.{8}).*/ \1/" <<< "$list")" = "$(cd scripts && python3 -c "import p1_verdict as p; print(*(f\"{n} {c}\" for n, c in p.COMMITS.items() if n.startswith(\"rt2-\")), sep=\"\n\")")" ]'
t "builds: no other script or launcher names one of them" eval '! grep -lE "$(cut -d"|" -f2 <<< "$list" | paste -sd"|" -)" scripts/*.sh scripts/*.py | grep -v "^scripts/p1_build.sh\$"'

# ---- stubs. Each logs one line to cmds. FAIL is a pattern of calls that fail ----
STUBS="aws shutdown reboot systemctl dnf curl git cargo rustc date sleep logger tee tar taskset nproc sync journalctl perf timeout getconf"
TAR=$(command -v tar); export TAR
cat > "$q/bin/stub" <<'S'
#!/bin/bash
me=${0##*/}; H=$Q/host
case $me in date|rustc|tee|logger|tar|nproc|getconf) ;; *) echo "$me $*" >> "$H/cmds" ;; esac
[[ -z "${FAIL:-}" || ! "$me $*" =~ $FAIL ]] || { echo "$me: failed" >&2; exit 9; }
case $me in
  aws) [ "$1 $2" = "s3 cp" ] || exit 9; k=${4#s3://b/r/host-*/}; mkdir -p "$(dirname "$H/s3/$k")"; cp "$3" "$H/s3/$k" ;;
  curl) echo : ;;
  date) [ "$1" = -d ] && echo 9999999999 || echo "${NOW:-9999900000}" ;;
  taskset) shift 2; exec "$@" ;;
  timeout) while [[ "$1" = -* ]]; do [ "$1" != -k ] || shift; shift; done; shift; exec "$@" ;;
  nproc) echo "${NPROC:-3}" ;;
  getconf) echo "glibc 2.34" ;;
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
printf '#!/bin/bash\necho "$0 $* ${ARL_KNOBS:-}" >> "$Q/host/runs"\n[ -z "${FAIL_RUN:-}" ] || exit 3\necho "{}" > "$5"\n' > "$q/fakebin"
chmod +x "$q/bin/stub" "$q/fakebin"; for c in $STUBS; do ln -s stub "$q/bin/$c"; done

# ---- scripts/p1_build.sh in a checkout of its own ----
B=$q/host/opt/b
build() { rm -rf "$q/host"; mkdir -p "$q/host/opt"; cp -R "$q/repo" "$B"; echo "$SHA" > "$B/head"; : > "$q/host/builds"; rc=0
  (cd "$B"; ${EDIT:-:}; env Q="$q" PATH="$q/bin:$PATH" TRIALS_FILE=configs/rt2/p1.trials BINARIES=results/x/binaries.txt "$@" bash scripts/p1_build.sh) > "$q/log" 2>&1 || rc=$?; }
binaries() { cat "$B/results/x/binaries.txt" 2>/dev/null; }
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
exit $bad

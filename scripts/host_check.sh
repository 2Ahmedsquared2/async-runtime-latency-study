#!/usr/bin/env bash
# Checks on a real host before a paid round: the Linux gate and the reboot checks of PR 75. Starts paid hosts, so only
# with the same approval as scripts/round2_launch.sh, which it calls from a copy whose host script also loads
# scripts/host_check_probe.sh. One small host per check; each ends itself.
#   scripts/host_check.sh launch [check...]   default: all but combos, in parallel (needs CONFIRM_LAUNCH=yes, else a dry run)
#   scripts/host_check.sh read <check> <dir>  judge a collected host folder: PASS or FAIL per line, exit 1 on a FAIL
# gate      scripts/local-checks.sh on Linux, and where each runtime's wake notifier runs; 120 min at most (2026-12-18), the checks
#           under `timeout 100m`, the log uploaded every 30 s
# combos    scripts/round3_combo_check.sh, both sides of configs/round3/incompatible, except the settings in configs/round3/skip;
#           only when named, 180 min at most
# normal    a short round 2, both phases, through the real upload role; collect must exit 0
# tunefail  the same with a failing host tune: DONE not 0, no phase2.tgz, collect exits 2
# unclean   power-cut style reboot in phase 1: the host ends on the next boot
# nophase2  planned reboot without the phase-2 unit: the host ends at the deadline
# past      reboot with the deadline in the past: the host ends during the boot
# For the last three, the instance state must read `terminated`, and its time is compared with the probe's deadline.
# Env as for scripts/round2_launch.sh. State files go to STATE_DIR (.round2 here).
set -euo pipefail
cd "$(dirname "$0")/.."
DEFAULT="gate normal tunefail unclean nophase2 past"; ALL="$DEFAULT combos"
case "${1:-}" in
launch)
  shift; [ $# -gt 0 ] || set -- $DEFAULT
  sha=$(git rev-parse HEAD); export GIT_SHA=$sha STATE_DIR=${STATE_DIR:-.round2}
  case $STATE_DIR in /*) ;; *) STATE_DIR=$PWD/$STATE_DIR ;; esac   # the launcher runs from a temp copy that is deleted
  raw=https://raw.githubusercontent.com/2Ahmedsquared2/async-runtime-latency-study/$sha/scripts/host_check_probe.sh
  at='source /root/.cargo/env 2>/dev/null || true'
  [ "$(grep -cxF "$at" scripts/round2_user_data.sh)" = 1 ] || { echo "REFUSED: the line to hook into is not in round2_user_data.sh once" >&2; exit 1; }
  # The most a host can cost: its own deadline at the hourly price.
  cost() { awk -v m="$1" -v r="${HOURLY_USD:-0.357}" 'BEGIN{printf "%.1f h, at most $%.2f at $%s/h", m/60, m/60*r, r}'; }
  hosts=0; total=0
  for c; do
    case " $ALL " in *" $c "*) ;; *) echo "no check $c; one of: $ALL" >&2; exit 64 ;; esac
    # b, the launcher's cap, has to allow m: at $0.357/h it gives b*151 min. gate and combos together stay within $2.
    # gate: 120 min since 2026-12-18 (was 90; its checks ran into the cap), so b=0.8 (0.8*151 = 120.8 min).
    b=1; case $c in gate) m=120 b=0.8 ;; combos) m=180 b=1.2 ;; normal) m=60 ;; tunefail) m=45 ;; *) m=12 ;; esac
    w=$(mktemp -d); mkdir "$w/scripts" "$w/configs"; cp scripts/round2_*.sh "$w/scripts/"; cp -R configs/. "$w/configs/"
    echo "gitdir: $(git rev-parse --absolute-git-dir)" > "$w/.git"
    awk -v at="$at" -v c="$c" -v u="$raw" '{print} $0==at {
      print "[ -s /opt/probe.sh ] || curl -sSfL --retry 5 " u " -o /opt/probe.sh"; print "HOST_CHECK=${HOST_CHECK:-" c "}; . /opt/probe.sh"}' \
      scripts/round2_user_data.sh > "$w/scripts/round2_user_data.sh"
    echo "== $c"
    rc=0; ( cd "$w"; export ROUND=2 PHASES=2 HOSTS=1 RUNS=1 WARMUP_S=1 MEASURE_S=3 MEASURE_S_timer1ms=5 MAX_RUN_MIN=$m BUDGET_USD=$b
      scripts/round2_launch.sh launch ) || rc=$?
    rm -rf "$w"; [ $rc = 0 ] || { echo "$c: launch failed ($rc)" >&2; exit $rc; }
    echo "$c: the host ends itself after $m min = $(cost $m)"; hosts=$((hosts+1)); total=$((total+m))
  done
  echo "TOTAL: $hosts host(s), $(cost $total)" ;;
read)
  c=${2:?check}; d=${3:?folder of one host}; bad=0
  is() { if eval "$2" >/dev/null 2>&1; then echo "PASS $c: $1"; else echo "FAIL $c: $1"; bad=1; fi; }
  b1=$d/probe-boot1.txt; b2=$d/probe-boot2.txt
  case $c in
  gate)
    is "local checks" "grep -q '^ALL CHECKS PASSED' $d/gate.txt && tail -1 $d/gate.txt | grep -q ' exit=0$'"
    n=$d/notifier.txt
    # The value goes through eval in is(): only a CPU list gets there. Anything else counts as no list, which fails each check below.
    cpus_of() { local LC_ALL=C v; v=$(awk -v r="$1" '/^## /{k=$2} k==r && sub(/^notifier_affinity=/,"")' "$n" 2>/dev/null) || true
      [[ ! "$v" =~ ^[0-9,-]+$ ]] || echo "$v"; }
    is "notifier step: all 12 runs ended with 0" "[ \$(grep -cx exit=0 $n) = 12 ]"
    for r in glommio compio monoio busypoll smol; do
      a=$(cpus_of $r-pin1); is "$r pinned to CPU 1: the notifier may not use it (${a:-no CPU list})" "[ -n '$a' ] && [[ ',$a,' != *,1,* ]]"; done
    a=$(cpus_of tokio-base); b=$(cpus_of tokio-pinned); is "tokio pinned: the notifier has the same CPUs as in its base (${b:-no CPU list})" "[ -n '$a' ] && [ '$a' = '$b' ]"
    for r in tokio-ct tokio-mt smol glommio compio; do
      a=$(cpus_of $r-taskset1); is "$r on one CPU: so is the notifier (${a:-no CPU list})" "[ '$a' = 1 ]"; done ;;
  combos)
    # The file that each part has to give is worked out here, from this checkout's trials files and table, and compared whole.
    # No text of a collected file is printed or used, but for a commit and an exit status made of hex digits and digits.
    t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
    is "the host ran to the end, exit 0" 'tail -1 "$d/combos.txt" | grep -Eqx "sha=[0-9a-f]{40} exit=0"'
    echo "commit on the host: $({ tail -1 "$d/combos.txt" 2>/dev/null || true; } | sed -nE 's/^sha=([0-9a-f]{40}) exit=[0-9]+$/\1/p')"
    is "that commit is the one of this checkout" '[ "$(tail -1 "$d/combos.txt" | cut -d" " -f1)" = "sha=$(git rev-parse HEAD)" ]'
    for part in allowed refused; do
      o=--refused; [ $part = refused ] || o=""; f=$d/$part.csv; [ -f "$f" ] || f=/dev/null
      RUNTIMES="" bash scripts/round3_combo_check.sh $o --expect > "$t/want" || { echo "FAIL combos: this checkout gives no plan"; exit 1; }
      n=$(($(wc -l < "$t/want") - 1))
      is "$part.csv: $n runs, each $part as the table says" '[ $n -gt 0 ] && cmp -s "$t/want" "$f"'
      awk -F, '{k=$1 FS $2 FS $3 FS $4} !want{got[k]=$0; code[k]=$5; next} FNR==1{next}
        !(k in got){if(!miss++) first=$2 " + " $3 " on " $4; next} {done++}
        got[k]!=$0{print "  not as expected: " $1 " " $2 " + " $3 " on " $4 ", exit " (code[k]~/^[0-9]+$/ ? code[k] : "?") ", expected " $5}
        END{if(miss) printf "  %d runs done, %d missing, the first is %s\n", done, miss, first}' "$f" want=1 "$t/want"
    done ;;
  normal)
    is "DONE exit=0" "head -1 $d/DONE | grep -qx exit=0"
    is "no failed trial" "! grep -q ^FAILED $d/DONE"
    # Every line up to rc= counts. Left out: one notice about a unit of Amazon Linux itself, which systemd prints on every such host.
    verify_clean() { awk '/^## /{v=/systemd-analyze verify/; n+=v; next} !v{next} /^rc=/{v=0; if($0=="rc=0") ok++; next}
      /^\/usr\/lib\/systemd\/system\/acpid\.socket:[0-9]+: .* legacy directory \/var\/run\/,/{next} {bad=1} END{exit !(n && ok==n && !bad)}' "$b2"; }
    # 1-3,5 becomes "1 2 3 5 ", sorted, each number once; nothing for a value that is not a CPU list.
    cpu_set() { local v; v=$(sed -n "s/^$1//p" "$b2" 2>/dev/null) || true
      [[ "$v" =~ ^[0-9]{1,4}(-[0-9]{1,4})?(,[0-9]{1,4}(-[0-9]{1,4})?)*$ ]] || return 0
      tr , '\n' <<<"$v" | awk -F- '{for(i=$1+0;i<=$NF+0;i++) print i}' | sort -nu | tr '\n' ' '; }
    is "units load without a message" verify_clean
    is "deadline unit active after the reboot" "grep -A1 'is-active round2-deadline' $b2 | grep -qx active"
    is "partition root" "grep -qx '.*bench.slice/cpuset.cpus.partition:root' $b2"
    want=$(cpu_set ISOLATE=); have=$(cpu_set '.*bench.slice\/cpuset.cpus.effective:')
    is "bench.slice has the isolated CPUs" '[ -n "$want" ] && [ "$want" = "$have" ]'
    is "idle states seen and off (a FAIL with no states listed means the type has none: the plan must then say so)" "grep -q 'state[1-9]*/disable:1' $b2"
    for r in phase1 phase2; do
      is "pinned and unpinned rows: $r.tgz holds 50 trials" "[ \$(tar tzf $d/$r.tgz | grep -c 'aws-$([ $r = phase1 ] && echo un)pinned/.*/rep1.json') = 50 ]"; done
    # A multi-thread runtime must use more than one CPU when pinned.
    for r in "tokio-knob spawn" "smol spawn" "compio-knob wake" "glommio-knob wake" "monoio-knob wake"; do
      is "$r, pinned: more than one CPU" "[ \$(grep '^THREAD phase2 $r ' $b2 | awk '{print \$NF}' | sort -u | wc -l) -gt 1 ]"; done
    echo "cpuset and workqueue values, to read:"; grep -E '^(ISOLATE|PIN)=|effective|^[0-9a-f,]{2,}$' "$b2" || true ;;
  tunefail)
    is "DONE not 0" "! head -1 $d/DONE | grep -qx exit=0"; is "no phase2.tgz" "[ ! -e $d/phase2.tgz ]"; is "results.tgz kept" "[ -s $d/results.tgz ]" ;;
  unclean|nophase2|past)
    is "first boot seen" "[ -s $b1 ]"; echo "deadline: $(grep -h -A1 round2.deadline "$b1" "$b2" 2>/dev/null | grep -E '^[0-9]+$' | tail -1)"
    if [ "$c" = nophase2 ]; then is "deadline unit active after the reboot" "grep -A1 'is-active round2-deadline' $b2 | grep -qx active"; fi
    echo "the instance must read terminated; unclean and past: within 4 minutes of the reboot, nophase2: at the deadline" ;;
  *) echo "no check $c" >&2; exit 64 ;;
  esac
  exit $bad ;;
*) echo "usage: $0 launch [check...] | read <check> <dir>" >&2; exit 64 ;;
esac

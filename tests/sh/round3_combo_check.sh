#!/usr/bin/env bash
# scripts/round3_combo_check.sh with a fake binary: it runs every pair the table allows and one line with all settings that go
# together, never a listed pair; it writes one CSV row per run and ends non-zero when an allowed pair is refused.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"; s="$root/scripts/round3_combo_check.sh"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/r3combo.XXXXXX")"; trap 'rm -rf "$tmp"' EXIT
fail() { echo "FAIL: $1" >&2; exit 1; }
cd "$tmp"; mkdir -p target/release target/release-mimalloc
# The fake refuses as the code does (exit 2), SQPOLL with COOP_TASKRUN included, which the code refuses before the kernel can.
# FAKE_REFUSE is a runtime it refuses as the kernel would (exit 3) when two keys are set.
cat > target/release/async-runtime-latency <<'EOF'
#!/usr/bin/env bash
echo "$1|$2|$3|$4|${ARL_KNOBS:-}|${SMOL_THREADS:-}" >> "$FAKE_LOG"
case "${ARL_KNOBS:-}" in *coop_taskrun*sqpoll*|*sqpoll*coop_taskrun*|*legacy*sqpoll*|*sqpoll*legacy*|*legacy*taskrun*|*taskrun*legacy*|*legacy*issuer*|*issuer*legacy*|*legacy*entries*|*entries*legacy*|*legacy*timer*|*timer*legacy*|*sqpoll*defer*|*defer*sqpoll*) [ "${FAKE_TAKE:-}" = 1 ] || { echo "cannot" >&2; exit 2; } ;; esac
case "$1|${ARL_KNOBS:-}" in "${FAKE_REFUSE:-none}|"*,*) echo "NOT RUN" >&2; exit 3 ;; esac
[ "${FAKE_SILENT:-}" = 1 ] || echo '{}' > "$5"
EOF
chmod +x target/release/async-runtime-latency
export FAKE_LOG="$tmp/log"

# No binary of the mimalloc build: stop before the first run.
rc=0; OUT=none.csv RUNTIMES=compio-knob bash "$s" > out 2>&1 || rc=$?
[ "$rc" = 2 ] && [ ! -e none.csv ] && [ ! -e log ] || fail "missing binary: exit $rc, $(cat out)"
cp target/release/async-runtime-latency target/release-mimalloc/

# --plan counts and starts nothing.
bash "$s" --plan > plan; [ ! -e log ] || fail "--plan started a run"
grep -Eq '^[0-9]+ runs, about [0-9]+ s$' plan || fail "plan: $(cat plan)"

OUT=ok.csv RUNTIMES="monoio-knob uring-fixed" bash "$s" > out 2>&1 || fail "all accepted, but: $(tail -3 out)"
[ "$(head -1 ok.csv)" = "runtime,trial_a,trial_b,workload,exit,accepted|refused" ] || fail "header: $(head -1 ok.csv)"
runs="$(sed -n 's/^\([0-9]*\) runs, about.*/\1/p' out)"
[ "$runs" = "$(wc -l < log | tr -d ' ')" ] && [ "$runs" = "$(($(wc -l < ok.csv) - 1))" ] || fail "$runs runs announced, not as many started or written"
[ "$(head -1 out)" = "$runs runs, about $runs s" ] || fail "the count is not printed first: $(head -1 out)"
[ "$(grep -c '^monoio-knob,monoio-pin1,monoio-legacy,' ok.csv)" = 4 ] || fail "a pair does not run on the four workloads"
! grep -E '^monoio-knob,(monoio-coop,monoio-defer|monoio-legacy,monoio-sqpoll1|monoio-pin1,monoio-pin3),' ok.csv || fail "a listed pair or two values of one setting were run"
grep '^monoio-knob,monoio-sqpoll,\|,monoio-sqpoll,' ok.csv | grep -q monoio-pin1 || fail "a setting of round 2 only is not paired"
[ "$(grep '^uring-fixed,' ok.csv)" = "uring-fixed,all,uring-regbuf,echo64,0,accepted" ] || fail "uring-fixed: $(grep '^uring-fixed,' ok.csv)"
[ "$(grep -c '^monoio-knob,all,[a-z0-9+-]*,' ok.csv)" = 4 ] || fail "no line with all settings"
grep '^monoio-knob,all,' ok.csv | grep -q 'monoio-singleissuer.*monoio-cq4096.*monoio-mimalloc' || fail "the line with all settings is not the largest set"
grep -q '^monoio-knob|spawn|0|1|' log || fail "not started with no warm-up and 1 s"

# An allowed pair that the kernel refuses: every run is still made, the exit is 1 and the pair is named.
rc=0; OUT=bad.csv RUNTIMES=glommio-knob FAKE_REFUSE=glommio-knob bash "$s" > out 2>&1 || rc=$?
[ "$rc" = 1 ] || fail "refused pair: exit $rc"
grep -q '^glommio-knob,glommio-ring32,glommio-iomem2m,echo64,3,refused$' bad.csv || fail "no refused row"
grep -q 'refused: glommio-knob glommio-ring32 glommio-iomem2m' out || fail "the refused pair is not named"
[ "$(sed -n 's/^\([0-9]*\) runs, about.*/\1/p' out)" = "$(($(wc -l < bad.csv) - 1))" ] || fail "stopped at the first refusal"

runs="$(($(wc -l < bad.csv) - 1))"
# After the last workload of a pair one line says that the pair is done, so a log that was cut off says how far it came.
grep -Eq "^\\[$runs/$runs, [0-9]+ s\\] done: glommio-knob all " out || fail "no line for the last pair: $(tail -3 out)"
[ "$(grep -c '\] done: ' out)" = "$((runs / 4))" ] || fail "not one line per pair"

# --expect prints the file that a run gives when the table is right, and starts nothing.
before="$(wc -l < log)"; RUNTIMES="monoio-knob uring-fixed" bash "$s" --expect > want.csv
cmp want.csv ok.csv || fail "--expect is not the CSV of a run in which all went as the table says"

# --refused runs the listed pairs whose reason says that the code (exit 2) or the kernel (exit 3) refuses them, and no other.
[ "$(wc -l < log)" = "$before" ] || fail "--expect started a run"
OUT=ref.csv bash "$s" --refused > out 2>&1 || fail "all listed pairs refused, but: $(tail -3 out)"
bash "$s" --refused --expect > want.csv; cmp want.csv ref.csv || fail "--refused --expect is not the CSV of the run"
rows="$(grep -cE '^[^#]*\|the (code|kernel) refuses it' "$root/configs/round3/incompatible")"
[ "$rows" -gt 0 ] && [ "$(($(wc -l < ref.csv) - 1))" = "$((rows * 4))" ] || fail "$rows listed pairs to refuse, but $(($(wc -l < ref.csv) - 1)) runs"
# SQPOLL with COOP_TASKRUN is EINVAL in the kernel, so the code refuses it first (exit 2) and the table says so.
grep -q '^monoio-knob,monoio-sqpoll,monoio-coop,spawn,2,refused$' ref.csv || fail "no row for the pair the kernel would refuse"
grep -q '^monoio-knob,monoio-legacy,monoio-timerfd,echo64,2,refused$' ref.csv || fail "no code row"
! grep -q '^tokio-knob' ref.csv || fail "a pair that is listed for another reason was run"
rc=0; OUT=taken.csv FAKE_TAKE=1 bash "$s" --refused > out 2>&1 || rc=$?
[ "$rc" = 1 ] && grep -q '^monoio-knob,monoio-legacy,monoio-timerfd,echo64,0,accepted$' taken.csv || fail "a listed pair was taken: exit $rc"
grep -q 'not as the table says: monoio-knob monoio-legacy monoio-timerfd' out || fail "the pair that was taken is not named"
rc=0; bash "$s" --nope > out 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "unknown option: exit $rc"

# Exit 0 without a result is not accepted; an old CSV is never written over; an unknown runtime is an error.
rc=0; OUT=silent.csv RUNTIMES=uring-fixed FAKE_SILENT=1 bash "$s" > out 2>&1 || rc=$?
[ "$rc" = 1 ] && grep -q ',0,refused$' silent.csv || fail "a run without a result was accepted"
rc=0; OUT=ok.csv bash "$s" > out 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "wrote over ok.csv"
rc=0; OUT=x.csv RUNTIMES=nope bash "$s" > out 2>&1 || rc=$?; [ "$rc" = 2 ] || fail "unknown runtime: exit $rc"
# configs/round3/skip: a listed setting is in no pair and not in "all"; an unlisted one is. The list in the repo holds glommio-preempt10us.
grep -q '^glommio-knob|glommio-preempt10us|' "$root/configs/round3/skip" || fail "the skip list does not hold glommio-preempt10us"
! grep -q 'preempt10us' bad.csv || fail "a listed setting was run: $(grep preempt10us bad.csv | head -2)"
grep -q ',glommio-ring32,' bad.csv || fail "an unlisted glommio setting was skipped too"
echo '# nothing is skipped' > none.skip
OUT=noskip.csv RUNTIMES=glommio-knob SKIP_FILE="$tmp/none.skip" bash "$s" > out 2>&1 || fail "no skip file: $(tail -3 out)"
grep -q ',glommio-preempt10us,' noskip.csv || fail "with an empty skip list, preempt10us is not run"
printf 'glommio-knob|glommio-ring32|only ring32\n' > one.skip
OUT=one.csv RUNTIMES=glommio-knob SKIP_FILE="$tmp/one.skip" bash "$s" > out 2>&1 || fail "one.skip: $(tail -3 out)"
! grep -q ',glommio-ring32,' one.csv && grep -q ',glommio-preempt10us,' one.csv || fail "a skip list of one setting skipped the wrong ones"
# A row for a setting that does not exist, or without a reason, stops the run before anything starts.
for bad in 'glommio-knob|glommio-nope|a reason' 'glommio-knob|glommio-ring32|' 'compio-knob|glommio-ring32|wrong runtime'; do
  printf '%s\n' "$bad" > bad.skip; before="$(wc -l < log)"; rc=0
  OUT=badskip.csv RUNTIMES=glommio-knob SKIP_FILE="$tmp/bad.skip" bash "$s" > out 2>&1 || rc=$?
  [ "$rc" = 2 ] && [ ! -e badskip.csv ] && [ "$(wc -l < log)" = "$before" ] || fail "bad skip row '$bad': exit $rc"
done
echo "ok: round3_combo_check"

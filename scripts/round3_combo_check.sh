#!/usr/bin/env bash
# Which settings of one runtime does this Linux host take together? Run it before a host is paid for a round 3 that merges them.
# It starts the real binary (1 s, no warm-up) for every pair of settings of rounds 1 and 2 that configs/round3/incompatible does not
# list, and once per runtime with the largest set of settings that go together ("all" in column trial_a). Nothing here is a measurement.
# configs/round3/skip lists the settings that are left out of every pair, with the reason (SKIP_FILE=other overrides it, for the test).
# Usage, from the folder that holds target/: OUT=combos.csv [RUNTIMES="monoio-knob smol"] scripts/round3_combo_check.sh [--refused] [--plan|--expect]
#   --plan prints the number of runs and the seconds and starts nothing.
#   --expect prints the CSV that a run gives when the table is right, and starts nothing.
#   --refused runs the other side of the table: the listed pairs whose reason says that the code (exit 2) or the kernel (exit 3) refuses
#     them. The pairs listed as "no effect" or "not measurable" are taken by both, so they are in neither run.
# CSV: runtime,trial_a,trial_b,workload,exit,accepted|refused. Exit 3 of the binary = the kernel refused the ring (tests/round2_trials.rs).
# Exit 0: all as the table says. 1: at least one is not; each is named when it happens. 2: nothing was run.
# SO_BUSY_POLL above net.core.busy_poll needs CAP_NET_ADMIN, so run it as the user that runs the sweep, or every smol-busypoll50 pair fails.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
mode=run; side=""
for o; do case "$o" in --refused) side=refused ;; --plan|--expect) mode="$o" ;; *) echo "usage: OUT=FILE $0 [--refused] [--plan|--expect]" >&2; exit 2 ;; esac; done
# One line per run: expected exit|trial_a|trial_b|workload|name|binary|runtime|env. The rules for a setting, a pair and a trial line are round3_trials.py's own.
plan="$(HERE="$here" SKIP_FILE="${SKIP_FILE:-$here/../configs/round3/skip}" RUNTIMES="${RUNTIMES:-}" SIDE="$side" python3 -B - <<'EOF'
import itertools, os, sys
sys.path.insert(0, os.environ["HERE"])
import round3_trials as r
trials = r.known(r.KNOWN); ch = r.settings(trials); bases = r.bases(trials, "rounds 1 and 2"); table = r.incompatible(trials)
wanted = os.environ["RUNTIMES"].split() or list(bases)
if set(wanted) - set(bases): r.die(f"unknown runtime in RUNTIMES: {' '.join(sorted(set(wanted) - set(bases)))}")

# configs/round3/skip: runtime|setting|reason. A listed setting, under any name of the same change, is in no pair and not in "all".
skip_file = os.environ["SKIP_FILE"]
skipped = set()
for line in open(skip_file).read().splitlines():
    if not line or line.startswith("#"): continue
    rt, name, why = (line.split("|", 2) + ["", ""])[:3]
    if name not in ch or trials[name].rt != rt or not why.strip(): r.die(f"{skip_file}: not a setting of that runtime, or no reason: {line}")
    skipped |= {n for n in ch if trials[n].rt == rt and ch[n] == ch[name]}

def together(a, b):
    if ch[a].keys() & ch[b].keys(): return False
    return not any(r.holds(ch[x], ch[p]) and r.holds(ch[y], ch[q]) for p, q, _ in table for x, y in ((a, b), (b, a)))

def largest(names):
    """The largest set in which every two go together; the first in file order when several are as large."""
    if not names: return []
    with_first = [names[0]] + largest([n for n in names[1:] if together(names[0], n)])
    without = largest(names[1:]) if len(with_first) < len(names) else []
    return with_first if len(with_first) >= len(without) else without

def show(want, rt, a, b, parts):
    for wl in ["echo64"] if rt == "uring-fixed" else ["spawn", "wake", "timer1ms", "echo64"]:
        print(f"{want}|{a}|{b}|{wl}|{r.line('combo', bases[rt], r.combine(parts, ch))}")

if os.environ["SIDE"]:
    said = {"the code refuses it": 2, "the kernel refuses it": 3, "no effect": None, "not measurable": None}
    for a, b, why in table:
        want = [x for start, x in said.items() if why.startswith(start)]
        if not want: r.die(f"{a} and {b}: the reason does not say who refuses them: {why}")
        if want[0] and trials[a].rt in wanted and not {a, b} & skipped: show(want[0], trials[a].rt, a, b, [a, b])
    sys.exit()

for rt in wanted:
    names = []   # one name per change: monoio-defer and monoio-defer-taskrun are one setting
    for n in ch:
        if trials[n].rt == rt and n not in skipped and not any(ch[n] == ch[m] for m in names): names.append(n)
    runs = [(a, b, [a, b]) for a, b in itertools.combinations(names, 2) if together(a, b)]
    best = largest(names)
    if best: runs.append(("all", "+".join(best), best))
    for a, b, parts in runs: show(0, rt, a, b, parts)
EOF
)" || { echo "no plan, nothing was run" >&2; exit 2; }
[ -n "$plan" ] || { echo "nothing to run" >&2; exit 2; }
header="runtime,trial_a,trial_b,workload,exit,accepted|refused"
[ "$mode" != --expect ] || { echo "$header"; awk -F'|' '{print $7 "," $2 "," $3 "," $4 "," $1 "," ($1 ? "refused" : "accepted")}' <<< "$plan"; exit 0; }
n="$(printf '%s\n' "$plan" | wc -l | tr -d ' ')"
echo "$n runs, about $n s"
[ "$mode" = run ] || exit 0
: "${OUT:?the CSV file to write}"
[ ! -e "$OUT" ] || { echo "$OUT exists; move it away first" >&2; exit 2; }
missing=0
while read -r bin; do [ -f "$bin" ] && [ -x "$bin" ] || { echo "missing binary: $bin" >&2; missing=1; }; done < <(printf '%s\n' "$plan" | cut -d'|' -f6 | sort -u)
[ "$missing" = 0 ] || exit 2
tmp="$(mktemp -d "${TMPDIR:-/tmp}/r3combo.XXXXXX")"; trap 'rm -rf "$tmp"' EXIT
limit=(); ! command -v timeout >/dev/null || limit=(timeout --foreground -k 5 30)
echo "$header" > "$OUT"
wrong=0; i=0; pair=""; SECONDS=0
# One line per pair, after its last workload: a log that was cut off then says which pairs were done.
pair_done() { [ -z "$pair" ] || echo "[$i/$n, $SECONDS s] done: $pair"; }
while IFS='|' read -r want a b wl _ bin rt envs; do
  [ "$pair" = "$rt $a $b" ] || { pair_done; pair="$rt $a $b"; }
  rm -f "$tmp/out.json"; rc=0
  ( IFS=';'; for kv in $envs; do [ -z "$kv" ] || export "${kv?}"; done
    ${limit[@]+"${limit[@]}"} "$bin" "$rt" "$wl" 0 1 "$tmp/out.json" ) </dev/null >/dev/null 2>"$tmp/err" || rc=$?
  said=accepted
  if [ "$rc" != 0 ] || [ ! -s "$tmp/out.json" ]; then
    said=refused
  fi
  if [ "$want" = 0 ] && [ "$said" = refused ]; then
    wrong=$((wrong + 1)); echo "refused: $rt $a $b on $wl, exit $rc: $(tail -n 1 "$tmp/err")" >&2
  elif [ "$rc" != "$want" ]; then
    wrong=$((wrong + 1)); echo "not as the table says: $rt $a $b on $wl, exit $rc, expected $want" >&2
  fi
  echo "$rt,$a,$b,$wl,$rc,$said" >> "$OUT"; i=$((i + 1))
done <<< "$plan"
pair_done
if [ -n "$side" ]; then echo "$((n - wrong)) of $n runs refused as the table says, see $OUT"; else echo "$((n - wrong)) of $n runs accepted, see $OUT"; fi
[ "$wrong" = 0 ] || { echo "$wrong runs did not go as configs/round3/incompatible says" >&2; exit 1; }

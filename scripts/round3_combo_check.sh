#!/usr/bin/env bash
# Which settings of one runtime does this Linux host take together? Run it before a host is paid for a round 3 that merges them.
# It starts the real binary (1 s, no warm-up) for every pair of settings of rounds 1 and 2 that configs/round3/incompatible does not
# list, and once per runtime with the largest set of settings that go together ("all" in column trial_a). Nothing here is a measurement.
# Usage, from the folder that holds target/: OUT=combos.csv [RUNTIMES="monoio-knob smol"] scripts/round3_combo_check.sh [--plan]
#   --plan prints the number of runs and the seconds and starts nothing.
# CSV: runtime,trial_a,trial_b,workload,exit,accepted|refused. Exit 3 of the binary = the kernel refused the ring (tests/round2_trials.rs).
# Exit 0: all accepted. 1: at least one refused, named at the end. 2: nothing was run.
# SO_BUSY_POLL above net.core.busy_poll needs CAP_NET_ADMIN, so run it as the user that runs the sweep, or every smol-busypoll50 pair fails.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
mode="${1:-run}"; case "$mode" in run|--plan) ;; *) echo "usage: OUT=FILE $0 [--plan]" >&2; exit 2 ;; esac
# One line per run: trial_a|trial_b|workload|name|binary|runtime|env. The rules for a setting, a pair and a trial line are round3_trials.py's own.
plan="$(HERE="$here" RUNTIMES="${RUNTIMES:-}" python3 -B - <<'EOF'
import itertools, os, sys
sys.path.insert(0, os.environ["HERE"])
import round3_trials as r
trials = r.known(r.KNOWN); ch = r.settings(trials); bases = r.bases(trials, "rounds 1 and 2"); table = r.incompatible(trials)
wanted = os.environ["RUNTIMES"].split() or list(bases)
if set(wanted) - set(bases): r.die(f"unknown runtime in RUNTIMES: {' '.join(sorted(set(wanted) - set(bases)))}")

def together(a, b):
    if ch[a].keys() & ch[b].keys(): return False
    return not any(r.holds(ch[x], ch[p]) and r.holds(ch[y], ch[q]) for p, q, _ in table for x, y in ((a, b), (b, a)))

def largest(names):
    """The largest set in which every two go together; the first in file order when several are as large."""
    if not names: return []
    with_first = [names[0]] + largest([n for n in names[1:] if together(names[0], n)])
    without = largest(names[1:]) if len(with_first) < len(names) else []
    return with_first if len(with_first) >= len(without) else without

for rt in wanted:
    names = []   # one name per change: monoio-defer and monoio-defer-taskrun are one setting
    for n in ch:
        if trials[n].rt == rt and not any(ch[n] == ch[m] for m in names): names.append(n)
    runs = [(a, b, [a, b]) for a, b in itertools.combinations(names, 2) if together(a, b)]
    best = largest(names)
    if best: runs.append(("all", "+".join(best), best))
    for a, b, parts in runs:
        for wl in ["echo64"] if rt == "uring-fixed" else ["spawn", "wake", "timer1ms", "echo64"]:
            print(f"{a}|{b}|{wl}|{r.line('combo', bases[rt], r.combine(parts, ch))}")
EOF
)" || { echo "no plan, nothing was run" >&2; exit 2; }
[ -n "$plan" ] || { echo "nothing to run" >&2; exit 2; }
n="$(printf '%s\n' "$plan" | wc -l | tr -d ' ')"
echo "$n runs, about $n s"
[ "$mode" = run ] || exit 0
: "${OUT:?the CSV file to write}"
[ ! -e "$OUT" ] || { echo "$OUT exists; move it away first" >&2; exit 2; }
missing=0
while read -r bin; do [ -f "$bin" ] && [ -x "$bin" ] || { echo "missing binary: $bin" >&2; missing=1; }; done < <(printf '%s\n' "$plan" | cut -d'|' -f5 | sort -u)
[ "$missing" = 0 ] || exit 2
tmp="$(mktemp -d "${TMPDIR:-/tmp}/r3combo.XXXXXX")"; trap 'rm -rf "$tmp"' EXIT
limit=(); ! command -v timeout >/dev/null || limit=(timeout --foreground -k 5 30)
echo "runtime,trial_a,trial_b,workload,exit,accepted|refused" > "$OUT"
refused=0
while IFS='|' read -r a b wl _ bin rt envs; do
  rm -f "$tmp/out.json"; rc=0
  ( IFS=';'; for kv in $envs; do [ -z "$kv" ] || export "${kv?}"; done
    ${limit[@]+"${limit[@]}"} "$bin" "$rt" "$wl" 0 1 "$tmp/out.json" ) </dev/null >/dev/null 2>"$tmp/err" || rc=$?
  said=accepted
  if [ "$rc" != 0 ] || [ ! -s "$tmp/out.json" ]; then
    said=refused; refused=$((refused + 1))
    echo "refused: $rt $a $b on $wl, exit $rc: $(tail -n 1 "$tmp/err")" | tee -a "$tmp/refused" >&2
  fi
  echo "$rt,$a,$b,$wl,$rc,$said" >> "$OUT"
done <<< "$plan"
echo "$((n - refused)) of $n runs accepted, see $OUT"
[ "$refused" = 0 ] || { echo "$refused runs refused that configs/round3/incompatible allows" >&2; exit 1; }

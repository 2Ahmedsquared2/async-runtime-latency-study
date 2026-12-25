#!/usr/bin/env bash
# scripts/perf_table.py on a small sample whose rows are known, and what scripts/perf_profile.sh refuses. No perf, no root.
# The sample: 16 busy samples and 4 idle ones. Each row below was counted by hand from tests/fixtures/perf_profile/sample.perf.
set -euo pipefail
cd "$(dirname "$0")/../.."
t="$(mktemp -d "${TMPDIR:-/tmp}/perf_table.XXXXXX")"; trap 'rm -rf "${t:?}"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
f=tests/fixtures/perf_profile
python3 scripts/perf_table.py $f sample > "$t/out" || fail "the table maker fails on the sample"
has() { grep -qxF -- "$1" "$t/out" || fail "no line '$1' in: $(cat "$t/out")"; }

# shares: 1 of 16 is 6.25, 2 are 12.5, 3 are 18.75 (Python rounds halves of a binary fraction to even: 6.2, 18.8)
has '| kernel send | 12.5 |'
has '| kernel receive | 6.2 |'
has '| softirq | 12.5 |'
has '| epoll | 6.2 |'
has '| call entry | 12.5 |'
has '| other kernel | 6.2 |'
has '| runtime | 12.5 |'
has '| program | 6.2 |'
has '| other user code | 6.2 |'
has '| unknown | 18.8 |'
has '| **outside the kernel** | **25.0** |'
has '| the same if all unknown were too | 43.8 |'
has '| busy samples | 16 |'
has '| idle samples | 4 |'
# 16 ms for 1,000 echoes are 16,000 ns an echo, so each sample is 1,000
has '| kernel send | 2000 |'
has '| unknown | 3000 |'
has '| all | 16000 |'
# 700 reads found something: 525 one message, 70 two, 70 four, 35 six
has '| sample | 75.0 | 10.0 | 10.0 | 5.0 | 0.80 | 0.10 | 1.00 | 0.65 |'
has '| sample, counted | 1,000 | 1,000 | 0 | 25 | 20 of 5000 | yes |'
grep -qF 'placed by no rule: ' "$t/out" && grep -qF 'update_wall_time (other kernel) 1' "$t/out" || fail "what no rule places is not named"
[ "$(grep -cE '^\| (kernel send|kernel receive|softirq|epoll|call entry|other kernel|runtime|program|other user code|unknown) \| [0-9.]+ \|$' "$t/out")" = 20 ] || fail "a row is missing in one of the two tables"

# real.perf: samples that perf 7.0 took on a GitHub runner. Paths are shortened and some frames of std left out, and the second provjobd is the
# first without its kernel frames. 1 idle and 5 busy: a read, a receive interrupt, a return thunk, and 2 of a program that is not the server,
# which has no symbols. Those 2 are neither `unknown` nor user code of the server.
python3 scripts/perf_table.py --json "$t/shares.json" $f real > "$t/out" || fail "the table maker fails on the real recording"
has '| kernel receive | 20.0 |'
has '| softirq | 20.0 |'
has '| other kernel | 20.0 |'
has '| other processes | 40.0 |'
has '| unknown | 0.0 |'
has '| **outside the kernel** | **0.0** |'
has '| busy samples | 5 |'
has '| idle samples | 1 |'
python3 -c 'import json, sys
s = json.load(open(sys.argv[1]))["real"]
assert sum(s["rows"].values()) == s["busy"] == 5 and s["idle"] == 1 and s["valid"] is True and s["rows"]["other processes"] == 2, s' "$t/shares.json" || fail "--json does not hold the same counts"

wrong() { # <what the error must say>: run on the changed copy
  if out="$(python3 scripts/perf_table.py "$t/c" sample 2>&1)"; then fail "accepted: $1"; fi
  grep -qF -- "$1" <<<"$out" || fail "the error does not say '$1': $out"
}
copy() { mkdir -p "$t/c"; cp $f/sample.* "$t/c/"; }
copy; cp $f/sample.json "$t/c/sample.calls.json"; wrong 'not from the build that counts calls'
copy; printf 'swapper  0 \n\tffffffff81000000 do_idle ([kernel.kallsyms])\n\n' > "$t/c/sample.perf"; wrong 'no sample in which the core was busy'
copy; printf 'x  1 \n\tnonsense\n\n' > "$t/c/sample.perf"; wrong 'not a line of perf script'
copy; mv "$t/c/sample.json" "$t/c/gone"; wrong 'sample.json'

refused() { # <word in the refusal> <setting or -> [argument]...
  local word=$1 set=$2; shift 2
  [ "$set" != - ] || set=NOTHING=1
  if out="$(env BIN=/bin/sh COUNT_BIN=/bin/sh RATE=1000 GEN_CPUS=1,2 PERF="touch $t/ran" "$set" bash scripts/perf_profile.sh "$@" 2>&1)"; then fail "accepted: $word"; fi
  grep -qF -- "$word" <<<"$out" || fail "the refusal does not say '$word': $out"
}
refused 'usage' -
refused 'RATE is not set' RATE= "$t/new"
refused 'not a number above 0: 0' RATE=0 "$t/new"
refused 'not a number above 0: x' SECS=x "$t/new"
refused 'no program' BIN=/nonexistent "$t/new"
refused "holds the server's CPU 3" GEN_CPUS=1,3 "$t/new"
refused 'no trial nope' - "$t/new" nope
refused 'is not empty' - "$t/c"
[ ! -e "$t/ran" ] && [ ! -e "$t/new" ] || fail "a refused call has started something"

# The trials that other files have too are the same lines there, and every trial of the default list is in the file.
own=configs/throughput/floor.trials
grep -qi '^# EXPLORATORY' $own || fail "$own does not say that it is exploratory"
for x in rt2-base rt2-noahead rt2-park tokio-base; do grep -qxF -- "$(grep "^$x|" $own)" configs/throughput/rt2.trials || fail "$x is another line in $own"; done
for x in $(sed -n 's/.*|| set -- //p' scripts/perf_profile.sh); do grep -q "^$x|" $own || fail "the script profiles $x, which is not in $own"; done
if grep -q '"nodelay":false' $own; then fail "TCP_NODELAY is off in $own"; fi
echo "perf_profile_table: ok"

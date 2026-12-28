#!/usr/bin/env bash
# scripts/perf_table.py on small samples whose rows are known, and what scripts/perf_profile.sh refuses. No perf, no root.
# The sample: 16 busy samples and 4 idle ones. Each row below was counted by hand from tests/fixtures/perf_profile/sample.perf.
set -euo pipefail
cd "$(dirname "$0")/../.."
t="$(mktemp -d "${TMPDIR:-/tmp}/perf_table.XXXXXX")"; trap 'rm -rf "${t:?}"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
f=tests/fixtures/perf_profile
has() { grep -qxF -- "$1" "$t/out" || fail "no line '$1' in: $(cat "$t/out")"; }

# idle.perf: 13 samples, made up. 6 idle: the core is in a halt, an mwait or the idle poll. The other 5 of the idle loop are work: two switches to
# another thread, the way in, and an interrupt that hit the halt. 1 software interrupt, and 1 switch inside the server's own epoll_wait.
python3 scripts/perf_table.py --hz 1000 $f idle > "$t/out" || fail "the table maker fails on the idle loop"
has '| idle samples | 6 |'
has '| busy samples | 7 |'
has '| idle loop and wake-up | 71.4 |'
has '| idle loop and wake-up | 5000 |'
has '| softirq | 14.3 |'
has '| epoll | 14.3 |'
# another machine may idle in other functions, so both lists are printed
grep -qF 'idle, functions of the idle samples: ' "$t/out" && grep -qF 'mwait_idle_with_hints.constprop.0 1' "$t/out" || fail "where the core was idle is not named"
grep -qF 'idle, functions of the idle loop and wake-up: finish_task_switch.isra.0 2' "$t/out" || fail "what the idle loop did is not named"

python3 scripts/perf_table.py --hz 1000 $f sample > "$t/out" || fail "the table maker fails on the sample"
# shares: 1 of 16 is 6.25, 2 are 12.5, 3 are 18.75 (Python rounds halves of a binary fraction to even: 6.2, 18.8)
has '| kernel send | 12.5 |'
has '| kernel receive | 6.2 |'
has '| softirq | 12.5 |'
has '| epoll | 6.2 |'
has '| call entry | 12.5 |'
has '| idle loop and wake-up | 0.0 |'
has '| other kernel | 6.2 |'
has '| runtime | 12.5 |'
has '| program | 6.2 |'
has '| other user code | 6.2 |'
has '| unknown | 18.8 |'
has '| **outside the kernel** | **25.0** |'
has '| the same if all unknown were too | 43.8 |'
has '| busy samples | 16 |'
has '| idle samples | 4 |'
# at 1000 a second a sample is 1 ms, for 1,000 echoes 1,000 ns an echo
has '| kernel send | 2000 |'
has '| unknown | 3000 |'
has '| all | 16000 |'
has '| all by /proc/stat | 16000 |'
has '| sample | 16 | 16 | 0 | 4 | 25.0 | 25.0 | 43.8 |'
# 700 reads found something: 525 one message, 70 two, 70 four, 35 six
has '| sample | 75.0 | 10.0 | 10.0 | 5.0 | 0.80 | 0.10 | 1.00 | 0.65 |'
has '| sample, counted | 1,000 | 1,000 | 0 | 25 | 20 of 5000 | yes |'
grep -qF 'placed by no rule: ' "$t/out" && grep -qF 'update_wall_time (other kernel) 1' "$t/out" || fail "what no rule places is not named"
[ "$(grep -cE '^\| (kernel send|kernel receive|softirq|epoll|call entry|idle loop and wake-up|other kernel|runtime|program|other user code|unknown) \| [0-9.]+ \|$' "$t/out")" = 22 ] || fail "a row is missing in one of the two tables"

# real.perf: samples that perf 7.0 took on a GitHub runner. Paths are shortened and some frames of std left out, and the second provjobd is the
# first without its kernel frames. 1 idle and 5 busy: a read, a receive interrupt, a return thunk, and 2 of a program that is not the server,
# which has no symbols. Those 2 are neither `unknown` nor user code of the server.
python3 scripts/perf_table.py --hz 1000 --json "$t/shares.json" $f real > "$t/out" || fail "the table maker fails on the real recording"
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
assert sum(s["rows"].values()) == s["busy"] == 5 and s["idle"] == 1 and s["valid"] is True and s["rows"]["other processes"] == 2, s
assert (s["sample_ms"], s["server_cpu_ms"], s["offered"], s["achieved"], s["p99"], s["lost"]) == (1, 16, 1000, 1000, 25000, 0), s' "$t/shares.json" || fail "--json does not hold the same counts"

# Without a run that counted there is no table of calls, and the other figures are the same.
mkdir "$t/alone"; cp $f/sample.json $f/sample.perf "$t/alone/"
python3 scripts/perf_table.py --hz 1000 --no-calls "$t/alone" sample > "$t/out" || fail "the table maker fails without a run that counted"
has '| sample | 16 | 16 | 0 | 4 | 25.0 | 25.0 | 43.8 |'
has '| sample | 1,000 | 1,000 | 0 | 25 | 16 of 20 | yes |'
if grep -q 'counted\|epoll_wait' "$t/out"; then fail "a table of calls without a run that counted"; fi
if python3 scripts/perf_table.py --hz 1000 "$t/alone" sample > /dev/null 2>&1; then fail "a missing count is accepted without --no-calls"; fi

# A software interrupt that hits another program is still the network's work. No recording above has one.
python3 -B -c 'import sys
sys.path.insert(0, "scripts")
import perf_table
assert perf_table.row("curl  77", [(True, "tcp_v4_rcv"), (True, "net_rx_action"), (False, "main")]) == "softirq"' || fail "a software interrupt in another program is not in softirq"

copy() { mkdir -p "$t/c"; cp $f/sample.* "$t/c/"; }
stat() { copy; sed 's/"server_cpu_ms": 16/"server_cpu_ms": '"$1"'/' $f/sample.json > "$t/c/sample.json"; }
# The clock of the kernel's CPU counter and the samples do not agree. The time of a row is that of its own samples, the gap is printed, and the
# share outside the kernel is given over both: 4 ms of 19 and of 16, with all unknown 7 of 16. Then the other way round, 4 of 16 and of 12, 7 of 12.
stat 19; python3 scripts/perf_table.py --hz 1000 "$t/c" sample > "$t/out" || fail "the table maker fails when the clocks differ"
has '| kernel send | 2000 |'
has '| all | 16000 |'
has '| all by /proc/stat | 19000 |'
has '| sample | 16 | 19 | 3 | 4 | 21.1 | 25.0 | 43.8 |'
stat 12; python3 scripts/perf_table.py --hz 1000 "$t/c" sample > "$t/out" || fail "the table maker fails when /proc/stat says less"
has '| sample | 16 | 12 | -4 | 4 | 25.0 | 33.3 | 58.3 |'
# at 2000 a second the same 20 samples are 10 ms
stat 8; sed 's/"wall_ms": 20/"wall_ms": 10/' "$t/c/sample.json" > "$t/c/half"; mv "$t/c/half" "$t/c/sample.json"
python3 scripts/perf_table.py --hz 2000 "$t/c" sample > "$t/out" || fail "the table maker fails at 2000 a second"
has '| kernel send | 1000 |'
has '| sample | 8 | 8 | 0 | 2 | 25.0 | 25.0 | 43.8 |'

wrong() { # <what the error must say>: run on the changed copy
  if out="$(python3 scripts/perf_table.py --hz 1000 "$t/c" sample 2>&1)"; then fail "accepted: $1"; fi
  grep -qF -- "$1" <<<"$out" || fail "the error does not say '$1': $out"
}
copy; cp $f/sample.json "$t/c/sample.calls.json"; wrong 'not from the build that counts calls'
copy; printf 'swapper  0 \n\tffffffff81000000 pv_native_safe_halt ([kernel.kallsyms])\n\tffffffff81000000 do_idle ([kernel.kallsyms])\n\n' > "$t/c/sample.perf"; wrong 'no sample in which the core was busy'
copy; printf 'x  1 \n\tnonsense\n\n' > "$t/c/sample.perf"; wrong 'not a line of perf script'
copy; mv "$t/c/sample.json" "$t/c/gone"; wrong 'sample.json'
stat 0; wrong 'no time of the server core in /proc/stat'
# 20 samples are 95% of 21 ms: samples are missing, so their sum is not the time
copy; sed 's/"wall_ms": 20/"wall_ms": 21/' $f/sample.json > "$t/c/sample.json"; wrong '20 samples in 21 ms at 1000 a second'
# Every sample twice has the same shares and twice the time of an echo. perf records a little more than wall_ms: 22 samples in 20 ms pass, 23 do not.
copy; cat $f/sample.perf $f/sample.perf > "$t/c/sample.perf"; wrong 'too many samples: 40 samples in 20 ms at 1000 a second'
one() { printf 'swapper  0 \n\tffffffff81000000 pv_native_safe_halt ([kernel.kallsyms])\n\n'; }
copy; { one; one; } >> "$t/c/sample.perf"; python3 scripts/perf_table.py --hz 1000 "$t/c" sample > /dev/null || fail "22 samples in 20 ms are refused"
one >> "$t/c/sample.perf"; wrong 'too many samples: 23 samples in 20 ms at 1000 a second'
# A record without a figure is named, and a file that is no record is too.
for k in wall_ms server_cpu_ms echoes p99; do copy; sed 's/"'$k'": *[^,}]*,\{0,1\}//; s/, *}/}/' $f/sample.json > "$t/c/sample.json"; wrong "FAILED sample: sample.json has no $k"; done
copy; sed 's/"calls"/"other"/' $f/sample.calls.json > "$t/c/sample.calls.json"; wrong 'FAILED sample: sample.calls.json has no calls'
copy; echo '[]' > "$t/c/sample.json"; wrong 'FAILED sample: sample.json is not a record'

# A sample without any frame is in no row. The table says how many there were, and nothing when there was none.
copy; printf 'tput-server  7 \n\ntput-server  7 \n\n' >> "$t/c/sample.perf"
python3 scripts/perf_table.py --hz 1000 "$t/c" sample > "$t/out" || fail "samples without a frame fail the table"
has 'sample: 2 samples without a frame are in no row'
has '| busy samples | 16 |'
python3 scripts/perf_table.py --hz 1000 $f sample > "$t/out"
if grep -q 'without a frame' "$t/out"; then fail "samples without a frame where there are none"; fi
# They count towards the most that the wall time allows: 22 in 20 ms pass above, 23 do not.
copy; printf 'tput-server  7 \n\ntput-server  7 \n\ntput-server  7 \n\n' >> "$t/c/sample.perf"; wrong 'too many samples: 20 samples in 20 ms at 1000 a second, and 3 without a frame'
# A count that the table reads and the record does not have is named.
copy; sed 's/"epolls"/"other"/' $f/sample.calls.json > "$t/c/sample.calls.json"; wrong 'FAILED sample: the calls of sample.calls.json have no epolls'

# One trial that cannot be read costs only itself: the others get their tables, and the status says that something failed.
copy; for x in json perf calls.json; do cp $f/idle.$x "$t/c/"; done; printf 'x  1 \n\tnonsense\n\n' > "$t/c/idle.perf"
if python3 scripts/perf_table.py --hz 1000 --json "$t/shares.json" "$t/c" idle sample > "$t/out" 2> "$t/err"; then fail "a trial that cannot be read is not a failure"; fi
has '| kernel send | 2000 |'
grep -q '^FAILED idle: not a line of perf script' "$t/err" || fail "the trial that failed is not named: $(cat "$t/err")"
python3 -c 'import json, sys; assert list(json.load(open(sys.argv[1]))) == ["sample"]' "$t/shares.json" || fail "--json does not hold the trial that worked"

printf '#!/bin/sh\ntouch "%s"\n' "$t/ran" > "$t/perf"; chmod +x "$t/perf"
refused() { # <word in the refusal> <setting or -> [argument]...
  local word=$1 set=$2; shift 2
  [ "$set" != - ] || set=NOTHING=1
  if out="$(env BIN=/bin/sh COUNT_BIN=/bin/sh RATE=1000 GEN_CPUS=1,2 PERF="$t/perf" "$set" bash scripts/perf_profile.sh "$@" 2>&1)"; then fail "accepted: $word"; fi
  grep -qF -- "$word" <<<"$out" || fail "the refusal does not say '$word': $out"
}
refused 'usage' -
refused 'RATE is not set' RATE= "$t/new"
refused 'not a number above 0: 0' RATE=0 "$t/new"
refused 'not a number above 0: x' SECS=x "$t/new"
refused 'no program' BIN=/nonexistent "$t/new"
refused 'no program' COUNT_BIN=/nonexistent "$t/new"
refused 'not a number above 0: soon' STOP_AT=soon "$t/new"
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

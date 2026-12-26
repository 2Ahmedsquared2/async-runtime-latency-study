# knob_sweep.sh gives every run the same arguments apart from the binary (A27): a program that keeps its output path on the heap has its other data
# moved by a longer one. A record goes to its place only after a good run. A failed run leaves none, not even one of an earlier run, except the
# record in which the program itself says why it failed (docs/remote-wake.md).
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
bad=0
t() { local name=$1; shift; if "$@"; then echo "ok   $name"; else echo "FAIL $name"; bad=1; fi; }
# The mode is the second word of the line that MODES has for <runtime>/<number of this runtime's run>; a run without a line is a good one.
cat > "$t/fake" <<'B'
#!/bin/bash
printf '%s|' "${0##*/}" "$@" >> "$T/args"; echo >> "$T/args"
[ ! -e "$5" ] || echo "$1: a file of an earlier run is there" >> "$T/left"
n=$(grep -c "|$1|" "$T/args"); good='{"p50":'$n',"p99":2,"p999":3,"count":9}'
mode=$(sed -n "s#^$1/$n ##p" "$T/modes")
case $mode in
  '') echo "$good" > "$5" ;;
  silent) ;;                                                  # ends well and writes nothing
  silent1) exit 1 ;;
  cut) echo '{"p50":1,' > "$5" ;;
  half1) echo '{"failed":"lo' > "$5"; exit 1 ;;
  good1) echo "$good" > "$5"; exit 1 ;;
  null1) echo '{"p50":1,"failed":null}' > "$5"; exit 1 ;;
  empty1) echo '{"failed":""}' > "$5"; exit 1 ;;
  list1) echo '["failed"]' > "$5"; exit 1 ;;
  said1) echo '{"failed":"a message was lost"}' > "$5"; exit 1 ;;
  said3) echo '{"failed":"a message was lost"}' > "$5"; exit 3 ;;
  killed) echo '{"failed":"a message was lost"}' > "$5"; kill -9 $$ ;;
  hung) echo "$good" > "$5"; exec sleep 20 ;;
  wall) rm -rf "$5"; mkdir "$5"; exit 1 ;;                    # what the next run cannot remove
esac
B
chmod +x "$t/fake"; cp "$t/fake" "$t/longer-name"
sweep() { # <modes> <trials> <VAR=value>...
  printf '%s\n' "$1" > "$t/modes"; printf '%s\n' "$2" > "$t/trials"; shift 2; : > "$t/args"; rm -f "$t/left"; rc=0
  env T="$t" TRIALS="$t/trials" WORKLOADS=wake REPS=3 RESULTS="$t/r" VERSION=v LABEL=local WARMUP_S=0 MEASURE_S=1 TRIAL_GRACE_S=0.5 "$@" scripts/knob_sweep.sh > "$t/log" 2>&1 || rc=$?; }
rows() { tail -n +2 "$t/r/v/index.csv" | wc -l | tr -d ' '; }
at() { echo "$t/r/v/local/$1/wake/rep$2.json"; }
none() { [ ! -e "$(at "$@")" ]; }
failed() { grep -q "^FAILED $1/wake/rep$2\\b" "$t/r/v/status-local.txt"; }
records() { find "$t/r/v" -name '*.json' | wc -l | tr -d ' '; }

# ---- the arguments: names of 1 and of 40 letters, repeats of one digit and of two, two passes
name=$(printf 'n%.0s' {1..40}); two="a|$t/fake|x|
$name|$t/longer-name|x|"
rm -rf "$t/r"; sweep "" "$two" REPS=11 WORKLOADS="wake echo64"; first=$(cut -d'|' -f2- "$t/args" | sort | uniq -c | awk '{$1=$1; print}')
t "44 runs, and those of one test have the same arguments apart from the binary" eval '[ $rc = 0 ] && [ "$(wc -l <<< "$first" | tr -d " ")" = 2 ] && [ "$(grep -c "^22 x|" <<< "$first")" = 2 ]'
t "both binaries ran" eval '[ "$(cut -d"|" -f1 "$t/args" | sort | uniq -c | awk "{print \$1}" | tr "\n" " ")" = "22 22 " ]'
sweep "" "$two" REPS=11 WORKLOADS="wake echo64" LABEL=another-label
t "the other pass has the same ones again" eval '[ "$(cut -d"|" -f2- "$t/args" | sort | uniq -c | awk "{\$1=\$1; print}")" = "$first" ]'
t "every record is at its place, with the name that the index has" eval '[ "$(records)" = 88 ] && [ "$(tail -n +2 "$t/r/v/index.csv" | grep -o "$t/r/v/[^,]*" | sort -u | xargs ls | wc -l | tr -d " ")" = 88 ]'
t "each record is the one of its own run" python3 -c 'import csv, json, sys
rows = list(csv.DictReader(open(sys.argv[1])))
sys.exit(len(rows) != 88 or any(str(json.load(open(r["file"]))["p50"]) != r["p50_ns"] for r in rows))' "$t/r/v/index.csv"
t "no run found a file of the one before, and none is left at the end" eval '[ ! -e "$t/left" ] && [ -z "$(find "$t/r/v" -maxdepth 1 -type f ! -name index.csv ! -name "*.txt")" ]'

# ---- a failed run after a good one leaves no record, and the next one is not touched
for m in silent silent1 cut half1 good1 null1 empty1 list1 said3 killed hung; do
  rm -rf "$t/r"; sweep "x/2 $m" "a|$t/fake|x|"
  t "$m: FAILED, no record, no row, and nothing left for the next run" eval '[ $rc = 0 ] && failed a 2 && none a 2 && [ -s "$(at a 1)" ] && [ -s "$(at a 3)" ] && [ "$(rows)" = 2 ] && [ ! -e "$t/left" ] && [ "$(records)" = 2 ]'
done
# ---- the one exception
rm -rf "$t/r"; sweep "x/2 said1" "a|$t/fake|x|"
t "said1: FAILED, no row, and the record in which the program says why is kept" eval '[ $rc = 0 ] && failed a 2 && [ "$(rows)" = 2 ] && [ ! -e "$t/left" ] && [ "$(cat "$(at a 2)")" = "{\"failed\":\"a message was lost\"}" ]'
# ---- a record of an earlier sweep at the same place
for m in silent silent1 killed; do
  rm -rf "$t/r"; sweep "" "a|$t/fake|x|"; rm "$t/r/v/index.csv"; sweep "x/2 $m" "a|$t/fake|x|"
  t "$m: the record of an earlier sweep does not stay in the place of the failed run" eval '[ $rc = 0 ] && failed a 2 && none a 2 && [ -s "$(at a 1)" ]'
done
# ---- what cannot be removed ends the sweep before the next run
rm -rf "$t/r"; sweep "x/2 wall" "a|$t/fake|x|"
t "a file that cannot be removed ends the sweep, and the status file says so" eval '[ $rc = 7 ] && [ "$(wc -l < "$t/args" | tr -d " ")" = 2 ] && grep -q "^STOPPED: cannot remove " "$t/r/v/status-local.txt"'
[ $bad = 0 ] && echo ok
exit $bad

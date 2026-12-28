# run_matrix.sh must never leave a partial order.txt (it would silently skip
# cells on resume) and must not count a run done until its steal row is saved.
set -euo pipefail
cd "$(dirname "$0")/../.."
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin" "$t/py"; printf '#!/bin/sh\necho "{}" > "$5"\n' > "$t/bin/fake"; printf '#!/bin/sh\necho {}\n' > "$t/bin/rep"
printf '#!/bin/sh\necho "smol wake 1"\nexit 1\n' > "$t/py/python3"; chmod +x "$t/bin/"* "$t/py/python3"
run() { BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d" RUNS=1 SEED=1 WARMUP_S=0 MEASURE_S=0 "$@" scripts/run_matrix.sh >/dev/null 2>&1; }
PATH="$t/py:$PATH" run || true
[ ! -f "$t/d/local/unpinned/order.txt" ] || { echo "partial order.txt published"; exit 1; }
run
o="$t/d/local/unpinned"; [ "$(wc -l < "$o/order.txt")" -eq 30 ] || { echo "order incomplete after resume"; exit 1; }
# simulate interrupt after result, before steal: drop one sidecar/row and resume
rm -f "$o/smol_wake_run1.json.steal"; sed -i '/^smol,wake,1,/d' "$o/steal.csv"
run
grep -q '^smol,wake,1,' "$o/steal.csv" || { echo "steal row lost forever"; exit 1; }
[ "$(wc -l < "$o/steal.csv")" -eq 31 ] || { echo "steal.csv rows wrong: $(wc -l < "$o/steal.csv")"; exit 1; }
echo ok
# round 2: stale result without sidecar + failing retry must stop, not be marked done
rm -f "$o/smol_wake_run1.json.steal"
printf '#!/bin/sh\nexit 3\n' > "$t/bin/fake"
if run; then echo "failed retry did not stop the script"; exit 1; fi
[ ! -f "$o/smol_wake_run1.json.steal" ] || { echo "stale result marked complete"; exit 1; }
echo ok2
# A resume keeps environment.json and the finished runs, so it must be the same binaries, commit and run length.
printf '#!/bin/sh\necho "{}" > "$5"\n' > "$t/bin/fake"; run || { echo "the same binary cannot resume"; exit 1; }
rm -f "$o/smol_wake_run1.json.steal"
refused() { local what=$1; shift; if "$@" 2> "$t/err"; then echo "resumed with another $what"; exit 1; fi
  grep -q "REFUSED.*$what" "$t/err" && [ ! -f "$o/smol_wake_run1.json.steal" ] || { echo "another $what: $(cat "$t/err")"; exit 1; }; }
again() { env BIN="$t/bin/fake" REPLAY_BIN="$t/bin/rep" DATA_DIR="$t/d" RUNS=1 WARMUP_S=0 MEASURE_S=0 "$@" scripts/run_matrix.sh > /dev/null; }
refused measure_s again MEASURE_S=1; refused warmup_s again WARMUP_S=1; refused runs again RUNS=2
for b in fake rep; do cp "$t/bin/$b" "$t/bin/other"; echo "# rebuilt" >> "$t/bin/other"
  case $b in fake) refused bin_sha256 again BIN="$t/bin/other" ;; rep) refused replay_sha256 again REPLAY_BIN="$t/bin/other" ;; esac; done
cp "$o/resume.txt" "$t/kept"; sed 's/^commit=.*/commit=another/' "$t/kept" > "$o/resume.txt"; refused commit again
{ cat "$t/kept"; printf 'x=\033[2J\n'; } > "$o/resume.txt"; refused 'x=^\[\[2J' again   # what the file holds goes to a terminal
! grep -q $'\033' "$t/err" || { echo "a control character of resume.txt was printed as it is"; exit 1; }
rm "$o/resume.txt"; refused resume.txt again   # started by an older script: nothing says what it ran
cp "$t/kept" "$o/resume.txt"
{ cat tests/fixtures/hl_sample.jsonl; echo; } > "$t/recording"; refused recording_sha256 again HL_RECORDING="$t/recording"
again PIN="taskset -c 1" RUNS=0; refused pin=taskset again PIN="taskset -c 2" RUNS=0
again || { echo "the same run cannot resume"; exit 1; }
[ -f "$o/smol_wake_run1.json.steal" ] || { echo "nothing was resumed"; exit 1; }
echo ok3
# A program or recording that is not there stops the start before anything is written, or the same command would be refused once it is there.
for gone in BIN REPLAY_BIN HL_RECORDING; do
  if again DATA_DIR="$t/$gone" "$gone=$t/none" 2> "$t/err"; then echo "started without $gone"; exit 1; fi
  grep -q "$t/none" "$t/err" || { echo "$gone is not named: $(cat "$t/err")"; exit 1; }
  [ -z "$(find "$t/$gone" -type f)" ] || { echo "written without $gone: $(find "$t/$gone" -type f)"; exit 1; }
  again DATA_DIR="$t/$gone" || { echo "refused once $gone is there"; exit 1; }
done
echo ok4

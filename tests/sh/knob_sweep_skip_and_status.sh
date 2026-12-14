# knob_sweep.sh: uring-fixed runs only echo cells; a failing trial is recorded in STATUS_FILE,
# TRIAL_HOOK runs after every trial, and the sweep exits 0 (round-2 user_data must reach DONE).
set -euo pipefail
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
cat > "$t/bin" <<'B'
#!/bin/bash
rt=$1 wl=$2 f=$5
[ "$rt" = uring-fixed ] && case "$wl" in echo64|echo4k) ;; *) echo "NOT RUN" >&2; exit 3 ;; esac
[ "$rt" = broken ] && { echo boom >&2; exit 1; }
echo '{"p50":1,"p99":2,"p999":3,"count":100000}' > "$f"
B
chmod +x "$t/bin"
printf 'u|%s|uring-fixed|\nok|%s|smol|\nbad|%s|broken|\n' "$t/bin" "$t/bin" "$t/bin" > "$t/trials"
printf '#!/bin/bash\necho "$1 $2" >> %s/hook.log\n' "$t" > "$t/hook"; chmod +x "$t/hook"
TRIALS="$t/trials" WORKLOADS="spawn wake timer1ms echo64" REPS=1 RESULTS="$t/r" LABEL=aws TRIAL_HOOK="$t/hook" \
  WARMUP_S=0 MEASURE_S=0 scripts/knob_sweep.sh >/dev/null 2>&1
[ ! -d "$t/r/v1/aws/u/spawn" ] && [ ! -d "$t/r/v1/aws/u/timer1ms" ] && [ ! -d "$t/r/v1/aws/u/wake" ]
[ ! -s "$t/r/v1/aws/u/echo64/rep1.err" ]
grep -q '^FAILED bad/' "$t/r/v1/status-aws.txt"
if grep -q 'u/' "$t/r/v1/status-aws.txt"; then echo "skipped uring-fixed cells are in the status file"; exit 1; fi
[ "$(wc -l < "$t/hook.log")" -eq 9 ]   # u:1 + ok:4 + bad:4
echo ok

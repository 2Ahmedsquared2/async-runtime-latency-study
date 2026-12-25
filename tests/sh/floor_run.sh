#!/usr/bin/env bash
# scripts/floor_run.sh profile, with scripts/perf_profile.sh and both table makers as they are, in a folder of its own. perf, readelf, taskset,
# timeout and the two programs are fakes. One thing that fails must cost only itself, and never the counts.
set -euo pipefail
cd "$(dirname "$0")/../.."
H="$(mktemp -d "${TMPDIR:-/tmp}/floor_run.XXXXXX")"; trap 'rm -rf "${H:?}"' EXIT
bad=0
t() { local what=$1; shift; if "$@" > /dev/null 2>&1; then echo "ok   $what"; else echo "FAIL $what"; bad=1; fi; }
mkdir -p "$H/scripts" "$H/configs/throughput" "$H/bin" "$H/target/release"
cp scripts/floor_run.sh scripts/perf_profile.sh scripts/perf_table.py scripts/floor_table.py "$H/scripts/"
cp configs/throughput/floor.trials "$H/configs/throughput/"
cp tests/fixtures/perf_profile/sample.perf "$H/sample.perf"

# The program that is timed and the one that counts: one line, as ARL_TPUT_MODE=fixed prints it. sample.perf is 20 samples, 20 ms at 1000 a second.
prog() { # <calls>
  cat <<F
#!/bin/sh
echo "\$ARL_TPUT_MODE \$ARL_TRIAL \$ARL_TPUT_RATE \$ARL_TPUT_SECS" >> "$H/ran-$2"
echo '{"trial": "'\$ARL_TRIAL'", "offered": 1000, "achieved": 1000.0, "echoes": 1000, "lost": 0, "p99": 25000, "valid": true, "server_cpu_ms": 16, "wall_ms": 20, "ask_ns": 100.0, "calls": $1}'
F
}
prog null timed > "$H/target/release/async-runtime-latency"
prog '{"reads": 800, "reads_empty": 100, "writes": 1000, "epolls": 650, "asked": 0, "waiting": [700]}' counted > "$H/target/floor-count-bin"
printf '#!/bin/sh\necho "  [30] .debug_info PROGBITS"\n' > "$H/bin/readelf"
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$H/bin/taskset"
# macOS has no timeout. This one logs what it was given, and for a line of `late` that is in its arguments it answers as after a run that hung.
cat > "$H/bin/timeout" <<F
#!/bin/sh
echo "\$ARL_TRIAL \$*" >> "$H/limits"
[ "\$1 \$2" = "-k 5" ] || exit 99
if [ -s "$H/late" ] && echo "\$ARL_TRIAL \$*" | grep -qf "$H/late"; then exit 124; fi
shift 3
exec "\$@"
F
# perf record runs the command behind -- and leaves a file; perf script prints the sample, or for a trial in \`nonsense\` a line nobody can read.
cat > "$H/bin/perf" <<F
#!/bin/bash
[ "\$1" != --version ] || { echo "perf version 9.8.7"; exit; }
verb=\$1; while [ "\$1" != -o ] && [ "\$1" != -i ]; do shift; done
if [ "\$verb" = script ]; then
  if [ -s "$H/nonsense" ] && grep -qf "$H/nonsense" <<< "\$2"; then printf 'x  1 \n\tnonsense\n\n'; else cat "$H/sample.perf"; fi
  exit
fi
echo data > "\$2"; shift 3; exec "\$@"
F
chmod +x "$H"/bin/* "$H/target/release/async-runtime-latency" "$H/target/floor-count-bin"

rates() { # [trial to leave out]
  while IFS='|' read -r name _; do
    case $name in ''|'#'*|"${1:-}") continue ;; esac
    echo '{"trial": "'"$name"'", "mst1ms": 200000, "mst_capped": false, "gen_limited": false}'
  done < configs/throughput/floor.trials > "$H/res/host-0.jsonl"
}
go() { # [trial without a highest rate]: two repetitions
  rm -rf "$H/res" "$H/limits" "$H"/ran-*; mkdir -p "$H/res"; rates "${1:-}"
  rc=0; ( cd "$H" && PATH="$H/bin:$PATH" GEN_CPUS=1,2 HZ=1000 REPS=2 SECS=7 COUNT_SECS=4 bash scripts/floor_run.sh profile res/host-0.jsonl res/floor ) > "$H/out" 2> "$H/err" < /dev/null || rc=$?
  d=$H/res/floor; S=$d/status.txt
}
lines() { [ -f "$1" ] && [ "$(wc -l < "$1")" -eq "$2" ]; }
names() { python3 -c 'import json, sys; print(*json.load(open(sys.argv[1])))' "$1"; }
eight="null null-et null-batch rt2-park rt2-park-noahead tokio-base tokio-current tokio-buffered"

go
t "all well: the status is 0 and nothing is noted" eval '[ $rc = 0 ] && [ ! -e "$S" ]'
t "10 trials x 4 rates x 2 repetitions are 80 counts" lines "$d/counts.jsonl" 80
t "a count runs at its part of the highest rate" grep -qx 'fixed null-et 150000 4' "$H/ran-counted"
t "two rates, 137073 and 90% of the lower maximum, two repetitions" eval '[ "$(cd "$d" && echo profile-*)" = "profile-137073-1 profile-137073-2 profile-180000-1 profile-180000-2" ]'
t "each profile has the eight trials of the list, null among them" eval '[ "$(names "$d/profile-180000-2/shares.json")" = "$eight" ]'
t "each report says which perf it was" eval '[ "$(grep -l "perf version 9.8.7" "$d"/profile-*/report.md | wc -l)" -eq 4 ]'
t "the text of the samples stays, packed, and the recording goes" eval '[ "$(ls "$d"/profile-*/*.perf.gz | wc -l)" -eq 32 ] && [ -z "$(find "$d" -name "*.data" -o -name "*.perf")" ]'
# counts first: the 80 lines with 64 s come before any other line
t "the counts are taken before the first profile" eval '[ "$(head -80 "$H/limits" | grep -c -- "-k 5 64 taskset")" = 80 ] && [ "$(tail -n +81 "$H/limits" | grep -c -- "-k 5 64 ")" = 0 ]'
t "every run and every perf script has a limit" eval '[ "$(grep -c -- "-k 5 67 .*perf record" "$H/limits")" = 32 ] && [ "$(grep -c -- "-k 5 67 taskset" "$H/limits")" = 32 ] &&
  [ "$(grep -c -- "-k 5 300 .*perf script" "$H/limits")" = 32 ] && [ "$(cat "$H/ran-timed" "$H/ran-counted" | wc -l)" -eq 144 ]'
rc=0; ( cd "$H" && python3 scripts/floor_table.py report res res ) > "$H/table" 2> "$H/err" || rc=$?
t "the table of both hosts reads what this wrote" eval '[ $rc = 0 ] && [ "$(grep -c "| \*\*2 of 3\*\* |$" "$H/table")" = 80 ]'

echo 'null-et .*perf record' > "$H/late"; go
t "a profile that hangs: the status is 1" [ $rc = 1 ]
t "a profile that hangs: every count is there" lines "$d/counts.jsonl" 80
t "a profile that hangs: it is noted for each folder, and nothing else is" eval 'lines "$S" 4 && grep -qx "FAILED profile 180000 2 null-et: perf record, exit 124" "$S"'
t "a profile that hangs: the other seven have their tables" eval '[ "$(names "$d/profile-180000-2/shares.json")" = "${eight/ null-et/}" ] && grep -q "outside the kernel" "$d/profile-180000-2/report.md"'
t "a profile that hangs: no recording stays and no text is unpacked" eval '[ "$(ls "$d"/profile-*/*.perf.gz | wc -l)" -eq 28 ] && [ -z "$(find "$d" -name "*.data" -o -name "*.perf")" ]'

rm "$H/late"; echo 'tokio-base' > "$H/nonsense"; go
t "samples that cannot be read: status 1, every count, and it is noted" eval '[ $rc = 1 ] && lines "$d/counts.jsonl" 80 && lines "$S" 4 && grep -q "^FAILED profile 137073 1 tokio-base: not a line of perf script" "$S"'
t "samples that cannot be read: the others have their tables, and the text is kept to look at" eval '[ "$(names "$d/profile-137073-1/shares.json")" = "${eight/ tokio-base/}" ] && [ -s "$d/profile-137073-1/tokio-base.perf.gz" ]'

rm "$H/nonsense"; printf 'perf record\n' > "$H/late"; go
t "no profile works: status 1 and every count" eval '[ $rc = 1 ] && lines "$d/counts.jsonl" 80 && lines "$S" 32'

echo 'null-batch -k 5 64 taskset' > "$H/late"; go
t "a count that hangs: the other 72 are there, and so are the profiles" eval '[ $rc = 1 ] && lines "$d/counts.jsonl" 72 && grep -qx "FAILED counts null-batch 50 1: exit 124" "$S" && [ "$(ls "$d"/profile-*/report.md | wc -l)" -eq 4 ]'

rm "$H/late"; go rt2-park
t "no highest rate of rt2-park: status 1 and the counts of the other nine" eval '[ $rc = 1 ] && lines "$d/counts.jsonl" 72 && grep -q "^FAILED counts rt2-park: no highest rate" "$S"'
t "no highest rate of rt2-park: the profile at the fixed rate is taken, the other cannot be" eval '[ "$(cd "$d" && echo profile-*)" = "profile-137073-1 profile-137073-2" ] && grep -q "^FAILED profile: no 90% rate" "$S"'
exit $bad

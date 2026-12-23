#!/usr/bin/env bash
# Make the published latency tables again and compare them with the published ones. The folders are only read.
# Usage: scripts/reproduce_tables.sh results/comparison/<run id>      (needs python3 and shasum; about 3 minutes)
#        scripts/reproduce_tables.sh --percentiles ROOT...            (needs python3; a few seconds)
# The first scores a published comparison run again, from the index.csv files that are in its folder:
# 1. shasum checks every file against SHA256SUMS, and a file that is not listed there is a difference.
# 2. round2_analysis.py and round2_verdict.py write report/ and report-aa/ to a temporary folder, with the arguments of round2_all.sh.
# 3. diff compares both folders with the published ones, byte for byte: tables, verdicts and charts.
# One value may differ, and only when NOTE.md says that a phase was left out: index_sha256 in report/PERCENTILES.md. It is a checksum of
# all the index.csv files that were read, and the published report read those of the phases left out too. The script says when that is so.
# 4. latency_tables.py cpu makes the CPU table from the JSON file of each run, compared with <run id>-cpu.csv in the tables/ folder beside
#    the run's comparison/ folder (results/tables/). The script says so when there is no such table. The other tables are made from index.csv.
# The second makes results/tables/base-final-percentiles.md again. Its raw files are not in this repository: each ROOT holds folders of the
# search runs that configs/tables/base-final names.
# Exit status: 0 the same, 1 a difference, 64 not a published comparison run, or a search run that is not there.
set -euo pipefail
usage() { echo "error: $1" >&2; echo "usage: scripts/reproduce_tables.sh results/comparison/<run id> | --percentiles ROOT..." >&2; exit 64; }
if [ "${1:-}" = --percentiles ]; then
  shift; [ $# -gt 0 ] || usage "--percentiles needs a folder with the search runs"
  py=$(cd "$(dirname "$0")" && pwd)/latency_tables.py; table=$(dirname "$py")/../results/tables/base-final-percentiles.md
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/reproduce.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
  python3 "$py" percentiles "$@" > "$tmp/new" || exit $?
  diff "$table" "$tmp/new" >&2 || { echo "NOT THE SAME: results/tables/base-final-percentiles.md (< published, > made here)" >&2; exit 1; }
  echo "REPRODUCED: results/tables/base-final-percentiles.md, byte for byte"; exit 0
fi
[ $# = 1 ] || usage "one run folder is needed"
[ -d "$1" ] || usage "not a folder: $1"
run=$(cd "$1" && pwd); cd "$(dirname "$0")/.."
[[ "$(basename "$run")" =~ ^art2-rcmp-[0-9]+-[0-9]+$ ]] || usage "only a comparison run (art2-rcmp-...) can be scored by this script"
for f in SHA256SUMS NOTE.md report/PERCENTILES.md; do [ -f "$run/$f" ] || usage "no $f in the folder: it is not a published run"; done
shopt -s nullglob; index=("$run"/host-*/phase*/index.csv)
[ ${#index[@]} -gt 0 ] || usage "no host-<i>/phase<n>/index.csv in the folder"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/reproduce.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
fail() { echo "NOT THE SAME: $1" >&2; exit 1; }
(cd "$run" && shasum -a 256 -c SHA256SUMS) > "$tmp/sums" 2>&1 || { grep -v ': OK$' "$tmp/sums" >&2 || true; fail "a file does not fit SHA256SUMS"; }
sed 's/^[0-9a-f]*  //' "$run/SHA256SUMS" | LC_ALL=C sort > "$tmp/listed"
(cd "$run" && find . ! -type d ! -path ./SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort) > "$tmp/there"
LC_ALL=C comm -13 "$tmp/listed" "$tmp/there" > "$tmp/more"; [ ! -s "$tmp/more" ] || { head -40 "$tmp/more" >&2; fail "a file is not listed in SHA256SUMS"; }
echo "SHA256SUMS: $(grep -c ': OK$' "$tmp/sums") files are as published"

new=$tmp/new; both=(--labels "aws-unpinned aws-pinned" --a7)   # as in round2_all.sh
echo "scoring ${#index[@]} index.csv files"
python3 scripts/round2_analysis.py "${index[@]}" --reps 30 --trials configs/comparison/trials --out "$new/report" > /dev/null
python3 scripts/round2_verdict.py "${index[@]}" "${both[@]}" --trials configs/comparison/trials --out "$new/report" > /dev/null
python3 scripts/round2_verdict.py "${index[@]}" "${both[@]}" --trials configs/comparison/aa.trials --out "$new/report-aa" > /dev/null

old=$tmp/old; mkdir "$old"
for d in report report-aa; do [ -d "$run/$d" ] || fail "no $d/ in the folder"; cp -R "$run/$d" "$old/$d"; done
sha() { grep -o 'index_sha256=[0-9a-f]*' "$1/report/PERCENTILES.md" | sort -u | paste -sd ' ' -; }
excused=""
if ! cmp -s "$old/report/PERCENTILES.md" "$new/report/PERCENTILES.md" && grep -q '^- Phase left out: ' "$run/NOTE.md"; then
  excused="published $(sha "$old"), here $(sha "$new")"
  for d in "$old" "$new"; do sed 's/index_sha256=[0-9a-f]*/index_sha256=(not compared)/' "$d/report/PERCENTILES.md" > "$tmp/p"; mv "$tmp/p" "$d/report/PERCENTILES.md"; done
fi
(cd "$tmp" && diff -r old new) > "$tmp/diff" || { head -40 "$tmp/diff" >&2; fail "the scored tables differ from the published ones (< published, > scored here)"; }
name=results/tables/$(basename "$run")-cpu.csv; cpu=$run/../../tables/$(basename "$run")-cpu.csv   # beside the run, which can be in another checkout
cpu_says="No CPU table is published with this run (looked for $name in the checkout of the run), so none was compared."
if [ -f "$cpu" ]; then
  python3 scripts/latency_tables.py cpu "$run" > "$tmp/cpu" || fail "the CPU table could not be made"
  diff "$cpu" "$tmp/cpu" > "$tmp/diff" || { head -40 "$tmp/diff" >&2; fail "$name differs (< published, > made here)"; }
  cpu_says="The same, byte for byte: $name"
fi
echo "REPRODUCED: the difference is empty${excused:+, apart from the one value named below}. Compared byte for byte:"
(cd "$new" && find . -type f | sed 's|^\./|  |' | sort)
echo "$cpu_says"
[ -z "$excused" ] || printf '%s\n' "Except one value, index_sha256 in report/PERCENTILES.md, which was not compared ($excused)." \
  "It is a checksum of the index.csv files that were read. The published report read those of the phases that NOTE.md names as left out too."

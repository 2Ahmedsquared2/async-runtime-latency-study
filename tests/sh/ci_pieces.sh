#!/usr/bin/env bash
# scripts/ci/piece.sh: static checks, no cargo build. The list and the dispatch agree, every path a piece needs is here,
# no test of rt2 is outside the pieces, and the workflows (when there are any) call every piece once.
# usage: tests/sh/ci_pieces.sh [folder with workflow files]      (default: all checks, and .github/workflows if a file there calls a piece)
set -euo pipefail
workflows="${1:+$(cd "$1" && pwd)}"
cd "$(dirname "$0")/../.."
p=scripts/ci/piece.sh
fail() { echo "FAIL: $*" >&2; exit 1; }
[ -f "$p" ] || fail "$p is missing"
t="$(mktemp -d "${TMPDIR:-/tmp}/ci_pieces.XXXXXX")"; trap 'rm -rf "$t"' EXIT
bash "$p" --list > "$t/list"
[ -s "$t/list" ] || fail "--list prints nothing"
[ -z "$(sort "$t/list" | uniq -d)" ] || fail "a piece is listed twice: $(sort "$t/list" | uniq -d)"

# ---- the workflows call every piece of the list, each once, `live` only from rt2-live.yml ----
calls() { sed -E 's/(^|[[:space:]])#.*//' "$@" | grep -oE 'piece\.sh([[:space:]]+[^[:space:]"'\'']+)?' | awk '{print $2}' | sort; }
check_workflows() {
  local d="$1" rc=0 out
  if out="$(grep -nE 'piece\.sh' "$d"/*.yml | grep -F '${{')"; then echo "a piece is called with an expression: $out"; rc=1; fi
  if ! diff <(sort "$t/list") <(calls "$d"/*.yml) > "$t/diff"; then
    echo "$d and piece.sh --list differ (< no job, > no such piece or called twice):"; cat "$t/diff"; rc=1
  fi
  for f in "$d"/*.yml; do
    [ "$(basename "$f")" = rt2-live.yml ] || ! grep -qx live <<<"$(calls "$f")" || { echo "$f calls live"; rc=1; }
  done
  return "$rc"
}
if [ -n "$workflows" ]; then
  out="$(check_workflows "$workflows")" || fail "$out"
  echo "ci_pieces: the workflows in $workflows call every piece once"
  exit 0
fi
job() { printf '  %s:\n    steps:\n      - run: bash scripts/ci/piece.sh %s\n' "$1" "$1"; }
fixture() { # a complete pair of workflow files in $t/$1
  mkdir -p "$t/$1"
  { echo "jobs:"; while read -r x; do [ "$x" = live ] || job "$x"; done < "$t/list"; } > "$t/$1/rt2.yml"
  { echo "jobs:"; job live; } > "$t/$1/rt2-live.yml"
}
refused() { # fixture, a line that the refusal must hold
  if out="$(bash "$0" "$t/$1" 2>&1)"; then fail "the workflows of fixture '$1' are accepted"; fi
  grep -qF -- "$2" <<<"$out" || fail "the refusal of fixture '$1' does not say '$2': $out"
}
fixture good; bash "$0" "$t/good" > /dev/null || fail "complete workflows are refused"
fixture gaps; grep -v 'piece\.sh b$' "$t/good/rt2.yml" > "$t/gaps/rt2.yml"; echo "      # - run: bash scripts/ci/piece.sh b" >> "$t/gaps/rt2.yml"; job zz >> "$t/gaps/rt2.yml"
refused gaps '< b'; refused gaps '> zz'
fixture twice; job c >> "$t/twice/rt2.yml"; refused twice '> c'
fixture moved; { cat "$t/good/rt2.yml"; job live; } > "$t/moved/rt2.yml"; echo "jobs:" > "$t/moved/rt2-live.yml"; refused moved 'rt2.yml calls live'
fixture matrix; job '${{ matrix.piece }}' >> "$t/matrix/rt2.yml"; refused matrix 'with an expression'
if grep -qs 'piece\.sh' .github/workflows/*.yml; then bash "$0" .github/workflows; fi

# ---- the list and the dispatch ----
while read -r x; do
  bash "$p" --show "$x" > "$t/show" 2>&1 || fail "piece $x cannot be shown: $(cat "$t/show")"
  grep -qE "^piece $x: .+" <<<"$(head -1 "$t/show")" || fail "piece $x does not say first what it covers"
  grep -qE '^\+ |^piece .*: not on this commit' "$t/show" || fail "piece $x shows no command"
done < "$t/list"
# a function for a piece that is not listed would never run
while read -r f; do grep -qx -- "$f" "$t/list" || fail "piece_$f() is not a listed piece"; done < <(sed -nE 's/^piece_([a-z_]+)\(\).*/\1/p' "$p" | tr _ -)
for bad in nope "" A a-asan --all "a b"; do
  if out="$(bash "$p" "$bad" 2>&1)"; then fail "unknown piece '$bad' is accepted"; fi
  while read -r x; do grep -qw -- "$x" <<<"$out" || fail "the refusal of '$bad' does not list $x"; done < "$t/list"
done
if bash "$p" > /dev/null 2>&1 || bash "$p" a b > /dev/null 2>&1; then fail "no name, or two, is accepted"; fi

# ---- every path in the table ----
bash "$p" --table > "$t/table"      # piece, kind, path, and for a later one the pull request
[ -s "$t/table" ] || fail "--table prints nothing"
while read -r x kind path from; do
  grep -qx -- "$x" "$t/list" || fail "the table names piece $x, which is not listed"
  here=""
  case "$path" in
    feature:*) if grep -qE "^${path#feature:} *=" Cargo.toml; then here=1; fi ;;
    *) if [ -e "$path" ]; then here=1; fi ;;
  esac
  case "$kind" in
    need) [ -n "$here" ] || fail "piece $x needs $path, which is not here" ;;
    later) [ -n "$from" ] || fail "$path is marked later with no pull request" ;;
    *) fail "unknown kind '$kind' for $path" ;;
  esac
done < "$t/table"
# every --test in a shown command exists
while read -r x; do
  for target in $(bash "$p" --show "$x" | sed -n 's/^+ //p' | grep -oE -- '--test [A-Za-z0-9_]+' | awk '{print $2}'); do
    [ -f "tests/$target.rs" ] || fail "piece $x runs --test $target, which is not here"
  done
done < "$t/list"
# a test of rt2 that no piece names would run in no job: `harness` builds without the feature
while read -r f; do
  awk -v f="$f" '$3 == f {ok = 1} END {exit !ok}' "$t/table" || fail "$f has tests of rt2 and no piece in $p names it"
done < <(grep -lE '^#!\[cfg\(feature = "rt2' tests/*.rs; grep -rl '#\[test\]' src/rt2)

# ---- presence is looked up, in a copy of the scripts with other files around them ----
copy() { rm -rf "$t/r"; mkdir -p "$t/r/scripts" "$t/r/tests" "$t/r/src"; cp -R scripts/ci "$t/r/scripts/"; cp Cargo.toml "$t/r/"; cp tests/*.rs "$t/r/tests/"; cp -R src/rt2 src/tput "$t/r/src/"; }
copy; rm "$t/r/tests/rt2_timer.rs"
for how in "--show b" b; do
  # shellcheck disable=SC2086
  if out="$(bash "$t/r/$p" $how 2>&1)"; then fail "piece b passes without tests/rt2_timer.rs ($how)"; fi
  grep -qx 'piece b: missing: tests/rt2_timer.rs' <<<"$out" || fail "piece b does not name what is missing: $out"
done
copy; rm -f "$t/r/tests/rt2_feeds.rs" "$t/r/tests/rt2_feeds_live.rs"; rm -rf "$t/r/src/rt2/feeds"
out="$(bash "$t/r/$p" f)" || fail "piece f fails where nothing of it is present"
grep -qx 'piece f: not on this commit' <<<"$out" || fail "piece f does not say that it is not on this commit: $out"
if grep -q '^+ ' <<<"$out"; then fail "piece f runs something where nothing of it is present"; fi
echo '#![cfg(feature = "rt2-net")]' > "$t/r/tests/rt2_feeds.rs"
out="$(bash "$t/r/$p" --show f)" || fail "piece f cannot be shown once its test is there"
grep -qE '^\+ cargo test .*--test rt2_feeds( |$)' <<<"$out" || fail "piece f does not pick up tests/rt2_feeds.rs: $out"
grep -qx 'not on this commit: tests/rt2_feeds_live.rs' <<<"$out" || fail "piece f does not say what is left out: $out"

# ---- a green exit needs tests that ran: cargo is a stand-in here ----
copy; mkdir -p "$t/bin"
cat > "$t/bin/cargo" <<'C'
#!/usr/bin/env bash
echo "$CARGO_PROFILE_RELEASE_LTO/$CARGO_PROFILE_RELEASE_CODEGEN_UNITS $*" >> "$FAKE_CALLS"
for n in $FAKE_RUN; do echo "running $n tests"; done
exit "$FAKE_RC"
C
chmod +x "$t/bin/cargo"
# fake <tests each target runs> <exit code> <piece>
fake() { : > "$t/calls"; PATH="$t/bin:$PATH" FAKE_CALLS="$t/calls" FAKE_RUN="$1" FAKE_RC="$2" bash "$t/r/$p" "$3" > "$t/out" 2>&1; }
must_fail() { if fake "$1" "$2" "$3"; then fail "piece $3 passes though $4: $(cat "$t/out")"; fi; }
fake 3 0 b || fail "piece b fails though cargo passes: $(cat "$t/out")"
must_fail 3 101 b "cargo fails"
[ "$(wc -l < "$t/calls")" -ge 2 ] || fail "piece b stops at its first failing command and hides the rest"
must_fail "3 0" 0 b "a target ran no test"
must_fail "" 0 b "nothing ran"
must_fail 1 0 timing "a listed test did not run"
fake 2 0 timing || fail "piece timing fails though both targets ran two tests: $(cat "$t/out")"
if grep -v -- ' --locked' "$t/calls"; then fail "a cargo command without --locked"; fi

# ---- the build profile: quick unless the caller sets it, and printed ----
(unset CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS; fake 3 0 b)
grep -q '^off/16 ' "$t/calls" || fail "the profile is not lto off, 16 codegen units: $(cat "$t/calls")"
grep -qE '^profile: .*lto=off.*codegen-units=16$' <<<"$(head -3 "$t/out")" || fail "the profile is not printed: $(head -3 "$t/out")"
(export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1; fake 3 0 b)
grep -q '^fat/1 ' "$t/calls" || fail "the caller's profile is not kept: $(cat "$t/calls")"
grep -qE '^profile: .*lto=fat.*codegen-units=1$' <<<"$(head -3 "$t/out")" || fail "the caller's profile is not printed: $(head -3 "$t/out")"

# ---- secrets: an archive with another checksum stops the piece before it is unpacked ----
printf '#!/bin/sh\ncase "$1" in -m) echo x86_64 ;; *) echo Linux ;; esac\n' > "$t/bin/uname"
printf '#!/bin/sh\nwhile [ $# -gt 1 ]; do [ "$1" = -o ] && echo junk > "$2"; shift; done\n' > "$t/bin/curl"
printf '#!/bin/sh\n: > "%s/unpacked"\n' "$t" > "$t/bin/tar"
printf '#!/bin/sh\necho false\n' > "$t/bin/git"      # "is this a shallow clone": no
chmod +x "$t"/bin/*; cp .gitleaks.toml "$t/r/"; cp scripts/check_no_addresses.py "$t/r/scripts/"
must_fail "" 0 secrets "the archive is wrong"
grep -qi checksum "$t/out" || fail "piece secrets does not name the checksum: $(cat "$t/out")"
[ ! -e "$t/unpacked" ] || fail "piece secrets unpacked an archive with a wrong checksum"

# ---- the scripts themselves ----
for f in scripts/ci/*.sh; do bash -n "$f" || fail "$f does not parse"; done
if command -v shellcheck > /dev/null 2>&1; then shellcheck -S warning scripts/ci/*.sh || fail "shellcheck"; else echo "ci_pieces: shellcheck is not installed, not run"; fi
if ! grep -qxE '20[0-9]{2}-[01][0-9]-[0-3][0-9]' scripts/ci/nightly.txt || [ "$(wc -l < scripts/ci/nightly.txt)" -ne 1 ]; then fail "scripts/ci/nightly.txt is not one date"; fi
echo "ci_pieces: ok ($(wc -l < "$t/list" | tr -d ' ') pieces)"

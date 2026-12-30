#!/usr/bin/env bash
# scripts/ci/piece.sh: static checks, no cargo build. The list and the dispatch agree, every path a piece needs is here,
# no test of rt2 is outside the pieces, and the workflows (when there are any) call every piece once.
# usage: tests/sh/ci_pieces.sh [folder with workflow files]      (default: all checks, and .github/workflows if a file there calls a piece)
set -euo pipefail
unset CDPATH GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE   # a git hook can set the last three, and the commit below would go to the real repository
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
uncomment() { sed -E 's/(^|[[:space:]])#.*//' "$1"; }
calls() { local f; for f in "$@"; do uncomment "$f"; done | grep -oE 'piece\.sh([[:space:]]+[^[:space:]"'\'']+)?' | awk '{print $2}' | sort; }
# The lines that could keep a job of a piece from running or its failure from showing: <job>: <line>
soft_lines() {
  uncomment "$1" | awk '
    function flush() { if (job != "" && piece != "") for (i = 1; i <= n; i++) if (!(piece == "timing" && held[i] ~ /continue-on-error/)) print job ": " held[i]; job = piece = ""; n = 0 }
    /^[^[:space:]]/ { flush(); injobs = /^jobs:/; indent = 0; next }
    !injobs || !NF { next }
    { match($0, /^ */); if (!indent) indent = RLENGTH }
    RLENGTH == indent { flush(); job = $1; sub(/:$/, "", job); next }
    match($0, /piece\.sh +[^ ]+/) { piece = substr($0, RSTART + 9, RLENGTH - 9); gsub(/ /, "", piece) }
    /^[ -]*if *:/ || (/continue-on-error *:/ && !/: *false *$/) { sub(/^[ -]+/, ""); held[++n] = $0 }
    END { flush() }'
}
check_workflows() {
  local d="$1" rc=0 out f files=()
  for f in "$d"/*.yml "$d"/*.yaml; do [ ! -f "$f" ] || files+=("$f"); done
  [ "${#files[@]}" -gt 0 ] || { echo "no workflow in $d"; return 1; }
  for f in "${files[@]}"; do
    # nothing before or after the call: no `|| true`, no second command, no expression
    out="$(uncomment "$f" | grep 'piece\.sh' | grep -vE '^ *(- )?run: bash scripts/ci/piece\.sh [a-z-]+ *$' || true)"
    [ -z "$out" ] || { echo "$f: not a plain \`run: bash scripts/ci/piece.sh <piece>\`: $out"; rc=1; }
    out="$(soft_lines "$f")"
    [ -z "$out" ] || { echo "$f: a job of a piece may be left out or fail unseen: $out"; rc=1; }
    [ "$(basename "$f")" = rt2-live.yml ] || ! grep -qx live <<<"$(calls "$f")" || { echo "$f calls live"; rc=1; }
  done
  if ! diff <(sort "$t/list") <(calls "${files[@]}") > "$t/diff"; then
    echo "$d and piece.sh --list differ (< no job, > no such piece or called twice):"; cat "$t/diff"; rc=1
  fi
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
fixture matrix; job '${{ matrix.piece }}' >> "$t/matrix/rt2.yml"; refused matrix 'not a plain'
fixture ortrue; sed 's/piece\.sh c$/& || true/' "$t/good/rt2.yml" > "$t/ortrue/rt2.yml"; refused ortrue 'not a plain'
fixture off; sed 's/^  c:$/&\n    if: false/' "$t/good/rt2.yml" > "$t/off/rt2.yml"; refused off 'c: if: false'
fixture step; sed 's/^\( *\)- run: .*piece\.sh c$/&\n\1  if: false/' "$t/good/rt2.yml" > "$t/step/rt2.yml"; refused step 'c: if: false'
fixture soft; sed 's/^  c:$/&\n    continue-on-error: true/' "$t/good/rt2.yml" > "$t/soft/rt2.yml"; refused soft 'c: continue-on-error: true'
fixture softok; sed 's/^  timing:$/&\n    continue-on-error: true/' "$t/good/rt2.yml" > "$t/softok/rt2.yml"
bash "$0" "$t/softok" > /dev/null || fail "continue-on-error on timing is refused"
fixture timingoff; sed 's/^  timing:$/&\n    if: false/' "$t/good/rt2.yml" > "$t/timingoff/rt2.yml"; refused timingoff 'timing: if: false'
fixture yaml; { echo "jobs:"; job c; } > "$t/yaml/more.yaml"; refused yaml '> c'
if grep -qs 'piece\.sh' .github/workflows/*.yml .github/workflows/*.yaml; then bash "$0" .github/workflows; fi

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
bash "$p" --table > "$t/table"      # piece, kind, path, the pull request of a later one or -, its own feature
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
    later) [ "${from%% *}" != - ] || fail "$path is marked later with no pull request" ;;
    *) fail "unknown kind '$kind' for $path" ;;
  esac
done < "$t/table"
# a later row whose path has landed: said here, so that somebody makes it a need; not a failure
landed() { # <repo>
  local x path from with
  while read -r x _ path from with; do
    [ ! -e "$1/$path" ] || { [ -n "$with" ] && ! grep -qE "^$with *=" "$1/Cargo.toml"; } || echo "ci_pieces: note: $path is on this commit and still \`later\` ($from) for piece $x in $p"
  done < <(bash "$1/$p" --table | awk '$2 == "later"')
}
landed .
features() { awk '/^\[/ {f = $0 == "[features]"; next} f && /^[A-Za-z0-9_-]+ *=/ {sub(/ *=.*/, ""); print}' "$1"; } # <Cargo.toml>
# a row with a feature that nothing brings would be left out for good, and only its log would say so;
# a feature with no row in lint is never seen by clippy
known() { # <repo>
  local x path with rc=0
  bash "$1/$p" --table > "$t/known"
  while read -r x _ path _ with; do
    [ -z "$with" ] || grep -qx -- "$with" <<<"$(features "$1/Cargo.toml")" || awk -v f="feature:$with" '$2 == "later" && $3 == f {ok = 1} END {exit !ok}' "$t/known" ||
      { echo "piece $x builds $path with $with, which is not in Cargo.toml and no later row brings it"; rc=1; }
  done < "$t/known"
  while read -r x; do
    awk -v f="feature:$x" '$1 == "lint" && $3 == f {ok = 1} END {exit !ok}' "$t/known" || { echo "the feature $x has no row in lint"; rc=1; }
  done < <(features "$1/Cargo.toml")
  return "$rc"
}
out="$(known .)" || fail "$out"
# every --test in a shown command exists
while read -r x; do
  for target in $(bash "$p" --show "$x" | sed -n 's/^+ //p' | grep -oE -- '--test [A-Za-z0-9_]+' | awk '{print $2}'); do
    [ -f "tests/$target.rs" ] || fail "piece $x runs --test $target, which is not here"
  done
done < "$t/list"
# a test of rt2 that no piece names would run in no job: `harness` builds without the feature
while read -r f; do
  awk -v f="$f" '$3 == f {ok = 1} END {exit !ok}' "$t/table" || fail "$f has tests of rt2 and no piece in $p names it"
done < <(grep -lE '^#!\[cfg\(feature = "rt2|cfg!\(feature = "rt2' tests/*.rs; grep -rl '#\[test\]' src/rt2)

# ---- presence is looked up, in a copy of the scripts with other files around them ----
copy() { rm -rf "$t/r"; mkdir -p "$t/r/scripts" "$t/r/tests" "$t/r/src"; cp -R scripts/ci "$t/r/scripts/"; cp Cargo.toml "$t/r/"; cp tests/*.rs "$t/r/tests/"; cp -R src/rt2 src/tput "$t/r/src/"; }
copy; rm "$t/r/tests/rt2_timer.rs"
for how in "--show b" b; do
  # shellcheck disable=SC2086
  if out="$(bash "$t/r/$p" $how 2>&1)"; then fail "piece b passes without tests/rt2_timer.rs ($how)"; fi
  grep -qx 'piece b: missing: tests/rt2_timer.rs' <<<"$out" || fail "piece b does not name what is missing: $out"
done
# later rows: in the copy the test of f is one, and so is a second file that never comes
copy; rm -f "$t/r/tests/rt2_feeds.rs"
sed -i.bak -E 's/^f +need +(tests\/rt2_feeds\.rs)$/f later \1 x\nf later tests\/rt2_absent.rs x/' "$t/r/$p"
[ "$(bash "$t/r/$p" --table | grep -c '^f later ')" = 2 ] || fail "the copy does not have the two later rows of piece f"
out="$(bash "$t/r/$p" f)" || fail "piece f fails where nothing of it is present"
grep -qx 'piece f: not on this commit' <<<"$out" || fail "piece f does not say that it is not on this commit: $out"
if grep -q '^+ ' <<<"$out"; then fail "piece f runs something where nothing of it is present"; fi
echo '#![cfg(feature = "rt2-full")]' > "$t/r/tests/rt2_feeds.rs"
out="$(bash "$t/r/$p" --show f)" || fail "piece f cannot be shown once its test is there"
grep -qE '^\+ .*cargo test .*--features rt2-full --test rt2_feeds( |$)' <<<"$out" || fail "piece f does not pick up tests/rt2_feeds.rs: $out"
grep -qx 'not on this commit: tests/rt2_absent.rs' <<<"$out" || fail "piece f does not say what is left out: $out"
grep -qF 'note: tests/rt2_feeds.rs is on this commit' <<<"$(landed "$t/r")" || fail "a later row that has landed is not reported"
# the live tests: two files, each with its own feature, none of them in a blocking piece
rm -f "$t"/r/tests/rt2_*live.rs; sed -i.bak -E 's/^(live +)need +(tests\/rt2_(feeds_)?live\.rs).*/\1later \2 x/' "$t/r/$p"
grep -qx 'piece live: not on this commit' <<<"$(bash "$t/r/$p" live)" || fail "piece live does not say that it is not on this commit"
for x in rt2_feeds_live:rt2-full rt2_live:rt2-hyper; do
  echo '// here' > "$t/r/tests/${x%:*}.rs"
  grep -qE "^\+ cargo test .*--features ${x#*:} --test ${x%:*} -- --ignored " <<<"$(bash "$t/r/$p" --show live)" || fail "piece live does not run ${x%:*}"
done
[ "$(grep -c '^+ ' <<<"$(bash "$t/r/$p" --show live)")" = 2 ] || fail "piece live does not run both live files"
while read -r x; do
  [ "$x" = live ] || ! grep -qE -- '--test rt2_(feeds_)?live( |$)' <<<"$(bash "$t/r/$p" --show "$x")" || fail "piece $x runs a live test"
done < "$t/list"
# a row may need another feature than its piece: tests of ordinary libraries on rt2, in i and under AddressSanitizer in c-asan
runs() { grep -qE -- "^\\+ .*cargo .*test .*--features $2 .*$3" <<<"$(bash "$t/r/$p" --show "$1")" || fail "piece $1 does not run $3 with $2: $(bash "$t/r/$p" --show "$1")"; }
# the start is a commit without any of it: its rows are later there, whatever they are by now
copy; sed -i.bak -E '/^rt2-(io|hyper|full) *=/d' "$t/r/Cargo.toml"; mkdir -p "$t/r/docs"
unlanded='tests/rt2_(io|spawn|ws_lib|http_lib|lib_limits|soak_local|soak_heap|channels|deadline)\.rs|src/rt2/hyper_io\.rs|docs/rt2-guide\.md|feature:rt2-(io|hyper|full)'
sed -i.bak -E "s#^((i|a|a-miri|b-asan|c-asan|lint) +)need +($unlanded) *\$#\\1later \\3 x#; s#^(i +)need +(tests/rt2_net\.rs) *\$#\\1later \\2 x#" "$t/r/$p"
rm -f "$t/r/tests/rt2_spawn.rs"
for x in io ws_lib http_lib lib_limits soak_local soak_heap channels deadline; do rm -f "$t/r/tests/rt2_$x.rs"; done; rm -f "$t/r/src/rt2/hyper_io.rs" "$t/r/docs/rt2-guide.md"
[ "$(bash "$t/r/$p" i | tail -1)" = "piece i: not on this commit" ] || fail "piece i runs the socket tests with a feature that is not there"
before="$(bash "$t/r/$p" --show c-asan | grep '^+ ')"
for x in io spawn ws_lib http_lib lib_limits soak_local soak_heap channels deadline; do echo '#[test]' > "$t/r/tests/rt2_$x.rs"; done; echo '#[test]' > "$t/r/src/rt2/hyper_io.rs"; echo '# guide' > "$t/r/docs/rt2-guide.md"
printf '[features]\nrt2-io = []\n' >> "$t/r/Cargo.toml"      # the traits have landed, the adapter for hyper has not
runs i rt2-io '--test rt2_net$'; runs i rt2-io '--test rt2_ws_lib$'; runs i rt2 '--test rt2_channels$'
if grep -q '^+ .*rt2-hyper' <<<"$(bash "$t/r/$p" --show i)"; then fail "piece i uses a feature that is not there"; fi
printf 'rt2-hyper = []\nrt2-full = []\n' >> "$t/r/Cargo.toml"
for x in i c-asan; do
  runs "$x" rt2-hyper '--lib -- rt2::hyper_io$'; runs "$x" rt2-hyper '--test rt2_http_lib$'; runs "$x" rt2-hyper '--test rt2_soak_local$'; runs "$x" rt2-hyper '--test rt2_lib_limits$'
  runs "$x" rt2-io '--test rt2_ws_lib$'; runs "$x" rt2 '--test rt2_channels$'; runs "$x" rt2 '--test rt2_deadline$'
done
runs i rt2-hyper '--test rt2_soak_heap$'; runs i rt2-full '--doc$'; runs c-asan rt2-io '--test rt2_io$'; for x in a a-miri b-asan; do runs "$x" rt2 '--test rt2_spawn$'; done
# clippy sees each feature that is there, whether its row is still later or a need by now
lints() { [ "$(grep -cE -- "--features $1 -- " <<<"$(bash "$t/r/$p" --show lint | tr -d '\\')")" = 1 ] || fail "lint does not run clippy once with $1: $(bash "$t/r/$p" --show lint)"; }
lints rt2; lints mini-knob,rt2; lints mimalloc; lints rt2-io; lints rt2-hyper
sed -i.bak -E 's/^(lint +)later( feature:rt2-(io|hyper)) .*/\1need \2/' "$t/r/$p"
grep -qE '^lint +need +feature:rt2-io$' "$t/r/$p" || fail "the copy still has the feature as a later row"
lints rt2; lints rt2-io; lints rt2-hyper
[ "$(bash "$t/r/$p" --show c-asan | grep '^+ ' | head -n "$(wc -l <<<"$before")")" = "$before" ] || fail "the first commands of c-asan changed with the libraries"
copy; sed -i.bak -E 's/^(i +tests\/rt2_net\.rs +)rt2-io$/\1rt2-oi/' "$t/r/$p"
if out="$(known "$t/r")"; then fail "a row with a feature that nothing brings is accepted"; fi
grep -qF 'piece i builds tests/rt2_net.rs with rt2-oi' <<<"$out" || fail "the row with the unknown feature is not named: $out"
copy; printf '[features]\nnew = []\n' >> "$t/r/Cargo.toml"
if out="$(known "$t/r")"; then fail "a feature that clippy never sees is accepted"; fi
grep -qx 'the feature new has no row in lint' <<<"$out" || fail "the feature without a row is not named: $out"
copy; sed -i.bak -E 's/^i +(need|later) +tests\/rt2_net\.rs.*/i later tests\/rt2_net.rs/' "$t/r/$p"
grep -qx 'i later tests/rt2_net.rs - rt2-io' <<<"$(bash "$t/r/$p" --table)" || fail "a later row with no pull request shows its feature in that place"
# files are there and no command came of it: that is no pass (rows that are later in the copy: a missing need fails before that)
copy; sed -i.bak -E 's/^(g +)need +(src\/t2o\.rs|tests\/t2o_cli\.rs|tests\/many_timers\.rs|tests\/task_turns\.rs|tests\/order_burst\.rs|tests\/rivals_trials\.rs).*/\1later \2 x/' "$t/r/$p"
rm -rf "$t/r/src/t2o.rs" "$t/r/tests/t2o_cli.rs" "$t/r/tests/many_timers.rs" "$t/r/tests/task_turns.rs" "$t/r/tests/order_burst.rs" "$t/r/tests/rivals_trials.rs"; echo '// no test' > "$t/r/src/t2o.rs"
for how in "--show g" g; do
  # shellcheck disable=SC2086
  if out="$(bash "$t/r/$p" $how 2>&1)"; then fail "a piece that runs no command passes ($how): $out"; fi
  grep -q 'piece g: FAILED: .*no command' <<<"$out" || fail "a piece that runs no command does not say so: $out"
done

# ---- --show runs nothing and makes nothing; CDPATH does not lead to another tree ----
mkdir -p "$t/none" "$t/decoy/scripts/ci"
for x in mktemp mkdir rustc rustup cargo git curl tar python3; do printf '#!/bin/sh\necho "%s $*" >> "%s/ran"\nexit 1\n' "$x" "$t" > "$t/none/$x"; done; chmod +x "$t/none/"*
while read -r x; do PATH="$t/none:$PATH" bash "$p" --show "$x" > /dev/null 2>&1 || fail "piece $x cannot be shown without tools"; done < "$t/list"
[ ! -e "$t/ran" ] || fail "--show ran: $(cat "$t/ran")"
(cd "$t/r" && CDPATH="$t/decoy" bash "$p" --show b > /dev/null 2>&1) || fail "CDPATH leads piece.sh to another tree"

# ---- a green exit needs tests that ran: cargo is a stand-in here ----
copy; mkdir -p "$t/bin"
cat > "$t/bin/cargo" <<'C'
#!/usr/bin/env bash
echo "$CARGO_PROFILE_RELEASE_LTO/$CARGO_PROFILE_RELEASE_CODEGEN_UNITS $* ${CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS:-false}/${CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS:-false}" >> "$FAKE_CALLS"
for n in $FAKE_RUN; do
  i=0; case "$n" in */*) i="${n#*/}" ;; esac; n="${n%/*}"
  printf 'running %s tests\n\ntest result: ok. %s passed; 0 failed; %s ignored; 0 measured; 0 filtered out; finished in 0.00s\n' $((n + i)) "$n" "$i"
done
read -ra rc <<<"$FAKE_RC"; nth="$(wc -l < "$FAKE_CALLS")"
exit "${rc[nth - 1]:-${rc[-1]}}"
C
chmod +x "$t/bin/cargo"
# fake <tests each target passes, or passes/ignores> <exit code of each call, the last one for the rest> <piece>
fake() { : > "$t/calls"; PATH="$t/bin:$PATH" FAKE_CALLS="$t/calls" FAKE_RUN="$1" FAKE_RC="$2" bash "$t/r/$p" "$3" > "$t/out" 2>&1; }
must_fail() { if fake "$1" "$2" "$3"; then fail "piece $3 passes though $4: $(cat "$t/out")"; fi; }
names() { grep -qF "FAILED: $1" "$t/out" || fail "the failing command is not named, wanted '$1': $(cat "$t/out")"; }
fake 3 0 b || fail "piece b fails though cargo passes: $(cat "$t/out")"
# plain runs first, then the same commands with debug assertions and overflow checks, which --release turns off
[ "$(awk '{print $NF}' "$t/calls" | uniq | tr '\n' ' ')" = "false/false true/true " ] || fail "piece b does not run plain and then with assertions: $(cat "$t/calls")"
[ "$(sed -n 's/ false\/false$//p' "$t/calls")" = "$(sed -n 's/ true\/true$//p' "$t/calls")" ] || fail "the two runs of piece b differ: $(cat "$t/calls")"
plain="$(grep -c 'false/false$' "$t/calls")"
must_fail 3 "$(printf '0 %.0s' $(seq "$plain"))101" b "only its run with assertions fails"
names "env CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true cargo test"
if grep -q 'FAILED: .*ASSERTIONS=false' "$t/out"; then fail "the plain run is named, but the run with assertions failed"; fi
for x in a b c d e f g h i; do
  on="$(bash "$p" --show "$x" | grep -c '^+ .*ASSERTIONS=true .*CHECKS=true cargo test ' || true)" off="$(bash "$p" --show "$x" | grep -c '^+ .*ASSERTIONS=false .*CHECKS=false cargo test ' || true)"
  [ "$on" = "$off" ] || fail "piece $x runs $off commands plain and $on with assertions"
done
# the channel relies on fences: under Miri it runs once with its tests counted, then in seven more thread orders, one per seed; the whole file, not a part of it
[ "$(bash "$p" --show d-miri | tr -d "\\\\'" | grep -cE '^\+ env MIRIFLAGS=-Zmiri-disable-isolation( -Zmiri-many-seeds=1..8 -Zmiri-many-seeds-keep-going)? cargo .* --test rt2_program$')" = 2 ] || fail "piece d-miri does not run rt2_program counted and in seven more thread orders: $(bash "$p" --show d-miri)"
# one thread order finds a wrong take of the ready flag about one time in three: counted once, then in fifteen more
[ "$(bash "$p" --show a-miri | tr -d "\\\\'" | grep -cE '^\+ env MIRIFLAGS=-Zmiri-disable-isolation( -Zmiri-many-seeds=1..16 -Zmiri-many-seeds-keep-going)? cargo .* --lib -- rt2::wake_tests$')" = 2 ] || fail "piece a-miri does not run wake_tests counted and in fifteen more thread orders: $(bash "$p" --show a-miri)"
# a store in place of a swap in src/tpc.rs shows under Miri and may stay green on x86-64: both tests by name, counted once, then in four more thread orders
seconds='tpc::tests::the_main_future_sees_what_a_second_wake_brought tpc::tests::a_spawned_task_sees_what_a_second_wake_brought'
[ "$(bash "$p" --show tpc-miri | tr -d "\\\\'" | grep -cE "^\\+ env MIRIFLAGS=-Zmiri-disable-isolation( -Zmiri-many-seeds=1..5 -Zmiri-many-seeds-keep-going)? cargo \\+nightly-[0-9-]+ miri test --locked --lib -- --exact $seconds\$")" = 2 ] || fail "piece tpc-miri does not run its two tests counted and in four more thread orders: $(bash "$p" --show tpc-miri)"
cp src/tpc.rs "$t/r/src/"; printf '#!/bin/sh\necho miri\n' > "$t/bin/rustup"; chmod +x "$t/bin/rustup"      # Miri is installed, says the stand-in
fake 2 0 tpc-miri || fail "piece tpc-miri fails though its two tests pass: $(cat "$t/out")"
[ "$(wc -l < "$t/calls")" -eq 2 ] || fail "piece tpc-miri does not call cargo twice: $(cat "$t/calls")"
must_fail 1 0 tpc-miri "one of its tests has another name now"
must_fail 1/1 0 tpc-miri "one of its tests was ignored"
must_fail 2 "101 0" tpc-miri "the counted run fails"; names "env MIRIFLAGS=-Zmiri-disable-isolation cargo"
must_fail 2 "0 101" tpc-miri "one of the other thread orders fails"; names "env MIRIFLAGS=-Zmiri-disable-isolation -Zmiri-many-seeds=1..5"
for x in a-miri tpc-miri b-asan; do grep -qx 'profile: dev, debug assertions on' <<<"$(bash "$p" --show "$x")" || fail "piece $x does not say that assertions are on"; done
for x in b-asan c-asan; do      # every command, with both options
  out="$(bash "$p" --show "$x" | grep '^+ ')"
  if grep -qv ' ASAN_OPTIONS=detect_leaks=0:detect_stack_use_after_return=0 ' <<<"$out"; then fail "piece $x does not set both options of AddressSanitizer: $out"; fi
done
must_fail 3 101 b "cargo fails"; names "env CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=false"
[ "$(wc -l < "$t/calls")" -ge 2 ] || fail "piece b stops at its first failing command and hides the rest"
must_fail 3 "101 0" b "its first command fails"; names "env CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=false"
must_fail "3 0" 0 b "a target ran no test"
must_fail 0/2 0 b "every test was ignored"
must_fail "3 0/2" 0 b "every test of one target was ignored"
fake 3/2 0 b || fail "piece b fails because some of its tests are ignored: $(cat "$t/out")"
must_fail "" 0 b "nothing ran"
# the pieces that go through run(): lint has several commands
fake "" 0 lint || fail "piece lint fails though clippy passes: $(cat "$t/out")"
must_fail "" 101 lint "clippy fails"; names "cargo clippy"
must_fail "" "101 0" lint "its first command fails"; names "cargo clippy --release --all-targets --locked -- -D warnings"
[ "$(wc -l < "$t/calls")" -ge 3 ] || fail "piece lint stops at its first failing command and hides the rest"
must_fail 2 0 timing "a listed test did not run"
must_fail 2/1 0 timing "a listed test was ignored"
fake 3 0 timing || fail "piece timing fails though both targets ran their tests: $(cat "$t/out")"
if grep -v -- ' --locked' "$t/calls"; then fail "a cargo command without --locked"; fi
echo '* x # a pattern, not a name' > "$t/r/scripts/ci/timing-tests.txt"
fake 1 0 timing || fail "piece timing with one line: $(cat "$t/out")"
[ "$(grep -cF -- '--test * -- ' "$t/calls")" = 1 ] || fail "a pattern in timing-tests.txt is expanded: $(cat "$t/calls")"

# ---- results/ holds published numbers: a test that changes it fails shell and python ----
copy; mkdir -p "$t/r/tests/sh" "$t/r/results"; cp requirements-dev.txt "$t/r/"; echo 1 > "$t/r/results/a"; rm -rf "$t/r/src"
printf '#!/bin/sh\nexit 0\n' > "$t/bin/taskset"
cat > "$t/bin/python3" <<'C'
#!/bin/sh
echo "python3 $*" >> "$FAKE_CALLS.python"
has_pytest=""      # as on the GitHub runner: only the virtual environment gets it
case "$1 $2" in
  scripts/remote_wake_locked.py*) exit "${FAKE_LOCKED:-0}" ;;
  "-m venv") mkdir -p "$3/bin"; for x in python python3; do sed "s/^has_pytest=.*/has_pytest=$FAKE_PYTEST/" "$0" > "$3/bin/$x"; chmod +x "$3/bin/$x"; done ;;
  "-m pytest")
    [ -n "$has_pytest" ] || { echo "No module named pytest" >&2; exit 1; }
    if [ -n "$DIRT" ] && [ "$3" != --version ]; then echo 2 > "results/$DIRT"; fi ;;
esac
C
chmod +x "$t"/bin/*
export FAKE_PYTEST=yes
for x in a b; do echo 'echo "$0" >> "$FAKE_CALLS"; python3 -m pytest --version || exit 1; if [ -n "$DIRT" ]; then echo 2 > "results/$DIRT"; fi' > "$t/r/tests/sh/$x.sh"; done; cp "$t/r/tests/sh/a.sh" "$t/r/tests/round2_x_test.sh"
g() { git -C "$t/r" -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false "$@"; }
g init -q; g add -A; g commit -qm x; g update-ref refs/remotes/origin/main HEAD
for x in shell python; do
  DIRT="" fake "" 0 "$x" || fail "piece $x fails though nothing changed: $(cat "$t/out")"
  for d in a new; do      # a published file, and a new one
    if DIRT=$d fake "" 0 "$x"; then fail "piece $x passes though a test changed results/$d"; fi
    grep -q "FAILED: .*results/" "$t/out" || fail "piece $x does not name results/: $(cat "$t/out")"
    g checkout -q -- results; rm -f "$t/r/results/new"
  done
done
# python: one call for all tests, and what it leaves out runs in a second call, so that no test is lost.
# Both calls are compared as a whole: a -k or an --ignore would lose tests too.
out="$(bash "$p" --show python | grep '^+ python3 -m pytest ' || true)"
left="$(sed -n '1s/.* --deselect \([^ ]*\) tests$/\1/p' <<<"$out")"
[ -n "$left" ] && [ "$out" = "+ python3 -m pytest -q -n auto --dist worksteal --deselect $left tests"$'\n'"+ python3 -m pytest -q $left" ] || fail "piece python does not run every test once: $out"
# a shell test calls `python3 -m pytest`: the piece brings it, and stops before the tests when it could not
DIRT="" fake "" 0 shell || fail "piece shell does not bring pytest: $(cat "$t/out")"
[ "$(wc -l < "$t/calls")" -eq 4 ] || fail "piece shell did not ask for cargo and run its three tests: $(cat "$t/calls")"
# The first call of cargo installs the toolchain. pip calls `rustc --version` too and stops it after half a second, so a
# pip that comes first can leave half a toolchain. When cargo fails, it is said, and neither pip nor a test runs.
: > "$t/calls.python"
DIRT="" must_fail "" 1 shell "cargo does not start"
{ grep -q '^piece shell: FAILED: cargo --version' "$t/out" && [ "$(wc -l < "$t/calls")" -eq 1 ]; } || fail "piece shell runs tests without a toolchain: $(cat "$t/calls" "$t/out")"
[ ! -s "$t/calls.python" ] || fail "piece shell calls python3 before the toolchain is there: $(cat "$t/calls.python")"
for x in shell python; do
  if DIRT="" FAKE_PYTEST="" fake "" 0 "$x"; then fail "piece $x passes without pytest"; fi
  grep -q "^piece $x: .*pytest" "$t/out" || fail "piece $x does not say that pytest is missing: $(cat "$t/out")"
  if grep -qv ' --version ' "$t/calls"; then fail "piece $x runs its tests without pytest"; fi
done
# harness: targets without tests are right there, a suite without tests is not
fake "0 200 245" 0 harness ||fail "piece harness fails though the suite passed: $(cat "$t/out")"
must_fail "0 0" 0 harness "no test ran"
must_fail "0 444" 0 harness "a part of the suite did not run"
must_fail "0/400" 0 harness "every test was ignored"
must_fail "0 200 245" 101 harness "cargo fails"
copy

# ---- the build profile: quick unless the caller sets it, and printed ----
(unset CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS; fake 3 0 b)
grep -q '^off/16 ' "$t/calls" || fail "the profile is not lto off, 16 codegen units: $(cat "$t/calls")"
grep -qE '^profile: .*lto=off.*codegen-units=16$' <<<"$(head -3 "$t/out")" || fail "the profile is not printed: $(head -3 "$t/out")"
(export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1; fake 3 0 b)
grep -q '^fat/1 ' "$t/calls" || fail "the caller's profile is not kept: $(cat "$t/calls")"
grep -qE '^profile: .*lto=fat.*codegen-units=1$' <<<"$(head -3 "$t/out")" || fail "the caller's profile is not printed: $(head -3 "$t/out")"

# ---- wake: one codegen unit, as in the release profile, or monoio does not run there; and the count of locked instructions ----
mkdir -p "$t/r/src/bin"; cp -R src/bin/remote_wake "$t/r/src/bin/"; cp scripts/remote_wake_locked.py "$t/r/scripts/"
for x in gdb nm; do printf '#!/bin/sh\n' > "$t/bin/$x"; chmod +x "$t/bin/$x"; done
: > "$t/calls.python"
(unset CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS; fake "13 10" 0 wake) || fail "piece wake fails though all passes: $(cat "$t/out")"
if grep -v '^off/1 ' "$t/calls"; then fail "piece wake does not build one codegen unit"; fi
grep -qE '^profile: .*lto=off.*codegen-units=1$' <<<"$(head -3 "$t/out")" || fail "piece wake prints another profile: $(head -3 "$t/out")"
[ "$(awk '{print $2, $NF}' "$t/calls" | tr '\n' ' ')" = "test false/false build false/false test true/true " ] || fail "piece wake does not test, build, and test with assertions: $(cat "$t/calls")"
grep -qx 'python3 scripts/remote_wake_locked.py target/release/remote_wake' "$t/calls.python" || fail "piece wake does not count the locked instructions: $(cat "$t/calls.python")"
(export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4; fake "13 10" 0 wake); grep -q '^off/4 ' "$t/calls" || fail "piece wake does not keep the caller's units: $(cat "$t/calls")"
must_fail "12 10" 0 wake "a test is missing"
if FAKE_LOCKED=1 fake "13 10" 0 wake; then fail "piece wake passes though the count is wrong"; fi
names "python3 scripts/remote_wake_locked.py"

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

#!/usr/bin/env bash
# One piece of the test suite: a CI job runs one piece, and the same command repeats it on any Linux host.
#   piece.sh <piece>          run it
#   piece.sh --list           every piece, one per line
#   piece.sh --show <piece>   print its commands on this commit, run nothing
#   piece.sh --table          the files the pieces need: piece, need or later, path, what a later one arrives with or -, its own feature
set -euo pipefail
unset CDPATH
cd "$(dirname "$0")/../.."

# piece | how | features | what it covers
#   test: cargo test, release, then once more with debug assertions and overflow checks, which --release turns off.
#   asan: AddressSanitizer. miri: Miri. own: the function piece_<name> below.
PIECES='
a       |test|rt2     |the task core of rt2 and the spawn shortcut
a-miri  |miri|rt2     |the task core, the timers and the event buffer of rt2 under Miri, and its ready flag in sixteen thread orders
b       |test|rt2     |the timers of rt2
b-asan  |asan|rt2     |the timers of rt2, the spawn shortcut, panics while a runtime is dropped, channel, select, shutdown and host lookup, under AddressSanitizer
c       |test|rt2     |the sockets of rt2 and their fair share of the loop
c-asan  |asan|rt2     |the sockets of rt2, and ordinary libraries on them, under AddressSanitizer
d       |test|rt2     |channel, select, timeout and shutdown
d-miri  |miri|rt2     |channel, select, timeout and shutdown under Miri, in eight thread orders, and host lookup in one
e       |test|rt2-dns |host lookup on other threads
f       |test|rt2-full|the example feed: a recording of the exchange, and servers that fail
g       |test|rt2     |tick to order, many timers, the turns of a task, an order in a flood of feeds, and every trial of the stage rivals
h       |test|rt2     |rt2 in the throughput harness, and where the measured thread and the notifier of the latency harness run
i       |test|rt2-io  |the standard read and write traits, and ordinary libraries on rt2
wake    |own |rt2     |a wake from one core to another: its test program, and the locked instructions that rt2 runs for one
tpc-miri|own |        |a second wake of a future in src/tpc.rs, the main one and a spawned one, under Miri in three thread orders
live    |own |        |rt2 against public prices, over the network: the ignored tests; never blocks
lint    |own |        |clippy with every set of features
harness |own |        |the Rust suite without rt2: the five runtimes, needs io_uring
python  |own |        |the Python tests
shell   |own |        |the shell tests
secrets |own |        |secret scan of the whole history, and no host address in published files
timing  |own |        |the load-sensitive tests of timing-tests.txt, alone; does not block
'

# piece, need or later, path, what a later one arrives with
#   need: absent fails the piece. later: absent is left out, and said. Turn a later into a need once it is on main.
#   src/ files stand for the unit tests in them, tests/ files for a test target, docs/ files for the doc tests,
#   feature: for a line in Cargo.toml.
TABLE='
a       need  src/rt2/mod.rs
a       need  src/rt2/task.rs
a       need  src/rt2/wake_tests.rs
a       need  tests/rt2.rs
a       need  tests/rt2_owner_restore.rs
a       need  tests/rt2_panic_hook.rs
a       need  tests/rt2_spawn.rs
a       need  tests/rt2_drop_panic.rs
a-miri  need  src/rt2/mod.rs
a-miri  need  src/rt2/task.rs
a-miri  need  src/rt2/timer.rs
a-miri  need  src/rt2/net/events.rs
a-miri  need  src/rt2/fair_tests.rs
a-miri  need  src/rt2/wake_tests.rs
a-miri  need  tests/rt2.rs
a-miri  need  tests/rt2_timer.rs
a-miri  need  tests/rt2_panic_hook.rs
a-miri  need  tests/rt2_spawn.rs
a-miri  need  tests/rt2_drop_panic.rs
b       need  src/rt2/timer.rs
b       need  tests/rt2_timer.rs
b-asan  need  src/rt2/timer.rs
b-asan  need  tests/rt2_timer.rs
b-asan  need  tests/rt2_spawn.rs
b-asan  need  tests/rt2_program.rs
b-asan  need  tests/rt2_drop_panic.rs
b-asan  need  tests/rt2_dns.rs
c       need  src/rt2/fair_tests.rs
c       need  src/rt2/net/events.rs
c       need  tests/rt2_net.rs
c-asan  need  src/rt2/fair_tests.rs
c-asan  need  src/rt2/net/events.rs
c-asan  need  tests/rt2_net.rs
c-asan  need  tests/rt2_io.rs
c-asan  need  src/rt2/hyper_io.rs
c-asan  need  tests/rt2_ws_lib.rs
c-asan  need  tests/rt2_http_lib.rs
c-asan  need  tests/rt2_soak_local.rs
c-asan  need  tests/rt2_lib_limits.rs
c-asan  need  tests/rt2_channels.rs
c-asan  need  tests/rt2_deadline.rs
d       need  tests/rt2_program.rs
d-miri  need  tests/rt2_program.rs
d-miri  need  tests/rt2_dns.rs
e       need  src/rt2/dns.rs
e       need  tests/rt2_dns.rs
f       need  tests/rt2_feeds.rs
g       need  src/t2o.rs
g       need  tests/t2o_cli.rs
g       need  tests/many_timers.rs
g       need  tests/task_turns.rs
g       need  tests/order_burst.rs
g       need  tests/rivals_trials.rs
h       need  src/tput/echo_std.rs
h       need  tests/tput_echo_std.rs
h       need  tests/tput_run.rs
h       need  tests/tput_floor.rs
h       need  tests/measured_thread.rs
i       need  tests/rt2_io.rs
i       need  tests/rt2_net.rs
i       need  src/rt2/hyper_io.rs
i       need  tests/rt2_ws_lib.rs
i       need  tests/rt2_http_lib.rs
i       need  tests/rt2_soak_local.rs
i       need  tests/rt2_lib_limits.rs
i       need  tests/rt2_soak_heap.rs
i       need  tests/rt2_channels.rs
i       need  tests/rt2_deadline.rs
i       need  docs/rt2-guide.md
wake    need  src/bin/remote_wake/tests.rs
wake    need  tests/remote_wake.rs
wake    need  scripts/remote_wake_locked.py
tpc-miri need src/tpc.rs
live    need  tests/rt2_live.rs
live    need  tests/rt2_feeds_live.rs
lint    need  feature:rt2
lint    need  feature:mini-knob
lint    need  feature:mimalloc
lint    need  feature:rt2-io
lint    need  feature:rt2-hyper
lint    need  feature:rt2-dns
lint    need  feature:rt2-full
lint    need  feature:floor
lint    need  feature:floor-count
harness need  scripts/ci/timing-tests.txt
python  need  requirements-dev.txt
shell   need  tests/sh
shell   need  requirements-dev.txt
secrets need  .gitleaks.toml
secrets need  scripts/check_no_addresses.py
timing  need  scripts/ci/timing-tests.txt
'

# piece, path, feature: rows that are built with another feature than their piece. Without that feature the row is not here.
WITH='
b-asan tests/rt2_dns.rs        rt2-dns
d-miri tests/rt2_dns.rs        rt2-dns
c-asan tests/rt2_io.rs         rt2-io
c-asan tests/rt2_ws_lib.rs     rt2-io
c-asan src/rt2/hyper_io.rs     rt2-hyper
c-asan tests/rt2_http_lib.rs   rt2-hyper
c-asan tests/rt2_soak_local.rs rt2-hyper
c-asan tests/rt2_lib_limits.rs rt2-hyper
i      tests/rt2_net.rs        rt2-io
i      tests/rt2_channels.rs   rt2
i      tests/rt2_deadline.rs   rt2
i      src/rt2/hyper_io.rs     rt2-hyper
i      tests/rt2_http_lib.rs   rt2-hyper
i      tests/rt2_soak_local.rs rt2-hyper
i      tests/rt2_lib_limits.rs rt2-hyper
i      tests/rt2_soak_heap.rs  rt2-hyper
i      docs/rt2-guide.md       rt2-full
h      tests/tput_floor.rs     floor-count
'

# gitleaks release archives, from gitleaks_8.30.1_checksums.txt of the same release
GITLEAKS=8.30.1
GITLEAKS_SHA_x64=551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb
GITLEAKS_SHA_arm64=e4a487ee7ccd7d3a7f7ec08657610aa3606637dab924210b3aee62570fb4b080

pieces() { awk -F'|' 'NF >= 4 {gsub(/ /, "", $1); print $1}' <<<"$PIECES"; }
field() { awk -F'|' -v p="$1" -v n="$2" '{k = $1; gsub(/ /, "", k)} k == p {v = $n; gsub(/^ +| +$/, "", v); print v}' <<<"$PIECES"; }
rows() { awk -v p="$1" '$1 == p' <<<"$TABLE"; }
present() {
  case "$1" in
    feature:*) grep -qE "^${1#feature:} *=" Cargo.toml ;;
    *) [ -e "$1" ] ;;
  esac
}
with() { awk -v p="$1" -v f="$2" '$1 == p && $2 == f {print $3}' <<<"$WITH"; } # <piece> <path>: its own feature, or nothing
here() { local w; w="$(with "$piece" "$1")"; present "$1" && { [ -z "$w" ] || present "feature:$w"; }; } # a row of this piece
die() { echo "piece $piece: $*" >&2; exit 1; }

show=""
case "${1-}" in
  --list) pieces; exit 0 ;;
  --table) while read -r a b c d _; do [ -z "$a" ] || echo "$a $b $c ${d:--} $(with "$a" "$c")"; done <<<"$TABLE"; exit 0 ;;
  --show) show=1; shift ;;
esac
piece="${1-}"
if [ $# -ne 1 ] || ! grep -qxF -- "$piece" <<<"$(pieces)"; then
  echo "usage: piece.sh <piece>; no piece '$*'. The pieces: $(pieces | tr '\n' ' ')" >&2
  exit 2
fi
how="$(field "$piece" 2)" features="$(field "$piece" 3)"
echo "piece $piece: $(field "$piece" 4)"

# The release profile of Cargo.toml (fat LTO, one codegen unit) takes too long for a job per piece.
# In several units a waker of monoio and its clone do not compare as the same, and remote_wake refuses to run it.
[ "$piece" != wake ] || CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-1}"
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}" CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-16}"
case "$how $piece" in
  asan* | miri* | *-miri) echo "profile: dev, debug assertions on" ;;
  *) echo "profile: release, lto=$CARGO_PROFILE_RELEASE_LTO, codegen-units=$CARGO_PROFILE_RELEASE_CODEGEN_UNITS" ;;
esac

# ---- what of the piece is on this commit ----
gone=0 found=0
while read -r _ kind path _; do
  if here "$path"; then found=$((found + 1))
  elif [ "$kind" = need ]; then echo "piece $piece: missing: $path"; gone=1
  else w="$(with "$piece" "$path")"; echo "not on this commit: $path${w:+ with $w}"; fi
done < <(rows "$piece")
[ "$gone" -eq 0 ] || exit 1
if [ "$found" -eq 0 ]; then echo "piece $piece: not on this commit"; exit 0; fi

if [ -n "$show" ]; then
  tmp=/tmp/piece      # only printed
else
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
fi
rc=0 commands=0 again=""

# Every command goes through `run` or `tests`, which print it first. A failing one does not stop the others; the piece fails at the end.
say() { local s; s="$(printf '%q ' "$@")"; echo "+ ${s% }"; commands=$((commands + 1)); }
failed() { echo "piece $piece: FAILED: $*"; rc=1; }
run() { say "$@"; [ -n "$show" ] || "$@" < /dev/null || failed "$*"; }
# tests <n> <cargo command>: the command must pass, in every target of it a test must pass, and all together at least n.
# suite <n> <cargo command>: the same, but a target may be empty. An ignored test does not count in either.
tests() { counted 'if ($4 == 0) z = 1' "in a target no test passed, or fewer than $1 did" "$@"; }
suite() { counted '' "fewer than $1 tests passed" "$@"; }
counted() { # <awk for a target> <what is wrong> <n> <cargo command>
  local each="$1" wrong="$2" want="$3" ran; shift 3
  say "$@"
  [ -z "$show" ] || return 0
  "$@" < /dev/null | tee "$tmp/out" || { failed "$*"; return 0; }
  ran="$(awk "/^test result: / {n += \$4; $each} END {print z ? 0 : n + 0}" "$tmp/out")"
  [ "$ran" -ge "$want" ] || failed "$wrong: $*"
}
# Several tests ask git about older commits, and so does the secret scan; without them some would pass unchecked.
full_history() {
  [ -z "$show" ] || return 0
  [ "$(git rev-parse --is-shallow-repository 2>/dev/null)" = false ] || die "needs a git clone with its whole history (actions/checkout: fetch-depth: 0)"
}
need_tools() {
  [ -z "$show" ] || return 0
  local x missing=""
  for x in "$@"; do command -v "$x" > /dev/null 2>&1 || missing="$missing $x"; done
  [ -z "$missing" ] || die "not installed:$missing"
}

# results/ holds published numbers: the tests must leave it as it was, as in scripts/local-checks.sh.
results_state() { git status --porcelain --untracked-files=all -- results; git diff HEAD -- results | cksum; }
keep_results() { [ -n "$show" ] || results_before="$(results_state)"; }
results_unchanged() {
  [ -n "$show" ] || [ "$(results_state)" = "$results_before" ] || { failed "the tests changed results/:"; git status --short --untracked-files=all -- results; }
}

# ---- pieces a to i ----
# src/rt2/net.rs -> rt2::net, src/rt2/mod.rs -> rt2::tests (its own tests, not those of its children)
module() { local m="${1#src/}"; m="${m%.rs}"; m="${m%/mod}$([ "${m##*/}" = mod ] && echo /tests || true)"; echo "${m//\//::}"; }
cargo_piece() { # <cargo command that ends in its features>...
  local path target feature
  while read -r _ _ path _; do
    here "$path" || continue
    feature="$(with "$piece" "$path")"
    set -- "${@:1:$#-1}" "${feature:-$features}"
    case "$path" in
      src/*)
        if grep -q '#\[test\]' "$path"; then tests 1 "$@" --lib -- "$(module "$path")"; else [ -n "$again" ] || echo "no unit tests in $path"; fi ;;
      tests/*)
        target="${path#tests/}"
        tests 1 "$@" --test "${target%.rs}" ;;
      docs/*) tests 1 "$@" --doc ;;
    esac
  done < <(rows "$piece")
}
# The toolchain for Miri and AddressSanitizer: one date, in nightly.txt.
nightly() {
  toolchain="nightly-$(cat scripts/ci/nightly.txt)"
  [ -z "$show" ] || return 0
  if ! grep -q '^miri' <<<"$(rustup component list --installed --toolchain "$toolchain" 2>/dev/null)"; then
    run rustup toolchain install "$toolchain" --profile minimal -c miri,rust-src
    [ "$rc" -eq 0 ] || exit 1
  fi
}

# ---- the other pieces ----
piece_wake() {
  local test=(cargo test --release --locked --features "$features" --bin remote_wake --test remote_wake -- --nocapture)
  need_tools gdb nm python3
  tests 23 "${test[@]}"
  run cargo build --release --locked --features "$features" --bin remote_wake
  run python3 scripts/remote_wake_locked.py target/release/remote_wake
  tests 23 env CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true "${test[@]}"
}

# These two tests are in the piece harness too, but on x86-64 a store in place of a swap can stay green there. Under Miri it
# lost a wake with each of 64 seeds, in either place. The other tests of src/tpc.rs are left out: one starts 20,000 threads.
piece_tpc_miri() {
  local flags=-Zmiri-disable-isolation test
  nightly
  test=(cargo "+$toolchain" miri test --locked --lib -- --exact
    tpc::tests::the_main_future_sees_what_a_second_wake_brought tpc::tests::a_spawned_task_sees_what_a_second_wake_brought)
  tests 2 env MIRIFLAGS="$flags" "${test[@]}" # seed 0
  run env MIRIFLAGS="$flags -Zmiri-many-seeds=1..3 -Zmiri-many-seeds-keep-going" "${test[@]}"
}

piece_live() {
  local target feature
  while read -r target feature; do
    if present "tests/$target.rs"; then
      tests 1 cargo test --release --locked --features "$feature" --test "$target" -- --ignored --test-threads 1
    fi
  done <<<$'rt2_live rt2-hyper\nrt2_feeds_live rt2-full'
}

piece_lint() {
  local f path
  run cargo clippy --release --all-targets --locked -- -D warnings
  for f in rt2 mini-knob,rt2; do run cargo clippy --release --all-targets --locked --features "$f" -- -D warnings; done
  while read -r _ _ path _; do
    case "$path" in feature:rt2|feature:mini-knob) continue ;; esac # above
    if present "$path"; then run cargo clippy --release --all-targets --locked --features "${path#feature:}" -- -D warnings; fi
  done < <(rows lint)
}

timing_list() { sed -E 's/#.*//' scripts/ci/timing-tests.txt | awk 'NF'; } # <target> <test>

piece_harness() {
  local skips=() _t name err
  while read -r _t name; do skips+=(--skip "$name"); done < <(timing_list)
  full_history
  need_tools python3 git
  if [ -z "$show" ] && ! err="$(python3 -c '
import ctypes, os
libc = ctypes.CDLL(None, use_errno=True)
if libc.syscall(425, 1, ctypes.create_string_buffer(120)) < 0:  # io_uring_setup, struct io_uring_params
    raise SystemExit(print(os.strerror(ctypes.get_errno())) or 1)')"; then
    die "this host has no io_uring ($err)"
  fi
  # not `tests`: without the feature the test files of rt2 are empty targets, so "running 0 tests" is right here.
  # 445 on 2026-12-26, all that pass: fewer means that a part of the suite no longer runs. Raise it as the suite grows.
  suite 445 cargo test --release --locked --no-fail-fast -- "${skips[@]}"
}

piece_timing() {
  local target name names
  while read -r target; do
    names=()
    while read -r name; do names+=("$name"); done < <(timing_list | awk -v t="$target" '$1 == t {print $2}')
    tests "${#names[@]}" cargo test --release --locked --test "$target" -- --test-threads 1 --exact "${names[@]}"
  done < <(timing_list | awk '!seen[$1]++ {print $1}')
}

# Python with requirements-dev.txt in a virtual environment, first on the PATH: shell tests call `python3 -m pytest` too.
python_env() {
  run python3 -m venv "$tmp/venv"
  [ "$rc" -eq 0 ] || die "python3 cannot make a virtual environment (Debian and Ubuntu: the package python3-venv)"
  run "$tmp/venv/bin/python" -m pip install -q --disable-pip-version-check -r requirements-dev.txt
  [ "$rc" -eq 0 ] || exit 1
  echo "$tmp/venv/bin is first on the PATH from here"
  [ -z "$show" ] || return 0
  export PATH="$tmp/venv/bin:$PATH"
  python3 -m pytest --version > /dev/null 2>&1 || die "python3 has no pytest, though requirements-dev.txt is installed"
}

piece_python() {
  full_history
  need_tools python3 git
  python_env
  keep_results
  # Most of the time is permutations in the scorers, in one thread each: one process per core. A file stays mostly in one
  # process (worksteal), because test_tput_verdict.py keeps finished permutations in memory for its next test.
  # The test left out measures time, against a limit of 0.8 s, so it runs after the others, alone.
  local timed=tests/py/publish_results_test.py::LinearTime::test_a_long_line_takes_well_under_a_second
  run python3 -m pytest -q -n auto --dist worksteal --deselect "$timed" tests
  run python3 -m pytest -q "$timed"
  results_unchanged
}

# The same files as run_shell_tests in scripts/local-checks.sh, by the same glob.
piece_shell() {
  local f
  full_history
  need_tools cargo python3 git taskset
  [ -n "$show" ] || git rev-parse -q --verify origin/main > /dev/null || die "origin/main is missing: git fetch origin main:refs/remotes/origin/main"
  # Before pip: it asks `rustc --version` and stops that after half a second. On a fresh host this call installs the
  # toolchain of rust-toolchain.toml, and stopping it leaves half of one, which rustup cannot always repair.
  run cargo --version
  [ "$rc" -eq 0 ] || exit 1
  python_env
  keep_results
  for f in tests/sh/*.sh tests/round2_*_test.sh; do run bash "$f"; done
  results_unchanged
}

piece_secrets() {
  local arch want url
  full_history
  case "$(uname -s) $(uname -m)" in
    "Linux x86_64") arch=x64 want=$GITLEAKS_SHA_x64 ;;
    "Linux aarch64" | "Linux arm64") arch=arm64 want=$GITLEAKS_SHA_arm64 ;;
    *) [ -n "$show" ] || die "no pinned gitleaks for $(uname -s) $(uname -m)"; arch="<arch>" want="" ;;
  esac
  url="https://github.com/gitleaks/gitleaks/releases/download/v$GITLEAKS/gitleaks_${GITLEAKS}_linux_$arch.tar.gz"
  run curl -fsSL --retry 3 -o "$tmp/gitleaks.tar.gz" "$url"
  [ "$rc" -eq 0 ] || exit 1
  if [ -z "$show" ]; then
    local got
    got="$( (sha256sum "$tmp/gitleaks.tar.gz" 2>/dev/null || shasum -a 256 "$tmp/gitleaks.tar.gz") | awk '{print $1}')"
    [ "$got" = "$want" ] || die "wrong checksum for $url: $got, wanted $want"
  fi
  run tar -xzf "$tmp/gitleaks.tar.gz" -C "$tmp" gitleaks
  [ "$rc" -eq 0 ] || exit 1
  run "$tmp/gitleaks" detect --source . --config .gitleaks.toml --redact --no-banner
  run python3 scripts/check_no_addresses.py
}

case "$how" in
  test)
    # all plain runs first, so that cargo builds each variant once
    for on in false true; do
      cargo_piece env CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=$on CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=$on cargo test --release --locked --features "$features"
      again=1
    done ;;
  miri)
    nightly
    miriflags=-Zmiri-disable-isolation
    cargo_piece env MIRIFLAGS="$miriflags" cargo "+$toolchain" miri test --locked --no-fail-fast --features "$features"
    # A missing fence in the channel shows only in some thread orders, and Miri takes another one per seed; above it was seed 0.
    # The seeds run side by side and write into each other's lines, so nothing is counted here: a seed that fails fails the command.
    [ "$piece" != d-miri ] || run env MIRIFLAGS="$miriflags -Zmiri-many-seeds=1..8 -Zmiri-many-seeds-keep-going" cargo "+$toolchain" miri test --locked --features "$features" --test rt2_program
    # wake_tests found a wrong `take` with 23 of 64 seeds. Seed 0 above and these fifteen all miss it with chance (41/64)^16, below 0.1%.
    [ "$piece" != a-miri ] || run env MIRIFLAGS="$miriflags -Zmiri-many-seeds=1..16 -Zmiri-many-seeds-keep-going" cargo "+$toolchain" miri test --locked --features "$features" --lib -- rt2::wake_tests ;;
  asan)
    nightly
    host="<host>"
    # Tests keep sockets on purpose (leaks). The second option moves locals off the real stack, whose depth rt2 measures: docs/rt2.md.
    [ -n "$show" ] || host="$(rustc -vV | sed -n 's/^host: //p')"
    cargo_piece env RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=0:detect_stack_use_after_return=0 cargo "+$toolchain" test --locked --target "$host" --no-fail-fast --features "$features" ;;
  own) "piece_${piece//-/_}" ;;
esac
[ "$commands" -gt 0 ] || failed "its files are here and no command came of them"
[ -n "$show" ] || [ "$rc" -ne 0 ] || echo "piece $piece: passed"
exit "$rc"

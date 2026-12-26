#!/usr/bin/env bash
# Amendment A24, the stage main: builds two commits of rt2 on one host. Called by round2_user_data.sh from the root of the checkout, with
# TRIALS_FILE and BINARIES set. The two commits stand here and are taken from nowhere else; round2_launch.sh reads them from these lines.
# Both are built in the same folder, so that no path in the binaries differs, and each into its own target folder, so that nothing is reused.
# Writes target/release-before and target/release-after, and one line for each, path|commit|sha256, to $BINARIES.
set -euo pipefail
# Amendment A27 is the second run of that round, for a newer version. The same two commits are in scripts/rt2_before_after.py and in the table of A27.
# 40 zeros in the place of `after` stand for a commit that is not on main yet; round2_launch.sh does not launch then.
before=8c8cde509d3de4ac7f505274a06b114e4f01c8b9
after=651e47476fb3d801a3ea7bbe63f6edbe854849d1
: "${TRIALS_FILE:?} ${BINARIES:?}"
bin() { echo "target/release-$1/async-runtime-latency"; }

# Before any build: a trial named before-* or after-* runs the binary of that version, there is no other trial, and both versions are there.
awk -F'|' -v b="$(bin before)" -v a="$(bin after)" '
  $0=="" || /^#/ {next}
  /^before-/ && $2==b {nb++; next}
  /^after-/ && $2==a {na++; next}
  {print FILENAME ": this trial does not run the binary of its version: " $1 ": " $2; bad=1}
  END {if (!nb || !na) {print "the trials file does not hold both versions"; bad=1}; exit bad*64}' "$TRIALS_FILE" >&2

root=$PWD; pair=../b-pair
git worktree add --detach "$pair" "$before"
for v in before after; do
  commit=${!v}
  git -C "$pair" checkout --quiet --detach "$commit"
  head=$(git -C "$pair" rev-parse HEAD)
  [ "$head" = "$commit" ] || { echo "$pair is not at $commit ($v) but at $head" >&2; exit 65; }
  changed=$(git -C "$pair" status --porcelain)
  [ -z "$changed" ] || { echo "$pair has changes on top of $commit ($v): $changed" >&2; exit 65; }
  (cd "$pair"; cargo build --release --locked --features mini-knob,rt2 --target-dir "$root/target/build-$v")
  mkdir -p "target/release-$v"
  cp "target/build-$v/release/async-runtime-latency" "$(bin "$v")"
done
sb=$(sha256sum "$(bin before)" | cut -d' ' -f1)
sa=$(sha256sum "$(bin after)" | cut -d' ' -f1)
[ "$sb" != "$sa" ] || { echo "$before and $after gave the same binary, $sb" >&2; exit 65; }
mkdir -p "$(dirname "$BINARIES")"
printf '%s|%s|%s\n' "$(bin before)" "$before" "$sb" "$(bin after)" "$after" "$sa" > "$BINARIES"

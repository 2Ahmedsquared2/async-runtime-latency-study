#!/usr/bin/env bash
# The six builds of the paid latency run P1 (docs/p1-registration.md) on one host. Called by round2_user_data.sh from the root of the checkout, which is at the
# launch commit, with TRIALS_FILE and BINARIES set. `p1_build.sh list` prints the five other commits, name|commit; they stand here and nowhere else.
# The launch commit goes to target/release, each other one to target/release-<name>, and only the programs that a trial names. Writes one line for each,
# path|commit|sha256, to $BINARIES. Exit 64: the trials file and the commits do not fit. Exit 65: another commit, a changed checkout or two equal programs.
# All are built in the same folder and into the same target folder, so that no path in them differs. That one is removed after each build: nothing is
# reused, and the disk holds one build and not six.
set -euo pipefail
commits="rt2-pre223|86efb2c1e390fd0f4b2c88b0e65facf972c955c3
rt2-at223|3cec74fa4bea30217f937740be36058c3c8aadd3
rt2-at225|bbf8e38513bbd2b19c3ca84728dbfe9072e07498
rt2-pre229|12ad8bf8b06148fb96fec89373b7c9d548c5c4e6
rt2-at229|24403d169ce5a6cf3878a493ee097e711561360f"
[ "${1:-}" != list ] || { echo "$commits"; exit 0; }
: "${TRIALS_FILE:?} ${BINARIES:?}"

# Before any build: each trial runs a program of one of the six builds, and each build has a trial.
programs=$(awk -F'|' '$0!="" && !/^#/ {print $2}' "$TRIALS_FILE" | sort -u)
dirs="target/release $(sed 's#^\([^|]*\)|.*#target/release-\1#' <<< "$commits" | tr '\n' ' ')"
for p in $programs; do
  [[ " $dirs" == *" ${p%/*} "* && ${p##*/} =~ ^(async-runtime-latency|order_burst)$ ]] || { echo "$TRIALS_FILE: no build makes $p" >&2; exit 64; }
done
for d in $dirs; do
  [[ $'\n'"$programs"$'\n' == *$'\n'"$d/async-runtime-latency"$'\n'* ]] || { echo "$TRIALS_FILE: no trial runs $d/async-runtime-latency" >&2; exit 64; }
done

root=$PWD; at=../b-builds; out=$root/target/build
launch=$(git rev-parse HEAD)
git worktree add --detach "$at" "$launch"
made=""
while IFS='|' read -r name commit <&3; do
  git -C "$at" checkout --quiet --detach "$commit"
  head=$(git -C "$at" rev-parse HEAD)
  [ "$head" = "$commit" ] || { echo "$at is not at $commit ($name) but at $head" >&2; exit 65; }
  changed=$(git -C "$at" status --porcelain)
  [ -z "$changed" ] || { echo "$at has changes on top of $commit ($name): $changed" >&2; exit 65; }
  (cd "$at"; cargo build --release --locked --features mini-knob,rt2 --target-dir "$out")
  dir=target/release${name:+-$name}; mkdir -p "$dir"
  for p in $programs; do
    [ "${p%/*}" = "$dir" ] || continue
    cp "$out/release/${p##*/}" "$p"
    sum=$(sha256sum "$p" | cut -d' ' -f1)
    same=$(awk -F'|' -v s="$sum" '$3==s {print $1}' <<< "$made")
    [ -z "$same" ] || { echo "$same and $p are the same ${p##*/}, $sum" >&2; exit 65; }
    made+="$p|$commit|$sum"$'\n'
  done
  rm -rf "$out"
done 3<<< "|$launch"$'\n'"$commits"
mkdir -p "$(dirname "$BINARIES")"
printf %s "$made" > "$BINARIES"

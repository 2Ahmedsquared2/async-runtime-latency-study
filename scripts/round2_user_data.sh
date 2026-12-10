#!/bin/bash
# Round-2 instance bootstrap. Launcher prepends: RUN_ID RUNS GIT_SHA RESULTS_BUCKET MAX_RUN_MIN RUST_VERSION.
# Two phases: phase 1 (unpinned) -> set isolcpus, reboot -> phase 2 (pinned) -> upload -> shutdown.
set -ux
MARK=/var/lib/round2.phase1.done
upload() { tar czf /tmp/results.tgz -C /opt/b results/round2 2>/dev/null; aws s3 cp /tmp/results.tgz "s3://$RESULTS_BUCKET/$RUN_ID/results.tgz"; }
finish() { upload; shutdown -h now; }
trap finish EXIT
[ -f "$MARK" ] || shutdown -h +${MAX_RUN_MIN:-600}
source /root/.cargo/env 2>/dev/null || true
if [ ! -f "$MARK" ]; then
  dnf install -y git gcc python3 util-linux grubby
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain "${RUST_VERSION:-stable}"
  source /root/.cargo/env
  git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b && cd /opt/b && git checkout "$GIT_SHA"
  cargo build --release --locked
  cargo build --release --locked --features mimalloc --target-dir target/mm-build && mkdir -p target/release-mimalloc && cp target/mm-build/release/async-runtime-latency target/release-mimalloc/
  mkdir -p results/round2; { echo "sha=$GIT_SHA"; rustc -V; uname -r; } > results/round2/env.txt
  TRIALS=configs/round2/trials LABEL=aws-unpinned VERSION=round2 REPS=${RUNS:-10} scripts/knob_sweep.sh
  grubby --update-kernel=ALL --args="isolcpus=2-5"
  touch "$MARK"; trap - EXIT; upload; reboot; exit 0
fi
cd /opt/b
scripts/round2_host_tune.sh || echo "host tune failed; pinned pass skipped" >&2
scripts/round2_host_tune.sh >/dev/null 2>&1 && PIN_CPUS=2-5 TRIALS=configs/round2/trials LABEL=aws-pinned VERSION=round2 REPS=${RUNS:-10} scripts/knob_sweep.sh

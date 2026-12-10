#!/bin/bash
# Round-2 instance bootstrap. Hard stop after MAX_RUN_MIN as a second line of defence.
set -eux
shutdown -h +${MAX_RUN_MIN:-600}
dnf install -y git gcc python3 util-linux
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source /root/.cargo/env
git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b && cd /opt/b
cargo build --release --locked
cargo build --release --locked --features mimalloc --target-dir target/mm-build && mkdir -p target/release-mimalloc && cp target/mm-build/release/async-runtime-latency target/release-mimalloc/
# unpinned host: all runtimes, n>=10 per cell
TRIALS=configs/round2/trials LABEL=aws-unpinned VERSION=round2 REPS=${RUNS:-10} scripts/knob_sweep.sh
# pinned host: isolcpus + performance governor + C-states off, then the same trials under taskset
scripts/round2_host_tune.sh
TRIALS=configs/round2/trials LABEL=aws-pinned VERSION=round2 REPS=${RUNS:-10} scripts/knob_sweep.sh
tar czf /tmp/results.tgz results/round2
shutdown -h +120

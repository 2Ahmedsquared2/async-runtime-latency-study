#!/bin/bash
# Instance bootstrap: install toolchain, build, run, then self-shutdown (instance terminates on shutdown).
set -eux
dnf install -y git gcc python3 util-linux
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
source /root/.cargo/env
git clone https://github.com/2Ahmedsquared2/async-runtime-latency-study /opt/b && cd /opt/b
cargo build --release --locked
HOST_LABEL=$(curl -s -H "X-aws-ec2-metadata-token: $(curl -s -X PUT http://169.254.169.254/latest/api/token -H 'X-aws-ec2-metadata-token-ttl-seconds: 60')" http://169.254.169.254/latest/meta-data/instance-type) scripts/run_matrix.sh
HOST_LABEL=$(ls data) PIN="taskset -c 2-5" scripts/run_matrix.sh
tar czf /tmp/results.tgz data
shutdown -h +120

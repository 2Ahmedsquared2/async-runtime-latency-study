#!/usr/bin/env bash
# Copy a collected run to a checkout of a results branch as one local commit, or refuse when a file holds a private value.
# It sends nothing anywhere. Usage (docs/publishing-results.md):
#   scripts/publish_results.sh RUN CHECKOUT --state .round2/<run id>.state --private-values FILE [--incomplete | --leave-out-repeated-phases]
set -euo pipefail
exec python3 "$(dirname "$0")/publish_results.py" "$@"

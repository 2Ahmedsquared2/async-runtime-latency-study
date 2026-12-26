#!/usr/bin/env bash
# ids: the tests that pytest collects on main and on this commit, compared by name.
# as-is-N, reverse, shuffle-N: the piece python, with one line per test, in the order of the repo or in another one.
set -euo pipefail
cd "$(dirname "$0")/../.."
mode=$1 main=362e0752
if [ "$mode" = ids ]; then
  python3 -m venv /tmp/v; /tmp/v/bin/pip install -q -r requirements-dev.txt; /tmp/v/bin/pip list | grep -iE 'pytest|execnet|pluggy'
  git worktree add -q --detach /tmp/main "$main"
  (cd /tmp/main && /tmp/v/bin/python -m pytest --collect-only -q tests) | grep '::' | sort > /tmp/ids-main
  /tmp/v/bin/python -m pytest --collect-only -q tests | grep '::' | sort > /tmp/ids-head
  wc -l /tmp/ids-main /tmp/ids-head; sha256sum /tmp/ids-main /tmp/ids-head
  diff /tmp/ids-main /tmp/ids-head && echo "IDS same list"
  sed 's/^/ID /' /tmp/ids-head
  exit 0
fi
mkdir -p /tmp/plug
cat > /tmp/plug/diag_order.py <<'P'
import os, random
def pytest_collection_modifyitems(items):
    mode = os.environ["DIAG_ORDER"]
    if mode == "reverse": items.reverse()
    elif mode.startswith("shuffle"): random.Random(mode).shuffle(items)
P
case $mode in
  as-is*) export PYTEST_ADDOPTS="-vv" ;;
  *) export DIAG_ORDER=$mode PYTHONPATH=/tmp/plug PYTEST_ADDOPTS="-vv -p diag_order" ;;
esac
nproc
rc=0; bash scripts/ci/piece.sh python || rc=$?
echo "TREE after the tests: $(git status --short --untracked-files=all | tr '\n' ' ')"
exit $rc

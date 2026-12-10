# smoke1: SMOKE SET, NOT THE FINAL DATASET

Smoke-run results from the AWS c7i stress run (pinned and unpinned, 240 JSON result files each plus `index.csv`).
Index commit column: was `unknown`, replaced with the PR #24 head commit a07b879517c9f557010d2f6386fefe34fdd9117f.
`index.csv` columns include runtime, settings, p50/p99/p999 (ns), host, commit, file (paths are relative to the repo root, under `results/smoke1/{pinned,unpinned}/`).

## Gaps and caveats
- c7i has no `/sys/devices/system/cpu/cpu0/cpufreq`, so the CPU frequency governor is not available/controllable.
- tokio-mimalloc and smol-mimalloc: not run (binary not built).
- compio: not run (no adapter in the repo).
- glommio and monoio: pending.
- baseline: pending.

Note: `*.err` files are the per-run stderr captures; runs without a `.json` (e.g. tokio-mimalloc, smol-mimalloc) have only `.err` files and produced no result.

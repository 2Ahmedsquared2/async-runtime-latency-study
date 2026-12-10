# Pre-registered hypotheses (draft; family size and delta await Ahmed)

Margin: delta = 10% (ratio threshold 1 - delta = 0.90). Test: exact Mann-Whitney / Hodges-Lehmann on log p99 (PR #18), Holm across the confirmatory family, alpha = 0.05.
Design: randomised complete blocks (scripts/run_matrix.sh); each run records binary sha256 and sample count in runs.csv; interval claims need >= 100 samples above p99 per run.

## Confirmatory (10-12; placeholder list until Ahmed confirms)
- C1-C12: [PLACEHOLDER] ours vs tokio-mt / tokio-ct / smol p99 on wake, spawn, timer100us, timer1ms.

## Exploratory
Everything else (echo, fanout64, uneven, HL replay, tuned tiers, pinned vs unpinned). Reported with intervals, never counted as confirmations.

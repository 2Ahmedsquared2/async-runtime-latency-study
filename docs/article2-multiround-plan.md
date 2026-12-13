# Article 2: multi-round tuning plan (all numbers are PLACEHOLDERs until measured)

Baseline: the current fair 30-run, 4-host round. No extra rounds launch until it finishes.
Rate assumption: ~$1.43/h for 4 c7i.2xlarge hosts (PLACEHOLDER). Budget $15, hard max $30 for rounds 1-4 combined.

## Round 1: screening
- Per runtime, pick ~15 knobs from docs, papers and known tuning. Change one at a time vs baseline.
- Runs: 15 knobs x N runtimes x 10 reps (PLACEHOLDER; the baseline's 30 runs give the noise estimate).
- Stats: Welch t / Mann-Whitney vs baseline, Holm correction, effect size (Cliff's delta / % change); a knob is a "winner" only if the effect is beyond baseline run-to-run noise (e.g. > 2x its CV, PLACEHOLDER).
- Cost: ~$PLACEHOLDER (target <= $6). Time: ~PLACEHOLDER h.

## Rounds 2-4: combine winners
- R2: all winners together per runtime. R3: drop knobs that interact badly (leave-one-out). R4 only if R2/R3 are valid (no errors, stable variance, no regressions); else stop at R3.
- Runs: 30 per config per round (PLACEHOLDER). Stats: same tests vs baseline and vs prior round; bootstrap CIs.
- Cost: ~$PLACEHOLDER each (target R2 $3, R3 $2, R4 $2). Time: ~PLACEHOLDER h each.

## Comparison
- One optimized config per runtime, head-to-head, 30 runs each (PLACEHOLDER). Pairwise tests with Holm correction, pick the best. Cost ~$PLACEHOLDER (<= $2).

## Final phase: custom runtime/config
- Build one designed to beat all; validate with the same 30-run protocol. Cost/time PLACEHOLDER, only with Ahmed's sign-off if it would push total past $15 (never past $30).

Gate: stop and ask before any round whose forecast pushes cumulative spend past $15.

## Cost and time forecast (forecasts, not results)
Assumptions (all PLACEHOLDER): 3 runtimes; 4 hosts at ~$1.43/h total; one run takes 3 to 6 min on one host. Runs spread evenly over 4 hosts.

| Phase | Runs | Hours (low-high) | Cost (low-high) | Cumulative |
|---|---|---|---|---|
| R1 screening (15 knobs x 3 runtimes x 10 reps) | 450 | 5.6-11.3 | $8-16 | $8-16 |
| R2 combine winners (3 x 30) | 90 | 1.1-2.3 | $1.6-3.3 | $9.6-19.3 |
| R3 leave-one-out (3 x 30) | 90 | 1.1-2.3 | $1.6-3.3 | $11.2-22.6 |
| R4 (only if valid) (3 x 30) | 90 | 1.1-2.3 | $1.6-3.3 | $12.8-25.9 |
| Comparison (3 x 30) | 90 | 1.1-2.3 | $1.6-3.3 | $14.4-29.2 |
| Custom runtime validation (1 x 30) | 30 | 0.4-0.8 | $0.5-1.1 | $14.9-30.3 |

Total forecast: about 840 runs, 10-21 h, $15-30 on top of the baseline round.
Under $15 (low case): everything, but with almost no margin at the end. High case: R1 alone passes $15, and the total reaches the $30 hard max. The gate applies: re-forecast from the measured per-run time after the baseline, and ask before any round that would pass $15.

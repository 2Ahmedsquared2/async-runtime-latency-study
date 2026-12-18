# Decisions: finetune_trials.py make-round4

- Made by scripts/finetune_trials.py make-round4. The rules are those of docs/feedback-rounds.md.
- round 1 trials: sha256 704e4a856716ffa799e745a1bc65fc0c83eed8f1f0db33a65fd838ca87a850fe
- round 2 trials: sha256 88169736663ea0745bc55d7885ad5b02064728288c2d86e241a7fc8dc26847aa
- round 3 trials: sha256 048c982431c6c2b68c4aa6a1b453bea51d67352ad87374f58d1c625e2a6e62e3
- round 3 host-0 phase1 index.csv: sha256 d3234bac20604e0bc473225a78f772a8f40b99c2e7285ccec18ee9c13f7eb034
- round 3 host-0 phase1 status.txt: sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
- round 3 host-0 phase2 index.csv: sha256 54ccf08a3a8d2dbd6f000d839bef987f8a857376bec7385862255c2cdb2c3375
- round 3 host-0 phase2 status.txt: sha256 21f18ff0583244b3363689ac3760801c4c5299b131022d9b627e7f3f8051bd17
- round 3 host-1 phase1 index.csv: sha256 fd2f6647090729aa5cc9d214cea92140d40fb750f9b03d8fb239e28842d16f00
- round 3 host-1 phase1 status.txt: sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
- round 3 host-1 phase2 index.csv: sha256 dfc0cf900327826b212cfd617a172965d82a6a3af3c46adce83c9a7fa1deaf4c
- round 3 host-1 phase2 status.txt: sha256 21f18ff0583244b3363689ac3760801c4c5299b131022d9b627e7f3f8051bd17
- compio: 2 new values around best (event_interval 91, event_interval 512); widened (A2 to A4): pin_core 3; best so far compio-all
- monoio: 0 new values around best; widened (A2 to A4): defer_taskrun true, pin_core 3; best so far monoio-all
- smol: smol-all: no new value is left and the middle setup has been measured, so smol stops and keeps smol-all
- tokio: defaults: the defaults are best, so tokio stops and keeps its defaults

## compio

| setup | score | note |
|---|---|---|
| compio-base | 1.000 | defaults |
| compio-all | 0.501 | best |

## monoio

| setup | score | note |
|---|---|---|
| monoio-base | 1.000 | defaults |
| monoio-all | 0.607 | best |

## smol

| setup | score | note |
|---|---|---|
| smol-base | 1.000 | defaults |
| smol-all | 0.855 | best |

## tokio

| setup | score | note |
|---|---|---|
| tokio-base | 1.000 | defaults |
| tokio-all | 0.409 | cannot be picked: WORSE than the defaults on both hosts in wake aws-pinned |


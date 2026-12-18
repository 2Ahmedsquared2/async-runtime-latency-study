# Decisions: finetune_trials.py make-round5

- Made by scripts/finetune_trials.py make-round5. The rules are those of docs/feedback-rounds.md.
- round 1 trials: sha256 704e4a856716ffa799e745a1bc65fc0c83eed8f1f0db33a65fd838ca87a850fe
- round 2 trials: sha256 88169736663ea0745bc55d7885ad5b02064728288c2d86e241a7fc8dc26847aa
- round 3 trials: sha256 048c982431c6c2b68c4aa6a1b453bea51d67352ad87374f58d1c625e2a6e62e3
- round 4 trials: sha256 d86df91d8a505defb8556607ba00b69dadec6848d1a4ad73e409dc574fed422a
- round 4 host-0 phase1 index.csv: sha256 0440b34b4280b7296f9bf67d2e652ce7aac9f80038668b4e1bf1859a9f3b21f1
- round 4 host-0 phase1 status.txt: sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
- round 4 host-0 phase2 index.csv: sha256 ba357d3469200fc68e84b08fdebb424c02f0d3486dc25242b0805dd82aea7eb0
- round 4 host-0 phase2 status.txt: sha256 21f18ff0583244b3363689ac3760801c4c5299b131022d9b627e7f3f8051bd17
- round 4 host-1 phase1 index.csv: sha256 a98718e4fb8a4829f72974dd81b33bfe377e2fe60771fc6d938aaeb32c19ec09
- round 4 host-1 phase1 status.txt: sha256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
- round 4 host-1 phase2 index.csv: sha256 4c6c4dc5f6e352c9459fff142e94697c996f11c042a0a6e7e7e277d9a54b3a4c
- round 4 host-1 phase2 status.txt: sha256 21f18ff0583244b3363689ac3760801c4c5299b131022d9b627e7f3f8051bd17
- compio: 2 new values around best (event_interval 153, event_interval 362); best so far compio-best-pin-core-3
- monoio: monoio-best-pin-core-3: no new value is left and the middle setup has been measured, so monoio stops and keeps monoio-best-pin-core-3

## compio

| setup | score | note |
|---|---|---|
| compio-base | 1.000 | defaults |
| compio-best | 0.496 |  |
| compio-best-event-interval-512 | 0.500 |  |
| compio-best-event-interval-91 | 1.006 |  |
| compio-best-pin-core-3 | 0.492 | best |

## monoio

| setup | score | note |
|---|---|---|
| monoio-base | 1.000 | defaults |
| monoio-best | 0.664 |  |
| monoio-best-defer-taskrun | 0.636 | side trial, never kept |
| monoio-best-pin-core-3 | 0.631 | best |


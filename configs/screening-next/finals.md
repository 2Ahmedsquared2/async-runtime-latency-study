# The final setup of each runtime, looked up first by finetune_trials.py make-comparison. One line per runtime, each written by
# finetune_trials.py write-final from the scored last round of that runtime (report and trials file named by their sha256); never typed by hand.
# A runtime without a line here falls back to the decisions files of rounds 3 to 5.
- glommio: glommio-pin3-spin7: score 0.867, the worst host of the geometric mean of the p99 ratios to glommio-base; ratios: rounded; run art2-rnext-1797644667-51565; report sha256 6be331786f0b43287dda3d315a1ad8436710961c9d2f7e4a7b3a1e7e4f8ad4ba; trials sha256 753fc8a2100be289c41568a0cb483e4f62759da119ed9988772cf0c19ffb6110; so glommio stops and keeps glommio-pin3-spin7
- uring: raw io_uring is the untuned floor (A7, Ahmed 2026-12-18), so uring stops and keeps its defaults

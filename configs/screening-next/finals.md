# The final setup of each runtime, looked up first by finetune_trials.py make-comparison. One line per runtime, each written by
# finetune_trials.py write-final from the scored last round of that runtime (report and trials file named by their sha256); never typed by hand.
# A runtime without a line here falls back to the decisions files of rounds 3 to 5.
- uring: raw io_uring is the untuned floor (A7, Ahmed 2026-12-18), so uring stops and keeps its defaults

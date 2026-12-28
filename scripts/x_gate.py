"""Scratch: plant one fault in the source, by exact replacement. usage: x_gate.py <fault>"""
import sys

NOTIFIER = "e2.notify(1); cpus.count(); }"
FAULTS = {
    # the wait is missing in one timerfd body
    "monoio-timerfd-no-wait": ("src/adapters.rs", "timerfd_sleep(&f, d).await?; planted_wait(); crate::w2", "timerfd_sleep(&f, d).await?; crate::w2"),
    # the wait comes after the clock read
    "macro-wake-after-clock": ("src/main.rs", "l.await; wl_lib::planted_wait(); let now = base.elapsed().as_nanos() as u64;",
                               "l.await; let now = base.elapsed().as_nanos() as u64; wl_lib::planted_wait();"),
    # the wait is planted twice in one body
    "floor-timer-twice": ("src/floor.rs", "    planted_wait();\n    timer_late_ns", "    planted_wait();\n    planted_wait();\n    timer_late_ns"),
    # one notifier does not count
    "busypoll-no-count": ("src/adapters.rs", "f2.store(1, Release); cpus.count(); }", "f2.store(1, Release); }"),
    # one notifier counts double
    "macro-count-twice": ("src/main.rs", "ev2.notify(1); cpus.count(); }", "ev2.notify(1); cpus.count(); cpus.count(); }"),
    # one notifier does not hand its counts over
    "adapters-no-keep": ("src/adapters.rs", NOTIFIER + "\n            cpus.keep();", NOTIFIER + "\n            let _ = &cpus;"),
    # the throughput harness takes the variable without a word
    "tput-not-refused": ("src/main.rs", "        wl_lib::plant_from_env(&a[2]).unwrap_or_else(|e| { eprintln!(\"{e}\"); std::process::exit(2) });\n", ""),
    # a plus sign passes
    "plus-sign": ("src/workloads.rs", ".filter(|s| s.bytes().all(|b| b.is_ascii_digit()))", ""),
    # the count lies inside the timed span: between the stamp and the notify
    "count-in-the-span": ("src/main.rs", "ev2.notify(1); cpus.count(); }", "cpus.count(); ev2.notify(1); }"),
    # the test does not hold its turn
    "no-turn": ("tests/measured_thread.rs", "let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);",
                "drop(TURN.lock().unwrap_or_else(PoisonError::into_inner)); let turn = Box::leak(Box::new(Mutex::new(()))).lock().unwrap();"),
    # the piece forgets the file
    "no-row": ("scripts/ci/piece.sh", "h       need  tests/measured_thread.rs\n", ""),
}
path, old, new = FAULTS[sys.argv[1]]
with open(path) as f:
    text = f.read()
assert text.count(old) == 1, (sys.argv[1], text.count(old))
with open(path, "w") as f:
    f.write(text.replace(old, new))
print("planted", sys.argv[1], "in", path)

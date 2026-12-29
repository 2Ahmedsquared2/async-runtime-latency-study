//! What a flag has to carry from the threads that set it to the owner that takes it.

use super::ReadyFlag;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Two threads each write something and set the flag, at nearly the same time. The owner may find the flag set only once.
/// It then has to see what both wrote, because nothing will bring it back.
#[test]
fn one_take_sees_what_both_setters_wrote() {
    const ROUNDS: usize = if cfg!(miri) { 500 } else { 20_000 };
    let mut lost = 0;
    for _ in 0..ROUNDS {
        let (flag, written, done) = (ReadyFlag::new(), [const { AtomicBool::new(false) }; 2], AtomicUsize::new(0));
        let mut seen = [false; 2];
        let mut take = || {
            flag.take();
            for (seen, written) in seen.iter_mut().zip(&written) {
                *seen |= written.load(Ordering::Relaxed);
            }
        };
        std::thread::scope(|s| {
            for written in &written {
                let (flag, done) = (&flag, &done);
                s.spawn(move || {
                    written.store(true, Ordering::Relaxed); // only the flag orders it
                    flag.set();
                    done.fetch_add(1, Ordering::Relaxed); // orders nothing, so the owner learns nothing from it
                });
            }
            loop {
                let both = done.load(Ordering::Relaxed) == 2; // before the look at the flag
                if flag.load() {
                    take();
                } else if both {
                    break;
                }
                std::hint::spin_loop();
            }
        });
        // The threads have ended. A flag that is still up brings the owner round once more; one that is down never will.
        if flag.load() {
            take();
        }
        lost += usize::from(seen != [true; 2]);
    }
    assert_eq!(lost, 0, "of {ROUNDS} rounds, those in which the owner never saw what a thread wrote");
}

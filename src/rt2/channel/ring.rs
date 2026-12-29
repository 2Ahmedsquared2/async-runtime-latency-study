//! The bounded queue of the channel: any number of senders, one receiver at a time.

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::atomic::AtomicUsize;

/// On its own 128 bytes, so that the senders' end and the receiver's end share no cache line, nor two that are
/// fetched together.
#[repr(align(128))]
struct Own(AtomicUsize);

struct Slot<T> {
    stamp: AtomicUsize,
    value: UnsafeCell<MaybeUninit<T>>,
}

pub(super) struct Ring<T> {
    head: Own,
    tail: Own,
    one_lap: usize,
    buffer: Box<[Slot<T>]>,
}

// SAFETY: a value goes in on one thread and comes out on another, which `T: Send` allows, and no two threads touch the
// cell of a slot at the same time: a sender writes it after it alone has claimed the place and before it stores the
// stamp that says "filled", and the receiver reads it after it has loaded that stamp and before it stores the next one.
// Nobody gets a `&T`, so `T: Sync` is not needed.
unsafe impl<T: Send> Sync for Ring<T> {}
// SAFETY: the ring owns its values and nothing in it belongs to a thread.
unsafe impl<T: Send> Send for Ring<T> {}

// No code of a value runs inside `push` or `pop`, so a panic leaves no half-done change behind.
impl<T> UnwindSafe for Ring<T> {}
impl<T> RefUnwindSafe for Ring<T> {}

impl<T> Ring<T> {
    pub(super) fn new(_capacity: usize) -> Self {
        todo!()
    }

    /// From any thread. `Err` gives the value back: the ring is full.
    pub(super) fn push(&self, _value: T) -> Result<(), T> {
        todo!()
    }

    /// The oldest value, or `None` if there is none.
    ///
    /// # Safety
    /// One call at a time: each has to happen before the next one, also when they come from different threads.
    pub(super) unsafe fn pop(&self) -> Option<T> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::Ring;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn pop<T>(ring: &Ring<T>) -> Option<T> {
        // SAFETY: each test takes values on its own thread only.
        unsafe { ring.pop() }
    }

    #[test]
    fn every_capacity_is_exact_and_values_keep_their_order() {
        let laps = if cfg!(miri) { 20 } else { 1_000 };
        for capacity in [1, 2, 3, 5, 8] {
            let (ring, mut want, mut next) = (Ring::new(capacity), VecDeque::new(), 0_usize);
            assert_eq!(pop(&ring), None);
            // Fill it, then take a number of values that changes, so that it is full and empty at every place.
            for lap in 0..laps {
                while want.len() < capacity {
                    assert_eq!(ring.push(next), Ok(()), "capacity {capacity}: full with {} values", want.len());
                    want.push_back(next);
                    next += 1;
                }
                assert_eq!(ring.push(usize::MAX), Err(usize::MAX), "capacity {capacity}: takes one more, or keeps what it refuses");
                for _ in 0..=lap % capacity {
                    assert_eq!(pop(&ring), want.pop_front(), "capacity {capacity}, lap {lap}");
                }
            }
            while let Some(v) = want.pop_front() {
                assert_eq!(pop(&ring), Some(v));
            }
            assert_eq!(pop(&ring), None, "capacity {capacity}: a value that nobody sent");
        }
    }

    #[test]
    fn what_is_left_is_dropped_once() {
        struct Count<'a>(&'a AtomicUsize);
        impl Drop for Count<'_> {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        for capacity in [1, 2, 3, 5, 8] {
            for taken in 0..=2 * capacity {
                let drops: Vec<_> = (0..taken + capacity).map(|_| AtomicUsize::new(0)).collect();
                let count = || drops.iter().map(|d| d.load(Ordering::Relaxed)).collect::<Vec<_>>();
                let ring = Ring::new(capacity);
                let (first, rest) = drops.split_at(taken);
                for d in first {
                    assert!(ring.push(Count(d)).is_ok());
                    drop(pop(&ring));
                }
                for d in rest {
                    assert!(ring.push(Count(d)).is_ok());
                }
                assert_eq!(count().iter().sum::<usize>(), taken, "a value is dropped while it is in the ring");
                drop(ring);
                assert_eq!(count(), vec![1; taken + capacity], "capacity {capacity}, {taken} taken");
            }
        }
    }

    #[test]
    fn three_senders_lose_nothing_and_each_keeps_its_order() {
        const SENDERS: usize = 3;
        let each = if cfg!(miri) { 40 } else { 20_000 };
        for capacity in [1, 2, 3] {
            let ring = Ring::new(capacity);
            let mut next = [0_usize; SENDERS];
            std::thread::scope(|s| {
                for sender in 0..SENDERS {
                    let ring = &ring;
                    s.spawn(move || {
                        for i in 0..each {
                            // On the heap: a value read before it is there, or twice, is then an error of its own.
                            let mut value = Box::new((sender, i));
                            while let Err(back) = ring.push(value) {
                                assert_eq!(*back, (sender, i), "another value came back");
                                value = back;
                                std::thread::yield_now();
                            }
                        }
                    });
                }
                for _ in 0..SENDERS * each {
                    let (sender, i) = loop {
                        match pop(&ring) {
                            Some(v) => break *v,
                            None => std::thread::yield_now(),
                        }
                    };
                    // One lost, one twice or two in the wrong order: each shows here.
                    assert_eq!(i, next[sender], "capacity {capacity}, sender {sender}");
                    next[sender] += 1;
                }
            });
            assert_eq!(next, [each; SENDERS]);
            assert_eq!(pop(&ring), None);
        }
    }
}

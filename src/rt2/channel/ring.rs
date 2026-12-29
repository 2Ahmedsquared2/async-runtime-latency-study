//! The bounded queue of the channel: any number of senders, one receiver at a time.
//!
//! It is Dmitry Vyukov's bounded queue in the form that `crossbeam_queue::ArrayQueue` 0.3.14 gave it: the stamp of a slot
//! that holds lap and index, and the shape of `push`, are taken from there (Copyright (c) 2019 The Crossbeam Project
//! Developers, MIT OR Apache-2.0). With one receiver neither side needs a fence, and `pop` has no locked instruction.
//!
//! A place is a number: the index of a slot in its low bits, the lap above them. `tail` is the next place to claim, `head`
//! the next one to take. The stamp of a slot is the place it is free for, or that place plus one once it is filled. A lap
//! is longer than the buffer, so the two never look the same, and every capacity from one is exact.

use std::cell::UnsafeCell;
use std::hint::spin_loop;
use std::mem::MaybeUninit;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};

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
    /// Room for exactly `capacity` values, at least one.
    pub(super) fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "a ring without room");
        Ring {
            head: Own(AtomicUsize::new(0)),
            tail: Own(AtomicUsize::new(0)),
            one_lap: (capacity + 1).next_power_of_two(),
            buffer: (0..capacity)
                .map(|i| Slot { stamp: AtomicUsize::new(i), value: UnsafeCell::new(MaybeUninit::uninit()) })
                .collect(),
        }
    }

    fn slot(&self, place: usize) -> &Slot<T> {
        &self.buffer[place & (self.one_lap - 1)]
    }

    /// The place after `place`: the next index, or index 0 of the next lap.
    fn next(&self, place: usize) -> usize {
        if (place & (self.one_lap - 1)) + 1 < self.buffer.len() {
            place + 1
        } else {
            (place & !(self.one_lap - 1)).wrapping_add(self.one_lap)
        }
    }

    /// From any thread. `Err` gives the value back: the ring is full. A `pop` that has not returned yet may count as not
    /// done; one that happened before this call always counts.
    pub(super) fn push(&self, value: T) -> Result<(), T> {
        let mut tail = self.tail.0.load(Ordering::Relaxed);
        let mut looks = 0;
        loop {
            let slot = self.slot(tail);
            let stamp = slot.stamp.load(Ordering::Acquire);
            if stamp == tail {
                // SeqCst: one half of the handshake of the channel, see `Chan::notify`. The other half is in `pop`.
                match self.tail.0.compare_exchange_weak(tail, self.next(tail), Ordering::SeqCst, Ordering::Relaxed) {
                    Ok(_) => {
                        // SAFETY: the stamp said that the slot is free for this place, and only the sender that moves
                        // `tail` from it gets the place. The receiver reads the slot after the store below. The Acquire
                        // load of the stamp comes after the receiver's Release store, so its read of the last value is over.
                        unsafe { slot.value.get().write(MaybeUninit::new(value)) };
                        slot.stamp.store(tail + 1, Ordering::Release);
                        return Ok(());
                    }
                    Err(now) => {
                        tail = now;
                        spin_loop();
                    }
                }
            } else if stamp.wrapping_add(self.one_lap) == tail + 1 {
                // Filled a lap ago and not taken.
                return Err(value);
            } else {
                // Another sender has this place, or had it a lap ago and has not filled it yet.
                wait(&mut looks);
                tail = self.tail.0.load(Ordering::Relaxed);
            }
        }
    }

    /// The oldest value, or `None` if no sender has claimed a place. Waits for a sender that has claimed the next place
    /// and not filled it yet.
    ///
    /// # Safety
    /// One call at a time: each has to happen before the next one, also when they come from different threads.
    pub(super) unsafe fn pop(&self) -> Option<T> {
        let head = self.head.0.load(Ordering::Relaxed);
        let slot = self.slot(head);
        let mut looks = 0;
        loop {
            if slot.stamp.load(Ordering::Acquire) == head + 1 {
                // SAFETY: the stamp says that the slot is filled, and the Acquire load comes after the sender's write. No
                // other call takes the value, by the contract of this function, and no sender writes here before the
                // store below.
                let value = unsafe { slot.value.get().read().assume_init() };
                slot.stamp.store(head.wrapping_add(self.one_lap), Ordering::Release);
                self.head.0.store(self.next(head), Ordering::Relaxed);
                return Some(value);
            }
            // SeqCst: the other half of the handshake. A receiver that has said that it waits and does not see the claim
            // of a sender here is before that claim, and the sender then sees that it waits.
            if self.tail.0.load(Ordering::SeqCst) == head {
                return None;
            }
            wait(&mut looks);
        }
    }
}

impl<T> Drop for Ring<T> {
    fn drop(&mut self) {
        // SAFETY: `&mut self`, so there is no other call, and all earlier ones happened before.
        while unsafe { self.pop() }.is_some() {}
    }
}

/// Between two looks at a slot that another thread is about to fill. That takes a few instructions, unless the kernel has
/// stopped the thread: after 64 looks this one gives its time away.
fn wait(looks: &mut u32) {
    *looks = looks.saturating_add(1);
    if *looks < 64 {
        spin_loop();
    } else {
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::Ring;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// On the test's own thread.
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

//! Timers and `sleep` for `rt2`.
//!
//! Deadlines are `Instant` values (`CLOCK_MONOTONIC` on Linux). A TSC clock is not used: it would
//! change the harness. Deadlines sit in a binary heap; a cancelled timer leaves its heap entry
//! behind, which is skipped when it reaches the top and swept when such entries pile up.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

/// Names one armed timer. `seq` is never reused, so a stale key matches nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    index: u32,
    seq: u64,
}

struct Slot {
    /// 0 when the slot is free.
    seq: u64,
    waker: Option<Waker>,
}

/// Owner-only. No method runs user code: wakers go out as return values, for the caller to wake
/// or drop after its borrow of `Local` has ended.
pub(crate) struct Timers {
    slots: Vec<Slot>,
    free: Vec<u32>,
    heap: BinaryHeap<Reverse<(Instant, u64, u32)>>,
    next_seq: u64,
    live: usize,
}

fn at(index: u32) -> usize {
    usize::try_from(index).expect("timer index")
}

impl Timers {
    pub(crate) fn new() -> Self {
        Timers { slots: Vec::new(), free: Vec::new(), heap: BinaryHeap::new(), next_seq: 1, live: 0 }
    }

    /// The earliest live deadline. The top of the heap is always live: `prune` keeps it so.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.heap.peek().map(|Reverse((d, _, _))| *d)
    }

    fn is_live(&self, key: Key) -> bool {
        self.slots.get(at(key.index)).is_some_and(|s| s.seq == key.seq)
    }

    fn prune(&mut self) {
        while let Some(&Reverse((_, seq, index))) = self.heap.peek() {
            if self.is_live(Key { index, seq }) {
                break;
            }
            self.heap.pop();
        }
        if self.heap.len() > 64 && self.heap.len() > 4 * self.live {
            let slots = &self.slots;
            self.heap.retain(|&Reverse((_, seq, index))| slots[at(index)].seq == seq);
        }
    }

    fn release(&mut self, index: u32) -> Option<Waker> {
        let slot = &mut self.slots[at(index)];
        slot.seq = 0;
        self.free.push(index);
        self.live -= 1;
        slot.waker.take()
    }

    pub(crate) fn insert(&mut self, deadline: Instant, waker: Waker) -> Key {
        let seq = self.next_seq;
        self.next_seq += 1;
        let slot = Slot { seq, waker: Some(waker) };
        let index = if let Some(i) = self.free.pop() {
            // A free slot holds no waker, so this assignment drops no user code.
            debug_assert!(self.slots[at(i)].waker.is_none());
            self.slots[at(i)] = slot;
            i
        } else {
            self.slots.push(slot);
            u32::try_from(self.slots.len() - 1).expect("timer index fits in u32")
        };
        self.heap.push(Reverse((deadline, seq, index)));
        self.live += 1;
        Key { index, seq }
    }

    /// True if `key` is armed and already wakes the same task as `waker`.
    fn has_waker(&self, key: Key, waker: &Waker) -> bool {
        self.is_live(key) && self.slots[at(key.index)].waker.as_ref().is_some_and(|w| w.will_wake(waker))
    }

    /// Replace the waker of a live timer; hands back the one that is no longer needed.
    fn set_waker(&mut self, key: Key, waker: Waker) -> Option<Waker> {
        if self.is_live(key) {
            self.slots[at(key.index)].waker.replace(waker)
        } else {
            Some(waker)
        }
    }

    pub(crate) fn cancel(&mut self, key: Key) -> Option<Waker> {
        if !self.is_live(key) {
            return None;
        }
        let waker = self.release(key.index);
        self.prune();
        waker
    }

    /// Take the earliest timer whose deadline is `<= now`. Equal deadlines come out in the order they were armed.
    pub(crate) fn pop_due(&mut self, now: Instant) -> Option<Waker> {
        let &Reverse((deadline, _, index)) = self.heap.peek()?;
        if deadline > now {
            return None;
        }
        self.heap.pop();
        let waker = self.release(index);
        self.prune();
        waker
    }
}

/// Sleep until its deadline. It may move to another task, or to another runtime, where it is set again; the first
/// runtime then keeps its entry, and the waker in it, until the deadline. Dropping the future cancels the timer.
pub struct Sleep {
    deadline: Instant,
    /// The runtime (by its never reused id) that holds the timer, and the timer.
    armed: Option<(u64, Key)>,
}

/// Longer than any process runs. `Instant + Duration` panics on overflow, so a longer sleep ends here.
const FAR: Duration = Duration::from_secs(86_400 * 365 * 30);

pub fn sleep(d: Duration) -> Sleep {
    let now = Instant::now();
    sleep_until(now.checked_add(d).unwrap_or(now + FAR))
}

pub fn sleep_until(deadline: Instant) -> Sleep {
    Sleep { deadline, armed: None }
}

impl Sleep {
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    fn disarm(&mut self) {
        let Some((uid, key)) = self.armed.take() else { return };
        let waker = crate::rt2::with_local_if_present(|l| if l.uid == uid { l.timers.cancel(key) } else { None });
        drop(waker);
    }
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        // Read the clock again here, so a fire is never early.
        if Instant::now() >= self.deadline {
            // A loop of sleeps that are over at once would otherwise never leave its poll.
            let had_its_share = crate::rt2::with_local_if_present(|l| {
                let full = l.io.is_full();
                if !full {
                    l.io.count();
                }
                full
            });
            if had_its_share == Some(true) {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            self.disarm();
            return Poll::Ready(());
        }
        let current = self.armed;
        let kept = crate::rt2::with_local(|l| {
            current.is_some_and(|(uid, key)| uid == l.uid && l.timers.has_waker(key, cx.waker()))
        });
        if kept {
            return Poll::Pending;
        }
        // Cloning and dropping a waker can be user code: no borrow is live here.
        let waker = cx.waker().clone();
        let deadline = self.deadline;
        let (armed, old) = crate::rt2::with_local(|l| match current {
            Some((uid, key)) if uid == l.uid && l.timers.is_live(key) => ((uid, key), l.timers.set_waker(key, waker)),
            // First poll, or a future that moved here from another runtime.
            _ => ((l.uid, l.timers.insert(deadline, waker)), None),
        });
        drop(old);
        self.armed = Some(armed);
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        self.disarm();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_timers_do_not_pile_up() {
        let mut t = Timers::new();
        let base = Instant::now();
        let keep = t.insert(base + Duration::from_secs(1), Waker::noop().clone());
        for i in 0..if cfg!(miri) { 1_000 } else { 100_000u64 } {
            let k = t.insert(base + Duration::from_secs(60) + Duration::from_nanos(i), Waker::noop().clone());
            assert!(t.cancel(k).is_some());
        }
        assert!(t.heap.len() <= 128, "{} heap entries for one live timer", t.heap.len());
        assert!(t.slots.len() <= 2);
        assert_eq!(t.next_deadline(), Some(base + Duration::from_secs(1)));
        assert!(t.cancel(keep).is_some() && t.cancel(keep).is_none());
        assert_eq!(t.next_deadline(), None);
    }

    #[test]
    fn a_stale_key_does_not_cancel_the_timer_that_reused_its_slot() {
        let mut t = Timers::new();
        let d = Instant::now() + Duration::from_secs(1);
        let old = t.insert(d, Waker::noop().clone());
        t.cancel(old);
        let new = t.insert(d, Waker::noop().clone());
        assert_eq!(new.index, old.index);
        assert!(t.cancel(old).is_none());
        assert!(t.is_live(new));
    }

    #[test]
    fn equal_deadlines_fire_in_the_order_they_were_armed() {
        let mut t = Timers::new();
        let d = Instant::now();
        let keys: Vec<Key> = (0..5).map(|_| t.insert(d, Waker::noop().clone())).collect();
        for k in keys {
            assert!(t.is_live(k));
            assert!(t.pop_due(d).is_some());
            assert!(!t.is_live(k), "timers must fire in arming order");
        }
        assert!(t.pop_due(d).is_none());
    }
}

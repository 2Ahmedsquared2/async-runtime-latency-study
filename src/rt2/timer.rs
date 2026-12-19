//! Timer slab and `sleep` for `rt2`.
//!
//! Deadlines are `Instant` values (`CLOCK_MONOTONIC` on Linux). A TSC clock is
//! not used: it would change the harness. One live timer is the timer1ms case;
//! several timers are scanned and fired in deadline order. A hierarchical wheel
//! is left out until a many-timer workload exists.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

const GEN_MASK: u32 = 0x00ff_ffff;

struct TimerSlot {
    generation: u32,
    deadline: Instant,
    waker: Option<Waker>,
    live: bool,
}

impl TimerSlot {
    fn empty() -> Self {
        TimerSlot { generation: 0, deadline: Instant::now(), waker: None, live: false }
    }
}

/// Owner-only timer slab. Capacity grows only when every slot is live.
pub(crate) struct TimerSlab {
    slots: Vec<TimerSlot>,
    free: Vec<u32>,
    live: usize,
    next: Option<Instant>,
}

impl TimerSlab {
    pub(crate) fn new() -> Self {
        TimerSlab { slots: Vec::new(), free: Vec::new(), live: 0, next: None }
    }

    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.next
    }

    fn alloc(&mut self) -> u32 {
        if let Some(i) = self.free.pop() {
            return i;
        }
        let i = self.slots.len();
        self.slots.push(TimerSlot::empty());
        u32::try_from(i).expect("timer slot index fits in u32")
    }

    fn recompute_next(&mut self) {
        self.next = self.slots.iter().filter(|s| s.live).map(|s| s.deadline).min();
    }

    pub(crate) fn insert(&mut self, deadline: Instant, waker: Waker) -> (u32, u32) {
        let index = self.alloc();
        let generation = {
            let slot = &mut self.slots[usize::try_from(index).expect("timer index")];
            slot.live = true;
            slot.deadline = deadline;
            slot.waker = Some(waker);
            slot.generation
        };
        self.live = self.live.saturating_add(1);
        self.recompute_next();
        (index, generation)
    }

    pub(crate) fn update_waker(&mut self, index: u32, generation: u32, waker: &Waker) {
        let Some(slot) = self.slots.get_mut(usize::try_from(index).expect("timer index")) else {
            return;
        };
        if !slot.live || slot.generation != generation {
            return;
        }
        match &slot.waker {
            Some(w) if w.will_wake(waker) => {}
            _ => slot.waker = Some(waker.clone()),
        }
    }

    pub(crate) fn cancel(&mut self, index: u32, generation: u32) {
        let Some(slot) = self.slots.get_mut(usize::try_from(index).expect("timer index")) else {
            return;
        };
        if !slot.live || slot.generation != generation {
            return;
        }
        slot.live = false;
        slot.waker = None;
        slot.generation = slot.generation.wrapping_add(1) & GEN_MASK;
        self.free.push(index);
        self.live = self.live.saturating_sub(1);
        self.recompute_next();
    }

    /// Take every timer whose deadline is `<= now`, earliest first. The caller
    /// wakes outside the `Local` borrow.
    pub(crate) fn take_due(&mut self, now: Instant) -> Vec<Waker> {
        match self.next {
            Some(d) if d <= now => {}
            _ => return Vec::new(),
        }
        let mut due: Vec<(Instant, u32)> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.live && s.deadline <= now)
            .map(|(i, s)| (s.deadline, u32::try_from(i).expect("timer index")))
            .collect();
        due.sort_by_key(|(d, i)| (*d, *i));
        let mut wakers = Vec::with_capacity(due.len());
        for (_, index) in due {
            let slot = &mut self.slots[usize::try_from(index).expect("timer index")];
            if let Some(w) = slot.waker.take() {
                wakers.push(w);
            }
            slot.live = false;
            slot.generation = slot.generation.wrapping_add(1) & GEN_MASK;
            self.free.push(index);
            self.live = self.live.saturating_sub(1);
        }
        self.recompute_next();
        wakers
    }
}

/// Sleep until `Instant::now() + d`. Dropping the future cancels the timer.
pub struct Sleep {
    deadline: Instant,
    armed: Option<(u32, u32)>,
}

pub fn sleep(d: Duration) -> Sleep {
    Sleep { deadline: Instant::now() + d, armed: None }
}

impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        // Confirm with Instant so a fire is never early.
        if Instant::now() >= self.deadline {
            if let Some((index, generation)) = self.armed.take() {
                crate::rt2::with_local(|local| local.timers.cancel(index, generation));
            }
            return Poll::Ready(());
        }
        crate::rt2::with_local(|local| match self.armed {
            Some((index, generation)) => local.timers.update_waker(index, generation, cx.waker()),
            None => {
                let armed = local.timers.insert(self.deadline, cx.waker().clone());
                self.armed = Some(armed);
            }
        });
        Poll::Pending
    }
}

impl Drop for Sleep {
    fn drop(&mut self) {
        if let Some((index, generation)) = self.armed.take() {
            crate::rt2::with_local_if_present(|local| local.timers.cancel(index, generation));
        }
    }
}

//! `rt2`: single-threaded, thread-per-core executor. See `docs/rt2.md`.
//!
//! Public surface used by `tests/rt2.rs`. The body lands in later commits:
//! slab, queue, wakers, inbox, spawn/join, then `block_on`.

#![allow(dead_code)]

mod task;

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use task::{Slab, NIL};

pub use task::{spawn, JoinHandle};

/// Idle policy for [`Runtime::block_on`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Idle {
    /// Spin on the ready flag; never enter the kernel while idle.
    #[default]
    NeverPark,
    /// Park on eventfd + `epoll_wait` (Linux).
    Park,
}

/// Runtime settings. Defaults match the harness arm with no `ARL_KNOBS`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub idle: Idle,
    pub pin_core: Option<usize>,
}

/// One executor, owned by the thread that calls [`Runtime::block_on`].
pub struct Runtime {
    _cfg: Config,
}

impl Runtime {
    pub fn new() -> Self {
        Self::with_config(Config::default())
    }

    pub fn with_config(cfg: Config) -> Self {
        Runtime { _cfg: cfg }
    }

    pub fn config(&self) -> &Config {
        &self._cfg
    }

    pub fn block_on<F: Future>(&self, _f: F) -> F::Output {
        panic!("rt2: block_on is not implemented yet");
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

/// Intrusive FIFO of slot indices. Links live in the slots; no heap node, no lock.
pub(crate) struct LocalQueue {
    head: u32,
    tail: u32,
}

impl LocalQueue {
    pub(crate) fn new() -> Self {
        LocalQueue { head: NIL, tail: NIL }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.head == NIL
    }

    /// Push `index` unless it is already queued. Owner thread only: plain writes.
    pub(crate) fn push(&mut self, slab: &mut Slab, index: u32) {
        {
            let slot = slab.get_mut(index);
            if slot.queued {
                return;
            }
            slot.queued = true;
            slot.next = NIL;
        }
        if self.tail == NIL {
            self.head = index;
            self.tail = index;
        } else {
            slab.get_mut(self.tail).next = index;
            self.tail = index;
        }
    }

    /// Pop the oldest index and clear its queued flag *before* the caller polls,
    /// so a wake that races with the poll can re-queue the slot.
    pub(crate) fn pop(&mut self, slab: &mut Slab) -> Option<u32> {
        if self.head == NIL {
            return None;
        }
        let index = self.head;
        let next = slab.get(index).next;
        self.head = next;
        if next == NIL {
            self.tail = NIL;
        }
        let slot = slab.get_mut(index);
        slot.queued = false;
        slot.next = NIL;
        Some(index)
    }
}

/// Schedule a wake of `(runtime, generation, index)`. Owner path and inbox
/// path are filled in with `block_on`; until then a wake is a no-op.
pub(crate) fn schedule_wake(_runtime_id: u8, _generation: u32, _index: u32) {}

/// High-water slot count of the current runtime's slab.
pub fn slab_capacity() -> usize {
    0
}

/// Yield once: re-queue the current task and return `Pending`.
pub async fn yield_now() {
    YieldNow { yielded: false }.await
}

struct YieldNow {
    yielded: bool,
}

impl Future for YieldNow {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

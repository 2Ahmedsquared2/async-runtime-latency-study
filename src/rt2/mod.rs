//! `rt2`: single-threaded, thread-per-core executor. See `docs/rt2.md`.
//!
//! Public surface used by `tests/rt2.rs`. The body lands in later commits:
//! slab, queue, wakers, inbox, spawn/join, then `block_on`.

#![allow(dead_code)]

mod task;

use std::cell::{Cell, RefCell, UnsafeCell};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Owner-only executor state. Not `Sync`: only the runtime thread touches it.
pub(crate) struct Local {
    pub slab: Slab,
    pub queue: LocalQueue,
    pub runtime_id: u8,
}

thread_local! {
    static CURRENT: RefCell<Option<*mut Local>> = const { RefCell::new(None) };
    static IS_OWNER: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn with_local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    CURRENT.with(|c| {
        let ptr = c.borrow().expect("rt2: not inside Runtime::block_on");
        // SAFETY: `ptr` was stored by `block_on` on this thread and stays valid
        // until `block_on` returns. The owner is the only mutator of `Local`.
        f(unsafe { &mut *ptr })
    })
}

pub(crate) fn with_local_if_present<R>(f: impl FnOnce(&mut Local) -> R) -> Option<R> {
    CURRENT.with(|c| {
        let ptr = (*c.borrow())?;
        // SAFETY: same as `with_local`; the pointer is live while TLS is set.
        Some(f(unsafe { &mut *ptr }))
    })
}

/// One executor, owned by the thread that calls [`Runtime::block_on`].
pub struct Runtime {
    cfg: Config,
    local: RefCell<Local>,
}

impl Runtime {
    pub fn new() -> Self {
        Self::with_config(Config::default())
    }

    pub fn with_config(cfg: Config) -> Self {
        if let Some(core) = cfg.pin_core {
            assert!(
                core_affinity::set_for_current(core_affinity::CoreId { id: core }),
                "rt2: pinning to core {core} failed; refusing to run"
            );
        }
        Runtime {
            cfg,
            local: RefCell::new(Local { slab: Slab::new(), queue: LocalQueue::new(), runtime_id: 0 }),
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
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

/// Bounded MPSC of packed `(generation, index)` values. Producers are any
/// thread; the consumer is the owner. Each cell is an `AtomicUsize` sequence
/// and an `UnsafeCell` payload (Vyukov / crossbeam bounded queue).
pub(crate) struct Inbox {
    mask: usize,
    cells: Box<[Cell]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}

struct Cell {
    seq: AtomicUsize,
    value: UnsafeCell<u64>,
}

// SAFETY: `Inbox` is shared across threads. Producers publish a value only
// after claiming a cell with a CAS on `tail`, and they store the sequence
// with Release so the consumer's Acquire load sees the payload. The consumer
// is the single owner thread. `UnsafeCell` is not accessed concurrently for
// the same cell: a cell is written only while its sequence equals the claimed
// position, and read only after the sequence is the position plus one.
unsafe impl Sync for Inbox {}
// SAFETY: the queue can move to the owner thread; contents are atomics and
// `UnsafeCell` payloads that the Sync impl already serialises.
unsafe impl Send for Inbox {}

impl Inbox {
    pub(crate) fn new(capacity: usize) -> Self {
        assert!(capacity.is_power_of_two() && capacity >= 2);
        let mut cells = Vec::with_capacity(capacity);
        for i in 0..capacity {
            cells.push(Cell { seq: AtomicUsize::new(i), value: UnsafeCell::new(0) });
        }
        Inbox {
            mask: capacity - 1,
            cells: cells.into_boxed_slice(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub(crate) fn push(&self, value: u64) {
        loop {
            let pos = self.tail.load(Ordering::Relaxed);
            let cell = &self.cells[pos & self.mask];
            let seq = cell.seq.load(Ordering::Acquire);
            let pos_i = isize::try_from(pos).expect("queue pos");
            let seq_i = isize::try_from(seq).expect("queue seq");
            let diff = seq_i.wrapping_sub(pos_i);
            if diff == 0 {
                if self.tail.compare_exchange_weak(pos, pos.wrapping_add(1), Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                    // SAFETY: we exclusively own this cell after the successful CAS;
                    // the consumer will not read it until we publish seq = pos+1.
                    unsafe { *cell.value.get() = value };
                    cell.seq.store(pos.wrapping_add(1), Ordering::Release);
                    return;
                }
            } else if diff < 0 {
                std::hint::spin_loop();
            } else {
                std::hint::spin_loop();
            }
        }
    }

    pub(crate) fn pop(&self) -> Option<u64> {
        let pos = self.head.load(Ordering::Relaxed);
        let cell = &self.cells[pos & self.mask];
        let seq = cell.seq.load(Ordering::Acquire);
        let pos_i = isize::try_from(pos).expect("queue pos");
        let seq_i = isize::try_from(seq).expect("queue seq");
        let diff = seq_i.wrapping_sub(pos_i.wrapping_add(1));
        if diff == 0 {
            // SAFETY: the producer published this cell with Release on seq;
            // we observed that with Acquire, and we are the only consumer.
            let value = unsafe { *cell.value.get() };
            cell.seq.store(pos.wrapping_add(self.mask).wrapping_add(1), Ordering::Release);
            self.head.store(pos.wrapping_add(1), Ordering::Relaxed);
            Some(value)
        } else {
            None
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.head.load(Ordering::Relaxed) == self.tail.load(Ordering::Acquire)
    }
}

pub(crate) fn pack_inbox(generation: u32, index: u32) -> u64 {
    u64::from(index) | (u64::from(generation) << 32)
}

pub(crate) fn unpack_inbox(v: u64) -> (u32, u32) {
    let index = u32::try_from(v & 0xffff_ffff).expect("low 32");
    let generation = u32::try_from(v >> 32).expect("high 32");
    (generation, index)
}

/// Ready flag the owner loads every spin loop. Set by a remote wake.
pub(crate) struct ReadyFlag(AtomicBool);

impl ReadyFlag {
    pub(crate) fn new() -> Self {
        ReadyFlag(AtomicBool::new(false))
    }
    pub(crate) fn set(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub(crate) fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
    pub(crate) fn load(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Schedule a wake of `(runtime, generation, index)`. Owner path and inbox
/// path are filled in with `block_on`; until then a wake is a no-op.
pub(crate) fn schedule_wake(_runtime_id: u8, _generation: u32, _index: u32) {}

/// High-water slot count of the current runtime's slab.
pub fn slab_capacity() -> usize {
    with_local(|l| l.slab.capacity())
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

//! Task slab, join handles, and wakers for `rt2`.
//!
//! Slots live in a `Vec` that grows only when every slot is live and never
//! shrinks. Each slot holds the future, then the output, inline when the type
//! fits in [`INLINE_SIZE`] bytes and [`INLINE_ALIGN`]. A larger type is boxed
//! for that task only.

#![allow(dead_code)]

use std::alloc::{alloc, dealloc, Layout};
use std::future::Future;
use std::marker::PhantomData;
use std::mem::{align_of, size_of, MaybeUninit};
use std::pin::Pin;
use std::ptr;
use std::task::{Context, Poll, Waker};

/// Inline storage of one slot. Matches the largest size class in the build plan.
pub(crate) const INLINE_SIZE: usize = 256;
pub(crate) const INLINE_ALIGN: usize = 16;
pub(crate) const NIL: u32 = u32::MAX;

pub(crate) const ST_EMPTY: u8 = 0;
pub(crate) const ST_FUTURE: u8 = 1;
pub(crate) const ST_OUTPUT: u8 = 2;

#[repr(align(16))]
pub(crate) struct Storage(pub [MaybeUninit<u8>; INLINE_SIZE]);

/// Type-erased poll / drop / take for one concrete future type.
pub(crate) struct VTable {
    pub poll: unsafe fn(*mut Slot, &Waker) -> Poll<()>,
    pub drop_body: unsafe fn(*mut Slot),
    pub take_output: unsafe fn(*mut Slot, *mut ()),
}

/// One slab slot. The owner thread is the only mutator of these fields.
pub(crate) struct Slot {
    pub generation: u32,
    pub next: u32,
    pub state: u8,
    pub queued: bool,
    pub detached: bool,
    pub boxed_future: bool,
    pub boxed_output: bool,
    pub join_waker: Option<Waker>,
    pub vtable: Option<&'static VTable>,
    pub heap: *mut u8,
    pub storage: Storage,
}

impl Slot {
    pub(crate) fn empty() -> Self {
        Slot {
            generation: 0,
            next: NIL,
            state: ST_EMPTY,
            queued: false,
            detached: false,
            boxed_future: false,
            boxed_output: false,
            join_waker: None,
            vtable: None,
            heap: ptr::null_mut(),
            storage: Storage([const { MaybeUninit::uninit() }; INLINE_SIZE]),
        }
    }

    pub(crate) fn body_ptr(&mut self) -> *mut u8 {
        if self.heap.is_null() {
            self.storage.0.as_mut_ptr().cast()
        } else {
            self.heap
        }
    }
}

/// `Vec` of slots plus a free list. Capacity only grows.
pub(crate) struct Slab {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

impl Slab {
    pub(crate) fn new() -> Self {
        Slab { slots: Vec::new(), free: Vec::new() }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn get_mut(&mut self, index: u32) -> &mut Slot {
        &mut self.slots[usize::try_from(index).expect("slot index")]
    }

    pub(crate) fn get(&self, index: u32) -> &Slot {
        &self.slots[usize::try_from(index).expect("slot index")]
    }

    /// Take a free slot, growing the `Vec` by doubling when none remain.
    pub(crate) fn alloc(&mut self) -> u32 {
        if let Some(i) = self.free.pop() {
            return i;
        }
        let i = self.slots.len();
        self.slots.push(Slot::empty());
        u32::try_from(i).expect("slab index fits in u32")
    }

    pub(crate) fn free_slot(&mut self, index: u32) {
        let slot = self.get_mut(index);
        debug_assert_eq!(slot.state, ST_EMPTY);
        slot.generation = slot.generation.wrapping_add(1);
        slot.queued = false;
        slot.detached = false;
        slot.join_waker = None;
        slot.vtable = None;
        slot.next = NIL;
        self.free.push(index);
    }

    pub(crate) fn iter_live_indices(&self) -> impl Iterator<Item = u32> + '_ {
        self.slots.iter().enumerate().filter_map(|(i, s)| {
            if s.state != ST_EMPTY {
                Some(u32::try_from(i).expect("slot index"))
            } else {
                None
            }
        })
    }
}

pub(crate) fn fits_inline<T>() -> bool {
    size_of::<T>() <= INLINE_SIZE && align_of::<T>() <= INLINE_ALIGN
}

/// Allocate heap storage for a type that does not fit in the slot.
///
/// # Safety
///
/// The returned pointer is valid for `T` until [`dealloc_body`] is called with
/// the same type.
pub(crate) unsafe fn alloc_body<T>() -> *mut u8 {
    let layout = Layout::new::<T>();
    if layout.size() == 0 {
        return ptr::NonNull::<T>::dangling().as_ptr().cast();
    }
    // SAFETY: `layout` is non-zero (ZST handled above) and comes from `Layout::new::<T>()`.
    let p = unsafe { alloc(layout) };
    if p.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    p
}

/// Free storage from [`alloc_body`]. Does not drop the value.
///
/// # Safety
///
/// `ptr` must come from [`alloc_body::<T>`] and the value, if any, must already
/// have been dropped.
pub(crate) unsafe fn dealloc_body<T>(ptr: *mut u8) {
    let layout = Layout::new::<T>();
    if layout.size() == 0 {
        return;
    }
    // SAFETY: caller guarantees `ptr` was allocated with `Layout::new::<T>()`.
    unsafe { dealloc(ptr, layout) }
}

/// Await for the task's output.
pub struct JoinHandle<T> {
    _t: PhantomData<T>,
}

impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        panic!("rt2: JoinHandle is not implemented yet");
    }
}

/// Spawn `fut` onto the current runtime. The child goes through the run queue.
pub fn spawn<F: Future + 'static>(_fut: F) -> JoinHandle<F::Output> {
    panic!("rt2: spawn is not implemented yet");
}

//! Task slab, join handles, and wakers for `rt2`.
//!
//! Slots live in a `Vec` that grows only when every slot is live and never
//! shrinks. Each slot holds the future, then the output, inline when the type
//! fits in [`INLINE_SIZE`] bytes and [`INLINE_ALIGN`]. A larger type is boxed
//! for that task only.

use std::alloc::{alloc, dealloc, Layout};
use std::cell::RefCell;
use std::future::Future;
use std::marker::PhantomData;
use std::mem::{align_of, size_of, MaybeUninit};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::ptr;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

/// Inline storage of one slot. Matches the largest size class in the build plan.
pub(crate) const INLINE_SIZE: usize = 256;
pub(crate) const INLINE_ALIGN: usize = 16;
pub(crate) const NIL: u32 = u32::MAX;
pub(crate) const GEN_MASK: u32 = 0x00ff_ffff;

pub(crate) const ST_EMPTY: u8 = 0;
pub(crate) const ST_FUTURE: u8 = 1;
pub(crate) const ST_OUTPUT: u8 = 2;

#[repr(align(16))]
pub(crate) struct Storage(#[allow(dead_code, reason = "reached only through raw pointers to the cell")] pub [MaybeUninit<u8>; INLINE_SIZE]);

/// Type-erased poll / drop for one concrete future type. The output is read
/// back by `JoinHandle<T>`, which knows `T`, so there is no vtable entry for it.
pub(crate) struct VTable {
    pub poll: unsafe fn(*mut Cell, &Waker) -> Poll<()>,
    pub drop_body: unsafe fn(*mut Cell),
}

/// One slab slot. The owner thread is the only mutator of these fields.
pub(crate) struct Slot {
    pub generation: u32,
    pub next: u32,
    pub state: u8,
    pub queued: bool,
    pub detached: bool,
    /// The body is gone but the index is still linked in the run queue: free the slot when it is popped.
    pub pending_free: bool,
    pub boxed_future: bool,
    pub boxed_output: bool,
    /// The future panicked. It is never polled again, and whoever awaits its handle gets a panic too.
    pub failed: bool,
    pub join_waker: Option<Waker>,
    pub vtable: Option<&'static VTable>,
    pub heap: *mut u8,
}

/// A slot's bookkeeping next to its inline body storage.
///
/// The two are separate types so that a `&Slot` or `&mut Slot` taken while a future is being
/// polled (a self-wake goes through the slab) never covers the bytes of the future itself.
/// Nothing ever makes a reference to a whole `Cell`; the body is reached through raw pointers.
#[repr(C)]
pub(crate) struct Cell {
    pub slot: Slot,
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
            pending_free: false,
            boxed_future: false,
            boxed_output: false,
            failed: false,
            join_waker: None,
            vtable: None,
            heap: ptr::null_mut(),
        }
    }
}

/// Where the body of `cell` lives: the heap block if it has one, else the inline storage.
///
/// # Safety
///
/// `cell` must point at a live `Cell`. No reference to the cell or its storage is created.
unsafe fn body_ptr(cell: *mut Cell) -> *mut u8 {
    // SAFETY: caller guarantees `cell` is live; only raw field projections are used.
    let heap = unsafe { (*cell).slot.heap };
    if heap.is_null() {
        // SAFETY: as above.
        unsafe { ptr::addr_of_mut!((*cell).storage).cast::<u8>() }
    } else {
        heap
    }
}

/// Vec of slot cells plus a free list. Capacity only grows.
///
/// Each cell is its own heap allocation, held as a raw pointer (freed in `Drop`), so a growth of
/// the `Vec` neither moves a cell that is being polled nor re-tags it the way moving a `Box` would.
pub(crate) struct Slab {
    cells: Vec<*mut Cell>,
    free: Vec<u32>,
}

impl Slab {
    pub(crate) fn new() -> Self {
        Slab { cells: Vec::new(), free: Vec::new() }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.cells.len()
    }

    pub(crate) fn get_mut(&mut self, index: u32) -> &mut Slot {
        let cell = self.cells[usize::try_from(index).expect("slot index")];
        // SAFETY: `cell` is a live allocation owned by this slab. Only the bookkeeping part is
        // borrowed, never the body storage, and the borrow is tied to `&mut self`.
        unsafe { &mut *ptr::addr_of_mut!((*cell).slot) }
    }

    pub(crate) fn get(&self, index: u32) -> &Slot {
        let cell = self.cells[usize::try_from(index).expect("slot index")];
        // SAFETY: as in `get_mut`, shared.
        unsafe { &*ptr::addr_of!((*cell).slot) }
    }

    pub(crate) fn ptr_mut(&mut self, index: u32) -> *mut Cell {
        self.cells[usize::try_from(index).expect("slot index")]
    }

    /// The slot that a cell belongs to. Looks through the whole slab, so only for a task that panicked.
    fn index_of(&self, cell: *mut Cell) -> u32 {
        let i = self.cells.iter().position(|&c| c == cell).expect("a cell of this slab");
        u32::try_from(i).expect("slot index")
    }

    /// Take a free slot, growing the `Vec` by doubling when none remain.
    pub(crate) fn alloc(&mut self) -> u32 {
        if let Some(i) = self.free.pop() {
            return i;
        }
        let i = self.cells.len();
        let cell = Box::into_raw(Box::new(Cell {
            slot: Slot::empty(),
            storage: Storage([const { MaybeUninit::uninit() }; INLINE_SIZE]),
        }));
        self.cells.push(cell);
        u32::try_from(i).expect("slab index fits in u32")
    }

    pub(crate) fn free_slot(&mut self, index: u32) {
        let slot = self.get_mut(index);
        debug_assert_eq!(slot.state, ST_EMPTY);
        // `drop_body_f` and `take_output` already cleared the join waker, vtable, heap and boxed
        // flags when the state went to EMPTY, and a slot that is not linked has `next == NIL`
        // (`pop` and the push functions set it).
        debug_assert!(slot.join_waker.is_none() && slot.vtable.is_none() && slot.heap.is_null());
        debug_assert!(!slot.boxed_future && !slot.boxed_output && slot.next == NIL);
        slot.generation = slot.generation.wrapping_add(1) & GEN_MASK;
        slot.queued = false;
        slot.detached = false;
        slot.pending_free = false;
        slot.failed = false;
        self.free.push(index);
    }

    /// Give a slot back after its body is gone. A slot whose index is still
    /// linked in the run queue must not be freed: `free_slot` would cut the
    /// queue there. It is marked and freed when `pop` hands it out.
    pub(crate) fn release(&mut self, index: u32) {
        let slot = self.get_mut(index);
        debug_assert_eq!(slot.state, ST_EMPTY);
        if slot.queued {
            slot.pending_free = true;
        } else {
            self.free_slot(index);
        }
    }

    pub(crate) fn live_indices(&self) -> Vec<u32> {
        (0..self.cells.len())
            .filter(|&i| self.get(u32::try_from(i).expect("slot index")).state != ST_EMPTY)
            .map(|i| u32::try_from(i).expect("slot index"))
            .collect()
    }
}

impl Drop for Slab {
    fn drop(&mut self) {
        for &cell in &self.cells {
            // A body that `Runtime::drop` gave up on was never dropped. It may be pinned, so its memory must stay.
            // SAFETY: the cell is live until the line below, and no reference to it is.
            if unsafe { (*cell).slot.state } != ST_EMPTY {
                continue;
            }
            // SAFETY: each pointer came from `Box::into_raw` in `alloc` and is freed only here.
            // Bodies are not dropped here: `Runtime::drop` has already dropped them.
            drop(unsafe { Box::from_raw(cell) });
        }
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

fn vtable<F: Future + 'static>() -> &'static VTable {
    &VTable { poll: poll_f::<F>, drop_body: drop_body_f::<F> }
}

/// Frees a heap body if dropping the value in it unwinds.
struct DeallocOnUnwind<T> {
    heap: *mut u8,
    armed: bool,
    _t: PhantomData<T>,
}

impl<T> Drop for DeallocOnUnwind<T> {
    fn drop(&mut self) {
        if self.armed {
            // SAFETY: `heap` came from `alloc_body::<T>` and the value in it is gone (dropped or
            // unwound out of its own `Drop`); nothing else refers to it.
            unsafe { dealloc_body::<T>(self.heap) };
        }
    }
}

/// Marks the task as failed when its poll unwinds, and wakes whoever awaits it: a runtime can be used again after a
/// panic, and a handle that waits for a task which never runs again would hang. Holds no more than the cell: what it
/// holds has to outlive the poll, and every poll would pay for that.
struct FailOnUnwind(*mut Cell);

impl Drop for FailOnUnwind {
    fn drop(&mut self) {
        // SAFETY: the owner holds the cell exclusively, the poll of the future in it has just ended, and no reference
        // to the slot is live.
        let (joiner, detached, state, generation) = unsafe {
            (*self.0).slot.failed = true;
            ((*self.0).slot.join_waker.take(), (*self.0).slot.detached, (*self.0).slot.state, (*self.0).slot.generation)
        };
        if let Some(w) = joiner {
            // A second panic that leaves this `Drop`, also one of the payload's own `Drop`, would end the process.
            if let Err(p) = catch_unwind(AssertUnwindSafe(|| w.wake())) {
                crate::rt2::discard(p);
            }
        }
        if !detached {
            return;
        }
        // No handle is left to give the slot back.
        let (runtime_id, index) = crate::rt2::with_local(|local| (local.runtime_id, local.slab.index_of(self.0)));
        if state == ST_FUTURE {
            // The future's `Drop` is user code and does not run in the middle of an unwind: `poll_slot` drops it.
            crate::rt2::schedule_wake(runtime_id, generation, index);
        } else {
            crate::rt2::with_local(|local| {
                local.slab.get_mut(index).vtable = None;
                local.slab.release(index);
            });
        }
    }
}

/// Poll the future in `cell`.
///
/// No reference to the cell or its slot lives across the call into user code: the future may wake
/// itself or spawn, which goes through the slab. Every field is read and written through the raw
/// pointer, and only after the poll.
unsafe fn poll_f<F: Future + 'static>(cell: *mut Cell, waker: &Waker) -> Poll<()> {
    // SAFETY: the owner holds the cell exclusively; `cell` is a live slab entry whose body is a
    // pinned `F` written by `spawn`.
    let fut = unsafe { body_ptr(cell) }.cast::<F>();
    let mut cx = Context::from_waker(waker);
    let failed = FailOnUnwind(cell);
    // SAFETY: `fut` points at the live `F` in this cell; we pin it in place and poll it. The cell
    // is never moved or freed while the runtime lives.
    let poll = unsafe { Pin::new_unchecked(&mut *fut).poll(&mut cx) };
    match poll {
        Poll::Pending => {
            std::mem::forget(failed);
            Poll::Pending
        }
        Poll::Ready(val) => {
            // SAFETY: owner-exclusive cell, and no user code is running now.
            let (boxed, heap) = unsafe { ((*cell).slot.boxed_future, (*cell).slot.heap) };
            // A panic in `F::drop` must not leave the slot looking live (the future would be
            // dropped again): mark it empty first. The output is written only after the drop.
            // SAFETY: as above.
            unsafe {
                (*cell).slot.state = ST_EMPTY;
                (*cell).slot.heap = ptr::null_mut();
                (*cell).slot.boxed_future = false;
            }
            {
                let _free = DeallocOnUnwind::<F> { heap, armed: boxed, _t: PhantomData };
                // SAFETY: poll returned Ready, so `F` is still initialized and must be dropped
                // before the same storage is reused for `F::Output`.
                unsafe { ptr::drop_in_place(fut) };
            }
            // The future's `Drop` is user code as its poll is: only now is the task past the point where an unwind
            // marks it as failed and wakes its waiter. Nothing below can unwind.
            std::mem::forget(failed);
            if fits_inline::<F::Output>() {
                // SAFETY: inline storage is aligned to `INLINE_ALIGN` and large enough for
                // `F::Output`; the future has been dropped.
                unsafe {
                    (*cell).slot.boxed_output = false;
                    ptr::write(ptr::addr_of_mut!((*cell).storage).cast::<F::Output>(), val);
                }
            } else {
                // SAFETY: `F::Output` does not fit inline, so we allocate a fresh body for it;
                // `p` is valid for `F::Output`.
                unsafe {
                    let p = alloc_body::<F::Output>();
                    ptr::write(p.cast::<F::Output>(), val);
                    (*cell).slot.boxed_output = true;
                    (*cell).slot.heap = p;
                }
            }
            // SAFETY: the output is in place.
            unsafe { (*cell).slot.state = ST_OUTPUT };
            Poll::Ready(())
        }
    }
}

unsafe fn drop_body_f<F: Future + 'static>(cell: *mut Cell) {
    // SAFETY (whole fn): owner-exclusive cell; state tells us whether the body is `F` or
    // `F::Output`. The cell is marked empty and detached from its body *before* the value is
    // dropped, so a panicking `Drop` leaves nothing that could be dropped a second time.
    unsafe {
        let body = body_ptr(cell);
        let state = (*cell).slot.state;
        let (heap, boxed_future, boxed_output) = ((*cell).slot.heap, (*cell).slot.boxed_future, (*cell).slot.boxed_output);
        (*cell).slot.state = ST_EMPTY;
        (*cell).slot.heap = ptr::null_mut();
        (*cell).slot.boxed_future = false;
        (*cell).slot.boxed_output = false;
        (*cell).slot.vtable = None;
        // The body is on its way out and `drop_slot` gives the slot back. A handle that the body's own `Drop` drops
        // must not take this for "panicked in its `Drop` after Ready" and give the slot back a second time.
        (*cell).slot.failed = false;
        // The waker of a task awaiting this one is user code: drop it last, after the body, with
        // no runtime borrow live (this function is called with none).
        let join_waker = (*cell).slot.join_waker.take();
        let _join_waker = join_waker;
        match state {
            ST_FUTURE => {
                let _free = DeallocOnUnwind::<F> { heap, armed: boxed_future, _t: PhantomData };
                ptr::drop_in_place(body.cast::<F>());
            }
            ST_OUTPUT => {
                let _free = DeallocOnUnwind::<F::Output> { heap, armed: boxed_output, _t: PhantomData };
                ptr::drop_in_place(body.cast::<F::Output>());
            }
            _ => {}
        }
    }
}

unsafe fn take_output<T>(cell: *mut Cell, dst: *mut ()) {
    // SAFETY (whole fn): owner-exclusive cell in ST_OUTPUT holding a `T`; `dst` is a valid write
    // for `T` provided by `JoinHandle::poll`.
    unsafe {
        let src = body_ptr(cell).cast::<T>();
        ptr::write(dst.cast::<T>(), ptr::read(src));
        if (*cell).slot.boxed_output {
            // The value was moved out; free the heap body without dropping.
            dealloc_body::<T>((*cell).slot.heap);
        }
        (*cell).slot.heap = ptr::null_mut();
        (*cell).slot.boxed_output = false;
        (*cell).slot.state = ST_EMPTY;
        (*cell).slot.vtable = None;
        debug_assert!((*cell).slot.join_waker.is_none());
    }
}

/// Poll a live slot. Returns true if the future completed on this poll.
///
/// Does not hold a `Local` borrow across the future poll: the future may
/// `spawn` or wake, which re-enters the runtime.
pub(crate) fn poll_slot(index: u32, runtime_id: u8) -> bool {
    let (generation, failed, state, vtable, slot_ptr) = crate::rt2::with_local(|local| {
        let slot = local.slab.get(index);
        let (generation, failed, state, vtable, pending_free) = (slot.generation, slot.failed, slot.state, slot.vtable, slot.pending_free);
        if pending_free {
            // The task finished while its index was still queued; this is that entry.
            local.slab.free_slot(index);
        }
        (generation, failed, state, vtable, local.slab.ptr_mut(index))
    });
    if failed {
        drop_abandoned(index);
        return false;
    }
    if state != ST_FUTURE {
        return false;
    }
    let waker = waker_for(runtime_id, generation, index);
    let vtable = vtable.expect("live task has a vtable");
    // SAFETY: `slot_ptr` stays valid: the slab never shrinks and this slot is
    // live for the duration of the poll. The future may re-enter the runtime,
    // but it cannot free this slot while it is being polled. `vtable.poll` is
    // the monomorphised poll for the future stored in this slot.
    let done = unsafe { (vtable.poll)(slot_ptr, &waker) };
    if done.is_ready() {
        let (detached, join_waker) = crate::rt2::with_local(|local| {
            let slot = local.slab.get_mut(index);
            (slot.detached, slot.join_waker.take())
        });
        if detached {
            drop_slot(index);
        } else if let Some(w) = join_waker {
            w.wake();
        }
        true
    } else {
        false
    }
}

/// A task that panicked is not polled again. It stays in its slot for its handle, or is dropped now if it has none.
/// Apart from `poll_slot`, so that a poll does not pay for it.
#[cold]
#[inline(never)]
fn drop_abandoned(index: u32) {
    let abandoned = crate::rt2::with_local(|local| {
        let slot = local.slab.get(index);
        slot.failed && slot.detached && slot.state == ST_FUTURE
    });
    if abandoned {
        drop_slot(index);
    }
}

/// Drop a live task exactly once: future or unread output.
///
/// No borrow of the slab or `Local` is live while the value's `Drop` runs: that code may spawn,
/// wake or drop a `JoinHandle`, which re-enters the runtime. The slot is given back by a guard
/// that re-enters afterwards, so it also happens when the `Drop` panics (the body is already
/// detached from the slot by then) and the panic continues.
pub(crate) fn drop_slot(index: u32) {
    let live = crate::rt2::with_local(|local| {
        let slot = local.slab.get(index);
        if slot.state == ST_EMPTY {
            return None;
        }
        let vtable = slot.vtable.expect("live task has a vtable");
        Some((local.slab.ptr_mut(index), vtable))
    });
    let Some((cell, vtable)) = live else { return };
    struct Release(u32);
    impl Drop for Release {
        fn drop(&mut self) {
            crate::rt2::with_local(|local| local.slab.release(self.0));
        }
    }
    let _release = Release(index);
    // SAFETY: drop_body drops the future or the output according to state; `cell` is this slot's
    // cell, which the slab never frees or moves while the runtime lives.
    unsafe { (vtable.drop_body)(cell) };
}

/// Reserved index for the `block_on` future, which does not live in the slab.
pub(crate) const MAIN: u32 = u32::MAX;

/// Pack `(runtime id, generation, slot index)` into the `RawWaker` data word.
/// Index occupies the low 32 bits, generation the next 24, runtime id the top 8.
/// The runtime tag is what lets a wake from another thread find the inbox;
/// index and generation are the identity the slot checks.
pub(crate) fn pack_waker(runtime_id: u8, generation: u32, index: u32) -> *const () {
    let gen24 = generation & GEN_MASK;
    let bits = u64::from(index) | (u64::from(gen24) << 32) | (u64::from(runtime_id) << 56);
    let bits = usize::try_from(bits).expect("rt2 wakers need a 64-bit pointer");
    ptr::without_provenance(bits)
}

pub(crate) fn unpack_waker(data: *const ()) -> (u8, u32, u32) {
    let bits = u64::try_from(data.addr()).expect("pointer bits fit in u64");
    let index = u32::try_from(bits & 0xffff_ffff).expect("low 32 bits");
    let generation = u32::try_from((bits >> 32) & u64::from(GEN_MASK)).expect("24-bit generation");
    let runtime_id = u8::try_from(bits >> 56).expect("top 8 bits");
    (runtime_id, generation, index)
}

unsafe fn waker_clone(data: *const ()) -> RawWaker {
    RawWaker::new(data, &WAKER_VTABLE)
}

unsafe fn waker_wake(data: *const ()) {
    let (id, generation, index) = unpack_waker(data);
    crate::rt2::schedule_wake(id, generation, index);
}

unsafe fn waker_wake_by_ref(data: *const ()) {
    let (id, generation, index) = unpack_waker(data);
    crate::rt2::schedule_wake(id, generation, index);
}

unsafe fn waker_drop(_data: *const ()) {}

static WAKER_VTABLE: RawWakerVTable = RawWakerVTable::new(waker_clone, waker_wake, waker_wake_by_ref, waker_drop);

/// Build a waker whose clone is a copy and whose drop is a no-op. No refcount.
pub(crate) fn waker_for(runtime_id: u8, generation: u32, index: u32) -> Waker {
    let data = pack_waker(runtime_id, generation, index);
    // SAFETY: `data` is a packed integer, not a dereferenceable pointer. The
    // vtable clone copies that integer, drop does nothing, and wake unpacks it
    // and schedules by index and generation. No allocation and no refcount.
    unsafe { Waker::from_raw(RawWaker::new(data, &WAKER_VTABLE)) }
}

/// Await for the task's output. Dropping it detaches the task.
///
/// A handle belongs to the runtime that spawned it and to that thread: it is
/// `!Send`, and polling it on another runtime panics.
pub struct JoinHandle<T> {
    index: u32,
    generation: u32,
    /// Unique per `Runtime`, so a handle cannot read another runtime's slot.
    runtime_uid: u64,
    taken: bool,
    // `*const ()` makes the handle `!Send` and `!Sync`.
    _t: PhantomData<(T, *const ())>,
}

// The output lives in the slab slot, never inside the handle, so moving the handle moves no `T`.
impl<T> Unpin for JoinHandle<T> {}

/// Deepest chain of children run inline inside one another. Beyond it the
/// child goes through the run queue, so recursive spawn+await cannot use the
/// stack without bound.
const MAX_INLINE_DEPTH: u32 = 64;

/// A child runs inline only while its spawner has used less stack than this since `block_on`, because the depth says
/// nothing about how much each poll puts on the stack.
const MAX_INLINE_STACK: usize = 64 * 1024;

/// Where the stack is now, near enough. Under AddressSanitizer's fake stack a local is not on the thread's stack, so a
/// sanitizer run turns that off (`detect_stack_use_after_return=0`, docs/rt2.md).
#[inline(always)]
pub(crate) fn stack_now() -> usize {
    let here = 0u8;
    ptr::from_ref(std::hint::black_box(&here)).addr()
}

/// Restores `inline_depth` and the task that was running, given here, when an inline poll returns or unwinds.
struct InlinePoll(*mut crate::rt2::Local, u32);

impl Drop for InlinePoll {
    fn drop(&mut self) {
        // SAFETY: the pointer is the live owner-thread `Local`; no other reference to it is live
        // here, because the inline poll has ended.
        unsafe {
            (*self.0).inline_depth -= 1;
            (*self.0).queue.back_to(self.1);
        }
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let this = self.get_mut();
        // Claim the just-spawned child, if it is still the `fresh` tail of the queue, and run it
        // here instead of queueing it, leaving this poll and coming back. A handle from another
        // runtime never runs anything: the misuse is reported below. No reference into `Local`
        // lives across the child's poll, which may re-enter the runtime (spawn, wake itself).
        let inline = crate::rt2::with_local(|local| {
            // `taken` as below: the slot may be another task's by now.
            if this.taken || local.uid != this.runtime_uid || local.inline_depth >= MAX_INLINE_DEPTH {
                return None;
            }
            // Miri gives every local an address of its own choice.
            if !cfg!(miri) && local.stack_base.abs_diff(stack_now()) > MAX_INLINE_STACK {
                return None;
            }
            let slot = local.slab.get(this.index);
            if slot.generation != this.generation || slot.state != ST_FUTURE {
                return None;
            }
            let vtable = slot.vtable.expect("live task has a vtable");
            // A child run here counts against the share of this poll. When that is used up the child is queued, so a
            // loop of spawn and await leaves its poll now and then.
            if local.io.is_full() {
                // No waker may run in here, and none has to: the child is queued or waits for something, and wakes this
                // task when it ends.
                local.io.use_up_rest();
                return None;
            }
            if !local.queue.take_fresh(&mut local.slab, this.index) {
                return None;
            }
            local.io.count();
            local.inline_depth += 1;
            let outer = local.queue.run_inside(this.index);
            // An earlier poll of this handle may have been refused and have left its waker in the slot, with the child
            // still `fresh`. The child now runs inside this poll, so that waker has nobody to wake: it leaves the slot
            // here, and the slot has none while the child runs.
            let stale = local.slab.get_mut(this.index).join_waker.take();
            Some((vtable, local.slab.ptr_mut(this.index), local.runtime_id, stale, outer))
        });
        if let Some((vtable, cell, runtime_id, stale, outer)) = inline {
            let _back = InlinePoll(crate::rt2::local_ptr(), outer);
            let waker = waker_for(runtime_id, this.generation, this.index);
            // SAFETY: the cell is live (a fresh slot is queued, so it cannot have been freed) and
            // its vtable matches its body; the slab never moves a cell. No borrow of `Local` is
            // held. A wake of this slot during the poll finds it unqueued and queues it once.
            let _ = unsafe { (vtable.poll)(cell, &waker) };
            // A foreign waker's drop is user code: after the child's poll, with no borrow live.
            drop(stale);
        }
        // `Err`: a misuse, raised as a panic only after the borrow of `Local` has ended, so a panic
        // hook that enters the runtime cannot alias it. `Ok(None)`: still running, store the waker.
        let ready: Result<Option<T>, &'static str> = crate::rt2::with_local(|local| {
            // Checked first: once the output is taken the slot may hold another task whose 24-bit
            // generation has come round to this handle's, and reading it would read the wrong type.
            if this.taken {
                return Err("rt2: JoinHandle polled after it returned Ready");
            }
            if local.uid != this.runtime_uid {
                return Err("rt2: JoinHandle polled on a different runtime than the one that spawned it");
            }
            let slot = local.slab.get_mut(this.index);
            if slot.generation != this.generation {
                return Err("rt2: JoinHandle polled after its slot was reused");
            }
            if slot.state == ST_OUTPUT {
                let mut out = MaybeUninit::<T>::uninit();
                let cell = local.slab.ptr_mut(this.index);
                // SAFETY: the slot holds `T` in ST_OUTPUT; `out` is a valid write for `T`.
                unsafe { take_output::<T>(cell, out.as_mut_ptr().cast()) };
                local.slab.release(this.index);
                this.taken = true;
                // SAFETY: take_output wrote a live `T` into `out`.
                Ok(Some(unsafe { out.assume_init() }))
            } else if slot.failed {
                Err("rt2: the awaited task panicked")
            } else if slot.state == ST_FUTURE {
                Ok(None)
            } else {
                Err("rt2: JoinHandle polled an empty slot")
            }
        });
        match ready {
            Err(msg) => panic!("{msg}"),
            Ok(Some(out)) => return Poll::Ready(out),
            Ok(None) => {}
        }
        // A foreign waker's clone and drop are user code: run them with no borrow live. The slot
        // stays a running task in between (only the owner polls, and it is in this poll).
        let waker = cx.waker().clone();
        let old = crate::rt2::with_local(|local| local.slab.get_mut(this.index).join_waker.replace(waker));
        drop(old);
        Poll::Pending
    }
}

impl<T> Drop for JoinHandle<T> {
    #[inline]
    fn drop(&mut self) {
        // The two usual ways end here: the task was awaited, or it still runs and nobody waits for it. The rest is out
        // of line, so that these two do not pay for the registers it saves.
        if !self.taken && !self.detach_running() {
            detach(self.runtime_uid, self.index, self.generation);
        }
    }
}

impl<T> JoinHandle<T> {
    /// Detaches a task that has not ended, has not panicked and has no waker of its handle to drop. False if this is
    /// not such a task: then nothing has changed, and [`detach`] has to look at it.
    #[inline]
    fn detach_running(&self) -> bool {
        crate::rt2::with_local_if_present(|local| {
            let in_slab = usize::try_from(self.index).is_ok_and(|i| i < local.slab.capacity());
            if local.uid != self.runtime_uid || !in_slab {
                return false;
            }
            let slot = local.slab.get_mut(self.index);
            if slot.generation != self.generation || slot.state != ST_FUTURE || slot.failed || slot.join_waker.is_some() {
                return false;
            }
            slot.detached = true;
            true
        })
        .unwrap_or(false)
    }
}

/// A handle is dropped before its output was taken, in any state of the task. `inline(never)` was counted
/// (`scripts/spawn_counts/count.py`): left to the compiler, this went into `drop` and an awaited spawn took 15
/// instructions more. It takes the three words and not the handle, so that the handle can stay in registers.
#[inline(never)]
fn detach(runtime_uid: u64, index: u32, generation: u32) {
    enum Action {
        DropOutput,
        DropWaker(Option<Waker>),
        DropLater(u8),
        Elsewhere,
    }
    let action = crate::rt2::with_local_if_present(|local| {
        if local.uid != runtime_uid {
            return Some(Action::Elsewhere);
        }
        usize::try_from(index).ok().filter(|&i| i < local.slab.capacity())?;
        let slot = local.slab.get_mut(index);
        if slot.generation != generation {
            return None;
        }
        // A task whose future panicked in its own `Drop`, after it had returned Ready: the body is gone, so
        // nothing of the user's is left to run and the slot goes back at once, also in the middle of an unwind.
        if slot.state == ST_EMPTY && slot.failed {
            slot.vtable = None;
            local.slab.release(index);
            return None;
        }
        // A task that panicked is over too, but its `Drop` is not run in the middle of an unwind, where a second
        // panic would end the process. Then `poll_slot` drops it.
        if slot.state == ST_OUTPUT || (slot.failed && !std::thread::panicking()) {
            Some(Action::DropOutput)
        } else if slot.failed {
            slot.detached = true;
            Some(Action::DropLater(local.runtime_id))
        } else if slot.state == ST_FUTURE || (slot.state == ST_EMPTY && slot.vtable.is_some()) {
            // The second case: the future has returned Ready and is being dropped inside its poll (`poll_f`), and
            // its output is not in the slot yet. Without the mark nobody would drop that output, and the waker of
            // this handle would be woken although the handle is gone.
            slot.detached = true;
            Some(Action::DropWaker(slot.join_waker.take()))
        } else {
            None
        }
    })
    .unwrap_or(Some(Action::Elsewhere));
    // The output's `Drop` and the waker's `Drop` are user code: no borrow is live here.
    match action {
        Some(Action::DropOutput) => drop_slot(index),
        Some(Action::DropWaker(w)) => drop(w),
        Some(Action::DropLater(runtime_id)) => crate::rt2::schedule_wake(runtime_id, generation, index),
        Some(Action::Elsewhere) => leave_handle(runtime_uid, index, generation),
        None => {}
    }
}

/// The runtime with this uid, and index and generation of its handles that were dropped outside its `block_on`.
type LeftHandles = (u64, Vec<(u32, u32)>);

thread_local! {
    /// One entry for each live runtime of this thread. A handle and its runtime cannot leave the thread.
    static LEFT_HANDLES: RefCell<Vec<LeftHandles>> = const { RefCell::new(Vec::new()) };
}

/// Run `f` on what `uid` has in the list. `None` if the runtime is gone, or the thread is at its end.
fn with_left<R>(uid: u64, f: impl FnOnce(&mut Vec<(u32, u32)>) -> R) -> Option<R> {
    LEFT_HANDLES.try_with(|l| l.borrow_mut().iter_mut().find(|e| e.0 == uid).map(|e| f(&mut e.1))).ok().flatten()
}

pub(crate) fn expect_handles(uid: u64) {
    let _ = LEFT_HANDLES.try_with(|l| l.borrow_mut().push((uid, Vec::new())));
}

pub(crate) fn forget_handles(uid: u64) {
    let _ = LEFT_HANDLES.try_with(|l| l.borrow_mut().retain(|e| e.0 != uid));
}

/// The slab cannot be reached from here: the next `block_on` of that runtime drops the handle again.
#[cold]
fn leave_handle(uid: u64, index: u32, generation: u32) {
    with_left(uid, |left| left.push((index, generation)));
}

/// To be called inside `block_on`. One at a time: the `Drop` of an output is user code and may panic.
pub(crate) fn drop_handles(runtime_uid: u64) {
    while let Some((index, generation)) = with_left(runtime_uid, Vec::pop).flatten() {
        drop(JoinHandle::<()> { index, generation, runtime_uid, taken: false, _t: PhantomData });
    }
}

/// Spawn `fut` onto the current runtime. The child is queued; if its spawner
/// awaits the handle before anything else is queued, it runs inline instead.
pub fn spawn<F: Future + 'static>(fut: F) -> JoinHandle<F::Output> {
    crate::rt2::with_local(|local| {
        let runtime_uid = local.uid;
        let index = local.slab.alloc();
        let cell = local.slab.ptr_mut(index);
        let (generation, runtime_uid) = {
            let slot = local.slab.get_mut(index);
            // A free slot already has no join waker, no heap body, no boxed flags, and `detached`,
            // `queued` and `pending_free` false (`Slot::empty`, `free_slot`).
            debug_assert!(slot.join_waker.is_none() && slot.heap.is_null() && !slot.detached);
            debug_assert!(!slot.queued && !slot.pending_free && !slot.boxed_future && !slot.boxed_output);
            slot.state = ST_FUTURE;
            slot.vtable = Some(vtable::<F>());
            if fits_inline::<F>() {
                // SAFETY: inline storage is aligned and large enough for `F`.
                unsafe { ptr::write(ptr::addr_of_mut!((*cell).storage).cast::<F>(), fut) };
            } else {
                slot.boxed_future = true;
                // SAFETY: `F` does not fit inline; allocate a body for it.
                let p = unsafe { alloc_body::<F>() };
                slot.heap = p;
                // SAFETY: `p` is valid for `F`.
                unsafe { ptr::write(p.cast::<F>(), fut) };
            }
            (slot.generation, runtime_uid)
        };
        local.queue.push_fresh(&mut local.slab, index);
        JoinHandle { index, generation, runtime_uid, taken: false, _t: PhantomData }
    })
}

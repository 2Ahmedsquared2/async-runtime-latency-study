//! Task slab, join handles, and wakers for `rt2`.
//!
//! Slots live in a `Vec` that grows only when every slot is live and never
//! shrinks. Each slot holds the future, then the output, inline when the type
//! fits in [`INLINE_SIZE`] bytes and [`INLINE_ALIGN`]. A larger type is boxed
//! for that task only.

use std::alloc::{alloc, dealloc, Layout};
use std::future::Future;
use std::marker::PhantomData;
use std::mem::{align_of, size_of, MaybeUninit};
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
pub(crate) struct Storage(pub [MaybeUninit<u8>; INLINE_SIZE]);

/// Type-erased poll / drop for one concrete future type. The output is read
/// back by `JoinHandle<T>`, which knows `T`, so there is no vtable entry for it.
pub(crate) struct VTable {
    pub poll: unsafe fn(*mut Slot, &Waker) -> Poll<()>,
    pub drop_body: unsafe fn(*mut Slot),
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
///
/// Each slot is boxed so a growth of the `Vec` does not move a slot that is
/// being polled. The `Vec` itself is the free-list directory of those boxes.
#[allow(clippy::vec_box, reason = "each slot must keep its address while the Vec grows (see above)")]
pub(crate) struct Slab {
    slots: Vec<Box<Slot>>,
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

    pub(crate) fn ptr_mut(&mut self, index: u32) -> *mut Slot {
        &mut *self.slots[usize::try_from(index).expect("slot index")]
    }

    /// Take a free slot, growing the `Vec` by doubling when none remain.
    pub(crate) fn alloc(&mut self) -> u32 {
        if let Some(i) = self.free.pop() {
            return i;
        }
        let i = self.slots.len();
        self.slots.push(Box::new(Slot::empty()));
        u32::try_from(i).expect("slab index fits in u32")
    }

    pub(crate) fn free_slot(&mut self, index: u32) {
        let slot = self.get_mut(index);
        debug_assert_eq!(slot.state, ST_EMPTY);
        // `drop_body_f` and `take_output` already cleared the join waker,
        // vtable, heap and boxed flags when the state went to EMPTY.
        debug_assert!(slot.join_waker.is_none() && slot.vtable.is_none() && slot.heap.is_null());
        debug_assert!(!slot.boxed_future && !slot.boxed_output);
        slot.generation = slot.generation.wrapping_add(1) & GEN_MASK;
        slot.queued = false;
        slot.detached = false;
        self.free.push(index);
    }

    pub(crate) fn live_indices(&self) -> Vec<u32> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                if s.state != ST_EMPTY {
                    Some(u32::try_from(i).expect("slot index"))
                } else {
                    None
                }
            })
            .collect()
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

unsafe fn poll_f<F: Future + 'static>(slot: *mut Slot, waker: &Waker) -> Poll<()> {
    // SAFETY: the owner holds the slot exclusively; `slot` is a live slab entry
    // whose body is a pinned `F` written by `spawn`.
    let slot = unsafe { &mut *slot };
    let fut = slot.body_ptr().cast::<F>();
    let mut cx = Context::from_waker(waker);
    // SAFETY: `fut` points at the live `F` in this slot; we pin it in place and
    // poll it. The slot is not moved for the lifetime of the runtime.
    let poll = unsafe { Pin::new_unchecked(&mut *fut).poll(&mut cx) };
    match poll {
        Poll::Pending => Poll::Pending,
        Poll::Ready(val) => {
            // SAFETY: poll returned Ready, so `F` is still initialized and must
            // be dropped before the same storage is reused for `F::Output`.
            unsafe { ptr::drop_in_place(fut) };
            if slot.boxed_future {
                // SAFETY: `heap` was allocated by `alloc_body::<F>` and `F` has
                // just been dropped in place.
                unsafe { dealloc_body::<F>(slot.heap) };
                slot.heap = ptr::null_mut();
                slot.boxed_future = false;
            }
            if fits_inline::<F::Output>() {
                slot.boxed_output = false;
                slot.heap = ptr::null_mut();
                // SAFETY: inline storage is aligned to `INLINE_ALIGN` and large
                // enough for `F::Output`; the future has been dropped.
                unsafe { ptr::write(slot.storage.0.as_mut_ptr().cast::<F::Output>(), val) };
            } else {
                slot.boxed_output = true;
                // SAFETY: `F::Output` does not fit inline, so we allocate a
                // fresh body for it.
                let p = unsafe { alloc_body::<F::Output>() };
                slot.heap = p;
                // SAFETY: `p` is valid for `F::Output`.
                unsafe { ptr::write(p.cast::<F::Output>(), val) };
            }
            slot.state = ST_OUTPUT;
            Poll::Ready(())
        }
    }
}

unsafe fn drop_body_f<F: Future + 'static>(slot: *mut Slot) {
    // SAFETY: owner-exclusive slot; state tells us whether the body is `F` or `F::Output`.
    let slot = unsafe { &mut *slot };
    match slot.state {
        ST_FUTURE => {
            let fut = slot.body_ptr().cast::<F>();
            // SAFETY: state is FUTURE, so the body is a live `F`.
            unsafe { ptr::drop_in_place(fut) };
            if slot.boxed_future {
                // SAFETY: heap holds the `F` allocation; the value is dropped.
                unsafe { dealloc_body::<F>(slot.heap) };
            }
        }
        ST_OUTPUT => {
            let out = slot.body_ptr().cast::<F::Output>();
            // SAFETY: state is OUTPUT, so the body is a live `F::Output`.
            unsafe { ptr::drop_in_place(out) };
            if slot.boxed_output {
                // SAFETY: heap holds the output allocation; the value is dropped.
                unsafe { dealloc_body::<F::Output>(slot.heap) };
            }
        }
        _ => {}
    }
    slot.heap = ptr::null_mut();
    slot.boxed_future = false;
    slot.boxed_output = false;
    slot.state = ST_EMPTY;
    slot.vtable = None;
    slot.join_waker = None;
}

unsafe fn take_output<T>(slot: *mut Slot, dst: *mut ()) {
    // SAFETY: owner-exclusive slot in ST_OUTPUT holding a `T`.
    let slot = unsafe { &mut *slot };
    let src = slot.body_ptr().cast::<T>();
    // SAFETY: `src` is a live `T` and `dst` is a valid write for `T` provided
    // by `JoinHandle::poll`.
    unsafe {
        ptr::write(dst.cast::<T>(), ptr::read(src));
    }
    if slot.boxed_output {
        // SAFETY: the value was moved out; free the heap body without dropping.
        unsafe { dealloc_body::<T>(slot.heap) };
    }
    slot.heap = ptr::null_mut();
    slot.boxed_output = false;
    slot.state = ST_EMPTY;
    slot.vtable = None;
    slot.join_waker = None;
}

/// Poll a live slot. Returns true if the future completed on this poll.
///
/// Does not hold a `Local` borrow across the future poll: the future may
/// `spawn` or wake, which re-enters the runtime.
pub(crate) fn poll_slot(index: u32, runtime_id: u8) -> bool {
    let (generation, state, vtable, slot_ptr) = crate::rt2::with_local(|local| {
        let generation = local.slab.get(index).generation;
        let state = local.slab.get(index).state;
        let vtable = local.slab.get(index).vtable;
        (generation, state, vtable, local.slab.ptr_mut(index))
    });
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
            crate::rt2::with_local(|local| drop_slot(&mut local.slab, index));
        } else if let Some(w) = join_waker {
            w.wake();
        }
        true
    } else {
        false
    }
}

/// Drop a live task exactly once: future or unread output.
pub(crate) fn drop_slot(slab: &mut Slab, index: u32) {
    let slot_ptr = ptr::from_mut(slab.get_mut(index));
    // SAFETY: owner-exclusive; vtable matches the stored body.
    let state = unsafe { (*slot_ptr).state };
    if state == ST_EMPTY {
        return;
    }
    // SAFETY: live slot has a vtable.
    let vtable = unsafe { (*slot_ptr).vtable.expect("live task has a vtable") };
    // SAFETY: drop_body drops the future or the output according to state.
    unsafe { (vtable.drop_body)(slot_ptr) };
    slab.free_slot(index);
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
pub struct JoinHandle<T> {
    index: u32,
    generation: u32,
    taken: bool,
    _t: PhantomData<T>,
}

// The output lives in the slab slot, never inside the handle, so moving the handle moves no `T`.
impl<T> Unpin for JoinHandle<T> {}

/// Deepest chain of children run inline inside one another. Beyond it the
/// child goes through the run queue, so recursive spawn+await cannot use the
/// stack without bound.
const MAX_INLINE_DEPTH: u32 = 64;

impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let this = self.get_mut();
        let local_ptr = crate::rt2::local_ptr();
        // SAFETY: `local_ptr` is the live owner-thread `Local`. Every reference
        // made from it below ends before the child is polled, because the child
        // may re-enter the runtime.
        let local = unsafe { &mut *local_ptr };
        let slot = local.slab.get_mut(this.index);
        if slot.generation != this.generation {
            panic!("rt2: JoinHandle polled after its slot was reused");
        }
        if slot.state == ST_FUTURE
            && local.inline_depth < MAX_INLINE_DEPTH
            && local.queue.take_fresh(&mut local.slab, this.index)
        {
            // The child was spawned last and has not run: run it now, here,
            // instead of queueing it, leaving this poll and coming back.
            let vtable = local.slab.get(this.index).vtable.expect("live task has a vtable");
            let slot_ptr = local.slab.ptr_mut(this.index);
            let waker = waker_for(local.runtime_id, this.generation, this.index);
            local.inline_depth += 1;
            // SAFETY: the slot is live and its vtable matches its body; the
            // slab never moves a slot. The `&mut Local` above is not used
            // across this call.
            let _ = unsafe { (vtable.poll)(slot_ptr, &waker) };
            // SAFETY: as above; a fresh reference after the child re-entered.
            unsafe { &mut *local_ptr }.inline_depth -= 1;
        }
        // SAFETY: as above; a fresh reference after any inline poll.
        let local = unsafe { &mut *local_ptr };
        let slot = local.slab.get_mut(this.index);
        if slot.state == ST_OUTPUT {
            let mut out = MaybeUninit::<T>::uninit();
            let slot_ptr = ptr::from_mut(slot);
            // SAFETY: the slot holds `T` in ST_OUTPUT; `out` is a valid write for `T`.
            unsafe { take_output::<T>(slot_ptr, out.as_mut_ptr().cast()) };
            local.slab.free_slot(this.index);
            this.taken = true;
            // SAFETY: take_output wrote a live `T` into `out`.
            Poll::Ready(unsafe { out.assume_init() })
        } else if slot.state == ST_FUTURE {
            slot.join_waker = Some(cx.waker().clone());
            Poll::Pending
        } else {
            panic!("rt2: JoinHandle polled an empty slot");
        }
    }
}

impl<T> Drop for JoinHandle<T> {
    fn drop(&mut self) {
        if self.taken {
            return;
        }
        crate::rt2::with_local_if_present(|local| {
            if usize::try_from(self.index).ok().filter(|&i| i < local.slab.capacity()).is_none() {
                return;
            }
            let slot = local.slab.get_mut(self.index);
            if slot.generation != self.generation {
                return;
            }
            if slot.state == ST_OUTPUT {
                task_drop_and_free(local, self.index);
            } else if slot.state == ST_FUTURE {
                slot.detached = true;
                slot.join_waker = None;
            }
        });
    }
}

fn task_drop_and_free(local: &mut crate::rt2::Local, index: u32) {
    drop_slot(&mut local.slab, index);
}

/// Spawn `fut` onto the current runtime. The child is queued; if its spawner
/// awaits the handle before anything else is queued, it runs inline instead.
pub fn spawn<F: Future + 'static>(fut: F) -> JoinHandle<F::Output> {
    crate::rt2::with_local(|local| {
        let index = local.slab.alloc();
        let generation = {
            let slot = local.slab.get_mut(index);
            // A free slot already has no join waker, no heap body, no boxed
            // flags, `detached` and `queued` false (`Slot::empty`, `free_slot`).
            debug_assert!(slot.join_waker.is_none() && slot.heap.is_null() && !slot.detached && !slot.queued);
            slot.state = ST_FUTURE;
            slot.vtable = Some(vtable::<F>());
            if fits_inline::<F>() {
                // SAFETY: inline storage is aligned and large enough for `F`.
                unsafe { ptr::write(slot.storage.0.as_mut_ptr().cast::<F>(), fut) };
            } else {
                slot.boxed_future = true;
                // SAFETY: `F` does not fit inline; allocate a body for it.
                let p = unsafe { alloc_body::<F>() };
                slot.heap = p;
                // SAFETY: `p` is valid for `F`.
                unsafe { ptr::write(p.cast::<F>(), fut) };
            }
            slot.generation
        };
        local.queue.push_fresh(&mut local.slab, index);
        JoinHandle { index, generation, taken: false, _t: PhantomData }
    })
}

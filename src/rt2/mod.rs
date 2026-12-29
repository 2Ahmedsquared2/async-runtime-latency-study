//! `rt2`: single-threaded, thread-per-core executor. See `docs/rt2.md`.

mod backoff;
mod channel;
mod combine;
#[cfg(feature = "rt2-dns")]
mod dns;
#[cfg(feature = "rt2-hyper")]
pub mod hyper_io;
mod net;
mod shutdown;
mod task;
mod timer;
#[cfg(test)]
mod fair_tests;
#[cfg(test)]
mod wake_tests;

use std::cell::{Cell, RefCell, UnsafeCell};
use std::future::Future;
use std::io::Write;
#[cfg(target_os = "linux")]
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::pin::Pin;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use task::{drop_slot, poll_slot, waker_for, Slab, MAIN, NIL};

pub use backoff::Backoff;
pub use channel::{channel, Receiver, Sender, TrySendError};
pub use combine::{join, join_all, select, timeout, timeout_at, Either, Elapsed, Join, Select, Timeout};
#[cfg(feature = "rt2-dns")]
pub use dns::Resolver;
pub use net::{TcpListener, TcpStream};
#[cfg(feature = "rt2-io")]
pub use net::std_io::{ReadHalf, ReuniteError, WriteHalf};
pub use shutdown::{Shutdown, Wait};
pub use task::{spawn, JoinHandle};
pub use timer::{sleep, sleep_until, Sleep};

const MAX_RUNTIMES: usize = 256;
const INBOX_CAP: usize = 65_536;
/// Most tasks polled, and most timers fired, in one trip of the loop; fewer tasks if they make many socket calls.
/// Also the units of work after which the loop
/// looks at the sockets, whatever kept it from being idle.
const POLLS_PER_TURN: usize = 64;
/// Most remote wakes taken from the inbox in one trip. Taking one is much cheaper than a poll: 16 count as one unit.
const INBOX_PER_TURN: usize = 1024;

/// Idle policy for [`Runtime::block_on`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Idle {
    /// Never sleep: spin on the ready flag, the next deadline and the sockets.
    #[default]
    NeverPark,
    /// Park on eventfd + timerfd + `epoll_wait` (Linux).
    Park,
    /// Park until `deadline - prewake_us`, then spin.
    Prewake,
}

/// Default pre-wake guard: 300 µs, above a typical idle-state exit.
pub const DEFAULT_PREWAKE_US: u64 = 300;
/// Inclusive bounds for the `prewake_us` knob.
pub const PREWAKE_US_MIN: u64 = 1;
pub const PREWAKE_US_MAX: u64 = 100_000;
/// Sockets a spinning runtime reads directly before it changes to epoll.
pub const DEFAULT_DIRECT_SOCKETS: usize = 8;

/// Runtime settings. Defaults match the harness arm with no `ARL_KNOBS`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub idle: Idle,
    pub pin_core: Option<usize>,
    pub prewake_us: u64,
    /// `NeverPark` only: with at most this many sockets open, a waiting task's call is simply made again on
    /// every idle turn. One socket more and the runtime uses epoll from then on.
    pub direct_sockets: usize,
    /// Take all that a socket holds with one call, up to 32 KB more than the task asked for. On by default. Each write
    /// is still a call of its own.
    pub read_ahead: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { idle: Idle::NeverPark, pin_core: None, prewake_us: DEFAULT_PREWAKE_US, direct_sockets: DEFAULT_DIRECT_SOCKETS, read_ahead: true }
    }
}

/// Owner-only executor state. Not `Sync`: only the runtime thread touches it.
pub(crate) struct Local {
    pub slab: Slab,
    pub queue: LocalQueue,
    pub runtime_id: u8,
    /// Never reused, unlike `runtime_id`; `JoinHandle` checks it.
    pub uid: u64,
    pub poll_main: bool,
    pub timers: timer::Timers,
    /// Shared with every socket, which must be able to leave it when it is dropped after or outside `block_on`.
    pub io: Rc<net::Io>,
    /// Nesting depth of children run inline from `JoinHandle::poll`.
    pub inline_depth: u32,
    /// Where the stack was when `block_on` began.
    pub stack_base: usize,
}

thread_local! {
    /// Null outside `block_on`. A `Cell` of a raw pointer: no borrow flag, no destructor.
    static CURRENT: Cell<*mut Local> = const { Cell::new(ptr::null_mut()) };
    static IS_OWNER: Cell<bool> = const { Cell::new(false) };
    static OWNER_ID: Cell<u8> = const { Cell::new(0) };
}

#[inline]
pub(crate) fn local_ptr() -> *mut Local {
    let p = CURRENT.with(Cell::get);
    assert!(!p.is_null(), "rt2: not inside Runtime::block_on");
    p
}

#[inline]
pub(crate) fn local_ptr_if_present() -> Option<*mut Local> {
    let p = CURRENT.with(Cell::get);
    if p.is_null() {
        None
    } else {
        Some(p)
    }
}

/// Run `f` with exclusive access to `Local`. Callers must not poll a future
/// or wake a task while the borrow is live: those paths re-enter this function.
pub(crate) fn with_local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    let ptr = local_ptr();
    // SAFETY: `ptr` was stored by `block_on` on this thread and stays valid
    // until the `Runtime` is dropped. The owner is the only mutator of `Local`.
    // The borrow ends before `f` returns, so a later re-entry is a fresh borrow.
    f(unsafe { &mut *ptr })
}

pub(crate) fn with_local_if_present<R>(f: impl FnOnce(&mut Local) -> R) -> Option<R> {
    let ptr = local_ptr_if_present()?;
    // SAFETY: same as `with_local`; the pointer is live while TLS is set.
    Some(f(unsafe { &mut *ptr }))
}

/// Shared state reachable from a waker on any thread.
struct Shared {
    inbox: Inbox,
    ready: ReadyFlag,
    parked: AtomicBool,
    /// Set by a remote wake that found the inbox full. The owner then re-queues every live task. No cell of the inbox
    /// carries what such a thread wrote before its wake, only this flag and `ready` do.
    overflow: ReadyFlag,
    idle: Idle,
    /// The eventfd that ends a park. Registered edge-triggered, so every write is a new edge and nothing reads it.
    #[cfg(target_os = "linux")]
    efd: Option<OwnedFd>,
    #[cfg(not(target_os = "linux"))]
    owner_thread: std::thread::Thread,
}

/// One registry entry. `inflight` counts remote wakers that may still touch `ptr`'s target:
/// `Runtime::drop` nulls `ptr`, waits for `inflight` to reach zero, and only then frees `Shared`.
struct Entry {
    ptr: AtomicPtr<Shared>,
    inflight: AtomicUsize,
}

static REGISTRY: [Entry; MAX_RUNTIMES] =
    [const { Entry { ptr: AtomicPtr::new(ptr::null_mut()), inflight: AtomicUsize::new(0) } }; MAX_RUNTIMES];
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
static NEXT_UID: AtomicU64 = AtomicU64::new(1);

fn register(shared: *const Shared) -> u8 {
    for _ in 0..MAX_RUNTIMES {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed) % MAX_RUNTIMES;
        if id == 0 {
            continue;
        }
        let slot = &REGISTRY[id].ptr;
        if slot.compare_exchange(ptr::null_mut(), shared.cast_mut(), Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return u8::try_from(id).expect("runtime id");
        }
    }
    panic!("rt2: too many concurrent runtimes");
}

/// Remove the runtime from the registry, then wait until no remote waker is inside
/// `with_shared` for this id. After this returns nothing can reach `Shared` through the registry.
fn unregister(id: u8) {
    let entry = &REGISTRY[usize::from(id)];
    entry.ptr.swap(ptr::null_mut(), Ordering::SeqCst);
    while entry.inflight.load(Ordering::SeqCst) != 0 {
        std::hint::spin_loop();
    }
}

/// Run `f` on the runtime's `Shared` if it is still registered. The in-flight count is raised
/// before the pointer is read (both SeqCst), so either this call sees null or `unregister` sees
/// the count and waits for `f` to finish. `f` must not block.
fn with_shared(id: u8, f: impl FnOnce(&Shared)) {
    let entry = &REGISTRY[usize::from(id)];
    entry.inflight.fetch_add(1, Ordering::SeqCst);
    let p = entry.ptr.load(Ordering::SeqCst);
    if !p.is_null() {
        // SAFETY: `p` came from `register` for a `Shared` that `Runtime` keeps alive until after
        // `unregister` returns, and `unregister` returns only once `inflight` is zero. We hold a
        // count, so the target is live until the decrement below.
        f(unsafe { &*p });
    }
    entry.inflight.fetch_sub(1, Ordering::SeqCst);
}

/// One executor, owned by the thread that calls [`Runtime::block_on`].
pub struct Runtime {
    cfg: Config,
    local: RefCell<Local>,
    shared: Arc<Shared>,
    parks: Cell<u64>,
    #[cfg(target_os = "linux")]
    tfd: Option<OwnedFd>,
    /// The deadline the timerfd is set to, if it has not fired yet.
    #[cfg(target_os = "linux")]
    armed: Cell<Option<Instant>>,
}

impl Runtime {
    pub fn new() -> Self {
        Self::with_config(Config::default())
    }

    /// Like [`Runtime::with_config`], but a failed core pin is an `Err`, not a panic.
    pub fn try_with_config(cfg: Config) -> Result<Self, String> {
        if let Some(core) = cfg.pin_core {
            // `core_affinity` aborts the process on an id outside the CPU set, so check first.
            let known = core_affinity::get_core_ids().is_some_and(|ids| ids.iter().any(|c| c.id == core));
            if !known {
                return Err(format!("core {core} is not in this process's CPU set; refusing to run"));
            }
            if !core_affinity::set_for_current(core_affinity::CoreId { id: core }) {
                return Err(format!("pinning to core {core} failed; refusing to run"));
            }
        }
        Ok(Self::build(cfg))
    }

    /// Panics if `cfg.pin_core` cannot be applied. The harness arm uses `try_with_config`.
    pub fn with_config(cfg: Config) -> Self {
        Self::try_with_config(cfg).unwrap_or_else(|e| panic!("rt2: {e}"))
    }

    fn build(cfg: Config) -> Self {
        #[cfg(target_os = "linux")]
        let (epoll, efd, tfd) = if idle_parks(cfg.idle) {
            let (epoll, efd, tfd) = open_parker().unwrap_or_else(|e| panic!("rt2: epoll, eventfd or timerfd: {e}"));
            (Some(epoll), Some(efd), Some(tfd))
        } else {
            (None, None, None)
        };
        #[cfg(not(target_os = "linux"))]
        let epoll = None;
        let shared = Arc::new(Shared {
            inbox: Inbox::new(INBOX_CAP),
            ready: ReadyFlag::new(),
            parked: AtomicBool::new(false),
            overflow: ReadyFlag::new(),
            idle: cfg.idle,
            #[cfg(target_os = "linux")]
            efd,
            #[cfg(not(target_os = "linux"))]
            owner_thread: std::thread::current(),
        });
        let runtime_id = register(Arc::as_ptr(&shared));
        let uid = NEXT_UID.fetch_add(1, Ordering::Relaxed);
        task::expect_handles(uid);
        let io = Rc::new(net::Io::new(uid, cfg.direct_sockets, cfg.read_ahead, epoll));
        Runtime {
            cfg,
            local: RefCell::new(Local {
                slab: Slab::new(),
                queue: LocalQueue::new(),
                runtime_id,
                uid,
                poll_main: false,
                timers: timer::Timers::new(),
                io,
                inline_depth: 0,
                stack_base: 0,
            }),
            shared,
            parks: Cell::new(0),
            #[cfg(target_os = "linux")]
            tfd,
            #[cfg(target_os = "linux")]
            armed: Cell::new(None),
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Times this runtime went to sleep in the kernel.
    pub fn parks(&self) -> u64 {
        self.parks.get()
    }

    pub fn block_on<F: Future>(&self, f: F) -> F::Output {
        let mut guard = self.local.borrow_mut();
        let local_ptr: *mut Local = &mut *guard;
        // Restore what was current before on every exit (return or panic), so a
        // nested `block_on` hands back its outer runtime and nothing keeps a
        // pointer to a `Runtime` that may move afterwards.
        struct Reset {
            current: *mut Local,
            is_owner: bool,
            owner_id: u8,
        }
        impl Drop for Reset {
            fn drop(&mut self) {
                CURRENT.with(|c| c.set(self.current));
                IS_OWNER.with(|o| o.set(self.is_owner));
                OWNER_ID.with(|o| o.set(self.owner_id));
            }
        }
        let _reset = Reset {
            current: CURRENT.with(Cell::get),
            is_owner: IS_OWNER.with(Cell::get),
            owner_id: OWNER_ID.with(Cell::get),
        };
        CURRENT.with(|c| c.set(local_ptr));
        let runtime_id = with_local(|l| l.runtime_id);
        IS_OWNER.with(|o| o.set(true));
        OWNER_ID.with(|o| o.set(runtime_id));
        // `guard` stays live so `Local` is not borrowed through the `RefCell`
        // again; the loop talks to `Local` only through the TLS pointer.
        let _guard = &guard;
        with_local(|l| {
            l.poll_main = true;
            l.stack_base = task::stack_now();
            // A panic may have left the last `block_on` in the middle of a trip.
            l.queue.end_trip(&mut l.slab);
        });
        task::drop_handles(with_local(|l| l.uid));
        let mut f = std::pin::pin!(f);
        let main_waker = waker_for(runtime_id, 0, MAIN);
        let io = with_local(|l| l.io.clone());
        // Units of work since the last look at the sockets.
        let mut since_look = 0;
        loop {
            // Each kind of work has a bounded share of a trip, so none of them can shut out the others.
            let drained = self.drain_inbox();
            let fired = fire_timers();
            let mut polled = 0;
            while polled < POLLS_PER_TURN {
                let Some(index) = with_local(|l| l.queue.pop(&mut l.slab)) else { break };
                poll_slot(index, runtime_id);
                polled += 1 + io.end_of_poll();
            }
            // A task that woke itself waits for the next trip, so the main future has its turn first.
            with_local(|l| l.queue.end_trip(&mut l.slab));
            if with_local(|l| std::mem::take(&mut l.poll_main)) {
                let mut cx = Context::from_waker(&main_waker);
                let done = f.as_mut().poll(&mut cx);
                polled += 1 + io.end_of_poll();
                if let Poll::Ready(v) = done {
                    return v;
                }
            }
            // Counted before it is known whether there is more to do: a deadline that is always due or a flag that is
            // always set brings the loop round without a wait, and so without a look. A trip counts even if it did nothing.
            since_look += polled + fired + drained / 16 + 1;
            if since_look >= POLLS_PER_TURN {
                since_look = 0;
                io.poll_now();
            }
            let idle = drained < INBOX_PER_TURN && with_local(|l| l.queue.is_empty() && !l.poll_main);
            // The flag may be left over from a wake that `drain_inbox` already took: one more turn, no harm.
            if idle && !self.shared.ready.take() && self.wait(&io) {
                since_look = 0;
            }
        }
    }

    /// Nothing to run: spin or sleep until a wake, a deadline or a socket gives a reason to look again.
    /// True if it looked at the sockets.
    fn wait(&self, io: &net::Io) -> bool {
        let next = next_deadline();
        let park_until = match self.cfg.idle {
            Idle::NeverPark => return self.spin(io),
            Idle::Park => next,
            Idle::Prewake => match next {
                None => None,
                Some(d) => {
                    let guard = Duration::from_micros(self.cfg.prewake_us);
                    if d.saturating_duration_since(Instant::now()) <= guard {
                        return self.spin(io);
                    }
                    d.checked_sub(guard)
                }
            },
        };
        if !cfg!(target_os = "linux") && io.has_waiters() {
            // No epoll here, so a sleep would miss the sockets.
            return self.spin(io);
        }
        self.shared.parked.store(true, Ordering::SeqCst);
        let sleeps = !self.shared.ready.load() && !timer_due();
        if sleeps {
            self.park(io, park_until);
            self.parks.set(self.parks.get() + 1);
        }
        self.shared.parked.store(false, Ordering::SeqCst);
        sleeps
    }

    /// A remote wake sets `ready` last, so that one flag covers the inbox and the overflow flag too.
    fn spin(&self, io: &net::Io) -> bool {
        let mut looked = false;
        while !self.shared.ready.load() && !timer_due() {
            looked = true;
            if io.poll_now() {
                break;
            }
            std::hint::spin_loop();
        }
        looked
    }

    #[cfg(target_os = "linux")]
    fn park(&self, io: &net::Io, until: Option<Instant>) {
        // With no deadline an old setting may still fire: one turn for nothing, cheaper than a syscall to clear it.
        if until.is_some() && self.armed.get() != until {
            let tfd = self.tfd.as_ref().expect("a parking runtime has a timerfd");
            arm_timerfd(tfd, until.expect("checked"));
            self.armed.set(until);
        }
        if io.epoll_wait(-1).timer {
            self.armed.set(None);
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[allow(clippy::unused_self, reason = "same signature as on Linux")]
    fn park(&self, _io: &net::Io, until: Option<Instant>) {
        match until {
            Some(d) => std::thread::park_timeout(d.saturating_duration_since(Instant::now())),
            None => std::thread::park(),
        }
    }

    /// Queue the tasks that other threads woke, at most `INBOX_PER_TURN` of them. Returns how many it took.
    fn drain_inbox(&self) -> usize {
        // Take the flag before draining: a wake dropped after this swap sets it again and
        // `ready`, so the next pass sees it. Everything dropped before it is covered below.
        let overflowed = self.shared.overflow.load() && self.shared.overflow.take();
        let mut taken = 0;
        while taken < INBOX_PER_TURN {
            let Some(v) = self.shared.inbox.pop() else { break };
            taken += 1;
            let (generation, index) = unpack_inbox(v);
            with_local(|local| {
                if index == MAIN {
                    local.poll_main = true;
                    return;
                }
                if usize::try_from(index).ok().filter(|&i| i < local.slab.capacity()).is_none() {
                    return;
                }
                let slot = local.slab.get(index);
                if slot.generation != generation || slot.state != task::ST_FUTURE {
                    return;
                }
                local.queue.push(&mut local.slab, index);
            });
        }
        if overflowed {
            // Some wakes were dropped on a full inbox. Poll everything that could be waiting;
            // a spurious poll of a pending future is allowed.
            with_local(|local| {
                for index in local.slab.live_indices() {
                    if local.slab.get(index).state == task::ST_FUTURE {
                        local.queue.push(&mut local.slab, index);
                    }
                }
                local.poll_main = true;
            });
        }
        taken
    }
}

/// Takes the thread and the registry entry back from a runtime that is being dropped. In a `Drop`, so that no unwind
/// out of the teardown can leave either of them pointing at freed memory.
struct EndTeardown {
    runtime_id: u8,
    current: *mut Local,
    is_owner: bool,
    owner_id: u8,
}

impl Drop for EndTeardown {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.current));
        IS_OWNER.with(|o| o.set(self.is_owner));
        OWNER_ID.with(|o| o.set(self.owner_id));
        // Remote wakers are done with `Shared` when this returns, so its eventfd may close with it.
        unregister(self.runtime_id);
    }
}

type Payload = Box<dyn std::any::Any + Send>;

/// How often `Runtime::drop` drops what is live. Each round after the first is for tasks that a `Drop` of the round
/// before has spawned.
const DROP_ROUNDS: usize = 16;

/// Drop the payload of a panic that nobody will see. Its `Drop` is user code and may panic too; that second payload is
/// leaked, because its own `Drop` may do the same again.
fn discard(p: Payload) {
    if let Err(again) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(p))) {
        std::mem::forget(again);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let mut local = self.local.borrow_mut();
        let runtime_id = local.runtime_id;
        task::forget_handles(local.uid);
        // From here until `CURRENT` is restored, `Local` is reached only through this raw
        // pointer: a task's `Drop` re-enters the runtime through `CURRENT`, and a live `&mut`
        // from the `RefMut` would alias it.
        let local_ptr: *mut Local = &mut *local;
        // The owner flags must name this runtime too, or a teardown `Drop` that wakes a task of an
        // enclosing runtime takes the owner path into this runtime's slab and the wake is lost.
        let end = EndTeardown {
            runtime_id,
            current: CURRENT.with(|c| c.replace(local_ptr)),
            is_owner: IS_OWNER.with(|o| o.replace(true)),
            owner_id: OWNER_ID.with(|o| o.replace(runtime_id)),
        };
        // A task whose `Drop` panics must not stop the others from being dropped or leave the
        // registry entry and the thread-local pointing at this runtime: finish, then re-raise.
        let mut first_panic: Option<Payload> = None;
        // A `Drop` may spawn a task, so repeat until nothing is live, but not for ever.
        for round in 0.. {
            let live = with_local(|l| l.slab.live_indices());
            if live.is_empty() {
                break;
            }
            if round == DROP_ROUNDS {
                let (n, s) = (live.len(), if live.len() == 1 { "" } else { "s" });
                // Not `eprintln`, which panics when stderr is closed.
                let _ = writeln!(std::io::stderr(), "rt2: {n} task{s} left after {DROP_ROUNDS} rounds of drops, each spawned by the Drop of another: leaked");
                break;
            }
            for index in live {
                let r = std::panic::catch_unwind(|| drop_slot(index));
                if let Err(p) = r {
                    if first_panic.is_none() {
                        first_panic = Some(p);
                    } else {
                        discard(p);
                    }
                }
            }
        }
        drop(end);
        if let Some(p) = first_panic {
            if std::thread::panicking() {
                // Re-raising while already unwinding would abort; the panic that is under way is the one that counts.
                discard(p);
            } else {
                std::panic::resume_unwind(p);
            }
        }
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn idle_parks(idle: Idle) -> bool {
    matches!(idle, Idle::Park | Idle::Prewake)
}

fn next_deadline() -> Option<Instant> {
    with_local(|l| l.timers.next_deadline())
}

fn timer_due() -> bool {
    next_deadline().is_some_and(|d| Instant::now() >= d)
}

/// Wake the tasks whose deadline has passed, earliest first and at most `POLLS_PER_TURN` of them. Reads the clock
/// only if a timer is set. Returns how many it woke; those left over are still due on the next trip.
fn fire_timers() -> usize {
    if next_deadline().is_none() {
        return 0;
    }
    let now = Instant::now();
    let mut fired = 0;
    while fired < POLLS_PER_TURN {
        let Some(w) = with_local(|l| l.timers.pop_due(now)) else { break };
        fired += 1;
        w.wake();
    }
    fired
}

#[cfg(target_os = "linux")]
fn owned(fd: i32) -> std::io::Result<OwnedFd> {
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the caller passes the result of a syscall that made this descriptor; nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// The epoll fd of a parking runtime, with the eventfd and the timerfd already in it.
#[cfg(target_os = "linux")]
fn open_parker() -> std::io::Result<(OwnedFd, OwnedFd, OwnedFd)> {
    let epoll = net::epoll_create()?;
    // SAFETY: plain syscalls that return a new descriptor or -1.
    let efd = owned(unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) })?;
    // SAFETY: as above.
    let tfd = owned(unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC) })?;
    net::epoll_add(epoll.as_raw_fd(), efd.as_raw_fd(), libc::EPOLLIN, net::TOKEN_WAKE)?;
    net::epoll_add(epoll.as_raw_fd(), tfd.as_raw_fd(), libc::EPOLLIN, net::TOKEN_TIMER)?;
    Ok((epoll, efd, tfd))
}

#[cfg(target_os = "linux")]
fn arm_timerfd(tfd: &OwnedFd, deadline: Instant) {
    let its = libc::itimerspec {
        it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
        it_value: instant_to_monotonic(deadline),
    };
    // SAFETY: `tfd` is a live timerfd on CLOCK_MONOTONIC and `its` a live itimerspec.
    let rc = unsafe { libc::timerfd_settime(tfd.as_raw_fd(), libc::TFD_TIMER_ABSTIME, &its, ptr::null_mut()) };
    assert_eq!(rc, 0, "rt2: timerfd_settime: {}", std::io::Error::last_os_error());
}

/// `Instant` does not give out its number, so go through the distance from now. `Instant` is read first: the
/// time between the two reads then makes the result late by some nanoseconds, never early.
#[cfg(target_os = "linux")]
fn instant_to_monotonic(deadline: Instant) -> libc::timespec {
    let wait = deadline.saturating_duration_since(Instant::now());
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes one timespec.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    assert_eq!(rc, 0, "rt2: clock_gettime: {}", std::io::Error::last_os_error());
    let nsec = now.tv_nsec + libc::c_long::from(wait.subsec_nanos().cast_signed());
    let secs = libc::time_t::try_from(wait.as_secs()).unwrap_or(libc::time_t::MAX);
    libc::timespec {
        tv_sec: now.tv_sec.saturating_add(secs).saturating_add(nsec / 1_000_000_000),
        tv_nsec: nsec % 1_000_000_000,
    }
}

#[cfg(target_os = "linux")]
fn notify_parker(shared: &Shared) {
    let Some(efd) = &shared.efd else { return };
    let one = 1u64;
    // SAFETY: writes 8 bytes from a live `u64` into a live eventfd.
    let r = unsafe { libc::write(efd.as_raw_fd(), ptr::from_ref(&one).cast(), 8) };
    if r < 0 {
        eprintln!("rt2: eventfd write: {}", std::io::Error::last_os_error());
        std::process::exit(2);
    }
}

#[cfg(not(target_os = "linux"))]
fn notify_parker(shared: &Shared) {
    shared.owner_thread.unpark();
}

/// Intrusive FIFO of slot indices. Links live in the slots; no heap node, no lock.
///
/// `fresh` is a one-entry cache of the queue's tail: the task `spawn` just
/// added. It counts as queued (its `queued` flag is set, so `Slab::release`
/// marks it `pending_free` rather than freeing it) and keeps its FIFO place
/// (any later push moves it into the list first), but its spawner can claim it
/// back in O(1) with [`LocalQueue::take_fresh`] and run it inline when it
/// awaits the handle.
///
/// `later` is a second list through the same links: the tasks that woke themselves in this trip of the loop. They are
/// queued like the others, each in one of the two lists, and `end_trip` joins them to the end of the first one. So a
/// task that another one wakes can run in the same trip, and one that wakes itself runs once a trip. That one is put off by
/// at most the rest of this trip and one poll of each task that is still queued at its end, whoever wakes those again.
pub(crate) struct LocalQueue {
    head: u32,
    tail: u32,
    fresh: u32,
    later_head: u32,
    later_tail: u32,
    /// The task that is being polled, `NIL` outside the part of a trip that polls tasks: `later` is empty there. Neither
    /// holds after a panic has left `block_on`, until the next `block_on` or the drop of the runtime.
    running: u32,
}

impl LocalQueue {
    pub(crate) fn new() -> Self {
        LocalQueue { head: NIL, tail: NIL, fresh: NIL, later_head: NIL, later_tail: NIL, running: NIL }
    }

    /// To be asked between trips, when nothing waits in `later`.
    pub(crate) fn is_empty(&self) -> bool {
        debug_assert!(self.later_head == NIL && self.running == NIL);
        self.head == NIL && self.fresh == NIL
    }

    /// Append an already-flagged slot to the list.
    fn link(&mut self, slab: &mut Slab, index: u32) {
        if self.tail == NIL {
            self.head = index;
        } else {
            slab.get_mut(self.tail).next = index;
        }
        self.tail = index;
    }

    fn flush_fresh(&mut self, slab: &mut Slab) {
        if self.fresh != NIL {
            let f = self.fresh;
            self.fresh = NIL;
            self.link(slab, f);
        }
    }

    /// Append an already-flagged slot to `later`.
    fn link_later(&mut self, slab: &mut Slab, index: u32) {
        if self.later_tail == NIL {
            self.later_head = index;
        } else {
            slab.get_mut(self.later_tail).next = index;
        }
        self.later_tail = index;
    }

    /// The tasks of this trip have run: nobody is polled now, and those that woke themselves go behind the rest.
    fn end_trip(&mut self, slab: &mut Slab) {
        self.running = NIL;
        if self.later_head == NIL {
            return;
        }
        // `fresh` stays where it is, behind them: a task that wakes itself after a spawn has moved it into the list.
        if self.tail == NIL {
            self.head = self.later_head;
        } else {
            slab.get_mut(self.tail).next = self.later_head;
        }
        self.tail = self.later_tail;
        self.later_head = NIL;
        self.later_tail = NIL;
    }

    /// The task `index` is polled inside the running one. Returns who was running, for [`LocalQueue::back_to`]. Inside
    /// the main future that is nobody, and stays so: the list it goes into is not polled before the next trip.
    /// Meanwhile the outer task is not the running one: if the inner one wakes it, that counts as a wake by another task.
    pub(crate) fn run_inside(&mut self, index: u32) -> u32 {
        let outer = self.running;
        if outer != NIL {
            self.running = index;
        }
        outer
    }

    pub(crate) fn back_to(&mut self, outer: u32) {
        self.running = outer;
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
        self.flush_fresh(slab);
        if index == self.running {
            self.link_later(slab, index);
        } else {
            self.link(slab, index);
        }
    }

    /// Queue a task `spawn` just wrote, as the claimable `fresh` tail.
    pub(crate) fn push_fresh(&mut self, slab: &mut Slab, index: u32) {
        {
            let slot = slab.get_mut(index);
            slot.queued = true;
            slot.next = NIL;
        }
        self.flush_fresh(slab);
        self.fresh = index;
    }

    /// Claim `index` back from the `fresh` place. True means it is no longer
    /// queued and the caller must poll it or push it again.
    pub(crate) fn take_fresh(&mut self, slab: &mut Slab, index: u32) -> bool {
        if self.fresh != index {
            return false;
        }
        self.fresh = NIL;
        slab.get_mut(index).queued = false;
        true
    }

    /// Pop the oldest index and clear its queued flag *before* the caller polls,
    /// so a wake that races with the poll can re-queue the slot. From here on it is
    /// the running task.
    pub(crate) fn pop(&mut self, slab: &mut Slab) -> Option<u32> {
        if self.head == NIL {
            let index = self.fresh;
            if index == NIL {
                return None;
            }
            self.fresh = NIL;
            slab.get_mut(index).queued = false;
            self.running = index;
            return Some(index);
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
        self.running = index;
        Some(index)
    }
}

/// Bounded MPSC of packed `(generation, index)` values. Producers are any
/// thread; the consumer is the owner. Each cell is an `AtomicUsize` sequence
/// and an `UnsafeCell` payload (Vyukov / crossbeam bounded queue).
pub(crate) struct Inbox {
    mask: usize,
    cells: Box<[QCell]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}

struct QCell {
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
            cells.push(QCell { seq: AtomicUsize::new(i), value: UnsafeCell::new(0) });
        }
        Inbox {
            mask: capacity - 1,
            cells: cells.into_boxed_slice(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Try to enqueue `value`. Returns `false` when the ring is full; never blocks.
    pub(crate) fn try_push(&self, value: u64) -> bool {
        loop {
            let pos = self.tail.load(Ordering::Relaxed);
            let cell = &self.cells[pos & self.mask];
            let seq = cell.seq.load(Ordering::Acquire);
            let pos_i = isize::try_from(pos).expect("queue pos");
            let seq_i = isize::try_from(seq).expect("queue seq");
            let diff = seq_i.wrapping_sub(pos_i);
            if diff == 0 {
                if self
                    .tail
                    .compare_exchange_weak(pos, pos.wrapping_add(1), Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
                {
                    // SAFETY: we exclusively own this cell after the successful CAS;
                    // the consumer will not read it until we publish seq = pos+1.
                    unsafe { *cell.value.get() = value };
                    cell.seq.store(pos.wrapping_add(1), Ordering::Release);
                    return true;
                }
            } else if diff < 0 {
                // The cell still holds an unconsumed value from one lap ago: the ring is full.
                return false;
            } else {
                // Another producer took this position, so reload the tail.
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
}

pub(crate) fn pack_inbox(generation: u32, index: u32) -> u64 {
    u64::from(index) | (u64::from(generation) << 32)
}

pub(crate) fn unpack_inbox(v: u64) -> (u32, u32) {
    let index = u32::try_from(v & 0xffff_ffff).expect("low 32");
    let generation = u32::try_from(v >> 32).expect("high 32");
    (generation, index)
}

/// A flag that any thread sets and only the owner takes: `ready`, which the owner loads every spin loop, and `overflow`.
pub(crate) struct ReadyFlag(AtomicBool);

impl ReadyFlag {
    pub(crate) fn new() -> Self {
        ReadyFlag(AtomicBool::new(false))
    }
    /// A swap, because a store is not enough: of two stores the owner's `take` may read only the second, and then it is
    /// ordered after that thread alone and need not see what the first one wrote. A swap reads the flag as well, so the
    /// second setter hands on what came before it.
    pub(crate) fn set(&self) {
        self.0.swap(true, Ordering::SeqCst);
    }
    pub(crate) fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
    pub(crate) fn load(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Schedule a wake of `(runtime, generation, index)`.
///
/// On the owner thread this pushes to the local queue with no atomics.
/// From any other thread it goes to the lock-free inbox and sets `ready`.
pub(crate) fn schedule_wake(runtime_id: u8, generation: u32, index: u32) {
    let owner = IS_OWNER.with(Cell::get) && OWNER_ID.with(Cell::get) == runtime_id;
    if owner {
        with_local_if_present(|local| {
            if index == MAIN {
                local.poll_main = true;
                return;
            }
            if usize::try_from(index).ok().filter(|&i| i < local.slab.capacity()).is_none() {
                return;
            }
            let slot = local.slab.get(index);
            if slot.generation != generation || slot.state != task::ST_FUTURE {
                return;
            }
            local.queue.push(&mut local.slab, index);
        });
        return;
    }
    with_shared(runtime_id, |shared| {
        if !shared.inbox.try_push(pack_inbox(generation, index)) {
            shared.overflow.set();
        }
        shared.ready.set();
        if idle_parks(shared.idle) && shared.parked.load(Ordering::SeqCst) {
            notify_parker(shared);
        }
    });
}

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

/// Parse `ARL_KNOBS` for the harness arm. Unknown keys are refused.
pub fn config_from_knobs(k: &serde_json::Map<String, serde_json::Value>) -> Result<Config, String> {
    let mut cfg = Config::default();
    for (key, val) in k {
        match key.as_str() {
            "idle" => {
                cfg.idle = match val.as_str() {
                    Some("never_park") => Idle::NeverPark,
                    Some("park") => Idle::Park,
                    Some("prewake") => Idle::Prewake,
                    _ => return Err("idle must be \"never_park\", \"park\", or \"prewake\"".into()),
                };
            }
            "pin_core" => {
                let n = val.as_u64().ok_or_else(|| "pin_core must be a non-negative integer".to_string())?;
                cfg.pin_core = Some(usize::try_from(n).map_err(|_| "pin_core does not fit in usize".to_string())?);
            }
            "prewake_us" => {
                let n = val.as_u64().ok_or_else(|| "prewake_us must be an integer".to_string())?;
                if !(PREWAKE_US_MIN..=PREWAKE_US_MAX).contains(&n) {
                    return Err(format!("prewake_us must be in {PREWAKE_US_MIN}..={PREWAKE_US_MAX}"));
                }
                cfg.prewake_us = n;
            }
            "direct_sockets" => {
                let n = val.as_u64().ok_or_else(|| "direct_sockets must be a non-negative integer".to_string())?;
                cfg.direct_sockets = usize::try_from(n).map_err(|_| "direct_sockets does not fit in usize".to_string())?;
            }
            "read_ahead" => cfg.read_ahead = val.as_bool().ok_or_else(|| "read_ahead must be true or false".to_string())?,
            other => return Err(format!("unsupported setting {other}")),
        }
    }
    if k.contains_key("direct_sockets") && cfg.idle != Idle::NeverPark {
        return Err("direct_sockets is only valid when idle is \"never_park\"".into());
    }
    if k.contains_key("prewake_us") && cfg.idle != Idle::Prewake {
        return Err("prewake_us is only valid when idle is \"prewake\"".into());
    }
    Ok(cfg)
}

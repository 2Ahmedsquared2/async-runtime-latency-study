//! `rt2`: single-threaded, thread-per-core executor. See `docs/rt2.md`.

mod net;
mod task;
mod timer;

use std::cell::{Cell, RefCell, UnsafeCell};
use std::future::Future;
use std::pin::Pin;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use task::{drop_slot, poll_slot, waker_for, Slab, MAIN, NIL};

pub use net::{TcpListener, TcpStream};
pub use task::{spawn, JoinHandle};
pub use timer::sleep;

const MAX_RUNTIMES: usize = 256;
const INBOX_CAP: usize = 65_536;

/// Idle policy for [`Runtime::block_on`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Idle {
    /// Spin on the ready flag; never enter the kernel while idle.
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

/// Runtime settings. Defaults match the harness arm with no `ARL_KNOBS`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub idle: Idle,
    pub pin_core: Option<usize>,
    pub prewake_us: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config { idle: Idle::NeverPark, pin_core: None, prewake_us: DEFAULT_PREWAKE_US }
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
    pub timers: timer::TimerSlab,
    pub idle: Idle,
    pub prewake: Duration,
    pub io: net::Io,
    pub epfd: i32,
    /// Nesting depth of children run inline from `JoinHandle::poll`.
    pub inline_depth: u32,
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
    /// Set by a remote wake that found the inbox full. The owner then re-queues every live task.
    overflow: AtomicBool,
    idle: Idle,
    #[cfg(target_os = "linux")]
    efd: i32,
    #[cfg(target_os = "linux")]
    epfd: i32,
    #[cfg(target_os = "linux")]
    tfd: i32,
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
        let (efd, epfd, tfd) = if idle_parks(cfg.idle) {
            open_parker()
        } else {
            (-1, -1, -1)
        };
        #[cfg(not(target_os = "linux"))]
        let epfd = -1;
        let shared = Arc::new(Shared {
            inbox: Inbox::new(INBOX_CAP),
            ready: ReadyFlag::new(),
            parked: AtomicBool::new(false),
            overflow: AtomicBool::new(false),
            idle: cfg.idle,
            #[cfg(target_os = "linux")]
            efd,
            #[cfg(target_os = "linux")]
            epfd,
            #[cfg(target_os = "linux")]
            tfd,
            #[cfg(not(target_os = "linux"))]
            owner_thread: std::thread::current(),
        });
        let runtime_id = register(Arc::as_ptr(&shared));
        let idle = cfg.idle;
        let prewake = Duration::from_micros(cfg.prewake_us);
        Runtime {
            cfg,
            local: RefCell::new(Local {
                slab: Slab::new(),
                queue: LocalQueue::new(),
                runtime_id,
                uid: NEXT_UID.fetch_add(1, Ordering::Relaxed),
                poll_main: false,
                timers: timer::TimerSlab::new(),
                idle,
                prewake,
                io: net::Io::new(),
                epfd,
                inline_depth: 0,
            }),
            shared,
            parks: Cell::new(0),
        }
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Times this runtime entered a kernel park (`epoll_wait` or `thread::park`).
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
        with_local(|l| l.poll_main = true);
        let mut f = std::pin::pin!(f);
        let main_waker = waker_for(runtime_id, 0, MAIN);
        loop {
            self.drain_inbox();
            self.fire_timers();
            if self.cfg.idle == Idle::NeverPark || !cfg!(target_os = "linux") {
                net::retry_waiters();
            }
            loop {
                let next = with_local(|l| l.queue.pop(&mut l.slab));
                let Some(index) = next else { break };
                poll_slot(index, runtime_id);
            }
            let poll_main = with_local(|l| {
                if l.poll_main {
                    l.poll_main = false;
                    true
                } else {
                    false
                }
            });
            if poll_main {
                let mut cx = Context::from_waker(&main_waker);
                if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                    return v;
                }
            }
            self.drain_inbox();
            self.fire_timers();
            if self.cfg.idle == Idle::NeverPark || !cfg!(target_os = "linux") {
                net::retry_waiters();
            }
            loop {
                let next = with_local(|l| l.queue.pop(&mut l.slab));
                let Some(index) = next else { break };
                poll_slot(index, runtime_id);
            }
            let idle = with_local(|l| l.queue.is_empty() && !l.poll_main);
            if idle {
                if self.shared.ready.take() {
                    continue;
                }
                if (self.cfg.idle == Idle::NeverPark || !cfg!(target_os = "linux")) && net::has_waiters() {
                    continue;
                }
                match self.cfg.idle {
                    Idle::NeverPark => {
                        while with_local(|l| l.queue.is_empty() && !l.poll_main) && !self.shared.ready.load() {
                            if !self.shared.inbox.is_empty() || self.shared.overflow.load(Ordering::SeqCst) {
                                break;
                            }
                            if timer_due() {
                                break;
                            }
                            if net::has_waiters() {
                                break;
                            }
                            std::hint::spin_loop();
                        }
                    }
                    Idle::Park | Idle::Prewake => self.park(),
                }
            }
        }
    }

    fn fire_timers(&self) {
        let wakers = with_local(|l| l.timers.take_due(Instant::now()));
        for w in wakers {
            w.wake();
        }
    }

    fn drain_inbox(&self) {
        // Take the flag before draining: a wake dropped after this swap sets it again and
        // `ready`, so the next pass sees it. Everything dropped before it is covered below.
        let overflowed = self.shared.overflow.swap(false, Ordering::SeqCst);
        while let Some(v) = self.shared.inbox.pop() {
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
    }

    fn park(&self) {
        self.shared.parked.store(true, Ordering::SeqCst);
        let idle = with_local(|l| l.queue.is_empty() && !l.poll_main)
            && !self.shared.ready.load()
            && self.shared.inbox.is_empty()
            && !self.shared.overflow.load(Ordering::SeqCst)
            && !timer_due();
        if idle {
            let park_until = park_deadline();
            match park_until {
                ParkPlan::Spin => spin_until_timer_or_ready(&self.shared),
                ParkPlan::Wait(deadline) => {
                    park_wait(&self.shared, deadline);
                    self.parks.set(self.parks.get().saturating_add(1));
                }
            }
        }
        self.shared.parked.store(false, Ordering::SeqCst);
        drain_eventfd(&self.shared);
        drain_timerfd(&self.shared);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let mut local = self.local.borrow_mut();
        let prev = CURRENT.with(|c| c.replace(&raw mut *local));
        // A task whose `Drop` panics must not stop the others from being dropped or leave the
        // registry entry and the thread-local pointing at this runtime: finish, then re-raise.
        let mut first_panic = None;
        for index in local.slab.live_indices() {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop_slot(&mut local.slab, index)));
            if let Err(p) = r {
                first_panic.get_or_insert(p);
            }
        }
        CURRENT.with(|c| c.set(prev));
        unregister(local.runtime_id);
        close_parker(&self.shared);
        // Re-raising while already unwinding would abort; the first panic is the one that counts.
        if let Some(p) = first_panic {
            if !std::thread::panicking() {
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

fn timer_due() -> bool {
    with_local(|l| l.timers.next_deadline().is_some_and(|d| Instant::now() >= d))
}

enum ParkPlan {
    Spin,
    Wait(Option<Instant>),
}

fn park_deadline() -> ParkPlan {
    let (idle, prewake, next) = with_local(|l| (l.idle, l.prewake, l.timers.next_deadline()));
    match (idle, next) {
        (_, None) => ParkPlan::Wait(None),
        (Idle::Park, Some(d)) => ParkPlan::Wait(Some(d)),
        (Idle::Prewake, Some(d)) => {
            let now = Instant::now();
            if d.saturating_duration_since(now) > prewake {
                ParkPlan::Wait(Some(d.checked_sub(prewake).unwrap_or(now)))
            } else {
                ParkPlan::Spin
            }
        }
        (Idle::NeverPark, Some(_)) => ParkPlan::Spin,
    }
}

fn spin_until_timer_or_ready(shared: &Shared) {
    while with_local(|l| l.queue.is_empty() && !l.poll_main) && !shared.ready.load() {
        if !shared.inbox.is_empty() {
            break;
        }
        if timer_due() {
            break;
        }
        std::hint::spin_loop();
    }
}

#[cfg(target_os = "linux")]
fn open_parker() -> (i32, i32, i32) {
    // SAFETY: plain syscalls creating fds owned by this runtime and closed in Drop.
    let efd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    // SAFETY: as above.
    let epfd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    // SAFETY: CLOCK_MONOTONIC timerfd, nonblocking, closed in Drop.
    let tfd = unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC) };
    assert!(efd >= 0 && epfd >= 0 && tfd >= 0, "rt2: eventfd/epoll_create1/timerfd_create failed");
    add_epoll(epfd, efd);
    add_epoll(epfd, tfd);
    (efd, epfd, tfd)
}

#[cfg(target_os = "linux")]
fn add_epoll(epfd: i32, fd: i32) {
    let mut ev = libc::epoll_event {
        events: u32::try_from(libc::EPOLLIN).expect("EPOLLIN fits in u32"),
        u64: u64::try_from(fd).expect("fd fits in u64"),
    };
    // SAFETY: `epfd` and `fd` are live descriptors owned by this runtime; `ev` is a live epoll_event.
    let rc = unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) };
    assert_eq!(rc, 0, "rt2: epoll_ctl ADD failed");
}

#[cfg(target_os = "linux")]
fn park_wait(shared: &Shared, deadline: Option<Instant>) {
    arm_timerfd(shared, deadline);
    let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
    // SAFETY: `epfd` is the runtime's epoll fd; `evs` is a live buffer; timeout -1 waits until a registered fd is ready.
    let n = unsafe { libc::epoll_wait(shared.epfd, evs.as_mut_ptr(), 64, -1) };
    if n < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EINTR) {
            panic!("rt2: epoll_wait: {e}");
        }
        return;
    }
    let n = usize::try_from(n).expect("epoll_wait count");
    let efd = u64::try_from(shared.efd).expect("eventfd");
    let tfd = u64::try_from(shared.tfd).expect("timerfd");
    for ev in evs.iter().take(n) {
        if ev.u64 == efd || ev.u64 == tfd {
            continue;
        }
        let fd = i32::try_from(ev.u64).expect("socket fd");
        net::on_ready(fd, ev.events);
    }
}

#[cfg(not(target_os = "linux"))]
fn park_wait(_shared: &Shared, deadline: Option<Instant>) {
    match deadline {
        Some(d) => {
            let wait = d.saturating_duration_since(Instant::now());
            if !wait.is_zero() {
                std::thread::park_timeout(wait);
            }
        }
        None => std::thread::park(),
    }
}

#[cfg(target_os = "linux")]
fn drain_eventfd(shared: &Shared) {
    if shared.efd < 0 {
        return;
    }
    let mut buf = 0u64;
    // SAFETY: reading 8 bytes from our eventfd into a live `u64`.
    let r = unsafe { libc::read(shared.efd, ptr::from_mut(&mut buf).cast(), 8) };
    if r < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EAGAIN) {
            panic!("rt2: eventfd read: {e}");
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn drain_eventfd(_shared: &Shared) {}

#[cfg(target_os = "linux")]
fn drain_timerfd(shared: &Shared) {
    if shared.tfd < 0 {
        return;
    }
    let mut buf = 0u64;
    // SAFETY: reading 8 bytes from our timerfd into a live `u64`.
    let r = unsafe { libc::read(shared.tfd, ptr::from_mut(&mut buf).cast(), 8) };
    if r < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EAGAIN) {
            panic!("rt2: timerfd read: {e}");
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn drain_timerfd(_shared: &Shared) {}

#[cfg(target_os = "linux")]
fn arm_timerfd(shared: &Shared, deadline: Option<Instant>) {
    if shared.tfd < 0 {
        return;
    }
    let its = match deadline {
        Some(d) => libc::itimerspec {
            it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: instant_to_monotonic(d),
        },
        None => libc::itimerspec {
            it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: libc::timespec { tv_sec: 0, tv_nsec: 0 },
        },
    };
    // SAFETY: `tfd` is our timerfd; `its` is a live itimerspec; ABSTIME uses CLOCK_MONOTONIC.
    let rc = unsafe { libc::timerfd_settime(shared.tfd, libc::TFD_TIMER_ABSTIME, &its, ptr::null_mut()) };
    assert_eq!(rc, 0, "rt2: timerfd_settime: {}", std::io::Error::last_os_error());
}

#[cfg(target_os = "linux")]
fn instant_to_monotonic(deadline: Instant) -> libc::timespec {
    let mut now_ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes a timespec for CLOCK_MONOTONIC.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now_ts) };
    assert_eq!(rc, 0, "rt2: clock_gettime: {}", std::io::Error::last_os_error());
    let now = Instant::now();
    let wait = deadline.saturating_duration_since(now);
    add_duration(now_ts, wait)
}

#[cfg(target_os = "linux")]
fn add_duration(ts: libc::timespec, d: Duration) -> libc::timespec {
    let mut nsec = i128::from(ts.tv_nsec) + i128::from(d.subsec_nanos());
    let mut sec = i128::from(ts.tv_sec) + i128::from(d.as_secs());
    if nsec >= 1_000_000_000 {
        sec += nsec / 1_000_000_000;
        nsec %= 1_000_000_000;
    }
    libc::timespec {
        tv_sec: libc::time_t::try_from(sec).expect("tv_sec"),
        tv_nsec: libc::c_long::try_from(nsec).expect("tv_nsec"),
    }
}

#[cfg(target_os = "linux")]
fn notify_parker(shared: &Shared) {
    if shared.efd < 0 {
        return;
    }
    let one = 1u64;
    // SAFETY: writing 8 bytes from a live `u64` into our eventfd.
    let r = unsafe { libc::write(shared.efd, ptr::from_ref(&one).cast(), 8) };
    if r < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EAGAIN) {
            eprintln!("rt2: eventfd write: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn notify_parker(shared: &Shared) {
    shared.owner_thread.unpark();
}

#[cfg(target_os = "linux")]
fn close_parker(shared: &Shared) {
    if shared.epfd >= 0 {
        // SAFETY: closing fds this runtime created.
        unsafe {
            libc::close(shared.epfd);
            libc::close(shared.efd);
            libc::close(shared.tfd);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn close_parker(_shared: &Shared) {}

/// Intrusive FIFO of slot indices. Links live in the slots; no heap node, no lock.
///
/// `fresh` is a one-entry cache of the queue's tail: the task `spawn` just
/// added. It counts as queued (its `queued` flag is set, so `Slab::release`
/// marks it `pending_free` rather than freeing it) and keeps its FIFO place
/// (any later push moves it into the list first), but its spawner can claim it
/// back in O(1) with [`LocalQueue::take_fresh`] and run it inline when it
/// awaits the handle.
pub(crate) struct LocalQueue {
    head: u32,
    tail: u32,
    fresh: u32,
}

impl LocalQueue {
    pub(crate) fn new() -> Self {
        LocalQueue { head: NIL, tail: NIL, fresh: NIL }
    }

    pub(crate) fn is_empty(&self) -> bool {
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
        self.link(slab, index);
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
    /// so a wake that races with the poll can re-queue the slot.
    pub(crate) fn pop(&mut self, slab: &mut Slab) -> Option<u32> {
        if self.head == NIL {
            let index = self.fresh;
            if index == NIL {
                return None;
            }
            self.fresh = NIL;
            slab.get_mut(index).queued = false;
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
        self.0.store(true, Ordering::SeqCst);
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
            shared.overflow.store(true, Ordering::SeqCst);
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
            other => return Err(format!("unsupported setting {other}")),
        }
    }
    if k.contains_key("prewake_us") && cfg.idle != Idle::Prewake {
        return Err("prewake_us is only valid when idle is \"prewake\"".into());
    }
    Ok(cfg)
}

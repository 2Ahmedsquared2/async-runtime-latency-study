//! `mini-knob`: a copy of `mini` (src/mini.rs) with each mechanism as its own switch, read from
//! `ARL_KNOBS` (docs/mini-runtime.md). The copy exists so the `mini` runtime stays the code on main:
//! sharing that file cost 3 to 4 percent on spawn in two AWS benches. Timer slack is not a switch
//! here; the harness already applies `ARL_TIMERSLACK_NS` (W1) before any runtime starts.
use serde_json::{Map, Value};
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::future::Future;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

/// How the idle thread waits for the next timer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TimerMode {
    /// `epoll_wait` with a whole-millisecond timeout, rounded up (today's step 1).
    #[default]
    Base,
    /// `epoll_pwait2` with a nanosecond timeout.
    Pwait2,
    /// One timerfd in the epoll set, armed to the earliest deadline.
    Timerfd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tuning {
    pub timer: TimerMode,
    /// Poll I/O after every N task polls (and when idle); `None` polls after every batch.
    pub event_interval: Option<u32>,
    /// Spin this long on the run queue and a zero-timeout poll before parking.
    pub spin_us: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub tuning: Tuning, pub pin_core: Option<usize>, pub cached_wakers: bool, pub never_park: bool,
    pub local_queue: bool, pub reuse_batch: bool, pub skip_idle_poll: bool, pub io_every: u32,
}

/// Upper bounds: a value past one is a typo, and would make the switch act as another one
/// (a huge `spin_us` is `never_park`, a huge `event_interval` never polls I/O).
pub const SPIN_US_MAX: u64 = 1_000_000;
pub const EVENT_INTERVAL_MAX: u64 = 65_536;
/// Same cap as `event_interval`: a huge `io_every` would starve I/O while the queue stays busy.
pub const IO_EVERY_MAX: u64 = 65_536;
/// Default `io_every` when `skip_idle_poll` is on and `io_every` is omitted (tokio's `event_interval`).
pub const IO_EVERY_DEFAULT: u32 = 61;
/// `CPU_SETSIZE`: `core_affinity` panics on a core at or above it.
pub const PIN_CORE_MAX: u64 = 1023;

const KEYS: [&str; 10] = ["timer", "event_interval", "spin_us", "pin_core", "cached_wakers", "never_park",
    "local_queue", "reuse_batch", "skip_idle_poll", "io_every"];

/// A key or value that is not understood is refused: a trial whose knob is silently ignored would
/// measure the base under another name.
pub fn parse(raw: &str) -> Result<Parsed, String> {
    let k: Map<String, Value> = serde_json::from_str(raw).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    for key in k.keys() {
        if !KEYS.contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); }
    }
    let bad = |key: &str, v: &Value| format!("unsupported value {key}={v}");
    let pos = |key: &str| -> Result<Option<u64>, String> {
        match k.get(key) { None => Ok(None), Some(v) => match v.as_u64() { Some(n) if n > 0 => Ok(Some(n)), _ => Err(bad(key, v)) } }
    };
    let flag = |key: &str| -> Result<bool, String> {
        match k.get(key) { None => Ok(false), Some(v) => v.as_bool().ok_or_else(|| bad(key, v)) }
    };
    let timer = match k.get("timer") {
        None => TimerMode::Base,
        Some(v) => match v.as_str() { Some("builtin") => TimerMode::Base, Some("pwait2") => TimerMode::Pwait2, Some("timerfd") => TimerMode::Timerfd, _ => return Err(bad("timer", v)) },
    };
    let capped = |key: &str, max: u64| -> Result<Option<u64>, String> {
        match pos(key)? { Some(n) if n > max => Err(format!("{key} {n} is above the limit {max}")), v => Ok(v) }
    };
    let event_interval = capped("event_interval", EVENT_INTERVAL_MAX)?.map(|n| n as u32);
    let pin_core = capped("pin_core", PIN_CORE_MAX)?.map(|c| c as usize);
    let skip_idle_poll = flag("skip_idle_poll")?;
    // `io_every` only bounds how long `skip_idle_poll` may skip I/O; without that switch it would do nothing.
    let io_every = match k.get("io_every") {
        None => IO_EVERY_DEFAULT,
        Some(_) if !skip_idle_poll => return Err("io_every is accepted only with skip_idle_poll".into()),
        Some(v) => match capped("io_every", IO_EVERY_MAX)? {
            Some(n) => n as u32,
            None => return Err(bad("io_every", v)),
        },
    };
    let p = Parsed {
        tuning: Tuning { timer, event_interval, spin_us: capped("spin_us", SPIN_US_MAX)?.unwrap_or(0) },
        pin_core, cached_wakers: flag("cached_wakers")?, never_park: flag("never_park")?,
        local_queue: flag("local_queue")?, reuse_batch: flag("reuse_batch")?, skip_idle_poll, io_every,
    };
    // A switch that cannot act must not look like one that did.
    if p.never_park && (timer != TimerMode::Base || p.tuning.spin_us > 0) {
        return Err("never_park never parks: timer and spin_us have nothing to act on".into());
    }
    // With event_interval the busy path continues before the skip block, so skip_idle_poll never acts.
    if p.skip_idle_poll && p.tuning.event_interval.is_some() {
        return Err("skip_idle_poll cannot act when event_interval is set".into());
    }
    Ok(p)
}

impl Tuning {
    /// Called after each task poll: is it time to poll I/O? With no interval, I/O is polled once per batch instead.
    pub fn io_due(&self, polls_since_io: u32) -> bool { self.event_interval.is_some_and(|n| polls_since_io >= n) }
}

/// What the idle thread asks the kernel for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Park {
    /// `epoll_wait(timeout_ms)`; -1 waits for ever.
    Millis(i32),
    /// `epoll_pwait2` with this timeout in ns.
    Nanos(u64),
    /// Wait for ever in `epoll_wait`; the timerfd is armed to `arm_ns` first (None: disarmed).
    Timerfd { arm_ns: Option<u64> },
}

/// `remaining` is the time to the earliest timer, `None` with no timer. A timerfd given 0 ns is
/// disarmed, so an overdue timer arms for 1 ns.
pub fn park(mode: TimerMode, remaining: Option<Duration>) -> Park {
    match (mode, remaining) {
        (TimerMode::Base, None) => Park::Millis(-1),
        (TimerMode::Base, Some(d)) => Park::Millis(d.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32),
        (TimerMode::Pwait2, None) => Park::Millis(-1),
        (TimerMode::Pwait2, Some(d)) => Park::Nanos(d.as_nanos().min(u64::MAX as u128) as u64),
        (TimerMode::Timerfd, None) => Park::Timerfd { arm_ns: None },
        (TimerMode::Timerfd, Some(d)) => Park::Timerfd { arm_ns: Some(d.as_nanos().clamp(1, u64::MAX as u128) as u64) },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub pin: Option<usize>, pub busy_poll: bool, pub cached_wakers: bool, pub tuning: Tuning,
    pub local_queue: bool, pub reuse_batch: bool, pub skip_idle_poll: bool, pub io_every: u32,
}
impl Config {
    /// The `mini-knob` runtime: the step 1 design plus the switches in `raw` (ARL_KNOBS JSON). An
    /// unknown key or value is an error, so a knob that is not wired cannot pass for the base.
    pub fn knobs(raw: &str) -> Result<Self, String> {
        let p = parse(raw)?;
        Ok(Config { pin: p.pin_core, busy_poll: p.never_park, cached_wakers: p.cached_wakers, tuning: p.tuning,
            local_queue: p.local_queue, reuse_batch: p.reuse_batch, skip_idle_poll: p.skip_idle_poll, io_every: p.io_every })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats { pub blocking_waits: u64, pub polls: u64, pub waker_allocs: u64, pub io_polls: u64 }

/// Result of a syscall, read straight after it: an error is `Err` unless its errno is `harmless`.
pub fn check_call(call: &str, r: i64, harmless: i32) -> Result<(), String> {
    if r >= 0 { return Ok(()); }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(harmless) { Ok(()) } else { Err(format!("mini-knob: {call}: {e}")) }
}
/// Ends the run on a failed call. Not a panic: `push` also runs on the notifier thread, where a
/// panic would leave the measured task waiting for ever.
fn must(call: &str, r: i64, harmless: i32) {
    if let Err(e) = check_call(call, r, harmless) { eprintln!("{e}"); std::process::exit(2); }
}
const MAIN: usize = usize::MAX;

struct Shared {
    ready: Mutex<VecDeque<usize>>, efd: RawFd, notified: AtomicBool, owner: std::thread::ThreadId, busy: bool,
    local_queue: bool, local: UnsafeCell<VecDeque<usize>>,
}
// SAFETY: `local` is touched only on the owner thread (`push` when `current().id() == owner`, and the
// run-loop drain / idle check). Other threads use only the mutex-protected `ready` queue, so the
// `UnsafeCell` is never aliased across threads.
unsafe impl Sync for Shared {}
impl Shared {
    fn push(&self, id: usize) {
        if self.local_queue && std::thread::current().id() == self.owner {
            // SAFETY: only the owner thread touches the local queue.
            unsafe { (*self.local.get()).push_back(id); }
            return;
        }
        self.ready.lock().unwrap().push_back(id);
        if !self.busy && std::thread::current().id() != self.owner && !self.notified.swap(true, SeqCst) {
            let one: u64 = 1;
            // SAFETY: efd is a live eventfd owned by the runtime; writes 8 bytes from a live u64.
            let r = unsafe { libc::write(self.efd, &one as *const u64 as *const libc::c_void, 8) };
            // EAGAIN: the counter is full, so the eventfd is readable and the wake-up happens anyway.
            must("eventfd write", r as i64, libc::EAGAIN);
        }
    }
    /// Drain the local queue first, then the locked one. `{}` never calls this: it still collects the locked queue.
    fn drain_into(&self, batch: &mut Vec<usize>) {
        if self.local_queue {
            // SAFETY: the run loop drains on the owner thread; only that thread touches the local queue.
            batch.extend(unsafe { (*self.local.get()).drain(..) });
        }
        batch.extend(self.ready.lock().unwrap().drain(..));
    }
    fn is_idle(&self) -> bool {
        if self.local_queue {
            // SAFETY: idle is checked on the owner thread; only that thread touches the local queue.
            if !unsafe { (*self.local.get()).is_empty() } { return false; }
        }
        self.ready.lock().unwrap().is_empty()
    }
}
struct TaskWaker { id: usize, sh: Arc<Shared> }
impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) { self.sh.push(self.id) }
    fn wake_by_ref(self: &Arc<Self>) { self.sh.push(self.id) }
}

type Task = Pin<Box<dyn Future<Output = ()>>>;
struct Io { r: Option<Waker>, w: Option<Waker> }
struct Core {
    cfg: Config, sh: Arc<Shared>, epfd: RawFd, tfd: Option<RawFd>,
    tasks: RefCell<Vec<Option<Task>>>, free: RefCell<Vec<usize>>,
    timers: RefCell<BinaryHeap<std::cmp::Reverse<(Instant, u64)>>>, twakers: RefCell<HashMap<u64, Waker>>, tseq: Cell<u64>,
    io: RefCell<HashMap<RawFd, Io>>, stats: Cell<Stats>, wakers: RefCell<HashMap<usize, Waker>>,
    batch: RefCell<Vec<usize>>,
}
thread_local! { static CUR: RefCell<Option<Rc<Core>>> = const { RefCell::new(None) }; }
fn cur() -> Rc<Core> { CUR.with(|c| c.borrow().clone().expect("mini-knob: not inside Runtime::block_on")) }

pub struct Runtime { core: Rc<Core> }
impl Runtime {
    pub fn new(cfg: Config) -> Self { Self::try_new(cfg).unwrap_or_else(|e| panic!("{e}")) }
    /// An `Err` starting "NOT RUN" means this host cannot run the setting (the caller exits 3); any
    /// other `Err` is a setting that failed. Every fd made so far is closed on an `Err`.
    pub fn try_new(cfg: Config) -> Result<Self, String> {
        if let Some(c) = cfg.pin {
            if !core_affinity::set_for_current(core_affinity::CoreId { id: c }) { return Err(format!("mini-knob: pinning to core {c} failed; refusing to run")); }
        }
        // SAFETY: plain syscalls creating fds owned by this runtime (closed in Drop, or below on an error).
        let (epfd, efd) = unsafe { (libc::epoll_create1(libc::EPOLL_CLOEXEC), libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC)) };
        let tfd = if cfg.tuning.timer == TimerMode::Timerfd {
            // SAFETY: as above. CLOCK_MONOTONIC is the clock `Instant` reads.
            unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC) }
        } else { -1 };
        let want_tfd = cfg.tuning.timer == TimerMode::Timerfd;
        if epfd < 0 || efd < 0 || (want_tfd && tfd < 0) {
            // SAFETY: closing only the fds that were made.
            for fd in [epfd, efd, tfd] { if fd >= 0 { unsafe { libc::close(fd); } } }
            return Err("mini-knob: epoll/eventfd/timerfd failed".into());
        }
        let tfd = want_tfd.then_some(tfd);
        let sh = Arc::new(Shared { ready: Mutex::new(VecDeque::new()), efd, notified: AtomicBool::new(false), owner: std::thread::current().id(), busy: cfg.busy_poll,
            local_queue: cfg.local_queue, local: UnsafeCell::new(VecDeque::new()) });
        // From here `Drop` closes the fds, so an early return is clean.
        let rt = Runtime { core: Rc::new(Core { cfg, sh, epfd, tfd, tasks: RefCell::new(Vec::new()), free: RefCell::new(Vec::new()),
            timers: RefCell::new(BinaryHeap::new()), twakers: RefCell::new(HashMap::new()), tseq: Cell::new(0),
            io: RefCell::new(HashMap::new()), stats: Cell::new(Stats::default()), wakers: RefCell::new(HashMap::new()),
            batch: RefCell::new(Vec::new()) }) };
        for fd in [Some(efd), tfd].into_iter().flatten() {
            let mut ev = libc::epoll_event { events: libc::EPOLLIN as u32, u64: fd as u64 };
            // SAFETY: valid epfd/fd and a live epoll_event.
            if unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 { return Err(format!("mini-knob: epoll_ctl add: {}", std::io::Error::last_os_error())); }
        }
        if rt.core.cfg.tuning.timer == TimerMode::Pwait2 {
            // A zero-timeout call: the kernel has the syscall (5.11+), and no seccomp filter refuses it.
            let mut ev = [libc::epoll_event { events: 0, u64: 0 }; 1];
            if epoll_pwait2(epfd, &mut ev, 0) < 0 {
                let e = std::io::Error::last_os_error();
                return Err(pwait2_probe_failure(e.raw_os_error().unwrap_or(0), &e.to_string()));
            }
        }
        Ok(rt)
    }
    pub fn config(&self) -> &Config { &self.core.cfg }
    pub fn stats(&self) -> Stats { self.core.stats.get() }

    pub fn block_on<F: Future>(&self, f: F) -> F::Output {
        CUR.with(|c| *c.borrow_mut() = Some(self.core.clone()));
        let out = self.run(f);
        CUR.with(|c| *c.borrow_mut() = None);
        out
    }
    fn waker(&self, id: usize) -> Waker {
        let c = &self.core;
        if c.cfg.cached_wakers { if let Some(w) = c.wakers.borrow().get(&id) { return w.clone(); } }
        let mut s = c.stats.get(); s.waker_allocs += 1; c.stats.set(s);
        let w = Waker::from(Arc::new(TaskWaker { id, sh: c.sh.clone() }));
        // A reused slot keeps its waker; a stale wake only causes a spurious poll.
        if c.cfg.cached_wakers { c.wakers.borrow_mut().insert(id, w.clone()); }
        w
    }
    fn run<F: Future>(&self, f: F) -> F::Output {
        let c = &self.core;
        let mut f = std::pin::pin!(f);
        c.sh.push(MAIN);
        let tn = c.cfg.tuning;
        let mut since_io = 0u32; // task polls since the last I/O poll, for event_interval
        let mut skipped = 0u32; // busy batches since the last I/O poll, for skip_idle_poll
        loop {
            // Drain a snapshot of the run queue (FIFO), one lock per batch.
            // `{}` keeps today's allocate-and-collect path. The fast switches reuse a Vec and/or drain the local queue first.
            let batch = if !c.cfg.local_queue && !c.cfg.reuse_batch {
                c.sh.ready.lock().unwrap().drain(..).collect()
            } else {
                let mut b = if c.cfg.reuse_batch { std::mem::take(&mut *c.batch.borrow_mut()) } else { Vec::new() };
                b.clear();
                c.sh.drain_into(&mut b);
                b
            };
            for &id in &batch {
                let w = self.waker(id);
                let mut cx = Context::from_waker(&w);
                let mut s = c.stats.get(); s.polls += 1; c.stats.set(s);
                if id == MAIN {
                    if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; }
                } else {
                    let t = c.tasks.borrow_mut().get_mut(id).and_then(Option::take);
                    if let Some(mut t) = t {
                        if t.as_mut().poll(&mut cx).is_pending() { c.tasks.borrow_mut()[id] = Some(t); } else { c.free.borrow_mut().push(id); }
                    }
                }
                since_io += 1;
                if tn.io_due(since_io) { self.poll_io(Park::Millis(0)); since_io = 0; }
            }
            if c.cfg.reuse_batch { *c.batch.borrow_mut() = batch; }
            self.fire_timers();
            let idle = c.sh.is_idle();
            // With an event interval, a busy queue is served I/O by the counter above, not after every
            // batch. This holds under never_park too: that switch only removes the blocking wait.
            if tn.event_interval.is_some() && !idle { continue; }
            // Skip the non-blocking poll while tasks stay ready, but at most `io_every` batches in a row.
            if c.cfg.skip_idle_poll && !idle {
                skipped += 1;
                if skipped <= c.cfg.io_every { continue; }
            }
            skipped = 0;
            if idle && !c.cfg.busy_poll && tn.spin_us > 0 && self.spin(Duration::from_micros(tn.spin_us)) { since_io = 0; continue; }
            let p = if !idle || c.cfg.busy_poll { Park::Millis(0) } else { park(tn.timer, self.next_timer_in()) };
            self.poll_io(p);
            since_io = 0;
        }
    }
    /// Spin for up to `window` on the run queue, timers and a zero-timeout I/O poll; true once a task is ready.
    fn spin(&self, window: Duration) -> bool {
        let end = Instant::now() + window;
        loop {
            self.poll_io(Park::Millis(0));
            self.fire_timers();
            if !self.core.sh.is_idle() { return true; }
            if Instant::now() >= end { return false; }
        }
    }
    fn fire_timers(&self) {
        let c = &self.core; let now = Instant::now();
        loop {
            let top = c.timers.borrow().peek().map(|r| r.0);
            match top { Some((d, s)) if d <= now => { c.timers.borrow_mut().pop(); if let Some(w) = c.twakers.borrow_mut().remove(&s) { w.wake() } } _ => break }
        }
    }
    /// Time to the earliest timer (zero if it is due), `None` with no timer.
    fn next_timer_in(&self) -> Option<Duration> {
        self.core.timers.borrow().peek().map(|r| r.0 .0.saturating_duration_since(Instant::now()))
    }
    /// Arm the timerfd to fire once after `ns` (`None`: disarm). The kernel clears any earlier unread expiry.
    fn arm_timerfd(&self, ns: Option<u64>) {
        let ns = ns.unwrap_or(0);
        let its = libc::itimerspec { it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: libc::timespec { tv_sec: (ns / 1_000_000_000) as libc::time_t, tv_nsec: (ns % 1_000_000_000) as libc::c_long } };
        // SAFETY: tfd is the live timerfd of this runtime; its is a live itimerspec; old value not wanted.
        let r = unsafe { libc::timerfd_settime(self.core.tfd.expect("timerfd mode has a timerfd"), 0, &its, std::ptr::null_mut()) };
        must("timerfd_settime", r as i64, 0);
    }
    fn poll_io(&self, park: Park) {
        let c = &self.core;
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
        let mut s = c.stats.get(); s.io_polls += 1;
        if !matches!(park, Park::Millis(0) | Park::Nanos(0)) { s.blocking_waits += 1; }
        c.stats.set(s);
        let n = match park {
            // SAFETY: valid epfd and a live buffer of 64 events.
            Park::Millis(ms) => unsafe { libc::epoll_wait(c.epfd, evs.as_mut_ptr(), 64, ms) },
            Park::Nanos(ns) => epoll_pwait2(c.epfd, &mut evs, ns),
            Park::Timerfd { arm_ns } => {
                self.arm_timerfd(arm_ns);
                // SAFETY: as above; the timerfd ends the wait.
                unsafe { libc::epoll_wait(c.epfd, evs.as_mut_ptr(), 64, -1) }
            }
        };
        // EINTR: a signal, no events; the caller's loop polls again.
        must("epoll_wait", n as i64, libc::EINTR);
        for e in evs.iter().take(n.max(0) as usize) {
            let fd = e.u64 as RawFd;
            if fd == c.sh.efd {
                let mut b = 0u64;
                // SAFETY: reading 8 bytes into a live u64 from our eventfd.
                let r = unsafe { libc::read(fd, &mut b as *mut u64 as *mut libc::c_void, 8) };
                // EAGAIN: already drained.
                must("eventfd read", r as i64, libc::EAGAIN);
                c.sh.notified.store(false, SeqCst);
                continue;
            }
            if Some(fd) == c.tfd {
                let mut b = 0u64;
                // SAFETY: reading 8 bytes into a live u64 from our timerfd.
                let r = unsafe { libc::read(fd, &mut b as *mut u64 as *mut libc::c_void, 8) };
                // EAGAIN: re-armed since it fired, so nothing to read. The timer itself is fired by `fire_timers`.
                must("timerfd read", r as i64, libc::EAGAIN);
                continue;
            }
            let ev = e.events;
            if let Some(io) = c.io.borrow_mut().get_mut(&fd) {
                let err = ev & (libc::EPOLLERR | libc::EPOLLHUP) as u32 != 0;
                if ev & libc::EPOLLIN as u32 != 0 || err { if let Some(w) = io.r.take() { w.wake() } }
                if ev & libc::EPOLLOUT as u32 != 0 || err { if let Some(w) = io.w.take() { w.wake() } }
            }
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.core.tasks.borrow_mut().clear();
        // SAFETY: closing fds this runtime created.
        unsafe { libc::close(self.core.epfd); libc::close(self.core.sh.efd); if let Some(t) = self.core.tfd { libc::close(t); } }
    }
}

/// The message for a failed `epoll_pwait2` probe. ENOSYS (kernel before 5.11), EPERM (a seccomp
/// filter) and EINVAL (a kernel that reads the call differently) mean this host cannot run the
/// setting: "NOT RUN", which `main` turns into exit 3. Anything else is a failure.
pub fn pwait2_probe_failure(errno: i32, text: &str) -> String {
    match errno {
        libc::ENOSYS | libc::EPERM | libc::EINVAL => format!("NOT RUN: epoll_pwait2 is not available on this host: {text}"),
        _ => format!("mini-knob: epoll_pwait2 probe: {text}"),
    }
}

// The raw call hands the kernel a `libc::timespec`; the kernel reads a 64-bit `__kernel_timespec`.
const _: () = assert!(std::mem::size_of::<libc::timespec>() == 16, "epoll_pwait2 needs a 64-bit time_t");

/// `epoll_wait` with a nanosecond timeout. glibc has `epoll_pwait2` only on gnu, so this is the raw
/// syscall (no signal mask). -1 and errno on an error, as `epoll_wait`.
fn epoll_pwait2(epfd: RawFd, evs: &mut [libc::epoll_event], ns: u64) -> i32 {
    let ts = libc::timespec { tv_sec: (ns / 1_000_000_000) as libc::time_t, tv_nsec: (ns % 1_000_000_000) as libc::c_long };
    // SAFETY: valid epfd, a live buffer of evs.len() events and a live timespec; a null mask makes the size argument unused.
    unsafe { libc::syscall(libc::SYS_epoll_pwait2, epfd, evs.as_mut_ptr(), evs.len() as libc::c_int, &ts as *const libc::timespec, std::ptr::null::<libc::sigset_t>(), 8usize) as i32 }
}

/// Join handle: resolves to the task's output.
pub struct JoinHandle<T> { st: Rc<RefCell<(Option<T>, Option<Waker>)>> }
impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut s = self.st.borrow_mut();
        match s.0.take() { Some(v) => Poll::Ready(v), None => { s.1 = Some(cx.waker().clone()); Poll::Pending } }
    }
}
pub fn spawn<F: Future + 'static>(f: F) -> JoinHandle<F::Output> {
    let c = cur();
    let st = Rc::new(RefCell::new((None, None::<Waker>)));
    let st2 = st.clone();
    let t: Task = Box::pin(async move { let v = f.await; let w = { let mut s = st2.borrow_mut(); s.0 = Some(v); s.1.take() }; if let Some(w) = w { w.wake() } });
    let id = match c.free.borrow_mut().pop() { Some(i) => { c.tasks.borrow_mut()[i] = Some(t); i } None => { let mut v = c.tasks.borrow_mut(); v.push(Some(t)); v.len() - 1 } };
    c.sh.push(id);
    JoinHandle { st }
}

pub struct Sleep { dl: Instant, reg: Option<u64> }
pub fn sleep(d: Duration) -> Sleep { Sleep { dl: Instant::now() + d, reg: None } }
impl Future for Sleep {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if Instant::now() >= self.dl { return Poll::Ready(()); }
        let c = cur();
        match self.reg {
            // Re-polled: refresh the stored waker so the latest task context is the one woken.
            Some(s) => { let mut tw = c.twakers.borrow_mut();
                if let Some(w) = tw.get_mut(&s) { if !w.will_wake(cx.waker()) { *w = cx.waker().clone() } } }
            None => {
                let s = c.tseq.get(); c.tseq.set(s + 1);
                c.timers.borrow_mut().push(std::cmp::Reverse((self.dl, s)));
                c.twakers.borrow_mut().insert(s, cx.waker().clone());
                self.reg = Some(s);
            }
        }
        Poll::Pending
    }
}

fn register(fd: RawFd) -> std::io::Result<()> {
    let c = cur();
    let mut ev = libc::epoll_event { events: (libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLET) as u32, u64: fd as u64 };
    // SAFETY: valid epfd and fd, live epoll_event.
    if unsafe { libc::epoll_ctl(c.epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 { return Err(std::io::Error::last_os_error()); }
    c.io.borrow_mut().insert(fd, Io { r: None, w: None });
    Ok(())
}
fn deregister(fd: RawFd) {
    if let Some(c) = CUR.with(|c| c.borrow().clone()) {
        c.io.borrow_mut().remove(&fd);
        // SAFETY: removing an fd we registered. Errors ignored: the fd is closed straight after,
        // which removes it as well.
        unsafe { libc::epoll_ctl(c.epfd, libc::EPOLL_CTL_DEL, fd, std::ptr::null_mut()) };
    }
}
fn wait_io(fd: RawFd, write: bool, cx: &mut Context<'_>) {
    let c = cur(); let mut io = c.io.borrow_mut();
    if let Some(e) = io.get_mut(&fd) { if write { e.w = Some(cx.waker().clone()) } else { e.r = Some(cx.waker().clone()) } }
}
fn would_block(e: &std::io::Error) -> bool { e.kind() == std::io::ErrorKind::WouldBlock }

pub struct TcpListener { l: std::net::TcpListener }
impl TcpListener {
    pub async fn bind(a: &str) -> std::io::Result<Self> {
        let l = std::net::TcpListener::bind(a)?; l.set_nonblocking(true)?; register(l.as_raw_fd())?; Ok(TcpListener { l })
    }
    pub fn local_addr(&self) -> std::io::Result<std::net::SocketAddr> { self.l.local_addr() }
    pub async fn accept(&self) -> std::io::Result<(TcpStream, std::net::SocketAddr)> {
        std::future::poll_fn(|cx| match self.l.accept() {
            Ok((s, a)) => Poll::Ready(TcpStream::from_std(s).map(|s| (s, a))),
            Err(e) if would_block(&e) => { wait_io(self.l.as_raw_fd(), false, cx); Poll::Pending }
            Err(e) => Poll::Ready(Err(e)),
        }).await
    }
}
impl Drop for TcpListener { fn drop(&mut self) { deregister(self.l.as_raw_fd()) } }

pub struct TcpStream { s: std::net::TcpStream }
impl TcpStream {
    fn from_std(s: std::net::TcpStream) -> std::io::Result<Self> { s.set_nonblocking(true)?; register(s.as_raw_fd())?; Ok(TcpStream { s }) }
    /// Loopback-only harness: a blocking connect completes against an already-bound listener's backlog.
    pub async fn connect(a: std::net::SocketAddr) -> std::io::Result<Self> { Self::from_std(std::net::TcpStream::connect(a)?) }
    pub fn set_nodelay(&self, v: bool) -> std::io::Result<()> { self.s.set_nodelay(v) }
    pub async fn read_exact(&mut self, b: &mut [u8]) -> std::io::Result<()> {
        let mut n = 0;
        std::future::poll_fn(|cx| { loop {
            if n == b.len() { return Poll::Ready(Ok(())); }
            match self.s.read(&mut b[n..]) {
                Ok(0) => return Poll::Ready(Err(std::io::ErrorKind::UnexpectedEof.into())),
                Ok(k) => n += k,
                Err(e) if would_block(&e) => { wait_io(self.s.as_raw_fd(), false, cx); return Poll::Pending }
                Err(e) => return Poll::Ready(Err(e)),
            } } }).await
    }
    pub async fn write_all(&mut self, b: &[u8]) -> std::io::Result<()> {
        let mut n = 0;
        std::future::poll_fn(|cx| { loop {
            if n == b.len() { return Poll::Ready(Ok(())); }
            match self.s.write(&b[n..]) {
                Ok(k) => n += k,
                Err(e) if would_block(&e) => { wait_io(self.s.as_raw_fd(), true, cx); return Poll::Pending }
                Err(e) => return Poll::Ready(Err(e)),
            } } }).await
    }
}
impl Drop for TcpStream { fn drop(&mut self) { deregister(self.s.as_raw_fd()) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_knobs_are_the_base() {
        let p = parse("{}").unwrap();
        assert_eq!(p, Parsed { tuning: Tuning::default(), pin_core: None, cached_wakers: false, never_park: false,
            local_queue: false, reuse_batch: false, skip_idle_poll: false, io_every: IO_EVERY_DEFAULT });
        assert_eq!(p.tuning.timer, TimerMode::Base);
    }

    #[test]
    fn every_switch_parses() {
        let p = parse(r#"{"timer":"timerfd","event_interval":61,"spin_us":50,"pin_core":3,"cached_wakers":true}"#).unwrap();
        assert_eq!(p.tuning, Tuning { timer: TimerMode::Timerfd, event_interval: Some(61), spin_us: 50 });
        assert_eq!((p.pin_core, p.cached_wakers, p.never_park), (Some(3), true, false));
        assert_eq!(parse(r#"{"timer":"pwait2"}"#).unwrap().tuning.timer, TimerMode::Pwait2);
        assert!(parse(r#"{"never_park":true}"#).unwrap().never_park);
        let q = parse(r#"{"local_queue":true,"reuse_batch":true,"skip_idle_poll":true,"io_every":8}"#).unwrap();
        assert!(q.local_queue && q.reuse_batch && q.skip_idle_poll);
        assert_eq!(q.io_every, 8);
        assert_eq!(parse(r#"{"skip_idle_poll":true}"#).unwrap().io_every, IO_EVERY_DEFAULT);
    }

    #[test]
    fn unknown_key_and_bad_values_are_refused() {
        assert!(parse(r#"{"driver":"uring"}"#).unwrap_err().contains("unsupported setting driver"));
        assert!(parse(r#"{"timer_slack_ns":1}"#).unwrap_err().contains("unsupported setting timer_slack_ns"));
        assert!(parse(r#"{"event_interval":"61"}"#).unwrap_err().contains("unsupported value event_interval"));
        for bad in [r#"{"timer":"wheel"}"#, r#"{"timer":1}"#, r#"{"event_interval":0}"#, r#"{"spin_us":0}"#,
            r#"{"spin_us":-5}"#, r#"{"spin_us":1.5}"#, r#"{"pin_core":0}"#, r#"{"cached_wakers":"yes"}"#, r#"{"never_park":1}"#,
            r#"{"event_interval":4294967296}"#, "[]", "not json",
            r#"{"local_queue":"yes"}"#, r#"{"reuse_batch":1}"#, r#"{"skip_idle_poll":"on"}"#,
            r#"{"io_every":61}"#, r#"{"skip_idle_poll":true,"io_every":0}"#, r#"{"skip_idle_poll":true,"io_every":65537}"#,
            r#"{"event_interval":61,"skip_idle_poll":true}"#] {
            assert!(parse(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn values_above_their_caps_are_refused_and_the_caps_themselves_pass() {
        assert!(parse(&format!(r#"{{"spin_us":{SPIN_US_MAX}}}"#)).is_ok());
        assert!(parse(&format!(r#"{{"spin_us":{}}}"#, SPIN_US_MAX + 1)).unwrap_err().contains("spin_us"));
        assert!(parse(&format!(r#"{{"event_interval":{EVENT_INTERVAL_MAX}}}"#)).is_ok());
        assert!(parse(&format!(r#"{{"event_interval":{}}}"#, EVENT_INTERVAL_MAX + 1)).unwrap_err().contains("event_interval"));
        assert!(parse(&format!(r#"{{"pin_core":{PIN_CORE_MAX}}}"#)).is_ok());
        assert!(parse(&format!(r#"{{"pin_core":{}}}"#, PIN_CORE_MAX + 1)).unwrap_err().contains("pin_core"));
        assert!(parse(&format!(r#"{{"skip_idle_poll":true,"io_every":{IO_EVERY_MAX}}}"#)).is_ok());
        assert!(parse(&format!(r#"{{"skip_idle_poll":true,"io_every":{}}}"#, IO_EVERY_MAX + 1)).unwrap_err().contains("io_every"));
    }

    #[test]
    fn never_park_with_timer_or_spin_is_refused() {
        assert!(parse(r#"{"never_park":true,"spin_us":10}"#).is_err());
        assert!(parse(r#"{"never_park":true,"timer":"pwait2"}"#).is_err());
        assert!(parse(r#"{"never_park":true,"event_interval":61,"pin_core":3}"#).is_ok());
        assert!(parse(r#"{"never_park":false,"spin_us":10}"#).is_ok());
    }

    #[test]
    fn skip_idle_poll_with_event_interval_is_refused() {
        assert_eq!(parse(r#"{"event_interval":61,"skip_idle_poll":true}"#).unwrap_err(),
            "skip_idle_poll cannot act when event_interval is set");
        assert!(parse(r#"{"event_interval":61}"#).is_ok());
        assert!(parse(r#"{"skip_idle_poll":true}"#).is_ok());
    }

    #[test]
    fn io_due_every_n_polls_and_never_without_an_interval() {
        let t = Tuning { event_interval: Some(61), ..Tuning::default() };
        assert!(!t.io_due(60)); assert!(t.io_due(61)); assert!(t.io_due(500));
        assert!(!Tuning::default().io_due(1_000_000));
    }

    #[test]
    fn park_base_rounds_up_to_a_whole_millisecond() {
        let us = Duration::from_micros;
        assert_eq!(park(TimerMode::Base, Some(us(100))), Park::Millis(1));
        assert_eq!(park(TimerMode::Base, Some(us(1000))), Park::Millis(1));
        assert_eq!(park(TimerMode::Base, Some(us(1001))), Park::Millis(2));
        assert_eq!(park(TimerMode::Base, Some(Duration::ZERO)), Park::Millis(0));
        assert_eq!(park(TimerMode::Base, None), Park::Millis(-1));
    }

    #[test]
    fn park_pwait2_keeps_the_nanoseconds() {
        assert_eq!(park(TimerMode::Pwait2, Some(Duration::from_micros(100))), Park::Nanos(100_000));
        assert_eq!(park(TimerMode::Pwait2, Some(Duration::from_nanos(1))), Park::Nanos(1));
        assert_eq!(park(TimerMode::Pwait2, None), Park::Millis(-1));
    }

    #[test]
    fn park_timerfd_never_arms_zero_because_zero_disarms() {
        assert_eq!(park(TimerMode::Timerfd, Some(Duration::from_micros(100))), Park::Timerfd { arm_ns: Some(100_000) });
        assert_eq!(park(TimerMode::Timerfd, Some(Duration::ZERO)), Park::Timerfd { arm_ns: Some(1) });
        assert_eq!(park(TimerMode::Timerfd, None), Park::Timerfd { arm_ns: None });
    }
}

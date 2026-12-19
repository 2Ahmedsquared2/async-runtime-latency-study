//! `mini`: our own minimal single-thread async runtime, built one design choice per
//! step (docs/mini-runtime.md). `Config::step(n, core)` selects the cumulative design
//! after step n, so each step is measured against the previous one.
//! Step 1: single-thread FIFO run queue, epoll I/O driver (edge-triggered), binary-heap
//! timers, and the thread parks in epoll_wait (eventfd for cross-thread wakes) when idle.
//! Step 2: pin the runtime thread to one core.
//! Step 3: busy-poll instead of parking (burns the core; timers checked every loop).
//! Step 4: one cached Waker per task slot (no Arc allocation per poll).
//! `Config::knobs` (runtime `mini-knob`) is not a step: each mechanism is its own switch, read from
//! ARL_KNOBS (`mini_knobs.rs`), so one can be measured alone against the base (step 1).
use std::cell::{Cell, RefCell};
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

use crate::mini_knobs::{self, Park, TimerMode, Tuning};

#[derive(Clone, Debug, PartialEq)]
pub struct Config { pub step: u8, pub pin: Option<usize>, pub busy_poll: bool, pub cached_wakers: bool, pub tuning: Tuning }
impl Config {
    /// Cumulative design after `step`; `core` is used from the pinning step on.
    /// Step 2: pin the runtime thread to `core` (never 0, the usual IRQ core).
    /// Step 3: busy-poll (epoll_wait timeout 0, no eventfd writes) instead of parking.
    /// Step 4: cache one Waker per task slot instead of allocating one per poll.
    pub fn step(step: u8, core: usize) -> Self {
        assert!((1..=4).contains(&step), "mini: unknown step {step}");
        assert!(step < 2 || core != 0, "mini: core 0 refused (IRQ core)");
        Config { step, pin: (step >= 2).then_some(core), busy_poll: step >= 3, cached_wakers: step >= 4, tuning: Tuning::default() }
    }
    /// The `mini-knob` runtime: step 1 (the base) plus the switches in `raw` (ARL_KNOBS JSON). An
    /// unknown key or value is an error, so a knob that is not wired cannot pass for the base.
    pub fn knobs(raw: &str) -> Result<Self, String> {
        let p = mini_knobs::parse(raw)?;
        Ok(Config { step: 0, pin: p.pin_core, busy_poll: p.never_park, cached_wakers: p.cached_wakers, tuning: p.tuning })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats { pub blocking_waits: u64, pub polls: u64, pub waker_allocs: u64, pub io_polls: u64 }
/// The counters the hot path updates per poll: three words, as in step 1. `io_polls` is a field of
/// its own on `Core`, so the per-poll read-modify-write does not grow (PR 105 bench: spawn +4-8%).
#[derive(Clone, Copy, Default)]
struct Counts { blocking_waits: u64, polls: u64, waker_allocs: u64 }

/// Result of a syscall, read straight after it: an error is `Err` unless its errno is `harmless`.
pub fn check_call(call: &str, r: i64, harmless: i32) -> Result<(), String> {
    if r >= 0 { return Ok(()); }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(harmless) { Ok(()) } else { Err(format!("mini: {call}: {e}")) }
}
/// Ends the run on a failed call. Not a panic: `push` also runs on the notifier thread, where a
/// panic would leave the measured task waiting for ever.
fn must(call: &str, r: i64, harmless: i32) {
    if let Err(e) = check_call(call, r, harmless) { eprintln!("{e}"); std::process::exit(2); }
}
const MAIN: usize = usize::MAX;

struct Shared { ready: Mutex<VecDeque<usize>>, efd: RawFd, notified: AtomicBool, owner: std::thread::ThreadId, busy: bool }
impl Shared {
    fn push(&self, id: usize) {
        self.ready.lock().unwrap().push_back(id);
        if !self.busy && std::thread::current().id() != self.owner && !self.notified.swap(true, SeqCst) {
            let one: u64 = 1;
            // SAFETY: efd is a live eventfd owned by the runtime; writes 8 bytes from a live u64.
            let r = unsafe { libc::write(self.efd, &one as *const u64 as *const libc::c_void, 8) };
            // EAGAIN: the counter is full, so the eventfd is readable and the wake-up happens anyway.
            must("eventfd write", r as i64, libc::EAGAIN);
        }
    }
}
impl Shared {
    /// The run queue moved out (FIFO), one lock, for the tuned loop. The base loop keeps its own
    /// `drain(..).collect()`: a collect shared by both loops is one out-of-line function and cost the
    /// base loop about 5% on spawn.
    fn take_batch(&self) -> Vec<usize> {
        let mut q = self.ready.lock().unwrap();
        let (a, b) = q.as_slices();
        let mut v = Vec::with_capacity(a.len() + b.len());
        v.extend_from_slice(a);
        v.extend_from_slice(b);
        q.clear();
        v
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
    io: RefCell<HashMap<RawFd, Io>>, stats: Cell<Counts>, io_polls: Cell<u64>, wakers: RefCell<HashMap<usize, Waker>>,
}
thread_local! { static CUR: RefCell<Option<Rc<Core>>> = const { RefCell::new(None) }; }
fn cur() -> Rc<Core> { CUR.with(|c| c.borrow().clone().expect("mini: not inside Runtime::block_on")) }

pub struct Runtime { core: Rc<Core>, slack_ns: Option<u64> }
impl Runtime {
    pub fn new(cfg: Config) -> Self { Self::try_new(cfg).unwrap_or_else(|e| panic!("{e}")) }
    /// An `Err` starting "NOT RUN" means this host cannot run the setting (the caller exits 3); any
    /// other `Err` is a setting that failed. Every fd made so far is closed on an `Err`.
    pub fn try_new(cfg: Config) -> Result<Self, String> {
        if let Some(c) = cfg.pin {
            if !core_affinity::set_for_current(core_affinity::CoreId { id: c }) { return Err(format!("mini: pinning to core {c} failed; refusing to run")); }
        }
        let slack_ns = cfg.tuning.slack_ns.map(crate::slack::apply).transpose()?;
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
            return Err("mini: epoll/eventfd/timerfd failed".into());
        }
        let tfd = want_tfd.then_some(tfd);
        let sh = Arc::new(Shared { ready: Mutex::new(VecDeque::new()), efd, notified: AtomicBool::new(false), owner: std::thread::current().id(), busy: cfg.busy_poll });
        // From here `Drop` closes the fds, so an early return is clean.
        let rt = Runtime { slack_ns, core: Rc::new(Core { cfg, sh, epfd, tfd, tasks: RefCell::new(Vec::new()), free: RefCell::new(Vec::new()),
            timers: RefCell::new(BinaryHeap::new()), twakers: RefCell::new(HashMap::new()), tseq: Cell::new(0),
            io: RefCell::new(HashMap::new()), stats: Cell::new(Counts::default()), io_polls: Cell::new(0), wakers: RefCell::new(HashMap::new()) }) };
        for fd in [Some(efd), tfd].into_iter().flatten() {
            let mut ev = libc::epoll_event { events: libc::EPOLLIN as u32, u64: fd as u64 };
            // SAFETY: valid epfd/fd and a live epoll_event.
            if unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 { return Err(format!("mini: epoll_ctl add: {}", std::io::Error::last_os_error())); }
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
    pub fn stats(&self) -> Stats { let c = self.core.stats.get(); Stats { blocking_waits: c.blocking_waits, polls: c.polls, waker_allocs: c.waker_allocs, io_polls: self.core.io_polls.get() } }
    /// True when the base loop runs this runtime: no timer, timer_slack, event_interval or spin switch.
    pub fn base_loop(&self) -> bool { self.core.cfg.tuning == Tuning::default() }
    /// The timer slack the kernel reports for the runtime thread after `timer_slack_ns` was set; `None` if it was not.
    pub fn timer_slack_ns(&self) -> Option<u64> { self.slack_ns }

    pub fn block_on<F: Future>(&self, f: F) -> F::Output {
        CUR.with(|c| *c.borrow_mut() = Some(self.core.clone()));
        let out = self.run(f);
        CUR.with(|c| *c.borrow_mut() = None);
        out
    }
    // waker, fire_timers, park_timeout_ms and poll_io_base are inline(always): both loops call them, and a helper
    // with two callers is left out of line, which the base loop did not pay in step 1.
    #[inline(always)]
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
        if self.base_loop() { self.run_base(f) } else { self.run_tuned(f) }
    }
    /// The loop of step 1, as it was before the switches: no switch code on the per-poll path. It
    /// serves every setting that acts outside the loop (pin_core, cached_wakers, never_park).
    fn run_base<F: Future>(&self, f: F) -> F::Output {
        let c = &self.core;
        let mut f = std::pin::pin!(f);
        c.sh.push(MAIN);
        let mut io_polls = 0u64; // a local, added to the Core's on the way out
        loop {
            // Drain a snapshot of the run queue (FIFO), one lock per batch.
            let batch: Vec<usize> = c.sh.ready.lock().unwrap().drain(..).collect();
            for id in batch {
                let w = self.waker(id);
                let mut cx = Context::from_waker(&w);
                let mut s = c.stats.get(); s.polls += 1; c.stats.set(s);
                if id == MAIN {
                    if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { c.io_polls.set(c.io_polls.get() + io_polls); return v; }
                    continue;
                }
                let t = c.tasks.borrow_mut().get_mut(id).and_then(Option::take);
                if let Some(mut t) = t {
                    if t.as_mut().poll(&mut cx).is_pending() { c.tasks.borrow_mut()[id] = Some(t); } else { c.free.borrow_mut().push(id); }
                }
            }
            self.fire_timers();
            let idle = c.sh.ready.lock().unwrap().is_empty();
            let timeout = if !idle || c.cfg.busy_poll { 0 } else { self.park_timeout_ms() };
            io_polls += 1;
            self.poll_io_base(timeout);
        }
    }
    /// The loop with a timer, event_interval or spin switch on.
    fn run_tuned<F: Future>(&self, f: F) -> F::Output {
        let c = &self.core;
        let mut f = std::pin::pin!(f);
        c.sh.push(MAIN);
        let tn = c.cfg.tuning;
        // Opaque on purpose: if the compiler sees `F::poll` called from both loops it keeps it out of line
        // in the base loop too, which cost spawn about 5% (PR 105 bench). The base loop calls it directly.
        let poll_main = std::hint::black_box(<F as Future>::poll as fn(Pin<&mut F>, &mut Context<'_>) -> Poll<F::Output>);
        let mut since_io = 0u32; // task polls since the last I/O poll, for event_interval
        loop {
            // Drain a snapshot of the run queue (FIFO), one lock per batch.
            let batch = c.sh.take_batch();
            for id in batch {
                let w = self.waker(id);
                let mut cx = Context::from_waker(&w);
                let mut s = c.stats.get(); s.polls += 1; c.stats.set(s);
                if id == MAIN {
                    if let Poll::Ready(v) = poll_main(f.as_mut(), &mut cx) { return v; }
                } else {
                    let t = c.tasks.borrow_mut().get_mut(id).and_then(Option::take);
                    if let Some(mut t) = t {
                        if t.as_mut().poll(&mut cx).is_pending() { c.tasks.borrow_mut()[id] = Some(t); } else { c.free.borrow_mut().push(id); }
                    }
                }
                since_io += 1;
                if tn.io_due(since_io) { self.poll_io(Park::Millis(0)); since_io = 0; }
            }
            self.fire_timers();
            let idle = c.sh.ready.lock().unwrap().is_empty();
            // With an event interval, a busy queue is served I/O by the counter above, not after every
            // batch. This holds under never_park too: that switch only removes the blocking wait.
            if tn.event_interval.is_some() && !idle { continue; }
            if idle && !c.cfg.busy_poll && tn.spin_us > 0 && self.spin(Duration::from_micros(tn.spin_us)) { since_io = 0; continue; }
            let p = if !idle || c.cfg.busy_poll { Park::Millis(0) } else { mini_knobs::park(tn.timer, self.next_timer_in()) };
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
            if !self.core.sh.ready.lock().unwrap().is_empty() { return true; }
            if Instant::now() >= end { return false; }
        }
    }
    #[inline(always)]
    fn fire_timers(&self) {
        let c = &self.core; let now = Instant::now();
        loop {
            let top = c.timers.borrow().peek().map(|r| r.0);
            match top { Some((d, s)) if d <= now => { c.timers.borrow_mut().pop(); if let Some(w) = c.twakers.borrow_mut().remove(&s) { w.wake() } } _ => break }
        }
    }
    #[inline(always)]
    fn park_timeout_ms(&self) -> i32 {
        match self.core.timers.borrow().peek() {
            None => -1,
            // epoll_wait has millisecond resolution: round up so we never wake early.
            Some(r) => { let d = r.0 .0.saturating_duration_since(Instant::now()); d.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32 }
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
    /// The `epoll_wait` of step 1: a millisecond timeout, no switch code.
    #[inline(always)]
    fn poll_io_base(&self, timeout: i32) {
        let c = &self.core;
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
        if timeout != 0 { let mut s = c.stats.get(); s.blocking_waits += 1; c.stats.set(s); }
        // SAFETY: valid epfd and a live buffer of 64 events.
        let n = unsafe { libc::epoll_wait(c.epfd, evs.as_mut_ptr(), 64, timeout) };
        // EINTR: a signal, no events; the caller's loop polls again.
        must("epoll_wait", n as i64, libc::EINTR);
        self.dispatch::<false>(&evs, n);
    }
    fn poll_io(&self, park: Park) {
        let c = &self.core;
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
        c.io_polls.set(c.io_polls.get() + 1);
        if !matches!(park, Park::Millis(0) | Park::Nanos(0)) { let mut s = c.stats.get(); s.blocking_waits += 1; c.stats.set(s); }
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
        self.dispatch::<true>(&evs, n);
    }
    /// Hand the `n` events `epoll_wait` returned to their wakers. `TFD` is false on the base loop, which has no timerfd to check for.
    #[inline(always)]
    fn dispatch<const TFD: bool>(&self, evs: &[libc::epoll_event; 64], n: i32) {
        let c = &self.core;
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
            if TFD && Some(fd) == c.tfd {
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
        _ => format!("mini: epoll_pwait2 probe: {text}"),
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

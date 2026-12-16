//! `mini`: our own minimal single-thread async runtime, built one design choice per
//! step (docs/mini-runtime.md). `Config::step(n, core)` selects the cumulative design
//! after step n, so each step is measured against the previous one.
//! Step 1: single-thread FIFO run queue, epoll I/O driver (edge-triggered), binary-heap
//! timers, and the thread parks in epoll_wait (eventfd for cross-thread wakes) when idle.
//! Step 2: pin the runtime thread to one core.
//! Step 3: busy-poll instead of parking (burns the core; timers checked every loop).
//! Step 4: one cached Waker per task slot (no Arc allocation per poll).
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

#[derive(Clone, Debug, PartialEq)]
pub struct Config { pub step: u8, pub pin: Option<usize>, pub busy_poll: bool, pub cached_wakers: bool }
impl Config {
    /// Cumulative design after `step`; `core` is used from the pinning step on.
    /// Step 2: pin the runtime thread to `core` (never 0, the usual IRQ core).
    /// Step 3: busy-poll (epoll_wait timeout 0, no eventfd writes) instead of parking.
    /// Step 4: cache one Waker per task slot instead of allocating one per poll.
    pub fn step(step: u8, core: usize) -> Self {
        assert!((1..=4).contains(&step), "mini: unknown step {step}");
        assert!(step < 2 || core != 0, "mini: core 0 refused (IRQ core)");
        Config { step, pin: (step >= 2).then_some(core), busy_poll: step >= 3, cached_wakers: step >= 4 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats { pub blocking_waits: u64, pub polls: u64, pub waker_allocs: u64 }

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
struct TaskWaker { id: usize, sh: Arc<Shared> }
impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) { self.sh.push(self.id) }
    fn wake_by_ref(self: &Arc<Self>) { self.sh.push(self.id) }
}

type Task = Pin<Box<dyn Future<Output = ()>>>;
struct Io { r: Option<Waker>, w: Option<Waker> }
struct Core {
    cfg: Config, sh: Arc<Shared>, epfd: RawFd,
    tasks: RefCell<Vec<Option<Task>>>, free: RefCell<Vec<usize>>,
    timers: RefCell<BinaryHeap<std::cmp::Reverse<(Instant, u64)>>>, twakers: RefCell<HashMap<u64, Waker>>, tseq: Cell<u64>,
    io: RefCell<HashMap<RawFd, Io>>, stats: Cell<Stats>, wakers: RefCell<HashMap<usize, Waker>>,
}
thread_local! { static CUR: RefCell<Option<Rc<Core>>> = const { RefCell::new(None) }; }
fn cur() -> Rc<Core> { CUR.with(|c| c.borrow().clone().expect("mini: not inside Runtime::block_on")) }

pub struct Runtime { core: Rc<Core> }
impl Runtime {
    pub fn new(cfg: Config) -> Self {
        if let Some(c) = cfg.pin {
            assert!(core_affinity::set_for_current(core_affinity::CoreId { id: c }), "mini: pinning to core {c} failed; refusing to run");
        }
        // SAFETY: plain syscalls creating fds owned by this runtime (closed in Drop).
        let (epfd, efd) = unsafe { (libc::epoll_create1(libc::EPOLL_CLOEXEC), libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC)) };
        assert!(epfd >= 0 && efd >= 0, "mini: epoll/eventfd failed");
        let mut ev = libc::epoll_event { events: libc::EPOLLIN as u32, u64: efd as u64 };
        // SAFETY: valid epfd/efd and a live epoll_event.
        assert_eq!(unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, efd, &mut ev) }, 0);
        let sh = Arc::new(Shared { ready: Mutex::new(VecDeque::new()), efd, notified: AtomicBool::new(false), owner: std::thread::current().id(), busy: cfg.busy_poll });
        Runtime { core: Rc::new(Core { cfg, sh, epfd, tasks: RefCell::new(Vec::new()), free: RefCell::new(Vec::new()),
            timers: RefCell::new(BinaryHeap::new()), twakers: RefCell::new(HashMap::new()), tseq: Cell::new(0),
            io: RefCell::new(HashMap::new()), stats: Cell::new(Stats::default()), wakers: RefCell::new(HashMap::new()) }) }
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
        loop {
            // Drain a snapshot of the run queue (FIFO), one lock per batch.
            let batch: Vec<usize> = c.sh.ready.lock().unwrap().drain(..).collect();
            for id in batch {
                let w = self.waker(id);
                let mut cx = Context::from_waker(&w);
                let mut s = c.stats.get(); s.polls += 1; c.stats.set(s);
                if id == MAIN {
                    if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; }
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
            self.poll_io(timeout);
        }
    }
    fn fire_timers(&self) {
        let c = &self.core; let now = Instant::now();
        loop {
            let top = c.timers.borrow().peek().map(|r| r.0);
            match top { Some((d, s)) if d <= now => { c.timers.borrow_mut().pop(); if let Some(w) = c.twakers.borrow_mut().remove(&s) { w.wake() } } _ => break }
        }
    }
    fn park_timeout_ms(&self) -> i32 {
        match self.core.timers.borrow().peek() {
            None => -1,
            // epoll_wait has millisecond resolution: round up so we never wake early.
            Some(r) => { let d = r.0 .0.saturating_duration_since(Instant::now()); d.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32 }
        }
    }
    fn poll_io(&self, timeout: i32) {
        let c = &self.core;
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
        if timeout != 0 { let mut s = c.stats.get(); s.blocking_waits += 1; c.stats.set(s); }
        // SAFETY: valid epfd and a live buffer of 64 events.
        let n = unsafe { libc::epoll_wait(c.epfd, evs.as_mut_ptr(), 64, timeout) };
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
        unsafe { libc::close(self.core.epfd); libc::close(self.core.sh.efd); }
    }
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

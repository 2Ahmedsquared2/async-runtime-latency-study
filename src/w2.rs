//! W2 knobs: Linux timerfd sleeps for tokio and smol, a post-wake spinner, and
//! tokio's `driven` measuring position. Unknown values are refused so a typo
//! never silently measures the baseline.
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Release}};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `spinner_us: "forever"` keeps the spinner yielding for the whole run.
pub const SPINNER_FOREVER: u64 = u64::MAX;

static ACTIVE: Mutex<Option<Arc<Spinner>>> = Mutex::new(None);

pub fn parse_timer(k: &Map<String, Value>, runtime: &str, wl: &str) -> Result<bool, String> {
    let Some(v) = k.get("timer") else { return Ok(false); };
    let Some(t) = v.as_str() else { return Err(format!("unsupported value timer={v}")); };
    if t != "timerfd" { return Err(format!("unknown timer {t}")); }
    if runtime != "tokio-knob" && runtime != "smol" && runtime != "smol-knob" {
        return Err(format!("timer=timerfd is only for tokio-knob and smol, not {runtime}"));
    }
    if wl != "timer1ms" { return Err(format!("timer=timerfd applies only to timer1ms, not {wl}")); }
    linux_timerfd()?;
    Ok(true)
}

pub fn parse_spinner_us(k: &Map<String, Value>) -> Result<u64, String> {
    match k.get("spinner_us") {
        None => Ok(0),
        Some(Value::String(s)) if s == "forever" => Ok(SPINNER_FOREVER),
        Some(v) => v.as_u64().ok_or_else(|| format!("unsupported value spinner_us={v}")),
    }
}

/// Tokio accepts `spinner_us` only with the worker-driven position: on the
/// measuring thread, `block_on` still parks.
pub fn refuse_tokio_spinner_without_driven(spinner_us: u64, driven: bool) -> Result<(), String> {
    if spinner_us > 0 && !driven {
        Err("spinner_us needs driven=true: on the measuring thread block_on still parks".into())
    } else {
        Ok(())
    }
}

pub fn parse_driven(k: &Map<String, Value>) -> Result<Option<bool>, String> {
    match k.get("driven") {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(v) => Err(format!("driven: expected a bool, got {v}")),
    }
}

pub fn position_name(driven: bool) -> &'static str {
    if driven { "worker" } else { "block_on" }
}

fn linux_timerfd() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    { Ok(()) }
    #[cfg(not(target_os = "linux"))]
    { Err("NOT RUN: timer=timerfd is Linux-only".into()) }
}

pub fn mark_wake() {
    if let Some(s) = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { s.mark(); }
}

pub fn activate_spinner(us: u64) -> Option<Arc<Spinner>> {
    if us == 0 { return None; }
    let s = Arc::new(Spinner::new(us));
    s.mark();
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
    Some(s)
}

pub fn deactivate_spinner() {
    if let Some(s) = ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take() { s.stop(); }
}

pub struct Spinner {
    us: u64,
    origin: Instant,
    last_ns: AtomicU64,
    stop: AtomicBool,
    ev: event_listener::Event,
}

impl Spinner {
    fn new(us: u64) -> Self {
        Spinner { us, origin: Instant::now(), last_ns: AtomicU64::new(0), stop: AtomicBool::new(false), ev: event_listener::Event::new() }
    }
    fn mark(&self) {
        self.last_ns.store(self.origin.elapsed().as_nanos() as u64, Release);
        self.ev.notify(usize::MAX);
    }
    fn stop(&self) {
        self.stop.store(true, Release);
        self.ev.notify(usize::MAX);
    }
    fn spinning(&self) -> bool {
        if self.us == SPINNER_FOREVER { return true; }
        let last = self.last_ns.load(Acquire);
        let now = self.origin.elapsed().as_nanos() as u64;
        now.saturating_sub(last) < self.us.saturating_mul(1_000)
    }
    /// Yield until `spinner_us` after the last measured wake, then wait for the next wake.
    pub async fn run<Y, Fut>(&self, mut yield_now: Y)
    where Y: FnMut() -> Fut, Fut: std::future::Future<Output = ()> {
        while !self.stop.load(Acquire) {
            let listener = self.ev.listen();
            if self.stop.load(Acquire) { break; }
            if self.spinning() {
                drop(listener);
                yield_now().await;
            } else {
                listener.await;
            }
        }
    }
}

/// One-shot `CLOCK_MONOTONIC` timerfd, same arming as monoio's `timerfd_sleep`.
#[cfg(target_os = "linux")]
pub fn timerfd_open() -> Result<std::os::fd::OwnedFd, String> {
    use std::os::fd::FromRawFd;
    // SAFETY: plain syscall; the fd is owned by the OwnedFd below.
    let fd = unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC | libc::TFD_NONBLOCK) };
    if fd < 0 { return Err(format!("timerfd_create: {}", std::io::Error::last_os_error())); }
    Ok(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })
}

#[cfg(target_os = "linux")]
pub fn timerfd_arm(fd: std::os::fd::RawFd, d: Duration) -> Result<(), String> {
    let its = libc::itimerspec {
        it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
        it_value: libc::timespec { tv_sec: d.as_secs() as _, tv_nsec: d.subsec_nanos() as _ },
    };
    // SAFETY: valid timerfd, pointer to a live itimerspec.
    let r = unsafe { libc::timerfd_settime(fd, 0, &its, std::ptr::null_mut()) };
    if r != 0 { return Err(format!("timerfd_settime: {}", std::io::Error::last_os_error())); }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn timerfd_read_count(fd: std::os::fd::RawFd) -> std::io::Result<()> {
    let mut buf = [0u8; 8];
    // SAFETY: valid timerfd, 8-byte expiry count buffer.
    let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, 8) };
    if n < 0 { return Err(std::io::Error::last_os_error()); }
    if n != 8 { return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "timerfd read")); }
    Ok(())
}

/// Await timerfd readability through tokio's `AsyncFd`, then read the 8-byte expiry count.
#[cfg(target_os = "linux")]
pub async fn tokio_timerfd_sleep(fd: &tokio::io::unix::AsyncFd<std::os::fd::OwnedFd>, d: Duration) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    timerfd_arm(fd.as_raw_fd(), d)?;
    loop {
        let mut guard = fd.readable().await.map_err(|e| format!("timerfd readable: {e}"))?;
        match guard.try_io(|inner| timerfd_read_count(inner.as_raw_fd())) {
            Ok(r) => return r.map_err(|e| format!("timerfd read: {e}")),
            Err(_) => continue,
        }
    }
}

/// Await timerfd readability through `async_io::Async` (`smol::Async`), then read the expiry count.
#[cfg(target_os = "linux")]
pub async fn smol_timerfd_sleep(fd: &smol::Async<std::os::fd::OwnedFd>, d: Duration) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    timerfd_arm(fd.as_raw_fd(), d)?;
    fd.read_with(|inner| timerfd_read_count(inner.as_raw_fd())).await.map_err(|e| format!("timerfd read: {e}"))
}

/// monoio and the other thread-per-core runtimes have no public `yield_now`; this is the usual one-poll yield.
pub async fn yield_once() {
    YieldOnce(false).await
}
struct YieldOnce(bool);
impl std::future::Future for YieldOnce {
    type Output = ();
    fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<()> {
        if self.0 { std::task::Poll::Ready(()) } else { self.0 = true; cx.waker().wake_by_ref(); std::task::Poll::Pending }
    }
}

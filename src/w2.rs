//! W2 knobs: Linux timerfd sleeps for tokio and smol, a post-wake spinner, and
//! tokio's `driven` measuring position. Unknown values are refused so a typo
//! never silently measures the baseline.
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// `spinner_us: "forever"` keeps the spinner yielding for the whole run.
pub const SPINNER_FOREVER: u64 = u64::MAX;

/// One relaxed load on the knob-free path: no spinner, no lock, no stamp.
static SPINNER_ON: AtomicBool = AtomicBool::new(false);
/// Set while a finite spinner runs, the only kind that reads the mark. Read by `mark_tick` alone.
static TICK_MARK_ON: AtomicBool = AtomicBool::new(false);
static LAST_WAKE_NS: AtomicU64 = AtomicU64::new(0);
static SPINNER_US: AtomicU64 = AtomicU64::new(0);
static STOP: AtomicBool = AtomicBool::new(true);
static WAKE: event_listener::Event = event_listener::Event::new();
static CLOCK: OnceLock<Instant> = OnceLock::new();

/// Successful 8-byte timerfd reads in the measured section.
pub static TIMERFD_READS: AtomicU64 = AtomicU64::new(0);

fn now_ns() -> u64 {
    CLOCK.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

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
        Some(v) => match v.as_u64() {
            Some(us) if us <= SPINNER_MAX_US => Ok(us),
            Some(us) => Err(format!("spinner_us={us} is above the {SPINNER_MAX_US} us bound: a longer finite spin acts as \"forever\" (write that instead, where it is allowed)")),
            None => Err(format!("unsupported value spinner_us={v}")),
        },
    }
}

/// The longest finite spin accepted (1 s). A finite value past a trial's length acts as
/// "forever", which monoio and glommio refuse, so it must not slip past that refusal.
pub const SPINNER_MAX_US: u64 = 1_000_000;

/// `current_thread` runs the spawned tasks, the spinner included, and the measured body on the thread that calls `block_on`.
fn current_thread(settings: &Map<String, Value>) -> bool {
    settings.get("flavor").and_then(Value::as_str) == Some("current_thread")
}

/// Tokio's multi-thread flavor accepts `spinner_us` only with the worker-driven position: on the
/// measuring thread, `block_on` still parks.
pub fn refuse_tokio_spinner_without_driven(spinner_us: u64, driven: bool, settings: &Map<String, Value>) -> Result<(), String> {
    if spinner_us > 0 && !driven && !current_thread(settings) {
        Err("spinner_us needs driven=true: on the measuring thread block_on still parks".into())
    } else {
        Ok(())
    }
}

/// `pin_core` must pin the measured thread and nothing beside it, or the run is refused.
/// `tuned_rt::tokio_runtime` applies it.
pub fn refuse_tokio_pin_core(settings: &Map<String, Value>, driven: bool) -> Result<(), String> {
    if !settings.contains_key("pin_core") { return Ok(()); }
    if let Some(k) = ["pinned", "pinned_cores"].into_iter().find(|k| settings.contains_key(*k)) {
        return Err(format!("pin_core beside {k}: both place the runtime, give one"));
    }
    if current_thread(settings) { return Ok(()); }
    if !driven { return Err("pin_core needs driven=true: it pins the worker, and block_on measures on another thread".into()); }
    if settings.get("worker_threads").and_then(Value::as_u64) != Some(1) {
        return Err("pin_core needs worker_threads=1: more workers would share the core".into());
    }
    Ok(())
}

/// With more than one worker, an idle worker may hold the I/O driver in `epoll_wait`.
pub fn refuse_tokio_spinner_workers(spinner_us: u64, settings: &Map<String, Value>) -> Result<(), String> {
    if spinner_us == 0 || current_thread(settings) { return Ok(()); }
    match settings.get("worker_threads").and_then(Value::as_u64) {
        Some(1) => Ok(()),
        Some(n) => Err(format!("spinner_us needs worker_threads=1: another idle worker may hold the I/O driver in epoll_wait (got worker_threads={n})")),
        None => Err("spinner_us needs worker_threads=1: another idle worker may hold the I/O driver in epoll_wait".into()),
    }
}

/// monoio processes its timer wheel only after a park, so a yielding spinner starves builtin sleeps.
pub fn refuse_monoio_spinner_on_builtin_timer(spinner_us: u64, wl: &str, timerfd: bool) -> Result<(), String> {
    if spinner_us > 0 && (wl == "timer1ms" || wl == "timer100us") && !timerfd {
        Err("spinner_us on monoio timer workloads needs timer=timerfd: the builtin timer wheel is processed only after a park, so a yielding spinner starves it".into())
    } else if spinner_us > 0 && wl == "wake" {
        Err("spinner_us on monoio wake is refused: monoio takes a wake sent from another thread only inside park, so a yielding spinner holds the wake until it stops".into())
    } else {
        Ok(())
    }
}

/// glommio takes a wake from another thread only when it parks or preempts.
pub fn refuse_glommio_spinner_on_wake(spinner_us: u64, wl: &str) -> Result<(), String> {
    if spinner_us > 0 && wl == "wake" {
        Err("spinner_us on glommio wake is refused: glommio takes a wake sent from another thread only when it parks or preempts, so a yielding spinner holds the wake until it stops".into())
    } else {
        Ok(())
    }
}

/// monoio and glommio handle timers and cross-thread wakes only in park or preemption.
pub fn refuse_never_ending_spinner(runtime: &str, spinner_us: u64) -> Result<(), String> {
    if spinner_us == SPINNER_FOREVER && (runtime == "monoio-knob" || runtime == "glommio-knob") {
        Err(format!("spinner_us=\"forever\" on {runtime} is refused: the runtime handles timers and cross-thread wakes only in park or preemption, so a never-ending spinner starves the measurement"))
    } else {
        Ok(())
    }
}

/// On monoio and glommio a self-waking spinner keeps the task queue full, so timers and I/O
/// are served only when the spin window closes. A spinner is accepted there only on a timer
/// workload and only when its window is no longer than the timer interval; past that, each
/// sample is held until the window ends.
pub fn refuse_spinner_past_interval(runtime: &str, spinner_us: u64, wl: &str) -> Result<(), String> {
    if spinner_us == 0 || !(runtime == "monoio-knob" || runtime == "glommio-knob") {
        return Ok(());
    }
    let interval_us = match wl {
        "timer1ms" => 1_000,
        "timer100us" => 100,
        _ => return Err(format!("spinner_us on {runtime} {wl} is refused: the runtime serves I/O and timers only when the spin window closes, so a spinner delays every sample; it is accepted on timer1ms and timer100us only")),
    };
    if spinner_us > interval_us {
        Err(format!("spinner_us={spinner_us} on {runtime} {wl} is refused: it is longer than the {interval_us} us timer interval, and the runtime serves the timer only when the spin window closes, so each sample would be held late"))
    } else {
        Ok(())
    }
}

/// tokio-knob needs an explicit flavor when a W2 timer or driven knob is set.
pub fn refuse_tokio_missing_flavor(k: &Map<String, Value>) -> Result<(), String> {
    if k.contains_key("flavor") {
        return Ok(());
    }
    if k.contains_key("timer") || k.contains_key("driven") {
        Err("timer or driven needs flavor".into())
    } else {
        Ok(())
    }
}

/// The values of `awake`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Awake { Turn, Op, OpNull, Helper }

/// `awake` on smol (`"turn"` and `"helper"`), compio (`"turn"` and `"op"`) and monoio (`"op"` and `"op-null"`): the thread never sleeps
/// (`crate::awake`).
/// The caller refuses the value that is not its own.
pub fn parse_awake(k: &Map<String, Value>, wl: &str) -> Result<Option<Awake>, String> {
    let way = match k.get("awake") {
        None => return Ok(None),
        Some(Value::String(s)) if s == "turn" => Awake::Turn,
        Some(Value::String(s)) if s == "op" => Awake::Op,
        Some(Value::String(s)) if s == "op-null" => Awake::OpNull,
        Some(Value::String(s)) if s == "helper" => Awake::Helper,
        Some(v) => return Err(format!("unsupported value awake={v}")),
    };
    if let Some(other) = ["spinner_us", "sqpoll_idle_ms"].into_iter().find(|o| k.contains_key(*o)) {
        return Err(format!("awake beside {other} is not wired"));
    }
    if !matches!(wl, "spawn" | "wake" | "timer1ms" | "timer100us" | "echo64" | "echo4k") {
        return Err(format!("awake is not wired for {wl}"));
    }
    Ok(Some(way))
}

/// smol's `local_executor`: the spawned tasks run on a `LocalExecutor` on the `block_on` thread, not on smol's own one.
pub fn parse_local_executor(k: &Map<String, Value>, wl: &str) -> Result<bool, String> {
    match k.get("local_executor") {
        None | Some(Value::Bool(false)) => return Ok(false),
        Some(Value::Bool(true)) => {}
        Some(v) => return Err(format!("unsupported value local_executor={v}")),
    }
    if let Some(other) = ["timer", "spinner_us"].into_iter().find(|o| k.contains_key(*o)) {
        return Err(format!("local_executor beside {other} is not wired"));
    }
    if !matches!(wl, "spawn" | "wake" | "timer1ms" | "timer100us" | "echo64" | "echo4k") {
        return Err(format!("local_executor is not wired for {wl}"));
    }
    Ok(true)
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
    if !SPINNER_ON.load(Relaxed) { return; }
    LAST_WAKE_NS.store(now_ns(), Release);
    WAKE.notify(usize::MAX);
}

/// `mark_wake` for tick to order, where the call lies inside the timed path. Without a spinner, and with one that
/// never ends, a tick costs one load of a flag. A finite `spinner_us` needs the mark: such a trial pays for a clock
/// read, a store and a notify per tick inside the timed path. No trial of the registered round has one.
pub fn mark_tick() {
    if TICK_MARK_ON.load(Relaxed) { mark_wake(); }
}

pub fn activate_spinner(us: u64) -> Option<Arc<Spinner>> {
    if us == 0 { return None; }
    SPINNER_US.store(us, Relaxed);
    STOP.store(false, Release);
    LAST_WAKE_NS.store(now_ns(), Release);
    SPINNER_ON.store(true, Release);
    TICK_MARK_ON.store(us != SPINNER_FOREVER, Release);
    Some(Arc::new(Spinner))
}

pub fn deactivate_spinner() {
    STOP.store(true, Release);
    SPINNER_ON.store(false, Release);
    TICK_MARK_ON.store(false, Release);
    WAKE.notify(usize::MAX);
}

pub struct Spinner;

impl Spinner {
    fn spinning(&self) -> bool {
        let us = SPINNER_US.load(Relaxed);
        if us == SPINNER_FOREVER { return true; }
        let last = LAST_WAKE_NS.load(Acquire);
        now_ns().saturating_sub(last) < us.saturating_mul(1_000)
    }
    /// Yield until `spinner_us` after the last measured wake, then wait for the next wake.
    pub async fn run<Y, Fut>(&self, mut yield_now: Y)
    where Y: FnMut() -> Fut, Fut: std::future::Future<Output = ()> {
        while !STOP.load(Acquire) {
            let listener = WAKE.listen();
            if STOP.load(Acquire) { break; }
            if self.spinning() {
                drop(listener);
                yield_now().await;
            } else {
                listener.await;
            }
        }
    }
}

pub fn timerfd_reads() -> u64 {
    TIMERFD_READS.load(Relaxed)
}

pub fn reset_timerfd_reads() {
    TIMERFD_READS.store(0, Relaxed);
}

/// Lateness from the intended deadline, so the arming syscall is outside the sample.
pub fn late_after_deadline(deadline: Instant, d: Duration) -> u64 {
    let now = Instant::now();
    let elapsed = if now >= deadline {
        d + now.duration_since(deadline)
    } else {
        d.saturating_sub(deadline.duration_since(now))
    };
    crate::workloads::timer_late_ns(elapsed, d, &crate::workloads::EARLY_WAKEUPS)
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
fn add_duration(ts: libc::timespec, d: Duration) -> libc::timespec {
    let mut nsec = ts.tv_nsec as i128 + d.subsec_nanos() as i128;
    let mut sec = ts.tv_sec as i128 + d.as_secs() as i128;
    if nsec >= 1_000_000_000 {
        sec += nsec / 1_000_000_000;
        nsec %= 1_000_000_000;
    }
    libc::timespec { tv_sec: sec as _, tv_nsec: nsec as _ }
}

/// Arm `fd` to fire at `deadline` (`TFD_TIMER_ABSTIME` on `CLOCK_MONOTONIC`).
#[cfg(target_os = "linux")]
pub fn timerfd_arm_deadline(fd: std::os::fd::RawFd, deadline: Instant) -> Result<(), String> {
    let mut now_ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes a timespec for CLOCK_MONOTONIC.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now_ts) };
    if rc != 0 { return Err(format!("clock_gettime: {}", std::io::Error::last_os_error())); }
    let now = Instant::now();
    let wait = if deadline > now { deadline.duration_since(now) } else { Duration::ZERO };
    let its = libc::itimerspec {
        it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
        it_value: add_duration(now_ts, wait),
    };
    // SAFETY: valid timerfd, pointer to a live itimerspec.
    let r = unsafe { libc::timerfd_settime(fd, libc::TFD_TIMER_ABSTIME, &its, std::ptr::null_mut()) };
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
    TIMERFD_READS.fetch_add(1, Relaxed);
    Ok(())
}

/// Arm at `now + d`, await timerfd readability through tokio's `AsyncFd`, then read the expiry count.
/// Returns the intended deadline so lateness is measured from that instant.
#[cfg(target_os = "linux")]
pub async fn tokio_timerfd_sleep(fd: &tokio::io::unix::AsyncFd<std::os::fd::OwnedFd>, d: Duration) -> Result<Instant, String> {
    use std::os::fd::AsRawFd;
    let deadline = Instant::now() + d;
    timerfd_arm_deadline(fd.as_raw_fd(), deadline)?;
    loop {
        let mut guard = fd.readable().await.map_err(|e| format!("timerfd readable: {e}"))?;
        match guard.try_io(|inner| timerfd_read_count(inner.as_raw_fd())) {
            Ok(r) => return r.map(|()| deadline).map_err(|e| format!("timerfd read: {e}")),
            Err(_) => continue,
        }
    }
}

/// Arm at `now + d`, await timerfd readability through `async_io::Async` (`smol::Async`), then read the expiry count.
#[cfg(target_os = "linux")]
pub async fn smol_timerfd_sleep(fd: &smol::Async<std::os::fd::OwnedFd>, d: Duration) -> Result<Instant, String> {
    use std::os::fd::AsRawFd;
    let deadline = Instant::now() + d;
    timerfd_arm_deadline(fd.as_raw_fd(), deadline)?;
    fd.read_with(|inner| timerfd_read_count(inner.as_raw_fd())).await.map_err(|e| format!("timerfd read: {e}"))?;
    Ok(deadline)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::t2o::{Program, MSG};

    /// Whether `f` moved the mark, and whether it woke a waiting spinner.
    fn marks(f: impl FnOnce()) -> (bool, bool) {
        const UNTOUCHED: u64 = u64::MAX;
        LAST_WAKE_NS.store(UNTOUCHED, Release);
        let mut listener = WAKE.listen();
        f();
        let woken = futures_lite::future::block_on(futures_lite::future::poll_once(&mut listener)).is_some();
        (LAST_WAKE_NS.load(Acquire) != UNTOUCHED, woken)
    }

    /// The spinner's state is global, so the checks run in a process of their own, away from the other tests.
    #[test]
    fn a_tick_pays_for_the_mark_only_when_the_spinner_reads_it() {
        const CHILD: &str = "ARL_TEST_TICK_MARK_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let o = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "w2::tests::a_tick_pays_for_the_mark_only_when_the_spinner_reads_it", "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            assert!(o.status.success() && text.contains("1 passed"), "{text}");
            return;
        }
        let tick = || { Program::default().on_tick(&[0; MSG]); };
        assert_eq!(marks(tick), (false, false), "no spinner: a tick");
        assert_eq!(marks(mark_wake), (false, false), "no spinner: mark_wake");
        // A finite spinner first, so that the never-ending one also shows that nothing is left over from it.
        let _finite = activate_spinner(50);
        assert_eq!(marks(tick), (true, true), "finite spinner: a tick");
        assert_eq!(marks(mark_wake), (true, true), "finite spinner: mark_wake");
        deactivate_spinner();
        assert_eq!(marks(tick), (false, false), "stopped spinner: a tick");
        let _forever = activate_spinner(SPINNER_FOREVER);
        assert_eq!(marks(mark_wake), (true, true), "never-ending spinner: mark_wake, as the older workloads call it");
        assert_eq!(marks(tick), (false, false), "never-ending spinner: a tick");
    }
}

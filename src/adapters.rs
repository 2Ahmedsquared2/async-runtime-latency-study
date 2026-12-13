//! Knob-sweep adapters (docs/knob-sweep-plan.md): glommio-knob, monoio-knob and the
//! no-runtime busy-poll control. Same workloads as tokio/smol (spawn, wake,
//! timer100us/timer1ms, echo64/echo4k); settings come from ARL_KNOBS and unknown
//! keys are refused so a typo never silently measures the baseline.
use hdrhistogram::Histogram;
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Release}};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Knobs = Map<String, Value>;
fn hist() -> Histogram<u64> { Histogram::new_with_bounds(1, 60_000_000_000, 3).unwrap() }
pub(crate) fn check(k: &Knobs, allowed: &[&str]) -> Result<(), String> {
    for key in k.keys() { if !allowed.contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); } }
    Ok(())
}
fn num(k: &Knobs, n: &str) -> Option<u64> { k.get(n).and_then(Value::as_u64) }
fn nodelay(k: &Knobs) -> bool { k.get("nodelay").and_then(Value::as_bool).unwrap_or(true) }
fn timer_d(wl: &str) -> Duration { if wl == "timer100us" { Duration::from_micros(100) } else { Duration::from_millis(1) } }
fn echo_size(wl: &str) -> usize { if wl == "echo64" { 64 } else { 4096 } }
fn pin(k: &Knobs) -> Result<(), String> {
    if let Some(c) = num(k, "pin_core") {
        let id = core_affinity::CoreId { id: c as usize };
        if !core_affinity::set_for_current(id) { return Err(format!("could not pin to core {c}")); }
    }
    Ok(())
}
/// Prefix for a kernel refusal of an io_uring setup knob: main.rs exits 4, writes no
/// result, and the analysis reports the cell as NOT RUN (never a silent baseline).
pub const NOT_RUN: &str = "NOT RUN:";
/// SQPOLL kernel thread idle time before it sleeps (same as configs/tuned/compio/u1.json).
pub const SQPOLL_IDLE_MS: u32 = 2000;
/// The `uring` setup mode, if any; values outside `allowed` are refused (exit 2).
fn uring_mode(k: &Knobs, allowed: &[&'static str]) -> Result<Option<&'static str>, String> {
    match k.get("uring") {
        None => Ok(None),
        Some(Value::String(v)) => allowed.iter().find(|a| **a == v).map(|a| Some(*a)).ok_or_else(|| format!("unsupported uring mode {v}")),
        Some(v) => Err(format!("uring must be a string, got {v}")),
    }
}
/// io_uring ring setup flags for one knob (monoio passes this builder to the ring).
fn uring_setup(mode: &str) -> io_uring::Builder {
    let mut b = io_uring::IoUring::builder();
    match mode {
        "sqpoll" => { b.setup_sqpoll(SQPOLL_IDLE_MS); }
        "coop_taskrun" => { b.setup_coop_taskrun(); }
        // The kernel requires SINGLE_ISSUER with DEFER_TASKRUN; monoio submits only from the block_on thread.
        "defer_taskrun" => { b.setup_single_issuer().setup_defer_taskrun(); }
        _ => unreachable!("uring_mode filters modes"),
    }
    b
}
/// Ring construction with a setup knob: an error is the kernel refusing it -> NOT RUN.
/// ARL_FORCE_URING_REFUSE=1 simulates that refusal for tests.
pub(crate) fn refusal<T>(r: std::io::Result<T>) -> Result<T, String> {
    if std::env::var_os("ARL_FORCE_URING_REFUSE").is_some() { return Err(format!("{NOT_RUN} io_uring setup refused (forced by ARL_FORCE_URING_REFUSE)")); }
    r.map_err(|e| format!("{NOT_RUN} kernel refused io_uring setup: {e}"))
}
/// Warm up for `w`, then record `body` (ns) for `m`. Inline so `.await` works in `body`.
macro_rules! lp { ($w:expr, $m:expr, $body:expr) => {{
    let end = Instant::now() + $w; while Instant::now() < end { let _: u64 = $body; }
    let mut h = hist(); let end = Instant::now() + $m;
    while Instant::now() < end { let v: u64 = $body; h.record(v.max(1)).unwrap(); } h }}; }

/// Wake: one notifier thread stamps the time, then notifies (same as main.rs).
struct Notifier { ev: Arc<event_listener::Event>, stamp: Arc<AtomicU64>, base: Instant, tx: Option<std::sync::mpsc::Sender<()>>, th: Option<std::thread::JoinHandle<()>> }
impl Notifier {
    fn new() -> Self {
        let ev = Arc::new(event_listener::Event::new()); let stamp = Arc::new(AtomicU64::new(0)); let base = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel::<()>(); let (e2, s2) = (ev.clone(), stamp.clone());
        let th = std::thread::spawn(move || { for () in rx { s2.store(base.elapsed().as_nanos() as u64, Release); e2.notify(1); } });
        Notifier { ev, stamp, base, tx: Some(tx), th: Some(th) }
    }
    fn lag(&self) -> u64 { (self.base.elapsed().as_nanos() as u64).saturating_sub(self.stamp.load(Acquire)) }
}
impl Drop for Notifier { fn drop(&mut self) { self.tx.take(); if let Some(t) = self.th.take() { let _ = t.join(); } } }

pub fn glommio(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "spin_before_park_us", "nodelay"])?;
    use glommio::{LocalExecutorBuilder, Placement};
    let place = match num(k, "pin_core") { Some(c) => Placement::Fixed(c as usize), None => Placement::Unbound };
    let mut b = LocalExecutorBuilder::new(place);
    if let Some(us) = num(k, "spin_before_park_us") { b = b.spin_before_park(Duration::from_micros(us)); }
    let (wl, nd) = (wl.to_string(), nodelay(k));
    b.spawn(move || async move { glommio_body(&wl, w, m, nd).await }).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?
}
async fn glommio_body(wl: &str, w: Duration, m: Duration, nd: bool) -> Result<Histogram<u64>, String> {
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    Ok(match wl {
        "spawn" => lp!(w, m, { let t = Instant::now(); glommio::spawn_local(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); glommio::timer::sleep(d).await; t.elapsed().saturating_sub(d).as_nanos() as u64 }) }
        "wake" => { let n = Notifier::new(); lp!(w, m, { let l = n.ev.listen(); n.tx.as_ref().unwrap().send(()).unwrap(); l.await; n.lag() }) }
        "echo64" | "echo4k" => {
            let size = echo_size(wl);
            let l = glommio::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            glommio::spawn_local(async move { let mut s = l.accept().await.unwrap(); let _ = s.set_nodelay(nd); let mut b = vec![0u8; size];
                while s.read_exact(&mut b).await.is_ok() { if s.write_all(&b).await.is_err() { break; } } }).detach();
            let mut c = glommio::net::TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
            c.set_nodelay(nd).map_err(|e| e.to_string())?;
            let mut b = vec![1u8; size];
            lp!(w, m, { let t = Instant::now(); c.write_all(&b).await.unwrap(); c.read_exact(&mut b).await.unwrap(); t.elapsed().as_nanos() as u64 })
        }
        other => return Err(format!("glommio-knob: workload {other} not supported")),
    })
}

pub fn monoio(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "driver", "entries", "nodelay", "uring", "timer_1ms_fix"])?;
    pin(k)?;
    let nd = nodelay(k);
    let tfix = match k.get("timer_1ms_fix") { None => false, Some(Value::Bool(b)) => *b, Some(v) => return Err(format!("timer_1ms_fix must be a bool, got {v}")) };
    match k.get("driver").and_then(Value::as_str).unwrap_or("uring") {
        "uring" => {
            let mode = uring_mode(k, &["sqpoll", "coop_taskrun", "defer_taskrun"])?;
            let mut b = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new();
            if let Some(e) = num(k, "entries") { b = b.with_entries(e as u32); }
            if let Some(mode) = mode { b = b.uring_builder(uring_setup(mode)); }
            let rt = b.enable_timer().build();
            let mut rt = if mode.is_some() { refusal(rt)? } else { rt.map_err(|e| e.to_string())? };
            rt.block_on(monoio_body(wl, w, m, nd, tfix))
        }
        "legacy" => {
            if tfix { return Err("timer_1ms_fix applies only to driver=uring".into()); }
            if k.contains_key("entries") { return Err("entries applies only to driver=uring".into()); }
            if k.contains_key("uring") { return Err("uring applies only to driver=uring".into()); }
            monoio::RuntimeBuilder::<monoio::LegacyDriver>::new().enable_timer().build().map_err(|e| e.to_string())?.block_on(monoio_body(wl, w, m, nd, false))
        }
        d => Err(format!("unknown monoio driver {d}")),
    }
}
/// timer_1ms_fix: one CLOCK_MONOTONIC timerfd armed per sleep and read through the
/// ring, so the deadline has the kernel's hrtimer resolution instead of monoio's
/// whole-millisecond wheel.
struct TimerFd(monoio::fs::File);
impl TimerFd {
    fn new() -> Result<Self, String> {
        use std::os::fd::FromRawFd;
        // SAFETY: plain syscall; the fd is checked and then owned by the File.
        let fd = unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC) };
        if fd < 0 { return Err(format!("timerfd_create: {}", std::io::Error::last_os_error())); }
        // SAFETY: fd is a fresh, valid descriptor that nothing else owns.
        monoio::fs::File::from_std(unsafe { std::fs::File::from_raw_fd(fd) }).map(TimerFd).map_err(|e| e.to_string())
    }
    async fn sleep(&self, d: Duration) {
        use std::os::fd::AsRawFd;
        let its = libc::itimerspec { it_interval: libc::timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: libc::timespec { tv_sec: d.as_secs() as libc::time_t, tv_nsec: d.subsec_nanos() as libc::c_long } };
        // SAFETY: valid timerfd and a live itimerspec; old value not requested.
        let r = unsafe { libc::timerfd_settime(self.0.as_raw_fd(), 0, &its, std::ptr::null_mut()) };
        assert_eq!(r, 0, "timerfd_settime: {}", std::io::Error::last_os_error());
        let (r, _) = self.0.read_at(vec![0u8; 8], 0).await;
        assert_eq!(r.expect("timerfd read"), 8);
    }
}
async fn monoio_body(wl: &str, w: Duration, m: Duration, nd: bool, tfix: bool) -> Result<Histogram<u64>, String> {
    use monoio::io::{AsyncReadRentExt, AsyncWriteRentExt};
    Ok(match wl {
        "timer100us" | "timer1ms" if tfix => { let d = timer_d(wl); let tf = TimerFd::new()?;
            lp!(w, m, { let t = Instant::now(); tf.sleep(d).await; t.elapsed().saturating_sub(d).as_nanos() as u64 }) }
        "spawn" => lp!(w, m, { let t = Instant::now(); monoio::spawn(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); monoio::time::sleep(d).await; t.elapsed().saturating_sub(d).as_nanos() as u64 }) }
        "wake" => { let n = Notifier::new(); lp!(w, m, { let l = n.ev.listen(); n.tx.as_ref().unwrap().send(()).unwrap(); l.await; n.lag() }) }
        "echo64" | "echo4k" => {
            let size = echo_size(wl);
            let l = monoio::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            drop(monoio::spawn(async move { let (mut s, _) = l.accept().await.unwrap(); let _ = s.set_nodelay(nd); let mut b = vec![0u8; size];
                loop { let (r, bb) = s.read_exact(b).await; b = bb; if r.is_err() { break; } let (r, bb) = s.write_all(b).await; b = bb; if r.is_err() { break; } } }));
            let mut c = monoio::net::TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
            c.set_nodelay(nd).map_err(|e| e.to_string())?;
            let mut b = Some(vec![1u8; size]);
            lp!(w, m, { let t = Instant::now(); let (r, bb) = c.write_all(b.take().unwrap()).await; r.unwrap();
                let (r, bb) = c.read_exact(bb).await; r.unwrap(); b = Some(bb); t.elapsed().as_nanos() as u64 })
        }
        other => return Err(format!("monoio-knob: workload {other} not supported")),
    })
}

/// No-runtime control: one pinned thread spinning on plain state / nonblocking sockets.
/// This is the floor a runtime's numbers are compared with.
pub fn busypoll(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "busy_poll_us", "nodelay"])?;
    pin(k)?;
    use std::hint::{black_box, spin_loop};
    Ok(match wl {
        // "spawn" without a runtime = enqueue a boxed task on a local queue and run it.
        "spawn" => { let mut q: std::collections::VecDeque<Box<dyn FnOnce()>> = Default::default();
            lp!(w, m, { let t = Instant::now(); q.push_back(Box::new(|| { black_box(()); })); (q.pop_front().unwrap())(); t.elapsed().as_nanos() as u64 }) }
        "timer100us" | "timer1ms" => { let d = timer_d(wl);
            lp!(w, m, { let t = Instant::now(); let dl = t + d; while Instant::now() < dl { spin_loop() } t.elapsed().saturating_sub(d).as_nanos() as u64 }) }
        "wake" => {
            let flag = Arc::new(AtomicU64::new(0)); let stamp = Arc::new(AtomicU64::new(0)); let base = Instant::now();
            let (tx, rx) = std::sync::mpsc::channel::<()>(); let (f2, s2) = (flag.clone(), stamp.clone());
            let th = std::thread::spawn(move || { for () in rx { s2.store(base.elapsed().as_nanos() as u64, Release); f2.store(1, Release); } });
            let h = lp!(w, m, { flag.store(0, Release); tx.send(()).unwrap(); while flag.load(Acquire) == 0 { spin_loop() }
                (base.elapsed().as_nanos() as u64).saturating_sub(stamp.load(Acquire)) });
            drop(tx); th.join().unwrap(); h
        }
        "echo64" | "echo4k" => {
            let size = echo_size(wl); let nd = nodelay(k); let bp = num(k, "busy_poll_us");
            let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            let srv_core = num(k, "pin_core").map(|c| (c as usize + 1) % std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
            let srv = std::thread::spawn(move || -> Result<(), String> {
                if let Some(c) = srv_core { core_affinity::set_for_current(core_affinity::CoreId { id: c }); }
                let (mut s, _) = l.accept().map_err(|e| e.to_string())?; prep(&s, nd, bp)?; let mut b = vec![0u8; size];
                while spin_read(&mut s, &mut b).is_ok() { if spin_write(&mut s, &b).is_err() { break; } } Ok(())
            });
            let mut c = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?; prep(&c, nd, bp)?;
            let mut b = vec![1u8; size];
            let h = lp!(w, m, { let t = Instant::now(); spin_write(&mut c, &b).unwrap(); spin_read(&mut c, &mut b).unwrap(); t.elapsed().as_nanos() as u64 });
            drop(c); srv.join().map_err(|_| "server panicked".to_string())??; h
        }
        other => return Err(format!("busypoll: workload {other} not supported")),
    })
}
fn prep(s: &std::net::TcpStream, nd: bool, busy_poll_us: Option<u64>) -> Result<(), String> {
    s.set_nodelay(nd).map_err(|e| e.to_string())?; s.set_nonblocking(true).map_err(|e| e.to_string())?;
    if let Some(us) = busy_poll_us {
        use std::os::fd::AsRawFd;
        let v: libc::c_int = us as libc::c_int;
        // SAFETY: valid fd, pointer to a live c_int of the declared size.
        let r = unsafe { libc::setsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_BUSY_POLL, &v as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t) };
        if r != 0 { return Err(format!("SO_BUSY_POLL={us} refused: {}", std::io::Error::last_os_error())); }
    }
    Ok(())
}
fn spin_read(s: &mut std::net::TcpStream, b: &mut [u8]) -> std::io::Result<()> {
    use std::io::Read; let mut n = 0;
    while n < b.len() { match s.read(&mut b[n..]) { Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()), Ok(k) => n += k,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::hint::spin_loop(), Err(e) => return Err(e) } }
    Ok(())
}
fn spin_write(s: &mut std::net::TcpStream, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write; let mut n = 0;
    while n < b.len() { match s.write(&b[n..]) { Ok(k) => n += k,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::hint::spin_loop(), Err(e) => return Err(e) } }
    Ok(())
}

pub fn compio(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "event_interval", "nodelay", "uring"])?;
    pin(k)?;
    let mode = uring_mode(k, &["sqpoll"])?;
    let mut b = compio::runtime::RuntimeBuilder::new();
    if let Some(e) = num(k, "event_interval") { b.event_interval(e as usize); }
    if mode == Some("sqpoll") { let mut p = compio::driver::ProactorBuilder::new(); p.sqpoll_idle(Duration::from_millis(SQPOLL_IDLE_MS.into())); b.with_proactor(p); }
    let rt = b.build();
    let rt = if mode.is_some() { refusal(rt)? } else { rt.map_err(|e| e.to_string())? };
    let nd = nodelay(k);
    let wl = wl.to_string();
    rt.block_on(async move { compio_body(&wl, w, m, nd).await })
}
async fn compio_body(wl: &str, w: Duration, m: Duration, nd: bool) -> Result<Histogram<u64>, String> {
    use compio::io::{AsyncReadExt, AsyncWriteExt};
    Ok(match wl {
        "spawn" => lp!(w, m, { let t = Instant::now(); let _ = compio::runtime::spawn(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); compio::time::sleep(d).await; t.elapsed().saturating_sub(d).as_nanos() as u64 }) }
        "wake" => { let n = Notifier::new(); lp!(w, m, { let l = n.ev.listen(); n.tx.as_ref().unwrap().send(()).unwrap(); l.await; n.lag() }) }
        "echo64" | "echo4k" => {
            let size = echo_size(wl);
            let l = compio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?;
            let addr = l.local_addr().map_err(|e| e.to_string())?;
            compio::runtime::spawn(async move { let (mut s, _) = l.accept().await.unwrap(); let _ = set_nodelay_fd(&s, nd); let mut b = vec![0u8; size];
                loop { let compio::BufResult(r, bb) = s.read_exact(b).await; b = bb; if r.is_err() { break; }
                       let compio::BufResult(r, bb) = s.write_all(b).await; b = bb; if r.is_err() { break; } } }).detach();
            let mut c = compio::net::TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
            set_nodelay_fd(&c, nd)?;
            let mut b = Some(vec![1u8; size]);
            lp!(w, m, { let t = Instant::now(); let compio::BufResult(r, bb) = c.write_all(b.take().unwrap()).await; r.unwrap();
                let compio::BufResult(r, bb) = c.read_exact(bb).await; r.unwrap(); b = Some(bb); t.elapsed().as_nanos() as u64 })
        }
        other => return Err(format!("compio-knob: workload {other} not supported")),
    })
}

fn set_nodelay_fd<S: std::os::fd::AsRawFd>(s: &S, nd: bool) -> Result<(), String> {
    let v: libc::c_int = nd as libc::c_int;
    // SAFETY: valid fd, pointer to a live c_int of the declared size.
    let r = unsafe { libc::setsockopt(s.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_NODELAY, &v as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t) };
    if r != 0 { return Err(format!("TCP_NODELAY: {}", std::io::Error::last_os_error())); }
    Ok(())
}

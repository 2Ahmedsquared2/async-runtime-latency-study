//! Knob-sweep adapters (docs/knob-sweep-plan.md): glommio-knob, monoio-knob and the
//! no-runtime busy-poll control. Same workloads as tokio/smol (spawn, wake,
//! timer100us/timer1ms, echo64/echo4k); settings come from ARL_KNOBS and unknown
//! keys are refused so a typo never silently measures the baseline.
use hdrhistogram::Histogram;
use serde_json::{Map, Value};
use crate::workloads::{hist, planted_wait, record_ns, timer_late_ns, EARLY_WAKEUPS};
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// ARL_KNOBS object. Unknown keys are refused by each adapter's `check`.
/// W2 optional fields: `timer`, `spinner_us` (`"forever"` = never stop), and tokio `driven`.
pub type Knobs = Map<String, Value>;
pub use crate::uring_fixed::{run as uring_fixed, uring_refusal};
fn check(k: &Knobs, allowed: &[&str]) -> Result<(), String> {
    for (key, v) in k {
        if !allowed.contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); }
        // A value of the wrong type would be read as "not set" below and measure the baseline.
        let ok = match key.as_str() {
            "driver" | "timer" | "awake" => v.is_string(),
            "nodelay" | "coop_taskrun" | "defer_taskrun" | "single_issuer" => v.is_boolean(),
            "spinner_us" => v.is_u64() || v.as_str() == Some("forever"),
            _ => v.is_u64(),
        };
        if !ok { return Err(format!("unsupported value {key}={v}")); }
    }
    Ok(())
}
fn num(k: &Knobs, n: &str) -> Option<u64> { k.get(n).and_then(Value::as_u64) }
fn refuse_timer_here(k: &Knobs, runtime: &str) -> Result<(), String> {
    if k.contains_key("timer") { Err(format!("timer is not a {runtime} setting")) } else { Ok(()) }
}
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
/// Warm up for `w`, then record `body` (ns) for `m`. Inline so `.await` works in `body`.
/// `cpu_ms` is sampled after warmup and charged when the measured loop ends, before teardown.
macro_rules! lp { ($w:expr, $m:expr, $body:expr) => {{
    let end = Instant::now() + $w; while Instant::now() < end { let _: u64 = $body; crate::w2::mark_wake(); }
    EARLY_WAKEUPS.store(0, Relaxed);
    crate::w2::reset_timerfd_reads();
    let mut h = hist();
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + $m;
    while Instant::now() < end { let v: u64 = $body; crate::w2::mark_wake(); record_ns(&mut h, v); }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h }}; }

/// Wake: one notifier thread stamps the time, then notifies (same as main.rs, same placement).
struct Notifier { ev: Arc<event_listener::Event>, stamp: Arc<AtomicU64>, base: Instant, tx: Option<std::sync::mpsc::Sender<()>>, th: Option<std::thread::JoinHandle<()>> }
impl Notifier {
    fn new() -> Self {
        let ev = Arc::new(event_listener::Event::new()); let stamp = Arc::new(AtomicU64::new(0)); let base = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel::<()>(); let (e2, s2) = (ev.clone(), stamp.clone());
        let th = crate::placement::spawn_notifier(move || {
            let mut cpus = crate::placement::WakeCpus::new();
            for () in rx { s2.store(base.elapsed().as_nanos() as u64, Release); e2.notify(1); cpus.count(); }
            cpus.keep();
        });
        Notifier { ev, stamp, base, tx: Some(tx), th: Some(th) }
    }
    fn lag(&self) -> u64 { planted_wait(); (self.base.elapsed().as_nanos() as u64).saturating_sub(self.stamp.load(Acquire)) }
}
impl Drop for Notifier { fn drop(&mut self) { self.tx.take(); if let Some(t) = self.th.take() { let _ = t.join(); } } }

/// smol's `spawn` with the child task on `ex`, which the caller runs on the measured thread.
pub async fn smol_local_spawn(ex: &smol::LocalExecutor<'_>, w: Duration, m: Duration) -> Histogram<u64> {
    lp!(w, m, { let t = Instant::now(); ex.spawn(async {}).await; t.elapsed().as_nanos() as u64 })
}

/// `workloads::echo_smol` with the server on `ex`: the same loop and the same socket options.
pub async fn smol_local_echo(ex: &smol::LocalExecutor<'_>, wl: &str, w: Duration, m: Duration) -> Histogram<u64> {
    use crate::workloads::{smol_quickack, smol_sockopts, NODELAY, SMOL_QUICKACK};
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    let (size, nd) = (echo_size(wl), NODELAY.load(Relaxed));
    let l = smol::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    ex.spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let _ = s.set_nodelay(nd);
        let mut b = vec![0u8; size];
        while s.read_exact(&mut b).await.is_ok() { if s.write_all(&b).await.is_err() { break; } }
    }).detach();
    let mut c = smol::net::TcpStream::connect(addr).await.unwrap();
    let _ = c.set_nodelay(nd);
    smol_sockopts(&c);
    let quickack = SMOL_QUICKACK.load(Relaxed);
    let mut b = vec![1u8; size];
    lp!(w, m, {
        let t = Instant::now();
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        if quickack { smol_quickack(&c); }
        t.elapsed().as_nanos() as u64
    })
}

pub fn glommio(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "spin_before_park_us", "nodelay", "ring_depth", "io_memory_kb", "preempt_timer_us", "spinner_us"])?;
    refuse_timer_here(k, "glommio-knob")?;
    let spinner_us = crate::w2::parse_spinner_us(k)?;
    crate::w2::refuse_glommio_spinner_on_wake(spinner_us, wl)?;
    crate::w2::refuse_never_ending_spinner("glommio-knob", spinner_us)?;
    crate::w2::refuse_spinner_past_interval("glommio-knob", spinner_us, wl)?;
    use glommio::{LocalExecutorBuilder, Placement};
    let place = match num(k, "pin_core") { Some(c) => Placement::Fixed(c as usize), None => Placement::Unbound };
    let mut b = LocalExecutorBuilder::new(place);
    if let Some(us) = num(k, "spin_before_park_us") { b = b.spin_before_park(Duration::from_micros(us)); }
    if let Some(d) = num(k, "ring_depth") { b = b.ring_depth(d as usize); }
    if let Some(kb) = num(k, "io_memory_kb") { b = b.io_memory(kb as usize * 1024); }
    if let Some(us) = num(k, "preempt_timer_us") { b = b.preempt_timer(Duration::from_micros(us)); }
    let (wl, nd) = (wl.to_string(), nodelay(k));
    b.spawn(move || async move { with_spinner_glommio(spinner_us, glommio_body(&wl, w, m, nd)).await }).map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?
}
async fn with_spinner_glommio<F: std::future::Future<Output = Result<Histogram<u64>, String>>>(us: u64, body: F) -> Result<Histogram<u64>, String> {
    let spin = crate::w2::activate_spinner(us);
    if let Some(s) = spin.clone() { glommio::spawn_local(async move { s.run(futures_lite::future::yield_now).await; }).detach(); }
    let h = body.await;
    crate::w2::deactivate_spinner();
    h
}
async fn glommio_body(wl: &str, w: Duration, m: Duration, nd: bool) -> Result<Histogram<u64>, String> {
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    Ok(match wl {
        "spawn" => lp!(w, m, { let t = Instant::now(); glommio::spawn_local(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); glommio::timer::sleep(d).await; planted_wait(); timer_late_ns(t.elapsed(), d, &EARLY_WAKEUPS) }) }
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
        "t2o-steady" | "t2o-burst" => {
            let x = crate::t2o::Exchange::start(wl, w, m)?;
            let mut feed = glommio::net::TcpStream::connect(x.feed).await.map_err(|e| e.to_string())?;
            let mut orders = glommio::net::TcpStream::connect(x.orders).await.map_err(|e| e.to_string())?;
            for s in [&feed, &orders] { s.set_nodelay(true).map_err(|e| e.to_string())?; }
            let (mut p, mut b) = (crate::t2o::Program::default(), [0u8; crate::t2o::MSG]);
            while feed.read_exact(&mut b).await.is_ok() {
                if let Some(o) = p.on_tick(&b) { if orders.write_all(&o).await.is_err() { break; } }
            }
            x.finish()?
        }
        other => return Err(format!("glommio-knob: workload {other} not supported")),
    })
}

pub fn monoio(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "driver", "entries", "nodelay", "sqpoll_idle_ms", "sq_thread_cpu", "coop_taskrun", "defer_taskrun", "timer", "single_issuer", "cq_entries", "spinner_us", "awake"])?;
    let awake = crate::w2::parse_awake(k, wl)?;
    if let Some(crate::w2::Awake::Turn | crate::w2::Awake::Helper) = awake { return Err("monoio-knob takes awake=op and awake=op-null only".into()); }
    pin(k)?;
    let spinner_us = crate::w2::parse_spinner_us(k)?;
    let nd = nodelay(k);
    let tfd = match k.get("timer").and_then(Value::as_str) { None | Some("builtin") => false, Some("timerfd") => true, Some(t) => return Err(format!("unknown timer {t}")) };
    crate::w2::refuse_monoio_spinner_on_builtin_timer(spinner_us, wl, tfd)?;
    crate::w2::refuse_never_ending_spinner("monoio-knob", spinner_us)?;
    crate::w2::refuse_spinner_past_interval("monoio-knob", spinner_us, wl)?;
    let flag = |n: &str| k.get(n).and_then(Value::as_bool).unwrap_or(false);
    match k.get("driver").and_then(Value::as_str).unwrap_or("uring") {
        "uring" => {
            let mut urb = io_uring::IoUring::builder();
            if num(k, "sqpoll_idle_ms").is_some() && flag("defer_taskrun") { return Err("defer_taskrun cannot be combined with sqpoll_idle_ms".into()); }
            // The kernel refuses COOP_TASKRUN with SQPOLL on every version: a bad setting, not NOT RUN.
            if num(k, "sqpoll_idle_ms").is_some() && flag("coop_taskrun") { return Err("coop_taskrun cannot be combined with sqpoll_idle_ms".into()); }
            if k.contains_key("sq_thread_cpu") && num(k, "sqpoll_idle_ms").is_none() {
                return Err("sq_thread_cpu needs sqpoll_idle_ms".into());
            }
            if let Some(i) = num(k, "sqpoll_idle_ms") { urb.setup_sqpoll(u32::try_from(i).map_err(|_| format!("sqpoll_idle_ms {i} exceeds u32"))?); }
            // monoio 0.2.4 has no sq_thread_cpu method; RuntimeBuilder::uring_builder takes the
            // io_uring::Builder, and io-uring 0.6.4 exposes setup_sqpoll_cpu.
            if let Some(cpu) = num(k, "sq_thread_cpu") { urb.setup_sqpoll_cpu(u32::try_from(cpu).map_err(|_| format!("sq_thread_cpu {cpu} exceeds u32"))?); }
            if flag("coop_taskrun") { urb.setup_coop_taskrun(); }
            if flag("defer_taskrun") { urb.setup_single_issuer(); urb.setup_defer_taskrun(); }
            if flag("single_issuer") { urb.setup_single_issuer(); }
            if let Some(c) = num(k, "cq_entries") { urb.setup_cqsize(u32::try_from(c).map_err(|_| format!("cq_entries {c} exceeds u32"))?); }
            set_requested_uring_flags(k);
            let mut b = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().uring_builder(urb);
            if let Some(e) = num(k, "entries") { b = b.with_entries(e as u32); }
            let mut rt = b.enable_timer().build().map_err(not_run)?;
            let body = monoio_body(wl, w, m, nd, tfd);
            match awake {
                Some(crate::w2::Awake::Op) => crate::awake::monoio_op(&mut rt, body, || {}),
                Some(crate::w2::Awake::OpNull) => crate::awake::monoio_op_null(&mut rt, body, || {}),
                Some(crate::w2::Awake::Turn | crate::w2::Awake::Helper) => unreachable!("refused above"),
                None => rt.block_on(with_spinner_monoio(spinner_us, body)),
            }
        }
        "legacy" if awake == Some(crate::w2::Awake::Op) => Err("awake=op needs driver=uring: with epoll its wait ends without a park".into()),
        "legacy" if awake.is_some() => Err("awake=op-null needs driver=uring: epoll does not take /dev/null".into()),
        "legacy" => {
            for x in ["entries", "sqpoll_idle_ms", "sq_thread_cpu", "coop_taskrun", "defer_taskrun", "timer", "single_issuer", "cq_entries"] { if k.contains_key(x) { return Err(format!("{x} applies only to driver=uring")); } }
            monoio::RuntimeBuilder::<monoio::LegacyDriver>::new().enable_timer().build().map_err(|e| e.to_string())?.block_on(with_spinner_monoio(spinner_us, monoio_body(wl, w, m, nd, tfd)))
        }
        d => Err(format!("unknown monoio driver {d}")),
    }
}
/// A kernel refusing an io_uring setup is reported as NOT RUN (exit 3), not a failure.
/// Only EINVAL/EPERM/ENOSYS from setup mean the kernel refused; anything else is a plain error (exit 2).
fn not_run(e: std::io::Error) -> String {
    match e.raw_os_error() { Some(libc::EINVAL | libc::EPERM | libc::ENOSYS) => format!("NOT RUN: kernel refused io_uring setup: {e}"), _ => format!("io_uring setup failed: {e}") }
}
/// timerfd sleep: arm a one-shot CLOCK_MONOTONIC timerfd at the intended deadline and read it through the runtime.
async fn timerfd_sleep(f: &monoio::fs::File, d: Duration) -> Result<Instant, String> {
    use std::os::fd::AsRawFd;
    let deadline = Instant::now() + d;
    crate::w2::timerfd_arm_deadline(f.as_raw_fd(), deadline)?;
    let (r, _) = f.read_at(vec![0u8; 8], 0).await;
    r.map_err(|e| format!("timerfd read: {e}"))?;
    crate::w2::TIMERFD_READS.fetch_add(1, Relaxed);
    Ok(deadline)
}
fn timerfd() -> Result<monoio::fs::File, String> {
    use std::os::fd::FromRawFd;
    // SAFETY: plain syscall; the fd is owned by the File below.
    let fd = unsafe { libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC) };
    if fd < 0 { return Err(format!("timerfd_create: {}", std::io::Error::last_os_error())); }
    monoio::fs::File::from_std(unsafe { std::fs::File::from_raw_fd(fd) }).map_err(|e| e.to_string())
}
async fn with_spinner_monoio<F: std::future::Future<Output = Result<Histogram<u64>, String>>>(us: u64, body: F) -> Result<Histogram<u64>, String> {
    let spin = crate::w2::activate_spinner(us);
    if let Some(s) = spin.clone() { drop(monoio::spawn(async move { s.run(crate::w2::yield_once).await; })); }
    let h = body.await;
    crate::w2::deactivate_spinner();
    h
}
async fn monoio_body(wl: &str, w: Duration, m: Duration, nd: bool, tfd: bool) -> Result<Histogram<u64>, String> {
    record_uring_probe();
    use monoio::io::{AsyncReadRentExt, AsyncWriteRentExt};
    Ok(match wl {
        "spawn" => lp!(w, m, { let t = Instant::now(); monoio::spawn(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" if tfd => { let d = timer_d(wl); let f = timerfd()?; lp!(w, m, { let deadline = timerfd_sleep(&f, d).await?; planted_wait(); crate::w2::late_after_deadline(deadline, d) }) }
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); monoio::time::sleep(d).await; planted_wait(); timer_late_ns(t.elapsed(), d, &EARLY_WAKEUPS) }) }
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
        "t2o-steady" | "t2o-burst" => {
            let x = crate::t2o::Exchange::start(wl, w, m)?;
            let mut feed = monoio::net::TcpStream::connect(x.feed).await.map_err(|e| e.to_string())?;
            let mut orders = monoio::net::TcpStream::connect(x.orders).await.map_err(|e| e.to_string())?;
            for s in [&feed, &orders] { s.set_nodelay(true).map_err(|e| e.to_string())?; }
            let mut p = crate::t2o::Program::default();
            // These runtimes take the buffer and hand it back. One buffer each way, used again for every message.
            let (mut b, mut o) = (vec![0u8; crate::t2o::MSG], vec![0u8; crate::t2o::MSG]);
            loop {
                let (r, bb) = feed.read_exact(b).await;
                b = bb;
                if r.is_err() { break; }
                let t: &[u8; crate::t2o::MSG] = b[..].try_into().unwrap();
                if let Some(order) = p.on_tick(t) {
                    o.copy_from_slice(&order);
                    let (r, bb) = orders.write_all(o).await;
                    o = bb;
                    if r.is_err() { break; }
                }
            }
            x.finish()?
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
            lp!(w, m, { let t = Instant::now(); let dl = t + d; while Instant::now() < dl { spin_loop() } planted_wait(); timer_late_ns(t.elapsed(), d, &EARLY_WAKEUPS) }) }
        "wake" => {
            let flag = Arc::new(AtomicU64::new(0)); let stamp = Arc::new(AtomicU64::new(0)); let base = Instant::now();
            let (tx, rx) = std::sync::mpsc::channel::<()>(); let (f2, s2) = (flag.clone(), stamp.clone());
            let th = crate::placement::spawn_notifier(move || {
                let mut cpus = crate::placement::WakeCpus::new();
                for () in rx { s2.store(base.elapsed().as_nanos() as u64, Release); f2.store(1, Release); cpus.count(); }
                cpus.keep();
            });
            let h = lp!(w, m, { flag.store(0, Release); tx.send(()).unwrap(); while flag.load(Acquire) == 0 { spin_loop() } planted_wait();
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
        "t2o-steady" | "t2o-burst" => {
            let x = crate::t2o::Exchange::start(wl, w, m)?;
            let mut feed = std::net::TcpStream::connect(x.feed).map_err(|e| e.to_string())?;
            let mut orders = std::net::TcpStream::connect(x.orders).map_err(|e| e.to_string())?;
            for s in [&feed, &orders] { prep(s, true, None)?; }
            let (mut p, mut b) = (crate::t2o::Program::default(), [0u8; crate::t2o::MSG]);
            while spin_read(&mut feed, &mut b).is_ok() {
                if let Some(o) = p.on_tick(&b) { if spin_write(&mut orders, &o).is_err() { break; } }
            }
            x.finish()?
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
    check(k, &["pin_core", "event_interval", "nodelay", "sqpoll_idle_ms", "entries", "thread_pool_limit", "spinner_us", "awake"])?;
    refuse_timer_here(k, "compio-knob")?;
    let awake = crate::w2::parse_awake(k, wl)?;
    if awake == Some(crate::w2::Awake::Helper) { return Err("awake=helper is a smol setting".into()); }
    if awake == Some(crate::w2::Awake::OpNull) { return Err("awake=op-null is a setting of monoio-knob".into()); }
    pin(k)?;
    let spinner_us = crate::w2::parse_spinner_us(k)?;
    let mut b = compio::runtime::RuntimeBuilder::new();
    if let Some(e) = num(k, "event_interval") { b.event_interval(e as usize); }
    let mut p = compio::driver::ProactorBuilder::new();
    if let Some(i) = num(k, "sqpoll_idle_ms") { if u32::try_from(i).is_err() { return Err(format!("sqpoll_idle_ms {i} exceeds u32")); } p.sqpoll_idle(Duration::from_millis(i)); }
    set_requested_uring_flags(k);
    if let Some(e) = num(k, "entries") { p.capacity(u32::try_from(e).map_err(|_| format!("entries {e} exceeds u32"))?); }
    if let Some(t) = num(k, "thread_pool_limit") { p.thread_pool_limit(t as usize); }
    b.with_proactor(p);
    let rt = b.build().map_err(not_run)?;
    let nd = nodelay(k);
    let wl = wl.to_string();
    match awake {
        Some(crate::w2::Awake::Turn) => crate::awake::compio(&rt, async move { compio_body(&wl, w, m, nd).await }, || {}),
        Some(crate::w2::Awake::Op) => crate::awake::compio_op(&rt, compio_body(&wl, w, m, nd), || {}),
        Some(crate::w2::Awake::Helper | crate::w2::Awake::OpNull) => unreachable!("refused above"),
        None => rt.block_on(async move { with_spinner_compio(spinner_us, compio_body(&wl, w, m, nd)).await }),
    }
}
async fn with_spinner_compio<F: std::future::Future<Output = Result<Histogram<u64>, String>>>(us: u64, body: F) -> Result<Histogram<u64>, String> {
    let spin = crate::w2::activate_spinner(us);
    if let Some(s) = spin.clone() { compio::runtime::spawn(async move { s.run(crate::w2::yield_once).await; }).detach(); }
    let h = body.await;
    crate::w2::deactivate_spinner();
    h
}
async fn compio_body(wl: &str, w: Duration, m: Duration, nd: bool) -> Result<Histogram<u64>, String> {
    record_uring_probe();
    use compio::io::{AsyncReadExt, AsyncWriteExt};
    Ok(match wl {
        "spawn" => lp!(w, m, { let t = Instant::now(); let _ = compio::runtime::spawn(async {}).await; t.elapsed().as_nanos() as u64 }),
        "timer100us" | "timer1ms" => { let d = timer_d(wl); lp!(w, m, { let t = Instant::now(); compio::time::sleep(d).await; planted_wait(); timer_late_ns(t.elapsed(), d, &EARLY_WAKEUPS) }) }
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
        "t2o-steady" | "t2o-burst" => {
            let x = crate::t2o::Exchange::start(wl, w, m)?;
            let mut feed = compio::net::TcpStream::connect(x.feed).await.map_err(|e| e.to_string())?;
            let mut orders = compio::net::TcpStream::connect(x.orders).await.map_err(|e| e.to_string())?;
            for s in [&feed, &orders] { set_nodelay_fd(s, true)?; }
            let mut p = crate::t2o::Program::default();
            // These runtimes take the buffer and hand it back. One buffer each way, used again for every message.
            let (mut b, mut o) = (vec![0u8; crate::t2o::MSG], vec![0u8; crate::t2o::MSG]);
            loop {
                let compio::BufResult(r, bb) = feed.read_exact(b).await;
                b = bb;
                if r.is_err() { break; }
                let t: &[u8; crate::t2o::MSG] = b[..].try_into().unwrap();
                if let Some(order) = p.on_tick(t) {
                    o.copy_from_slice(&order);
                    let compio::BufResult(r, bb) = orders.write_all(o).await;
                    o = bb;
                    if r.is_err() { break; }
                }
            }
            x.finish()?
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

/// Live evidence that io_uring setup knobs took effect, taken while the runtime is running:
/// the io_uring fds this process holds, each fd's `SqThread` pid from /proc fdinfo (-1 = no SQPOLL).
/// Recorded as `uring_probe` in run metadata.
/// Linux 6.1 fdinfo does not print setup flags; scripts/uring_trace logs the exact flags word instead.
/// `flags` lists setup flags that were actually on the ring: SQPOLL from fdinfo, and any flags
/// recorded from the kernel params. Requested knobs that cannot be read back go under `requested`.
pub fn uring_probe() -> Value {
    let mut rings = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/proc/self/fd") {
        for e in rd.flatten() {
            let fd = e.file_name().to_string_lossy().to_string();
            if std::fs::read_link(e.path()).map(|l| l.to_string_lossy().contains("io_uring")).unwrap_or(false) {
                let info = std::fs::read_to_string(format!("/proc/self/fdinfo/{fd}")).unwrap_or_default();
                let sq = info.lines().find_map(|l| l.strip_prefix("SqThread:")).and_then(|v| v.trim().parse::<i64>().ok());
                rings.push(serde_json::json!({ "fd": fd.parse::<i64>().unwrap_or(-1), "sq_thread": sq }));
            }
        }
    }
    let sqpoll = rings.iter().any(|r| r["sq_thread"].as_i64().unwrap_or(-1) > 0);
    let requested: Vec<String> = REQUESTED_FLAGS.lock().unwrap().clone();
    let flags: Vec<String> = if sqpoll { vec!["sqpoll".into()] } else { Vec::new() };
    serde_json::json!({ "rings": rings, "flags": flags, "requested": requested, "sqpoll": sqpoll })
}
static URING_PROBE: std::sync::Mutex<Option<Value>> = std::sync::Mutex::new(None);
static REQUESTED_FLAGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn set_requested_uring_flags(k: &Knobs) {
    let flag = |n: &str| k.get(n).and_then(Value::as_bool).unwrap_or(false);
    let mut requested = Vec::new();
    if num(k, "sqpoll_idle_ms").is_some() { requested.push("sqpoll".into()); }
    if num(k, "sq_thread_cpu").is_some() { requested.push("sq_thread_cpu".into()); }
    if flag("coop_taskrun") { requested.push("coop_taskrun".into()); }
    if flag("defer_taskrun") { requested.push("defer_taskrun".into()); requested.push("single_issuer".into()); }
    else if flag("single_issuer") { requested.push("single_issuer".into()); }
    *REQUESTED_FLAGS.lock().unwrap() = requested;
}

fn record_uring_probe() { *URING_PROBE.lock().unwrap() = Some(uring_probe()); }

/// Probe for a uring-fixed run: `flags` from the kernel params the crate exposes,
/// `requested` for knobs that were asked for but cannot be read back.
pub fn record_uring_probe_run(flags: &[&str], requested: &[&str], sqpoll: bool, enters_per_rt: Option<f64>) {
    *REQUESTED_FLAGS.lock().unwrap() = requested.iter().copied().map(str::to_owned).collect();
    let mut p = uring_probe();
    p["flags"] = serde_json::json!(flags);
    p["requested"] = serde_json::json!(requested);
    p["sqpoll"] = serde_json::json!(sqpoll);
    if let Some(e) = enters_per_rt { p["enters_per_rt"] = serde_json::json!(e); }
    *URING_PROBE.lock().unwrap() = Some(p);
}

/// The probe taken by the last monoio/compio/uring-fixed run, if any.
pub fn take_uring_probe() -> Option<Value> { URING_PROBE.lock().unwrap().take() }

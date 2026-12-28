//! No-runtime floor: the lowest cost the harness can see for each workload.
//!
//! `floor` is not a runtime. It times the same four operations the study
//! already times, with the runtime taken out, so a runtime cell can be read
//! against the cost that remains when nothing schedules, parks, or drives I/O.
use crate::workloads::{hist, planted_wait, record_ns, timer_late_ns, EARLY_WAKEUPS};
use hdrhistogram::Histogram;
use std::future::Future;
use std::hint::spin_loop;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Release}};
use std::sync::Arc;
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

const ECHO64: usize = 64;

/// Workloads this control measures. Anything else is refused.
pub fn supported(wl: &str) -> bool {
    matches!(wl, "spawn" | "wake" | "timer1ms" | "echo64")
}

/// Pin to `FLOOR_CORE` (default 1 when unset). Core 0 is refused, matching `ours`.
/// A non-numeric or non-UTF-8 value exits 2.
pub fn pin_from_env() {
    let core = match std::env::var("FLOOR_CORE") {
        Ok(v) => v.parse::<usize>().unwrap_or_else(|_| {
            eprintln!("FLOOR_CORE must be a core index");
            std::process::exit(2);
        }),
        Err(std::env::VarError::NotPresent) => 1,
        Err(std::env::VarError::NotUnicode(_)) => {
            eprintln!("FLOOR_CORE must be a core index");
            std::process::exit(2);
        }
    };
    if core == 0 {
        eprintln!("runtime floor: FLOOR_CORE=0 refused (IRQ core); use the PIN core");
        std::process::exit(2);
    }
    let ids = core_affinity::get_core_ids().unwrap_or_default();
    let pinned = ids.into_iter().find(|i| i.id == core).is_some_and(core_affinity::set_for_current);
    if !pinned {
        eprintln!("runtime floor: pinning to core {core} failed; refusing to measure");
        std::process::exit(2);
    }
    eprintln!("runtime floor: pin = Pinned({core})");
}

/// Warm up, then record `wl` for `meas`. Unknown workloads return `Err`.
pub fn run(wl: &str, warm: Duration, meas: Duration) -> Result<Histogram<u64>, String> {
    match wl {
        "spawn" => Ok(measure(warm, meas, spawn_sample)),
        "timer1ms" => Ok(measure(warm, meas, || timer_sample(Duration::from_millis(1)))),
        "wake" => Ok(wake(warm, meas)),
        "echo64" => echo64(warm, meas),
        other => Err(format!("floor: unknown workload {other}")),
    }
}

/// One echo64 round trip on a fresh non-blocking loopback pair. Returns the
/// bytes the client read back.
pub fn echo64_roundtrip(payload: &[u8; ECHO64]) -> std::io::Result<[u8; ECHO64]> {
    let mut pair = EchoPair::open()?;
    pair.roundtrip(payload)
}

fn ns_u64(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

fn measure(warm: Duration, meas: Duration, mut op: impl FnMut() -> u64) -> Histogram<u64> {
    let end = Instant::now() + warm;
    while Instant::now() < end {
        let _ = op();
        crate::w2::mark_wake();
    }
    EARLY_WAKEUPS.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::w2::reset_timerfd_reads();
    let mut h = hist();
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + meas;
    while Instant::now() < end {
        let ns = op();
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h
}

/// Two back-to-back clock reads with nothing between: the cost of the measurement itself.
fn spawn_sample() -> u64 {
    let t = Instant::now();
    ns_u64(t.elapsed())
}

/// Spin on the clock until `d` has passed, then record lateness the same way timer1ms does.
fn timer_sample(d: Duration) -> u64 {
    let t = Instant::now();
    let deadline = t + d;
    while Instant::now() < deadline {
        spin_loop();
    }
    planted_wait();
    timer_late_ns(t.elapsed(), d, &EARLY_WAKEUPS)
}

/// A waker that only sets a flag, so the waiter spins on the flag and not on the listener.
struct FlagWake(AtomicU64);
impl std::task::Wake for FlagWake {
    fn wake(self: Arc<Self>) {
        self.0.store(1, Release);
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(1, Release);
    }
}

fn wake(warm: Duration, meas: Duration) -> Histogram<u64> {
    let ev = Arc::new(event_listener::Event::new());
    let stamp = Arc::new(AtomicU64::new(0));
    let base = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let (ev2, s2) = (ev.clone(), stamp.clone());
    let th = crate::placement::spawn_notifier(move || {
        let mut cpus = crate::placement::WakeCpus::new();
        for () in rx {
            s2.store(ns_u64(base.elapsed()), Release);
            ev2.notify(1);
            cpus.count();
        }
        cpus.keep();
    });
    // Wait the way a runtime task does: register once, learn of the wake through the waker, then poll once more.
    // Spin-polling the listener would take its list lock on every poll and fight `notify` for it, which no
    // runtime cell does, so the floor would not be a lower bound.
    let flag = Arc::new(FlagWake(AtomicU64::new(0)));
    let waker = Waker::from(flag.clone());
    let h = measure(warm, meas, || {
        flag.0.store(0, Release);
        let mut l = std::pin::pin!(ev.listen());
        let mut cx = Context::from_waker(&waker);
        assert!(l.as_mut().poll(&mut cx).is_pending(), "floor wake: the listener was ready before any notify");
        tx.send(()).unwrap();
        while flag.0.load(Acquire) == 0 {
            spin_loop();
        }
        assert!(l.as_mut().poll(&mut cx).is_ready(), "floor wake: woken but the listener is not ready");
        planted_wait();
        ns_u64(base.elapsed()).saturating_sub(stamp.load(Acquire))
    });
    drop(tx);
    th.join().unwrap();
    h
}

fn echo64(warm: Duration, meas: Duration) -> Result<Histogram<u64>, String> {
    let mut pair = EchoPair::open().map_err(|e| e.to_string())?;
    let mut payload = [1u8; ECHO64];
    let end = Instant::now() + warm;
    while Instant::now() < end {
        pair.roundtrip(&payload).map_err(|e| e.to_string())?;
        crate::w2::mark_wake();
    }
    EARLY_WAKEUPS.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::w2::reset_timerfd_reads();
    let mut h = hist();
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + meas;
    while Instant::now() < end {
        let t = Instant::now();
        pair.roundtrip(&payload).map_err(|e| e.to_string())?;
        let ns = ns_u64(t.elapsed());
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
        payload[0] = payload[0].wrapping_add(1);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    Ok(h)
}

struct EchoPair {
    client: TcpStream,
    server: TcpStream,
}

impl EchoPair {
    fn open() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let client = TcpStream::connect(addr)?;
        client.set_nodelay(true)?;
        client.set_nonblocking(true)?;
        let server = accept_spin(&listener)?;
        server.set_nodelay(true)?;
        server.set_nonblocking(true)?;
        Ok(EchoPair { client, server })
    }

    fn roundtrip(&mut self, payload: &[u8; ECHO64]) -> std::io::Result<[u8; ECHO64]> {
        spin_write(&mut self.client, payload)?;
        let mut server_buf = [0u8; ECHO64];
        spin_read(&mut self.server, &mut server_buf)?;
        spin_write(&mut self.server, &server_buf)?;
        let mut client_buf = [0u8; ECHO64];
        spin_read(&mut self.client, &mut client_buf)?;
        Ok(client_buf)
    }
}

fn accept_spin(listener: &TcpListener) -> std::io::Result<TcpStream> {
    loop {
        match listener.accept() {
            Ok((s, _)) => return Ok(s),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => spin_loop(),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

fn spin_read(s: &mut TcpStream, b: &mut [u8]) -> std::io::Result<()> {
    let mut n = 0;
    while n < b.len() {
        match s.read(&mut b[n..]) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => spin_loop(),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn spin_write(s: &mut TcpStream, b: &[u8]) -> std::io::Result<()> {
    let mut n = 0;
    while n < b.len() {
        match s.write(&b[n..]) {
            Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => spin_loop(),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

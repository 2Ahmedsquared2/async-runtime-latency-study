use hdrhistogram::Histogram;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `uneven` result: completed probes, and due-but-unsent probes recorded as
/// censored lower bounds (never mixed into the measured percentiles).
pub struct Uneven { pub measured: Histogram<u64>, pub censored: Histogram<u64> }

/// Probe period for `uneven`.
const PROBE_PERIOD: Duration = Duration::from_micros(100);
/// TCP_NODELAY for echo_tokio and echo_smol, on both ends of the connection like every other
/// runtime's echo (knob "nodelay"; default true = harness baseline).
pub static NODELAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Extra socket options for echo_smol, set from ARL_SMOL_* env vars (0 = leave default).
pub static SMOL_RCVBUF: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static SMOL_SNDBUF: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static SMOL_BUSY_POLL_US: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static SMOL_QUICKACK: AtomicBool = AtomicBool::new(false);

pub(crate) fn smol_sockopts<S: std::os::fd::AsRawFd>(s: &S) {
    use std::sync::atomic::Ordering::Relaxed;
    let set = |level, opt, v: libc::c_int| {
        // SAFETY: valid fd, pointer to a live c_int of the declared size.
        let r = unsafe { libc::setsockopt(s.as_raw_fd(), level, opt, &v as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t) };
        if r != 0 {
            // SO_BUSY_POLL above net.core.busy_poll needs CAP_NET_ADMIN (run as root).
            eprintln!("setsockopt {opt}: {}", std::io::Error::last_os_error());
            std::process::exit(2);
        }
    };
    for (opt, v) in [(libc::SO_RCVBUF, SMOL_RCVBUF.load(Relaxed)), (libc::SO_SNDBUF, SMOL_SNDBUF.load(Relaxed)), (libc::SO_BUSY_POLL, SMOL_BUSY_POLL_US.load(Relaxed))] {
        if v > 0 { set(libc::SOL_SOCKET, opt, v); }
    }
    if SMOL_QUICKACK.load(Relaxed) { smol_quickack(s); }
}

/// Re-arm only TCP_QUICKACK (one setsockopt), so the per-iteration call does not
/// also reset buffer and busy-poll options inside the timed region.
pub(crate) fn smol_quickack<S: std::os::fd::AsRawFd>(s: &S) {
    let v: libc::c_int = 1;
    // SAFETY: valid fd, pointer to a live c_int of the declared size.
    let r = unsafe { libc::setsockopt(s.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_QUICKACK, &v as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t) };
    if r != 0 { eprintln!("setsockopt TCP_QUICKACK: {}", std::io::Error::last_os_error()); std::process::exit(2); }
}

/// Highest value a histogram keeps: 60 s.
pub const TOP_NS: u64 = 60_000_000_000;

/// Histogram helper: 1 ns .. 60 s, 3 significant figures.
pub fn hist() -> Histogram<u64> {
    Histogram::new_with_bounds(1, TOP_NS, 3).unwrap()
}

/// Record a sample taken in a [`hist`]. One above 60 s (a frozen host) counts as 60 s instead of
/// ending the run; `Out::capped_count` shows it. Not `saturating_record`: the histogram really
/// reaches about 68.7 s, so 62 s would be kept as 62 s and 70 s as the top.
pub fn record_ns(h: &mut Histogram<u64>, ns: u64) {
    h.record(ns.clamp(1, TOP_NS)).unwrap();
}

/// Timer wake-ups before the requested time, in the recorded part of the run (`early_wakeups` in
/// the JSON of timer cells). Set to 0 after the warm-up.
pub static EARLY_WAKEUPS: AtomicU64 = AtomicU64::new(0);

/// How late a timer of `d` fired. An early one is recorded as 0 (kept as 1 ns by [`record_ns`]),
/// the same as one exactly on time, so it is also counted in `early`.
pub fn timer_late_ns(elapsed: Duration, d: Duration, early: &AtomicU64) -> u64 {
    if elapsed < d { early.fetch_add(1, Ordering::Relaxed); }
    elapsed.saturating_sub(d).as_nanos() as u64
}

/// Has cache lines of its own, because the measured thread reads it in every sample.
#[repr(align(128))]
struct OwnLines(AtomicU64);
static PLANT_NS: OwnLines = OwnLines(AtomicU64::new(0));

/// Read `ARL_PLANT_NS`, a known delay that a run has to show (docs/knobs.md). Call once, before the runtime starts.
/// Refused where no [`planted_wait`] lies in the timed span, for what is no positive whole number, and above one second.
pub fn plant_from_env(wl: &str) -> Result<Option<u64>, String> {
    const MOST: u64 = 1_000_000_000;
    let Some(raw) = std::env::var_os("ARL_PLANT_NS") else { return Ok(None) };
    if !matches!(wl, "wake" | "timer1ms") { return Err(format!("ARL_PLANT_NS is a setting of wake and timer1ms, not of {wl}")); }
    // `parse` alone would take a plus sign.
    let digits = raw.to_str().filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
    let ns = digits.and_then(|s| s.parse().ok()).filter(|&ns| ns > 0)
        .ok_or_else(|| format!("ARL_PLANT_NS must be a positive whole number of nanoseconds, got {raw:?}"))?;
    if ns > MOST { return Err(format!("ARL_PLANT_NS must be at most {MOST} ns, one second, got {ns}")); }
    PLANT_NS.0.store(ns, Ordering::Relaxed);
    Ok(Some(ns))
}

/// The wait that `ARL_PLANT_NS` asks for: the last thing before the clock read that ends a sample. Without it, one load and one branch.
#[inline(always)]
pub fn planted_wait() {
    let ns = PLANT_NS.0.load(Ordering::Relaxed);
    if ns != 0 { plant(ns); }
}
#[cold]
#[inline(never)]
fn plant(ns: u64) { burn_ns(ns); }

/// Start smol's own threads: its pool starts on the first `spawn`, the `async-io` thread on the
/// first use of the reactor. A thread inherits the mask of the thread that starts it, so call
/// this before pinning the block_on thread.
pub fn start_smol_threads() {
    smol::block_on(async {
        smol::spawn(async {}).await;
        smol::Timer::after(Duration::from_millis(1)).await;
    });
}

/// Start the `async-io` thread alone, for `awake::smol_helper`: with the pool beside it, it would not have the reactor to itself.
/// The timer fires on that thread, so when this returns it is at work.
pub fn start_smol_reactor() {
    smol::future::block_on(smol::Timer::after(Duration::from_millis(1)));
}

/// Deterministic xorshift32; returns values in `[1_000, 5_000_000]` ns (1 µs .. 5 ms).
fn next_burst_ns(state: &mut u32) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = if x == 0 { 1 } else { x };
    let span = 5_000_000u64 - 1_000;
    1_000 + (u64::from(*state) % (span + 1))
}

fn burn_ns(ns: u64) {
    let start = Instant::now();
    while start.elapsed().as_nanos() < u128::from(ns) {
        std::hint::spin_loop();
    }
}

/// Loop for `dur`: each sample spawns `n` trivial tasks, awaits all, records elapsed ns.
pub async fn fanout_tokio(n: usize, dur: Duration) -> Histogram<u64> {
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let mut h = hist();
    let end = Instant::now() + dur;
    while Instant::now() < end {
        let t = Instant::now();
        let mut handles = Vec::with_capacity(n);
        for _ in 0..n {
            handles.push(tokio::spawn(async {}));
        }
        for handle in handles {
            let _ = handle.await;
        }
        let ns = t.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h
}

/// Two background CPU-burst tasks (heavy-tailed sizes) plus a light spawn+await
/// probe every 100 µs; background stopped on exit.
pub async fn uneven_tokio(dur: Duration) -> Uneven {
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let stop = Arc::new(AtomicBool::new(false));
    let s1 = stop.clone();
    let s2 = stop.clone();
    let bg1 = tokio::spawn(async move {
        let mut state = 0xA5A5_1234u32;
        while !s1.load(Ordering::Relaxed) {
            burn_ns(next_burst_ns(&mut state));
            tokio::task::yield_now().await;
        }
    });
    let bg2 = tokio::spawn(async move {
        let mut state = 0xC0FF_EE42u32;
        while !s2.load(Ordering::Relaxed) {
            burn_ns(next_burst_ns(&mut state));
            tokio::task::yield_now().await;
        }
    });

    // Fixed schedule: probe k is due at start + k*100 µs and latency is measured
    // from its due time, so a stalled runtime cannot hide delay (coordinated omission).
    let mut h = hist();
    let mut c = hist();
    let start = Instant::now();
    let mut k: u32 = 0;
    loop {
        let due = start + PROBE_PERIOD * k;
        if due >= start + dur {
            break;
        }
        // Bounded backlog: past the deadline, record every remaining due probe as
        // censored at (now - due), a lower bound, and stop instead of draining.
        if Instant::now() >= start + dur {
            let now = Instant::now();
            while start + PROBE_PERIOD * k < start + dur {
                record_ns(&mut c, now.duration_since(start + PROBE_PERIOD * k).as_nanos() as u64);
                k += 1;
            }
            break;
        }
        tokio::time::sleep_until(due.into()).await;
        let _ = tokio::spawn(async {}).await;
        let ns = due.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
        k += 1;
    }

    stop.store(true, Ordering::Relaxed);
    let _ = bg1.await;
    let _ = bg2.await;
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    Uneven { measured: h, censored: c }
}

/// Smol equivalent of [`fanout_tokio`].
pub async fn fanout_smol(n: usize, dur: Duration) -> Histogram<u64> {
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let mut h = hist();
    let end = Instant::now() + dur;
    while Instant::now() < end {
        let t = Instant::now();
        let mut handles = Vec::with_capacity(n);
        for _ in 0..n {
            handles.push(smol::spawn(async {}));
        }
        for handle in handles {
            handle.await;
        }
        let ns = t.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h
}

/// Smol equivalent of [`uneven_tokio`].
pub async fn uneven_smol(dur: Duration) -> Uneven {
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let stop = Arc::new(AtomicBool::new(false));
    let s1 = stop.clone();
    let s2 = stop.clone();
    let bg1 = smol::spawn(async move {
        let mut state = 0xA5A5_1234u32;
        while !s1.load(Ordering::Relaxed) {
            burn_ns(next_burst_ns(&mut state));
            futures_lite::future::yield_now().await;
        }
    });
    let bg2 = smol::spawn(async move {
        let mut state = 0xC0FF_EE42u32;
        while !s2.load(Ordering::Relaxed) {
            burn_ns(next_burst_ns(&mut state));
            futures_lite::future::yield_now().await;
        }
    });

    // Fixed schedule measured from due time; see [`uneven_tokio`].
    let mut h = hist();
    let mut c = hist();
    let start = Instant::now();
    let mut k: u32 = 0;
    loop {
        let due = start + PROBE_PERIOD * k;
        if due >= start + dur {
            break;
        }
        // Bounded backlog: past the deadline, record every remaining due probe as
        // censored at (now - due), a lower bound, and stop instead of draining.
        if Instant::now() >= start + dur {
            let now = Instant::now();
            while start + PROBE_PERIOD * k < start + dur {
                record_ns(&mut c, now.duration_since(start + PROBE_PERIOD * k).as_nanos() as u64);
                k += 1;
            }
            break;
        }
        if Instant::now() < due {
            smol::Timer::at(due).await;
        }
        smol::spawn(async {}).await;
        let ns = due.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
        k += 1;
    }

    stop.store(true, Ordering::Relaxed);
    bg1.await;
    bg2.await;
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    Uneven { measured: h, censored: c }
}

/// Echo round trips of `size` bytes over loopback TCP on the current Tokio runtime:
/// `warm` unrecorded, then `meas` recorded, on one connection.
pub async fn echo_tokio(size: usize, warm: Duration, meas: Duration) -> Histogram<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let _ = s.set_nodelay(NODELAY.load(Ordering::Relaxed));
        let mut b = vec![0u8; size];
        while s.read_exact(&mut b).await.is_ok() {
            if s.write_all(&b).await.is_err() { break; }
        }
    });
    let mut c = tokio::net::TcpStream::connect(addr).await.unwrap();
    let _ = c.set_nodelay(NODELAY.load(std::sync::atomic::Ordering::Relaxed));
    let mut b = vec![1u8; size];
    // A3: closed loop, identical to every other runtime's echo (adapters.rs, main.rs
    // workloads!): write, read back, record the round trip. No timer pacing.
    let end = Instant::now() + warm;
    while Instant::now() < end {
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        crate::w2::mark_wake();
    }
    let mut h = hist();
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + meas;
    while Instant::now() < end {
        let t = Instant::now();
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        let ns = t.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h
}

/// Echo round trips of `size` bytes over loopback TCP on the current smol executor:
/// `warm` unrecorded, then `meas` recorded, on one connection.
pub async fn echo_smol(size: usize, warm: Duration, meas: Duration) -> Histogram<u64> {
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    let l = smol::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    smol::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let _ = s.set_nodelay(NODELAY.load(Ordering::Relaxed));
        let mut b = vec![0u8; size];
        while s.read_exact(&mut b).await.is_ok() {
            if s.write_all(&b).await.is_err() { break; }
        }
    })
    .detach();
    let mut c = smol::net::TcpStream::connect(addr).await.unwrap();
    let _ = c.set_nodelay(NODELAY.load(std::sync::atomic::Ordering::Relaxed));
    smol_sockopts(&c);
    let quickack = SMOL_QUICKACK.load(std::sync::atomic::Ordering::Relaxed);
    let mut b = vec![1u8; size];
    // A3: closed loop (see echo_tokio).
    let end = Instant::now() + warm;
    while Instant::now() < end {
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        if quickack { smol_quickack(&c); }
        crate::w2::mark_wake();
    }
    let mut h = hist();
    let cpu = crate::proc_cpu_us();
    let vcsw = crate::thread_vcsw();
    let end = Instant::now() + meas;
    while Instant::now() < end {
        let t = Instant::now();
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        // TCP_QUICKACK is not sticky on Linux, so re-arm it after each read.
        if quickack { smol_quickack(&c); }
        let ns = t.elapsed().as_nanos() as u64;
        crate::w2::mark_wake();
        record_ns(&mut h, ns);
    }
    crate::charge_measured_cpu(cpu);
    crate::charge_measured_vcsw(vcsw);
    h
}

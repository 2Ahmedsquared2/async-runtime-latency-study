use hdrhistogram::Histogram;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `uneven` result: completed probes, and due-but-unsent probes recorded as
/// censored lower bounds (never mixed into the measured percentiles).
pub struct Uneven { pub measured: Histogram<u64>, pub censored: Histogram<u64> }

/// Probe period for `uneven`.
const PROBE_PERIOD: Duration = Duration::from_micros(100);
/// TCP_NODELAY for echo_tokio (knob "nodelay"; default true = harness baseline).
pub static NODELAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Histogram helper: 1 ns .. 60 s, 3 significant figures.
pub fn hist() -> Histogram<u64> {
    Histogram::new_with_bounds(1, 60_000_000_000, 3).unwrap()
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
        h.record(t.elapsed().as_nanos().max(1) as u64).unwrap();
    }
    h
}

/// Two background CPU-burst tasks (heavy-tailed sizes) plus a light spawn+await
/// probe every 100 µs; background stopped on exit.
pub async fn uneven_tokio(dur: Duration) -> Uneven {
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
                c.record(now.duration_since(start + PROBE_PERIOD * k).as_nanos().max(1) as u64).unwrap();
                k += 1;
            }
            break;
        }
        tokio::time::sleep_until(due.into()).await;
        let _ = tokio::spawn(async {}).await;
        h.record(due.elapsed().as_nanos().max(1) as u64).unwrap();
        k += 1;
    }

    stop.store(true, Ordering::Relaxed);
    let _ = bg1.await;
    let _ = bg2.await;
    Uneven { measured: h, censored: c }
}

/// Smol equivalent of [`fanout_tokio`].
pub async fn fanout_smol(n: usize, dur: Duration) -> Histogram<u64> {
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
        h.record(t.elapsed().as_nanos().max(1) as u64).unwrap();
    }
    h
}

/// Smol equivalent of [`uneven_tokio`].
pub async fn uneven_smol(dur: Duration) -> Uneven {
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
                c.record(now.duration_since(start + PROBE_PERIOD * k).as_nanos().max(1) as u64).unwrap();
                k += 1;
            }
            break;
        }
        if Instant::now() < due {
            smol::Timer::at(due).await;
        }
        smol::spawn(async {}).await;
        h.record(due.elapsed().as_nanos().max(1) as u64).unwrap();
        k += 1;
    }

    stop.store(true, Ordering::Relaxed);
    bg1.await;
    bg2.await;
    Uneven { measured: h, censored: c }
}

/// Echo round trips of `size` bytes over loopback TCP on the current Tokio runtime.
pub async fn echo_tokio(size: usize, dur: Duration) -> Histogram<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut b = vec![0u8; size];
        while s.read_exact(&mut b).await.is_ok() {
            if s.write_all(&b).await.is_err() { break; }
        }
    });
    let mut c = tokio::net::TcpStream::connect(addr).await.unwrap();
    let _ = c.set_nodelay(NODELAY.load(std::sync::atomic::Ordering::Relaxed));
    let mut b = vec![1u8; size];
    let mut h = hist();
    let start = Instant::now();
    // Fixed schedule: round trip k is due at start + k*100 µs; latency is measured
    // from the due time so a slow round trip cannot hide the backlog behind it.
    let mut k: u32 = 0;
    loop {
        let due = start + PROBE_PERIOD * k;
        if due >= start + dur { break; }
        tokio::time::sleep_until(due.into()).await;
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        h.record(due.elapsed().as_nanos().max(1) as u64).unwrap();
        k += 1;
    }
    h
}

/// Echo round trips of `size` bytes over loopback TCP on the current smol executor.
pub async fn echo_smol(size: usize, dur: Duration) -> Histogram<u64> {
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    let l = smol::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    smol::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut b = vec![0u8; size];
        while s.read_exact(&mut b).await.is_ok() {
            if s.write_all(&b).await.is_err() { break; }
        }
    })
    .detach();
    let mut c = smol::net::TcpStream::connect(addr).await.unwrap();
    let _ = c.set_nodelay(true);
    let mut b = vec![1u8; size];
    let mut h = hist();
    let start = Instant::now();
    // Fixed schedule, latency from due time (see echo_tokio).
    let mut k: u32 = 0;
    loop {
        let due = start + PROBE_PERIOD * k;
        if due >= start + dur { break; }
        if Instant::now() < due {
            smol::Timer::at(due).await;
        }
        c.write_all(&b).await.unwrap();
        c.read_exact(&mut b).await.unwrap();
        h.record(due.elapsed().as_nanos().max(1) as u64).unwrap();
        k += 1;
    }
    h
}

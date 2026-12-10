use hdrhistogram::Histogram;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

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
pub async fn uneven_tokio(dur: Duration) -> Histogram<u64> {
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

    let mut h = hist();
    let end = Instant::now() + dur;
    while Instant::now() < end {
        let t = Instant::now();
        let _ = tokio::spawn(async {}).await;
        h.record(t.elapsed().as_nanos().max(1) as u64).unwrap();
        tokio::time::sleep(Duration::from_micros(100)).await;
    }

    stop.store(true, Ordering::Relaxed);
    let _ = bg1.await;
    let _ = bg2.await;
    h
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
pub async fn uneven_smol(dur: Duration) -> Histogram<u64> {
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

    let mut h = hist();
    let end = Instant::now() + dur;
    while Instant::now() < end {
        let t = Instant::now();
        smol::spawn(async {}).await;
        h.record(t.elapsed().as_nanos().max(1) as u64).unwrap();
        smol::Timer::after(Duration::from_micros(100)).await;
    }

    stop.store(true, Ordering::Relaxed);
    bg1.await;
    bg2.await;
    h
}

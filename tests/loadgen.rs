//! Open-loop load generator: fixed schedule, latency from the intended send time, lag check.
use async_runtime_latency::loadgen::{intended_offset_ns, lag_ns, lag_ok, run_step as run_step_unlocked, uncorrected_ns, Config, StepResult};
use async_runtime_latency::workloads::hist;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MS: u64 = 1_000_000;

/// The checks that time a generator step run one at a time, whatever `--test-threads` says: a second step
/// competing for the same cores shows up as generator lag.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner()) // a failed check must not fail the ones after it
}

fn run_step(addr: SocketAddr, cfg: &Config) -> std::io::Result<StepResult> {
    let _g = serial();
    run_step_unlocked(addr, cfg)
}

/// Echo server on plain threads, one per connection. It stops reading for `len` starting `at` after
/// it came up (a server that freezes), then carries on.
fn echo_server(msg_len: usize, stall: Option<(Duration, Duration)>) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let up = Instant::now();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                loop {
                    if let Some((at, len)) = stall {
                        let t = up.elapsed();
                        if t >= at && t < at + len { std::thread::sleep(at + len - t); }
                    }
                    if s.read_exact(&mut buf).is_err() || s.write_all(&buf).is_err() { break; }
                }
            });
        }
    });
    addr
}

fn cfg(rate: u64, measure_ms: u64) -> Config {
    let mut c = Config::new(rate, Duration::from_millis(100), Duration::from_millis(measure_ms));
    c.conns = 4;
    c
}

#[test]
fn schedule_is_fixed_and_independent_of_when_sends_happen() {
    // 1000 ops/s: exactly 1 ms apart from the first intended time, however late any send was.
    for i in 0..5000u64 { assert_eq!(intended_offset_ns(i, 1000, None), i * MS); }
    // A rate that does not divide 1e9 does not drift: the i-th time is floor(i * 1e9 / rate).
    assert_eq!(intended_offset_ns(3_000_000, 3, None), 1_000_000_000_000_000);
    assert_eq!(intended_offset_ns(2, 3, None), 666_666_666);
    // No catch-up burst: no two consecutive intended times are closer than the period (less rounding).
    for i in 0..10_000u64 { assert!(intended_offset_ns(i + 1, 7919, None) - intended_offset_ns(i, 7919, None) >= 126_278); }
}

#[test]
fn burst_mode_releases_each_window_at_its_start() {
    let w = Some(Duration::from_millis(10));
    // 1000 ops/s, 10 ms windows: ops 0..9 at 0, ops 10..19 at 10 ms.
    for i in 0..10 { assert_eq!(intended_offset_ns(i, 1000, w), 0); }
    for i in 10..20 { assert_eq!(intended_offset_ns(i, 1000, w), 10 * MS); }
    assert_eq!(intended_offset_ns(25, 1000, w), 20 * MS);
}

#[test]
fn lag_counts_only_blocking_that_overlaps_the_wait() {
    use std::collections::VecDeque;
    let us = 1_000u64;
    let mut b: VecDeque<(u64, u64)> = VecDeque::new();
    // Nothing blocked: lag is reached - due.
    assert_eq!(lag_ns(100 * us, 300 * us, &mut b), 200 * us);
    // A block of 5 ms inside the wait (sender due at 1 ms, in write from 1 ms to 6 ms, next request
    // due at 2 ms and reached at 6 ms): the whole 4 ms of it is not lag.
    b.push_back((1_000 * us, 6_000 * us));
    assert_eq!(lag_ns(2_000 * us, 6_000 * us, &mut b), 0);
    // Caught up. The next request is due at 20 ms and reached 200 us late: that is 200 us, not 0.
    assert_eq!(lag_ns(20_000 * us, 20_200 * us, &mut b), 200 * us);
    assert!(b.is_empty(), "a block that ended before the due time is dropped");
    // A block that starts before the due time counts only from the due time on.
    b.push_back((0, 10 * us));
    assert_eq!(lag_ns(4 * us, 12 * us, &mut b), 2 * us);
    // Two blocks inside one wait are both taken out.
    let mut b: VecDeque<_> = [(10 * us, 20 * us), (30 * us, 50 * us)].into();
    assert_eq!(lag_ns(0, 100 * us, &mut b), 70 * us);
}

#[test]
fn a_block_in_warm_up_does_not_hide_later_lag() {
    use std::collections::VecDeque;
    let mut b: VecDeque<(u64, u64)> = VecDeque::new();
    b.push_back((10_000_000, 15_000_000)); // 5 ms during warm-up
    let mut worst = 0;
    for k in 0..100u64 {
        let due = 100_000_000 + k * 1_000_000;
        worst = worst.max(lag_ns(due, due + 80_000, &mut b));
    }
    assert_eq!(worst, 80_000, "an 80 us lag stays an 80 us lag after the early block");
}

#[test]
fn lag_check_rule() {
    let mut h = hist();
    for _ in 0..1000 { h.record(5_000).unwrap(); }
    assert!(lag_ok(&h, 50_000));
    for _ in 0..30 { h.record(2 * MS).unwrap(); } // about 3% of samples 2 ms late: p99 is over the limit
    assert!(!lag_ok(&h, 50_000));
    assert!(!lag_ok(&hist(), 50_000), "a step with no samples is not valid");
}

#[test]
fn null_server_achieves_the_offered_rate_and_is_valid() {
    let addr = echo_server(64, None);
    let mut c = cfg(5000, 1000);
    c.msg_len = 64;
    let r = run_step(addr, &c).unwrap();
    assert_eq!(r.sent, r.received, "nothing lost");
    assert_eq!(r.corrected.len(), 5000);
    assert!((r.achieved_rate - 5000.0).abs() / 5000.0 < 0.005, "achieved {}", r.achieved_rate);
    assert!(!r.gen_invalid, "lag p99 {} ns", r.lag.value_at_quantile(0.99));
    assert!(r.corrected.value_at_quantile(0.99) < 5 * MS);
}

#[test]
fn server_stall_shows_in_corrected_p99_and_a_closed_loop_client_misses_it() {
    let _g = serial(); // held for the closed-loop part too, so it calls the step without the lock
    let stall = Some((Duration::from_millis(500), Duration::from_millis(100)));
    let mut c = cfg(2000, 1000);
    c.msg_len = 16;
    let r = run_step_unlocked(echo_server(16, stall), &c).unwrap();
    let p99 = r.corrected.value_at_quantile(0.99);
    assert!((70 * MS..=160 * MS).contains(&p99), "corrected p99 {} ms", p99 / MS);

    // The same stall seen by a closed-loop client (one request at a time): one slow sample, p99 stays low.
    let mut s = TcpStream::connect(echo_server(16, stall)).unwrap();
    s.set_nodelay(true).unwrap();
    let (mut h, start, mut b) = (hist(), Instant::now(), [0u8; 16]);
    while start.elapsed() < Duration::from_millis(1200) {
        let t = Instant::now();
        s.write_all(&b).unwrap();
        s.read_exact(&mut b).unwrap();
        h.record(t.elapsed().as_nanos() as u64 + 1).unwrap();
    }
    assert!(h.max() >= 70 * MS, "the stall did reach the closed-loop client");
    assert!(h.value_at_quantile(0.99) < 5 * MS, "closed loop hides it: p99 {} ms", h.value_at_quantile(0.99) / MS);
}

#[test]
fn blocked_sender_is_charged_in_corrected_not_in_uncorrected_and_is_not_lag() {
    // 64 KiB messages at 500/s fill the socket buffers while the server is frozen for 600 ms, so the
    // sender blocks in write. Corrected counts from the schedule; uncorrected from the actual send.
    let stall = Some((Duration::from_millis(300), Duration::from_millis(600)));
    let mut c = cfg(500, 1500);
    c.conns = 1;
    c.msg_len = 65536;
    // Lock first: the server's stall clock starts when it is made, so it must not be made while another
    // check holds the lock.
    let _g = serial();
    let r = run_step_unlocked(echo_server(65536, stall), &c).unwrap();
    // Requests written into the socket buffers before it filled wait out the stall in both histograms;
    // those that were blocked count only in corrected. Count samples at or above 200 ms in each (no quantile:
    // the split depends on the host's socket buffer sizes).
    let (hi_c, hi_u) = (r.corrected.count_between(200 * MS, u64::MAX), r.uncorrected.count_between(200 * MS, u64::MAX));
    assert!(hi_c >= hi_u + 50, "samples >= 200 ms: corrected {hi_c}, uncorrected {hi_u}");
    assert!(r.blocked_ns > 0, "the sender never blocked, so this check tested nothing");
    // The blocked time is not lag, but flushing the backlog afterwards at write speed is: it must show.
    // (With the cumulative subtraction of 3e1466e every later sample was 0.)
    assert!(r.lag.max() > 100_000, "lag max {} ns after a block", r.lag.max());
    // The schedule did not move: the last request goes out at its own time, or soon after the backlog is
    // flushed, not hundreds of ms late (a sender that restarts its clock after a block would be).
    let last = intended_offset_ns(r.sent - 1, 500, None);
    assert_eq!(r.sent, 800);
    assert!(r.last_send_ns >= last && r.last_send_ns <= last + 20 * MS,
        "last send at {} ms, intended {} ms", r.last_send_ns / MS, last / MS);
}

#[test]
fn starved_generator_is_invalid() {
    // 3 million ops/s cannot be sent by one thread: it falls behind its own schedule.
    let mut c = cfg(3_000_000, 100);
    c.msg_len = 16;
    c.warmup = Duration::from_millis(10);
    c.drain = Duration::from_secs(20);
    let r = run_step(echo_server(16, None), &c).unwrap();
    assert!(r.gen_invalid, "lag p99 {} ns", r.lag.value_at_quantile(0.99));
}

fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62, b'/' => 63, _ => panic!("bad base64") };
    let mut out = Vec::new();
    for q in s.as_bytes().chunks(4) {
        let pad = q.iter().filter(|&&c| c == b'=').count();
        let n = q.iter().take(4 - pad).fold(0u32, |a, &c| a << 6 | val(c) as u32) << (6 * pad);
        out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
    }
    out
}

#[test]
fn record_carries_v2_histograms_and_the_achieved_rate() {
    let mut c = cfg(2000, 500);
    c.msg_len = 16;
    let r = run_step(echo_server(16, None), &c).unwrap();
    let rec = r.record("test", "echo16r");
    assert_eq!(rec.achieved_rate, r.achieved_rate);
    assert_eq!(rec.offered_rate, 2000.0);
    assert_eq!(rec.gen_invalid, r.gen_invalid);
    for (out, h) in [(&rec.corrected, &r.corrected), (&rec.uncorrected, &r.uncorrected), (&rec.lag, &r.lag)] {
        let back: hdrhistogram::Histogram<u64> =
            hdrhistogram::serialization::Deserializer::new().deserialize(&mut &unbase64(&out.hist_base64_v2)[..]).unwrap();
        assert_eq!(back.len(), h.len());
        assert_eq!(back.value_at_quantile(0.99), h.value_at_quantile(0.99));
        assert_eq!(out.count, h.len());
    }
}

#[test]
fn burst_step_is_not_invalid_because_a_window_is_sent_back_to_back() {
    // 100,000 requests per second in 10 ms windows: 1000 requests per window, all due at the window's start.
    // Writing a window takes milliseconds (about 4 ms in the Docker check), so the window-mates are far
    // behind their intended time and a sender that judged every request would show a lag p50 of
    // milliseconds. Lag is judged where the window starts: one sample per window, and it is small.
    // (200,000/s was tried: one thread cannot write 2000 requests in 10 ms there, so the windows run into
    // each other and the step is rightly invalid.)
    let mut c = cfg(100_000, 500);
    c.conns = 1;
    c.msg_len = 16;
    c.burst_window = Some(Duration::from_millis(10));
    // Spin the whole gap, as a pinned sender does: a timer wake-up that is late by 100 us in a VM is not
    // what this check is about.
    c.spin = Duration::from_millis(20);
    // Only 50 lag samples exist, so p99 is the single worst one and one preemption of the test thread on a
    // loaded CI host fails the default 50 us limit. The p50 below is the check that is not loosened.
    c.lag_p99_limit_ns = 3 * MS;
    let r = run_step(echo_server(16, None), &c).unwrap();
    assert_eq!(r.sent, r.received);
    assert!(!r.gen_invalid, "lag p99 {} ns", r.lag.value_at_quantile(0.99));
    assert_eq!(r.lag.len(), 50, "one lag sample per measured window");
    assert!(r.lag.value_at_quantile(0.5) < 50_000, "lag p50 {} ns", r.lag.value_at_quantile(0.5));
    // The time to write a window is measured, one value per window, and is not zero: it is part of the
    // burst point's corrected latency.
    assert_eq!(r.window_write.len(), 50, "one write time per measured window");
    assert!(r.window_write.value_at_quantile(0.5) > 500_000, "window write p50 {} ns", r.window_write.value_at_quantile(0.5));
}

#[test]
fn uncorrected_latency_waits_for_the_send_time_and_takes_the_clock_again() {
    // The echo was read (now = 1 ms) before the sender stored the time it finished writing (0.5 ms,
    // stored 5 ms later). The sample is the time since the write finished, measured after the wait: at
    // least 4.5 ms. With `now` from before the wait it would be 0.
    let t0 = Instant::now();
    let slot = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    let end = t0 + Duration::from_secs(5);
    let u = std::thread::scope(|sc| {
        sc.spawn(|| { std::thread::sleep(Duration::from_millis(5)); slot.store(MS / 2 + 1, Ordering::Release); });
        uncorrected_ns(&slot, MS, t0, end, &stop).unwrap().unwrap()
    });
    assert!(u >= 4 * MS, "uncorrected sample {u} ns");
    // A stop flag ends the wait.
    let empty = AtomicU64::new(0);
    stop.store(true, Ordering::Relaxed);
    assert!(uncorrected_ns(&empty, MS, t0, end, &stop).unwrap().is_none());
}

/// Echo server with a fault per request number: `fault(i)` says how many echoes to send for request `i`
/// (1 is normal, 0 drops it, 2 duplicates it).
fn faulty_echo_server(msg_len: usize, fault: fn(u64) -> usize) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                while s.read_exact(&mut buf).is_ok() {
                    let i = u64::from_le_bytes(buf[..8].try_into().unwrap());
                    for _ in 0..fault(i) { if s.write_all(&buf).is_err() { return; } }
                }
            });
        }
    });
    addr
}

/// Server that answers each message on a bit-for-bit different connection: the first two connections
/// swap their echoes.
fn crossed_echo_server(msg_len: usize) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let a = l.accept().unwrap().0;
        let b = l.accept().unwrap().0;
        for (mut from, mut to) in [(a.try_clone().unwrap(), b.try_clone().unwrap()), (b, a)] {
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                while from.read_exact(&mut buf).is_ok() { if to.write_all(&buf).is_err() { break; } }
            });
        }
    });
    addr
}

/// Echo server that takes about 1 ms per message (at most about 1000 per second).
fn slow_echo_server(msg_len: usize) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                while s.read_exact(&mut buf).is_ok() {
                    let t = Instant::now();
                    while t.elapsed() < Duration::from_millis(1) { std::hint::spin_loop(); }
                    if s.write_all(&buf).is_err() { break; }
                }
            });
        }
    });
    addr
}

#[test]
fn achieved_rate_is_what_the_server_returned_inside_the_measured_span() {
    // The server can do about 1000/s; 2000/s are offered. Every echo comes back eventually (the drain
    // waits), but only about half of them inside the measured span. The rate must say so.
    let mut c = Config::new(2000, Duration::from_millis(100), Duration::from_millis(500));
    c.msg_len = 16;
    let r = run_step(slow_echo_server(16), &c).unwrap();
    assert_eq!(r.sent, r.received, "every echo came back in the end");
    assert!(r.achieved_rate < 0.75 * 2000.0, "achieved {} of offered 2000", r.achieved_rate);
    assert!(r.achieved_rate > 500.0, "achieved {}", r.achieved_rate);
}

#[test]
fn a_dropped_request_and_a_duplicated_echo_are_an_error_not_a_clean_step() {
    // Request 5 is never answered and request 6 is answered twice: the counts add up, the data does not.
    let mut c = Config::new(2000, Duration::from_millis(50), Duration::from_millis(200));
    c.msg_len = 16;
    c.conns = 1;
    c.drain = Duration::from_millis(500);
    let r = run_step(faulty_echo_server(16, |i| match i { 5 => 0, 6 => 2, _ => 1 }), &c);
    assert!(matches!(&r, Err(e) if e.kind() == std::io::ErrorKind::InvalidData), "got Ok: {}", r.is_ok());
}

#[test]
fn an_echo_on_the_wrong_connection_is_an_error() {
    let mut c = Config::new(2000, Duration::from_millis(50), Duration::from_millis(200));
    c.msg_len = 16;
    c.conns = 2;
    c.drain = Duration::from_millis(500);
    let r = run_step(crossed_echo_server(16), &c);
    assert!(matches!(&r, Err(e) if e.kind() == std::io::ErrorKind::InvalidData), "got Ok: {}", r.is_ok());
}

#[test]
fn a_bad_config_is_an_error_not_a_panic() {
    let addr = echo_server(16, None);
    let ok = || { let mut c = Config::new(1000, Duration::from_millis(10), Duration::from_millis(50)); c.msg_len = 16; c };
    let bad: Vec<(&str, Config)> = vec![
        ("rate 0", Config { rate: 0, ..ok() }),
        ("msg_len 7", Config { msg_len: 7, ..ok() }),
        ("conns 0", Config { conns: 0, ..ok() }),
        ("measure 0", Config { measure: Duration::ZERO, ..ok() }),
        ("zero burst window", Config { burst_window: Some(Duration::ZERO), ..ok() }),
        ("huge burst window", Config { burst_window: Some(Duration::new(18_446_744_073, 709_551_616)), ..ok() }),
        ("too many requests", Config { rate: 10_000_000_000, measure: Duration::from_secs(3600), ..ok() }),
    ];
    for (name, c) in bad {
        let r = std::panic::catch_unwind(|| run_step(addr, &c));
        match r {
            Ok(Err(e)) => assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput, "{name}"),
            Ok(Ok(_)) => panic!("{name}: accepted"),
            Err(_) => panic!("{name}: panicked"),
        }
    }
}

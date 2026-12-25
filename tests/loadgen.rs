//! Open-loop load generator: fixed schedule, latency from the intended send time, lag check.
use async_runtime_latency::loadgen::{intended_offset_ns, lag_ns, lag_ok, requests_of, run_step as run_step_unlocked, thread_split,
    uncorrected_ns, Config, SentAt, StepResult, StepTimedOut};
use async_runtime_latency::workloads::hist;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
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
    // (With the cumulative subtraction of 3e1466e every later sample was 0.) One late sample anywhere
    // would satisfy lag.max(); the call site of lag_ns is pinned by a count (real code 514 and 519,
    // the cumulative-blocked mutant 12 and 28).
    assert!(r.lag.count_between(100_000, u64::MAX) >= 100,
        "lag samples above 100 us: {}", r.lag.count_between(100_000, u64::MAX));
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
    // 25,000 requests per second in 40 ms windows: 1000 requests per window, all due at the window's start.
    // Writing a window takes milliseconds (about 4 ms in the Docker check), so the window-mates are far
    // behind their intended time and a sender that judged every request would show a lag p50 of
    // milliseconds. Lag is judged where the window starts: one sample per window, and it is small.
    // The window has to be longer than the writes, or the windows run into each other and the step is rightly
    // invalid. It was 10 ms, and on some of GitHub's runners 1000 plain writes alone took up to 24 ms.
    // The wider window also lets through writes that take between 10 and 40 ms: a sender of 25,000 to 100,000
    // requests a second passes here now.
    let mut c = cfg(25_000, 2000);
    c.warmup = Duration::from_millis(200);
    c.conns = 1;
    c.msg_len = 16;
    c.burst_window = Some(Duration::from_millis(40));
    // Spin the whole gap, as a pinned sender does: a timer wake-up that is late by 100 us in a VM is not
    // what this check is about.
    c.spin = Duration::from_millis(40);
    // Only 50 lag samples exist, so p99 is the single worst one and one preemption of the test thread on a
    // loaded CI host fails the default 50 us limit. The p50 below is the check that is not loosened.
    c.lag_p99_limit_ns = 3 * MS;
    let r = run_step(echo_server(16, None), &c).unwrap();
    assert_eq!(r.sent, r.received);
    // In every failure text: writes that take as long as the window are the machine's fault, not the code's.
    let write = r.window_write.value_at_quantile(0.5);
    assert!(!r.gen_invalid, "lag p99 {} ns, window write p50 {write} ns", r.lag.value_at_quantile(0.99));
    assert_eq!(r.lag.len(), 50, "one lag sample per measured window, window write p50 {write} ns");
    assert!(r.lag.value_at_quantile(0.5) < 50_000, "lag p50 {} ns, window write p50 {write} ns", r.lag.value_at_quantile(0.5));
    // The time to write a window is measured, one value per window, and is not zero: it is part of the
    // burst point's corrected latency.
    assert_eq!(r.window_write.len(), 50, "one write time per measured window, p50 {write} ns");
    assert!(write > 500_000, "window write p50 {write} ns");
}

#[test]
fn a_burst_window_gives_one_lag_sample_near_its_start() {
    // The rule of the check above at the same rate in shorter windows: 500 requests per 20 ms window, where the slowest
    // machine measured needed at most 10 ms to write them. It has no limit on the single worst window. A sender that
    // judged every request would give 25,000 samples; one that judged the last would show a whole window's writes.
    let mut c = cfg(25_000, 1000);
    c.conns = 1;
    c.msg_len = 16;
    c.burst_window = Some(Duration::from_millis(20));
    c.spin = Duration::from_millis(20);
    let r = run_step(echo_server(16, None), &c).unwrap();
    assert_eq!(r.sent, r.received);
    assert_eq!(r.lag.len(), 50, "one lag sample per measured window");
    let (lag, write) = (r.lag.value_at_quantile(0.5), r.window_write.value_at_quantile(0.5));
    assert!(lag < 50_000, "lag p50 {lag} ns");
    assert!(write > 200_000, "a window was written in {write} ns, so this check tested little");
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
        ("rate times duration overflows", Config { rate: u64::MAX, warmup: Duration::MAX, ..ok() }),
        ("measured span of 0 ns", Config { rate: 1_500_000_000, warmup: Duration::ZERO, measure: Duration::from_nanos(1), ..ok() }),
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

/// Server that reads one request and closes: the receiver sees EOF and sets `stop`.
fn close_after_one_echo_server(msg_len: usize) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                let _ = s.read_exact(&mut buf);
            });
        }
    });
    addr
}

#[test]
fn a_receiver_error_with_a_long_gap_returns_without_waiting_one_gap() {
    // 2 ops/s: the gap between requests is 500 ms. After the first echo the server closes, the
    // receiver errors, and the sender must see `stop` in its wait, not sit out the rest of the gap.
    let mut c = Config::new(2, Duration::ZERO, Duration::from_secs(2));
    c.msg_len = 16;
    c.conns = 1;
    c.drain = Duration::from_millis(50);
    let addr = close_after_one_echo_server(16);
    let _g = serial(); // before the clock starts: waiting for another test's step is not part of this one
    let t = Instant::now();
    let r = run_step_unlocked(addr, &c);
    let elapsed = t.elapsed();
    assert!(r.is_err(), "expected a receiver error, got Ok");
    assert!(elapsed < Duration::from_millis(200),
        "returned in {} ms; a sender that ignores stop waits one 500 ms gap", elapsed.as_millis());
}

/// The first `n` CPUs this process may use. None on a smaller machine.
fn cores(n: usize) -> Option<Vec<usize>> {
    let ids: Vec<usize> = core_affinity::get_core_ids()?.iter().take(n).map(|c| c.id).collect();
    if ids.len() < n { println!("skip: needs {n} CPUs, has {}", ids.len()); return None; }
    Some(ids)
}

#[test]
fn generator_cores_are_split_into_senders_and_receivers() {
    // (cores, connections) -> (senders, receivers, index of the first receiver's core)
    for (n, conns, want) in [(0, 64, (1, 1, 1)), (1, 64, (1, 1, 1)), (2, 64, (1, 1, 1)), (3, 64, (1, 2, 1)), (4, 64, (2, 2, 2)),
                             (5, 64, (2, 3, 2)), (6, 64, (3, 3, 3)), (7, 64, (3, 4, 3)), (6, 2, (2, 2, 3)), (6, 1, (1, 1, 3))] {
        assert_eq!(thread_split(n, conns), want, "{n} cores, {conns} connections");
    }
}

#[test]
fn the_senders_together_walk_every_request_once_and_in_order() {
    for (senders, conns, total) in [(1, 4, 10), (3, 64, 1_000), (3, 64, 1_024), (3, 5, 13), (2, 2, 7), (3, 64, 2)] {
        let mut owner = vec![None; total as usize];
        for s in 0..senders {
            let mut last = None;
            for i in requests_of(s, senders, conns, total) {
                assert!(last < Some(i), "sender {s} goes back from {last:?} to {i}");
                last = Some(i);
                assert_eq!(i as usize % conns % senders, s, "request {i} is on a connection of another sender");
                assert_eq!(owner[i as usize].replace(s), None, "request {i} twice");
            }
        }
        assert!(owner.iter().all(Option::is_some), "a request has no sender: {senders} senders, {conns} connections, {total} requests");
    }
}

#[test]
fn two_connections_never_share_a_cache_line_of_send_times() {
    let (total, conns) = (10_000u64, 64usize);
    let at = SentAt::new(total, conns);
    let (mut line_of, mut slots) = (std::collections::HashMap::new(), std::collections::HashSet::new());
    for i in 0..total {
        let p = at.slot(i) as *const AtomicU64 as usize;
        assert!(slots.insert(p), "request {i} shares its slot");
        let c = i % conns as u64;
        assert_eq!(*line_of.entry(p / 128).or_insert(c), c, "connections share a line");
    }
    assert!(at.bytes() < total as usize * 8 + conns * 136, "{} bytes", at.bytes());
}

/// Echo server that writes down the request numbers of each connection in the order they arrive.
type Arrivals = Arc<Mutex<Vec<Vec<u64>>>>;
fn recording_echo_server(msg_len: usize) -> (SocketAddr, Arrivals) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let log: Arrivals = Arc::default();
    let out = log.clone();
    std::thread::spawn(move || {
        for (c, s) in l.incoming().enumerate() {
            let (mut s, log) = (s.unwrap(), log.clone());
            log.lock().unwrap().push(Vec::new());
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = vec![0u8; msg_len];
                while s.read_exact(&mut buf).is_ok() {
                    log.lock().unwrap()[c].push(u64::from_le_bytes(buf[..8].try_into().unwrap()));
                    if s.write_all(&buf).is_err() { break; }
                }
            });
        }
    });
    (addr, out)
}

#[test]
fn one_and_three_senders_send_the_same_requests_in_the_same_order_exactly_once() {
    let Some(ids) = cores(6) else { return };
    let (rate, conns) = (5_000u64, 64usize);
    for msg_len in [64, 4096] {
        for n in [2, 6] {
            let (addr, log) = recording_echo_server(msg_len);
            let mut c = cfg(rate, 500);
            (c.conns, c.msg_len, c.cores) = (conns, msg_len, ids[..n].to_vec());
            let r = run_step(addr, &c).unwrap();
            let what = format!("{msg_len} bytes, {n} generator cores");
            assert_eq!((r.sent, r.received), (3_000, 3_000), "{what}");
            assert_eq!((r.corrected.len(), r.uncorrected.len()), (2_500, 2_500), "{what}");
            // The connections are accepted in the order they were made, so list `k` is connection `k`.
            for (k, got) in log.lock().unwrap().iter().enumerate() {
                let want: Vec<u64> = (k as u64..3_000).step_by(conns).collect();
                assert_eq!(*got, want, "{what}, connection {k}");
            }
            // Each sender keeps the schedule of the whole step, not one of its own: it does not finish early.
            assert!(r.last_send_ns >= intended_offset_ns(2_999, rate, None), "{what}: last send at {} ns", r.last_send_ns);
        }
    }
}

#[test]
fn the_merged_lag_has_one_sample_per_measured_request_or_per_sender_and_window() {
    let Some(ids) = cores(6) else { return };
    let mut c = cfg(5_000, 500);
    (c.conns, c.cores) = (64, ids);
    let r = run_step(echo_server(64, None), &c).unwrap();
    assert_eq!(r.lag.len(), 2_500, "one per measured request");
    assert_eq!(r.window_write.len(), 0);
    c.burst_window = Some(Duration::from_millis(10));
    let r = run_step(echo_server(64, None), &c).unwrap();
    assert_eq!(r.lag.len(), 3 * 50, "one per sender and measured window");
    assert_eq!(r.window_write.len(), 3 * 50, "one per sender and measured window");
}

#[test]
fn blocked_time_of_every_sender_is_counted() {
    // Both senders fill their socket while the server is frozen for 600 ms, so the sum is more than one could wait.
    let Some(ids) = cores(4) else { return };
    let mut c = cfg(2_000, 900);
    (c.conns, c.msg_len, c.cores) = (2, 65536, ids);
    let _g = serial(); // the stall clock starts with the server
    let r = run_step_unlocked(echo_server(65536, Some((Duration::from_millis(200), Duration::from_millis(600)))), &c).unwrap();
    assert_eq!(r.sent, r.received);
    assert!(r.blocked_ns > 700 * MS, "blocked {} ms in all", r.blocked_ns / MS);
}

/// Answers request 0 with its own echo and, too early, those of `early`; never answers `early` or `never` again.
/// The receiver then holds an echo whose request is not sent yet, and spins until it is.
fn early_echo_server(early: u64, never: Option<u64>) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            s.set_nodelay(true).unwrap();
            std::thread::spawn(move || {
                let mut buf = [0u8; 16];
                while s.read_exact(&mut buf).is_ok() {
                    let i = u64::from_le_bytes(buf[..8].try_into().unwrap());
                    if i == early || Some(i) == never { continue; }
                    if s.write_all(&buf).is_err() { break; }
                    if i == 0 {
                        buf[..8].copy_from_slice(&early.to_le_bytes());
                        if s.write_all(&buf).is_err() { break; }
                    }
                }
            });
        }
    });
    addr
}

#[test]
fn receiver_load_counts_work_and_not_waiting_in_poll() {
    let Some(ids) = cores(4) else { return };
    let step = |addr, rate, measure_ms, conns, n: usize| {
        let mut c = Config::new(rate, Duration::ZERO, Duration::from_millis(measure_ms));
        (c.conns, c.msg_len, c.cores, c.drain) = (conns, 16, ids[..n].to_vec(), Duration::from_secs(1));
        run_step(addr, &c).unwrap().recv_busy
    };
    // Four requests in a second: the receiver waits in poll nearly all the time.
    let idle = step(echo_server(16, None), 4, 1_000, 1, 2);
    assert!(idle < 0.05, "waiting in poll counted as busy: {idle}");
    // Requests at 0 and 500 ms, both answered at 0: the receiver spins from 0 to 500 ms, and is then done.
    let busy = step(early_echo_server(1, None), 2, 1_000, 1, 2);
    assert!((0.8..=1.0).contains(&busy), "a receiver that never waits: {busy}");
    // Two receivers, and only that of connection 0 (requests 0 and 2) spins: the busiest one is reported.
    let one = step(early_echo_server(2, None), 4, 1_000, 2, 4);
    assert!((0.8..=1.0).contains(&one), "the busiest of two receivers: {one}");
    // Requests at 0, 250 and 500 ms; it spins to 500 ms, the schedule ends at 750 ms, and it waits for the lost
    // request 1 until 1,500 ms or later. The window ends with the schedule: about 0.67, and 0.33 with the drain in it.
    let lost = step(early_echo_server(2, Some(1)), 4, 750, 1, 2);
    assert!((0.55..=0.75).contains(&lost), "the drain is in the window: {lost}");
}

#[test]
fn a_step_that_times_out_still_reports_receiver_load() {
    // The server never answers, 1 MB messages fill the socket, and the sender is blocked past the drain time.
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut c = Config::new(1_000, Duration::ZERO, Duration::from_millis(100));
    (c.msg_len, c.drain) = (1 << 20, Duration::from_millis(100));
    let e = run_step(l.local_addr().unwrap(), &c).err().expect("a step that cannot finish");
    assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
    let t = e.get_ref().and_then(|e| e.downcast_ref::<StepTimedOut>()).expect("the receiver load");
    assert!(t.recv_busy < 0.2, "it only waited: {}", t.recv_busy);
}

/// The generator as the throughput runs use it: 64 pinned connections, 64 B and 4 KiB, against an echo on a core of its own.
/// Ignored: `scripts/loadgen_overhead.sh` sets the two variables, runs it and prints the table.
#[test]
#[ignore]
fn generator_overhead() {
    let list = |k: &str| -> Vec<usize> { std::env::var(k).expect(k).split(',').map(|c| c.parse().unwrap()).collect() };
    let (echo, gen) = (list("ARL_TPUT_SERVER_CPU")[0], list("ARL_TPUT_GEN_CPUS"));
    let pin = |id| assert!(core_affinity::set_for_current(core_affinity::CoreId { id }), "core {id}");
    println!("bytes  load  offered_per_s  achieved_per_s  corr_p50_ns  corr_p99_ns  lag_p99_ns  recv_busy  gen_cpu_ns_per_op");
    for len in [64, 4096] {
        pin(echo); // the echo's threads inherit this core, then this thread leaves it
        let addr = echo_server(len, None);
        pin(gen[gen.len() - 1]);
        for (load, rate) in [("idle", 1_000u64), ("mid", 50_000), ("high", 100_000), ("peak", 200_000), ("burst", 50_000)] {
            let mut c = Config::new(rate, Duration::from_millis(500), Duration::from_secs(3));
            (c.msg_len, c.conns, c.cores) = (len, 64, gen.clone());
            if load == "burst" { c.burst_window = Some(Duration::from_millis(10)); }
            match run_step(addr, &c) {
                Ok(r) => println!("{len}  {load}  {rate}  {:.0}  {}  {}  {}  {:.2}  {}", r.achieved_rate, r.corrected.value_at_quantile(0.5),
                    r.corrected.value_at_quantile(0.99), r.lag.value_at_quantile(0.99), r.recv_busy, r.gen_cpu_ns / r.received.max(1)),
                Err(e) => println!("{len}  {load}  {rate}  the echo did not keep up: {e}"),
            }
        }
    }
}

//! Open-loop load generator for the throughput rounds. Plain threads, the same code for every runtime.
//!
//! One sender thread releases request `i` at the fixed time `t0 + intended_offset_ns(i)`. A late send
//! is not skipped and the schedule is not moved: later requests keep their own times. Receiver threads
//! (poll on non-blocking sockets) read the echoes, which carry the sequence number, and record
//! latency from the intended send time (corrected, as wrk2 does) and from the actual send (uncorrected).
//! The sender also records its own lag per request. A step is invalid when the lag p99 is over the limit.
//!
//! Prior art: wrk2 (Gil Tene), whose latency is measured from the scheduled send; Lancet (Kogias et
//! al., ATC 2019), which checks that the generator is not the bottleneck.
use hdrhistogram::Histogram;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::time::{Duration, Instant};

use crate::workloads::{hist, record_ns};

pub struct Config {
    /// Offered rate, requests per second, over warm-up and measured part alike.
    pub rate: u64,
    pub warmup: Duration,
    pub measure: Duration,
    pub conns: usize,
    /// Bytes per request and per echo, at least 8 (the sequence number).
    pub msg_len: usize,
    /// Release every request of each window at the window's start (the burst point of the curve).
    pub burst_window: Option<Duration>,
    /// A step is invalid when the sender's lag p99 is above this (plan: 50 us).
    pub lag_p99_limit_ns: u64,
    /// How long after the last send the receivers wait for echoes before counting the rest as lost.
    pub drain: Duration,
    /// Cores for the sender (first) and receivers (round robin over the rest, or the same one). Empty: no pinning.
    pub cores: Vec<usize>,
    /// The sender busy-waits for the last `spin` before each send, so a late timer wake-up is not counted as
    /// lag. With `cores` set it busy-waits the whole time (it has a core of its own).
    pub spin: Duration,
}

impl Config {
    pub fn new(rate: u64, warmup: Duration, measure: Duration) -> Self {
        Config { rate, warmup, measure, conns: 1, msg_len: 64, burst_window: None, lag_p99_limit_ns: 50_000,
            drain: Duration::from_secs(2), cores: Vec::new(), spin: Duration::from_millis(1) }
    }
}

/// Intended send time of request `i`, in ns after the step's start: `floor(i * 1e9 / rate)`, or with a
/// burst window the start of the window that time falls in. It depends on nothing but `i`.
pub fn intended_offset_ns(i: u64, rate: u64, burst: Option<Duration>) -> u64 {
    let t = (i as u128 * 1_000_000_000 / rate.max(1) as u128) as u64;
    match burst {
        Some(w) if !w.is_zero() => t - t % w.as_nanos().min(u64::MAX as u128) as u64,
        _ => t,
    }
}

/// Most requests one step may hold. `sent_at` takes 8 bytes each, so this is about 400 MB; a step beyond
/// it is a mistake in the config, not a measurement.
pub const MAX_REQUESTS: u128 = 50_000_000;
const MAX_BURST_WINDOW: Duration = Duration::from_secs(60);
const MAX_DRAIN: Duration = Duration::from_secs(3600);

fn invalid(msg: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidInput, msg) }

/// Check the config; returns the number of warm-up requests and of all requests.
fn validate(cfg: &Config) -> io::Result<(u64, u64)> {
    if cfg.rate == 0 { return Err(invalid("rate must be above 0")); }
    if cfg.conns == 0 { return Err(invalid("conns must be above 0")); }
    if cfg.msg_len < 8 { return Err(invalid("msg_len must be at least 8")); }
    if cfg.measure.is_zero() { return Err(invalid("measure must be above 0")); }
    if cfg.drain > MAX_DRAIN { return Err(invalid("drain is over one hour")); }
    if let Some(w) = cfg.burst_window {
        if w.is_zero() || w > MAX_BURST_WINDOW { return Err(invalid("burst window must be between 1 ns and 60 s")); }
    }
    let n = |d: Duration| cfg.rate as u128 * d.as_nanos() / 1_000_000_000;
    let (warm, meas) = (n(cfg.warmup), n(cfg.measure));
    if meas == 0 { return Err(invalid("the measured part holds no request")); }
    if warm + meas > MAX_REQUESTS { return Err(invalid("more requests than MAX_REQUESTS")); }
    Ok((warm as u64, (warm + meas) as u64))
}

/// Sender lag of one request, ns: from its due time to when the thread reached it, less the part of that
/// wait spent blocked on a full socket. `blocks` holds the sender's blocked intervals (start, end), in ns
/// after the step's start, oldest first. Due times never go down, so an interval that ended before `due`
/// can never overlap a later wait and is dropped here. Only the overlap with `[due, reached]` is taken
/// out: a block earlier in the step must not hide lag that comes later.
pub fn lag_ns(due: u64, reached: u64, blocks: &mut VecDeque<(u64, u64)>) -> u64 {
    while blocks.front().is_some_and(|&(_, end)| end <= due) { blocks.pop_front(); }
    let overlap: u64 = blocks.iter().map(|&(s, e)| e.min(reached).saturating_sub(s.max(due))).sum();
    reached.saturating_sub(due).saturating_sub(overlap)
}

/// The lag rule: p99 at most the limit, and at least one sample.
pub fn lag_ok(lag: &Histogram<u64>, limit_ns: u64) -> bool {
    !lag.is_empty() && lag.value_at_quantile(0.99) <= limit_ns
}

/// One step as written to the results: V2 histograms (base64, as every other cell) and the rates.
#[derive(serde::Serialize)]
pub struct StepRecord {
    pub corrected: crate::Out,
    pub uncorrected: crate::Out,
    pub lag: crate::Out,
    pub offered_rate: f64,
    pub achieved_rate: f64,
    pub sent: u64,
    pub received: u64,
    pub blocked_ns: u64,
    pub last_send_ns: u64,
    pub window_write: crate::Out,
    pub gen_invalid: bool,
}

pub struct StepResult {
    /// Latency from the intended send time, ns, measured part only.
    pub corrected: Histogram<u64>,
    /// Latency from the moment the request was fully written.
    pub uncorrected: Histogram<u64>,
    /// Sender lag: intended time to the moment it reached the request, less time blocked on full sockets.
    pub lag: Histogram<u64>,
    pub offered_rate: f64,
    /// Measured-part echoes that arrived inside the measured span, per second of that span.
    pub achieved_rate: f64,
    pub sent: u64,
    pub received: u64,
    /// Total time the sender spent waiting for a full socket (not counted as lag).
    pub blocked_ns: u64,
    /// When the last request was fully written, ns after the step's start.
    pub last_send_ns: u64,
    /// Burst mode: per measured window, from the window's start to the last of its requests written.
    pub window_write: Histogram<u64>,
    pub gen_invalid: bool,
}

impl StepResult {
    pub fn record(&self, runtime: &str, workload: &str) -> StepRecord {
        StepRecord { corrected: crate::summarize(runtime, workload, &self.corrected),
            uncorrected: crate::summarize(runtime, workload, &self.uncorrected),
            lag: crate::summarize(runtime, workload, &self.lag),
            offered_rate: self.offered_rate, achieved_rate: self.achieved_rate, sent: self.sent,
            received: self.received, blocked_ns: self.blocked_ns, last_send_ns: self.last_send_ns,
            window_write: crate::summarize(runtime, workload, &self.window_write), gen_invalid: self.gen_invalid }
    }
}

fn pin(cores: &[usize], k: usize) -> io::Result<()> {
    match cores.get(k).or(cores.last()) {
        Some(&id) if !core_affinity::set_for_current(core_affinity::CoreId { id }) =>
            Err(io::Error::other(format!("could not pin the thread to core {id}"))),
        _ => Ok(()),
    }
}

fn bad(msg: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, msg) }

fn poll1(fd: i32, events: i16, ms: i32) {
    let mut p = libc::pollfd { fd, events, revents: 0 };
    unsafe { libc::poll(&mut p, 1, ms) };
}

pub fn run_step(addr: SocketAddr, cfg: &Config) -> io::Result<StepResult> {
    let (warm_n, total) = validate(cfg)?;
    let mut socks = Vec::new();
    for _ in 0..cfg.conns {
        let s = TcpStream::connect(addr)?;
        s.set_nodelay(true)?;
        s.set_nonblocking(true)?;
        socks.push(s);
    }
    let nrecv = if cfg.cores.len() > 2 { (cfg.cores.len() - 1).min(cfg.conns) } else { 1 };
    let mut groups: Vec<Vec<(usize, TcpStream)>> = (0..nrecv).map(|_| Vec::new()).collect();
    for (c, s) in socks.iter().enumerate() { groups[c % nrecv].push((c, s.try_clone()?)); }
    // sent_at[i] = ns after t0 at which request i was fully written, plus 1 (0 = not yet).
    let sent_at: Vec<AtomicU64> = (0..total).map(|_| AtomicU64::new(0)).collect();
    // The measured span in ns after t0: from the intended time of the first measured request to that of the
    // request after the last. Only echoes arriving inside it count towards the achieved rate.
    let span = (intended_offset_ns(warm_n, cfg.rate, None), intended_offset_ns(total, cfg.rate, None));
    let t0 = Instant::now() + Duration::from_millis(20);
    let end = t0 + Duration::from_nanos(intended_offset_ns(total, cfg.rate, cfg.burst_window)) + cfg.drain;

    // Set by whichever thread fails first; the others stop at their next look instead of waiting for `end`.
    let stop = AtomicBool::new(false);
    let (lag, sent, blocked_ns, last_send_ns, window_write, recv) = std::thread::scope(|sc| -> io::Result<_> {
        let mut rx = Vec::new();
        for (r, mine) in groups.into_iter().enumerate() {
            let (sent_at, cores, stop) = (&sent_at, &cfg.cores, &stop);
            rx.push(sc.spawn(move || {
                let out = receive(mine, cfg, total, warm_n, span, t0, end, sent_at, cores, r + 1, stop);
                if out.is_err() { stop.store(true, Relaxed); }
                out
            }));
        }
        let tx = sc.spawn(|| {
            let out = send(socks, cfg, total, warm_n, t0, end, &sent_at, &stop);
            if out.is_err() { stop.store(true, Relaxed); }
            out
        });
        let tx = tx.join().unwrap();
        let rx: Vec<_> = rx.into_iter().map(|h| h.join().unwrap()).collect();
        let (lag, sent, blocked_ns, last_send_ns, window_write) = tx?;
        let mut recv = Vec::new();
        for r in rx { recv.push(r?); }
        Ok((lag, sent, blocked_ns, last_send_ns, window_write, recv))
    })?;

    let (mut corrected, mut uncorrected, mut received, mut measured) = (hist(), hist(), 0, 0);
    for (c, u, n, m) in recv { corrected.add(c).unwrap(); uncorrected.add(u).unwrap(); received += n; measured += m; }
    Ok(StepResult { gen_invalid: !lag_ok(&lag, cfg.lag_p99_limit_ns), corrected, uncorrected, lag,
        offered_rate: cfg.rate as f64, achieved_rate: measured as f64 / ((span.1 - span.0) as f64 / 1e9), sent, received, blocked_ns,
        last_send_ns, window_write })
}

type Sent<'a> = &'a [AtomicU64];

/// What the sender hands back: lag, requests sent, blocked ns, last write done (ns after t0), window write times.
type SendOut = (Histogram<u64>, u64, u64, u64, Histogram<u64>);

/// Uncorrected latency of the echo of one request, ns: `now` less the time the request was fully written.
/// The echo can be read before the sender has stored that time; then this waits for it and takes the clock
/// again, because a `now` from before the wait is earlier than the time just stored and would give 0.
/// `None` when `stop` is set.
pub fn uncorrected_ns(slot: &AtomicU64, now: u64, t0: Instant, end: Instant, stop: &AtomicBool) -> io::Result<Option<u64>> {
    let mut at = slot.load(Acquire);
    let mut now = now;
    if at == 0 {
        while at == 0 {
            if stop.load(Relaxed) { return Ok(None); }
            if Instant::now() > end { return Err(io::ErrorKind::TimedOut.into()); }
            std::hint::spin_loop();
            at = slot.load(Acquire);
        }
        now = t0.elapsed().as_nanos() as u64;
    }
    Ok(Some(now.saturating_sub(at - 1)))
}

#[allow(clippy::too_many_arguments)]
fn send(mut socks: Vec<TcpStream>, cfg: &Config, total: u64, warm_n: u64, t0: Instant, end: Instant,
        sent_at: Sent, stop: &AtomicBool) -> io::Result<SendOut> {
    pin(&cfg.cores, 0)?;
    let mut lag = hist();
    let mut window_write = hist();
    let (mut last_send, mut win_start, mut win_counted) = (0u64, 0u64, false);
    let mut buf = vec![0u8; cfg.msg_len];
    let mut blocks: VecDeque<(u64, u64)> = VecDeque::new(); // (start, end) of each wait for a full socket
    let mut blocked = 0u64; // their total
    let ns = |t: Instant| t.saturating_duration_since(t0).as_nanos() as u64;
    let mut prev_due = t0;
    while Instant::now() < t0 { std::hint::spin_loop(); }
    for i in 0..total {
        if stop.load(Relaxed) { return Ok((lag, i, blocked, last_send, window_write)); }
        let due = t0 + Duration::from_nanos(intended_offset_ns(i, cfg.rate, cfg.burst_window));
        loop {
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            if cfg.cores.is_empty() && left > cfg.spin { std::thread::sleep(left - cfg.spin); } else { std::hint::spin_loop(); }
        }
        let reached = Instant::now();
        // In burst mode a window's requests share one intended time; only the first is judged for lag.
        let first_of_window = i == 0 || due != prev_due;
        prev_due = due;
        if first_of_window {
            // The window before this one is complete: from its start to its last request written.
            if win_counted { record_ns(&mut window_write, last_send.saturating_sub(win_start)); }
            (win_start, win_counted) = (ns(due), cfg.burst_window.is_some() && i >= warm_n);
            let l = lag_ns(ns(due), ns(reached), &mut blocks); // also trims `blocks` during warm-up
            if i >= warm_n { record_ns(&mut lag, l); }
        }
        buf[..8].copy_from_slice(&i.to_le_bytes());
        let s = &mut socks[i as usize % cfg.conns];
        let mut off = 0;
        while off < buf.len() {
            match s.write(&buf[off..]) {
                Ok(n) => off += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if stop.load(Relaxed) { return Ok((lag, i, blocked, last_send, window_write)); }
                    if Instant::now() > end { return Err(io::ErrorKind::TimedOut.into()); }
                    let b = Instant::now();
                    poll1(s.as_raw_fd(), libc::POLLOUT, 5);
                    let e = Instant::now();
                    blocks.push_back((ns(b), ns(e)));
                    blocked += (e - b).as_nanos() as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        last_send = t0.elapsed().as_nanos() as u64;
        sent_at[i as usize].store(last_send + 1, Release);
    }
    if win_counted { record_ns(&mut window_write, last_send.saturating_sub(win_start)); }
    Ok((lag, total, blocked, last_send, window_write))
}

#[allow(clippy::too_many_arguments)]
fn receive(mut mine: Vec<(usize, TcpStream)>, cfg: &Config, total: u64, warm_n: u64, span: (u64, u64), t0: Instant, end: Instant,
           sent_at: Sent, cores: &[usize], k: usize, stop: &AtomicBool)
           -> io::Result<(Histogram<u64>, Histogram<u64>, u64, u64)> {
    pin(cores, k)?;
    let (mut corr, mut unc) = (hist(), hist());
    let conns = cfg.conns as u64;
    let mut want: u64 = mine.iter().map(|(c, _)| (total + conns - 1 - *c as u64) / conns).sum();
    let mut part: Vec<Vec<u8>> = mine.iter().map(|_| Vec::with_capacity(cfg.msg_len)).collect();
    let mut chunk = vec![0u8; 64 * 1024];
    let (mut got, mut measured) = (0u64, 0u64);
    let mut seen = vec![0u64; (total as usize).div_ceil(64)]; // one bit per request number
    while want > 0 && Instant::now() < end && !stop.load(Relaxed) {
        let mut fds: Vec<libc::pollfd> = mine.iter().map(|(_, s)| libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 10) };
        for (j, (c, s)) in mine.iter_mut().enumerate() {
            if fds[j].revents == 0 { continue; }
            loop {
                let n = match s.read(&mut chunk) {
                    Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                    Ok(n) => n,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                let now = t0.elapsed().as_nanos() as u64;
                part[j].extend_from_slice(&chunk[..n]);
                let whole = part[j].len() / cfg.msg_len * cfg.msg_len;
                for m in part[j][..whole].chunks_exact(cfg.msg_len) {
                    let i = u64::from_le_bytes(m[..8].try_into().unwrap());
                    if i >= total { return Err(bad("unknown sequence number")); }
                    if i % conns != *c as u64 { return Err(bad("echo on the wrong connection")); }
                    let (w, bit) = (i as usize / 64, 1u64 << (i % 64));
                    if seen[w] & bit != 0 { return Err(bad("duplicate sequence number")); }
                    seen[w] |= bit;
                    got += 1;
                    want = want.checked_sub(1).ok_or_else(|| bad("more echoes than sent"))?;
                    if i < warm_n { continue; }
                    if (span.0..=span.1).contains(&now) { measured += 1; }
                    record_ns(&mut corr, now.saturating_sub(intended_offset_ns(i, cfg.rate, cfg.burst_window)));
                    match uncorrected_ns(&sent_at[i as usize], now, t0, end, stop)? {
                        Some(u) => record_ns(&mut unc, u),
                        None => return Ok((corr, unc, got, measured)),
                    }
                }
                part[j].drain(..whole);
                if n < chunk.len() { break; }
            }
        }
    }
    Ok((corr, unc, got, measured))
}

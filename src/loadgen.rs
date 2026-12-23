//! Open-loop load generator for the throughput rounds. Plain threads, the same code for every runtime.
//!
//! Request `i` is released at the fixed time `t0 + intended_offset_ns(i)` on connection `i % conns`. A late
//! send is not skipped and the schedule is not moved: later requests keep their own times. Each connection
//! belongs to one sender thread, which walks only its own requests, so the schedule and the order on a
//! connection do not depend on the number of senders ([`thread_split`], [`requests_of`]). Receiver threads
//! (poll on non-blocking sockets) read the echoes, which carry the sequence number, and record
//! latency from the intended send time (corrected, as wrk2 does) and from the actual send (uncorrected).
//! The senders also record their own lag per request. A step is invalid when the lag p99 of all senders
//! together is over the limit.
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
    /// Generator cores, senders first, then one receiver on each core left: see [`thread_split`]. With one core
    /// the sender and the receiver share it. Empty: one sender, one receiver, no pinning.
    pub cores: Vec<usize>,
    /// A sender busy-waits for the last `spin` before each send, so a late timer wake-up is not counted as
    /// lag. With two or more `cores` it busy-waits the whole time (each sender has a core of its own). With one
    /// core the receiver shares that core, so the sender only spins the last `spin`.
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

/// Threads of a step with `cores` generator cores: (senders, receivers, index in `cores` of the first receiver).
/// Up to 2 cores: one of each. From 3 on: `cores / 2` senders on the first cores and a receiver on each core
/// left. There are never more senders or receivers than connections.
pub fn thread_split(cores: usize, conns: usize) -> (usize, usize, usize) {
    if cores < 3 { return (1, 1, 1); }
    let senders = cores / 2;
    (senders.min(conns), (cores - senders).min(conns), senders)
}

/// The requests of sender `s` of `senders`, in schedule order: those of connections `s`, `s + senders`, and so on.
/// The senders' lists together are `0..total`, each request once.
pub fn requests_of(s: usize, senders: usize, conns: usize, total: u64) -> impl Iterator<Item = u64> {
    (0..total.div_ceil(conns as u64))
        .flat_map(move |round| (s..conns).step_by(senders).map(move |c| round * conns as u64 + c as u64))
        .take_while(move |&i| i < total)
}

/// 16 send times on a 128-byte boundary: two x86 cache lines, because the adjacent-line prefetcher
/// fetches lines in pairs, and one line on arm64 cores with 128-byte lines.
#[repr(align(128))]
struct Line([AtomicU64; 16]);

/// When each request was fully written, ns after the step's start plus 1 (0 = not yet).
///
/// Neighbouring requests belong to different senders, so slots in request order would put several senders on
/// every cache line. Here each connection has its own run of whole [`Line`]s: a line has one writer (the
/// connection's sender) and one reader (its receiver).
/// The sender stores with Release and the receiver loads with Acquire; the time itself is all that is handed over.
pub struct SentAt { lines: Vec<Line>, conns: u64, lines_per_conn: usize }

impl SentAt {
    pub fn new(total: u64, conns: usize) -> Self {
        let lines_per_conn = total.div_ceil(conns as u64).div_ceil(16) as usize;
        // Written here, so the senders do not take the page faults.
        let lines = (0..conns * lines_per_conn).map(|_| Line(std::array::from_fn(|_| AtomicU64::new(0)))).collect();
        SentAt { lines, conns: conns as u64, lines_per_conn }
    }
    pub fn slot(&self, i: u64) -> &AtomicU64 {
        let (c, k) = ((i % self.conns) as usize, (i / self.conns) as usize);
        &self.lines[c * self.lines_per_conn + k / 16].0[k % 16]
    }
    /// Memory held: 8 bytes per request, and less than 136 more per connection.
    pub fn bytes(&self) -> usize { std::mem::size_of_val(&self.lines[..]) }
}

/// Most requests one step may hold. [`SentAt`] takes 8 bytes each, so this is about 400 MB; a step beyond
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
    let n = |d: Duration| -> io::Result<u128> {
        let prod = (cfg.rate as u128).checked_mul(d.as_nanos()).ok_or_else(|| invalid("rate times duration overflows"))?;
        Ok(prod / 1_000_000_000)
    };
    let (warm, meas) = (n(cfg.warmup)?, n(cfg.measure)?);
    if meas == 0 { return Err(invalid("the measured part holds no request")); }
    if warm + meas > MAX_REQUESTS { return Err(invalid("more requests than MAX_REQUESTS")); }
    let (warm_n, total) = (warm as u64, (warm + meas) as u64);
    let span = (intended_offset_ns(warm_n, cfg.rate, None), intended_offset_ns(total, cfg.rate, None));
    if span.1 == span.0 { return Err(invalid("the measured span is 0 ns")); }
    Ok((warm_n, total))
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
    /// Time spent waiting for a full socket, summed over the senders (not counted as lag).
    pub blocked_ns: u64,
    /// When the last request of any sender was fully written, ns after the step's start.
    pub last_send_ns: u64,
    /// Burst mode: per sender and measured window, from the window's start to the last of that sender's requests written.
    pub window_write: Histogram<u64>,
    /// CPU time of the sender and receiver threads, ns. Each reads its own clock before it ends: once joined, /proc no longer lists it.
    pub gen_cpu_ns: u64,
    /// Share of wall time the busiest receiver thread spent on CPU, 0.0 to 1.0, from its own
    /// `CLOCK_THREAD_CPUTIME_ID`. The window runs from the step's start (`t0`, warm-up included) to the scheduled
    /// end of the step, or to the receiver's last echo if that comes first. The receiver reads both clocks at a turn of its
    /// loop: the last turn before the start and the first after the end, each at most one 10 ms poll away when it is
    /// idle. The drain after the schedule is left out: waiting there for lost echoes would make a busy receiver look idle.
    pub recv_busy: f64,
    pub gen_invalid: bool,
}

/// What `run_step` puts in its `TimedOut` error: a step that did not finish still says how busy its receivers were and
/// how much CPU time the generator used. The senders' lag and blocked time are lost with it.
#[derive(Debug)]
pub struct StepTimedOut { pub recv_busy: f64, pub gen_cpu_ns: u64 }

impl std::fmt::Display for StepTimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the step was not finished when its drain time ended (busiest receiver {:.2})", self.recv_busy)
    }
}

impl std::error::Error for StepTimedOut {}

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

/// CPU time of the calling thread so far, ns.
fn thread_cpu_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

/// One receiver's CPU share over the window given at [`StepResult::recv_busy`].
struct BusyMeter { from: (Instant, u64), share: Option<f64> }

impl BusyMeter {
    fn new() -> Self { BusyMeter { from: (Instant::now(), thread_cpu_ns()), share: None } }
    /// Called at every turn of the receive loop.
    fn look(&mut self, t0: Instant, sched_end: Instant) {
        if self.share.is_some() { return; }
        let now = Instant::now();
        if now <= t0 { *self = Self::new(); }
        if now >= sched_end { self.share = Some(self.read()); }
    }
    // The wall clock is read outside the CPU clock at both ends, so the share cannot pass 1 by the order of the reads.
    fn read(&self) -> f64 {
        let cpu = thread_cpu_ns() - self.from.1;
        (cpu as f64 / self.from.0.elapsed().as_nanos().max(1) as f64).min(1.0)
    }
    fn finish(self) -> f64 { self.share.unwrap_or_else(|| self.read()) }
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
    let (nsend, nrecv, first_recv) = thread_split(cfg.cores.len(), cfg.conns);
    let mut rx_socks: Vec<Vec<(usize, TcpStream)>> = (0..nrecv).map(|_| Vec::new()).collect();
    let mut tx_socks: Vec<Vec<TcpStream>> = (0..nsend).map(|_| Vec::new()).collect();
    for (c, s) in socks.into_iter().enumerate() {
        rx_socks[c % nrecv].push((c, s.try_clone()?));
        tx_socks[c % nsend].push(s);
    }
    let sent_at = SentAt::new(total, cfg.conns);
    // The measured span in ns after t0: from the intended time of the first measured request to that of the
    // request after the last. Only echoes arriving inside it count towards the achieved rate.
    let span = (intended_offset_ns(warm_n, cfg.rate, None), intended_offset_ns(total, cfg.rate, None));
    let t0 = Instant::now() + Duration::from_millis(20);
    let end = t0 + Duration::from_nanos(intended_offset_ns(total, cfg.rate, cfg.burst_window)) + cfg.drain;

    // Set by whichever thread fails first; the others stop at their next look instead of waiting for `end`.
    // Relaxed: it is a flag and guards no data. What the threads hand back is ordered by the joins.
    let stop = AtomicBool::new(false);
    let gen_cpu_ns = AtomicU64::new(0);
    let (tx, rx): (Vec<_>, Vec<_>) = std::thread::scope(|sc| {
        let (sent_at, stop, cpu) = (&sent_at, &stop, &gen_cpu_ns);
        let rx: Vec<_> = rx_socks.into_iter().enumerate().map(|(r, mine)| sc.spawn(move || {
            let mut busy = BusyMeter::new();
            let out = receive(mine, cfg, total, warm_n, span, t0, end, sent_at, first_recv + r, stop, &mut busy);
            if out.is_err() { stop.store(true, Relaxed); }
            cpu.fetch_add(thread_cpu_ns(), Relaxed);
            (out, busy.finish())
        })).collect();
        let tx: Vec<_> = tx_socks.into_iter().enumerate().map(|(k, mine)| sc.spawn(move || {
            let out = send(mine, k, nsend, cfg, total, warm_n, t0, end, sent_at, stop);
            if out.is_err() { stop.store(true, Relaxed); }
            cpu.fetch_add(thread_cpu_ns(), Relaxed);
            out
        })).collect();
        (tx.into_iter().map(|h| h.join().unwrap()).collect(), rx.into_iter().map(|h| h.join().unwrap()).collect())
    });

    let recv_busy = rx.iter().map(|(_, busy)| *busy).fold(0.0, f64::max);
    let (mut sends, mut recvs, mut errs) = (Vec::new(), Vec::new(), Vec::new());
    for t in tx { match t { Ok(v) => sends.push(v), Err(e) => errs.push(e) } }
    for (r, _) in rx { match r { Ok(v) => recvs.push(v), Err(e) => errs.push(e) } }
    // A timeout means a slow server, any other error a broken run: one thread's timeout must not hide another's error.
    if let Some(k) = errs.iter().position(|e| e.kind() != io::ErrorKind::TimedOut) { return Err(errs.swap_remove(k)); }
    if !errs.is_empty() { return Err(io::Error::new(io::ErrorKind::TimedOut, StepTimedOut { recv_busy, gen_cpu_ns: gen_cpu_ns.into_inner() })); }

    let (mut lag, mut window_write, mut sent, mut blocked_ns, mut last_send_ns) = (hist(), hist(), 0, 0, 0);
    for (l, n, blocked, last, w) in sends {
        lag.add(l).unwrap();
        window_write.add(w).unwrap();
        sent += n;
        blocked_ns += blocked;
        last_send_ns = last.max(last_send_ns);
    }
    let (mut corrected, mut uncorrected, mut received, mut measured) = (hist(), hist(), 0, 0);
    for (c, u, n, m) in recvs { corrected.add(c).unwrap(); uncorrected.add(u).unwrap(); received += n; measured += m; }
    Ok(StepResult { gen_invalid: !lag_ok(&lag, cfg.lag_p99_limit_ns), corrected, uncorrected, lag,
        offered_rate: cfg.rate as f64, achieved_rate: measured as f64 / ((span.1 - span.0) as f64 / 1e9), sent, received, blocked_ns,
        last_send_ns, window_write, gen_cpu_ns: gen_cpu_ns.into_inner(), recv_busy })
}

/// What one sender hands back: lag, requests sent, blocked ns, last write done (ns after t0), window write times.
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

/// Sender `k` of `nsend`; `socks` are its connections `k`, `k + nsend`, and so on.
#[allow(clippy::too_many_arguments)]
fn send(mut socks: Vec<TcpStream>, k: usize, nsend: usize, cfg: &Config, total: u64, warm_n: u64, t0: Instant, end: Instant,
        sent_at: &SentAt, stop: &AtomicBool) -> io::Result<SendOut> {
    pin(&cfg.cores, k)?;
    let mut lag = hist();
    let mut window_write = hist();
    let (mut last_send, mut win_start, mut win_counted) = (0u64, 0u64, false);
    let mut buf = vec![0u8; cfg.msg_len];
    let mut blocks: VecDeque<(u64, u64)> = VecDeque::new(); // (start, end) of each wait for a full socket
    let mut blocked = 0u64; // their total
    let ns = |t: Instant| t.saturating_duration_since(t0).as_nanos() as u64;
    let mut prev_due = None;
    let mut sent = 0u64; // this sender's requests fully written
    while Instant::now() < t0 { std::hint::spin_loop(); }
    for i in requests_of(k, nsend, cfg.conns, total) {
        if stop.load(Relaxed) { return Ok((lag, sent, blocked, last_send, window_write)); }
        let due = t0 + Duration::from_nanos(intended_offset_ns(i, cfg.rate, cfg.burst_window));
        loop {
            if stop.load(Relaxed) { return Ok((lag, sent, blocked, last_send, window_write)); }
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() { break; }
            // Whole-gap spin only when the sender has a core of its own (`cores.len() >= 2`).
            if cfg.cores.len() < 2 && left > cfg.spin {
                let chunk = (left - cfg.spin).min(Duration::from_millis(10));
                std::thread::sleep(chunk);
            } else {
                std::hint::spin_loop();
            }
        }
        let reached = Instant::now();
        // In burst mode a window's requests share one intended time; only this sender's first is judged for lag.
        let first_of_window = prev_due != Some(due);
        prev_due = Some(due);
        if first_of_window {
            // The window before this one is complete: from its start to its last request written.
            if win_counted { record_ns(&mut window_write, last_send.saturating_sub(win_start)); }
            (win_start, win_counted) = (ns(due), cfg.burst_window.is_some() && i >= warm_n);
            let l = lag_ns(ns(due), ns(reached), &mut blocks); // also trims `blocks` during warm-up
            if i >= warm_n { record_ns(&mut lag, l); }
        }
        buf[..8].copy_from_slice(&i.to_le_bytes());
        let s = &mut socks[i as usize % cfg.conns / nsend];
        let mut off = 0;
        while off < buf.len() {
            match s.write(&buf[off..]) {
                Ok(n) => off += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if stop.load(Relaxed) { return Ok((lag, sent, blocked, last_send, window_write)); }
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
        sent_at.slot(i).store(last_send + 1, Release);
        sent += 1;
    }
    if win_counted { record_ns(&mut window_write, last_send.saturating_sub(win_start)); }
    Ok((lag, sent, blocked, last_send, window_write))
}

#[allow(clippy::too_many_arguments)]
fn receive(mut mine: Vec<(usize, TcpStream)>, cfg: &Config, total: u64, warm_n: u64, span: (u64, u64), t0: Instant, end: Instant,
           sent_at: &SentAt, k: usize, stop: &AtomicBool, busy: &mut BusyMeter)
           -> io::Result<(Histogram<u64>, Histogram<u64>, u64, u64)> {
    pin(&cfg.cores, k)?;
    let (mut corr, mut unc) = (hist(), hist());
    let conns = cfg.conns as u64;
    let mut want: u64 = mine.iter().map(|(c, _)| (total + conns - 1 - *c as u64) / conns).sum();
    let mut part: Vec<Vec<u8>> = mine.iter().map(|_| Vec::with_capacity(cfg.msg_len)).collect();
    let mut chunk = vec![0u8; 64 * 1024];
    let (mut got, mut measured) = (0u64, 0u64);
    let mut seen = vec![0u64; (total as usize).div_ceil(64)]; // one bit per request number
    while want > 0 && Instant::now() < end && !stop.load(Relaxed) {
        busy.look(t0, t0 + Duration::from_nanos(span.1));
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
                    match uncorrected_ns(sent_at.slot(i), now, t0, end, stop)? {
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

//! Tick to order: a mock exchange on loopback TCP, and the small trading program that every runtime runs against it.
//!
//! The exchange is one plain thread that never sleeps. It sends 64-byte ticks on one connection (the feed) at
//! fixed times and takes 64-byte orders on another. The program reads a tick, updates its state and, for about one
//! tick in seven, writes an order. The time runs from just before the exchange hands the tick to the kernel until it
//! has read the whole order. The schedule never waits for the program, so a slow program is not asked less often.
//!
//! The exchange knows beforehand which orders must come, because the program's decisions follow from the ticks alone.
//! It compares every byte: a missing, wrong or extra order fails the run.
//!
//! - `t2o-steady`: one tick every 100 us.
//! - `t2o-burst`: 32 ticks in one write every 3.2 ms, so the same number per second.
//!
//! Local, made-up data. No exchange, account or key is involved.
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use hdrhistogram::Histogram;

use crate::workloads::{hist, record_ns};

/// Bytes of a tick and of an order.
pub const MSG: usize = 64;
pub const WORKLOADS: [&str; 2] = ["t2o-steady", "t2o-burst"];
/// Mean time between two ticks in both workloads.
const GAP: Duration = Duration::from_micros(100);
const BURST: usize = 32;
const SYMBOLS: usize = 16;
/// How long the exchange waits for the last orders.
const DRAIN: Duration = Duration::from_secs(2);
/// How long it listens for a surplus order once the program's loop has ended. Nothing is timed any more by then.
const QUIET: Duration = Duration::from_millis(20);

/// Marks on a tick: the first and the last one of the measured part.
const FIRST: u8 = 1;
const LAST: u8 = 2;

/// Ticks sent at one time, or None when `wl` is not one of [`WORKLOADS`].
pub fn burst_of(wl: &str) -> Option<usize> {
    match wl {
        "t2o-steady" => Some(1),
        "t2o-burst" => Some(BURST),
        _ => None,
    }
}

fn get(b: &[u8; MSG], at: usize) -> i64 {
    i64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

fn put(b: &mut [u8; MSG], at: usize, v: i64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

#[derive(Clone, Copy, Default)]
struct Book {
    bid: i64,
    bid_qty: i64,
    ask: i64,
    ask_qty: i64,
    /// Slow average of the middle price, times 16.
    mean16: i64,
}

/// The decision, the same code on every runtime: top of book per symbol, a slow average of the middle price, and an
/// order when the price has left the average and the sizes lean the same way.
///
/// Tick: 0 sequence, 8 symbol, 9 marks, 16 bid, 24 bid size, 32 ask, 40 ask size. Order: 0 sequence of the tick,
/// 8 symbol, 9 side, 16 price, 24 size, 32 number of the order. Little endian.
pub struct Strategy {
    books: [Book; SYMBOLS],
    next_seq: i64,
    orders: i64,
}

impl Default for Strategy {
    fn default() -> Self {
        Strategy { books: [Book::default(); SYMBOLS], next_seq: 0, orders: 0 }
    }
}

impl Strategy {
    /// # Panics
    /// When a tick is missing or out of order: the runtime lost or mixed up bytes, and its numbers would mean nothing.
    pub fn on_tick(&mut self, t: &[u8; MSG]) -> Option<[u8; MSG]> {
        let seq = get(t, 0);
        assert!(seq == self.next_seq, "t2o: tick {seq} arrived, expected {}", self.next_seq);
        self.next_seq += 1;
        let book = &mut self.books[usize::from(t[8]) % SYMBOLS];
        (book.bid, book.bid_qty, book.ask, book.ask_qty) = (get(t, 16), get(t, 24), get(t, 32), get(t, 40));
        let mid2 = book.bid + book.ask;
        if book.mean16 == 0 {
            book.mean16 = mid2 * 8;
        }
        let away = mid2 * 8 - book.mean16;
        book.mean16 += away / 16;
        let lean = (book.bid_qty - book.ask_qty) * 100 / (book.bid_qty + book.ask_qty).max(1);
        let (side, price) = match (away, lean) {
            (a, l) if a > 100 && l > 30 => (1, book.ask),
            (a, l) if a < -100 && l < -30 => (2, book.bid),
            _ => return None,
        };
        self.orders += 1;
        let mut o = [0u8; MSG];
        put(&mut o, 0, seq);
        o[8] = t[8];
        o[9] = side;
        put(&mut o, 16, price);
        put(&mut o, 24, lean.abs());
        put(&mut o, 32, self.orders);
        Some(o)
    }
}

/// What the program does with a tick: the decision, and the marks that delimit the measured part.
#[derive(Default)]
pub struct Program {
    strategy: Strategy,
    vcsw: u64,
}

impl Program {
    pub fn on_tick(&mut self, t: &[u8; MSG]) -> Option<[u8; MSG]> {
        crate::w2::mark_wake();
        if t[9] != 0 {
            if t[9] & FIRST != 0 {
                self.vcsw = crate::thread_vcsw();
            }
            if t[9] & LAST != 0 {
                crate::charge_measured_vcsw(self.vcsw);
            }
        }
        self.strategy.on_tick(t)
    }
}

/// One tick, and the order it must lead to.
struct Planned {
    tick: [u8; MSG],
    order: Option<[u8; MSG]>,
}

/// `n` ticks from a fixed seed, so every run of every runtime gets the same ones.
fn plan(n: usize, first_measured: usize) -> Vec<Planned> {
    let mut rng = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = |below: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        i64::try_from((rng >> 16) % below).expect("small")
    };
    let mut mid = [0i64; SYMBOLS];
    for (i, m) in mid.iter_mut().enumerate() {
        *m = 100_000 + 7_000 * i64::try_from(i).expect("few symbols");
    }
    let mut mirror = Strategy::default();
    (0..n)
        .map(|seq| {
            let symbol = usize::try_from(next(SYMBOLS as u64)).expect("small");
            mid[symbol] += next(11) - 5;
            let mut t = [0u8; MSG];
            put(&mut t, 0, i64::try_from(seq).expect("tick count"));
            t[8] = u8::try_from(symbol).expect("small");
            t[9] = if seq == first_measured { FIRST } else { 0 } | if seq + 1 == n { LAST } else { 0 };
            put(&mut t, 16, mid[symbol] - 1 - next(3));
            put(&mut t, 24, 1 + next(500));
            put(&mut t, 32, mid[symbol] + 1 + next(3));
            put(&mut t, 40, 1 + next(500));
            let order = mirror.on_tick(&t);
            Planned { tick: t, order }
        })
        .collect()
}

static TICKS: AtomicU64 = AtomicU64::new(0);
static LAG_P99: AtomicU64 = AtomicU64::new(0);
static CPU: AtomicU64 = AtomicU64::new(0);
static USED: AtomicBool = AtomicBool::new(false);

/// What a record of this workload holds beside the usual fields. None when this process did not run it.
pub fn record_fields() -> Option<Vec<(&'static str, u64)>> {
    USED.load(Relaxed).then(|| {
        vec![
            ("t2o_ticks", TICKS.load(Relaxed)),
            ("t2o_send_lag_p99_ns", LAG_P99.load(Relaxed)),
            ("t2o_exchange_cpu_ms", CPU.load(Relaxed)),
        ]
    })
}

/// Keep the runtime's threads off the exchange's CPU, as if the exchange were another machine. Call first in `main`.
pub fn reserve_cpu(wl: &str) -> Result<(), String> {
    match exchange_cpu()? {
        Some(cpu) if burst_of(wl).is_some() => crate::placement::leave_cpu(cpu).map_err(|e| format!("ARL_T2O_CPU: {e}")),
        _ => Ok(()),
    }
}

/// The CPU that the exchange thread runs on: `ARL_T2O_CPU`.
fn exchange_cpu() -> Result<Option<usize>, String> {
    match std::env::var("ARL_T2O_CPU") {
        Err(std::env::VarError::NotPresent) => Ok(None),
        Ok(v) => v.parse().map(Some).map_err(|_| format!("ARL_T2O_CPU: not a CPU: {v}")),
        Err(e) => Err(format!("ARL_T2O_CPU: {e}")),
    }
}

/// Every runtime gets the same socket options here, so a trial that asks for others is refused.
fn refuse_socket_options() -> Result<(), String> {
    let knobs = std::env::var("ARL_KNOBS").ok().and_then(|k| serde_json::from_str::<serde_json::Value>(&k).ok());
    let off = knobs.as_ref().is_some_and(|k| k["nodelay"] == false) || std::env::var("ARL_SMOL_NODELAY").is_ok_and(|v| v == "0");
    if off {
        return Err("nodelay=false is not a setting of the tick-to-order workloads: TCP_NODELAY is on for every runtime".into());
    }
    let other = ["ARL_SMOL_RCVBUF", "ARL_SMOL_SNDBUF", "ARL_SMOL_BUSY_POLL_US", "ARL_SMOL_QUICKACK"]
        .into_iter()
        .find(|v| std::env::var(v).is_ok_and(|x| x != "0"))
        .or_else(|| knobs.is_some_and(|k| !k["busy_poll_us"].is_null()).then_some("busy_poll_us"));
    other.map_or(Ok(()), |o| Err(format!("{o} is not a setting of the tick-to-order workloads: every runtime gets the same socket options")))
}

/// A running mock exchange.
pub struct Exchange {
    pub feed: SocketAddr,
    pub orders: SocketAddr,
    thread: std::thread::JoinHandle<Result<(Histogram<u64>, TcpStream), String>>,
}

impl Exchange {
    /// Listen, and send ticks for `warm` and then `measure` once the program has connected to `feed` and then to `orders`.
    pub fn start(wl: &str, warm: Duration, measure: Duration) -> Result<Self, String> {
        let burst = burst_of(wl).ok_or_else(|| format!("{wl} is not a tick-to-order workload"))?;
        refuse_socket_options()?;
        let cpu = exchange_cpu()?;
        let bind = || TcpListener::bind("127.0.0.1:0").and_then(|l| Ok((l.local_addr()?, l))).map_err(|e| e.to_string());
        let ((feed, feed_l), (orders, orders_l)) = (bind()?, bind()?);
        let count = |d: Duration| usize::try_from(d.as_nanos() / GAP.as_nanos()).expect("tick count") / burst * burst;
        let (skip, measured) = (count(warm), count(measure).max(burst));
        let plan = plan(skip + measured, skip);
        let thread = crate::placement::spawn_notifier(move || {
            if let Some(id) = cpu {
                if !core_affinity::set_for_current(core_affinity::CoreId { id }) {
                    return Err(format!("could not pin the exchange to core {id}"));
                }
            }
            let accept = |l: TcpListener| -> io::Result<TcpStream> {
                let (s, _) = l.accept()?;
                s.set_nodelay(true)?;
                s.set_nonblocking(true)?;
                Ok(s)
            };
            let feed = accept(feed_l).map_err(|e| e.to_string())?;
            let orders = accept(orders_l).map_err(|e| e.to_string())?;
            // The feed closes here, which ends the program's loop. The order connection stays open for `finish`.
            Ok((trade(&feed, &orders, &plan, burst, skip)?, orders))
        });
        Ok(Exchange { feed, orders, thread })
    }

    /// The program's loop has ended. Err says why the run does not count.
    pub fn finish(self) -> Result<Histogram<u64>, String> {
        let (h, mut orders) = self.thread.join().map_err(|_| "the exchange thread panicked".to_string())??;
        orders.set_nonblocking(false).and_then(|()| orders.set_read_timeout(Some(QUIET))).map_err(|e| e.to_string())?;
        let surplus = match orders.read(&mut [0u8; MSG]) {
            Ok(n) => n,
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => 0,
            Err(e) => return Err(format!("orders: {e}")),
        };
        if surplus > 0 {
            return Err("an order that no tick asked for, after the last one".into());
        }
        Ok(h)
    }
}

fn thread_cpu_us() -> u64 {
    // SAFETY: a zeroed timespec is valid, and clock_gettime fills it in.
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    assert!(rc == 0, "clock_gettime(CLOCK_THREAD_CPUTIME_ID): {}", io::Error::last_os_error());
    u64::try_from(ts.tv_sec).unwrap_or(0) * 1_000_000 + u64::try_from(ts.tv_nsec).unwrap_or(0) / 1_000
}

/// CPU time of everything in the process but the calling thread.
fn others_cpu_us() -> (u64, u64) {
    let own = thread_cpu_us();
    (crate::proc_cpu_us().saturating_sub(own), own)
}

fn trade(mut feed: impl Write, orders: &TcpStream, plan: &[Planned], burst: usize, skip: usize) -> Result<Histogram<u64>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(plan.len() * MSG);
    out.extend(plan.iter().flat_map(|p| p.tick));
    let mut expected = plan.iter().enumerate().filter_map(|(i, p)| p.order.as_ref().map(|o| (i, o))).peekable();
    let gap = GAP * u32::try_from(burst).expect("burst");
    let (mut h, mut lag) = (hist(), hist());
    // When each burst was handed to the kernel.
    let mut sent_at: Vec<Instant> = Vec::with_capacity(plan.len() / burst);
    let (mut sent, mut told) = (0usize, 0usize);
    let (mut buf, mut have) = ([0u8; MSG * BURST], 0usize);
    let t0 = Instant::now() + Duration::from_millis(5);
    let mut end = None;
    let mut before = None;
    while sent < out.len() || expected.peek().is_some() {
        let now = Instant::now();
        if told < plan.len() / burst && now >= t0 + gap * u32::try_from(told).expect("burst count") {
            if told * burst == skip {
                before = Some(others_cpu_us());
            }
            let now = Instant::now();
            if told * burst >= skip {
                let due = t0 + gap * u32::try_from(told).expect("burst count");
                record_ns(&mut lag, u64::try_from((now - due).as_nanos()).unwrap_or(u64::MAX));
            }
            sent_at.push(now);
            told += 1;
        }
        // What is due and not yet in the kernel. A full socket is the program's delay: `sent_at` stays.
        let due = told * burst * MSG;
        if sent < due {
            match feed.write(&out[sent..due]) {
                Ok(n) => sent += n,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {}
                Err(e) => return Err(format!("feed: {e}")),
            }
        }
        match (&*orders).read(&mut buf[have..]) {
            Ok(0) => return Err("the program closed its order connection early".into()),
            Ok(n) => {
                let now = Instant::now();
                have += n;
                let whole = have / MSG * MSG;
                for got in buf[..whole].chunks_exact(MSG) {
                    let (i, want) = expected.next().ok_or("an order that no tick asked for")?;
                    if got != want {
                        return Err(format!("a wrong order for tick {i}"));
                    }
                    if i / burst >= sent_at.len() {
                        return Err(format!("an order for tick {i} before the tick"));
                    }
                    if i >= skip {
                        record_ns(&mut h, u64::try_from((now - sent_at[i / burst]).as_nanos()).unwrap_or(u64::MAX));
                    }
                }
                buf.copy_within(whole..have, 0);
                have -= whole;
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {}
            Err(e) => return Err(format!("orders: {e}")),
        }
        if sent == out.len() && now > *end.get_or_insert(now + DRAIN) {
            return Err(format!("{} orders did not arrive", expected.count()));
        }
    }
    let (others, own) = others_cpu_us();
    let (others0, own0) = before.expect("the measured part began");
    crate::store_measured_cpu_ms((others.saturating_sub(others0)) / 1_000);
    CPU.store((own - own0) / 1_000, Relaxed);
    TICKS.store(u64::try_from(plan.len() - skip).expect("tick count"), Relaxed);
    LAG_P99.store(lag.value_at_quantile(0.99), Relaxed);
    USED.store(true, Relaxed);
    if have > 0 {
        return Err("a piece of an order that no tick asked for".into());
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_is_the_same_every_time_and_asks_for_about_one_order_in_seven() {
        let (a, b) = (plan(50_000, 100), plan(50_000, 100));
        assert!(a.iter().zip(&b).all(|(x, y)| x.tick == y.tick && x.order == y.order));
        let orders = a.iter().filter(|p| p.order.is_some()).count();
        assert!((6_000..8_000).contains(&orders), "{orders} orders for 50,000 ticks");
        assert_eq!(a.iter().filter(|p| p.tick[9] & FIRST != 0).count(), 1);
        assert_eq!(a.iter().filter(|p| p.tick[9] & LAST != 0).count(), 1);
    }

    #[test]
    #[should_panic(expected = "tick 2 arrived, expected 1")]
    fn a_lost_tick_is_noticed() {
        let p = plan(3, 0);
        let mut s = Strategy::default();
        s.on_tick(&p[0].tick);
        s.on_tick(&p[2].tick);
    }

    /// Run a program that answers as `answer` says, given the tick's number and the right order.
    fn run_with(answer: impl Fn(usize, [u8; MSG]) -> Vec<u8> + Send + 'static) -> Result<Histogram<u64>, String> {
        run_and_end_with(answer, Vec::new())
    }

    /// The same, and the program writes `end` after the last tick.
    fn run_and_end_with(answer: impl Fn(usize, [u8; MSG]) -> Vec<u8> + Send + 'static, end: Vec<u8>) -> Result<Histogram<u64>, String> {
        crate::placement::remember_start_cpus();
        let x = Exchange::start("t2o-burst", Duration::from_millis(10), Duration::from_millis(100)).unwrap();
        let t = program(x.feed, x.orders, answer, end);
        // As in the adapters: the exchange is asked for its result when the program's loop has ended.
        let orders = t.join().unwrap();
        let r = x.finish();
        drop(orders);
        r
    }

    /// A plain program on a thread of its own. It hands back its order connection, still open.
    fn program(
        feed: SocketAddr, orders: SocketAddr, answer: impl Fn(usize, [u8; MSG]) -> Vec<u8> + Send + 'static, end: Vec<u8>,
    ) -> std::thread::JoinHandle<TcpStream> {
        std::thread::spawn(move || {
            let (mut f, mut o) = (TcpStream::connect(feed).unwrap(), TcpStream::connect(orders).unwrap());
            o.set_nodelay(true).unwrap();
            let (mut s, mut b, mut n) = (Strategy::default(), [0u8; MSG], 0);
            while f.read_exact(&mut b).is_ok() {
                if let Some(order) = s.on_tick(&b) {
                    if o.write_all(&answer(n, order)).is_err() {
                        break;
                    }
                }
                n += 1;
            }
            let _ = o.write_all(&end);
            o
        })
    }

    #[test]
    fn right_orders_are_timed_and_wrong_missing_or_extra_ones_fail_the_run() {
        let h = run_with(|_, o| o.to_vec()).unwrap();
        assert!(h.len() > 50 && h.min() > 1_000, "{} orders, min {} ns", h.len(), h.min());
        let e = run_with(|n, mut o| { o[16] ^= u8::from(n > 200); o.to_vec() }).unwrap_err();
        assert!(e.contains("wrong order"), "{e}");
        let e = run_with(|n, o| if n > 200 { Vec::new() } else { o.to_vec() }).unwrap_err();
        assert!(e.contains("did not arrive"), "{e}");
        let e = run_with(|n, o| if n > 200 { [o, o].concat() } else { o.to_vec() }).unwrap_err();
        assert!(e.contains("wrong order"), "{e}");
    }

    #[test]
    fn one_wrong_byte_anywhere_in_an_order_fails_the_run() {
        for at in 0..MSG {
            let e = run_with(move |n, mut o| { o[at] ^= u8::from(n > 40); o.to_vec() }).expect_err(&format!("byte {at} was not compared"));
            assert!(e.contains("wrong order"), "byte {at}: {e}");
        }
    }

    /// Bytes after the last order that the exchange waits for are still too many: a whole order, and a piece of one.
    #[test]
    fn an_extra_order_after_the_last_one_fails_the_run() {
        for extra in [MSG, 1] {
            let e = run_and_end_with(|_, o| o.to_vec(), vec![7; extra]).expect_err(&format!("{extra} extra bytes were not noticed"));
            assert!(e.contains("no tick asked for"), "{e}");
        }
    }

    /// Notes the size of every write, and takes `HAND_OVER` before the kernel gets it.
    struct SlowFeed {
        to: TcpStream,
        sizes: std::sync::Arc<std::sync::Mutex<Vec<usize>>>,
    }
    const HAND_OVER: Duration = Duration::from_millis(2);

    impl Write for SlowFeed {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.sizes.lock().unwrap().push(b.len());
            std::thread::sleep(HAND_OVER);
            self.to.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Two things that no order shows: the clock starts before the kernel gets the tick, and a burst is one write.
    #[test]
    fn the_time_includes_the_hand_over_and_a_burst_goes_out_at_once() {
        for wl in WORKLOADS {
            let burst = burst_of(wl).unwrap();
            let (n, skip) = (burst * 30, burst * 3);
            let bind = || TcpListener::bind("127.0.0.1:0").unwrap();
            let (feed_l, orders_l) = (bind(), bind());
            let t = program(feed_l.local_addr().unwrap(), orders_l.local_addr().unwrap(), |_, o| o.to_vec(), Vec::new());
            let (to, orders) = (feed_l.accept().unwrap().0, orders_l.accept().unwrap().0);
            for s in [&to, &orders] {
                s.set_nodelay(true).unwrap();
                s.set_nonblocking(true).unwrap();
            }
            let sizes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let h = trade(SlowFeed { to, sizes: sizes.clone() }, &orders, &plan(n, skip), burst, skip).unwrap();
            t.join().unwrap();
            assert!(!h.is_empty() && h.min() >= 1_990_000, "{wl}: min {} ns is without the {HAND_OVER:?} of the hand-over", h.min());
            // A machine that lags behind may owe two bursts at once, but never sends a part of one.
            let sizes = sizes.lock().unwrap();
            assert!(sizes.iter().all(|s| s % (if wl == "t2o-burst" { 32 } else { 1 } * MSG) == 0), "{wl}: {sizes:?}");
            assert_eq!(sizes.iter().sum::<usize>(), n * MSG, "{wl}");
        }
    }
}

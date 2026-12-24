//! Does the long run hold more and more memory? `examples/rt2_soak.rs` against servers on this machine, at full speed
//! (`--features rt2-hyper`, no network), with an allocator that counts what is allocated and not yet freed. The count
//! is taken four times while the run goes on, each time after twice as many messages, HTTP requests or connections.
//!
//! The resident memory of a process cannot answer this: it also grows when a page is used for the first time. The count
//! is that of the whole process, so the servers are in it, and they keep nothing either. Not in it are the stacks of
//! threads and what the kernel holds.
#![cfg(feature = "rt2-hyper")]

#[path = "common/lib_servers.rs"]
mod servers;
#[allow(dead_code)]
#[path = "../examples/rt2_soak.rs"]
mod soak;

use serde_json::Value;
use servers::{client_frame, frame, request_head, with_timeout, ws_handshake, Conn, CLOSE, PING, PONG, TEXT};
use soak::{Feed, Limits, Setup, Target};
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicI64, AtomicU16, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The system's allocator, and a count of what it has handed out and not got back.
struct Counting;

static BYTES: AtomicI64 = AtomicI64::new(0);
static ALLOCATIONS: AtomicI64 = AtomicI64::new(0);

fn add(bytes: usize, allocations: i64) {
    BYTES.fetch_add(bytes as i64, Relaxed);
    ALLOCATIONS.fetch_add(allocations, Relaxed);
}

// SAFETY: every call goes to `System` with the caller's own arguments and returns what `System` returned, so the
// caller's promises to this allocator are those that `System` needs. The counters do not allocate.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() {
            add(layout.size(), 1);
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(layout);
        if !p.is_null() {
            add(layout.size(), 1);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout);
        BYTES.fetch_sub(layout.size() as i64, Relaxed);
        ALLOCATIONS.fetch_sub(1, Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new = System.realloc(p, layout, new_size);
        if !new.is_null() {
            add(new_size, 0);
            BYTES.fetch_sub(layout.size() as i64, Relaxed);
        }
        new
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// How far the last sample may be above the first. What is in flight differs from sample to sample: records of TLS and
/// buffers of up to 64 KB on each side of each connection, and a connection that is just being made or taken down. That
/// is some tens of kilobytes and some tens of allocations. Between the first and the last sample are 875 requests or
/// connections, or millions of messages. One allocation left behind by each is 875 or more, one kilobyte is 875 KB. The
/// server that ends connections does it in three ways in turn ([`short`]), so one left behind by a single way is 291.
const SLACK_BYTES: i64 = 256 << 10;
const SLACK_ALLOCATIONS: i64 = 100;

/// Connections before the count starts, where connections are counted. The servers of these tests keep the last 256
/// TLS sessions, three allocations for each, so that a client can take one up again. Until that store is full the
/// count of the process rises with every connection, and it says nothing about the client. Without session tickets
/// the first 1,000 connections add nothing.
const WARM_UP: u64 = 300;

#[derive(Clone, Copy, Debug)]
struct Sample {
    at: u64,
    bytes: i64,
    allocations: i64,
}

/// What a run counts, and the samples taken at the four counts. Static, because the example's hooks are plain functions.
struct Samples {
    count: AtomicU64,
    /// How many are not counted at the start.
    warm_up: AtomicU64,
    first_at: AtomicU64,
    /// Room for all four from the start, so that a sample does not change the next one.
    taken: Mutex<Vec<Sample>>,
}

static SAMPLES: Samples =
    Samples { count: AtomicU64::new(0), warm_up: AtomicU64::new(0), first_at: AtomicU64::new(1), taken: Mutex::new(Vec::new()) };

impl Samples {
    fn start(&self, warm_up: u64, first_at: u64) {
        self.count.store(0, SeqCst);
        self.warm_up.store(warm_up, SeqCst);
        self.first_at.store(first_at, SeqCst);
        *self.taken.lock().unwrap() = Vec::with_capacity(4);
    }

    /// One more message, request or connection.
    fn one_more(&self) {
        let all = self.count.fetch_add(1, SeqCst) + 1;
        let (n, first) = (all.saturating_sub(self.warm_up.load(SeqCst)), self.first_at.load(SeqCst));
        if [1, 2, 4, 8].contains(&(n / first)) && n % first == 0 {
            self.taken.lock().unwrap().push(Sample { at: n, bytes: BYTES.load(SeqCst), allocations: ALLOCATIONS.load(SeqCst) });
        }
    }

    fn all_taken(&self) -> bool {
        self.taken.lock().unwrap().len() == 4
    }
}

/// Thrown by [`Reports`] through the example, whose run has no other end than a time.
struct Finished;

/// Takes the example's reports and keeps none of them. It ends the run at the first one after the last sample.
struct Reports {
    line: Vec<u8>,
    /// The errors that the servers of this test make. Any other means that the run is not the one that was meant.
    expected: &'static [&'static str],
}

impl Write for Reports {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(b);
        Ok(b.len())
    }

    /// The example flushes after every line.
    fn flush(&mut self) -> io::Result<()> {
        let line: Value = serde_json::from_slice(&self.line).expect("a line of JSON");
        self.line.clear();
        if let Some(errors) = line["errors"].as_object() {
            assert!(errors.keys().all(|e| self.expected.contains(&e.as_str())), "{line}");
        }
        if SAMPLES.all_taken() {
            resume_unwind(Box::new(Finished));
        }
        Ok(())
    }
}

struct Server {
    port: u16,
    /// Connections that were served to the end of the script.
    served: Arc<AtomicU64>,
}

/// Takes one connection after another, for as long as the process lives, and keeps nothing of them.
fn server(script: impl Fn(&mut Conn, u64) + Send + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let served = Arc::new(AtomicU64::new(0));
    let count = served.clone();
    std::thread::spawn(move || loop {
        let mut conn = Conn::new(true, listener.accept().unwrap().0);
        script(&mut conn, count.load(SeqCst));
        count.fetch_add(1, SeqCst);
        // An unread byte would turn the end of the connection into a reset.
        while matches!(conn.read(&mut [0; 512]), Ok(n) if n > 0) {}
    });
    Server { port, served }
}

fn subscribed(c: &mut Conn) {
    ws_handshake(c);
    assert_eq!(client_frame(c).unwrap().0, TEXT);
}

fn send(c: &mut Conn, bytes: &[u8]) -> io::Result<()> {
    c.write_all(bytes)?;
    c.flush()
}

/// A message of the first public feed, as long as the real ones.
fn coinbase_price(i: u64) -> String {
    let (cents, size) = (i * 37 % 100, i * 7_919 % 100_000_000);
    format!(
        r#"{{"type":"ticker","sequence":{},"product_id":"BTC-USD","price":"48215.{cents:02}","open_24h":"47900.01","volume_24h":"9123.{size:08}","low_24h":"47011.5","high_24h":"48999","volume_30d":"301234.{size:08}","best_bid":"48215.{cents:02}","best_bid_size":"0.{size:08}","best_ask":"48216.{cents:02}","best_ask_size":"{}","side":"buy","time":"2026-01-31T23:59:59.{size:08}Z","trade_id":{},"last_size":"0.{size}"}}"#,
        90_000_000_000 + i,
        i % 13,
        700_000_000 + i,
    )
}

/// And one of the second.
fn kraken_price(i: u64) -> String {
    let cents = i * 37 % 100;
    format!(
        r#"{{"channel":"ticker","type":"update","data":[{{"symbol":"BTC/USD","bid":48215.{cents:02},"bid_qty":0.{i:08},"ask":48216.{cents:02},"ask_qty":1.5,"last":48215.9,"volume":1234.5,"vwap":48011.2,"low":47011.5,"high":48999.0,"change":12.5,"change_pct":0.03}}]}}"#
    )
}

/// A price, a heartbeat and a ping every few milliseconds, and the client's answer to the ping, until the client goes.
fn steady(c: &mut Conn, _: u64) {
    subscribed(c);
    for i in 0.. {
        let texts = [kraken_price(i), r#"{"channel":"heartbeat"}"#.into()];
        let sent = texts.iter().try_for_each(|t| send(c, &frame(true, TEXT, t.as_bytes())));
        if sent.and_then(|()| send(c, &frame(true, PING, b"still there?"))).is_err() {
            return;
        }
        match client_frame(c) {
            Ok((opcode, payload)) => assert_eq!((opcode, payload.as_slice()), (PONG, &b"still there?"[..])),
            Err(_) => return,
        }
        sleep(Duration::from_millis(3));
    }
}

/// Prices as fast as the client takes them.
fn flood(c: &mut Conn, _: u64) {
    let frames: Vec<u8> = (0..500).flat_map(|i| frame(true, TEXT, coinbase_price(i).as_bytes())).collect();
    subscribed(c);
    while send(c, &frames).is_ok() {}
}

fn http_price(c: &mut Conn, _: u64) {
    let body = r#"{"error":[],"result":{"XXBTZUSD":{"a":["48216.0","1","1.000"],"b":["48215.0","2","2.000"],"c":["48215.7","0.01"]}}}"#;
    request_head(c).unwrap().expect("a request");
    send(c, format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
}

/// Ends each connection in one of the ways of a real server: after the subscription, after a price, or with a close frame.
fn short(c: &mut Conn, i: u64) {
    subscribed(c);
    if i % 3 > 0 {
        send(c, &frame(true, TEXT, coinbase_price(i).as_bytes())).unwrap();
    }
    if i % 3 > 1 {
        send(c, &frame(true, CLOSE, &1001u16.to_be_bytes())).unwrap();
    }
    c.end();
}

/// The `is_price` of the public feeds.
fn public(feed: usize, message: &Value) -> bool {
    type IsPrice = fn(&Value) -> bool;
    static PUBLIC: OnceLock<[IsPrice; 2]> = OnceLock::new();
    PUBLIC.get_or_init(|| Setup::public().feeds.map(|f| f.is_price))[feed](message)
}

/// The port whose connections are counted. The example looks the host up once for each.
static COUNTED_PORT: AtomicU16 = AtomicU16::new(0);

fn lookup(_: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    if port == COUNTED_PORT.load(SeqCst) {
        SAMPLES.one_more();
    }
    Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
}

/// Runs the example on feed `a`, feed `b` and an HTTP server until the four samples are there, and compares them.
fn run(name: &str, (warm_up, first_at): (u64, u64), servers: [&Server; 3], expected: &'static [&'static str], change: impl FnOnce(&mut Setup) + Send + 'static) {
    let ports = servers.map(|s| s.port);
    SAMPLES.start(warm_up, first_at);
    let start = Instant::now();
    with_timeout(120, move || {
        let ms = Duration::from_millis;
        let target = |port, path| Target { host: "localhost", port, path };
        let feed = |name, port, is_price| Feed { name, target: target(port, "/feed"), subscribe: r#"{"subscribe":"prices"}"#, is_price };
        let limits = Limits {
            connect: ms(8_000),
            silence: ms(8_000),
            price_silence: ms(8_000),
            first_wait: ms(1),
            longest_wait: ms(1),
            good_after: ms(60_000),
            http_every: ms(60_000),
        };
        let mut setup = Setup {
            feeds: [feed("a", ports[0], |m| public(0, m)), feed("b", ports[1], |m| public(1, m))],
            http: target(ports[2], "/price"),
            tls: servers::client_tls(),
            limits,
            lookup,
        };
        change(&mut setup);
        let mut out = Reports { line: Vec::with_capacity(4 << 10), expected };
        let ran = catch_unwind(AssertUnwindSafe(|| soak::run(setup, ms(20), Duration::ZERO, &mut out)));
        match ran {
            Ok(ended) => panic!("the run ended by itself: {ended:?}"),
            Err(end) if end.is::<Finished>() => {}
            Err(panic) => resume_unwind(panic),
        }
    });
    let samples = SAMPLES.taken.lock().unwrap().clone();
    println!("{name}, {:?}", start.elapsed());
    for s in &samples {
        println!("{:>9}: {:>8} bytes in {:>5} allocations", s.at, s.bytes, s.allocations);
    }
    let [first, .., last] = samples[..] else { panic!("no samples") };
    assert_eq!((samples.len(), last.at), (4, 8 * first_at), "the run did not get to the last sample");
    let (bytes, allocations) = (last.bytes - first.bytes, last.allocations - first.allocations);
    assert!(bytes <= SLACK_BYTES && allocations <= SLACK_ALLOCATIONS, "{name}: {bytes} bytes and {allocations} allocations more: {samples:?}");
}

/// The count is that of the process, so only one test may run at a time.
fn alone() -> impl Drop {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn messages_leave_nothing_behind() {
    let _alone = alone();
    let first_at = if cfg!(debug_assertions) { 5_000 } else { 500_000 };
    let (a, b, http) = (server(flood), server(steady), server(http_price));
    run("messages", (0, first_at), [&a, &b, &http], &[], |setup| {
        setup.feeds[0].is_price = |m| {
            SAMPLES.one_more();
            let price = public(0, m);
            assert!(price, "{m}");
            price
        };
        setup.feeds[1].is_price = |m| {
            SAMPLES.one_more();
            public(1, m)
        };
    });
}

#[test]
fn http_requests_leave_nothing_behind() {
    let _alone = alone();
    let (a, b, http) = (server(steady), server(steady), server(http_price));
    COUNTED_PORT.store(http.port, SeqCst);
    run("HTTP requests", (WARM_UP, 125), [&a, &b, &http], &[], |setup| {
        setup.limits.http_every = Duration::from_millis(1);
        setup.feeds[0].is_price = |m| public(1, m); // both streams send what the second feed does
    });
    // The last sample is taken when request 1,000 after the warm-up starts.
    assert!(http.served.load(SeqCst) >= WARM_UP + 999);
}

#[test]
fn reconnects_leave_nothing_behind() {
    let _alone = alone();
    let (a, b, http) = (server(short), server(steady), server(http_price));
    COUNTED_PORT.store(a.port, SeqCst);
    let ends = &["a: protocol, Connection reset without closing handshake", "a: closed by the server"];
    run("reconnects", (WARM_UP, 125), [&a, &b, &http], ends, |_| {});
    assert!(a.served.load(SeqCst) >= WARM_UP + 999);
}

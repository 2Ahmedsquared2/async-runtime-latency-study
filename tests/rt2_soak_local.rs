//! `examples/rt2_soak.rs` against servers on this machine that fail in every way a feed can (`--features rt2-hyper`,
//! no network). Each server is one `std` thread behind TLS that takes one connection after another. What it does with
//! each is a function from a list, and it writes down when the connection came and what it sent.
//!
//! Every gap between two connections has an exact lower limit, taken from the server's clock before the client can
//! know of the failure. Upper limits are generous, because the machine may be busy.
//!
//! The last tests are of single functions of the example and need no server.
#![cfg(feature = "rt2-hyper")]

#[path = "common/lib_servers.rs"]
mod servers;
#[allow(dead_code)]
#[path = "../examples/rt2_soak.rs"]
mod soak;

use serde_json::{json, Value};
use servers::{client_frame, frame, frame_head, request_head, with_timeout, ws_handshake, Bad, Conn, CLOSE, PING, PONG, TEXT};
use soak::{Feed, Limits, Setup, Target};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

const SUBSCRIBE: &str = r#"{"subscribe":"prices"}"#;
const PRICE: &str = r#"{"type":"price","bid":1}"#;
const HEARTBEAT: &str = r#"{"type":"heartbeat"}"#;

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Limits that no test reaches by accident. A test shortens those it is about.
const LIMITS: Limits = Limits {
    connect: ms(8_000),
    silence: ms(8_000),
    price_silence: ms(8_000),
    first_wait: ms(50),
    longest_wait: ms(400),
    good_after: ms(8_000),
    http_every: ms(60_000),
};

/// One connection as the server saw it.
struct Session {
    conn: Conn,
    came: Instant,
    /// Just before the server last sent something or ended its side: no later than the client can have seen it.
    last: Instant,
    last_price: Instant,
    messages: u64,
    bytes: u64,
    prices: u64,
}

type Script = fn(&mut Session);

impl Session {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.last = Instant::now();
        self.conn.write_all(bytes)?;
        self.conn.flush()
    }

    /// A text message. False when the client is gone.
    fn text(&mut self, text: &str) -> bool {
        let sent = self.send(&frame(true, TEXT, text.as_bytes())).is_ok();
        if sent {
            self.messages += 1;
            self.bytes += text.len() as u64;
        }
        sent
    }

    fn prices(&mut self, n: u64) {
        for _ in 0..n {
            assert!(self.text(PRICE));
            self.last_price = self.last;
            self.prices += 1;
        }
    }

    /// The handshake, for the path and the host that the client was given.
    fn handshake(&mut self) {
        let head = ws_handshake(&mut self.conn);
        assert!(head.starts_with("GET /feed/v2 HTTP/1.1\r\n"), "{head}");
        let host = format!("\r\nhost: localhost:{}\r\n", self.conn.tcp().local_addr().unwrap().port());
        assert!(head.to_ascii_lowercase().contains(&host), "{head}");
    }

    /// The handshake, and the subscription that must come with every connection.
    fn subscribed(&mut self) {
        self.subscribed_with(SUBSCRIBE);
    }

    fn subscribed_with(&mut self, wanted: &str) {
        self.handshake();
        let (opcode, text) = client_frame(&mut self.conn).unwrap();
        assert!((opcode, text.as_slice()) == (TEXT, wanted.as_bytes()), "opcode {opcode}, {} bytes", text.len());
    }

    /// A price every 10 ms until the client goes.
    fn prices_until_client_goes(&mut self) {
        while self.text(PRICE) {
            self.prices += 1;
            sleep(ms(10));
        }
    }

    /// Ends the server's side.
    fn end(&mut self) {
        self.last = Instant::now();
        self.conn.end();
    }

    /// Reads until the client goes away. An unread byte would turn the end of the connection into a reset.
    fn until_client_goes(&mut self) {
        while matches!(self.conn.read(&mut [0; 512]), Ok(n) if n > 0) {}
    }
}

struct Server {
    port: u16,
    thread: JoinHandle<Vec<Session>>,
}

/// Takes one connection for each script. A connection after the last one is refused, which the example would count.
fn server(scripts: Vec<Script>) -> Server {
    server_on(TcpListener::bind("127.0.0.1:0").unwrap(), scripts)
}

fn server_on(listener: TcpListener, scripts: Vec<Script>) -> Server {
    let port = listener.local_addr().unwrap().port();
    let serve = move |script: Script| {
        let s = listener.accept().unwrap().0;
        let now = Instant::now();
        let conn = Conn::new(true, s);
        let mut session = Session { conn, came: now, last: now, last_price: now, messages: 0, bytes: 0, prices: 0 };
        script(&mut session);
        session.until_client_goes();
        session
    };
    Server { port, thread: std::thread::spawn(move || scripts.into_iter().map(serve).collect()) }
}

/// A healthy feed until the client goes.
fn steady(s: &mut Session) {
    s.subscribed();
    s.prices_until_client_goes();
}

fn http_good(s: &mut Session) {
    let body = r#"{"error":[],"result":{"PAIR":{"c":["48215.7","1"]}}}"#;
    http_answer(s, format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
}

fn http_answer(s: &mut Session, answer: &[u8]) {
    let head = request_head(&mut s.conn).unwrap().expect("a request");
    assert!(head.starts_with("GET /price HTTP/1.1\r\n"), "{head}");
    assert!(head.to_ascii_lowercase().contains("\r\nhost: localhost\r\n"), "{head}");
    // The client may go before the end of an answer that it does not want.
    let _ = s.send(answer);
}

/// What one run printed, and what its servers saw.
struct Ran {
    /// Before the example was called.
    start: Instant,
    first: Value,
    reports: Vec<Value>,
    a: Vec<Session>,
    b: Vec<Session>,
    http: Vec<Session>,
}

impl Ran {
    /// A count of one feed over all reports.
    fn sum(&self, feed: &str, field: &str) -> u64 {
        self.reports.iter().map(|r| r[feed][field].as_u64().expect("a count")).sum()
    }

    fn max(&self, feed: &str, field: &str) -> u64 {
        self.reports.iter().map(|r| r[feed][field].as_u64().expect("a time")).max().unwrap()
    }

    /// The errors of all reports together.
    fn errors(&self) -> Value {
        let mut all = serde_json::Map::new();
        for (kind, n) in self.reports.iter().flat_map(|r| r["errors"].as_object().expect("errors")) {
            let before = all.get(kind).and_then(Value::as_u64).unwrap_or(0);
            all.insert(kind.clone(), (before + n.as_u64().unwrap()).into());
        }
        all.into()
    }
}

/// Runs the example with feeds `a` and `b`, every script to its end, under a time limit.
fn run(limits: Limits, run_for: Duration, a: Vec<Script>, b: Vec<Script>, http: Vec<Script>) -> Ran {
    run_with(|m| m["type"] == "price", limits, run_for, a, b, http)
}

/// The same, with the test's own way to tell a price.
fn run_with(is_price: fn(&Value) -> bool, limits: Limits, run_for: Duration, a: Vec<Script>, b: Vec<Script>, http: Vec<Script>) -> Ran {
    let change = move |setup: &mut Setup| setup.feeds.iter_mut().for_each(|f| f.is_price = is_price);
    run_on([server(a), server(b), server(http)], limits, run_for, change)
}

/// The same with servers that are there already, for feed `a`, feed `b` and HTTP. `change` has the last word on the setup.
/// Every try to connect again must reach its server.
fn run_on(servers: [Server; 3], limits: Limits, run_for: Duration, change: impl FnOnce(&mut Setup) + Send + 'static) -> Ran {
    let ran = run_unreached(servers, limits, run_for, change);
    for (feed, seen) in [("a", &ran.a), ("b", &ran.b)] {
        assert_eq!(ran.sum(feed, "reconnects"), seen.len() as u64 - 1, "reconnects of {feed}");
    }
    ran
}

/// The same for a client that does not reach a server with every try.
fn run_unreached(servers: [Server; 3], limits: Limits, run_for: Duration, change: impl FnOnce(&mut Setup) + Send + 'static) -> Ran {
    with_timeout(20, move || {
        let [a, b, http] = servers;
        let target = |s: &Server, path| Target { host: "localhost", port: s.port, path };
        let is_price = |m: &Value| m["type"] == "price";
        let feed = |name, s| Feed { name, target: target(s, "/feed/v2"), subscribe: SUBSCRIBE, is_price };
        let mut setup = Setup {
            feeds: [feed("a", &a), feed("b", &b)],
            http: target(&http, "/price"),
            tls: servers::client_tls(),
            limits,
            lookup: Setup::public().lookup,
        };
        change(&mut setup);
        let mut out = Vec::new();
        let cpu = async_runtime_latency::proc_cpu_us();
        let start = Instant::now();
        soak::run(setup, ms(50), run_for, &mut out).unwrap();
        assert!(start.elapsed() >= run_for);
        let cpu = async_runtime_latency::cpu_ms_between(cpu, async_runtime_latency::proc_cpu_us());
        let out = String::from_utf8(out).unwrap();
        println!("{out}");
        let mut lines = out.lines().map(|l| serde_json::from_str::<Value>(l).expect("a line of JSON"));
        let first = lines.next().unwrap();
        let reports: Vec<Value> = lines.collect();
        // Each report has the CPU time since the one before, so together they cannot have more than there was. The
        // time is that of the whole process, on both sides.
        let reported: u64 = reports.iter().map(|r| r["cpu_ms"].as_u64().expect("a time")).sum();
        assert!(reported <= cpu, "{reported} ms of CPU in the reports, {cpu} ms used");
        let seen = |s: Server| s.thread.join().expect("a server thread");
        Ran { start, first, reports, a: seen(a), b: seen(b), http: seen(http) }
    })
}

/// Connection `i + 1` came at least `limit` and `wait` after `from`, a time of connection `i`, and not much later.
fn assert_gap(name: &str, from: Instant, next: &Session, least: Duration) {
    let gap = next.came - from;
    println!("{name}: {gap:?}, at least {least:?}");
    assert!(gap >= least, "{name}: connected again after {gap:?}, not {least:?}");
    assert!(gap < least + ms(3_000), "{name}: connected again only after {gap:?}, not {least:?}");
}

#[test]
fn a_stream_that_ends_is_connected_again() {
    let ran = run(
        LIMITS,
        ms(1_500),
        vec![
            |s| {
                s.subscribed();
                s.prices(3);
                s.send(&frame(true, TEXT, PRICE.as_bytes())[..9]).unwrap();
                s.end();
            },
            // The same, but TLS does not say that it ends.
            |s| {
                s.subscribed();
                s.prices(4);
                s.send(&frame(true, TEXT, PRICE.as_bytes())[..9]).unwrap();
                s.last = Instant::now();
                s.conn.tcp().shutdown(std::net::Shutdown::Write).unwrap();
            },
            steady,
        ],
        vec![
            |s| {
                s.subscribed();
                s.prices(5);
                s.send(&frame(true, CLOSE, &1001u16.to_be_bytes())).unwrap();
                s.end();
            },
            steady,
        ],
        vec![http_good],
    );
    let wanted = json!({
        "a: protocol, Connection reset without closing handshake": 1,
        "a: io UnexpectedEof": 1,
        "b: closed by the server": 1,
    });
    assert_eq!(ran.errors(), wanted);
    assert_gap("cut", ran.a[0].last, &ran.a[1], ms(50));
    assert_gap("cut, no close_notify", ran.a[1].last, &ran.a[2], ms(100));
    assert_gap("closed", ran.b[0].last, &ran.b[1], ms(50));
    // More than came before the last failure, so prices flow again.
    assert!(ran.sum("a", "prices") > 3 + 4 + 5, "{}", ran.sum("a", "prices"));
    assert!(ran.sum("b", "prices") > 5 + 5, "{}", ran.sum("b", "prices"));
    assert!(ran.reports.last().unwrap()["a"]["prices"].as_u64() > Some(0));
}

#[test]
fn a_silent_connection_is_ended_and_connected_again() {
    let ran = run(
        Limits { silence: ms(500), connect: ms(1_000), ..LIMITS },
        ms(3_000),
        vec![
            |s| {
                s.subscribed();
                s.prices(3);
            },
            // Silent from the start.
            Session::subscribed,
            steady,
        ],
        // Takes the connection and never says a word, not even for TLS.
        vec![|s| while matches!(s.conn.tcp().read(&mut [0; 512]), Ok(n) if n > 0) {}, steady],
        vec![http_good],
    );
    assert_eq!(ran.errors(), json!({"a: silent": 2, "b: no connection in time": 1}));
    assert_gap("prices, then silent", ran.a[0].last, &ran.a[1], ms(500 + 50));
    assert_gap("silent", ran.a[1].came, &ran.a[2], ms(500 + 100));
    // The client's time starts with the host lookup, before the connection comes and after the start of the run.
    assert_gap("no TLS", ran.start, &ran.b[1], ms(1_000 + 50));
    assert!(ran.max("a", "longest_silence_ms") >= 500);
    assert!(ran.sum("a", "prices") > 3 && ran.sum("b", "prices") > 0);
}

#[test]
fn a_stream_with_heartbeats_and_no_price_is_connected_again() {
    fn heartbeats(s: &mut Session) {
        s.subscribed();
        while s.text(HEARTBEAT) {
            sleep(ms(10));
        }
    }
    let ran = run(
        // Heartbeats for longer than `good_after` do not make a connection a good one.
        Limits { silence: ms(500), price_silence: ms(700), good_after: ms(200), ..LIMITS },
        ms(4_000),
        vec![
            heartbeats,
            |s| {
                s.subscribed();
                s.prices(1);
                while s.text(HEARTBEAT) {
                    sleep(ms(10));
                }
            },
            // Prices for longer than the limit.
            steady,
        ],
        vec![
            // As fast as the server can. (A stream that never lets its reader wait is the case of `rt2_deadline.rs`.)
            |s| {
                s.subscribed();
                while s.text(HEARTBEAT) {}
            },
            steady,
        ],
        vec![http_good],
    );
    assert_eq!(ran.errors(), json!({"a: no price": 2, "b: no price": 1}));
    assert_gap("heartbeats", ran.a[0].came, &ran.a[1], ms(700 + 50));
    assert_gap("a price, then heartbeats", ran.a[1].last_price, &ran.a[2], ms(700 + 100));
    assert_gap("heartbeats without a pause", ran.b[0].came, &ran.b[1], ms(700 + 50));
    // Up to its first price `b` had messages, and reports that say so.
    let before = ran.reports.iter().take_while(|r| r["b"]["prices"] == 0);
    let messages: Vec<u64> = before.map(|r| r["b"]["messages"].as_u64().unwrap()).collect();
    assert!(messages.len() > 5 && messages.iter().sum::<u64>() > 100, "{messages:?}");
    assert!(ran.sum("a", "prices") > 1 && ran.sum("b", "prices") > 0);
    // The wait for a price goes on over the connections without one. The wait for a message does not.
    let (any, price) = (ran.max("a", "longest_silence_ms"), ran.max("a", "longest_price_silence_ms"));
    assert!(price >= 700 + 50 && any < price, "{any} ms without a message, {price} ms without a price");
}

/// One stream floods, and every message takes a millisecond to handle. The runtime counts calls on a socket, and one
/// read brings hundreds of these messages. If the task of `b` did not give way after each message, it would hold the
/// thread for as long as the bytes of its reads last, and `a` would be found silent with its prices waiting in the
/// socket. As it is, the runtime looks at the sockets after 64 polls at most, which are 64 ms here.
#[test]
fn a_flood_on_one_stream_does_not_make_the_other_one_silent() {
    let ran = run_with(
        |m| {
            sleep(ms(1)); // slow work on every message
            m["type"] == "price"
        },
        Limits { silence: ms(500), ..LIMITS },
        ms(2_500),
        vec![steady],
        vec![|s| {
            s.subscribed();
            while s.text(HEARTBEAT) {}
        }],
        vec![http_good],
    );
    assert_eq!(ran.errors(), json!({}));
    // It was a flood: `b` handled a message in every millisecond it had, and more were waiting at the end.
    let (sent, handled) = (ran.b[0].messages, ran.sum("b", "messages"));
    println!("b: {sent} sent, {handled} handled; a: {} prices of {}", ran.sum("a", "prices"), ran.a[0].prices);
    assert!(handled > 500 && sent >= handled + 500, "{sent} sent, {handled} handled");
    assert!(ran.reports.iter().any(|r| r["cpu_ms"].as_u64() > Some(0)), "no CPU time in any report");
    // `a` sends a price every 10 ms, and they were read while the flood went on.
    assert!(ran.sum("a", "prices") > 100, "{} prices", ran.sum("a", "prices"));
}

#[test]
fn garbage_is_an_error_of_the_connection_and_nothing_more() {
    let ran = run(
        LIMITS,
        ms(1_500),
        vec![
            |s| {
                s.subscribed();
                s.prices(1);
                s.send(&[0xff; 64]).unwrap();
            },
            steady,
        ],
        vec![
            |s| {
                request_head(&mut s.conn).unwrap();
                s.send(b"\x00\x01 this is not HTTP\r\n\r\n").unwrap();
            },
            |s| {
                s.subscribed();
                s.text("{ not JSON");
                s.text("");
                s.prices(2);
            },
        ],
        vec![http_good],
    );
    let errors = ran.errors();
    let kinds: Vec<&String> = errors.as_object().unwrap().keys().collect();
    assert_eq!(kinds.len(), 2, "{errors}");
    assert!(kinds[0].starts_with("a: protocol, ") && errors[kinds[0]] == 1, "{errors}");
    assert!(kinds[1].starts_with("b: protocol, httparse error") && errors[kinds[1]] == 1, "{errors}");
    assert_gap("no frame", ran.a[0].last, &ran.a[1], ms(50));
    assert_gap("no HTTP", ran.b[0].last, &ran.b[1], ms(50));
    assert!(ran.sum("a", "prices") > 1);
    // Text that is not JSON is a message, no price and no error.
    assert_eq!((ran.sum("b", "messages"), ran.sum("b", "prices")), (4, 2));
}

#[test]
fn the_wait_doubles_up_to_the_longest_and_starts_small_after_a_good_connection() {
    /// A price and the end: data, but not for long enough to call the connection good.
    fn short(s: &mut Session) {
        s.subscribed();
        s.prices(1);
        s.end();
    }
    let ran = run(
        Limits { first_wait: ms(100), longest_wait: ms(800), good_after: ms(200), ..LIMITS },
        ms(6_000),
        vec![
            short,
            short,
            short,
            short,
            short,
            |s| {
                s.subscribed();
                for _ in 0..50 {
                    s.prices(1);
                    sleep(ms(10));
                }
                s.end();
            },
            short,
            steady,
        ],
        vec![steady],
        vec![http_good],
    );
    let gaps: Vec<Duration> = ran.a.windows(2).map(|w| w[1].came - w[0].last).collect();
    println!("{gaps:?}");
    for (i, (gap, least)) in gaps.iter().zip([100, 200, 400, 800, 800, 100, 200]).enumerate() {
        assert!(*gap >= ms(least), "gap {i} is under {least} ms: {gaps:?}");
    }
    // A wait that went on doubling would be 1600 ms here, and one that did not start small again 800 ms.
    assert!(gaps[4] < ms(1_600), "longer than the longest wait: {gaps:?}");
    assert!(gaps[5] < ms(800), "not the first wait after a good connection: {gaps:?}");
    assert_eq!(ran.errors(), json!({"a: protocol, Connection reset without closing handshake": 7}));
}

#[test]
fn http_failures_are_reported_and_the_next_request_is_made() {
    let ran = run(
        // The sixth request starts after 5 s and has 900 ms.
        Limits { http_every: ms(1_000), ..LIMITS },
        ms(5_900),
        vec![steady],
        vec![steady],
        vec![
            http_good,
            |s| {
                http_answer(s, b"\x00\x01 this is not HTTP\r\n\r\n");
            },
            |s| {
                let mut answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", 2 << 20).into_bytes();
                answer.resize(answer.len() + (2 << 20), b' ');
                http_answer(s, &answer);
            },
            |s| {
                http_answer(s, b"");
                s.end();
            },
            http_good,
            http_good,
        ],
    );
    let seen: Vec<&Value> = ran.reports.iter().map(|r| &r["http"]).filter(|h| !h.is_null()).collect();
    assert_eq!(seen.len(), 6, "{seen:?}");
    for i in [0, 4, 5] {
        assert_eq!((&seen[i]["ok"], &seen[i]["status"], &seen[i]["last"]), (&json!(true), &json!(200), &json!("48215.7")));
    }
    for (i, kind) in [(1, "http, invalid HTTP"), (2, "http, body over 1 MB"), (3, "http, connection closed before")] {
        assert_eq!(seen[i]["ok"], false);
        assert!(seen[i]["error"].as_str().unwrap().starts_with(kind), "{} is not {kind}", seen[i]);
    }
    assert!(seen.iter().all(|h| h["ms"].is_u64()));
    let errors = ran.errors();
    assert_eq!(errors.as_object().unwrap().len(), 3, "{errors}");
    for kind in ["http, invalid HTTP", "http, body over 1 MB", "http, connection closed before"] {
        assert!(errors.as_object().unwrap().iter().any(|(k, n)| k.starts_with(&format!("http: {kind}")) && n == 1), "{errors}");
    }
    assert_eq!(ran.http.len(), 6);
}

#[test]
fn every_message_is_counted_once_and_the_first_line_names_the_limits() {
    /// Some of everything, then nothing: the connection stays open to the end of the run.
    fn last(s: &mut Session) {
        s.subscribed();
        for i in 0..20 {
            s.prices(i % 4);
            s.text(HEARTBEAT);
            sleep(ms(15));
        }
    }
    let ran = run(
        LIMITS,
        ms(2_000),
        vec![
            |s| {
                s.subscribed();
                s.prices(200);
                s.end();
            },
            |s| {
                s.subscribed();
                s.text(HEARTBEAT);
                s.end();
            },
            last,
        ],
        vec![last],
        vec![http_good],
    );
    for (feed, seen) in [("a", &ran.a), ("b", &ran.b)] {
        let sent = |count: fn(&Session) -> u64| seen.iter().map(count).sum::<u64>();
        assert_eq!(ran.sum(feed, "prices"), sent(|s| s.prices), "prices of {feed}");
        assert_eq!(ran.sum(feed, "messages"), sent(|s| s.messages), "messages of {feed}");
        assert_eq!(ran.sum(feed, "bytes"), sent(|s| s.bytes), "bytes of {feed}");
    }
    let limits = json!({
        "connect": 8_000, "silence": 8_000, "price_silence": 8_000, "first_wait": 50, "longest_wait": 400,
        "good_after": 8_000, "http_every": 60_000,
    });
    assert_eq!(ran.first["limits_ms"], limits);
    assert_eq!(ran.first["idle"], "park");
    for report in &ran.reports {
        assert!(report["time"].is_string() && report["running_secs"].is_u64() && report["parks"].is_u64(), "{report}");
        assert!(report["resident_kb"].as_u64() > Some(0), "{report}");
    }
}

#[test]
fn a_websocket_handshake_that_does_not_end_is_given_up() {
    /// More than the kernel holds between a client and a server that does not read.
    const LONG: usize = 512 << 10;
    fn long() -> &'static str {
        static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| "s".repeat(LONG))
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    servers::small_buffers(&listener);
    let b: Vec<Script> = vec![
        // Answers the upgrade and never reads the subscription.
        |s| {
            s.handshake();
            s.last = Instant::now();
            sleep(ms(1_500));
        },
        |s| {
            s.subscribed_with(long());
            s.prices_until_client_goes();
        },
    ];
    // Finishes TLS, takes the upgrade request and never answers it.
    let a: Vec<Script> = vec![|s| assert!(request_head(&mut s.conn).unwrap().is_some()), steady];
    let ran = run_on(
        [server(a), server_on(listener, b), server(vec![http_good])],
        Limits { connect: ms(1_000), ..LIMITS },
        ms(3_500),
        |setup| setup.feeds[1].subscribe = long(),
    );
    assert_eq!(ran.errors(), json!({"a: no connection in time": 1, "b: no connection in time": 1}));
    assert_gap("no answer to the upgrade", ran.start, &ran.a[1], ms(1_000 + 50));
    assert!(ran.b[1].came - ran.start >= ms(1_000 + 50));
    assert!(ran.sum("a", "prices") > 0 && ran.sum("b", "prices") > 0);
}

#[test]
fn an_http_request_without_an_answer_is_given_up_and_the_next_one_is_made() {
    let ran = run(
        Limits { connect: ms(1_000), http_every: ms(1_500), ..LIMITS },
        ms(2_900),
        vec![steady],
        vec![steady],
        vec![|s| assert!(request_head(&mut s.conn).unwrap().is_some()), http_good],
    );
    assert_eq!(ran.errors(), json!({"http: no answer in time": 1}));
    let seen: Vec<&Value> = ran.reports.iter().map(|r| &r["http"]).filter(|h| !h.is_null()).collect();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!((&seen[0]["ok"], &seen[0]["error"]), (&json!(false), &json!("no answer in time")));
    assert!(seen[0]["ms"].as_u64() >= Some(1_000), "{}", seen[0]);
    assert_eq!(seen[1]["ok"], true, "{}", seen[1]);
}

/// The two failures of an ordinary outage. The first three addresses of `a` refuse the connection. The first three
/// lookups for `b` fail: two with an error, one with no address. Both servers are there all the time.
#[test]
fn a_refused_connection_and_a_failed_lookup_are_tried_again() {
    static PORT_OF_A: AtomicU16 = AtomicU16::new(0);
    static PORT_OF_B: AtomicU16 = AtomicU16::new(0);
    static LOOKUPS_OF_A: AtomicU64 = AtomicU64::new(0);
    static LOOKUPS_OF_B: AtomicU64 = AtomicU64::new(0);
    fn lookup(_: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        let at = |last| Ok(vec![SocketAddr::from(([127, 0, 0, last], port))]);
        if port == PORT_OF_A.load(SeqCst) && LOOKUPS_OF_A.fetch_add(1, SeqCst) < 3 {
            // Every server of these tests listens on 127.0.0.1 only, so nothing can take this port here.
            return at(2);
        }
        if port == PORT_OF_B.load(SeqCst) {
            match LOOKUPS_OF_B.fetch_add(1, SeqCst) {
                0 | 1 => return Err(io::ErrorKind::NotFound.into()),
                2 => return Ok(Vec::new()),
                _ => {}
            }
        }
        at(1)
    }
    let ran = run_unreached([server(vec![steady]), server(vec![steady]), server(vec![http_good])], LIMITS, ms(2_500), |setup| {
        PORT_OF_A.store(setup.feeds[0].target.port, SeqCst);
        PORT_OF_B.store(setup.feeds[1].target.port, SeqCst);
        setup.lookup = lookup;
    });
    assert_eq!(ran.errors(), json!({"a: connect ConnectionRefused": 3, "b: host lookup": 3}));
    for (feed, seen) in [("a", &ran.a), ("b", &ran.b)] {
        assert_eq!(ran.sum(feed, "reconnects"), 3, "reconnects of {feed}");
        // The wait grows after these failures as after any other.
        assert_gap(feed, ran.start, &seen[0], ms(50 + 100 + 200));
        assert!(ran.sum(feed, "prices") > 0, "no price of {feed}");
    }
}

/// The program stands still for 2 s, as on a machine that sleeps, and misses the time of four or five requests. It must
/// not make up for them: one request at once, and the next one no sooner than `http_every` after it.
#[test]
fn requests_missed_in_a_stall_are_skipped() {
    const EVERY: Duration = ms(400);
    static HTTP_PORT: AtomicU16 = AtomicU16::new(0);
    static PRICES: AtomicU64 = AtomicU64::new(0);
    static STALL_ENDED: Mutex<Option<Instant>> = Mutex::new(None);
    /// One for each request, because each looks the host up. It finds none, so a request takes no time.
    static REQUESTS: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    fn lookup(_: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        if port == HTTP_PORT.load(SeqCst) {
            REQUESTS.lock().unwrap().push(Instant::now());
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
    }
    let limits = Limits { http_every: EVERY, ..LIMITS };
    let ran = run_on([server(vec![steady]), server(vec![steady]), server(vec![])], limits, ms(4_500), |setup| {
        HTTP_PORT.store(setup.http.port, SeqCst);
        setup.lookup = lookup;
        setup.feeds[0].is_price = |m| {
            if PRICES.fetch_add(1, SeqCst) == 20 {
                sleep(ms(2_000)); // on the runtime's thread, so nothing else runs
                *STALL_ENDED.lock().unwrap() = Some(Instant::now());
            }
            m["type"] == "price"
        };
    });
    let ended = STALL_ENDED.lock().unwrap().expect("a stall");
    let after: Vec<Duration> = REQUESTS.lock().unwrap().iter().filter_map(|at| at.checked_duration_since(ended)).collect();
    println!("after the stall: {after:?}");
    let at_once = after.iter().filter(|d| **d < EVERY).count();
    assert_eq!(at_once, 1, "requests in the first {EVERY:?} after the stall: {after:?}");
    assert!(after.len() >= 3, "the requests did not go on: {after:?}");
    let errors = ran.errors();
    assert_eq!(errors.as_object().unwrap().keys().collect::<Vec<_>>(), ["http: host lookup"], "{errors}");
}

/// The client must refuse both certificates, say so to the server, and try again.
#[test]
fn a_bad_certificate_is_refused_and_nothing_is_read() {
    fn refused(s: &mut Session, bad: Bad) {
        s.last = Instant::now();
        s.conn.is_refused(bad);
    }
    let ran = run(
        LIMITS,
        ms(1_500),
        vec![|s| refused(s, Bad::Issuer), steady],
        vec![|s| refused(s, Bad::Name), steady],
        vec![|s| refused(s, Bad::Issuer)],
    );
    assert_eq!(ran.errors(), json!({"a: tls InvalidData": 1, "b: tls InvalidData": 1, "http: tls InvalidData": 1}));
    for (feed, seen) in [("a", &ran.a), ("b", &ran.b)] {
        assert_gap(feed, seen[0].last, &seen[1], ms(50));
        // Every message came from the second connection.
        assert!(ran.sum(feed, "messages") > 0 && ran.sum(feed, "messages") <= seen[1].messages);
    }
}

#[test]
fn a_message_over_the_limit_ends_the_connection() {
    const LIMIT: usize = 1 << 20;
    let ran = run(
        Limits { silence: ms(1_000), ..LIMITS },
        ms(3_500),
        vec![
            // The start of one frame that is too long. The client does not wait for the rest.
            |s| {
                s.subscribed();
                s.send(&frame_head(true, TEXT, LIMIT + 1)).unwrap();
            },
            // Two frames, each within the limit for one.
            |s| {
                s.subscribed();
                s.send(&frame(false, TEXT, &vec![b' '; LIMIT])).unwrap();
                s.send(&frame(true, 0, b" ")).unwrap();
            },
            steady,
        ],
        vec![|s| {
            s.subscribed();
            assert!(s.text(&" ".repeat(LIMIT)));
            s.prices_until_client_goes();
        }],
        vec![http_good],
    );
    assert_eq!(ran.errors(), json!({"a: websocket, message over 1 MB": 2}));
    assert_gap("one long frame", ran.a[0].last, &ran.a[1], ms(50));
    assert_gap("a long message in two frames", ran.a[1].last, &ran.a[2], ms(100));
    // Only the last connection gave messages, and the message that is just within the limit is one.
    assert_eq!(ran.sum("a", "messages"), ran.sum("a", "prices"));
    assert!(ran.sum("a", "prices") > 0 && ran.sum("b", "prices") > 0);
    assert!(ran.sum("b", "bytes") > LIMIT as u64);
}

/// The library answers every ping, also while the server does not read. When its write buffer is full it raises no
/// error: it goes on reading and keeps the answer to the newest ping only. So the limit of the buffer bounds the
/// memory, and the connection lives on.
#[test]
fn pings_from_a_server_that_does_not_read_fill_the_write_buffer_and_no_more() {
    const PINGS: u32 = 60_000;
    /// Whether the client has read everything up to the first price.
    static PRICE_READ: AtomicBool = AtomicBool::new(false);
    static ANSWERED: AtomicU64 = AtomicU64::new(0);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    servers::small_buffers(&listener);
    let a: Vec<Script> = vec![|s| {
        s.subscribed();
        for i in 0..PINGS {
            let mut payload = [b'p'; 125];
            payload[..4].copy_from_slice(&i.to_be_bytes());
            s.send(&frame(true, PING, &payload)).unwrap();
        }
        s.prices(1);
        let sent = Instant::now();
        while !PRICE_READ.load(SeqCst) {
            assert!(sent.elapsed() < ms(8_000), "the client does not read on");
            sleep(ms(1));
        }
        // From here on the server reads. A price for each answer keeps the client at work.
        let mut next = 0;
        loop {
            let (opcode, payload) = client_frame(&mut s.conn).unwrap();
            assert_eq!((opcode, payload.len()), (PONG, 125));
            let i = u32::from_be_bytes(payload[..4].try_into().unwrap());
            if i == PINGS - 1 {
                break;
            }
            assert_eq!(i, next, "an answer in the middle is missing");
            next += 1;
            s.prices(1);
        }
        ANSWERED.store(next.into(), SeqCst);
        s.prices_until_client_goes();
    }];
    let ran = run_on([server_on(listener, a), server(vec![steady]), server(vec![http_good])], LIMITS, ms(6_000), |setup| {
        setup.feeds[0].is_price = |m| {
            PRICE_READ.store(true, SeqCst);
            m["type"] == "price"
        };
    });
    assert_eq!(ran.errors(), json!({}));
    let answered = ANSWERED.load(SeqCst);
    println!("{answered} answers of {PINGS} before the newest one");
    // An answer has 131 bytes. The buffer was full, and much less than all of them was kept.
    assert!(answered * 131 > (1 << 20) - 131, "{answered}");
    assert!(answered < u64::from(PINGS) / 2, "{answered} answers were kept");
}

/// `a` says nothing for a while and then sends without a pause to the end.
#[test]
fn the_longest_silence_starts_again_with_every_report() {
    let ran = run(
        LIMITS,
        ms(2_500),
        vec![|s| {
            s.subscribed();
            s.prices(1);
            sleep(ms(800));
            s.prices_until_client_goes();
        }],
        vec![steady],
        vec![http_good],
    );
    assert_eq!(ran.errors(), json!({}));
    for field in ["longest_silence_ms", "longest_price_silence_ms"] {
        let all: Vec<u64> = ran.reports.iter().map(|r| r["a"][field].as_u64().unwrap()).collect();
        let long = all.iter().rposition(|n| *n >= 790).expect("the silence is in a report");
        // Any one small value will do, so a stall of the machine does no harm.
        assert!(all[long..].iter().any(|n| *n < 400), "{field}: {all:?}");
    }
}

/// The lookup for `b` ends when the client has handled 50 prices of `a`. On the thread of the runtime it would wait
/// in vain.
#[test]
fn a_slow_host_lookup_holds_up_only_its_own_stream() {
    static PORT_OF_B: AtomicU16 = AtomicU16::new(0);
    static PRICES_OF_A: AtomicU64 = AtomicU64::new(0);
    static IN_TIME: AtomicBool = AtomicBool::new(false);
    fn lookup(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        assert_eq!(host, "localhost");
        if port == PORT_OF_B.load(SeqCst) {
            let start = Instant::now();
            while PRICES_OF_A.load(SeqCst) < 50 && start.elapsed() < ms(5_000) {
                sleep(ms(1));
            }
            IN_TIME.store(PRICES_OF_A.load(SeqCst) >= 50, SeqCst);
        }
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
    }
    let ran = run_on([server(vec![steady]), server(vec![steady]), server(vec![http_good])], LIMITS, ms(4_000), |setup| {
        PORT_OF_B.store(setup.feeds[1].target.port, SeqCst);
        setup.lookup = lookup;
        setup.feeds[0].is_price = |m| {
            PRICES_OF_A.fetch_add(1, SeqCst);
            m["type"] == "price"
        };
    });
    assert!(IN_TIME.load(SeqCst), "the stream of `a` stood still during the lookup for `b`");
    assert_eq!(ran.errors(), json!({}));
    // 50 prices take 500 ms, and the reports went on too.
    let meanwhile = ran.reports.iter().take_while(|r| r["b"]["messages"] == 0).filter(|r| r["a"]["prices"].as_u64() > Some(0));
    assert!(meanwhile.count() >= 3);
    assert!(ran.sum("b", "prices") > 0);
}

/// Prices come every 10 ms, and between them the thread sleeps in the kernel. A runtime that spins never does. When the
/// prices stop, only the reports wake it, and a report counts its own time and not the whole run.
#[test]
fn the_long_run_parks_and_every_report_counts_anew() {
    fn for_a_while(s: &mut Session) {
        s.subscribed();
        for _ in 0..40 {
            s.prices(1);
            sleep(ms(10));
        }
    }
    let ran = run(LIMITS, ms(1_500), vec![for_a_while], vec![for_a_while], vec![http_good]);
    let parks: Vec<u64> = ran.reports.iter().map(|r| r["parks"].as_u64().unwrap()).collect();
    assert!(parks.iter().sum::<u64>() > 20, "{parks:?}");
    let (busiest, last) = (parks.iter().max().unwrap(), parks.last().unwrap());
    assert!(last * 2 < *busiest, "{parks:?}");
}

#[test]
fn arguments_that_make_no_sense_are_an_error_and_no_panic() {
    let args = |all: &[&str]| soak::args(all.iter().map(ToString::to_string));
    let secs = Duration::from_secs;
    assert_eq!(args(&[]), Ok((secs(60), secs(0))));
    assert_eq!(args(&["--run-secs", "5", "--report-secs", "2"]), Ok((secs(2), secs(5))));
    let longest = 100 * 365 * 86_400;
    for name in ["--report-secs", "--run-secs"] {
        for n in [longest + 1, u64::MAX] {
            assert_eq!(args(&[name, &n.to_string()]), Err(format!("{name} must be at most {longest}")));
        }
        let (report, run_for) = args(&[name, &longest.to_string()]).unwrap();
        assert!(Instant::now().checked_add(report).is_some() && Instant::now().checked_add(run_for).is_some());
        for wrong in ["-1", "1.5", "", "18446744073709551616"] {
            assert_eq!(args(&[name, wrong]), Err(format!("{name} needs a whole number")));
        }
        assert_eq!(args(&[name]), Err(format!("{name} needs a whole number")));
    }
    assert!(args(&["--days", "3"]).unwrap_err().starts_with("unknown argument --days"));
}

#[test]
fn the_public_feeds_say_what_a_price_is() {
    let [coinbase, kraken] = Setup::public().feeds;
    for (feed, text, wanted) in [
        (&coinbase, r#"{"type":"ticker","product_id":"BTC-USD","best_bid":"1","best_ask":"2"}"#, true),
        (&coinbase, r#"{"type":"subscriptions","channels":[{"name":"ticker"}]}"#, false),
        (&coinbase, r#"{"type":"error","message":"Failed to subscribe"}"#, false),
        (&kraken, r#"{"channel":"ticker","type":"update","data":[{"symbol":"BTC/USD","bid":1.0,"ask":2.0}]}"#, true),
        (&kraken, r#"{"channel":"ticker","type":"update","data":[]}"#, false),
        (&kraken, r#"{"channel":"heartbeat"}"#, false),
        (&kraken, r#"{"method":"subscribe","success":false,"error":"Currency pair not supported"}"#, false),
        (&kraken, "[1]", false),
    ] {
        assert_eq!((feed.is_price)(&serde_json::from_str(text).unwrap()), wanted, "{}: {text}", feed.name);
    }
}

/// The example's own time limit, around a reading that uses its whole share of calls in every poll: the case of
/// `rt2_deadline.rs`. The servers above cannot make it, because the WebSocket library waits between messages.
#[test]
fn the_time_limit_of_the_soak_ends_a_reading_that_always_has_more() {
    use async_runtime_latency::rt2::{self, Runtime, TcpStream};
    /// 32 shares when it is read a byte at a time: four reads from the runtime's buffer count as one of the 128 calls.
    const N: usize = 32 * 512;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (written, all_there) = tokio::sync::oneshot::channel();
    let peer = std::thread::spawn(move || {
        let mut s = listener.accept().unwrap().0;
        s.write_all(&[7; N]).unwrap();
        written.send(()).unwrap();
        // Holds its end open until the client goes.
        let _ = s.read(&mut [0; 1]);
    });
    let (out, read) = with_timeout(20, move || {
        Runtime::new().block_on(async {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            all_there.await.unwrap();
            rt2::yield_now().await; // the reading starts with a whole share
            let read = std::cell::Cell::new(0);
            // Never has to wait for a byte. The pause after each makes the whole take 32 polls of 25 ms and more.
            let reading = async {
                while read.get() < N {
                    assert_eq!(stream.read(&mut [0u8; 1]).await.unwrap(), 1);
                    read.set(read.get() + 1);
                    sleep(Duration::from_micros(50));
                }
            };
            (soak::timeout(ms(20), reading).await, read.get())
        })
    });
    assert_eq!(out, None, "the reading went on to its end, past the limit");
    // The first poll takes a whole share, so the reading was one that always has more.
    assert!((128..N).contains(&read), "{read} reads");
    peer.join().unwrap();
}

#[test]
fn the_soak_gives_up_on_a_body_without_end() {
    use async_runtime_latency::rt2::Runtime;
    use http_body_util::Full;
    use hyper::body::Bytes;
    let read = |len| Runtime::new().block_on(soak::read_body(Full::new(Bytes::from(vec![b'x'; len]))));
    assert_eq!(read(1 << 20).unwrap().len(), 1 << 20);
    assert_eq!(read((1 << 20) + 1).unwrap_err(), "http, body over 1 MB");
}

#[test]
fn the_soak_writes_utc_dates() {
    for (secs, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
        (1_798_761_600, "2027-01-01T00:00:00Z"),
    ] {
        assert_eq!(soak::rfc3339(secs), text);
    }
}

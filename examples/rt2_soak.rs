//! The long run: two public WebSocket streams and one HTTPS request a minute, for days, on one parked `rt2` thread.
//!
//! A stream that fails is connected again after a wait that grows from 1 s to 60 s. One that is quiet for 30 s, or
//! gives no price for 60 s, has failed. Nothing that a server or the network does ends the program. It prints JSON
//! lines: first what was built, what it talks to and its limits, then a report every minute. No key, no account, no
//! order.
//!
//! ```sh
//! RT2_SOAK_COMMIT=$(git rev-parse HEAD) cargo run --release --features rt2-hyper --example rt2_soak -- \
//!     --report-secs 60 --run-secs 0   # the defaults; 0 is for ever
//! ```
//!
//! A report counts what happened since the one before. `messages` and `bytes` are what the WebSocket library handed
//! over, pings and the venue's heartbeats included; `prices` are the messages among them that are one.
//! `longest_silence_ms` is the longest wait for a message that ended in this time or is still going on, and it includes
//! the time without a connection. `longest_price_silence_ms` is the same for a price. `http.ms` is the whole request,
//! from the host lookup to the last byte. `cpu_ms` is user and system time together. `parks` is how often the runtime
//! went to sleep in the kernel. `reconnects` counts every try to connect again, failed ones included.
//!
//! After a stall longer than the time between two reports, the missed reports are printed one after the other. Missed
//! HTTP requests are skipped: one is made at once, and the next one after the usual time.
//! The lines are written with blocking calls: a reader that stops reading stdout stops the run.
//! A panic in a task ends the run.

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, Config, Idle, Runtime, TcpStream};
use async_tungstenite::client_async_with_config;
use async_tungstenite::tungstenite::protocol::WebSocketConfig;
use async_tungstenite::tungstenite::{Error as WsError, Message};
use futures_rustls::client::TlsStream;
use futures_rustls::pki_types::ServerName;
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use futures_util::future::{select, Either};
use futures_util::StreamExt;
use http_body_util::{BodyExt, Empty, LengthLimitError, Limited};
use hyper::body::{Body, Bytes};
use hyper::header::{HOST, USER_AGENT};
use hyper::Request;
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::io::{self, ErrorKind, Write};
use std::net::{SocketAddr, ToSocketAddrs};
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::oneshot;

/// Everything a run depends on. [`Setup::public`] is what `main` uses; a test puts servers of its own here.
pub struct Setup {
    pub feeds: [Feed; 2],
    pub http: Target,
    pub tls: TlsConnector,
    pub limits: Limits,
    /// Finds the addresses of a host. It may block: it is called on a thread of its own.
    pub lookup: fn(&str, u16) -> io::Result<Vec<SocketAddr>>,
}

pub struct Target {
    pub host: &'static str,
    pub port: u16,
    pub path: &'static str,
}

pub struct Feed {
    pub name: &'static str,
    pub target: Target,
    pub subscribe: &'static str,
    /// Whether a message is a price. Everything else still counts as a message.
    pub is_price: fn(&Value) -> bool,
}

#[derive(Clone, Copy)]
pub struct Limits {
    /// For a connection up to and with the subscription, and for a whole HTTP request.
    pub connect: Duration,
    /// A stream that sends nothing for this long is broken, whatever TCP thinks of it.
    pub silence: Duration,
    /// So is one that sends no price for this long: it may have lost its subscription and still send heartbeats.
    pub price_silence: Duration,
    /// Before the first try to connect again. Each failure after it doubles the wait, up to `longest_wait`.
    pub first_wait: Duration,
    pub longest_wait: Duration,
    /// After a connection that gave prices over this much time, a failure is a new one and the wait starts small again.
    pub good_after: Duration,
    /// From the start of one HTTP request to the start of the next, at least. Requests missed in a stall are skipped.
    pub http_every: Duration,
}

impl Setup {
    /// The public feeds, and limits for a run of days.
    pub fn public() -> Self {
        let coinbase = Feed {
            name: "coinbase",
            target: Target { host: "ws-feed.exchange.coinbase.com", port: 443, path: "/" },
            subscribe: r#"{"type":"subscribe","product_ids":["BTC-USD"],"channels":["ticker"]}"#,
            is_price: |m| m["type"] == "ticker",
        };
        let kraken = Feed {
            name: "kraken",
            target: Target { host: "ws.kraken.com", port: 443, path: "/v2" },
            subscribe: r#"{"method":"subscribe","params":{"channel":"ticker","symbol":["BTC/USD"],"event_trigger":"bbo"}}"#,
            is_price: |m| m["channel"] == "ticker" && m["data"][0].is_object(),
        };
        let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let tls = ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
        Setup {
            feeds: [coinbase, kraken],
            http: Target { host: "api.kraken.com", port: 443, path: "/0/public/Ticker?pair=XBTUSD" },
            tls: TlsConnector::from(Arc::new(tls)),
            limits: Limits {
                connect: Duration::from_secs(15),
                silence: Duration::from_secs(30),
                price_silence: Duration::from_secs(60),
                first_wait: Duration::from_secs(1),
                longest_wait: Duration::from_secs(60),
                good_after: Duration::from_secs(60),
                http_every: Duration::from_secs(60),
            },
            lookup: |host, port| Ok((host, port).to_socket_addrs()?.collect()),
        }
    }
}

impl Target {
    fn url(&self, scheme: &str) -> String {
        let port = if self.port == 443 { String::new() } else { format!(":{}", self.port) };
        format!("{scheme}://{}{port}{}", self.host, self.path)
    }
}

/// What one server can make this program hold: an HTTP body, and for a stream a message, a frame and what waits to be
/// written to it. The WebSocket library's own limits are 64 MiB, 16 MiB and none, and what waits grows by an answer for
/// every ping of a server that does not read. No message of these feeds comes near 1 MiB.
const LONGEST_BODY: usize = 1 << 20;
const LONGEST_MESSAGE: usize = 1 << 20;
const LONGEST_FRAME: usize = 1 << 20;
const LONGEST_WRITE_BUFFER: usize = 1 << 20;

/// What went wrong, in words that are the same each time, so that they can be counted.
type Kind = String;

struct FeedStats {
    messages: u64,
    bytes: u64,
    prices: u64,
    reconnects: u64,
    silence: Silence,
    price_silence: Silence,
}

/// The time since something was last heard, and the longest such time.
struct Silence {
    since: Instant,
    longest: Duration,
}

impl Silence {
    fn heard(&mut self, now: Instant) {
        self.longest = self.longest.max(now - self.since);
        self.since = now;
    }

    /// The longest so far in ms, the one still going on included. The next one asked for starts from nothing.
    fn take(&mut self) -> u64 {
        ms(std::mem::take(&mut self.longest).max(self.since.elapsed()))
    }
}

/// Everything since the last report. All tasks are on one thread, so an `Rc<RefCell<_>>` is enough.
struct Stats {
    feeds: [FeedStats; 2],
    http: Value,
    errors: BTreeMap<String, u64>,
}

impl Stats {
    fn error(&mut self, who: &str, kind: &Kind) {
        *self.errors.entry(format!("{who}: {kind}")).or_default() += 1;
    }

    /// The numbers as JSON, and a fresh start for all of them.
    fn take(&mut self, feeds: &[Feed; 2]) -> Map<String, Value> {
        let mut out = Map::new();
        for (feed, s) in feeds.iter().zip(&mut self.feeds) {
            out.insert(
                feed.name.into(),
                json!({
                    "messages": std::mem::take(&mut s.messages),
                    "bytes": std::mem::take(&mut s.bytes),
                    "prices": std::mem::take(&mut s.prices),
                    "reconnects": std::mem::take(&mut s.reconnects),
                    "longest_silence_ms": s.silence.take(),
                    "longest_price_silence_ms": s.price_silence.take(),
                }),
            );
        }
        out.insert("http".into(), self.http.take());
        out.insert("errors".into(), json!(std::mem::take(&mut self.errors)));
        out
    }
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// `None` when `d` passes first. The sleep is polled first on purpose: after 128 socket calls in one poll a sleep
/// answers `Pending` too, so behind a busy socket it might never be seen to end.
pub async fn timeout<T>(d: Duration, work: impl Future<Output = T>) -> Option<T> {
    match select(pin!(rt2::sleep(d)), pin!(work)).await {
        Either::Left(_) => None,
        Either::Right((out, _)) => Some(out),
    }
}

/// The system's host lookup blocks its thread, so it runs on another one. (`rt2::Resolver`, behind the feature `rt2-dns`,
/// does this and more; this example shows it with ordinary parts.) That thread sends the result through a channel of
/// tokio, which wakes this task and needs no tokio runtime.
async fn lookup(to: &Target, setup: &Setup) -> io::Result<SocketAddr> {
    let (done, found) = oneshot::channel();
    let (host, port, find) = (to.host, to.port, setup.lookup);
    let work = move || done.send(find(host, port));
    std::thread::Builder::new().spawn(work)?;
    let found = found.await.map_err(|_| io::Error::other("the lookup thread ended with no result"))??;
    // The next try may get another address. IPv4 works from more places.
    found.iter().find(|a| a.is_ipv4()).or(found.first()).copied().ok_or_else(|| ErrorKind::NotFound.into())
}

async fn connect_tls(to: &Target, setup: &Setup) -> Result<TlsStream<TcpStream>, Kind> {
    let addr = lookup(to, setup).await.map_err(|_| "host lookup")?;
    let tcp = TcpStream::connect(addr).await.map_err(|e| format!("connect {:?}", e.kind()))?;
    tcp.set_nodelay(true).map_err(|e| format!("connect {:?}", e.kind()))?;
    let name = ServerName::try_from(to.host).map_err(|_| "host name")?;
    setup.tls.connect(name, tcp).await.map_err(|e| format!("tls {:?}", e.kind()))
}

fn ws_kind(e: WsError) -> Kind {
    match e {
        WsError::Io(e) => format!("io {:?}", e.kind()),
        WsError::Protocol(e) => format!("protocol, {e}"),
        WsError::Capacity(_) => "websocket, message over 1 MB".into(),
        WsError::Http(r) => format!("status {}", r.status().as_u16()),
        _ => "websocket, other".into(),
    }
}

/// One connection, until it fails. `good` is set once it has given prices for long enough.
async fn read_feed(i: usize, setup: &Setup, stats: &RefCell<Stats>, good: &mut bool) -> Result<(), Kind> {
    let (feed, limits) = (&setup.feeds[i], &setup.limits);
    let config = WebSocketConfig::default()
        .max_message_size(Some(LONGEST_MESSAGE))
        .max_frame_size(Some(LONGEST_FRAME))
        .max_write_buffer_size(LONGEST_WRITE_BUFFER);
    let connect = async {
        let stream = connect_tls(&feed.target, setup).await?;
        let url = feed.target.url("wss");
        let (mut ws, _response) = client_async_with_config(url, stream, Some(config)).await.map_err(ws_kind)?;
        ws.send(Message::text(feed.subscribe)).await.map_err(ws_kind)?;
        Ok::<_, Kind>(ws)
    };
    let mut ws = timeout(limits.connect, connect).await.ok_or("no connection in time")??;
    let mut first_price = None;
    let mut last_price = Instant::now(); // or the subscription, before there is one
    loop {
        // Whichever limit comes first. Messages that are no price do not move the second one.
        let for_price = limits.price_silence.saturating_sub(last_price.elapsed());
        let (limit, kind) = if for_price < limits.silence { (for_price, "no price") } else { (limits.silence, "silent") };
        let message = timeout(limit, ws.next()).await.ok_or(kind)?.ok_or("closed by the server")?.map_err(ws_kind)?;
        let now = Instant::now();
        {
            let s = &mut stats.borrow_mut().feeds[i];
            s.messages += 1;
            s.bytes += message.len() as u64;
            s.silence.heard(now);
            if matches!(&message, Message::Text(t) if serde_json::from_str(t).is_ok_and(|m| (feed.is_price)(&m))) {
                s.prices += 1;
                s.price_silence.heard(now);
                last_price = now;
                *good |= now - *first_price.get_or_insert(now) >= limits.good_after;
            }
        }
        // The runtime counts calls on a socket, and one read can bring thousands of small messages that the library
        // hands over without another call. Without this a flood on one stream holds the thread for as long as those
        // messages last, and the other stream is found silent with its messages waiting in the socket.
        rt2::yield_now().await;
    }
}

/// Keeps one stream going for ever.
async fn keep_feed(i: usize, setup: Rc<Setup>, stats: Rc<RefCell<Stats>>) {
    let limits = &setup.limits;
    let mut wait = limits.first_wait;
    loop {
        let mut good = false;
        if let Err(kind) = read_feed(i, &setup, &stats, &mut good).await {
            stats.borrow_mut().error(setup.feeds[i].name, &kind);
        }
        if good {
            wait = limits.first_wait;
        }
        rt2::sleep(wait).await;
        wait = (wait * 2).min(limits.longest_wait);
        stats.borrow_mut().feeds[i].reconnects += 1;
    }
}

/// The whole body, if it is not too long: a server that never stops sending must not fill the memory.
pub async fn read_body<B>(body: B) -> Result<Bytes, Kind>
where
    B: Body,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    match Limited::new(body, LONGEST_BODY).collect().await {
        Ok(body) => Ok(body.to_bytes()),
        Err(e) if e.is::<LengthLimitError>() => Err("http, body over 1 MB".into()),
        Err(e) => Err(format!("http, {e}")),
    }
}

/// One request on a connection of its own. Returns the status and the last price.
async fn http_price(setup: &Setup) -> Result<(u16, String), Kind> {
    let http = |e: hyper::Error| format!("http, {e}");
    let (target, limit) = (&setup.http, setup.limits.connect);
    let stream = connect_tls(target, setup).await?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await.map_err(http)?;
    // The connection does the reading and writing. An error in it also reaches the request. It ends with `sender`.
    drop(rt2::spawn(async move {
        let _ = timeout(limit, connection).await;
    }));
    let request = Request::get(target.path).header(HOST, target.host).header(USER_AGENT, "rt2-example").body(Empty::<Bytes>::new());
    let response = sender.send_request(request.map_err(|_| "request")?).await.map_err(http)?;
    let status = response.status().as_u16();
    let body = read_body(response.into_body()).await?;
    let answer: Value = serde_json::from_slice(&body).map_err(|_| format!("status {status}, not JSON"))?;
    let ticker = answer["result"].as_object().and_then(|r| r.values().next());
    let last = ticker.and_then(|t| t["c"][0].as_str()).ok_or_else(|| format!("status {status}, no price"))?;
    Ok((status, last.to_string()))
}

async fn keep_asking(setup: Rc<Setup>, stats: Rc<RefCell<Stats>>) {
    loop {
        let start = Instant::now();
        let result = timeout(setup.limits.connect, http_price(&setup)).await.unwrap_or_else(|| Err("no answer in time".into()));
        let took = ms(start.elapsed());
        let http = match result {
            Ok((status, last)) => json!({"ok": true, "status": status, "last": last, "ms": took}),
            Err(kind) => {
                stats.borrow_mut().error("http", &kind);
                json!({"ok": false, "error": kind, "ms": took})
            }
        };
        stats.borrow_mut().http = http;
        // Counted from this request and not from when it was due: after a stall of hours, for example on a laptop that
        // slept, the missed requests must not all go to a public server at once.
        rt2::sleep_until(start + setup.limits.http_every).await;
    }
}

/// `2026-01-31T23:59:59Z`. The days are turned into a date the way of H. Hinnant's `civil_from_days`.
pub fn rfc3339(unix_secs: u64) -> String {
    let (days, secs) = (unix_secs / 86_400, unix_secs % 86_400);
    let z = days + 719_468; // since 0000-03-01
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; // 0 is March
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = era * 400 + yoe + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", secs / 3_600, secs / 60 % 60, secs % 60)
}

/// Resident memory in KB, as the kernel says it: `VmRSS:     5660 kB`.
fn resident_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.trim().strip_suffix(" kB")?.parse().ok()
}

/// Runs for `run_for`, or for ever if it is zero, and writes the lines to `out`. An error means that it could not start.
pub fn run(setup: Setup, report_every: Duration, run_for: Duration, out: &mut impl Write) -> Result<(), String> {
    if report_every.is_zero() {
        return Err("--report-secs must be more than 0".into());
    }
    let setup = Rc::new(setup);
    let config = Config { idle: Idle::Park, ..Config::default() };
    let idle = match config.idle {
        Idle::Park => "park",
        Idle::NeverPark => "never park",
        Idle::Prewake => "prewake",
    };
    let rt = Runtime::try_with_config(config)?;

    let start = Instant::now();
    let silence = || Silence { since: start, longest: Duration::ZERO };
    let feed = || FeedStats { messages: 0, bytes: 0, prices: 0, reconnects: 0, silence: silence(), price_silence: silence() };
    let stats = Rc::new(RefCell::new(Stats { feeds: [feed(), feed()], http: Value::Null, errors: BTreeMap::new() }));
    let limits = &setup.limits;
    let first = json!({
        "commit": option_env!("RT2_SOAK_COMMIT").unwrap_or("unknown"),
        "idle": idle,
        "streams": setup.feeds.each_ref().map(|f| f.target.url("wss")),
        "http": setup.http.url("https"),
        "report_secs": report_every.as_secs(),
        "limits_ms": {
            "connect": ms(limits.connect),
            "silence": ms(limits.silence),
            "price_silence": ms(limits.price_silence),
            "first_wait": ms(limits.first_wait),
            "longest_wait": ms(limits.longest_wait),
            "good_after": ms(limits.good_after),
            "http_every": ms(limits.http_every),
        },
    });
    writeln!(out, "{first}").and_then(|()| out.flush()).map_err(|e| format!("cannot write: {e}"))?;

    rt.block_on(async {
        for i in 0..setup.feeds.len() {
            drop(rt2::spawn(keep_feed(i, setup.clone(), stats.clone())));
        }
        drop(rt2::spawn(keep_asking(setup.clone(), stats.clone())));

        let end = (!run_for.is_zero()).then(|| start + run_for);
        let mut next = start;
        let mut cpu_before = async_runtime_latency::proc_cpu_us();
        let mut parks_before = rt.parks();
        loop {
            next += report_every;
            let at = end.map_or(next, |end| next.min(end));
            rt2::sleep_until(at).await;
            let cpu = async_runtime_latency::proc_cpu_us();
            let mut line = Map::new();
            line.insert("time".into(), rfc3339(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())).into());
            line.insert("running_secs".into(), start.elapsed().as_secs().into());
            line.append(&mut stats.borrow_mut().take(&setup.feeds));
            line.insert("resident_kb".into(), json!(resident_kb()));
            line.insert("cpu_ms".into(), async_runtime_latency::cpu_ms_between(cpu_before, cpu).into());
            cpu_before = cpu;
            let parks = rt.parks();
            line.insert("parks".into(), (parks - parks_before).into());
            parks_before = parks;
            // A full disk behind stdout must not end the run: the next line that gets through says that one is missing.
            if let Err(e) = writeln!(out, "{}", Value::Object(line)).and_then(|()| out.flush()) {
                stats.borrow_mut().error("output", &format!("{:?}", e.kind()));
            }
            if end == Some(at) {
                return;
            }
        }
    });
    Ok(())
}

/// A hundred years. A time near the end of `u64` cannot be added to the clock.
const LONGEST_SECS: u64 = 100 * 365 * 86_400;

/// The time between two reports and that of the whole run.
pub fn args(mut args: impl Iterator<Item = String>) -> Result<(Duration, Duration), String> {
    let (mut report, mut run_for) = (60, 0);
    while let Some(name) = args.next() {
        let to = match name.as_str() {
            "--report-secs" => &mut report,
            "--run-secs" => &mut run_for,
            _ => return Err(format!("unknown argument {name}; known: --report-secs N, --run-secs N")),
        };
        *to = args.next().and_then(|v| v.parse().ok()).ok_or_else(|| format!("{name} needs a whole number"))?;
        if *to > LONGEST_SECS {
            return Err(format!("{name} must be at most {LONGEST_SECS}"));
        }
    }
    Ok((Duration::from_secs(report), Duration::from_secs(run_for)))
}

fn main() {
    let ran = args(std::env::args().skip(1)).and_then(|(report, run_for)| run(Setup::public(), report, run_for, &mut io::stdout().lock()));
    if let Err(e) = ran {
        eprintln!("rt2_soak: {e}");
        std::process::exit(2);
    }
}

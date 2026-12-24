//! The long run: two public WebSocket streams and one HTTPS request a minute, for days, on one parked `rt2` thread.
//!
//! A stream that fails is connected again after a wait that grows from 1 s to 60 s. Nothing that a server or the
//! network does ends the program. It prints JSON lines: first what was built and what it talks to, then a report
//! every minute. No key, no account, no order.
//!
//! ```sh
//! RT2_SOAK_COMMIT=$(git rev-parse HEAD) cargo run --release --features rt2-hyper --example rt2_soak -- \
//!     --report-secs 60 --run-secs 0   # the defaults; 0 is for ever
//! ```
//!
//! A report counts what happened since the one before. `messages` and `bytes` are what the WebSocket library handed
//! over, pings and the venue's heartbeats included. `longest_silence_ms` is the longest wait for a message that ended
//! in this time or is still going on, and it includes the time without a connection. `http.ms` is the whole request,
//! from the host lookup to the last byte. `cpu_ms` is user and system time together.

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, Config, Idle, Runtime, TcpStream};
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

struct Feed {
    name: &'static str,
    host: &'static str,
    path: &'static str,
    subscribe: &'static str,
}

const FEEDS: [Feed; 2] = [
    Feed {
        name: "coinbase",
        host: "ws-feed.exchange.coinbase.com",
        path: "/",
        subscribe: r#"{"type":"subscribe","product_ids":["BTC-USD"],"channels":["ticker"]}"#,
    },
    Feed {
        name: "kraken",
        host: "ws.kraken.com",
        path: "/v2",
        subscribe: r#"{"method":"subscribe","params":{"channel":"ticker","symbol":["BTC/USD"],"event_trigger":"bbo"}}"#,
    },
];
const HTTP_HOST: &str = "api.kraken.com";
const HTTP_PATH: &str = "/0/public/Ticker?pair=XBTUSD";
const HTTP_EVERY: Duration = Duration::from_secs(60);
const LONGEST_BODY: usize = 1 << 20;

const CONNECT_LIMIT: Duration = Duration::from_secs(15);
/// A stream that sends nothing for this long is broken, whatever TCP thinks of it.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// After this much time with data, a failure is a new one and the wait starts small again.
const GOOD_AFTER: Duration = Duration::from_secs(60);

/// What went wrong, in words that are the same each time, so that they can be counted.
type Kind = String;

struct FeedStats {
    messages: u64,
    bytes: u64,
    reconnects: u64,
    longest_silence: Duration,
    last_message: Instant,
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
    fn take(&mut self) -> Map<String, Value> {
        let mut out = Map::new();
        for (feed, s) in FEEDS.iter().zip(&mut self.feeds) {
            let silence = s.longest_silence.max(s.last_message.elapsed());
            out.insert(
                feed.name.into(),
                json!({"messages": s.messages, "bytes": s.bytes, "reconnects": s.reconnects, "longest_silence_ms": ms(silence)}),
            );
            *s = FeedStats { messages: 0, bytes: 0, reconnects: 0, longest_silence: Duration::ZERO, last_message: s.last_message };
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
async fn timeout<T>(d: Duration, work: impl Future<Output = T>) -> Option<T> {
    match select(pin!(rt2::sleep(d)), pin!(work)).await {
        Either::Left(_) => None,
        Either::Right((out, _)) => Some(out),
    }
}

/// The system's host lookup blocks its thread and `rt2` has none of its own, so it runs on another thread. That one
/// sends the result through a channel of tokio, which wakes this task and needs no tokio runtime.
async fn lookup(host: &'static str, port: u16) -> io::Result<SocketAddr> {
    let (done, found) = oneshot::channel();
    let work = move || done.send((host, port).to_socket_addrs().map(|all| all.collect::<Vec<_>>()));
    std::thread::Builder::new().spawn(work)?;
    let found = found.await.map_err(|_| io::Error::other("the lookup thread ended with no result"))??;
    // The next try may get another address. IPv4 works from more places.
    found.iter().find(|a| a.is_ipv4()).or(found.first()).copied().ok_or_else(|| ErrorKind::NotFound.into())
}

async fn connect_tls(host: &'static str, tls: &TlsConnector) -> Result<TlsStream<TcpStream>, Kind> {
    let addr = lookup(host, 443).await.map_err(|_| "host lookup")?;
    let tcp = TcpStream::connect(addr).await.map_err(|e| format!("connect {:?}", e.kind()))?;
    tcp.set_nodelay(true).map_err(|e| format!("connect {:?}", e.kind()))?;
    let name = ServerName::try_from(host).map_err(|_| "host name")?;
    tls.connect(name, tcp).await.map_err(|e| format!("tls {:?}", e.kind()))
}

fn ws_kind(e: WsError) -> Kind {
    match e {
        WsError::Io(e) => format!("io {:?}", e.kind()),
        WsError::Protocol(e) => format!("protocol, {e}"),
        WsError::Http(r) => format!("status {}", r.status().as_u16()),
        _ => "websocket, other".into(),
    }
}

/// One connection, until it fails. `first_message` is set when data starts to come.
async fn read_feed(i: usize, tls: &TlsConnector, stats: &RefCell<Stats>, first_message: &mut Option<Instant>) -> Result<(), Kind> {
    let feed = &FEEDS[i];
    let connect = async {
        let stream = connect_tls(feed.host, tls).await?;
        let (mut ws, _response) =
            async_tungstenite::client_async(format!("wss://{}{}", feed.host, feed.path), stream).await.map_err(ws_kind)?;
        ws.send(Message::text(feed.subscribe)).await.map_err(ws_kind)?;
        Ok::<_, Kind>(ws)
    };
    let mut ws = timeout(CONNECT_LIMIT, connect).await.ok_or("no connection in time")??;
    loop {
        let message = timeout(SILENCE_LIMIT, ws.next()).await.ok_or("silent")?.ok_or("closed by the server")?.map_err(ws_kind)?;
        let now = Instant::now();
        first_message.get_or_insert(now);
        let s = &mut stats.borrow_mut().feeds[i];
        s.messages += 1;
        s.bytes += message.len() as u64;
        s.longest_silence = s.longest_silence.max(now - s.last_message);
        s.last_message = now;
    }
}

/// Keeps one stream going for ever.
async fn keep_feed(i: usize, tls: TlsConnector, stats: Rc<RefCell<Stats>>) {
    let mut wait = FIRST_WAIT;
    loop {
        let mut first_message = None;
        if let Err(kind) = read_feed(i, &tls, &stats, &mut first_message).await {
            stats.borrow_mut().error(FEEDS[i].name, &kind);
        }
        if first_message.is_some_and(|t| t.elapsed() >= GOOD_AFTER) {
            wait = FIRST_WAIT;
        }
        rt2::sleep(wait).await;
        wait = (wait * 2).min(LONGEST_WAIT);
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
async fn http_price(tls: &TlsConnector) -> Result<(u16, String), Kind> {
    let http = |e: hyper::Error| format!("http, {e}");
    let stream = connect_tls(HTTP_HOST, tls).await?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await.map_err(http)?;
    // The connection does the reading and writing. An error in it also reaches the request. It ends with `sender`.
    drop(rt2::spawn(async move {
        let _ = timeout(CONNECT_LIMIT, connection).await;
    }));
    let request = Request::get(HTTP_PATH).header(HOST, HTTP_HOST).header(USER_AGENT, "rt2-example").body(Empty::<Bytes>::new());
    let response = sender.send_request(request.map_err(|_| "request")?).await.map_err(http)?;
    let status = response.status().as_u16();
    let body = read_body(response.into_body()).await?;
    let answer: Value = serde_json::from_slice(&body).map_err(|_| format!("status {status}, not JSON"))?;
    let ticker = answer["result"].as_object().and_then(|r| r.values().next());
    let last = ticker.and_then(|t| t["c"][0].as_str()).ok_or_else(|| format!("status {status}, no price"))?;
    Ok((status, last.to_string()))
}

async fn keep_asking(tls: TlsConnector, stats: Rc<RefCell<Stats>>) {
    let mut next = Instant::now();
    loop {
        let start = Instant::now();
        let result = timeout(CONNECT_LIMIT, http_price(&tls)).await.unwrap_or_else(|| Err("no answer in time".into()));
        let took = ms(start.elapsed());
        let http = match result {
            Ok((status, last)) => json!({"ok": true, "status": status, "last": last, "ms": took}),
            Err(kind) => {
                stats.borrow_mut().error("http", &kind);
                json!({"ok": false, "error": kind, "ms": took})
            }
        };
        stats.borrow_mut().http = http;
        next += HTTP_EVERY;
        rt2::sleep_until(next).await;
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
pub fn run(report_every: Duration, run_for: Duration, out: &mut impl Write) -> Result<(), String> {
    if report_every.is_zero() {
        return Err("--report-secs must be more than 0".into());
    }
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = TlsConnector::from(Arc::new(ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()));
    let rt = Runtime::try_with_config(Config { idle: Idle::Park, ..Config::default() })?;

    let start = Instant::now();
    let feed = || FeedStats { messages: 0, bytes: 0, reconnects: 0, longest_silence: Duration::ZERO, last_message: start };
    let stats = Rc::new(RefCell::new(Stats { feeds: [feed(), feed()], http: Value::Null, errors: BTreeMap::new() }));
    let first = json!({
        "commit": option_env!("RT2_SOAK_COMMIT").unwrap_or("unknown"),
        "idle": "park",
        "streams": FEEDS.each_ref().map(|f| format!("wss://{}{}", f.host, f.path)),
        "http": format!("https://{HTTP_HOST}{HTTP_PATH}"),
        "report_secs": report_every.as_secs(),
    });
    writeln!(out, "{first}").and_then(|()| out.flush()).map_err(|e| format!("cannot write: {e}"))?;

    rt.block_on(async {
        for i in 0..FEEDS.len() {
            drop(rt2::spawn(keep_feed(i, tls.clone(), stats.clone())));
        }
        drop(rt2::spawn(keep_asking(tls, stats.clone())));

        let end = (!run_for.is_zero()).then(|| start + run_for);
        let mut next = start;
        let mut cpu_before = async_runtime_latency::proc_cpu_us();
        loop {
            next += report_every;
            let at = end.map_or(next, |end| next.min(end));
            rt2::sleep_until(at).await;
            let cpu = async_runtime_latency::proc_cpu_us();
            let mut line = Map::new();
            line.insert("time".into(), rfc3339(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())).into());
            line.insert("running_secs".into(), start.elapsed().as_secs().into());
            line.append(&mut stats.borrow_mut().take());
            line.insert("resident_kb".into(), json!(resident_kb()));
            line.insert("cpu_ms".into(), async_runtime_latency::cpu_ms_between(cpu_before, cpu).into());
            cpu_before = cpu;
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

fn args() -> Result<(Duration, Duration), String> {
    let (mut report, mut run_for) = (60, 0);
    let mut args = std::env::args().skip(1);
    while let Some(name) = args.next() {
        let to = match name.as_str() {
            "--report-secs" => &mut report,
            "--run-secs" => &mut run_for,
            _ => return Err(format!("unknown argument {name}; known: --report-secs N, --run-secs N")),
        };
        *to = args.next().and_then(|v| v.parse().ok()).ok_or_else(|| format!("{name} needs a whole number"))?;
    }
    Ok((Duration::from_secs(report), Duration::from_secs(run_for)))
}

fn main() {
    let ran = args().and_then(|(report, run_for)| run(report, run_for, &mut io::stdout().lock()));
    if let Err(e) = ran {
        eprintln!("rt2_soak: {e}");
        std::process::exit(2);
    }
}

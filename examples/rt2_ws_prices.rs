//! Best bid and ask from the public ticker streams of two exchanges at once, on one thread.
//!
//! `async-tungstenite` and `futures-rustls` run unchanged on `rt2` sockets. No key, no account, no order.
//!
//! ```sh
//! cargo run --release --features rt2-io --example rt2_ws_prices -- 20   # seconds
//! ```

use async_runtime_latency::rt2::{self, Config, Idle, Runtime, TcpStream};
use async_tungstenite::tungstenite::protocol::WebSocketConfig;
use async_tungstenite::tungstenite::{Error as WsError, Message};
use async_tungstenite::{client_async_with_config, WebSocketStream};
use futures_rustls::pki_types::ServerName;
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use futures_util::future::{select, Either};
use futures_util::io::{AsyncRead, AsyncWrite};
use futures_util::StreamExt;
use serde_json::Value;
use std::future::Future;
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, ToSocketAddrs};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

pub type BoxError = Box<dyn std::error::Error>;

/// All that differs from one exchange to the other.
struct Venue {
    name: &'static str,
    host: &'static str,
    path: &'static str,
    subscribe: &'static str,
    /// Bid and ask, if the message is a price.
    quote: fn(&Value) -> Option<(f64, f64)>,
}

const VENUES: [Venue; 2] = [
    // https://docs.cdp.coinbase.com/exchange/websocket-feed/channels: prices are strings.
    Venue {
        name: "coinbase",
        host: "ws-feed.exchange.coinbase.com",
        path: "/",
        subscribe: r#"{"type":"subscribe","product_ids":["BTC-USD"],"channels":["ticker"]}"#,
        quote: |m| {
            let price = |field| m[field].as_str()?.parse().ok();
            (m["type"] == "ticker").then_some(())?;
            Some((price("best_bid")?, price("best_ask")?))
        },
    },
    // https://docs.kraken.com/api/docs/websocket-v2/ticker: prices are numbers. "bbo" sends every change of the best
    // bid or ask, not only trades.
    Venue {
        name: "kraken",
        host: "ws.kraken.com",
        path: "/v2",
        subscribe: r#"{"method":"subscribe","params":{"channel":"ticker","symbol":["BTC/USD"],"event_trigger":"bbo"}}"#,
        quote: |m| {
            (m["channel"] == "ticker").then_some(())?;
            let t = &m["data"][0];
            Some((t["bid"].as_f64()?, t["ask"].as_f64()?))
        },
    },
];

/// What one server can make this program hold. The library's own limits are 64 MiB for a message and 16 MiB for a
/// frame, and it has none for what waits to be written, which grows by an answer for every ping of a server that does
/// not read. No message of these feeds comes near 1 MiB.
const LONGEST_MESSAGE: usize = 1 << 20;
const LONGEST_FRAME: usize = 1 << 20;
const LONGEST_WRITE_BUFFER: usize = 1 << 20;

#[derive(Debug)]
pub struct Quote {
    pub venue: &'static str,
    pub bid: f64,
    pub ask: f64,
}

/// `None` when `d` passes first. The sleep is polled first on purpose: after 128 socket calls in one poll a sleep
/// answers `Pending` too, so behind a busy socket it might never be seen to end.
async fn timeout<T>(d: Duration, work: impl Future<Output = T>) -> Option<T> {
    match select(pin!(rt2::sleep(d)), pin!(work)).await {
        Either::Left(_) => None,
        Either::Right((out, _)) => Some(out),
    }
}

/// The system's host lookup blocks its thread, so it runs on another one. (`rt2::Resolver`, behind the feature `rt2-dns`,
/// does this and more; this example shows it with ordinary parts.) That thread sends the result through a channel of
/// tokio, which wakes this task and needs no tokio runtime.
async fn lookup(host: &'static str, port: u16) -> io::Result<SocketAddr> {
    let (done, found) = oneshot::channel();
    let work = move || done.send((host, port).to_socket_addrs().map(|all| all.collect::<Vec<_>>()));
    std::thread::spawn(work);
    let found = found.await.map_err(|_| io::Error::other("the lookup thread ended with no result"))??;
    // There is no second try with the next address here, and IPv4 works from more places.
    found.iter().find(|a| a.is_ipv4()).or(found.first()).copied().ok_or_else(|| ErrorKind::NotFound.into())
}

/// The WebSocket handshake on a stream that is connected.
pub async fn open<S: AsyncRead + AsyncWrite + Unpin>(url: String, stream: S) -> Result<WebSocketStream<S>, WsError> {
    let config = WebSocketConfig::default()
        .max_message_size(Some(LONGEST_MESSAGE))
        .max_frame_size(Some(LONGEST_FRAME))
        .max_write_buffer_size(LONGEST_WRITE_BUFFER);
    Ok(client_async_with_config(url, stream, Some(config)).await?.0)
}

/// Connects, subscribes, and sends every price to `out` until something fails.
async fn prices(venue: &Venue, tls: TlsConnector, out: &mpsc::UnboundedSender<Result<Quote, String>>) -> Result<(), BoxError> {
    let connect = async {
        let tcp = TcpStream::connect(lookup(venue.host, 443).await?).await?;
        tcp.set_nodelay(true)?;
        let stream = tls.connect(ServerName::try_from(venue.host)?, tcp).await?;
        let mut ws = open(format!("wss://{}{}", venue.host, venue.path), stream).await?;
        // A write waits for as long as the server does not read, so it is inside the time limit too.
        ws.send(Message::text(venue.subscribe)).await?;
        Ok::<_, BoxError>(ws)
    };
    let mut ws = timeout(Duration::from_secs(10), connect).await.ok_or("no connection after 10 s")??;
    loop {
        // The library answers pings by itself while the stream is read.
        let message = timeout(Duration::from_secs(30), ws.next()).await.ok_or("nothing for 30 s")?.ok_or("closed by the server")??;
        if let Message::Text(text) = message {
            if let Some((bid, ask)) = (venue.quote)(&serde_json::from_str(&text)?) {
                if out.send(Ok(Quote { venue: venue.name, bid, ask })).is_err() {
                    return Ok(());
                }
            }
        }
    }
}

/// Gives every price to `show` for `run_for`. The first stream that fails ends the run.
pub fn run(run_for: Duration, mut show: impl FnMut(Quote)) -> Result<(), BoxError> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = TlsConnector::from(Arc::new(ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()));
    // `Park` sleeps when there is nothing to do. The default spins on a core of its own.
    let rt = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(async {
        // A channel of tokio works here, without a tokio runtime.
        let (out, mut quotes) = mpsc::unbounded_channel();
        for venue in &VENUES {
            let (tls, out) = (tls.clone(), out.clone());
            // Dropping the handle lets the task run on.
            drop(rt2::spawn(async move {
                if let Err(e) = prices(venue, tls, &out).await {
                    let _ = out.send(Err(format!("{}: {e}", venue.name)));
                }
            }));
        }
        drop(out);
        let show_all = async {
            while let Some(quote) = quotes.recv().await {
                show(quote?);
            }
            Ok(())
        };
        timeout(run_for, show_all).await.unwrap_or(Ok(()))
    })
}

fn main() -> Result<(), BoxError> {
    let secs = std::env::args().nth(1).map_or(Ok(20), |s| s.parse())?;
    run(Duration::from_secs(secs), |q| println!("{:<9} bid {:>10.2}  ask {:>10.2}", q.venue, q.bid, q.ask))
}

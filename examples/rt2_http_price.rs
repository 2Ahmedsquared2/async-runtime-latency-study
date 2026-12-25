//! One public price over HTTPS.
//!
//! `hyper` and `futures-rustls` run unchanged on an `rt2` socket; `HyperIo` is the only glue. No key, no account.
//!
//! ```sh
//! cargo run --release --features rt2-hyper --example rt2_http_price
//! ```

use async_runtime_latency::rt2::{self, hyper_io::HyperIo, Config, Idle, Runtime, TcpStream};
use futures_rustls::pki_types::ServerName;
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use futures_util::future::{select, Either};
use http_body_util::{BodyExt, Empty, Limited};
use hyper::body::{Body, Bytes};
use hyper::header::{HOST, USER_AGENT};
use hyper::Request;
use serde_json::Value;
use std::future::Future;
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, ToSocketAddrs};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

pub type BoxError = Box<dyn std::error::Error>;

const HOSTNAME: &str = "api.kraken.com";
/// https://docs.kraken.com/api/docs/rest-api/get-ticker-information
const PATH: &str = "/0/public/Ticker?pair=XBTUSD";

const LONGEST_BODY: usize = 1 << 20;

#[derive(Debug)]
pub struct Price {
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

/// The whole body, if it is not too long: a server that never stops sending must not fill the memory.
pub async fn read_body<B>(body: B) -> Result<Bytes, BoxError>
where
    B: Body,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    Ok(Limited::new(body, LONGEST_BODY).collect().await.map_err(|e| e as BoxError)?.to_bytes())
}

async fn get_price(tls: TlsConnector) -> Result<Price, BoxError> {
    let tcp = TcpStream::connect(lookup(HOSTNAME, 443).await?).await?;
    tcp.set_nodelay(true)?;
    let stream = tls.connect(ServerName::try_from(HOSTNAME)?, tcp).await?;

    let (mut sender, connection) = hyper::client::conn::http1::handshake(HyperIo::new(stream)).await?;
    // The connection is a future that does the reading and writing, so it needs a task of its own. An error in it
    // also reaches the request.
    drop(rt2::spawn(async move {
        let _ = connection.await;
    }));

    let request = Request::get(PATH).header(HOST, HOSTNAME).header(USER_AGENT, "rt2-example").body(Empty::<Bytes>::new())?;
    let response = sender.send_request(request).await?;
    if !response.status().is_success() {
        return Err(format!("status {}", response.status()).into());
    }
    let body = read_body(response.into_body()).await?;
    let answer: Value = serde_json::from_slice(&body)?;
    // {"error":[],"result":{"XXBTZUSD":{"a":["<ask>",..],"b":["<bid>",..],..}}}: the pair has another name in here.
    let ticker = answer["result"].as_object().and_then(|r| r.values().next()).ok_or_else(|| format!("no price in {answer}"))?;
    let price = |side: &str| ticker[side][0].as_str().and_then(|p| p.parse().ok()).ok_or_else(|| format!("no price in {answer}"));
    Ok(Price { bid: price("b")?, ask: price("a")? })
}

/// The price, or an error after `limit` at the latest.
pub fn run(limit: Duration) -> Result<Price, BoxError> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = TlsConnector::from(Arc::new(ClientConfig::builder().with_root_certificates(roots).with_no_client_auth()));
    // `Park` sleeps when there is nothing to do. The default spins on a core of its own.
    let rt = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(timeout(limit, get_price(tls))).ok_or("no answer in time")?
}

fn main() -> Result<(), BoxError> {
    let price = run(Duration::from_secs(20))?;
    println!("kraken BTC/USD  bid {:.2}  ask {:.2}", price.bid, price.ask);
    Ok(())
}

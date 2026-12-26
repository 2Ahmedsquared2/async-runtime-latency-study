//! The connection: made, watched, and made again after every failure, until a stop.

use super::book::{Book, Trade};
use super::kraken::{Gap, Kraken, LONGEST_MESSAGE};
use async_runtime_latency::rt2::{
    select, sleep, sleep_until, timeout, yield_now, Backoff, Either, Resolver, Shutdown, TcpStream, Wait,
};
use async_tungstenite::tungstenite::protocol::WebSocketConfig;
use async_tungstenite::tungstenite::Message;
use async_tungstenite::{client_async_with_config, WebSocketStream};
use futures_rustls::client::TlsStream;
use futures_rustls::pki_types::ServerName;
use futures_rustls::TlsConnector;
use futures_util::{AsyncWriteExt, StreamExt};
use std::time::{Duration, Instant};

pub struct Setup {
    pub target: Target,
    pub tls: TlsConnector,
    pub resolver: Resolver,
    pub limits: Limits,
}

pub struct Target {
    pub host: String,
    pub port: u16,
    pub path: String,
}

/// Everything a server can make this program wait for or hold.
#[derive(Clone, Copy)]
pub struct Limits {
    /// The host lookup, TCP, TLS, the WebSocket handshake and the subscriptions, all together.
    pub connect: Duration,
    /// One address of the host.
    pub per_address: Duration,
    /// Every later send, and the goodbye.
    pub send: Duration,
    /// With no message at all. Kraken sends a heartbeat about once a second.
    pub silence: Duration,
    /// With no message for one book. The book of a quiet market may stand still for a while.
    pub book_silence: Duration,
    /// The wait after the first failure. It doubles up to `longest_wait`.
    pub first_wait: Duration,
    pub longest_wait: Duration,
    /// More wrong checksums than this within `gap_window`: a new connection. Books that only stand still do not count.
    pub max_gaps: usize,
    pub gap_window: Duration,
    pub longest_message: usize,
    pub longest_frame: usize,
    /// What waits to be written while the server does not read. More than zero.
    pub write_buffer: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            connect: Duration::from_secs(10),
            per_address: Duration::from_secs(3),
            send: Duration::from_secs(5),
            silence: Duration::from_secs(10),
            book_silence: Duration::from_secs(60),
            first_wait: Duration::from_millis(500),
            // Kraken allows about 150 connections in ten minutes. Waits are at least half as long as their step.
            longest_wait: Duration::from_secs(30),
            max_gaps: 5,
            gap_window: Duration::from_secs(60),
            longest_message: LONGEST_MESSAGE,
            longest_frame: LONGEST_MESSAGE,
            write_buffer: 1 << 20,
        }
    }
}

pub enum Event<'a> {
    Connected,
    /// Why there is no connection. All books are empty, and the next try follows after a wait.
    Disconnected(&'a str),
    /// One book is empty until its new snapshot comes.
    Gap(&'a Gap),
    /// Kraken does not send the book of this symbol. It stays empty until the next connection asks again. The
    /// other books go on.
    Refused {
        symbol: usize,
        why: &'a str,
    },
    /// Kraken does not send the trades of this symbol. Its book goes on.
    TradesRefused {
        symbol: usize,
        why: &'a str,
    },
    Book {
        symbol: usize,
        book: &'a Book,
    },
    Trade(&'a Trade),
}

type Ws = WebSocketStream<TlsStream<TcpStream>>;

/// Follows the books and trades of `kraken` until `stop`, and tells `on` what happens.
pub async fn run(setup: &Setup, kraken: &mut Kraken, stop: &Shutdown, mut on: impl FnMut(Event<'_>)) {
    let limits = &setup.limits;
    let mut backoff = Backoff::new(limits.first_wait, limits.longest_wait);
    let mut stopped = stop.wait();
    loop {
        let why = match select(&mut stopped, timeout(limits.connect, open(setup, kraken))).await {
            Either::Left(()) => return,
            Either::Right(Err(_)) => format!("no connection within {:?}", limits.connect),
            Either::Right(Ok(Err(e))) => e.to_string(),
            Either::Right(Ok(Ok(mut ws))) => {
                let start = Instant::now();
                // This also starts the clocks of the books.
                kraken.lose_all();
                on(Event::Connected);
                let end = follow(&mut ws, kraken, limits, &mut stopped, &mut on).await;
                kraken.lose_all();
                let Err(why) = end else { return close(&mut ws, limits).await };
                // A server that takes connections only to drop them must not bring the short waits back.
                if start.elapsed() > limits.longest_wait {
                    backoff.reset();
                }
                why
            }
        };
        on(Event::Disconnected(&why));
        if let Either::Left(()) = select(&mut stopped, sleep(backoff.next_wait())).await {
            return;
        }
    }
}

/// Connects and subscribes.
async fn open(setup: &Setup, kraken: &Kraken) -> Result<Ws, Box<dyn std::error::Error>> {
    let (Target { host, port, path }, limits) = (&setup.target, &setup.limits);
    let tcp = setup.resolver.connect(host, *port, limits.per_address, limits.connect).await?;
    tcp.set_nodelay(true)?;
    let tls = setup.tls.connect(ServerName::try_from(host.clone())?, tcp).await?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(limits.longest_message))
        .max_frame_size(Some(limits.longest_frame))
        // Nothing is held back to be written later, so the buffer fills only behind a server that does not read.
        .write_buffer_size(0)
        .max_write_buffer_size(limits.write_buffer);
    let (mut ws, _) = client_async_with_config(format!("wss://{host}:{port}{path}"), tls, Some(config)).await?;
    for text in kraken.subscribe() {
        ws.send(Message::text(text)).await?;
    }
    Ok(ws)
}

/// Reads until a stop, which is `Ok`, or until the connection has to start over, which is `Err` with the reason.
async fn follow(
    ws: &mut Ws,
    kraken: &mut Kraken,
    limits: &Limits,
    stopped: &mut Wait,
    on: &mut impl FnMut(Event<'_>),
) -> Result<(), String> {
    let mut last = Instant::now();
    // When a checksum was wrong, for the last `gap_window`.
    let mut gaps = Vec::new();
    // One timer for all limits. A message only moves a limit further away, so the timer is set anew when it fires and
    // not for every message.
    let mut timer = sleep_until(next_limit(kraken, limits, last));
    loop {
        // The stop and the timer come first: under a flood there is always a message.
        let new_gaps = match select(&mut *stopped, select(&mut timer, ws.next())).await {
            Either::Left(()) => return Ok(()),
            Either::Right(Either::Left(())) => {
                let found = late(kraken, limits, last)?;
                timer = sleep_until(next_limit(kraken, limits, last));
                found
            }
            Either::Right(Either::Right(message)) => {
                last = Instant::now();
                match message {
                    None => return Err("closed by the server".into()),
                    Some(Err(e)) => return Err(e.to_string()),
                    Some(Ok(Message::Text(text))) => {
                        let wrong = kraken.read(&text, on).map_err(|e| e.to_string())?;
                        if let Some(gap) = wrong.last() {
                            gaps.extend(wrong.iter().map(|_| last));
                            gaps.retain(|at| last - *at <= limits.gap_window);
                            if gaps.len() > limits.max_gaps {
                                let (n, window) = (gaps.len(), limits.gap_window);
                                return Err(format!("{n} gaps within {window:?}, the last: {}", gap.why));
                            }
                        }
                        wrong
                    }
                    // The library answers a ping by itself. After a close frame it says `None`.
                    Some(Ok(_)) => Vec::new(),
                }
            }
        };
        if !new_gaps.is_empty() {
            new_gaps.iter().for_each(|gap| on(Event::Gap(gap)));
            // While this sends, nothing is read. So it is one send with one limit, however many books there are.
            let send = async {
                for text in kraken.resubscribe(&new_gaps) {
                    ws.send(Message::text(text)).await?;
                }
                Ok::<_, async_tungstenite::tungstenite::Error>(())
            };
            match select(&mut *stopped, timeout(limits.send, send)).await {
                Either::Left(()) => return Ok(()),
                Either::Right(Err(_)) => return Err(format!("the server did not read for {:?}", limits.send)),
                Either::Right(Ok(sent)) => sent.map_err(|e| e.to_string())?,
            }
        }
        // Other tasks get their turn, and the next round starts with all of its socket calls.
        yield_now().await;
    }
}

/// When the first limit passes if nothing more comes.
fn next_limit(kraken: &Kraken, limits: &Limits, last: Instant) -> Instant {
    let followed = (0..kraken.symbols().len()).filter(|i| !kraken.refused(*i));
    let books = followed.map(|i| kraken.book(i).changed() + limits.book_silence);
    books.fold(last + limits.silence, Instant::min)
}

/// The books that stood still for too long, now empty. `Err` if the whole connection has to go.
fn late(kraken: &mut Kraken, limits: &Limits, last: Instant) -> Result<Vec<Gap>, String> {
    let now = Instant::now();
    if now >= last + limits.silence {
        return Err(format!("nothing came for {:?}", limits.silence));
    }
    let mut gaps = Vec::new();
    for symbol in 0..kraken.symbols().len() {
        if kraken.refused(symbol) || now < kraken.book(symbol).changed() + limits.book_silence {
            continue;
        }
        if !kraken.book(symbol).in_sync() {
            return Err(format!("no snapshot of {} for {:?}", kraken.symbols()[symbol], limits.book_silence));
        }
        kraken.lose_sync(symbol);
        gaps.push(Gap { symbol, why: format!("no change for {:?}", limits.book_silence) });
    }
    Ok(gaps)
}

/// Says goodbye in order: the close frame, the server's answer, the end of TLS and of the connection. Whatever goes
/// wrong here, the connection ends when it is dropped.
async fn close(ws: &mut Ws, limits: &Limits) {
    let goodbye = async {
        if ws.close(None).await.is_ok() {
            while let Some(Ok(_)) = ws.next().await {}
            let _ = ws.get_mut().close().await;
        }
    };
    let _ = timeout(limits.send, goodbye).await;
}

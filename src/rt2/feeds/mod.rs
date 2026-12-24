//! Public market data of several exchanges in one form: order books and trades.
//!
//! An [`Adapter`] knows one exchange: where to connect, what to subscribe to, and how its messages change a [`Book`].
//! [`run`] does the rest the same way for all of them: connecting again, noticing silence, and getting a new snapshot
//! after a gap. Each `run` is one task, so several exchanges share one core.
//!
//! Market data only. Nothing here can log in or place an order.

mod binance_us;
mod book;
mod coinbase;
mod hyperliquid;
mod kraken;

pub use binance_us::BinanceUs;
pub use book::{Book, Level, Num, Side, Trade, DECIMALS};
pub use coinbase::Coinbase;
pub use hyperliquid::Hyperliquid;
pub use kraken::Kraken;

use super::http::{self, Limits};
use super::tls::TlsConfig;
use super::ws::{self, Message, Reconnector, WebSocket};
use super::{select, sleep, spawn, Backoff, Either, JoinHandle, Shutdown};
use std::collections::VecDeque;
use std::future::pending;
use std::time::{Duration, Instant};

/// Why a message could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedError {
    /// Not what the exchange documents. A change may be lost, so the connection starts over.
    Malformed(String),
    /// Messages are missing before this one, or the book no longer adds up. `None`: every symbol of the connection.
    Gap { symbol: Option<usize>, why: String },
    /// The exchange refused a request.
    Rejected(String),
}

impl std::fmt::Display for FeedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FeedError::Malformed(s) => write!(f, "malformed message: {s}"),
            FeedError::Gap { why, .. } => write!(f, "gap: {why}"),
            FeedError::Rejected(s) => write!(f, "rejected: {s}"),
        }
    }
}

impl std::error::Error for FeedError {}

/// A message of an exchange's own: how much of it, cut to what fits in a log line.
fn malformed(what: &str, message: &str) -> FeedError {
    FeedError::Malformed(format!("{what}: {:?}", message.chars().take(200).collect::<String>()))
}

fn num(s: &str) -> Result<Num, FeedError> {
    Num::parse(s).ok_or_else(|| malformed("not a number that fits", s))
}

/// Where an adapter puts what it read.
#[derive(Debug, Default)]
pub struct Output {
    /// One per symbol, in the order of [`Adapter::symbols`].
    pub books: Vec<Book>,
    /// Symbols whose book changed in this message.
    pub changed: Vec<usize>,
    pub trades: Vec<Trade>,
}

impl Output {
    pub fn new(symbols: usize) -> Self {
        Output { books: vec![Book::default(); symbols], changed: Vec::new(), trades: Vec::new() }
    }

    fn mark(&mut self, symbol: usize) {
        self.books[symbol].touch();
        if !self.changed.contains(&symbol) {
            self.changed.push(symbol);
        }
    }

    fn lose_sync(&mut self, symbol: Option<usize>) {
        match symbol {
            Some(i) => self.books[i].lose_sync(),
            None => self.books.iter_mut().for_each(Book::lose_sync),
        }
    }
}

/// One exchange's side of a feed.
///
/// The rule for books: a change is applied only to a book that is in sync, and only a snapshot brings one into sync.
pub trait Adapter {
    fn name(&self) -> &'static str;
    /// The exchange's own names of the symbols.
    fn symbols(&self) -> &[String];
    fn url(&self) -> String;
    /// Largest message to accept.
    fn max_message(&self) -> usize {
        4 << 20
    }
    /// A connection was opened: forget the last one and return what to send.
    fn opened(&mut self) -> Vec<String>;
    /// Read one text message. After an error, what came before it in the message may be in `out`.
    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError>;
    /// Ask for a new snapshot of one symbol, or of all, on the open connection.
    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String>;
    /// A snapshot that has to be fetched over HTTPS: the symbol and the URL. Asked after every message.
    fn wants_snapshot(&self) -> Option<(usize, String)> {
        None
    }
    /// The body of the snapshot that `wants_snapshot` asked for.
    fn snapshot(&mut self, _symbol: usize, _body: &str, _out: &mut Output) -> Result<(), FeedError> {
        Ok(())
    }
    /// A message that keeps the connection open, if the exchange wants one of its own and not a WebSocket ping.
    fn keepalive(&self) -> Option<&'static str> {
        None
    }
}

impl<A: Adapter + ?Sized> Adapter for Box<A> {
    fn name(&self) -> &'static str {
        (**self).name()
    }
    fn symbols(&self) -> &[String] {
        (**self).symbols()
    }
    fn url(&self) -> String {
        (**self).url()
    }
    fn max_message(&self) -> usize {
        (**self).max_message()
    }
    fn opened(&mut self) -> Vec<String> {
        (**self).opened()
    }
    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError> {
        (**self).read(text, out)
    }
    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String> {
        (**self).resubscribe(symbol)
    }
    fn wants_snapshot(&self) -> Option<(usize, String)> {
        (**self).wants_snapshot()
    }
    fn snapshot(&mut self, symbol: usize, body: &str, out: &mut Output) -> Result<(), FeedError> {
        (**self).snapshot(symbol, body, out)
    }
    fn keepalive(&self) -> Option<&'static str> {
        (**self).keepalive()
    }
}

/// Time limits of a feed.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// No message at all for this long: the connection is dead. Every exchange here sends something more often, if only
    /// a heartbeat or the answer to our ping.
    pub silence: Duration,
    /// No change of a symbol's book for this long, whatever else arrives: its subscription is dead. Longer than the
    /// quietest symbol's pause.
    pub book_silence: Duration,
    /// Between two pings of ours.
    pub ping: Duration,
    /// First and longest wait between two tries to connect, or to fetch a snapshot.
    pub retry: (Duration, Duration),
    /// More gaps than this within a minute: start over with a new connection.
    pub max_gaps: usize,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            silence: Duration::from_secs(15),
            book_silence: Duration::from_secs(60),
            ping: Duration::from_secs(5),
            retry: (Duration::from_millis(500), Duration::from_secs(30)),
            max_gaps: 5,
        }
    }
}

/// What a feed reports, in order.
#[derive(Debug)]
pub enum Event<'a> {
    Connected,
    /// The connection ended or could not be opened. Every book is out of sync. The next try follows by itself.
    Disconnected(String),
    /// The books of `symbol`, or all, are out of sync until their next `Book`. Trades may be missing.
    Gap { symbol: Option<usize>, why: String },
    /// A book changed and is in sync.
    Book { symbol: usize, book: &'a Book },
    Trade(&'a Trade),
}

/// Follow one exchange until `stop` is given. `on` hears of everything.
pub async fn run(mut adapter: impl Adapter, tls: &TlsConfig, timing: Timing, stop: &Shutdown, mut on: impl FnMut(Event<'_>)) {
    let config = ws::Config { max_message: adapter.max_message(), ..ws::Config::default() };
    let backoff = || Backoff::new(timing.retry.0, timing.retry.1);
    let mut reconnector = Reconnector::new(&adapter.url(), tls.clone(), config, backoff());
    let mut stopped = stop.wait();
    let mut out = Output::new(adapter.symbols().len());
    loop {
        let ws = match select(&mut stopped, reconnector.connect()).await {
            Either::Left(()) => return,
            Either::Right(Ok(ws)) => ws,
            Either::Right(Err(e)) => {
                on(Event::Disconnected(e.to_string()));
                continue;
            }
        };
        on(Event::Connected);
        // What the last connection left is old: no change may be applied to it.
        out.lose_sync(None);
        let mut session = Session { adapter: &mut adapter, out: &mut out, on: &mut on, tls, timing, ws, fetch: None, retry: backoff(), gaps: VecDeque::new() };
        let end = match select(&mut stopped, session.run()).await {
            Either::Right(why) => why,
            Either::Left(()) => {
                // The close frame is a courtesy; the exchange need not answer in time.
                let _ = session.ws.close(1000, Duration::from_secs(1)).await;
                return;
            }
        };
        drop(session);
        on(Event::Disconnected(end));
    }
}

type Fetched = std::io::Result<http::Response>;

/// One connection.
struct Session<'a, A, F> {
    adapter: &'a mut A,
    out: &'a mut Output,
    on: &'a mut F,
    tls: &'a TlsConfig,
    timing: Timing,
    ws: WebSocket,
    /// The snapshot that is being fetched, and for which symbol.
    fetch: Option<(usize, JoinHandle<Fetched>)>,
    retry: Backoff,
    /// Times of the gaps in the last minute.
    gaps: VecDeque<Instant>,
}

enum Input {
    Tick,
    Fetched(Fetched),
    /// A message was read, with this result.
    Read(Result<(), FeedError>),
    /// A pong, for one: a sign of life and nothing else.
    Alive,
    End(String),
}

impl<A: Adapter, F: FnMut(Event<'_>)> Session<'_, A, F> {
    /// Returns why the connection has to end.
    async fn run(&mut self) -> String {
        let hello = self.adapter.opened();
        if let Err(e) = self.send(hello) {
            return e;
        }
        let shortest = self.timing.silence.min(self.timing.book_silence).min(self.timing.ping);
        let step = (shortest / 4).max(Duration::from_millis(1));
        let mut tick = sleep(step);
        let (mut heard, mut pinged) = (Instant::now(), Instant::now());
        loop {
            self.start_fetch(Duration::ZERO);
            let input = self.input(&mut tick).await;
            let result = match input {
                Input::Tick => {
                    let now = Instant::now();
                    tick = sleep(step);
                    if now - heard > self.timing.silence {
                        return format!("stale: nothing for {:?}", now - heard);
                    }
                    if now - pinged >= self.timing.ping {
                        pinged = now;
                        let sent = match self.adapter.keepalive() {
                            Some(s) => self.ws.queue_text(s),
                            None => self.ws.queue_ping(b""),
                        };
                        if let Err(e) = sent {
                            return e.to_string();
                        }
                    }
                    self.check_books(now)
                }
                Input::Alive => {
                    heard = Instant::now();
                    continue;
                }
                Input::Read(r) => {
                    heard = Instant::now();
                    r
                }
                Input::Fetched(r) => self.fetched(r),
                Input::End(why) => return why,
            };
            self.report();
            match result {
                Ok(()) => {}
                Err(FeedError::Gap { symbol, why }) => {
                    if let Err(e) = self.gap(symbol, why) {
                        return e;
                    }
                }
                Err(e) => return e.to_string(),
            }
        }
    }

    /// Wait for the next thing to happen. A text is read here, where it still lies in the read buffer.
    async fn input(&mut self, tick: &mut super::Sleep) -> Input {
        let fetch = &mut self.fetch;
        let fetched = async {
            match fetch {
                Some((_, h)) => h.await,
                None => pending().await,
            }
        };
        let timers = select(fetched, tick);
        // The socket second: under a flood of messages the clock is still looked at.
        match select(timers, self.ws.next()).await {
            Either::Left(Either::Left(r)) => Input::Fetched(r),
            Either::Left(Either::Right(())) => Input::Tick,
            Either::Right(Ok(Message::Text(t))) => Input::Read(self.adapter.read(t, self.out)),
            Either::Right(Ok(Message::Close(why))) => Input::End(format!("closed by the exchange: {why:?}")),
            Either::Right(Ok(_)) => Input::Alive,
            Either::Right(Err(e)) => Input::End(e.to_string()),
        }
    }

    fn send(&mut self, messages: Vec<String>) -> Result<(), String> {
        messages.iter().try_for_each(|m| self.ws.queue_text(m)).map_err(|e| e.to_string())
    }

    /// Tell the user what the last message changed.
    fn report(&mut self) {
        for t in self.out.trades.drain(..) {
            (self.on)(Event::Trade(&t));
        }
        for symbol in self.out.changed.drain(..) {
            let book = &self.out.books[symbol];
            if book.in_sync() {
                (self.on)(Event::Book { symbol, book });
            }
        }
    }

    fn gap(&mut self, symbol: Option<usize>, why: String) -> Result<(), String> {
        self.out.lose_sync(symbol);
        let now = Instant::now();
        self.gaps.push_back(now);
        while self.gaps.front().is_some_and(|t| now - *t > Duration::from_secs(60)) {
            self.gaps.pop_front();
        }
        if self.gaps.len() > self.timing.max_gaps {
            return Err(format!("{} gaps within a minute, the last: {why}", self.gaps.len()));
        }
        (self.on)(Event::Gap { symbol, why });
        let again = self.adapter.resubscribe(symbol);
        self.send(again)
    }

    /// Find a book that has been silent for too long.
    fn check_books(&self, now: Instant) -> Result<(), FeedError> {
        for (i, b) in self.out.books.iter().enumerate() {
            let silent = now.saturating_duration_since(b.changed());
            if silent > self.timing.book_silence {
                let name = &self.adapter.symbols()[i];
                if !b.in_sync() {
                    return Err(FeedError::Rejected(format!("no snapshot of {name} within {silent:?}")));
                }
                return Err(FeedError::Gap { symbol: Some(i), why: format!("stale: no change of {name} for {silent:?}") });
            }
        }
        Ok(())
    }

    fn start_fetch(&mut self, wait: Duration) {
        if self.fetch.is_some() {
            return;
        }
        let Some((symbol, url)) = self.adapter.wants_snapshot() else { return };
        let tls = self.tls.clone();
        let task = spawn(async move {
            sleep(wait).await;
            http::get(&url, &tls, Limits::default()).await
        });
        self.fetch = Some((symbol, task));
    }

    fn fetched(&mut self, r: Fetched) -> Result<(), FeedError> {
        let (symbol, _) = self.fetch.take().expect("only a running fetch ends");
        let (why, wait) = match r {
            Ok(r) if r.head.status == 200 => match std::str::from_utf8(&r.body) {
                Ok(body) => match self.adapter.snapshot(symbol, body, self.out) {
                    Ok(()) if self.out.books[symbol].in_sync() => {
                        self.retry.reset();
                        return Ok(());
                    }
                    // Older than the stream: the next one will do.
                    Ok(()) => ("the snapshot is too old".to_owned(), Duration::ZERO),
                    Err(e) => return Err(e),
                },
                Err(_) => return Err(FeedError::Malformed("a snapshot that is not UTF-8".into())),
            },
            Ok(r) => (format!("status {}", r.head.status), r.head.retry_after().unwrap_or_default()),
            Err(e) => (e.to_string(), Duration::ZERO),
        };
        if self.retry.tries() >= 5 {
            return Err(FeedError::Rejected(format!("no snapshot of {}: {why}", self.adapter.symbols()[symbol])));
        }
        let wait = self.retry.next_wait().max(wait);
        self.start_fetch(wait);
        Ok(())
    }
}

/// `2026-12-23T22:47:02.664837Z` as ns since 1970. UTC only, up to nine decimals.
fn utc_ns(s: &str) -> Result<u64, FeedError> {
    let bad = || malformed("not a UTC time", s);
    let b = s.as_bytes();
    let frame = b.len() >= 20 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[13] == b':' && b[16] == b':' && b.ends_with(b"Z");
    if !frame {
        return Err(bad());
    }
    let n = |r: std::ops::Range<usize>| {
        b[r].iter().try_fold(0u64, |n, d| d.is_ascii_digit().then(|| n * 10 + u64::from(d - b'0'))).ok_or_else(bad)
    };
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (h, min, sec) = (n(11..13)?, n(14..16)?, n(17..19)?);
    // The ns since 1970 fit into a u64 until 2554.
    if !(1970..2554).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || sec > 60 {
        return Err(bad());
    }
    let ns = match b.len() {
        20 => 0,
        // `.` and one to nine digits.
        len if len > 21 && len <= 30 && b[19] == b'.' => n(20..len - 1)? * 10u64.pow(u32::try_from(30 - len).expect("at most 8")),
        _ => return Err(bad()),
    };
    // Days since 1970, counting years from March so that the leap day is the last (Howard Hinnant's method).
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    Ok((days * 86_400 + h * 3600 + min * 60 + sec) * 1_000_000_000 + ns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(utc_ns("1970-01-01T00:00:00Z"), Ok(0));
        assert_eq!(utc_ns("2000-02-29T12:00:00.5Z"), Ok(951_825_600_500_000_000));
        assert_eq!(utc_ns("2026-12-23T22:47:02.664837Z"), Ok(1_798_066_022_664_837_000));
        assert_eq!(utc_ns("2026-12-23T22:47:03.265442821Z"), Ok(1_798_066_023_265_442_821));
        for bad in ["", "2026-12-23", "2026-12-23T22:47:02", "2026-12-23T22:47:02.Z", "2026-13-23T22:47:02Z", "2026-12-23T22:47:02+01:00", "2026-12-23T2x:47:02Z", "2026-12-23T22:47:02.1234567890Z", "2555-01-01T00:00:00Z", "9999-12-31T23:59:59Z", "1969-12-31T23:59:59Z", "ä026-12-23T22:47:02Z"] {
            assert!(utc_ns(bad).is_err(), "{bad}");
        }
    }
}

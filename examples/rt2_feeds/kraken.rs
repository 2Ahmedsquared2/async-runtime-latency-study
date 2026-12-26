//! Kraken spot, WebSocket v2: a snapshot of a fixed depth, then changes. No sequence numbers: each message carries a
//! CRC-32 of the best ten levels, which shows a lost or wrong change.
//!
//! <https://docs.kraken.com/api/docs/websocket-v2/book>, <https://docs.kraken.com/api/docs/guides/spot-ws-book-v2>

use super::book::{Book, Num, Side, Trade};
use super::feed::Event;
use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::fmt::{self, Write as _};

/// Levels per side to subscribe to: one of 10, 25, 100, 500, 1000.
const DEPTH: usize = 25;
/// Levels per side that the checksum covers.
const CHECKED: usize = 10;
/// Bytes of a message. A snapshot of 25 levels has about 2,000.
pub const LONGEST_MESSAGE: usize = 1 << 20;
/// The `req_id` of the subscription to the trades, the only one that has any. A refusal names no channel.
const TRADES: u64 = 1;
/// Characters of a bad message that go into an error.
const SHOWN: usize = 200;

/// After an error the connection has to start over.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not a message of this protocol, or a value in it that makes no sense.
    Malformed(String),
    /// Kraken refused a subscription, and the others cannot simply go on.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(why) => write!(f, "malformed message: {why}"),
            Error::Refused(why) => write!(f, "subscription refused: {why:?}"),
        }
    }
}

/// A book lost its sync and needs a new snapshot.
#[derive(Debug, PartialEq, Eq)]
pub struct Gap {
    /// Index into the feed's symbols.
    pub symbol: usize,
    pub why: String,
}

/// What came for the book of a symbol on this connection.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    None,
    Snapshot,
    Refused,
}

/// The books of some symbols, and the messages that keep them up to date. It does no input or output.
pub struct Kraken {
    symbols: Vec<String>,
    books: Vec<Book>,
    answers: Vec<Answer>,
    /// The trades of this symbol were refused on this connection.
    no_trades: Vec<bool>,
    /// Decimals of price and quantity on the wire, per symbol. Numbers come with all their decimals, trailing zeros
    /// included, and the checksum needs them.
    decimals: Vec<(u32, u32)>,
}

impl Kraken {
    /// `symbols` as in `BTC/USD`, each once.
    pub fn new(symbols: &[&str]) -> Self {
        Kraken {
            symbols: symbols.iter().map(ToString::to_string).collect(),
            books: symbols.iter().map(|_| Book::default()).collect(),
            answers: vec![Answer::None; symbols.len()],
            no_trades: vec![false; symbols.len()],
            decimals: vec![(0, 0); symbols.len()],
        }
    }

    pub fn symbols(&self) -> &[String] {
        &self.symbols
    }

    pub fn book(&self, symbol: usize) -> &Book {
        &self.books[symbol]
    }

    /// Kraken refused the book of this symbol on this connection, so none will come.
    pub fn refused(&self, symbol: usize) -> bool {
        self.answers[symbol] == Answer::Refused
    }

    /// Empties one book. Its changes are ignored until the next snapshot.
    pub fn lose_sync(&mut self, symbol: usize) {
        self.books[symbol].lose_sync();
    }

    /// Empties every book and forgets every refusal, as a connection must when it starts and when it ends.
    pub fn lose_all(&mut self) {
        self.books.iter_mut().for_each(Book::lose_sync);
        self.answers.fill(Answer::None);
        self.no_trades.fill(false);
    }

    /// What to send first on a new connection.
    pub fn subscribe(&self) -> [String; 2] {
        let trades = json!({"channel": "trade", "symbol": self.symbols, "snapshot": false});
        let trades = json!({"method": "subscribe", "params": trades, "req_id": TRADES});
        [request("subscribe", &self.symbols), trades.to_string()]
    }

    /// What to send for new snapshots of the books with a gap. Each is named once, though it may have several gaps.
    pub fn resubscribe(&self, gaps: &[Gap]) -> [String; 2] {
        let lost = (0..self.symbols.len()).filter(|i| gaps.iter().any(|g| g.symbol == *i));
        let lost: Vec<&str> = lost.map(|i| self.symbols[i].as_str()).collect();
        ["unsubscribe", "subscribe"].map(|method| request(method, &lost))
    }

    /// Reads one message and reports each book it changed and each trade in it. Gives the books that need a new
    /// snapshot. After an error every book is empty, because the message may have been applied in part.
    pub fn read(&mut self, text: &str, on: &mut impl FnMut(Event<'_>)) -> Result<Vec<Gap>, Error> {
        let gaps = self.apply(text, on);
        if gaps.is_err() {
            self.lose_all();
        }
        gaps
    }

    fn apply(&mut self, text: &str, on: &mut impl FnMut(Event<'_>)) -> Result<Vec<Gap>, Error> {
        if text.len() > LONGEST_MESSAGE {
            return Err(malformed("too long", text));
        }
        let bad = |e: serde_json::Error| malformed(&e.to_string(), text);
        let m: Envelope = serde_json::from_str(text).map_err(bad)?;
        // An `unsubscribe` may fail without harm: the `subscribe` after it brings the snapshot.
        if m.method == "subscribe" && m.success == Some(false) {
            let (name, why) = (m.symbol.unwrap_or_default(), short(&m.error.unwrap_or_default()));
            if m.req_id == Some(TRADES) {
                self.refuse_trades(&name, why, on)?;
            } else {
                self.refuse(&name, why, on)?;
            }
            return Ok(Vec::new());
        }
        let mut gaps = Vec::new();
        if m.channel != "book" && m.channel != "trade" {
            return Ok(gaps);
        }
        let data = m.data.ok_or_else(|| malformed("no data", text))?.get();
        let snapshot = match &*m.kind {
            "snapshot" => true,
            "update" => false,
            _ => return Err(malformed("unknown type", text)),
        };
        if m.channel == "book" {
            for d in serde_json::from_str::<Vec<BookData>>(data).map_err(bad)? {
                gaps.extend(self.change(snapshot, &d, on)?);
            }
        } else if !snapshot {
            for t in serde_json::from_str::<Vec<TradeData>>(data).map_err(bad)? {
                if let Some(symbol) = self.find(&t.symbol) {
                    on(Event::Trade(&t.trade(symbol)?));
                }
            }
        }
        Ok(gaps)
    }

    /// Reports a symbol whose trades are refused, once and only if its book is not refused too. The book goes on.
    fn refuse_trades(&mut self, name: &str, why: String, on: &mut impl FnMut(Event<'_>)) -> Result<(), Error> {
        let Some(symbol) = self.find(name) else { return Err(Error::Refused(why)) };
        if !self.refused(symbol) && !self.no_trades[symbol] {
            on(Event::TradesRefused { symbol, why: &why });
        }
        self.no_trades[symbol] = true;
        Ok(())
    }

    /// Reports a symbol whose book is refused, once. An error if there is no symbol left to follow, or if this one had
    /// a book: then a new connection finds out what is still there.
    fn refuse(&mut self, name: &str, why: String, on: &mut impl FnMut(Event<'_>)) -> Result<(), Error> {
        let Some(symbol) = self.find(name).filter(|s| self.answers[*s] != Answer::Snapshot) else {
            return Err(Error::Refused(why));
        };
        if !self.refused(symbol) {
            self.answers[symbol] = Answer::Refused;
            on(Event::Refused { symbol, why: &why });
        }
        if self.answers.iter().all(|a| *a == Answer::Refused) {
            return Err(Error::Refused(why));
        }
        Ok(())
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == name)
    }

    fn change(&mut self, snapshot: bool, d: &BookData, on: &mut impl FnMut(Event<'_>)) -> Result<Option<Gap>, Error> {
        let Some(symbol) = self.find(&d.symbol) else { return Ok(None) };
        let (book, known) = (&mut self.books[symbol], &mut self.decimals[symbol]);
        if snapshot {
            book.start();
            self.answers[symbol] = Answer::Snapshot;
            *known = (0, 0);
        } else if !book.in_sync() {
            return Ok(None);
        }
        for (side, levels) in [(Side::Buy, &d.bids), (Side::Sell, &d.asks)] {
            for l in levels {
                book.set(side, num(l.price)?, num(l.qty)?);
                *known = (known.0.max(decimals(l.price)), known.1.max(decimals(l.qty)));
            }
        }
        // No message says that a level fell out of the depth.
        book.truncate(DEPTH);
        let ours = checksum(book, *known);
        if ours != d.checksum {
            book.lose_sync();
            let why = format!("checksum of {} is {ours}, not {}", d.symbol, d.checksum);
            return Ok(Some(Gap { symbol, why }));
        }
        book.touch();
        on(Event::Book { symbol, book });
        Ok(None)
    }
}

fn request(method: &str, symbols: &[impl Serialize]) -> String {
    json!({"method": method, "params": {"channel": "book", "symbol": symbols, "depth": DEPTH}}).to_string()
}

// ---- messages ----

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow, default)]
    channel: Cow<'a, str>,
    #[serde(borrow, default, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow, default)]
    data: Option<&'a RawValue>,
    #[serde(borrow, default)]
    method: Cow<'a, str>,
    success: Option<bool>,
    error: Option<String>,
    symbol: Option<String>,
    req_id: Option<u64>,
}

#[derive(Deserialize)]
struct BookData<'a> {
    #[serde(borrow)]
    symbol: Cow<'a, str>,
    #[serde(borrow, default)]
    bids: Vec<Change<'a>>,
    #[serde(borrow, default)]
    asks: Vec<Change<'a>>,
    checksum: u32,
}

/// The numbers are JSON numbers. Read as floats they would lose the decimals that the checksum needs.
#[derive(Deserialize)]
struct Change<'a> {
    #[serde(borrow)]
    price: &'a RawValue,
    #[serde(borrow)]
    qty: &'a RawValue,
}

#[derive(Deserialize)]
struct TradeData<'a> {
    #[serde(borrow)]
    symbol: Cow<'a, str>,
    side: &'a str,
    #[serde(borrow)]
    price: &'a RawValue,
    #[serde(borrow)]
    qty: &'a RawValue,
    trade_id: u64,
    timestamp: &'a str,
}

impl TradeData<'_> {
    fn trade(&self, symbol: usize) -> Result<Trade, Error> {
        Ok(Trade {
            symbol,
            price: num(self.price)?,
            qty: num(self.qty)?,
            taker: match self.side {
                "buy" => Side::Buy,
                "sell" => Side::Sell,
                other => return Err(malformed("unknown side", other)),
            },
            id: self.trade_id,
            time_ns: utc_ns(self.timestamp).ok_or_else(|| malformed("not a UTC time", self.timestamp))?,
        })
    }
}

fn num(v: &RawValue) -> Result<Num, Error> {
    Num::parse(v.get()).ok_or_else(|| malformed("not a number that fits", v.get()))
}

fn decimals(v: &RawValue) -> u32 {
    v.get().split_once('.').map_or(0, |(_, d)| u32::try_from(d.len()).unwrap_or(u32::MAX))
}

/// Both parts are cut: a JSON error can quote a whole string of the message.
fn malformed(what: &str, message: &str) -> Error {
    Error::Malformed(format!("{}: {:?}", short(what), short(message)))
}

fn short(s: &str) -> String {
    s.chars().take(SHOWN).collect()
}

/// `2026-12-23T22:47:02.664837Z` in ns since 1970, with up to nine decimals. `None` for any other form and for a time
/// that does not exist or does not fit.
pub fn utc_ns(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if b.len() < 20 || !b.ends_with(b"Z") || separators.iter().any(|(at, c)| b[*at] != *c) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| {
        b[r].iter().try_fold(0u64, |n, d| d.is_ascii_digit().then(|| n * 10 + u64::from(d - b'0')))
    };
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (h, min, sec) = (n(11..13)?, n(14..16)?, n(17..19)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last_day = match m {
        2 => 28 + u64::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // The ns since 1970 fit into a u64 until 2554. Second 60 is a leap second.
    let exists = (1..=12).contains(&m) && (1..=last_day).contains(&d) && h < 24 && min < 60 && sec <= 60;
    if !exists || !(1970..2554).contains(&y) {
        return None;
    }
    let ns = match b.len() {
        20 => 0,
        // `.` and one to nine digits.
        len @ 22..=30 if b[19] == b'.' => n(20..len - 1)? * 10u64.pow(u32::try_from(30 - len).ok()?),
        _ => return None,
    };
    // Days since 1970, counting years from March so that the leap day is the last (Howard Hinnant's method).
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some((days * 86_400 + h * 3600 + min * 60 + sec) * 1_000_000_000 + ns)
}

// ---- the checksum ----

/// CRC-32 of the best ten asks and then the best ten bids, each as the digits of its price and of its quantity.
fn checksum(book: &Book, (price, qty): (u32, u32)) -> u32 {
    let mut crc = Crc32::new();
    for l in book.asks().take(CHECKED).chain(book.bids().take(CHECKED)) {
        write!(crc, "{}{}", l.price.digits(price), l.qty.digits(qty)).expect("a checksum takes any text");
    }
    crc.value()
}

/// The CRC-32 of zlib and Ethernet, of the text written into it.
#[derive(Default)]
pub struct Crc32(u32);

impl Crc32 {
    const TABLE: [u32; 256] = {
        let mut t = [0; 256];
        let mut i = 0;
        while i < 256 {
            #[allow(clippy::cast_possible_truncation, reason = "below 256, and try_from is not const")]
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };

    pub fn new() -> Self {
        Self::default()
    }

    /// The checksum of everything written so far.
    pub fn value(&self) -> u32 {
        self.0
    }
}

impl fmt::Write for Crc32 {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let step = |c: u32, b: u8| Self::TABLE[usize::from(c.to_le_bytes()[0] ^ b)] ^ (c >> 8);
        self.0 = !s.bytes().fold(!self.0, step);
        Ok(())
    }
}

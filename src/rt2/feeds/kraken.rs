//! Kraken spot, WebSocket v2: a snapshot of a fixed depth, then changes. No sequence numbers: each message carries a
//! CRC-32 of the best ten levels, which shows a lost or wrong change.
//!
//! <https://docs.kraken.com/api/docs/websocket-v2/book>, <https://docs.kraken.com/api/docs/guides/spot-ws-book-v2>

use super::{malformed, num, utc_ns, Adapter, Book, FeedError, Num, Output, Side, Trade};
use serde::Deserialize;
use serde_json::json;
use serde_json::value::RawValue;
use std::borrow::Cow;

/// Levels per side to subscribe to: one of 10, 25, 100, 500, 1000.
const DEPTH: usize = 25;

pub struct Kraken {
    symbols: Vec<String>,
    url: String,
    /// Decimals of price and quantity on the wire. Numbers come with all their decimals, trailing zeros included, and
    /// the checksum needs them.
    decimals: Vec<(u32, u32)>,
}

impl Kraken {
    /// `symbols` as in `BTC/USD`.
    pub fn new(symbols: &[&str]) -> Self {
        Self::at("wss://ws.kraken.com/v2", symbols)
    }

    /// The same protocol at another address, for a gateway or a test.
    pub fn at(url: &str, symbols: &[&str]) -> Self {
        Kraken { symbols: symbols.iter().map(ToString::to_string).collect(), url: url.to_owned(), decimals: vec![(0, 0); symbols.len()] }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == name)
    }
}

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
    #[serde(borrow, default)]
    error: Cow<'a, str>,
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

fn decimals(s: &str) -> u32 {
    s.split_once('.').map_or(0, |(_, d)| u32::try_from(d.len()).unwrap_or(u32::MAX))
}

impl Adapter for Kraken {
    fn name(&self) -> &'static str {
        "kraken"
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn url(&self) -> String {
        self.url.clone()
    }

    fn opened(&mut self) -> Vec<String> {
        vec![
            json!({"method": "subscribe", "params": {"channel": "book", "symbol": self.symbols, "depth": DEPTH}}).to_string(),
            json!({"method": "subscribe", "params": {"channel": "trade", "symbol": self.symbols, "snapshot": false}}).to_string(),
        ]
    }

    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String> {
        let names = symbol.map_or(&self.symbols[..], |i| &self.symbols[i..=i]);
        ["unsubscribe", "subscribe"]
            .iter()
            .map(|m| json!({"method": m, "params": {"channel": "book", "symbol": names, "depth": DEPTH}}).to_string())
            .collect()
    }

    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError> {
        let m: Envelope = serde_json::from_str(text).map_err(|e| malformed(&e.to_string(), text))?;
        // An `unsubscribe` may fail without harm: the `subscribe` after it brings the snapshot.
        if m.method == "subscribe" && m.success == Some(false) {
            return Err(FeedError::Rejected(m.error.into_owned()));
        }
        let data = m.data.map_or("[]", RawValue::get);
        let bad = |e: serde_json::Error| malformed(&e.to_string(), text);
        match &*m.channel {
            "book" => {
                for d in serde_json::from_str::<Vec<BookData>>(data).map_err(bad)? {
                    self.book(&m.kind, &d, out)?;
                }
                Ok(())
            }
            "trade" if m.kind == "update" => {
                for t in serde_json::from_str::<Vec<TradeData>>(data).map_err(bad)? {
                    let Some(symbol) = self.find(&t.symbol) else { continue };
                    out.trades.push(Trade {
                        symbol,
                        price: num(t.price.get())?,
                        qty: num(t.qty.get())?,
                        taker: match t.side {
                            "buy" => Side::Buy,
                            "sell" => Side::Sell,
                            other => return Err(malformed("side", other)),
                        },
                        id: t.trade_id,
                        time_ns: utc_ns(t.timestamp)?,
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl Kraken {
    fn book(&mut self, kind: &str, d: &BookData, out: &mut Output) -> Result<(), FeedError> {
        let Some(symbol) = self.find(&d.symbol) else { return Ok(()) };
        let book = &mut out.books[symbol];
        match kind {
            "snapshot" => {
                book.start();
                self.decimals[symbol] = (0, 0);
            }
            "update" if book.in_sync() => {}
            "update" => return Ok(()),
            other => return Err(malformed("message type", other)),
        }
        let known = &mut self.decimals[symbol];
        for (side, changes) in [(Side::Buy, &d.bids), (Side::Sell, &d.asks)] {
            for c in changes {
                let (price, qty) = (c.price.get(), c.qty.get());
                known.0 = known.0.max(decimals(price));
                known.1 = known.1.max(decimals(qty));
                book.set(side, num(price)?, num(qty)?);
            }
        }
        // No message says that a level fell out of the depth.
        book.truncate(DEPTH);
        let ours = checksum(book, *known);
        if ours != d.checksum {
            book.lose_sync();
            return Err(FeedError::Gap { symbol: Some(symbol), why: format!("checksum of {} is {ours}, not {}", d.symbol, d.checksum) });
        }
        out.mark(symbol);
        Ok(())
    }
}

/// CRC-32 of the best ten asks and then the best ten bids, each as the digits of its price and of its quantity.
fn checksum(book: &Book, (price, qty): (u32, u32)) -> u32 {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(512);
    let digits = |n: Num, d| n.digits(d);
    for l in book.asks().take(10).chain(book.bids().take(10)) {
        write!(s, "{}{}", digits(l.price, price), digits(l.qty, qty)).expect("writing to a String");
    }
    crc32(s.as_bytes())
}

/// The CRC-32 of zlib and Ethernet.
fn crc32(b: &[u8]) -> u32 {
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
    !b.iter().fold(!0u32, |c, b| TABLE[usize::from(c.to_le_bytes()[0] ^ b)] ^ (c >> 8))
}

#[cfg(test)]
mod tests {
    #[test]
    fn crc32_check_value() {
        assert_eq!(super::crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(super::crc32(b""), 0);
    }
}

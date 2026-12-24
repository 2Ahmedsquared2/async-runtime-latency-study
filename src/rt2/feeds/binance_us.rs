//! Binance.US: the stream has only changes, numbered. The snapshot comes over HTTPS and has to be fitted into the
//! stream: changes are kept until it is there, and those it already contains are skipped.
//!
//! <https://github.com/binance-us/binance-us-api-docs/blob/master/web-socket-streams.md>, "How to manage a local order
//! book correctly"

use super::{malformed, num, Adapter, FeedError, Output, Side, Trade};
use serde::Deserialize;
use std::borrow::Cow;

/// Changes to keep per symbol while a snapshot is on its way: more than a minute of the 100 ms stream.
const MAX_KEPT: usize = 1_000;

struct Symbol {
    /// Number of the last change in the book. `None` until there is a snapshot.
    last: Option<u64>,
    /// Messages that came before the snapshot.
    kept: Vec<String>,
}

pub struct BinanceUs {
    symbols: Vec<String>,
    stream: String,
    rest: String,
    state: Vec<Symbol>,
}

impl BinanceUs {
    /// `symbols` as in `BTCUSDT`.
    pub fn new(symbols: &[&str]) -> Self {
        Self::at("wss://stream.binance.us:9443", "https://api.binance.us", symbols)
    }

    /// The same protocol at other addresses, for a gateway or a test.
    pub fn at(stream: &str, rest: &str, symbols: &[&str]) -> Self {
        BinanceUs {
            symbols: symbols.iter().map(|s| s.to_uppercase()).collect(),
            stream: stream.to_owned(),
            rest: rest.to_owned(),
            state: symbols.iter().map(|_| Symbol { last: None, kept: Vec::new() }).collect(),
        }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == name)
    }

    fn forget(&mut self, symbol: Option<usize>) {
        for (i, s) in self.state.iter_mut().enumerate() {
            if symbol.is_none_or(|x| x == i) {
                s.last = None;
                s.kept.clear();
            }
        }
    }
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow, default)]
    stream: Cow<'a, str>,
    #[serde(borrow, default)]
    data: Option<&'a serde_json::value::RawValue>,
    error: Option<serde_json::Value>,
}

type Levels<'a> = Vec<(&'a str, &'a str)>;

#[derive(Deserialize)]
struct Changes<'a> {
    #[serde(borrow, rename = "s")]
    symbol: Cow<'a, str>,
    #[serde(rename = "U")]
    first: u64,
    #[serde(rename = "u")]
    last: u64,
    #[serde(borrow, rename = "b")]
    bids: Levels<'a>,
    #[serde(borrow, rename = "a")]
    asks: Levels<'a>,
}

#[derive(Deserialize)]
struct TradeData<'a> {
    #[serde(borrow, rename = "s")]
    symbol: Cow<'a, str>,
    #[serde(rename = "t")]
    id: u64,
    #[serde(rename = "p")]
    price: &'a str,
    #[serde(rename = "q")]
    qty: &'a str,
    #[serde(rename = "T")]
    time_ms: u64,
    #[serde(rename = "m")]
    buyer_is_maker: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot<'a> {
    last_update_id: u64,
    #[serde(borrow)]
    bids: Levels<'a>,
    #[serde(borrow)]
    asks: Levels<'a>,
}

fn apply(symbol: usize, bids: &Levels, asks: &Levels, out: &mut Output) -> Result<(), FeedError> {
    for (side, levels) in [(Side::Buy, bids), (Side::Sell, asks)] {
        for (price, qty) in levels {
            out.books[symbol].set(side, num(price)?, num(qty)?);
        }
    }
    out.mark(symbol);
    Ok(())
}

impl Adapter for BinanceUs {
    fn name(&self) -> &'static str {
        "binance.us"
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn url(&self) -> String {
        let streams: Vec<_> = self.symbols.iter().map(|s| s.to_lowercase()).map(|s| format!("{s}@depth@100ms/{s}@trade")).collect();
        format!("{}/stream?streams={}", self.stream, streams.join("/"))
    }

    /// The URL is the subscription.
    fn opened(&mut self) -> Vec<String> {
        self.forget(None);
        Vec::new()
    }

    /// The stream goes on by itself; only the snapshot is needed again.
    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String> {
        self.forget(symbol);
        Vec::new()
    }

    fn wants_snapshot(&self) -> Option<(usize, String)> {
        let i = self.state.iter().position(|s| s.last.is_none())?;
        Some((i, format!("{}/api/v3/depth?symbol={}&limit=1000", self.rest, self.symbols[i])))
    }

    fn snapshot(&mut self, symbol: usize, body: &str, out: &mut Output) -> Result<(), FeedError> {
        let s: Snapshot = serde_json::from_str(body).map_err(|e| malformed(&e.to_string(), body))?;
        let first_kept = match self.state[symbol].kept.first() {
            Some(m) => Some(changes(m)?.first),
            None => None,
        };
        if first_kept.is_some_and(|first| first > s.last_update_id + 1) {
            // It ends before the stream begins. The next one will be newer.
            return Ok(());
        }
        out.books[symbol].start();
        self.state[symbol].last = Some(s.last_update_id);
        apply(symbol, &s.bids, &s.asks, out)?;
        for m in std::mem::take(&mut self.state[symbol].kept) {
            self.change(symbol, &changes(&m)?, out)?;
        }
        Ok(())
    }

    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError> {
        let m: Envelope = serde_json::from_str(text).map_err(|e| malformed(&e.to_string(), text))?;
        if let Some(e) = m.error {
            return Err(FeedError::Rejected(e.to_string()));
        }
        let Some(data) = m.data else { return Ok(()) };
        if m.stream.contains("@depth") {
            let c = changes(data.get())?;
            let Some(symbol) = self.find(&c.symbol) else { return Ok(()) };
            if self.state[symbol].last.is_some() {
                return self.change(symbol, &c, out);
            }
            let kept = &mut self.state[symbol].kept;
            if kept.len() == MAX_KEPT {
                kept.clear();
            }
            kept.push(data.get().to_owned());
        } else if m.stream.ends_with("@trade") {
            let t: TradeData = serde_json::from_str(data.get()).map_err(|e| malformed(&e.to_string(), text))?;
            let Some(symbol) = self.find(&t.symbol) else { return Ok(()) };
            out.trades.push(Trade {
                symbol,
                price: num(t.price)?,
                qty: num(t.qty)?,
                taker: if t.buyer_is_maker { Side::Sell } else { Side::Buy },
                id: t.id,
                time_ns: t.time_ms.checked_mul(1_000_000).ok_or_else(|| malformed("time", text))?,
            });
        }
        Ok(())
    }
}

fn changes(data: &str) -> Result<Changes<'_>, FeedError> {
    serde_json::from_str(data).map_err(|e| malformed(&e.to_string(), data))
}

impl BinanceUs {
    /// Apply one message to a book that has its snapshot.
    fn change(&mut self, symbol: usize, c: &Changes, out: &mut Output) -> Result<(), FeedError> {
        let last = self.state[symbol].last.expect("the caller checked");
        if c.last <= last {
            // The snapshot had it already.
            return Ok(());
        }
        // The first message after a snapshot may begin inside it. Quantities are absolute, so that does no harm.
        if c.first > last + 1 {
            out.books[symbol].lose_sync();
            return Err(FeedError::Gap { symbol: Some(symbol), why: format!("{}: change {} after {last}", c.symbol, c.first) });
        }
        self.state[symbol].last = Some(c.last);
        apply(symbol, &c.bids, &c.asks, out)
    }
}

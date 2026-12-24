//! Hyperliquid: every message holds the best bid and ask as they are now, so nothing can get lost in between, and only
//! silence can make a book wrong. The book has one level per side.
//!
//! <https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/websocket/subscriptions>. `bbo` comes with every
//! block that changes it. The deeper feeds do not fit: `l2Book` came only every 17 s on 2026-12-23, and `l2` sends
//! compressed changes. Trades there name the users' addresses; they are not read.

use super::{malformed, num, Adapter, FeedError, Output, Side, Trade};
use serde::Deserialize;
use serde_json::json;
use std::borrow::Cow;

pub struct Hyperliquid {
    symbols: Vec<String>,
    url: String,
    /// The exchange's time of the last book of each symbol on this connection.
    last: Vec<u64>,
    /// The exchange's time of the first book on this connection. Trades from before it are history.
    began: Option<u64>,
}

impl Hyperliquid {
    /// `symbols` as in `BTC`.
    pub fn new(symbols: &[&str]) -> Self {
        Self::at("wss://api.hyperliquid.xyz/ws", symbols)
    }

    /// The same protocol at another address, for a gateway or a test.
    pub fn at(url: &str, symbols: &[&str]) -> Self {
        Hyperliquid { symbols: symbols.iter().map(ToString::to_string).collect(), url: url.to_owned(), last: vec![0; symbols.len()], began: None }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == name)
    }

    fn requests(&self, method: &str, kind: &str, symbol: Option<usize>) -> Vec<String> {
        let names = symbol.map_or(&self.symbols[..], |i| &self.symbols[i..=i]);
        names.iter().map(|c| json!({"method": method, "subscription": {"type": kind, "coin": c}}).to_string()).collect()
    }
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow)]
    channel: Cow<'a, str>,
    #[serde(borrow, default)]
    data: Option<&'a serde_json::value::RawValue>,
}

#[derive(Deserialize)]
struct BestData<'a> {
    #[serde(borrow)]
    coin: Cow<'a, str>,
    time: u64,
    /// Bid and ask. `null` for a side with no orders.
    #[serde(borrow)]
    bbo: (Option<LevelData<'a>>, Option<LevelData<'a>>),
}

#[derive(Deserialize)]
struct LevelData<'a> {
    px: &'a str,
    sz: &'a str,
}

#[derive(Deserialize)]
struct TradeData<'a> {
    #[serde(borrow)]
    coin: Cow<'a, str>,
    side: &'a str,
    px: &'a str,
    sz: &'a str,
    time: u64,
    tid: u64,
}

impl Adapter for Hyperliquid {
    fn name(&self) -> &'static str {
        "hyperliquid"
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn url(&self) -> String {
        self.url.clone()
    }

    fn opened(&mut self) -> Vec<String> {
        self.last.fill(0);
        self.began = None;
        [self.requests("subscribe", "bbo", None), self.requests("subscribe", "trades", None)].concat()
    }

    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String> {
        [self.requests("unsubscribe", "bbo", symbol), self.requests("subscribe", "bbo", symbol)].concat()
    }

    /// The exchange counts only messages of its own kind.
    fn keepalive(&self) -> Option<&'static str> {
        Some(r#"{"method":"ping"}"#)
    }

    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError> {
        let m: Envelope = serde_json::from_str(text).map_err(|e| malformed(&e.to_string(), text))?;
        let data = m.data.map_or("null", |d| d.get());
        let bad = |e: serde_json::Error| malformed(&e.to_string(), text);
        match &*m.channel {
            "bbo" => {
                let d: BestData = serde_json::from_str(data).map_err(bad)?;
                let Some(symbol) = self.find(&d.coin) else { return Ok(()) };
                self.began.get_or_insert(d.time);
                if d.time < self.last[symbol] {
                    return Ok(());
                }
                self.last[symbol] = d.time;
                let book = &mut out.books[symbol];
                book.start();
                for (side, best) in [(Side::Buy, &d.bbo.0), (Side::Sell, &d.bbo.1)] {
                    if let Some(l) = best {
                        book.set(side, num(l.px)?, num(l.sz)?);
                    }
                }
                out.mark(symbol);
            }
            "trades" => {
                for t in serde_json::from_str::<Vec<TradeData>>(data).map_err(bad)? {
                    let Some(symbol) = self.find(&t.coin) else { continue };
                    if self.began.is_none_or(|b| t.time < b) {
                        continue;
                    }
                    out.trades.push(Trade {
                        symbol,
                        price: num(t.px)?,
                        qty: num(t.sz)?,
                        // B: the buyer took. A (ask): the seller did.
                        taker: match t.side {
                            "B" => Side::Buy,
                            "A" => Side::Sell,
                            other => return Err(malformed("side", other)),
                        },
                        id: t.tid,
                        time_ns: t.time.checked_mul(1_000_000).ok_or_else(|| malformed("time", text))?,
                    });
                }
            }
            "error" => return Err(FeedError::Rejected(data.to_owned())),
            _ => {}
        }
        Ok(())
    }
}

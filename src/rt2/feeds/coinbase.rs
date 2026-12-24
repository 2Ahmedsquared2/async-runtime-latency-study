//! Coinbase Advanced Trade: a snapshot, then changes. Every message of a connection has the next number, whatever its
//! channel, so a hole in the numbers means that something was lost and nobody can say for which symbol.
//!
//! <https://docs.cdp.coinbase.com/coinbase-app/advanced-trade-apis/websocket/websocket-overview>. The page says that
//! numbers count per product. On the wire they count per connection (seen on 2026-12-23), which is what this checks.

use super::{malformed, num, utc_ns, Adapter, FeedError, Output, Side, Trade};
use serde::Deserialize;
use serde_json::json;
use std::borrow::Cow;

pub struct Coinbase {
    symbols: Vec<String>,
    url: String,
    /// Number of the last message on this connection.
    last: Option<u64>,
}

impl Coinbase {
    /// `symbols` as in `BTC-USD`.
    pub fn new(symbols: &[&str]) -> Self {
        Self::at("wss://advanced-trade-ws.coinbase.com", symbols)
    }

    /// The same protocol at another address, for a gateway or a test.
    pub fn at(url: &str, symbols: &[&str]) -> Self {
        Coinbase { symbols: symbols.iter().map(ToString::to_string).collect(), url: url.to_owned(), last: None }
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == name)
    }
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(borrow, default)]
    channel: Cow<'a, str>,
    sequence_num: Option<u64>,
    #[serde(borrow, default)]
    events: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow, default, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow, default)]
    message: Cow<'a, str>,
}

#[derive(Deserialize)]
struct BookEvent<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow)]
    product_id: Cow<'a, str>,
    #[serde(borrow, default)]
    updates: Vec<Change<'a>>,
}

#[derive(Deserialize)]
struct Change<'a> {
    side: &'a str,
    price_level: &'a str,
    new_quantity: &'a str,
}

#[derive(Deserialize)]
struct TradesEvent<'a> {
    #[serde(borrow, rename = "type")]
    kind: Cow<'a, str>,
    #[serde(borrow, default)]
    trades: Vec<TradeEntry<'a>>,
}

#[derive(Deserialize)]
struct TradeEntry<'a> {
    #[serde(borrow)]
    product_id: Cow<'a, str>,
    trade_id: &'a str,
    price: &'a str,
    size: &'a str,
    time: &'a str,
    side: &'a str,
}

impl Adapter for Coinbase {
    fn name(&self) -> &'static str {
        "coinbase"
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn url(&self) -> String {
        self.url.clone()
    }

    /// The snapshot is the whole book: 4.2 MB for BTC-USD on 2026-12-23.
    fn max_message(&self) -> usize {
        32 << 20
    }

    fn opened(&mut self) -> Vec<String> {
        self.last = None;
        // Heartbeats keep the connection open while the symbols are quiet.
        ["level2", "market_trades", "heartbeats"]
            .iter()
            .map(|c| json!({"type": "subscribe", "product_ids": self.symbols, "channel": c}).to_string())
            .collect()
    }

    fn resubscribe(&mut self, symbol: Option<usize>) -> Vec<String> {
        let ids = symbol.map_or(&self.symbols[..], |i| &self.symbols[i..=i]);
        ["unsubscribe", "subscribe"].iter().map(|t| json!({"type": t, "product_ids": ids, "channel": "level2"}).to_string()).collect()
    }

    fn read(&mut self, text: &str, out: &mut Output) -> Result<(), FeedError> {
        let m: Envelope = serde_json::from_str(text).map_err(|e| malformed(&e.to_string(), text))?;
        if m.kind == "error" {
            return Err(FeedError::Rejected(m.message.into_owned()));
        }
        let number = m.sequence_num.ok_or_else(|| malformed("no sequence number", text))?;
        let mut hole = None;
        match self.last {
            // Late or twice. What it says is in the snapshot that followed the gap.
            Some(last) if number <= last => return Ok(()),
            Some(last) if number > last + 1 => {
                out.lose_sync(None);
                hole = Some(FeedError::Gap { symbol: None, why: format!("message {number} after {last}") });
            }
            _ => {}
        }
        self.last = Some(number);
        let events = m.events.map_or("[]", |e| e.get());
        let bad = |e: serde_json::Error| malformed(&e.to_string(), text);
        match &*m.channel {
            "l2_data" => {
                for e in serde_json::from_str::<Vec<BookEvent>>(events).map_err(bad)? {
                    self.book(&e, out)?;
                }
            }
            "market_trades" => {
                for e in serde_json::from_str::<Vec<TradesEvent>>(events).map_err(bad)? {
                    // The snapshot holds trades from before the subscription.
                    if e.kind == "update" {
                        self.trades(&e, out)?;
                    }
                }
            }
            _ => {}
        }
        hole.map_or(Ok(()), Err)
    }
}

impl Coinbase {
    fn book(&self, e: &BookEvent, out: &mut Output) -> Result<(), FeedError> {
        let Some(symbol) = self.find(&e.product_id) else { return Ok(()) };
        let book = &mut out.books[symbol];
        match &*e.kind {
            "snapshot" => book.start(),
            "update" if book.in_sync() => {}
            "update" => return Ok(()),
            other => return Err(malformed("event type", other)),
        }
        for c in &e.updates {
            let side = match c.side {
                "bid" => Side::Buy,
                "offer" => Side::Sell,
                other => return Err(malformed("side", other)),
            };
            book.set(side, num(c.price_level)?, num(c.new_quantity)?);
        }
        out.mark(symbol);
        Ok(())
    }

    fn trades(&self, e: &TradesEvent, out: &mut Output) -> Result<(), FeedError> {
        // The newest comes first.
        for t in e.trades.iter().rev() {
            let Some(symbol) = self.find(&t.product_id) else { continue };
            out.trades.push(Trade {
                symbol,
                price: num(t.price)?,
                qty: num(t.size)?,
                // `side` is the maker's side.
                taker: match t.side {
                    "BUY" => Side::Sell,
                    "SELL" => Side::Buy,
                    other => return Err(malformed("side", other)),
                },
                id: t.trade_id.parse().map_err(|_| malformed("trade id", t.trade_id))?,
                time_ns: utc_ns(t.time)?,
            });
        }
        Ok(())
    }
}

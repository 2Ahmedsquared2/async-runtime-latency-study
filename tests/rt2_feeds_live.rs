//! One short look at each real exchange: read only, public data, no key. Not part of a normal test run:
//!
//! ```text
//! cargo test --release --features rt2-net --test rt2_feeds_live -- --ignored --nocapture
//! ```
#![cfg(feature = "rt2-net")]

use async_runtime_latency::rt2::feeds::{run, Adapter, BinanceUs, Coinbase, Event, Hyperliquid, Kraken, Num, Timing};
use async_runtime_latency::rt2::tls::TlsConfig;
use async_runtime_latency::rt2::{join, sleep, Config, Idle, Runtime, Shutdown};
use std::time::Duration;

/// Follow the exchange for 20 s. Every book must come into sync and stay there, with sane prices.
fn look(adapter: impl Adapter) {
    let (name, symbols) = (adapter.name(), adapter.symbols().to_vec());
    let stop = Shutdown::new();
    let mut books = vec![0u32; symbols.len()];
    let (mut trades, mut crossed, mut problems) = (0u32, 0u32, Vec::new());
    let mut last = vec![String::new(); symbols.len()];
    let tls = TlsConfig::new();
    let feed = run(adapter, &tls, Timing::default(), &stop, |e| match e {
        Event::Connected => {}
        Event::Disconnected(why) | Event::Gap { why, .. } => problems.push(why),
        Event::Trade(t) => {
            assert!(t.price > Num::ZERO && t.qty > Num::ZERO && t.time_ns > 1_700_000_000_000_000_000);
            trades += 1;
        }
        Event::Book { symbol, book } => {
            let (bid, ask) = (book.best_bid().expect("a bid"), book.best_ask().expect("an ask"));
            crossed += u32::from(bid.price >= ask.price);
            assert!((ask.price.to_f64() / bid.price.to_f64() - 1.0).abs() < 0.05, "{bid:?} {ask:?}");
            last[symbol] = format!("{} / {}", bid.price, ask.price);
            books[symbol] += 1;
        }
    });
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(join(feed, async {
        sleep(Duration::from_secs(20)).await;
        stop.trigger();
    }));
    println!("{name}: {trades} trades, {crossed} crossed books, problems {problems:?}");
    for (i, s) in symbols.iter().enumerate() {
        println!("{name} {s}: {} book changes, last {}", books[i], last[i]);
    }
    assert!(books.iter().all(|n| *n > 0), "{name}: a book never came");
    assert!(problems.is_empty(), "{name}: {problems:?}");
}

#[test]
#[ignore = "talks to the real exchange"]
fn coinbase() {
    look(Coinbase::new(&["BTC-USD", "ETH-USD"]));
}

#[test]
#[ignore = "talks to the real exchange"]
fn kraken() {
    look(Kraken::new(&["BTC/USD", "ETH/USD"]));
}

#[test]
#[ignore = "talks to the real exchange"]
fn binance_us() {
    look(BinanceUs::new(&["BTCUSDT", "ETHUSDT"]));
}

#[test]
#[ignore = "talks to the real exchange"]
fn hyperliquid() {
    look(Hyperliquid::new(&["BTC", "ETH"]));
}

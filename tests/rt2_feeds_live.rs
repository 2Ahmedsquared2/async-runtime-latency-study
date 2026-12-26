//! One look at the real Kraken with `examples/rt2_feeds`: read only, public data, no key. Not part of a normal test run:
//!
//! ```text
//! cargo test --release --features rt2-full --test rt2_feeds_live -- --ignored --nocapture
//! ```
#![cfg(feature = "rt2-full")]

#[allow(dead_code)]
#[path = "../examples/rt2_feeds/main.rs"]
mod feeds;

use async_runtime_latency::rt2::{join, sleep, Config, Idle, Runtime, Shutdown};
use feeds::feed::{self, Event};
use feeds::kraken::Kraken;
use std::time::Duration;

/// Kraken closes a connection after about a minute without activity. The feed sends no pings, so this shows that a
/// subscription is activity enough.
const LOOK: Duration = Duration::from_secs(100);

/// One connection has to last the whole time, and every checksum has to be right.
#[test]
#[ignore = "talks to the real exchange"]
fn kraken_stays_connected_and_in_sync() {
    let symbols = ["BTC/USD", "ETH/USD"];
    let stop = Shutdown::new();
    let (mut connections, mut trades, mut problems) = (0, 0, Vec::new());
    let (mut books, mut last) = ([0; 2], [const { String::new() }; 2]);
    let setup = feeds::setup().unwrap();
    let mut kraken = Kraken::new(&symbols);
    let feed = feed::run(&setup, &mut kraken, &stop, |e| match e {
        Event::Connected => connections += 1,
        Event::Disconnected(why) => problems.push(why.to_string()),
        Event::Gap(gap) => problems.push(format!("{}: {}", symbols[gap.symbol], gap.why)),
        Event::Refused { symbol, why } => problems.push(format!("{}: refused, {why}", symbols[symbol])),
        Event::TradesRefused { symbol, why } => problems.push(format!("{}: trades refused, {why}", symbols[symbol])),
        Event::Trade(t) => {
            assert!(!t.price.is_zero() && !t.qty.is_zero() && t.time_ns > 1_700_000_000_000_000_000, "{t:?}");
            trades += 1;
        }
        Event::Book { symbol, book } => {
            let (bid, ask) = (book.best_bid().expect("a bid"), book.best_ask().expect("an ask"));
            if bid.price >= ask.price {
                problems.push(format!("{}: crossed, {} / {}", symbols[symbol], bid.price, ask.price));
            }
            books[symbol] += 1;
            last[symbol] = format!("{} / {}", bid.price, ask.price);
        }
    });
    let clock = async {
        sleep(LOOK).await;
        stop.trigger();
    };
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(join(feed, clock));
    println!("{connections} connections, {books:?} book messages, {trades} trades, last {last:?}, {problems:?}");
    assert!(books.iter().all(|n| *n > 0), "a book never came");
    assert_eq!((connections, problems), (1, vec![]));
}

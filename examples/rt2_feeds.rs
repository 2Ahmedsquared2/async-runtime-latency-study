//! Best bid and ask of BTC and ETH on four exchanges, read on one core.
//!
//! ```text
//! cargo run --release --example rt2_feeds --features rt2-net [seconds]
//! ```
//!
//! Public market data only: no account, no key. Ctrl-C ends it in order.

use async_runtime_latency::rt2::feeds::{run, Adapter, BinanceUs, Coinbase, Event, Hyperliquid, Kraken, Level, Timing};
use async_runtime_latency::rt2::tls::TlsConfig;
use async_runtime_latency::rt2::{join_all, select, sleep, spawn, timeout, Config, Either, Idle, Runtime, Shutdown};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// One line of the table.
struct Row {
    exchange: &'static str,
    symbol: String,
    best: Option<(Option<Level>, Option<Level>)>,
    books: u64,
    trades: u64,
}

fn main() -> std::io::Result<()> {
    let seconds = std::env::args().nth(1).map(|s| s.parse().expect("seconds: a whole number"));
    let stop = Shutdown::on_signals()?;
    // Parks while nothing happens. A trading host would spin on a core of its own: `Idle::NeverPark` with `pin_core`.
    let rt = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() });
    rt.block_on(watch(stop, seconds.map(Duration::from_secs)));
    Ok(())
}

async fn watch(stop: Shutdown, time: Option<Duration>) {
    let adapters: Vec<Box<dyn Adapter>> = vec![
        Box::new(Coinbase::new(&["BTC-USD", "ETH-USD"])),
        Box::new(Kraken::new(&["BTC/USD", "ETH/USD"])),
        Box::new(BinanceUs::new(&["BTCUSDT", "ETHUSDT"])),
        Box::new(Hyperliquid::new(&["BTC", "ETH"])),
    ];
    let tls = TlsConfig::new();
    let rows: Rc<RefCell<Vec<Row>>> = Rc::default();
    let mut feeds = Vec::new();
    for adapter in adapters {
        let first = rows.borrow().len();
        let exchange = adapter.name();
        rows.borrow_mut().extend(adapter.symbols().iter().map(|s| Row { exchange, symbol: s.clone(), best: None, books: 0, trades: 0 }));
        let count = rows.borrow().len() - first;
        let (rows, tls, stop) = (rows.clone(), tls.clone(), stop.clone());
        feeds.push(spawn(async move {
            run(adapter, &tls, Timing::default(), &stop, |event| {
                let mut rows = rows.borrow_mut();
                let rows = &mut rows[first..first + count];
                match event {
                    Event::Book { symbol, book } => {
                        rows[symbol].best = Some((book.best_bid(), book.best_ask()));
                        rows[symbol].books += 1;
                    }
                    Event::Trade(t) => rows[t.symbol].trades += 1,
                    Event::Connected => eprintln!("{exchange}: connected"),
                    Event::Disconnected(why) => {
                        rows.iter_mut().for_each(|r| r.best = None);
                        eprintln!("{exchange}: disconnected: {why}");
                    }
                    Event::Gap { symbol, why } => {
                        rows.iter_mut().enumerate().filter(|(i, _)| symbol.is_none_or(|s| s == *i)).for_each(|(_, r)| r.best = None);
                        eprintln!("{exchange}: gap: {why}");
                    }
                }
            })
            .await;
        }));
    }

    let end = async {
        match time {
            Some(t) => sleep(t).await,
            None => std::future::pending().await,
        }
    };
    let table = async {
        loop {
            sleep(Duration::from_secs(1)).await;
            print(&rows.borrow());
        }
    };
    if let Either::Left(Either::Right(())) = select(select(stop.wait(), end), table).await {
        stop.trigger();
    }
    // Every feed closes its connection. One that hangs is dropped with the runtime.
    if timeout(Duration::from_secs(3), join_all(feeds)).await.is_err() {
        eprintln!("not every feed ended in time");
    }
}

fn print(rows: &[Row]) {
    println!("\n{:<12} {:<9} {:>14} {:>12} {:>14} {:>12} {:>8} {:>7}", "exchange", "symbol", "bid", "quantity", "ask", "quantity", "changes", "trades");
    for r in rows {
        let side = |l: Option<Level>| l.map_or(("-".into(), "-".into()), |l| (l.price.to_string(), l.qty.to_string()));
        let (bid, ask) = r.best.unwrap_or_default();
        let ((bp, bq), (ap, aq)) = (side(bid), side(ask));
        println!("{:<12} {:<9} {bp:>14} {bq:>12} {ap:>14} {aq:>12} {:>8} {:>7}", r.exchange, r.symbol, r.books, r.trades);
    }
}

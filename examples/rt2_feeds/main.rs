//! The order books and trades of Kraken as a table, once a second, on one thread.
//!
//! `async-tungstenite`, `futures-rustls` and `serde_json` run unchanged on `rt2`. Public data: no key, no account, no
//! order. The books hold the best 25 levels of each side, exact, and each change is checked with the checksum that Kraken
//! sends.
//!
//! ```sh
//! cargo run --release --features rt2-io,rt2-dns --example rt2_feeds -- 20 BTC/USD ETH/USD   # seconds, symbols
//! ```
//!
//! The table goes to stdout, what happens to the connection to stderr. Ctrl-C ends it early, in order.
//!
//! A symbol that Kraken refuses is named on stderr and its row stays empty, while the others go on. The next connection
//! asks for it again. If only the trades of a symbol are refused, its book goes on without them.

pub mod book;
pub mod feed;
pub mod kraken;

use async_runtime_latency::rt2::{join, select, sleep, Config, Either, Idle, Resolver, Runtime, Shutdown};
use book::{Level, Trade};
use feed::{Event, Limits, Setup, Target};
use futures_rustls::rustls::{ClientConfig, RootCertStore};
use futures_rustls::TlsConnector;
use kraken::{Gap, Kraken};
use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What the table shows of one symbol.
#[derive(Clone, Default)]
struct Row {
    bid: Option<Level>,
    ask: Option<Level>,
    changes: u64,
    trades: u64,
    last: Option<Trade>,
}

/// Kraken itself, with the usual certificates and limits.
pub fn setup() -> std::io::Result<Setup> {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
    Ok(Setup {
        target: Target { host: "ws.kraken.com".into(), port: 443, path: "/v2".into() },
        tls: TlsConnector::from(Arc::new(tls)),
        resolver: Resolver::new(&[])?,
        limits: Limits::default(),
    })
}

/// The line for stderr, if the event is about the connection. What the exchange wrote in it is escaped.
pub fn told(symbols: &[String], event: &Event<'_>) -> Option<String> {
    Some(match event {
        Event::Connected => "connected".into(),
        Event::Disconnected(why) => format!("disconnected: {why}"),
        Event::Gap(Gap { symbol, why }) => format!("{}: {why}; asked for a new snapshot", symbols[*symbol]),
        Event::Refused { symbol, why } => format!("{}: refused: {why:?}", symbols[*symbol]),
        Event::TradesRefused { symbol, why } => format!("{}: trades refused: {why:?}", symbols[*symbol]),
        Event::Book { .. } | Event::Trade(_) => return None,
    })
}

fn note(rows: &mut [Row], symbols: &[String], event: &Event<'_>) {
    if let Some(line) = told(symbols, event) {
        eprintln!("{line}");
    }
    match event {
        // No old price stays in the table.
        Event::Disconnected(_) => rows.iter_mut().for_each(|r| (r.bid, r.ask) = (None, None)),
        Event::Gap(Gap { symbol, .. }) => (rows[*symbol].bid, rows[*symbol].ask) = (None, None),
        // A refused book has no row to empty: it had no snapshot on this connection.
        Event::Connected | Event::Refused { .. } | Event::TradesRefused { .. } => {}
        Event::Book { symbol, book } => {
            let row = &mut rows[*symbol];
            (row.bid, row.ask) = (book.best_bid(), book.best_ask());
            row.changes += 1;
        }
        Event::Trade(t) => {
            rows[t.symbol].trades += 1;
            rows[t.symbol].last = Some(**t);
        }
    }
}

fn show(symbol: &str, row: &Row) {
    let level = |l: Option<Level>| l.map_or("-".into(), |l| format!("{} x {}", l.price, l.qty));
    let last = row.last.map_or(String::new(), |t| {
        // Our clock against the exchange's: a little below zero is possible.
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos().cast_signed());
        let age = (now - i128::from(t.time_ns)) / 1_000_000;
        format!("  last {:?} {} x {} #{}, {age} ms ago", t.taker, t.price, t.qty, t.id)
    });
    let (bid, ask) = (level(row.bid), level(row.ask));
    println!("{symbol:<9} bid {bid:<24} ask {ask:<24} {:>6} changes {:>5} trades{last}", row.changes, row.trades);
}

/// The symbols without repeats: Kraken sends one book for each name.
pub fn each_once(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut once = Vec::new();
    for name in names {
        if !once.contains(&name) {
            once.push(name);
        }
    }
    once
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let secs: u64 = args.next().map_or(Ok(20), |s| s.parse())?;
    let mut symbols = each_once(args);
    if symbols.is_empty() {
        symbols = vec!["BTC/USD".into(), "ETH/USD".into()];
    }
    let mut kraken = Kraken::new(&symbols.iter().map(String::as_str).collect::<Vec<_>>());
    let rows = RefCell::new(vec![Row::default(); symbols.len()]);
    let stop = Shutdown::on_signals()?;
    let setup = setup()?;

    let feed = feed::run(&setup, &mut kraken, &stop, |e| note(&mut rows.borrow_mut(), &symbols, &e));
    let table = async {
        let mut stopped = stop.wait();
        for _ in 0..secs {
            if let Either::Left(()) = select(&mut stopped, sleep(Duration::from_secs(1))).await {
                return;
            }
            symbols.iter().zip(rows.borrow().iter()).for_each(|(s, r)| show(s, r));
        }
        stop.trigger();
    };
    // `Park` sleeps when there is nothing to do. The default spins on a core of its own.
    Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(join(feed, table));
    Ok(())
}

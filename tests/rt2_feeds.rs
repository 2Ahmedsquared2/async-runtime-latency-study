//! Exchange feeds of `rt2`: parsers on recorded messages, the runner against local servers (`--features rt2-net`).
//!
//! The recordings under `tests/fixtures/feeds` are public market data of 2026-12-23. Book snapshots are cut to the
//! levels near the best price, and the user addresses and hashes in Hyperliquid's trades are zeros. The expected values
//! were worked out from the same files by a separate Python script.
#![cfg(feature = "rt2-net")]

#[path = "common/mock.rs"]
mod mock;

use async_runtime_latency::rt2::feeds::{run, Adapter, BinanceUs, Book, Coinbase, Event, FeedError, Hyperliquid, Kraken, Num, Output, Side, Timing, Trade};
use async_runtime_latency::rt2::tls::TlsConfig;
use async_runtime_latency::rt2::{join_all, spawn, Config, Idle, Runtime, Shutdown};
use mock::{accept_ws, frame, read_frame, read_request, serve_forever, text};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

const COINBASE: &str = include_str!("fixtures/feeds/coinbase.jsonl");
const KRAKEN: &str = include_str!("fixtures/feeds/kraken.jsonl");
const BINANCE: &str = include_str!("fixtures/feeds/binance_us.jsonl");
const BINANCE_SNAPSHOT: &str = include_str!("fixtures/feeds/binance_us_snapshot.json");
const HYPERLIQUID: &str = include_str!("fixtures/feeds/hyperliquid.jsonl");

fn n(s: &str) -> Num {
    Num::parse(s).unwrap()
}

fn coinbase() -> Coinbase {
    Coinbase::new(&["BTC-USD", "ETH-USD"])
}
fn kraken() -> Kraken {
    Kraken::new(&["BTC/USD", "ETH/USD"])
}
fn binance() -> BinanceUs {
    BinanceUs::new(&["BTCUSDT"])
}
fn hyperliquid() -> Hyperliquid {
    Hyperliquid::new(&["BTC", "ETH"])
}

type Make = Box<dyn Fn() -> Box<dyn Adapter>>;

/// Every adapter with its recording.
fn recordings() -> Vec<(Make, &'static str)> {
    vec![
        (Box::new(|| Box::new(coinbase())), COINBASE),
        (Box::new(|| Box::new(kraken())), KRAKEN),
        (Box::new(|| Box::new(binance())), BINANCE),
        (Box::new(|| Box::new(hyperliquid())), HYPERLIQUID),
    ]
}

fn read_all<'a>(a: &mut dyn Adapter, lines: impl IntoIterator<Item = &'a str>, out: &mut Output) -> Result<(), FeedError> {
    lines.into_iter().try_for_each(|l| a.read(l, out))
}

fn opened(a: &mut dyn Adapter) -> Output {
    a.opened();
    Output::new(a.symbols().len())
}

/// Best bid and ask as `price x quantity`.
fn top(b: &Book) -> String {
    let side = |l: Option<async_runtime_latency::rt2::feeds::Level>| l.map_or("-".into(), |l| format!("{} x {}", l.price, l.qty));
    format!("{} / {}", side(b.best_bid()), side(b.best_ask()))
}

// ---- numbers ----

#[test]
fn numbers_are_exact() {
    for (s, shown) in [("0", "0"), ("0.1", "0.1"), ("47041.88", "47041.88"), ("100", "100"), ("0.00000003", "0.00000003"), ("46969.78000000", "46969.78"), ("0.000000000001", "0.000000000001"), ("007.50", "7.5"), ("999999999999999999999999", "999999999999999999999999"), ("1.0000000000010000", "1.000000000001")] {
        assert_eq!(n(s).to_string(), shown);
    }
    for bad in ["", ".", ".5", "5.", "-1", "+1", "1e5", "1,5", " 1", "1 ", "NaN", "0x1", "1.2.3", "1.0000000000001", "9999999999999999999999999", "\u{661}"] {
        assert_eq!(Num::parse(bad), None, "{bad:?}");
    }
    assert!(n("9.99") < n("10") && n("0.1") < n("0.11"));
    assert!((n("47041.88").to_f64() - 47041.88).abs() < 1e-9);
}

// ---- recorded messages ----

#[test]
fn coinbase_recording() {
    let mut a = coinbase();
    let mut out = opened(&mut a);
    read_all(&mut a, COINBASE.lines(), &mut out).unwrap();
    assert_eq!(top(&out.books[0]), "46903.94 x 0.75918459 / 46903.95 x 0.00910629");
    assert_eq!(top(&out.books[1]), "1514.2 x 0.00092794 / 1514.21 x 2.36504765");
    assert_eq!((out.books[0].bids().count(), out.books[0].asks().count()), (63, 69));
    assert_eq!((out.books[1].bids().count(), out.books[1].asks().count()), (61, 45));
    assert_eq!(out.trades.len(), 24, "the trades of the snapshot are history");
    // `side` is SELL and means the maker, so a buyer took.
    let first = Trade { symbol: 0, price: n("46903.46"), qty: n("0.00689499"), taker: Side::Buy, id: 1_199_510_945, time_ns: 1_798_067_090_818_545_000 };
    assert_eq!(out.trades[0], first);
    assert_eq!(out.trades.iter().filter(|t| t.taker == Side::Sell).count(), 3, "3 of them say BUY");
    for s in 0..2 {
        assert!(out.trades.iter().filter(|t| t.symbol == s).is_sorted_by_key(|t| t.id), "trades come oldest first");
    }
}

#[test]
fn kraken_recording_passes_every_checksum() {
    let mut a = kraken();
    let mut out = opened(&mut a);
    read_all(&mut a, KRAKEN.lines(), &mut out).unwrap();
    assert_eq!(top(&out.books[0]), "46905.5 x 0.60885387 / 46905.6 x 0.000625");
    assert_eq!(top(&out.books[1]), "1514.32 x 0.79826597 / 1514.51 x 1.37459242");
    assert!(out.books.iter().all(|b| b.bids().count() == 25 && b.asks().count() == 25));
    assert_eq!(out.trades.len(), 2);
    assert_eq!(out.trades[1], Trade { symbol: 1, price: n("1514.3"), qty: n("0.01346"), taker: Side::Sell, id: 71_393_285, time_ns: 1_798_067_092_183_372_000 });
}

#[test]
fn binance_recording_with_the_snapshot_at_every_possible_place() {
    let lines: Vec<_> = BINANCE.lines().collect();
    let mut fitted = 0;
    for place in 0..=lines.len() {
        let mut a = binance();
        let mut out = opened(&mut a);
        assert_eq!(a.wants_snapshot().unwrap(), (0, "https://api.binance.us/api/v3/depth?symbol=BTCUSDT&limit=1000".into()));
        read_all(&mut a, lines[..place].iter().copied(), &mut out).unwrap();
        assert!(!out.books[0].in_sync());
        a.snapshot(0, BINANCE_SNAPSHOT, &mut out).unwrap();
        assert!(out.books[0].in_sync() && a.wants_snapshot().is_none());
        read_all(&mut a, lines[place..].iter().copied(), &mut out).unwrap();
        assert_eq!(top(&out.books[0]), "46965.29 x 0.02923 / 46965.76 x 0.00004", "snapshot after {place} messages");
        assert_eq!(out.trades.len(), 3);
        fitted += 1;
    }
    assert_eq!(fitted, 64);
}

#[test]
fn hyperliquid_recording() {
    let mut a = hyperliquid();
    let mut out = opened(&mut a);
    read_all(&mut a, HYPERLIQUID.lines(), &mut out).unwrap();
    assert_eq!(top(&out.books[0]), "47031 x 0.00212 / 47032 x 32.32145");
    assert_eq!(top(&out.books[1]), "1519.7 x 0.0099 / 1519.8 x 519.1199");
    assert_eq!(out.trades.len(), 27, "trades from before the first book are history");
    assert_eq!(out.trades[0], Trade { symbol: 0, price: n("47049"), qty: n("0.06116"), taker: Side::Sell, id: 498_786_187_894_139, time_ns: 1_798_067_370_158_000_000 });
}

// ---- gaps ----

#[test]
fn coinbase_notices_a_missing_message_and_needs_a_snapshot() {
    let lines: Vec<_> = COINBASE.lines().collect();
    let mut a = coinbase();
    let mut out = opened(&mut a);
    read_all(&mut a, lines[..40].iter().copied(), &mut out).unwrap();
    assert!(matches!(a.read(lines[41], &mut out), Err(FeedError::Gap { symbol: None, .. })));
    assert!(out.books.iter().all(|b| !b.in_sync() && b.best_bid().is_none()), "an old price must not stay visible");
    // Changes alone do not bring it back, and an old number is ignored.
    read_all(&mut a, lines[42..].iter().copied(), &mut out).unwrap();
    a.read(lines[0], &mut out).unwrap();
    assert!(out.books.iter().all(|b| !b.in_sync()));
    let next = COINBASE.lines().count();
    let snapshot = lines[0].replace("\"sequence_num\":0", &format!("\"sequence_num\":{next}"));
    a.read(&snapshot, &mut out).unwrap();
    assert_eq!(out.books.iter().filter(|b| b.in_sync()).count(), 1);
    let again = a.resubscribe(None);
    assert_eq!(again.len(), 2);
    assert!(again[0].contains("\"unsubscribe\"") && again[1].contains("\"subscribe\"") && again.iter().all(|m| m.contains("level2") && m.contains("ETH-USD")));
}

#[test]
fn kraken_notices_a_missing_or_changed_level_by_the_checksum() {
    let lines: Vec<_> = KRAKEN.lines().collect();
    let updates: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].contains(r#""book","type":"update""#)).collect();
    assert!(updates.len() > 100);
    // Leave out each update once. Far from the best ten a loss may stay unseen, so count.
    let mut seen = 0;
    for skip in &updates {
        let mut a = kraken();
        let mut out = opened(&mut a);
        let r = read_all(&mut a, lines.iter().enumerate().filter(|(i, _)| i != skip).map(|(_, l)| *l), &mut out);
        if let Err(e) = r {
            let FeedError::Gap { symbol: Some(s), .. } = e else { panic!("{e}") };
            assert!(!out.books[s].in_sync() && out.books[1 - s].in_sync(), "only this symbol starts over");
            seen += 1;
        }
    }
    assert!(seen * 10 > updates.len() * 6, "{seen} of {} missing updates noticed", updates.len());
    // One digit of the best bid's quantity.
    let snapshot = lines.iter().find(|l| l.contains(r#""book","type":"snapshot""#)).unwrap();
    let at = snapshot.find("\"qty\":").unwrap() + 8;
    let digit = if &snapshot[at..=at] == "1" { "2" } else { "1" };
    let wrong = format!("{}{digit}{}", &snapshot[..at], &snapshot[at + 1..]);
    let mut a = kraken();
    let mut out = opened(&mut a);
    assert!(matches!(a.read(&wrong, &mut out), Err(FeedError::Gap { .. })));
}

#[test]
fn binance_notices_a_missing_change_and_an_old_snapshot() {
    let depth: Vec<_> = BINANCE.lines().filter(|l| l.contains("@depth")).collect();
    let mut a = binance();
    let mut out = opened(&mut a);
    a.snapshot(0, BINANCE_SNAPSHOT, &mut out).unwrap();
    read_all(&mut a, depth[..20].iter().copied(), &mut out).unwrap();
    let e = a.read(depth[21], &mut out).unwrap_err();
    assert!(matches!(e, FeedError::Gap { symbol: Some(0), .. }) && !out.books[0].in_sync());
    assert!(a.resubscribe(Some(0)).is_empty());
    assert!(a.wants_snapshot().is_some());
    // The old snapshot ends before what the stream has kept since: it is not used, and another one is wanted.
    a.read(depth[22], &mut out).unwrap();
    a.snapshot(0, BINANCE_SNAPSHOT, &mut out).unwrap();
    assert!(!out.books[0].in_sync() && a.wants_snapshot().is_some());
}

#[test]
fn binance_skips_changes_that_the_snapshot_contains() {
    let change = |first: u64, last: u64, qty: &str| {
        format!(r#"{{"stream":"btcusdt@depth@100ms","data":{{"e":"depthUpdate","E":1,"s":"BTCUSDT","U":{first},"u":{last},"b":[["10","{qty}"]],"a":[]}}}}"#)
    };
    let snapshot = r#"{"lastUpdateId":10,"bids":[["10","5"]],"asks":[]}"#;
    // The old change comes before the snapshot, or after it.
    for before in [true, false] {
        let mut a = binance();
        let mut out = opened(&mut a);
        if before {
            a.read(&change(8, 10, "1"), &mut out).unwrap();
        }
        a.snapshot(0, snapshot, &mut out).unwrap();
        if !before {
            a.read(&change(8, 10, "1"), &mut out).unwrap();
        }
        assert_eq!(top(&out.books[0]), "10 x 5 / -", "before: {before}");
        // One that began before the snapshot and ends after it counts.
        a.read(&change(9, 11, "2"), &mut out).unwrap();
        assert_eq!(top(&out.books[0]), "10 x 2 / -");
    }
}

#[test]
fn hyperliquid_ignores_a_book_that_is_older_than_the_last() {
    let book = |time: u64, bid: &str| format!(r#"{{"channel":"bbo","data":{{"coin":"BTC","time":{time},"bbo":[{{"px":"{bid}","sz":"1","n":1}},null]}}}}"#);
    let mut a = hyperliquid();
    let mut out = opened(&mut a);
    a.read(&book(5, "10"), &mut out).unwrap();
    a.read(&book(4, "9"), &mut out).unwrap();
    assert_eq!(top(&out.books[0]), "10 x 1 / -", "a side can be empty");
    a.read(&book(6, "11"), &mut out).unwrap();
    assert_eq!(top(&out.books[0]), "11 x 1 / -");
}

// ---- bad messages ----

#[test]
fn a_message_cut_anywhere_is_an_error_and_never_a_panic() {
    for (make, lines) in recordings() {
        let mut last = "";
        for l in lines.lines() {
            // One message of each kind is enough.
            let kind = &l[..l.len().min(30)];
            if kind == last || l.len() > 6_000 {
                continue;
            }
            last = kind;
            for cut in 0..l.len() {
                let mut a = make();
                let mut out = opened(&mut *a);
                assert!(matches!(a.read(&l[..cut], &mut out), Err(FeedError::Malformed(_))), "{}: {}", a.name(), &l[..cut]);
            }
        }
    }
}

#[test]
fn no_changed_byte_makes_a_parser_panic() {
    // A fixed sequence (xorshift), so a failure can be repeated.
    let mut r = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |below: usize| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        usize::try_from(r % u64::try_from(below).unwrap()).unwrap()
    };
    let swaps = b"0123456789.-e\"{}[],:nulltrue \\x";
    for (make, lines) in recordings() {
        let lines: Vec<_> = lines.lines().filter(|l| l.len() < 6_000).collect();
        let mut refused = 0;
        for _ in 0..20_000 {
            let mut m = lines[next(lines.len())].as_bytes().to_vec();
            for _ in 0..=next(3) {
                let i = next(m.len());
                m[i] = swaps[next(swaps.len())];
            }
            let mut a = make();
            let mut out = opened(&mut *a);
            refused += usize::from(a.read(std::str::from_utf8(&m).unwrap(), &mut out).is_err());
        }
        assert!(refused > 5_000, "{}: {refused}", make().name());
    }
}

#[test]
fn values_that_make_no_sense_are_refused() {
    let cb = |side: &str, price: &str, qty: &str| {
        format!(r#"{{"channel":"l2_data","sequence_num":0,"events":[{{"type":"snapshot","product_id":"BTC-USD","updates":[{{"side":"{side}","price_level":{price},"new_quantity":{qty}}}]}}]}}"#)
    };
    let mut out = opened(&mut coinbase());
    coinbase().read(&cb("bid", "\"1\"", "\"1\""), &mut out).unwrap();
    for bad in [cb("bid", "\"-1\"", "\"1\""), cb("bid", "\"1e400\"", "\"1\""), cb("bid", "\"\"", "\"1\""), cb("bid", "1", "\"1\""), cb("bid", "\"1\"", "null"), cb("buy", "\"1\"", "\"1\"")] {
        assert!(matches!(coinbase().read(&bad, &mut out), Err(FeedError::Malformed(_))), "{bad}");
    }
    for (make, bad) in [
        (Box::new(|| Box::new(coinbase()) as Box<dyn Adapter>) as Make, r#"{"channel":"heartbeats"}"#),
        (Box::new(|| Box::new(coinbase())), r#"{"channel":"l2_data","sequence_num":-1,"events":[]}"#),
        (Box::new(|| Box::new(coinbase())), r#"{"channel":"l2_data","sequence_num":1,"events":[{"type":"new","product_id":"BTC-USD","updates":[]}]}"#),
        (Box::new(|| Box::new(kraken())), r#"{"channel":"book","type":"snapshot","data":[{"symbol":"BTC/USD","bids":[],"asks":[]}]}"#),
        (Box::new(|| Box::new(kraken())), r#"{"channel":"book","type":"snapshot","data":[{"symbol":"BTC/USD","bids":[{"price":-1.0,"qty":1.0}],"asks":[],"checksum":0}]}"#),
        (Box::new(|| Box::new(kraken())), r#"{"channel":"trade","type":"update","data":[{"symbol":"BTC/USD","side":"up","price":1.0,"qty":1.0,"trade_id":1,"timestamp":"2026-12-23T23:04:52Z"}]}"#),
        (Box::new(|| Box::new(kraken())), "[]"),
        (Box::new(|| Box::new(binance())), r#"{"stream":"btcusdt@depth@100ms","data":{"s":"BTCUSDT","U":"1","u":2,"b":[],"a":[]}}"#),
        (Box::new(|| Box::new(binance())), r#"{"stream":"btcusdt@trade","data":{"s":"BTCUSDT","t":1,"p":"1","q":"1","T":18446744073709551615,"m":true}}"#),
        (Box::new(|| Box::new(hyperliquid())), r#"{"channel":"bbo","data":{"coin":"BTC","time":1,"bbo":[null]}}"#),
        (Box::new(|| Box::new(hyperliquid())), r#"{"channel":"bbo","data":null}"#),
    ] {
        let mut a = make();
        let mut out = opened(&mut *a);
        assert!(matches!(a.read(bad, &mut out), Err(FeedError::Malformed(_))), "{}: {bad}", a.name());
    }
}

#[test]
fn a_refused_request_is_reported_as_one() {
    for (mut a, m) in [
        (Box::new(coinbase()) as Box<dyn Adapter>, r#"{"type":"error","message":"authentication failure"}"#),
        (Box::new(kraken()), r#"{"error":"Currency pair not supported NOPE/USD","method":"subscribe","success":false,"symbol":"NOPE/USD","time_in":"2026-12-23T23:04:50.900742Z","time_out":"2026-12-23T23:04:50.900763Z"}"#),
        (Box::new(binance()), r#"{"error":{"code":2,"msg":"Invalid request"},"id":1}"#),
        (Box::new(hyperliquid()), r#"{"channel":"error","data":"Error parsing JSON into valid websocket request"}"#),
    ] {
        let mut out = opened(&mut *a);
        assert!(matches!(a.read(m, &mut out), Err(FeedError::Rejected(_))), "{}", a.name());
    }
}

#[test]
fn other_symbols_and_unknown_channels_are_skipped() {
    for (make, lines) in recordings() {
        let mut a = make();
        let mut out = opened(&mut *a);
        let other = lines.replace("BTC", "XYZ").replace("ETH", "XYZ").replace("btc", "xyz");
        read_all(&mut *a, other.lines(), &mut out).unwrap();
        assert!(out.trades.is_empty() && out.changed.is_empty(), "{}", a.name());
        let mut a = make();
        read_all(&mut *a, [r#"{"channel":"something new","sequence_num":0,"stream":"x@y","data":{},"events":[]}"#], &mut out).unwrap();
    }
}

// ---- the runner against local servers ----

/// What a feed reported, one line each.
type Log = Rc<RefCell<Vec<String>>>;

fn note(log: &Log, e: &Event) {
    log.borrow_mut().push(match e {
        Event::Connected => "connected".into(),
        Event::Disconnected(why) => format!("disconnected: {why}"),
        Event::Gap { symbol, why } => format!("gap {symbol:?}: {why}"),
        Event::Book { symbol, book } => format!("book {symbol}: {}", top(book)),
        Event::Trade(t) => format!("trade {}: {} x {}", t.symbol, t.price, t.qty),
    });
}

/// Fast enough for a test.
fn timing() -> Timing {
    Timing { silence: Duration::from_secs(20), book_silence: Duration::from_secs(20), ping: 50 * MS, retry: (2 * MS, 20 * MS), max_gaps: 5 }
}

/// Run the feed until `enough` events were reported, in every idle mode, and give the log to `check`.
fn follow<A: Adapter + 'static>(timing: Timing, enough: usize, make: impl Fn() -> A + Copy + Send + 'static, check: impl Fn(&[String]) + Copy + Send + 'static) {
    for idle in [Idle::NeverPark, Idle::Park] {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let log = Log::default();
            let stop = Shutdown::new();
            let a = make();
            Runtime::with_config(Config { idle, ..Config::default() }).block_on(run(a, &TlsConfig::new(), timing, &stop, |e| {
                note(&log, &e);
                if log.borrow().len() >= enough {
                    stop.trigger();
                }
            }));
            check(&log.borrow());
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(60)).expect("feed test failed or timed out");
    }
}

fn hl_book(time: u64, bid: &str) -> Vec<u8> {
    text(&format!(r#"{{"channel":"bbo","data":{{"coin":"BTC","time":{time},"bbo":[{{"px":"{bid}","sz":"1","n":1}},{{"px":"20","sz":"2","n":1}}]}}}}"#))
}

/// Coinbase messages for one symbol.
fn cb(number: u64, kind: &str, bid: &str) -> Vec<u8> {
    text(&format!(
        r#"{{"channel":"l2_data","timestamp":"2026-12-23T22:47:03Z","sequence_num":{number},"events":[{{"type":"{kind}","product_id":"BTC-USD","updates":[{{"side":"bid","event_time":"","price_level":"{bid}","new_quantity":"1"}}]}}]}}"#
    ))
}

fn until_closed(s: &mut dyn mock::Stream) {
    while read_frame(s).is_some_and(|f| f.0 != 0x88) {}
}

fn requests(s: &mut dyn mock::Stream, n: usize) -> Vec<String> {
    let mut v = Vec::new();
    while v.len() < n {
        let (first, payload) = read_frame(s).expect("the feed left");
        if first == 0x81 {
            v.push(String::from_utf8(payload).unwrap());
        }
    }
    v
}

#[test]
fn a_dropped_connection_is_opened_and_subscribed_again() {
    let port = serve_forever(|i, mut s| {
        accept_ws(&mut s);
        let subscribed = requests(&mut s, 2);
        assert_eq!(subscribed[0], r#"{"method":"subscribe","subscription":{"coin":"BTC","type":"bbo"}}"#);
        assert!(subscribed[1].contains("trades"));
        // Cut in the middle of a frame, and the frames before it in small pieces.
        let all = [hl_book(1, &format!("{}", 10 + i % 2)), hl_book(2, "12")[..30].to_vec()].concat();
        for piece in all.chunks(7) {
            s.write_all(piece).unwrap();
            std::thread::sleep(MS / 10);
        }
        if i % 2 == 1 {
            until_closed(&mut s);
        }
    });
    follow(
        timing(),
        5,
        move || Hyperliquid::at(&format!("ws://127.0.0.1:{port}/ws"), &["BTC"]),
        |log| {
            assert_eq!(log[..2], ["connected", "book 0: 10 x 1 / 20 x 2"]);
            // A reset, if a ping of ours was still unread there.
            assert!(log[2].starts_with("disconnected: connection: ended without") || log[2].contains("reset by peer"), "{log:?}");
            assert_eq!(log[3..], ["connected", "book 0: 11 x 1 / 20 x 2"]);
        },
    );
}

#[test]
fn a_book_of_the_last_connection_takes_no_changes_of_the_next() {
    let port = serve_forever(|i, mut s| {
        accept_ws(&mut s);
        assert_eq!(requests(&mut s, 3).len(), 3);
        if i % 2 == 0 {
            s.write_all(&cb(0, "snapshot", "10")).unwrap();
            return;
        }
        s.write_all(&[cb(0, "update", "11"), cb(1, "snapshot", "20")].concat()).unwrap();
        until_closed(&mut s);
    });
    follow(
        timing(),
        5,
        move || Coinbase::at(&format!("ws://127.0.0.1:{port}"), &["BTC-USD"]),
        |log| {
            assert_eq!(log[..2], ["connected", "book 0: 10 x 1 / -"]);
            assert!(log[2].starts_with("disconnected"), "{log:?}");
            assert_eq!(log[3..], ["connected", "book 0: 20 x 1 / -"]);
        },
    );
}

#[test]
fn a_gap_empties_the_book_and_asks_for_a_new_snapshot() {
    let port = serve_forever(|_, mut s| {
        accept_ws(&mut s);
        assert_eq!(requests(&mut s, 3).len(), 3);
        s.write_all(&[cb(0, "snapshot", "10"), cb(1, "update", "11"), cb(3, "update", "13"), cb(4, "update", "14")].concat()).unwrap();
        let again = requests(&mut s, 2);
        assert!(again[0].contains("unsubscribe") && again[1].contains(r#""type":"subscribe""#), "{again:?}");
        s.write_all(&[cb(5, "update", "15"), cb(6, "snapshot", "16")].concat()).unwrap();
        until_closed(&mut s);
    });
    follow(
        timing(),
        5,
        move || Coinbase::at(&format!("ws://127.0.0.1:{port}"), &["BTC-USD"]),
        |log| assert_eq!(log, ["connected", "book 0: 10 x 1 / -", "book 0: 11 x 1 / -", "gap None: message 3 after 1", "book 0: 16 x 1 / -"]),
    );
}

#[test]
fn a_connection_that_only_brings_gaps_is_given_up() {
    let port = serve_forever(|_, mut s| {
        accept_ws(&mut s);
        for i in 0..20 {
            let _ = s.write_all(&cb(i * 2, "snapshot", "10"));
        }
        until_closed(&mut s);
    });
    follow(
        Timing { max_gaps: 2, ..timing() },
        5,
        move || Coinbase::at(&format!("ws://127.0.0.1:{port}"), &["BTC-USD"]),
        |log| {
            assert!(log[2].starts_with("gap") && log[3].starts_with("gap") || log.iter().filter(|l| l.starts_with("gap")).count() == 2, "{log:?}");
            assert!(log.iter().any(|l| l.starts_with("disconnected: 3 gaps within a minute")), "{log:?}");
        },
    );
}

#[test]
fn a_silent_connection_is_stale() {
    let port = serve_forever(|_, mut s| {
        accept_ws(&mut s);
        s.write_all(&hl_book(1, "10")).unwrap();
        // Still open and still reading, but nothing comes any more, not even a pong.
        until_closed(&mut s);
    });
    follow(
        Timing { silence: 80 * MS, ..timing() },
        4,
        move || Hyperliquid::at(&format!("ws://127.0.0.1:{port}/"), &["BTC"]),
        |log| assert!(log[2].starts_with("disconnected: stale: nothing for ") && log[3] == "connected", "{log:?}"),
    );
}

#[test]
fn a_connection_that_answers_pings_lives_and_a_book_without_changes_is_stale() {
    let port = serve_forever(|_, mut s| {
        accept_ws(&mut s);
        s.write_all(&hl_book(1, "10")).unwrap();
        let mut subscribed = 0;
        while let Some((first, m)) = read_frame(&mut s) {
            let m = String::from_utf8_lossy(&m).into_owned();
            if first == 0x81 && m.contains("ping") {
                s.write_all(&text(r#"{"channel":"pong"}"#)).unwrap();
            }
            subscribed += usize::from(m.contains(r#""subscribe""#));
            // The second time for `bbo`: the feed asks again.
            if subscribed == 3 {
                subscribed = 0;
                s.write_all(&hl_book(2, "11")).unwrap();
            }
        }
    });
    follow(
        Timing { silence: 300 * MS, book_silence: 600 * MS, ping: 50 * MS, ..timing() },
        4,
        move || Hyperliquid::at(&format!("ws://127.0.0.1:{port}/"), &["BTC"]),
        |log| {
            assert!(log[2].starts_with("gap Some(0): stale: no change of BTC for "), "{log:?}");
            assert_eq!(log[3], "book 0: 11 x 1 / 20 x 2");
        },
    );
}

#[test]
fn binance_fetches_snapshots_until_one_fits() {
    let depth = |first: u64, last: u64, bid: &str| {
        text(&format!(r#"{{"stream":"btcusdt@depth@100ms","data":{{"e":"depthUpdate","E":1,"s":"BTCUSDT","U":{first},"u":{last},"b":[["{bid}","1"]],"a":[]}}}}"#))
    };
    let stream = serve_forever(move |_, mut s| {
        let r = accept_ws(&mut s);
        assert!(r.starts_with("GET /stream?streams=btcusdt@depth@100ms/btcusdt@trade HTTP/1.1\r\n"), "{r}");
        s.write_all(&[depth(100, 105, "10"), depth(106, 110, "11")].concat()).unwrap();
        until_closed(&mut s);
    });
    // Each connection of the feed asks at least three times: too early, busy, fine.
    let rest = serve_forever(|i, mut s| {
        let r = read_request(&mut s);
        assert!(r.starts_with("GET /api/v3/depth?symbol=BTCUSDT&limit=1000 HTTP/1.1\r\n"), "{r}");
        std::thread::sleep(20 * MS);
        let (status, last) = [("200 OK", 50), ("429 Too Many Requests", 107), ("200 OK", 107)][i % 3];
        let body = format!(r#"{{"lastUpdateId":{last},"bids":[["9","1"],["10.5","1"]],"asks":[["12","3"]]}}"#);
        s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
    });
    follow(
        timing(),
        2,
        move || BinanceUs::at(&format!("ws://127.0.0.1:{stream}"), &format!("http://127.0.0.1:{rest}"), &["btcusdt"]),
        // 105 is in the snapshot already, 110 is not.
        |log| assert_eq!(log, ["connected", "book 0: 11 x 1 / 12 x 3"]),
    );
}

#[test]
fn malformed_and_oversized_messages_start_the_connection_over() {
    for (bad, why) in [
        (text("{\"channel\":\"bbo\",\"data\":{\"coin\":\"BT"), "malformed message"),
        (frame(0x81, &vec![b' '; (4 << 20) + 1]), "message of 4194305 bytes"),
        (text(r#"{"channel":"error","data":"no"}"#), "rejected"),
        (frame(0x81, &[0xff]), "protocol error"),
        (frame(0x88, &1001u16.to_be_bytes()), "closed by the exchange"),
    ] {
        let port = serve_forever(move |_, mut s| {
            accept_ws(&mut s);
            let _ = s.write_all(&[hl_book(1, "10"), bad.clone()].concat());
            until_closed(&mut s);
        });
        follow(
            timing(),
            4,
            move || Hyperliquid::at(&format!("ws://127.0.0.1:{port}/"), &["BTC"]),
            move |log| {
                assert!(log[2].starts_with(&format!("disconnected: {why}")), "{log:?}");
                assert_eq!(log[3], "connected");
            },
        );
    }
}

#[test]
fn a_stop_closes_the_connection_in_order_and_ends_a_wait_for_the_next_try() {
    let (tx, rx) = std::sync::mpsc::channel();
    let port = serve_forever(move |_, mut s| {
        accept_ws(&mut s);
        s.write_all(&hl_book(1, "10")).unwrap();
        let last = std::iter::from_fn(|| read_frame(&mut s)).last();
        // An error means that the test has failed already.
        let _ = tx.send(last);
    });
    follow(timing(), 2, move || Hyperliquid::at(&format!("ws://127.0.0.1:{port}/"), &["BTC"]), |log| assert_eq!(log.len(), 2));
    for _ in 0..2 {
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), Some((0x88, 1000u16.to_be_bytes().to_vec())));
    }
    // Nobody listens here, and the next try is an hour away.
    let hour = Duration::from_secs(3600);
    let t = Instant::now();
    follow(Timing { retry: (hour, hour), ..timing() }, 1, || Hyperliquid::at("ws://127.0.0.1:1/", &["BTC"]), |log| assert!(log[0].starts_with("disconnected"), "{log:?}"));
    assert!(t.elapsed() < Duration::from_secs(30));
}

#[test]
fn four_exchanges_share_one_core_and_one_failure_stays_alone() {
    let play = |lines: &'static str| {
        serve_forever(move |_, mut s| {
            accept_ws(&mut s);
            for l in lines.lines() {
                s.write_all(&text(l)).unwrap();
            }
            until_closed(&mut s);
        })
    };
    let (c, k, h, b) = (play(COINBASE), play(KRAKEN), play(HYPERLIQUID), play(BINANCE));
    let rest = serve_forever(|_, mut s| {
        read_request(&mut s);
        s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{BINANCE_SNAPSHOT}", BINANCE_SNAPSHOT.len()).as_bytes()).unwrap();
    });
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async move {
            let stop = Shutdown::new();
            let last: Rc<RefCell<std::collections::BTreeMap<(&'static str, usize), String>>> = Rc::default();
            let want: Vec<((&'static str, usize), &'static str)> = vec![
                (("coinbase", 0), "46903.94 x 0.75918459 / 46903.95 x 0.00910629"),
                (("coinbase", 1), "1514.2 x 0.00092794 / 1514.21 x 2.36504765"),
                (("kraken", 0), "46905.5 x 0.60885387 / 46905.6 x 0.000625"),
                (("kraken", 1), "1514.32 x 0.79826597 / 1514.51 x 1.37459242"),
                (("binance.us", 0), "46965.29 x 0.02923 / 46965.76 x 0.00004"),
                (("hyperliquid", 0), "47031 x 0.00212 / 47032 x 32.32145"),
                (("hyperliquid", 1), "1519.7 x 0.0099 / 1519.8 x 519.1199"),
            ];
            let mut tasks = Vec::new();
            let at = |p: u16| format!("ws://127.0.0.1:{p}");
            let mut start = |a: Box<dyn Adapter>| {
                let (stop, last, want) = (stop.clone(), last.clone(), want.clone());
                tasks.push(spawn(async move {
                    let name = a.name();
                    run(a, &TlsConfig::new(), timing(), &stop, |e| {
                        if let Event::Book { symbol, book } = e {
                            last.borrow_mut().insert((name, symbol), top(book));
                            if want.iter().all(|(k, v)| last.borrow().get(k).is_some_and(|l| l == v)) {
                                stop.trigger();
                            }
                        }
                    })
                    .await;
                }));
            };
            start(Box::new(Coinbase::at(&at(c), &["BTC-USD", "ETH-USD"])));
            start(Box::new(Kraken::at(&at(k), &["BTC/USD", "ETH/USD"])));
            start(Box::new(BinanceUs::at(&at(b), &format!("http://127.0.0.1:{rest}"), &["BTCUSDT"])));
            start(Box::new(Hyperliquid::at(&at(h), &["BTC", "ETH"])));
            // An exchange that is down all the time.
            start(Box::new(Hyperliquid::at("ws://127.0.0.1:1", &["SOL"])));
            join_all(tasks).await;
        });
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(60)).expect("not every book reached its last state");
}

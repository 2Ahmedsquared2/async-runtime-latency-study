//! `examples/rt2_feeds`: its reading of Kraken's messages, on a recording, and its connection, against servers on this
//! machine that fail the way a feed can (`--features rt2-full`, no network).
//!
//! `fixtures/feeds/kraken.jsonl` is public market data of 2026-12-23. What the book must be at its end, and every
//! checksum of a book made by hand here, were worked out by a separate Python script with `zlib` and with the numbers
//! kept as text.
//!
//! Lower limits on times are exact: they start at the server's clock before the client can know of the failure. Upper
//! limits are generous, because the machine may be busy.
#![cfg(feature = "rt2-full")]

#[allow(dead_code)]
#[path = "../examples/rt2_feeds/main.rs"]
mod feeds;
#[path = "common/lib_servers.rs"]
mod servers;

use async_runtime_latency::rt2::{join, yield_now, Config, Idle, Resolver, Runtime, Shutdown};
use feeds::book::{Num, Side, Trade};
use feeds::feed::{self, Event, Limits, Setup, Target};
use feeds::kraken::{utc_ns, Crc32, Error, Gap, Kraken};
use serde_json::{json, Value};
use servers::{
    client_frame, client_tls, frame, frame_head, modes, small_buffers, with_timeout, ws_handshake, Conn, CLOSE, PING,
    PONG, TEXT,
};
use std::cell::Cell;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

const RECORDING: &str = include_str!("fixtures/feeds/kraken.jsonl");
const SYMBOLS: [&str; 2] = ["BTC/USD", "ETH/USD"];
const HEARTBEAT: &str = r#"{"channel":"heartbeat"}"#;

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn n(s: &str) -> Num {
    Num::parse(s).unwrap_or_else(|| panic!("{s} is a number"))
}

/// An event as one line, so that a whole run can be compared.
fn line(e: &Event) -> String {
    match e {
        Event::Connected => "connected".into(),
        Event::Disconnected(why) => format!("disconnected: {why}"),
        Event::Gap(Gap { symbol, why }) => format!("gap {}: {why}", SYMBOLS[*symbol]),
        Event::Refused { symbol, why } => format!("refused {}: {why}", SYMBOLS[*symbol]),
        Event::TradesRefused { symbol, why } => format!("no trades of {}: {why}", SYMBOLS[*symbol]),
        Event::Book { symbol, book } => {
            let side = |l: Option<feeds::book::Level>| l.map_or("-".into(), |l| format!("{} x {}", l.price, l.qty));
            format!("book {} {} / {}", SYMBOLS[*symbol], side(book.best_bid()), side(book.best_ask()))
        }
        Event::Trade(t) => format!("trade {} {:?} {} x {} #{}", SYMBOLS[t.symbol], t.taker, t.price, t.qty, t.id),
    }
}

fn kraken() -> Kraken {
    Kraken::new(&SYMBOLS)
}

/// Reads one message and gives what it reported.
fn read(k: &mut Kraken, text: &str) -> Result<(Vec<String>, Vec<Gap>), Error> {
    let mut log = Vec::new();
    let gaps = k.read(text, &mut |e| log.push(line(&e)))?;
    Ok((log, gaps))
}

/// A book message. Levels are price and quantity.
fn book(kind: &str, symbol: &str, bids: &[(&str, &str)], asks: &[(&str, &str)], checksum: u32) -> String {
    let side = |levels: &[(&str, &str)]| {
        let all: Vec<_> = levels.iter().map(|(p, q)| format!(r#"{{"price":{p},"qty":{q}}}"#)).collect();
        all.join(",")
    };
    format!(
        r#"{{"channel":"book","type":"{kind}","data":[{{"symbol":"{symbol}","bids":[{}],"asks":[{}],"checksum":{checksum}}}]}}"#,
        side(bids),
        side(asks)
    )
}

// Books made by hand, each with its checksum from the Python script.
const ONE_EACH: u32 = 1_105_001_747;
const BID_GONE: u32 = 315_021_361;
const EMPTY: u32 = 0;
const REFILLED: u32 = 1_816_740_883;

/// Bid 100.5 x 1, ask 101.5 x 2.
fn one_each(symbol: &str) -> String {
    book("snapshot", symbol, &[("100.5", "1.00")], &[("101.5", "2.00")], ONE_EACH)
}

/// After `one_each`: the bid is gone.
fn bid_gone(symbol: &str) -> String {
    book("update", symbol, &[("100.5", "0.00")], &[], BID_GONE)
}

/// Bid 99.5 x 3, ask 102 x 0.5.
fn refilled(symbol: &str) -> String {
    book("snapshot", symbol, &[("99.5", "3.00")], &[("102.0", "0.50")], REFILLED)
}

// ---- numbers, times, the checksum ----

#[test]
fn numbers_are_exact() {
    for (s, shown) in [
        ("0", "0"),
        ("0.1", "0.1"),
        ("100", "100"),
        ("0.00000003", "0.00000003"),
        ("46969.78000000", "46969.78"),
        ("0.000000000001", "0.000000000001"),
        ("007.50", "7.5"),
        ("90071992547409.93", "90071992547409.93"),
        ("999999999999999999999999", "999999999999999999999999"),
        ("1.0000000000010000", "1.000000000001"),
    ] {
        assert_eq!(n(s).to_string(), shown);
    }
    for bad in [
        "",
        ".",
        ".5",
        "5.",
        "-1",
        "+1",
        "1e5",
        "1,5",
        " 1",
        "1 ",
        "NaN",
        "0x1",
        "1.2.3",
        "1.0000000000001",
        "9999999999999999999999999",
        "\u{661}",
    ] {
        assert_eq!(Num::parse(bad), None, "{bad:?}");
    }
    assert!(n("9.99") < n("10") && n("0.1") < n("0.11"));
}

#[test]
fn times_are_ns_since_1970() {
    assert_eq!(utc_ns("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(utc_ns("2000-02-29T12:00:00.5Z"), Some(951_825_600_500_000_000));
    assert_eq!(utc_ns("2026-12-23T22:47:02.664837Z"), Some(1_798_066_022_664_837_000));
    assert_eq!(utc_ns("2026-12-23T22:47:03.265442821Z"), Some(1_798_066_023_265_442_821));
    for bad in [
        "",
        "2026-12-23",
        "2026-12-23T22:47:02",
        "2026-12-23T22:47:02.Z",
        "2026-13-23T22:47:02Z",
        "2026-12-23T22:47:02+01:00",
        "2026-12-23T2x:47:02Z",
        "2026-12-23T22:47:02.1234567890Z",
        "2555-01-01T00:00:00Z",
        "1969-12-31T23:59:59Z",
        "\u{e4}026-12-23T22:47:02Z",
    ] {
        assert_eq!(utc_ns(bad), None, "{bad}");
    }
}

#[test]
fn the_checksum_is_the_crc_32_of_zlib() {
    let mut crc = Crc32::new();
    assert_eq!(crc.value(), 0);
    write!(crc, "1234").unwrap();
    write!(crc, "{}", 56789).unwrap();
    assert_eq!(crc.value(), 0xcbf4_3926);
}

// ---- the recording ----

#[test]
fn the_recording_passes_every_checksum() {
    let mut k = kraken();
    let mut log = Vec::new();
    let mut trades = Vec::<Trade>::new();
    for text in RECORDING.lines() {
        let gaps = k.read(text, &mut |e| {
            log.push(line(&e));
            if let Event::Trade(t) = e {
                trades.push(*t);
            }
        });
        assert_eq!(gaps, Ok(vec![]), "{text}");
    }
    let count = |start: &str| log.iter().filter(|l| l.starts_with(start)).count();
    assert_eq!((count("book BTC/USD"), count("book ETH/USD"), count("trade"), log.len()), (29, 122, 2, 153));
    let last = |start: &str| log.iter().rfind(|l| l.starts_with(start)).unwrap().as_str();
    assert_eq!(last("book BTC/USD"), "book BTC/USD 46905.5 x 0.60885387 / 46905.6 x 0.000625");
    assert_eq!(last("book ETH/USD"), "book ETH/USD 1514.32 x 0.79826597 / 1514.51 x 1.37459242");
    for symbol in 0..2 {
        let b = k.book(symbol);
        assert!(b.in_sync());
        assert_eq!((b.bids().count(), b.asks().count()), (25, 25));
        assert!(b.bids().is_sorted_by(|a, b| a.price > b.price) && b.asks().is_sorted_by(|a, b| a.price < b.price));
    }
    let trade = |price, qty, taker, id, time_ns| Trade { symbol: 1, price: n(price), qty: n(qty), taker, id, time_ns };
    assert_eq!(
        trades[0],
        Trade { time_ns: trades[0].time_ns, ..trade("1514.43", "0.20861619", Side::Buy, 71_393_284, 0) }
    );
    assert_eq!(trades[1], trade("1514.30", "0.01346", Side::Sell, 71_393_285, 1_798_067_092_183_372_000));
}

/// Each update is left out once. The checksum covers the best ten levels, so a loss further away can stay unseen: hence
/// a count.
#[test]
fn a_lost_change_is_noticed_by_the_checksum() {
    let lines: Vec<_> = RECORDING.lines().collect();
    let is_update = |i: &usize| lines[*i].contains(r#""channel":"book","type":"update""#);
    let updates: Vec<usize> = (0..lines.len()).filter(is_update).collect();
    assert_eq!(updates.len(), 149);
    let mut noticed = 0;
    for lost in &updates {
        let mut k = kraken();
        let gap =
            lines.iter().enumerate().filter(|(i, _)| i != lost).find_map(|(_, l)| read(&mut k, l).unwrap().1.pop());
        if let Some(Gap { symbol, .. }) = gap {
            assert!(lines[*lost].contains(SYMBOLS[symbol]), "the gap is in the book that lost a change");
            assert!(!k.book(symbol).in_sync() && k.book(symbol).best_bid().is_none(), "no old price stays visible");
            assert!(k.book(1 - symbol).in_sync(), "the other book goes on");
            noticed += 1;
        }
    }
    println!("{noticed} of {} lost updates noticed", updates.len());
    assert!(noticed * 10 > updates.len() * 6, "{noticed} of {} lost updates noticed", updates.len());
}

// ---- books made by hand ----

#[test]
fn a_zero_quantity_removes_the_price_and_an_emptied_book_fills_again() {
    let mut k = kraken();
    let mut next = |text: String| {
        let (log, gaps) = read(&mut k, &text).unwrap();
        assert_eq!(gaps, [], "{text}");
        assert_eq!(log.len(), 1, "{text}");
        log[0].clone()
    };
    assert_eq!(next(one_each("BTC/USD")), "book BTC/USD 100.5 x 1 / 101.5 x 2");
    assert_eq!(next(bid_gone("BTC/USD")), "book BTC/USD - / 101.5 x 2");
    // The price that is gone, once more, and one that never was.
    let again = [("100.5", "0.00"), ("98.0", "0.00")];
    assert_eq!(next(book("update", "BTC/USD", &again, &[], BID_GONE)), "book BTC/USD - / 101.5 x 2");
    assert_eq!(next(book("update", "BTC/USD", &[], &[("101.5", "0.00")], EMPTY)), "book BTC/USD - / -");
    let (bids, asks) = ([("99.5", "3.00")], [("102.0", "0.50")]);
    assert_eq!(next(book("update", "BTC/USD", &bids, &asks, REFILLED)), "book BTC/USD 99.5 x 3 / 102 x 0.5");
    assert!(k.book(0).in_sync() && !k.book(1).in_sync());
    assert_eq!((k.book(0).bids().count(), k.book(0).asks().count()), (1, 1));
}

/// No f64 holds the two large prices: both would become ...409.92.
#[test]
fn digits_reach_the_book_and_the_checksum_as_they_were_sent() {
    let eleven: Vec<String> = (101..=111).map(|p| format!("{p}.0")).collect();
    let eleven: Vec<(&str, &str)> = eleven.iter().map(|p| (p.as_str(), "1.00")).collect();
    type Levels<'a> = &'a [(&'a str, &'a str)];
    let cases: [(Levels, Levels, u32, &str); 3] = [
        (
            &[("90071992547409.92", "0.30000000")],
            &[("90071992547409.93", "0.10000000")],
            250_472_088,
            "90071992547409.92 x 0.3 / 90071992547409.93 x 0.1",
        ),
        (&[("0.00005000", "7.0")], &[("0.00005100", "12.0")], 469_642_499, "0.00005 x 7 / 0.000051 x 12"),
        // The checksum covers ten of them.
        (&[("100.5", "1.00")], &eleven, 1_796_241_058, "100.5 x 1 / 101 x 1"),
    ];
    for (bids, asks, checksum, top) in cases {
        let (log, gaps) = read(&mut kraken(), &book("snapshot", "ETH/USD", bids, asks, checksum)).unwrap();
        assert_eq!(gaps, []);
        assert_eq!(log, [format!("book ETH/USD {top}")]);
    }
}

#[test]
fn a_wrong_checksum_empties_the_book_until_the_next_snapshot() {
    let mut k = kraken();
    read(&mut k, &one_each("BTC/USD")).unwrap();
    let (log, gaps) = read(&mut k, &book("update", "BTC/USD", &[("100.5", "0.00")], &[], BID_GONE + 1)).unwrap();
    assert_eq!(log, [""; 0], "no event shows a book that is wrong");
    assert_eq!(gaps, [Gap { symbol: 0, why: "checksum of BTC/USD is 315021361, not 315021362".into() }]);
    assert!(!k.book(0).in_sync() && k.book(0).best_ask().is_none());
    assert_eq!(read(&mut k, &bid_gone("BTC/USD")).unwrap(), (vec![], vec![]), "a change is no snapshot");
    assert_eq!(read(&mut k, &refilled("BTC/USD")).unwrap().0, ["book BTC/USD 99.5 x 3 / 102 x 0.5"]);
}

/// The checksum is made of the digits as they were sent, so decimals of an older snapshot would spoil it.
#[test]
fn a_snapshot_with_fewer_decimals_than_the_one_before_is_right() {
    let mut k = kraken();
    let many = book(
        "snapshot",
        "BTC/USD",
        &[("90071992547409.92", "0.30000000")],
        &[("90071992547409.93", "0.10000000")],
        250_472_088,
    );
    for text in [many, one_each("BTC/USD")] {
        let (log, gaps) = read(&mut k, &text).unwrap();
        assert_eq!((log.len(), gaps), (1, vec![]), "{text}");
    }
}

// ---- bad messages ----

#[test]
fn a_bad_message_empties_every_book() {
    let mut k = kraken();
    for symbol in SYMBOLS {
        read(&mut k, &one_each(symbol)).unwrap();
    }
    // Its first level is good, and is in the book when the second one turns out to be bad.
    let bad = book("update", "BTC/USD", &[("99.5", "3.00"), ("99.0", "null")], &[], 0);
    assert!(matches!(read(&mut k, &bad), Err(Error::Malformed(_))));
    for (i, symbol) in SYMBOLS.iter().enumerate() {
        assert!(!k.book(i).in_sync(), "{symbol}");
        assert_eq!((k.book(i).best_bid(), k.book(i).best_ask()), (None, None), "{symbol}");
    }
}

#[test]
fn a_message_cut_anywhere_is_an_error() {
    let mut kinds = Vec::new();
    for l in RECORDING.lines() {
        // One message of each kind is enough.
        let kind = &l[..l.len().min(32)];
        if kinds.contains(&kind) {
            continue;
        }
        kinds.push(kind);
        for cut in 0..l.len() {
            assert!(matches!(read(&mut kraken(), &l[..cut]), Err(Error::Malformed(_))), "{}", &l[..cut]);
        }
    }
    assert!(kinds.len() >= 5, "{kinds:?}");
}

#[test]
fn no_changed_byte_makes_the_reader_panic() {
    // A fixed sequence (xorshift), so a failure can be repeated.
    let mut r = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |below: usize| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        usize::try_from(r % u64::try_from(below).unwrap()).unwrap()
    };
    let with = br#"0123456789.-+eE"{}[],: \x"#;
    let lines: Vec<_> = RECORDING.lines().collect();
    let mut refused = 0;
    for _ in 0..200 {
        let mut k = kraken();
        for l in &lines {
            let mut bytes = l.as_bytes().to_vec();
            let at = next(bytes.len());
            bytes[at] = with[next(with.len())];
            refused += u32::from(read(&mut k, std::str::from_utf8(&bytes).unwrap()).is_err());
        }
    }
    assert!(refused > 1_000, "{refused}");
}

#[test]
fn values_that_make_no_sense_are_refused() {
    let level = |price: &str, qty: &str| book("snapshot", "BTC/USD", &[(price, qty)], &[], 0);
    let trade = |side: &str, time: &str| {
        format!(
            r#"{{"channel":"trade","type":"update","data":[{{"symbol":"BTC/USD","side":"{side}","price":1.0,"qty":1.0,"trade_id":1,"timestamp":"{time}"}}]}}"#
        )
    };
    let now = "2026-12-23T23:04:52Z";
    assert_eq!(read(&mut kraken(), &trade("buy", now)).unwrap().0, ["trade BTC/USD Buy 1 x 1 #1"]);
    for bad in [
        level("-1.0", "1.0"),
        level("1.0", "-1.0"),
        level("1e400", "1.0"),
        level("null", "1.0"),
        level("\"1.0\"", "1.0"),
        trade("up", now),
        trade("buy", "yesterday"),
        book("news", "BTC/USD", &[], &[], 0),
        r#"{"channel":"book","type":"snapshot"}"#.into(),
        r#"{"channel":"book","type":"snapshot","data":[{"symbol":"BTC/USD","bids":[],"asks":[]}]}"#.into(),
        "[]".into(),
        "null".into(),
    ] {
        assert!(matches!(read(&mut kraken(), &bad), Err(Error::Malformed(_))), "{bad}");
    }
    // What goes into a log has a limit, wherever the characters end.
    let long = "\u{e4}".repeat(100_000);
    let Err(Error::Malformed(why)) = read(&mut kraken(), &long) else { panic!("not JSON") };
    assert!(why.len() < 1_000, "{}", why.len());
}

#[test]
fn a_refused_subscription_is_an_error_and_a_refused_unsubscribe_is_not() {
    let refused = |method: &str| {
        format!(
            r#"{{"error":"Currency pair not supported NOPE/USD","method":"{method}","success":false,"symbol":"NOPE/USD"}}"#
        )
    };
    let e = read(&mut kraken(), &refused("subscribe")).unwrap_err();
    assert_eq!(e, Error::Refused("Currency pair not supported NOPE/USD".into()));
    assert_eq!(read(&mut kraken(), &refused("unsubscribe")).unwrap(), (vec![], vec![]));
}

/// Kraken's answer to a subscription it does not take.
fn refused(symbol: &str) -> String {
    format!(
        r#"{{"error":"Currency pair not supported {symbol}","method":"subscribe","success":false,"symbol":"{symbol}"}}"#
    )
}

#[test]
fn one_refused_symbol_is_reported_once_and_the_others_go_on() {
    let mut k = kraken();
    let reported = ["refused BTC/USD: Currency pair not supported BTC/USD"];
    // After `lose_all`, as on the next connection, it is reported again.
    for _ in 0..2 {
        assert_eq!(read(&mut k, &refused("BTC/USD")).unwrap(), (reported.map(String::from).to_vec(), vec![]));
        assert_eq!(read(&mut k, &refused("BTC/USD")).unwrap(), (vec![], vec![]), "the answer for the trades");
        assert_eq!(read(&mut k, &one_each("ETH/USD")).unwrap().0, ["book ETH/USD 100.5 x 1 / 101.5 x 2"]);
        k.lose_all();
    }
}

#[test]
fn a_refusal_that_leaves_nothing_to_follow_or_stops_a_live_book_is_an_error() {
    let mut k = kraken();
    read(&mut k, &refused("BTC/USD")).unwrap();
    assert_eq!(read(&mut k, &refused("ETH/USD")), Err(Error::Refused("Currency pair not supported ETH/USD".into())));
    // This book was there and is asked for again. A new connection finds out whether the symbol is gone for good.
    read(&mut k, &one_each("BTC/USD")).unwrap();
    k.lose_sync(0);
    assert_eq!(read(&mut k, &refused("BTC/USD")), Err(Error::Refused("Currency pair not supported BTC/USD".into())));
}

/// The same answer to the subscription to the trades, which is the only one with a `req_id`.
fn trades_refused(symbol: &str) -> String {
    refused(symbol).replace(r#""method""#, r#""req_id":1,"method""#)
}

#[test]
fn refused_trades_are_reported_once_and_leave_the_book_alone() {
    let mut k = kraken();
    let reported = vec!["no trades of BTC/USD: Currency pair not supported BTC/USD".to_string()];
    for snapshot_first in [true, false] {
        if snapshot_first {
            read(&mut k, &one_each("BTC/USD")).unwrap();
        }
        assert_eq!(read(&mut k, &trades_refused("BTC/USD")).unwrap(), (reported.clone(), vec![]));
        assert_eq!(read(&mut k, &trades_refused("BTC/USD")).unwrap(), (vec![], vec![]), "said already");
        assert!(!k.refused(0), "its book is still followed");
        if !snapshot_first {
            read(&mut k, &one_each("BTC/USD")).unwrap();
        }
        assert_eq!(read(&mut k, &bid_gone("BTC/USD")).unwrap().0, ["book BTC/USD - / 101.5 x 2"]);
        k.lose_all();
    }
}

#[test]
fn a_refused_book_hides_its_refused_trades_but_not_the_other_way_round() {
    let mut k = kraken();
    read(&mut k, &refused("BTC/USD")).unwrap();
    assert_eq!(read(&mut k, &trades_refused("BTC/USD")).unwrap(), (vec![], vec![]));
    // Without any trades there are still books, without any book there is nothing to follow.
    assert_eq!(read(&mut k, &trades_refused("ETH/USD")).unwrap().0.len(), 1);
    assert_eq!(read(&mut k, &refused("ETH/USD")), Err(Error::Refused("Currency pair not supported ETH/USD".into())));
}

#[test]
fn refused_trades_of_an_unknown_symbol_are_an_error() {
    assert!(matches!(read(&mut kraken(), &trades_refused("NOPE/USD")), Err(Error::Refused(_))));
}

#[test]
fn no_control_character_of_the_server_reaches_the_terminal() {
    let title = r#"{"method":"subscribe","success":false,"error":"\u001b]0;x\u0007"}"#;
    let shown = read(&mut kraken(), title).unwrap_err().to_string();
    assert!(shown.starts_with("subscription refused: ") && !shown.contains(char::is_control), "{shown:?}");
}

#[test]
fn what_happens_to_the_connection_is_told_in_one_line() {
    let symbols = SYMBOLS.map(String::from);
    let told = |e: Event| feeds::told(&symbols, &e);
    let why = "\u{1b}]0;x\u{7}\nmore";
    let gap = Gap { symbol: 1, why: "no change for 60s".into() };
    assert_eq!(told(Event::Connected).unwrap(), "connected");
    assert_eq!(told(Event::Disconnected("closed by the server")).unwrap(), "disconnected: closed by the server");
    assert_eq!(told(Event::Gap(&gap)).unwrap(), "ETH/USD: no change for 60s; asked for a new snapshot");
    assert_eq!(told(Event::Refused { symbol: 0, why }).unwrap(), r#"BTC/USD: refused: "\u{1b}]0;x\u{7}\nmore""#);
    assert_eq!(
        told(Event::TradesRefused { symbol: 1, why }).unwrap(),
        r#"ETH/USD: trades refused: "\u{1b}]0;x\u{7}\nmore""#
    );
    assert_eq!(told(Event::Book { symbol: 0, book: kraken().book(0) }), None, "the table shows it");
}

#[test]
fn a_symbol_given_twice_is_followed_once() {
    let given = ["ETH/USD", "BTC/USD", "ETH/USD", "ETH/USD"].map(String::from);
    assert_eq!(feeds::each_once(given), ["ETH/USD", "BTC/USD"]);
}

#[test]
fn other_symbols_and_unknown_channels_are_skipped() {
    let mut k = kraken();
    let other = RECORDING.replace("BTC", "XYZ").replace("ETH", "XYZ");
    for l in other.lines().chain([r#"{"channel":"something new","type":"update","data":{}}"#, "{}"]) {
        assert_eq!(read(&mut k, l).unwrap(), (vec![], vec![]), "{l}");
    }
}

// ---- the connection, against servers on this machine ----

/// Limits that no test reaches by accident. A test shortens those it is about.
const LIMITS: Limits = Limits {
    connect: ms(8_000),
    per_address: ms(8_000),
    send: ms(1_000),
    silence: ms(8_000),
    book_silence: ms(8_000),
    first_wait: ms(50),
    longest_wait: ms(400),
    max_gaps: 5,
    gap_window: ms(60_000),
    longest_message: 1 << 20,
    longest_frame: 1 << 20,
    write_buffer: 1 << 20,
};

/// One connection as the server sees it.
struct Session {
    conn: Conn,
    came: Instant,
    /// Just before the server last sent something or ended its side: no later than the client can have seen it.
    last: Instant,
}

type Script = Box<dyn FnOnce(&mut Session) + Send>;

fn script(f: impl FnOnce(&mut Session) + Send + 'static) -> Script {
    Box::new(f)
}

impl Session {
    /// False when the client is gone.
    fn send(&mut self, bytes: &[u8]) -> bool {
        self.last = Instant::now();
        self.conn.write_all(bytes).and_then(|()| self.conn.flush()).is_ok()
    }

    fn text(&mut self, text: &str) -> bool {
        self.send(&frame(true, TEXT, text.as_bytes()))
    }

    fn request(&mut self) -> Value {
        let (opcode, text) = client_frame(&mut self.conn).unwrap();
        assert_eq!(opcode, TEXT);
        serde_json::from_slice(&text).unwrap()
    }

    fn wants(&mut self, wanted: &Value) {
        assert_eq!(&self.request(), wanted);
    }

    /// The handshake, and the two subscriptions that must come with every connection.
    fn subscribed(&mut self) {
        let head = ws_handshake(&mut self.conn);
        assert!(head.starts_with("GET /v2 HTTP/1.1\r\n"), "{head}");
        self.wants(&json!({"method": "subscribe", "params": {"channel": "book", "symbol": SYMBOLS, "depth": 25}}));
        let trades = json!({"channel": "trade", "symbol": SYMBOLS, "snapshot": false});
        self.wants(&json!({"method": "subscribe", "params": trades, "req_id": 1}));
    }

    /// The client asks for new snapshots of these symbols, all in one request.
    fn asked_again(&mut self, symbols: &[&str]) {
        for method in ["unsubscribe", "subscribe"] {
            self.wants(&json!({"method": method, "params": {"channel": "book", "symbol": symbols, "depth": 25}}));
        }
    }

    /// The client says goodbye in order: a close frame, and after the answer the end of TLS and of the connection.
    fn closed(&mut self) {
        let opcode = loop {
            match client_frame(&mut self.conn).unwrap().0 {
                PONG => {}
                other => break other,
            }
        };
        assert_eq!(opcode, CLOSE);
        assert!(self.send(&frame(true, CLOSE, &[])));
        self.end();
        self.conn.client_end().unwrap();
    }

    fn end(&mut self) {
        self.last = Instant::now();
        self.conn.end();
    }

    /// Reads until the client goes away. An unread byte would turn the end of the connection into a reset.
    fn until_client_goes(&mut self) {
        while matches!(self.conn.read(&mut [0; 512]), Ok(n) if n > 0) {}
    }
}

/// A connection that works: `one_each` for the first symbol, then the client leaves in order.
fn good() -> Script {
    script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")));
        s.closed();
    })
}

const GOOD: [&str; 2] = ["connected", "book BTC/USD 100.5 x 1 / 101.5 x 2"];

/// Takes one connection for each script, one after the other. Later ones are refused, which the log would show.
fn server(scripts: Vec<Script>) -> (u16, JoinHandle<Vec<Session>>) {
    server_on(TcpListener::bind("127.0.0.1:0").unwrap(), scripts)
}

fn server_on(listener: TcpListener, scripts: Vec<Script>) -> (u16, JoinHandle<Vec<Session>>) {
    let port = listener.local_addr().unwrap().port();
    let serve = move |script: Script| {
        let s = listener.accept().unwrap().0;
        let now = Instant::now();
        let mut session = Session { conn: Conn::new(true, s), came: now, last: now };
        script(&mut session);
        session.until_client_goes();
        session
    };
    (port, std::thread::spawn(move || scripts.into_iter().map(serve).collect()))
}

fn setup(port: u16, limits: Limits) -> Setup {
    let find = |_: &str, port| Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))]);
    let target = Target { host: "localhost".into(), port, path: "/v2".into() };
    Setup { target, tls: client_tls(), resolver: Resolver::with(&[], find).unwrap(), limits }
}

/// Runs the feed until `stop`, or until it has reported `enough` events. Returns all of them.
fn feed_log(port: u16, config: Config, limits: Limits, stop: &Shutdown, enough: usize) -> Vec<String> {
    let setup = setup(port, limits);
    let mut log = Vec::new();
    let on = |e: Event<'_>| {
        log.push(line(&e));
        println!("{}", log[log.len() - 1]);
        if log.len() == enough {
            stop.trigger();
        }
    };
    Runtime::with_config(config).block_on(feed::run(&setup, &mut kraken(), stop, on));
    log
}

/// Runs the feed against `scripts` until it has reported `enough` events. Returns them, and what the server saw.
fn follow_with(config: Config, limits: Limits, scripts: Vec<Script>, enough: usize) -> (Vec<String>, Vec<Session>) {
    with_timeout(30, move || {
        let (port, thread) = server(scripts);
        let log = feed_log(port, config, limits, &Shutdown::new(), enough);
        assert_eq!(log.len(), enough, "{log:#?}");
        (log, thread.join().expect("the server saw something wrong"))
    })
}

fn follow(limits: Limits, scripts: Vec<Script>, enough: usize) -> (Vec<String>, Vec<Session>) {
    follow_with(Config { idle: Idle::Park, ..Config::default() }, limits, scripts, enough)
}

/// Compares two logs. A wanted line that ends in `*` is the start of one.
fn assert_log(log: &[String], wanted: &[&str]) {
    let same = |(l, w): (&String, &&str)| w.strip_suffix('*').map_or(l == w, |start| l.starts_with(start));
    assert!(log.len() == wanted.len() && log.iter().zip(wanted).all(same), "{log:#?}\nis not\n{wanted:#?}");
}

#[test]
fn the_recording_arrives_whole_in_every_mode_and_a_stop_closes_in_order() {
    let mut k = kraken();
    let mut wanted = vec!["connected".to_string()];
    wanted.extend(RECORDING.lines().flat_map(|l| read(&mut k, l).unwrap().0));
    assert_eq!(wanted.len(), 154);
    for (name, config) in modes() {
        println!("mode: {name}");
        let replay = script(|s| {
            s.subscribed();
            for l in RECORDING.lines() {
                assert!(s.text(l));
            }
            s.closed();
        });
        let (log, _) = follow_with(config, LIMITS, vec![replay], 154);
        assert_eq!(log, wanted, "{name}");
    }
}

#[test]
fn a_wrong_checksum_or_a_lost_change_forces_a_fresh_snapshot_of_that_book_only() {
    let wrong = book("update", "BTC/USD", &[("100.5", "0.00")], &[], 12_345);
    // Right only if `bid_gone` came before it.
    let after_a_gap = book("update", "BTC/USD", &[("99.5", "3.00")], &[("101.5", "0.00"), ("102.0", "0.50")], REFILLED);
    for bad in [wrong, after_a_gap] {
        let one = script(move |s| {
            s.subscribed();
            assert!(s.text(&one_each("BTC/USD")) && s.text(&one_each("ETH/USD")) && s.text(&bad));
            s.asked_again(&["BTC/USD"]);
            // Still on its way when the client asked. It must not touch the empty book.
            assert!(s.text(&bid_gone("BTC/USD")));
            assert!(s.text(&bid_gone("ETH/USD")) && s.text(&refilled("BTC/USD")));
            s.closed();
        });
        let (log, _) = follow(LIMITS, vec![one], 6);
        assert_log(
            &log,
            &[
                "connected",
                "book BTC/USD 100.5 x 1 / 101.5 x 2",
                "book ETH/USD 100.5 x 1 / 101.5 x 2",
                "gap BTC/USD: checksum of BTC/USD is *",
                "book ETH/USD - / 101.5 x 2",
                "book BTC/USD 99.5 x 3 / 102 x 0.5",
            ],
        );
    }
}

#[test]
fn a_connection_that_only_brings_gaps_is_given_up() {
    let bad = script(|s| {
        s.subscribed();
        for gap in 0..3 {
            assert!(s.text(&book("snapshot", "BTC/USD", &[("100.5", "1.00")], &[], 1)));
            if gap < 2 {
                s.asked_again(&["BTC/USD"]);
            }
        }
    });
    let (log, _) = follow(Limits { max_gaps: 2, ..LIMITS }, vec![bad, good()], 6);
    let gap = "gap BTC/USD: checksum*";
    assert_log(&log, &["connected", gap, gap, "disconnected: 3 gaps within 60s*", GOOD[0], GOOD[1]]);
}

/// The client reads each one before it asks again, so any two are at least 300 ms apart for it too.
#[test]
fn wrong_checksums_further_apart_than_the_window_never_end_the_connection() {
    let one = script(|s| {
        s.subscribed();
        for _ in 0..4 {
            assert!(s.text(&book("snapshot", "BTC/USD", &[("100.5", "1.00")], &[], 1)));
            s.asked_again(&["BTC/USD"]);
            sleep(ms(300));
        }
        assert!(s.text(&refilled("BTC/USD")));
        s.closed();
    });
    let (log, _) = follow(Limits { max_gaps: 1, gap_window: ms(200), ..LIMITS }, vec![one], 6);
    let gap = "gap BTC/USD: checksum*";
    assert_log(&log, &["connected", gap, gap, gap, gap, "book BTC/USD 99.5 x 3 / 102 x 0.5"]);
}

/// One request names them all, so that a slow server cannot hold up the feed for each of them.
#[test]
fn books_that_are_wrong_in_one_message_are_asked_for_in_one_request_and_each_once() {
    let one = script(|s| {
        s.subscribed();
        let wrong = |symbol: &str| -> Value {
            serde_json::from_str(&book("snapshot", symbol, &[("100.5", "1.00")], &[], 1)).unwrap()
        };
        let (mut all, eth) = (wrong("BTC/USD"), wrong("ETH/USD"));
        let data = all["data"].as_array_mut().unwrap();
        data.extend([eth["data"][0].clone(), data[0].clone()]);
        assert!(s.text(&all.to_string()));
        s.asked_again(&SYMBOLS);
        assert!(s.text(&refilled("BTC/USD")) && s.text(&refilled("ETH/USD")));
        s.closed();
    });
    let (log, _) = follow(LIMITS, vec![one], 6);
    let (btc, eth) = ("gap BTC/USD: checksum*", "gap ETH/USD: checksum*");
    let books = ["book BTC/USD 99.5 x 3 / 102 x 0.5", "book ETH/USD 99.5 x 3 / 102 x 0.5"];
    assert_log(&log, &["connected", btc, eth, btc, books[0], books[1]]);
}

#[test]
fn after_a_cut_connection_only_a_new_snapshot_counts() {
    let cut = script(|s| {
        s.subscribed();
        let whole = frame(true, TEXT, bid_gone("BTC/USD").as_bytes());
        assert!(s.text(&one_each("BTC/USD")) && s.send(&whole[..whole.len() / 2]));
        s.end();
    });
    let next = script(|s| {
        s.subscribed();
        assert!(s.text(&bid_gone("BTC/USD")) && s.text(&refilled("BTC/USD")));
        s.closed();
    });
    let (log, seen) = follow(LIMITS, vec![cut, next], 5);
    assert_log(&log, &[GOOD[0], GOOD[1], "disconnected: *", "connected", "book BTC/USD 99.5 x 3 / 102 x 0.5"]);
    assert!(seen[1].came - seen[0].last >= LIMITS.first_wait / 2);
}

#[test]
fn a_cut_line_starts_the_connection_over() {
    let cut = script(|s| {
        s.subscribed();
        let whole = one_each("BTC/USD");
        assert!(s.text(&whole[..whole.len() - 20]));
    });
    let (log, _) = follow(LIMITS, vec![cut, good()], 4);
    assert_log(&log, &["connected", "disconnected: malformed message*", GOOD[0], GOOD[1]]);
}

#[test]
fn a_silent_server_is_left_after_the_limit() {
    let silent = script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")));
    });
    let limits = Limits { silence: ms(500), ..LIMITS };
    let (log, seen) = follow(limits, vec![silent, good()], 5);
    assert_log(&log, &[GOOD[0], GOOD[1], "disconnected: nothing came for 500ms", GOOD[0], GOOD[1]]);
    let gap = seen[1].came - seen[0].last;
    assert!(gap >= ms(500) + LIMITS.first_wait / 2, "{gap:?}");
}

/// Heartbeats keep the connection. They say nothing about a book whose subscription has died.
#[test]
fn a_book_that_stands_still_behind_heartbeats_is_asked_for_again() {
    let one = script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")) && s.text(&one_each("ETH/USD")));
        let start = s.last;
        for beat in 0..36 {
            sleep(ms(50));
            let text = if beat == 18 { bid_gone("ETH/USD") } else { HEARTBEAT.into() };
            assert!(s.text(&text));
        }
        s.asked_again(&["BTC/USD"]);
        // `start` is just before the ETH snapshot, and the BTC one was sent before it, so allow for that.
        assert!(start.elapsed() >= ms(1_900), "{:?}", start.elapsed());
        assert!(s.text(&refilled("BTC/USD")));
        s.closed();
    });
    let limits = Limits { silence: ms(1_000), book_silence: ms(2_000), ..LIMITS };
    let (log, _) = follow(limits, vec![one], 6);
    assert_log(
        &log,
        &[
            "connected",
            "book BTC/USD 100.5 x 1 / 101.5 x 2",
            "book ETH/USD 100.5 x 1 / 101.5 x 2",
            "book ETH/USD - / 101.5 x 2",
            "gap BTC/USD: no change for 2s",
            "book BTC/USD 99.5 x 3 / 102 x 0.5",
        ],
    );
}

/// Quiet markets are no fault of the connection: they do not count towards `max_gaps`.
#[test]
fn quiet_books_are_renewed_on_the_same_connection_however_many_they_are() {
    let one = script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")) && s.text(&one_each("ETH/USD")));
        for _ in 0..36 {
            sleep(ms(50));
            assert!(s.text(HEARTBEAT));
        }
        // The limits of the two pass moments apart, so the client finds both books in one round or in two.
        let mut asked = Vec::new();
        while asked.len() < SYMBOLS.len() {
            let mut request = s.request();
            assert_eq!(request["method"], "unsubscribe");
            asked.extend(request["params"]["symbol"].as_array().unwrap().iter().cloned());
            request["method"] = json!("subscribe");
            s.wants(&request);
        }
        assert_eq!(json!(asked), json!(SYMBOLS));
        assert!(s.text(&refilled("BTC/USD")) && s.text(&refilled("ETH/USD")));
        s.closed();
    });
    let limits = Limits { silence: ms(1_000), book_silence: ms(2_000), max_gaps: 1, ..LIMITS };
    let (log, _) = follow(limits, vec![one], 7);
    assert_log(
        &log,
        &[
            "connected",
            "book BTC/USD 100.5 x 1 / 101.5 x 2",
            "book ETH/USD 100.5 x 1 / 101.5 x 2",
            "gap BTC/USD: no change for 2s",
            "gap ETH/USD: no change for 2s",
            "book BTC/USD 99.5 x 3 / 102 x 0.5",
            "book ETH/USD 99.5 x 3 / 102 x 0.5",
        ],
    );
}

/// The refused symbol has no snapshot, and nobody waits for one.
#[test]
fn a_refused_symbol_does_not_end_the_connection_of_the_others() {
    const CHANGES: usize = 30;
    let one = script(|s| {
        s.subscribed();
        // One answer for the book and one for the trades.
        assert!(s.text(&refused("BTC/USD")) && s.text(&refused("BTC/USD")) && s.text(&one_each("ETH/USD")));
        // Twice as long as `book_silence`.
        for _ in 0..CHANGES {
            sleep(ms(100));
            assert!(s.text(&bid_gone("ETH/USD")));
        }
        s.closed();
    });
    let limits = Limits { book_silence: ms(1_500), ..LIMITS };
    let (log, _) = follow(limits, vec![one], 3 + CHANGES);
    let mut wanted =
        vec!["connected", "refused BTC/USD: Currency pair not supported*", "book ETH/USD 100.5 x 1 / 101.5 x 2"];
    wanted.extend(["book ETH/USD - / 101.5 x 2"; CHANGES]);
    assert_log(&log, &wanted);
}

#[test]
fn refused_trades_do_not_end_the_connection() {
    let one = script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")) && s.text(&trades_refused("BTC/USD")) && s.text(&bid_gone("BTC/USD")));
        s.closed();
    });
    let (log, _) = follow(LIMITS, vec![one], 4);
    assert_log(&log, &[GOOD[0], GOOD[1], "no trades of BTC/USD: Currency*", "book BTC/USD - / 101.5 x 2"]);
}

const BURST: usize = 40;

/// So many trades in one piece, small enough for one TLS record: from the first one on, the next is always there.
fn burst() -> Vec<u8> {
    let trade = |id| {
        let text = format!(
            r#"{{"channel":"trade","type":"update","data":[{{"symbol":"BTC/USD","side":"buy","price":1.0,"qty":1.0,"trade_id":{id},"timestamp":"2026-12-23T23:04:52Z"}}]}}"#
        );
        frame(true, TEXT, text.as_bytes())
    };
    let all: Vec<u8> = (0..BURST).flat_map(trade).collect();
    assert!(all.len() < 16 << 10, "{}", all.len());
    all
}

/// The client needs 50 ms for each trade, so the limit passes while there are more to read.
#[test]
fn a_limit_is_seen_although_the_next_message_is_already_there() {
    let (trades, end) = with_timeout(30, || {
        let one = script(|s| {
            s.subscribed();
            assert!(s.send(&burst()));
        });
        let (port, thread) = server(vec![one]);
        let (stop, mut trades, mut end) = (Shutdown::new(), 0, String::new());
        let on = |e: Event<'_>| match e {
            Event::Trade(_) => {
                trades += 1;
                sleep(ms(50));
            }
            Event::Disconnected(why) => {
                end = why.into();
                stop.trigger();
            }
            _ => {}
        };
        let setup = setup(port, Limits { book_silence: ms(500), ..LIMITS });
        let config = Config { idle: Idle::Park, ..Config::default() };
        Runtime::with_config(config).block_on(feed::run(&setup, &mut kraken(), &stop, on));
        thread.join().expect("the server saw something wrong");
        (trades, end)
    });
    assert_eq!(end, "no snapshot of BTC/USD for 500ms");
    // Ten trades fill the 500 ms. A slow machine makes it fewer.
    assert!(trades < BURST / 2, "{trades} trades were read first");
}

#[test]
fn other_work_gets_its_turn_between_two_messages_that_are_already_there() {
    let mut seen = with_timeout(30, || {
        let one = script(|s| {
            s.subscribed();
            assert!(s.send(&burst()));
            s.closed();
        });
        let (port, thread) = server(vec![one]);
        let (stop, turns, mut seen) = (Shutdown::new(), Cell::new(0), Vec::new());
        let on = |e: Event<'_>| {
            if let Event::Trade(_) = e {
                seen.push(turns.get());
                if seen.len() == BURST {
                    stop.trigger();
                }
            }
        };
        let other = async {
            while !stop.is_triggered() {
                yield_now().await;
                turns.set(turns.get() + 1);
            }
        };
        let (setup, mut kraken) = (setup(port, LIMITS), kraken());
        let feed = feed::run(&setup, &mut kraken, &stop, on);
        Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(join(feed, other));
        thread.join().expect("the server saw something wrong");
        seen
    });
    assert_eq!(seen.len(), BURST);
    seen.dedup();
    assert!(seen.len() > BURST / 2, "the other work had only {} turns: {seen:?}", seen.len());
}

/// The server never stops sending, so the socket always has something to read. The clock must be seen all the same.
#[test]
fn a_snapshot_that_never_comes_is_noticed_under_a_flood() {
    let flood = script(|s| {
        s.subscribed();
        while s.text(HEARTBEAT) {}
    });
    let limits = Limits { book_silence: ms(500), ..LIMITS };
    let (log, seen) = follow(limits, vec![flood, good()], 4);
    assert_log(&log, &["connected", "disconnected: no snapshot of BTC/USD for 500ms", GOOD[0], GOOD[1]]);
    assert!(seen[1].came - seen[0].came >= ms(500));
}

#[test]
fn a_stop_is_seen_under_a_flood() {
    let flood = script(|s| {
        s.subscribed();
        assert!(s.text(&one_each("BTC/USD")));
        while s.text(HEARTBEAT) {}
    });
    let start = Instant::now();
    let (log, _) = follow(LIMITS, vec![flood], 2);
    assert_log(&log, &GOOD);
    // The server never answers the close frame, so the client leaves after `send`.
    assert!(start.elapsed() < ms(6_000), "{:?}", start.elapsed());
}

/// A heartbeat with spaces up to this length.
fn padded(len: usize) -> Vec<u8> {
    let mut text = HEARTBEAT.as_bytes().to_vec();
    text.resize(len, b' ');
    text
}

#[test]
fn a_message_or_a_frame_over_its_limit_ends_the_connection_and_one_at_the_limit_does_not() {
    const CONTINUATION: u8 = 0;
    let limits = Limits { longest_message: 4_096, longest_frame: 2_048, ..LIMITS };
    let frame_too_long = script(|s| {
        s.subscribed();
        assert!(s.send(&frame(true, TEXT, &padded(2_048))));
        assert!(s.text(&one_each("BTC/USD")));
        // The head alone is enough: nothing of the rest may be waited for.
        assert!(s.send(&frame_head(true, TEXT, 2_049)));
    });
    let message_too_long = script(|s| {
        s.subscribed();
        let text = padded(4_097);
        assert!(s.send(&frame(false, TEXT, &text[..2_048])) && s.send(&frame(true, CONTINUATION, &text[2_048..4_096])));
        assert!(s.text(&one_each("BTC/USD")));
        assert!(
            s.send(&frame(false, TEXT, &text[..2_048])) && s.send(&frame(false, CONTINUATION, &text[2_048..4_096]))
        );
        assert!(s.send(&frame(true, CONTINUATION, &text[4_096..])));
    });
    let (log, _) = follow(limits, vec![frame_too_long, message_too_long, good()], 8);
    let too_long = ["disconnected: *2049 > 2048", "disconnected: *4097 > 4096"];
    for (at, wanted) in [(2, too_long[0]), (5, too_long[1])] {
        let end = wanted.split_once('*').unwrap().1;
        assert!(log[at].starts_with("disconnected: ") && log[at].ends_with(end), "{} is not {wanted}", log[at]);
    }
    for at in [0, 3, 6] {
        assert_log(&log[at..at + 2], &GOOD);
    }
}

/// Runs the feed against a server that never reads. The answers to its pings fill everything between the two and then
/// the client's write buffer, which is no error yet: the library keeps the newest answer only. The gap after them makes
/// the client send.
fn against_a_deaf_server(write_buffer: usize, then: Vec<Script>, enough: usize) -> Vec<String> {
    let deaf = script(|s| {
        s.subscribed();
        let pings = frame(true, PING, &[b'p'; 125]).repeat(1_000);
        for _ in 0..60 {
            assert!(s.send(&pings));
        }
        // Their answers are so short that not even a small message fits behind them.
        assert!(s.send(&frame(true, PING, &[]).repeat(100)));
        assert!(s.text(&book("snapshot", "BTC/USD", &[("100.5", "1.00")], &[], 1)));
        while s.text(HEARTBEAT) {
            sleep(ms(20));
        }
    });
    let limits = Limits { write_buffer, book_silence: ms(20_000), ..LIMITS };
    with_timeout(30, move || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        small_buffers(&listener);
        let (port, thread) = server_on(listener, std::iter::once(deaf).chain(then).collect());
        let park = Config { idle: Idle::Park, ..Config::default() };
        let log = feed_log(port, park, limits, &Shutdown::new(), enough);
        thread.join().expect("the server saw something wrong");
        log
    })
}

/// With a small buffer there is no room for the new subscription, with a large one it waits until the limit for a send.
#[test]
fn a_server_that_does_not_read_is_left_when_the_buffer_is_full_or_the_send_takes_too_long() {
    let small = (64 << 10, "disconnected: Write buffer is full");
    let large = (64 << 20, "disconnected: the server did not read for 1s");
    for (write_buffer, why) in [small, large] {
        let log = against_a_deaf_server(write_buffer, vec![good()], 5);
        assert_log(&log, &["connected", "gap BTC/USD: checksum*", why, GOOD[0], GOOD[1]]);
    }
}

/// The stop comes with the gap, just before the new subscription is sent. Waiting for that send would end in
/// "the server did not read".
#[test]
fn a_stop_does_not_wait_for_a_send() {
    let log = against_a_deaf_server(64 << 20, vec![], 2);
    assert_log(&log, &["connected", "gap BTC/USD: checksum*"]);
}

#[test]
fn a_server_that_never_finishes_the_handshake_is_given_up() {
    let mute = script(|s| {
        // Below TLS, which would answer by itself.
        let mut tcp = s.conn.tcp();
        while matches!(tcp.read(&mut [0; 512]), Ok(n) if n > 0) {}
    });
    let limits = Limits { connect: ms(500), ..LIMITS };
    let start = Instant::now();
    let (log, seen) = follow(limits, vec![mute, good()], 3);
    assert_log(&log, &["disconnected: no connection within 500ms", GOOD[0], GOOD[1]]);
    assert!(seen[1].came - start >= ms(500) + LIMITS.first_wait / 2);
}

/// The waits double from 50 ms to 800 ms. A connection that lived for longer than 800 ms makes the next one short again.
#[test]
fn the_waits_grow_and_start_again_after_a_connection_that_lasted() {
    let dropped = || {
        script(|s| {
            s.subscribed();
            s.end();
        })
    };
    let lasting = script(|s| {
        s.subscribed();
        sleep(ms(1_000));
        s.end();
    });
    let mut scripts: Vec<Script> = (0..6).map(|_| dropped()).collect();
    scripts.extend([lasting, good()]);
    let limits = Limits { longest_wait: ms(800), ..LIMITS };
    let (log, seen) = follow(limits, scripts, 16);
    assert_eq!(log.iter().filter(|l| l.starts_with("disconnected: ")).count(), 7, "{log:#?}");
    let waits: Vec<Duration> = seen.windows(2).map(|s| s[1].came - s[0].last).collect();
    println!("{waits:?}");
    for (wait, step) in waits.iter().zip([50, 100, 200, 400, 800, 800]) {
        assert!(*wait >= ms(step / 2), "{waits:?}");
    }
    // At most 50 ms, and at least 400 ms if it had not started again.
    assert!(waits[6] < ms(350), "{waits:?}");
}

#[test]
fn a_stop_ends_the_wait_for_the_next_try() {
    let limits = Limits { first_wait: ms(16_000), longest_wait: ms(16_000), ..LIMITS };
    let start = Instant::now();
    let end = script(|s| {
        s.subscribed();
        s.end();
    });
    let (log, _) = follow(limits, vec![end], 2);
    assert_log(&log, &["connected", "disconnected: *"]);
    // The wait would be at least 8 s.
    assert!(start.elapsed() < ms(6_000), "{:?}", start.elapsed());
}

#[test]
fn a_stop_ends_a_connection_that_is_still_being_made() {
    let took = with_timeout(30, || {
        let stop = Shutdown::new();
        let from_the_server = stop.clone();
        let mute = script(move |s| {
            from_the_server.trigger();
            let mut tcp = s.conn.tcp();
            while matches!(tcp.read(&mut [0; 512]), Ok(n) if n > 0) {}
        });
        let (port, thread) = server(vec![mute]);
        let start = Instant::now();
        let log = feed_log(port, Config { idle: Idle::Park, ..Config::default() }, LIMITS, &stop, usize::MAX);
        assert_eq!(log, [""; 0]);
        thread.join().unwrap();
        start.elapsed()
    });
    assert!(took < ms(4_000), "{took:?}");
}

//! Numbers, order books and trades, the same for every exchange.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Instant;

/// Decimals of a [`Num`].
pub const DECIMALS: u32 = 12;
const ONE: u128 = 10u128.pow(DECIMALS);

/// A price or a quantity as an exact decimal number: a whole number of 10^-12. Never a float, so that `0.1` is `0.1`
/// and a level is found again under the price it came with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Num(u128);

impl Num {
    pub const ZERO: Num = Num(0);

    /// Digits with at most one point between them. `None` for anything else: a sign, an exponent, more than 12
    /// decimals that are not zero, or more than 24 digits before the point.
    pub fn parse(s: &str) -> Option<Num> {
        let (whole, part) = match s.split_once('.') {
            Some((_, "")) => return None,
            Some(r) => r,
            None => (s, ""),
        };
        if whole.is_empty() || whole.len() > 24 {
            return None;
        }
        let mut n: u128 = 0;
        for b in whole.bytes() {
            n = n * 10 + digit(b)?;
        }
        let decimals = usize::try_from(DECIMALS).expect("small");
        for i in 0..decimals.max(part.len()) {
            let d = part.as_bytes().get(i).map_or(Some(0), |b| digit(*b))?;
            if i < decimals {
                n = n * 10 + d;
            } else if d != 0 {
                return None;
            }
        }
        Some(Num(n))
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The digits of this number written with `decimals` decimals, without the point and without leading zeros.
    pub(super) fn digits(self, decimals: u32) -> u128 {
        self.0 / 10u128.pow(DECIMALS - decimals.min(DECIMALS))
    }

    /// For display and statistics.
    pub fn to_f64(self) -> f64 {
        self.to_string().parse().expect("Display writes a number")
    }
}

fn digit(b: u8) -> Option<u128> {
    b.is_ascii_digit().then(|| u128::from(b - b'0'))
}

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = format!("{}.{:012}", self.0 / ONE, self.0 % ONE);
        s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
        f.pad(&s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

/// One trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    /// Index into the feed's symbols.
    pub symbol: usize,
    pub price: Num,
    pub qty: Num,
    /// The side that took liquidity.
    pub taker: Side,
    pub id: u64,
    /// The exchange's time, in ns since 1970.
    pub time_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub price: Num,
    pub qty: Num,
}

/// The order book of one symbol.
///
/// It is in sync only from a snapshot on, for as long as every change has arrived. Out of sync it is empty, so nobody
/// can act on old prices by mistake.
#[derive(Clone, Debug)]
pub struct Book {
    bids: BTreeMap<Num, Num>,
    asks: BTreeMap<Num, Num>,
    in_sync: bool,
    /// When it last changed, or lost its sync.
    changed: Instant,
}

impl Default for Book {
    fn default() -> Self {
        Book { bids: BTreeMap::new(), asks: BTreeMap::new(), in_sync: false, changed: Instant::now() }
    }
}

impl Book {
    pub fn in_sync(&self) -> bool {
        self.in_sync
    }

    pub fn best_bid(&self) -> Option<Level> {
        self.bids().next()
    }

    pub fn best_ask(&self) -> Option<Level> {
        self.asks().next()
    }

    /// Bids from the highest price down.
    pub fn bids(&self) -> impl Iterator<Item = Level> + '_ {
        self.bids.iter().rev().map(level)
    }

    /// Asks from the lowest price up.
    pub fn asks(&self) -> impl Iterator<Item = Level> + '_ {
        self.asks.iter().map(level)
    }

    /// Time of the last message that belonged to this book, on this machine's clock.
    pub fn changed(&self) -> Instant {
        self.changed
    }

    /// Throw everything away. Changes are ignored until the next snapshot.
    pub(super) fn lose_sync(&mut self) {
        self.bids.clear();
        self.asks.clear();
        self.in_sync = false;
        self.changed = Instant::now();
    }

    /// Start over from a snapshot, whose levels follow with `set`.
    pub(super) fn start(&mut self) {
        self.lose_sync();
        self.in_sync = true;
    }

    pub(super) fn touch(&mut self) {
        self.changed = Instant::now();
    }

    /// The quantity at a price is now `qty`; zero removes the price.
    pub(super) fn set(&mut self, side: Side, price: Num, qty: Num) {
        let levels = match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        };
        if qty.is_zero() {
            levels.remove(&price);
        } else {
            levels.insert(price, qty);
        }
    }

    /// Keep the best `depth` prices of each side.
    pub(super) fn truncate(&mut self, depth: usize) {
        while self.bids.len() > depth {
            self.bids.pop_first();
        }
        while self.asks.len() > depth {
            self.asks.pop_last();
        }
    }
}

fn level((price, qty): (&Num, &Num)) -> Level {
    Level { price: *price, qty: *qty }
}

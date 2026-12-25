//! Numbers, order books and trades.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Instant;

/// Decimals of a [`Num`].
const DECIMALS: u32 = 12;
const ONE: u128 = 10u128.pow(DECIMALS);
/// Digits that a number may have before the point, and after it.
const MOST_DIGITS: usize = 24;

/// A price or a quantity as an exact decimal number: a whole number of 10^-12. Never a float, so that `0.1` is `0.1`
/// and a level is found again under the price it came with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Num(u128);

impl Num {
    /// Digits with at most one point between them. `None` for anything else: a sign, an exponent, more than 12
    /// decimals that are not zero, or more than 24 digits on either side of the point.
    pub fn parse(s: &str) -> Option<Num> {
        let (whole, part) = match s.split_once('.') {
            Some((_, "")) => return None,
            Some(r) => r,
            None => (s, ""),
        };
        if whole.is_empty() || whole.len() > MOST_DIGITS || part.len() > MOST_DIGITS {
            return None;
        }
        // At most 24 + 12 digits: a u128 holds 38.
        let mut n = 0;
        for b in whole.bytes() {
            n = n * 10 + digit(b)?;
        }
        let mut one = ONE;
        for b in part.bytes() {
            let d = digit(b)?;
            one /= 10;
            if one == 0 && d != 0 {
                return None;
            }
            n = if one == 0 { n } else { n * 10 + d };
        }
        // The decimals that were not written.
        Some(Num(n * one.max(1)))
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The digits of this number written with `decimals` decimals, without the point and without leading zeros.
    pub fn digits(self, decimals: u32) -> u128 {
        self.0 / 10u128.pow(DECIMALS - decimals.min(DECIMALS))
    }
}

fn digit(b: u8) -> Option<u128> {
    b.is_ascii_digit().then(|| u128::from(b - b'0'))
}

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = format!("{}.{:012}", self.0 / ONE, self.0 % ONE);
        f.pad(s.trim_end_matches('0').trim_end_matches('.'))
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

    /// When the last message for this book came, or when it lost its sync.
    pub fn changed(&self) -> Instant {
        self.changed
    }

    /// Throws everything away. Changes are ignored until the next snapshot.
    pub fn lose_sync(&mut self) {
        self.bids.clear();
        self.asks.clear();
        self.in_sync = false;
        self.touch();
    }

    /// Starts over from a snapshot, whose levels follow with `set`.
    pub fn start(&mut self) {
        self.lose_sync();
        self.in_sync = true;
    }

    pub fn touch(&mut self) {
        self.changed = Instant::now();
    }

    /// The quantity at a price is now `qty`; zero removes the price.
    pub fn set(&mut self, side: Side, price: Num, qty: Num) {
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

    /// Keeps the best `depth` prices of each side.
    pub fn truncate(&mut self, depth: usize) {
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

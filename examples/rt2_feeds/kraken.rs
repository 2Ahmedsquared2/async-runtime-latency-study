//! Placeholder: reads nothing.

use super::book::Book;
use super::feed::Event;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Malformed(String),
    Refused(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Gap {
    pub symbol: usize,
    pub why: String,
}

pub struct Kraken {
    books: Vec<Book>,
}

impl Kraken {
    pub fn new(symbols: &[&str]) -> Self {
        Kraken { books: symbols.iter().map(|_| Book::new()).collect() }
    }

    pub fn book(&self, symbol: usize) -> &Book {
        &self.books[symbol]
    }

    pub fn read(&mut self, _text: &str, _on: &mut impl FnMut(Event<'_>)) -> Result<Vec<Gap>, Error> {
        Ok(Vec::new())
    }
}

pub struct Crc32(u32);

impl Crc32 {
    pub fn new() -> Self {
        Crc32(0)
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}

impl std::fmt::Write for Crc32 {
    fn write_str(&mut self, _s: &str) -> std::fmt::Result {
        Ok(())
    }
}

pub fn utc_ns(_s: &str) -> Option<u64> {
    None
}

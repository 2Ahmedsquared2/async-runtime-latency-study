//! Placeholder: connects to nothing.

use super::book::{Book, Trade};
use super::kraken::{Gap, Kraken};
use async_runtime_latency::rt2::{Resolver, Shutdown};
use futures_rustls::TlsConnector;
use std::time::Duration;

pub struct Setup {
    pub target: Target,
    pub tls: TlsConnector,
    pub resolver: Resolver,
    pub limits: Limits,
}

pub struct Target {
    pub host: String,
    pub port: u16,
    pub path: String,
}

#[derive(Clone, Copy)]
pub struct Limits {
    pub connect: Duration,
    pub per_address: Duration,
    pub send: Duration,
    pub silence: Duration,
    pub book_silence: Duration,
    pub first_wait: Duration,
    pub longest_wait: Duration,
    pub max_gaps: usize,
    pub longest_message: usize,
    pub longest_frame: usize,
    pub write_buffer: usize,
}

pub enum Event<'a> {
    Connected,
    Disconnected(&'a str),
    Gap(&'a Gap),
    Book { symbol: usize, book: &'a Book },
    Trade(&'a Trade),
}

pub async fn run(_setup: &Setup, _kraken: &mut Kraken, _stop: &Shutdown, _on: impl FnMut(Event<'_>)) {}

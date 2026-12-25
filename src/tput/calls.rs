//! Kernel calls of the echo server, counted. Only the profile build (feature `floor-count`) has this.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Calls {
    pub reads: u64,
    pub reads_empty: u64,
    pub bytes_read: u64,
    pub writes: u64,
    pub bytes_written: u64,
    pub epolls: u64,
    pub waiting: Vec<u64>,
}

pub fn reset(_msg_bytes: usize) {}

pub fn snapshot() -> Calls {
    Calls::default()
}

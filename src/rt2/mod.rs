//! `rt2`: single-threaded, thread-per-core executor. See `docs/rt2.md`.
//!
//! Public surface used by `tests/rt2.rs`. The body lands in later commits:
//! slab, queue, wakers, inbox, spawn/join, then `block_on`.

#![allow(dead_code)]

mod task;

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

pub use task::{spawn, JoinHandle};

/// Idle policy for [`Runtime::block_on`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Idle {
    /// Spin on the ready flag; never enter the kernel while idle.
    #[default]
    NeverPark,
    /// Park on eventfd + `epoll_wait` (Linux).
    Park,
}

/// Runtime settings. Defaults match the harness arm with no `ARL_KNOBS`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub idle: Idle,
    pub pin_core: Option<usize>,
}

/// One executor, owned by the thread that calls [`Runtime::block_on`].
pub struct Runtime {
    _cfg: Config,
}

impl Runtime {
    pub fn new() -> Self {
        Self::with_config(Config::default())
    }

    pub fn with_config(cfg: Config) -> Self {
        Runtime { _cfg: cfg }
    }

    pub fn config(&self) -> &Config {
        &self._cfg
    }

    pub fn block_on<F: Future>(&self, _f: F) -> F::Output {
        panic!("rt2: block_on is not implemented yet");
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

/// High-water slot count of the current runtime's slab.
pub fn slab_capacity() -> usize {
    0
}

/// Yield once: re-queue the current task and return `Pending`.
pub async fn yield_now() {
    YieldNow { yielded: false }.await
}

struct YieldNow {
    yielded: bool,
}

impl Future for YieldNow {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

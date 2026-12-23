//! Waiting for more than one thing: time limits, the first of two, all of several.
//!
//! A future that loses, or runs out of time, is dropped before the caller goes on. To keep it, lend it:
//! `select(&mut a, b)`. That needs a future that is safe to poll again, such as [`Sleep`](super::Sleep),
//! [`Wait`](super::Wait) or a pinned one.

use std::future::{poll_fn, Future};
use std::pin::{pin, Pin};
use std::task::Poll;
use std::time::{Duration, Instant};

use super::timer::{sleep, sleep_until, Sleep};

/// A time limit passed before the future was ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed;

impl std::fmt::Display for Elapsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("time limit passed")
    }
}

impl std::error::Error for Elapsed {}

impl From<Elapsed> for std::io::Error {
    fn from(e: Elapsed) -> Self {
        std::io::Error::new(std::io::ErrorKind::TimedOut, e)
    }
}

/// Which of two futures was ready first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Either<A, B> {
    Left(A),
    Right(B),
}

/// Run `f` for at most `d`. A result that is there when the limit passes still counts.
pub async fn timeout<F: Future>(d: Duration, f: F) -> Result<F::Output, Elapsed> {
    limit(sleep(d), f).await
}

/// Run `f` until `deadline` at the latest.
pub async fn timeout_at<F: Future>(deadline: Instant, f: F) -> Result<F::Output, Elapsed> {
    limit(sleep_until(deadline), f).await
}

async fn limit<F: Future>(end: Sleep, f: F) -> Result<F::Output, Elapsed> {
    match select(f, end).await {
        Either::Left(v) => Ok(v),
        Either::Right(()) => Err(Elapsed),
    }
}

/// The first of two futures to be ready. `a` is always asked first, so put what must not be passed over there,
/// such as a stop signal.
pub async fn select<A: Future, B: Future>(a: A, b: B) -> Either<A::Output, B::Output> {
    let (mut a, mut b) = (pin!(a), pin!(b));
    poll_fn(|cx| {
        if let Poll::Ready(v) = a.as_mut().poll(cx) {
            return Poll::Ready(Either::Left(v));
        }
        b.as_mut().poll(cx).map(Either::Right)
    })
    .await
}

/// Run two futures at the same time and wait for both.
pub async fn join<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let (mut a, mut b) = (pin!(a), pin!(b));
    let (mut x, mut y) = (None, None);
    poll_fn(|cx| {
        if x.is_none() {
            if let Poll::Ready(v) = a.as_mut().poll(cx) {
                x = Some(v);
            }
        }
        if y.is_none() {
            if let Poll::Ready(v) = b.as_mut().poll(cx) {
                y = Some(v);
            }
        }
        if x.is_some() && y.is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (x.expect("both are ready"), y.expect("both are ready"))
}

/// Run all futures at the same time and wait for every one. The results keep the order of the futures. Each wake
/// polls all that are not done yet, so this is for a handful; `spawn` the rest and join the handles.
pub async fn join_all<F: Future>(all: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut running: Vec<Option<Pin<Box<F>>>> = all.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut done: Vec<Option<F::Output>> = running.iter().map(|_| None).collect();
    poll_fn(|cx| {
        let mut left = false;
        for (slot, out) in running.iter_mut().zip(&mut done) {
            let Some(f) = slot else { continue };
            if let Poll::Ready(v) = f.as_mut().poll(cx) {
                *out = Some(v);
                *slot = None;
            } else {
                left = true;
            }
        }
        if left {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    done.into_iter().map(|v| v.expect("every future is ready")).collect()
}

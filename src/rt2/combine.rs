//! Waiting for more than one thing: time limits, the first of two, all of several.
//!
//! A future that loses, or runs out of time, is dropped before an `.await` on the wait returns. To keep it, lend it:
//! `select(&mut a, b)`. That needs a future that is safe to poll again, such as [`Sleep`], [`Wait`](super::Wait) or a
//! pinned one.
//!
//! A task may complete 128 calls in one poll (docs/rt2.md, "Sockets"), and one future can use them all, every time. So
//! each wait here remembers who was asked when nothing was left, and asks that one first in the next poll.
//!
//! The waits are structs that hold their futures. An `async fn` with `std::pin::pin!` needs no `unsafe`, but stores each
//! future twice, once as its argument and once pinned; `Box::pin` allocates for every wait.
//!
//! Each struct has one `parts`, the only `unsafe` here. It pins the futures together with the struct, which is sound because
//! - nothing moves a future out of a pinned struct: the fields are private, and a finished one is dropped where it is;
//! - a struct is `Unpin` only if its futures are: there is no `impl Unpin`, the compiler derives it from the fields;
//! - no struct has a `Drop`, which would get a plain `&mut` to pinned futures, and none is `repr(packed)`;
//! - a future's memory is not used again before the future is dropped: it is a plain field, dropped with the struct.

use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use super::timer::{sleep, sleep_until, Sleep};

/// False once the running task has no whole call left of the 128 of this poll: what it asks now says `Pending`, ready or
/// not. Up to three reads from a stream's buffer may still go through, until something is refused.
fn share_left() -> bool {
    super::with_local_if_present(|l| !l.io.is_full()).unwrap_or(true)
}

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

/// See [`timeout`].
#[must_use = "a future does nothing unless it is awaited"]
pub struct Timeout<F> {
    f: F,
    end: Sleep,
}

impl<F> Timeout<F> {
    fn parts(self: Pin<&mut Self>) -> (Pin<&mut F>, &mut Sleep) {
        // SAFETY: `f` is pinned with the struct (see the top of the file). `end` is never pinned by this and is `Unpin`.
        unsafe {
            let this = self.get_unchecked_mut();
            (Pin::new_unchecked(&mut this.f), &mut this.end)
        }
    }
}

/// Run `f` for at most `d`, counted from this call. A result that is there when the limit passes still counts.
pub fn timeout<F: Future>(d: Duration, f: F) -> Timeout<F> {
    Timeout { f, end: sleep(d) }
}

/// Run `f` until `deadline` at the latest.
pub fn timeout_at<F: Future>(deadline: Instant, f: F) -> Timeout<F> {
    Timeout { f, end: sleep_until(deadline) }
}

impl<F: Future> Future for Timeout<F> {
    type Output = Result<F::Output, Elapsed>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let (f, end) = self.parts();
        let had = share_left();
        if let Poll::Ready(v) = f.poll(cx) {
            return Poll::Ready(Ok(v));
        }
        // `f` has used up the share, so the sleep would not say that it is over, now or in any later poll. If nothing was
        // left before `f` either, the sleep answers as usual: a loop of limits that are over must leave its poll.
        if had && !share_left() && Instant::now() >= end.deadline() {
            return Poll::Ready(Err(Elapsed));
        }
        Pin::new(end).poll(cx).map(|()| Err(Elapsed))
    }
}

/// Which of two futures was ready first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Either<A, B> {
    Left(A),
    Right(B),
}

/// Who is asked first in the next poll.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    A,
    B,
}

/// See [`select`].
#[must_use = "a future does nothing unless it is awaited"]
pub struct Select<A, B> {
    a: A,
    b: B,
    turn: Turn,
}

impl<A, B> Select<A, B> {
    fn parts(self: Pin<&mut Self>) -> (Pin<&mut A>, Pin<&mut B>, &mut Turn) {
        // SAFETY: `a` and `b` are pinned with the struct (see the top of the file). `turn` is a plain value.
        unsafe {
            let this = self.get_unchecked_mut();
            (Pin::new_unchecked(&mut this.a), Pin::new_unchecked(&mut this.b), &mut this.turn)
        }
    }
}

/// The first of two futures to be ready. `a` is asked first, so put what must not be passed over there, such as a stop
/// signal. There is one exception: when `a` itself used up the 128 calls of a poll and is still not ready, the next poll
/// asks `b` first.
///
/// If `a` is ready each time, a loop of `select`s never looks at `b`. In a loop, put the one that is seldom ready first.
/// A `select` that is made anew in each round has forgotten whose turn it was: `docs/rt2-guide.md`, "128 calls in one
/// poll", shows what that can hide.
pub fn select<A: Future, B: Future>(a: A, b: B) -> Select<A, B> {
    Select { a, b, turn: Turn::A }
}

impl<A: Future, B: Future> Future for Select<A, B> {
    type Output = Either<A::Output, B::Output>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let (a, b, turn) = self.parts();
        let had = share_left();
        let left;
        if *turn == Turn::B {
            if let Poll::Ready(v) = b.poll(cx) {
                return Poll::Ready(Either::Right(v));
            }
            left = share_left();
            if let Poll::Ready(v) = a.poll(cx) {
                return Poll::Ready(Either::Left(v));
            }
        } else {
            if let Poll::Ready(v) = a.poll(cx) {
                return Poll::Ready(Either::Left(v));
            }
            left = share_left();
            if let Poll::Ready(v) = b.poll(cx) {
                return Poll::Ready(Either::Right(v));
            }
        }
        *turn = match (*turn, had, left) {
            // `a` has used up the share, so `b` was asked with nothing left.
            (Turn::A, true, false) => Turn::B,
            // The share was gone before: nobody had a turn. A new `select` in a loop can start like this every time, and
            // if it then turned to `b`, a `b` that is ready with the last call of each poll would hide `a` for good.
            (same, false, _) => same,
            _ => Turn::A,
        };
        Poll::Pending
    }
}

/// See [`join`].
#[must_use = "a future does nothing unless it is awaited"]
pub struct Join<A: Future, B: Future> {
    a: Option<A>,
    b: Option<B>,
    out: Outputs<A, B>,
}

struct Outputs<A: Future, B: Future> {
    x: Option<A::Output>,
    y: Option<B::Output>,
    b_first: bool,
}

type JoinParts<'a, A, B> = (Pin<&'a mut Option<A>>, Pin<&'a mut Option<B>>, &'a mut Outputs<A, B>);

impl<A: Future, B: Future> Join<A, B> {
    fn parts(self: Pin<&mut Self>) -> JoinParts<'_, A, B> {
        // SAFETY: `a` and `b` are pinned with the struct (see the top of the file); `ask` empties them with `Pin::set`, which
        // drops in place. `out` is never handed out pinned, so the values in it may move.
        unsafe {
            let this = self.get_unchecked_mut();
            (Pin::new_unchecked(&mut this.a), Pin::new_unchecked(&mut this.b), &mut this.out)
        }
    }
}

/// Run two futures at the same time and wait for both. Each is dropped as soon as it is ready.
pub fn join<A: Future, B: Future>(a: A, b: B) -> Join<A, B> {
    Join { a: Some(a), b: Some(b), out: Outputs { x: None, y: None, b_first: false } }
}

/// Poll `f` if it is still there. When it is ready, keep its value and drop it.
fn ask<F: Future>(mut f: Pin<&mut Option<F>>, out: &mut Option<F::Output>, cx: &mut Context<'_>) {
    if let Some(running) = f.as_mut().as_pin_mut() {
        if let Poll::Ready(v) = running.poll(cx) {
            *out = Some(v);
            f.set(None);
        }
    }
}

impl<A: Future, B: Future> Future for Join<A, B> {
    type Output = (A::Output, B::Output);
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let (a, b, out) = self.parts();
        let had = share_left();
        let left;
        if out.b_first {
            ask(b, &mut out.y, cx);
            left = share_left();
            ask(a, &mut out.x, cx);
        } else {
            ask(a, &mut out.x, cx);
            left = share_left();
            ask(b, &mut out.y, cx);
        }
        // Who was asked second with nothing left goes first next time. Without a share at all nobody had a turn.
        if had {
            out.b_first = !left && !out.b_first;
        }
        if out.x.is_some() && out.y.is_some() {
            return Poll::Ready((out.x.take().expect("checked"), out.y.take().expect("checked")));
        }
        Poll::Pending
    }
}

/// Run all futures at the same time and wait for every one. The results keep the order of the futures. Each wake
/// polls all that are not done yet, so this is for a handful; `spawn` the rest and join the handles.
pub async fn join_all<F: Future>(all: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut running: Vec<Option<Pin<Box<F>>>> = all.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut done: Vec<Option<F::Output>> = running.iter().map(|_| None).collect();
    let mut first = 0;
    poll_fn(|cx| {
        // The first one that was asked with nothing left.
        let mut missed = None;
        let mut waiting = false;
        for i in (first..running.len()).chain(0..first) {
            let Some(f) = &mut running[i] else { continue };
            if missed.is_none() && !share_left() {
                missed = Some(i);
            }
            if let Poll::Ready(v) = f.as_mut().poll(cx) {
                done[i] = Some(v);
                running[i] = None;
            } else {
                waiting = true;
            }
        }
        first = missed.unwrap_or(0);
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    done.into_iter().map(|v| v.expect("every future is ready")).collect()
}

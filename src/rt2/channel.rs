//! A bounded channel into the runtime's thread, from any thread.
//!
//! Values go through a small ring in `channel/ring.rs`. While values keep coming, neither side takes a lock: the mutex
//! around the receiver's waker is touched only when the receiver has to wait, and by the one sender that ends the wait.
//!
//! No wake is lost because each side writes first and then looks at what the other one writes. The receiver swaps
//! `waiting` to true and then reads the ring's `tail` (in `Ring::pop`) and `closed`. A sender moves `tail` (in
//! `Ring::push`), or the last one swaps `closed`, and then reads `waiting`. All of these are `SeqCst`, so they have one
//! order that every thread agrees on, and in it one of the two writes comes first: the other side sees it. A receiver
//! that goes away does the same with a sender: it swaps `closed` and then reads `tail`, the sender moves `tail` and then
//! reads `closed`. For this every write of `waiting`, `closed` and `tail` has to be `SeqCst`, and those looks.
//!
//! Sending never waits. A task that wants to wait for room uses a channel of `tokio::sync`, which runs on `rt2` as it is.
//! If the kernel stops a sending thread in the few instructions in which it stores a value, a receiver that has come to
//! that value spins until the thread runs again: give senders and the runtime different cores.

mod ring;

use ring::Ring;
use std::future::poll_fn;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// Why a value was not sent, with the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrySendError<T> {
    /// The receiver is behind by the channel's whole capacity. A receive on another thread that has not returned yet may
    /// count as not done.
    Full(T),
    /// The receiver is gone.
    Closed(T),
}

impl<T> std::fmt::Display for TrySendError<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TrySendError::Full(_) => "the channel is full",
            TrySendError::Closed(_) => "the receiver is gone",
        })
    }
}

impl<T: std::fmt::Debug> std::error::Error for TrySendError<T> {}

struct Chan<T> {
    queue: Ring<T>,
    /// Held for each value that `clear` takes, because the ring gives values to one thread at a time.
    drain: Mutex<()>,
    senders: AtomicUsize,
    /// No sender is left, or the receiver is gone.
    closed: AtomicBool,
    /// The receiver found nothing and `waker` is to be woken.
    waiting: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl<T> Chan<T> {
    /// Drop what nobody can receive any more: for the receiver that goes, and for a sender that has read `closed` as true.
    /// Several threads may do it at the same time.
    fn clear(&self) {
        /// Goes on when the `Drop` of a value panics.
        struct Rest<'a, T>(&'a Chan<T>);
        impl<T> Drop for Rest<'_, T> {
            fn drop(&mut self) {
                while self.0.take_left().is_some() {}
            }
        }
        let rest = Rest(self);
        while rest.0.take_left().is_some() {}
    }

    /// One value for `clear`. The lock is free again when it returns, so no code of a value runs under it.
    fn take_left(&self) -> Option<T> {
        let _one = self.drain.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the lock puts the calls from here one after another. The receiver's own calls came before all of them:
        // it is the one that goes, or this is a sender that has read the `closed` which the receiver wrote after its last
        // call. The last sender writes `closed` too, but then there is no sender left to read it.
        unsafe { self.queue.pop() }
    }

    fn waker(&self) -> MutexGuard<'_, Option<Waker>> {
        self.waker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// To be called after a change that the receiver must see.
    fn notify(&self) {
        // Pairs with the swap in `look`: either the receiver sees the change, which was `SeqCst` too, or this sees `waiting`.
        if self.waiting.load(Ordering::SeqCst) && self.waiting.swap(false, Ordering::SeqCst) {
            // Cloned under the lock, because `look` counts on it staying there. Only a waker whose `clone` itself uses this
            // channel could wait for this lock on the same thread; a waker has no reason to.
            let waker = self.waker().clone();
            if let Some(w) = waker {
                w.wake();
            }
        }
    }
}

/// The sending end. Clone it for each thread.
pub struct Sender<T>(Arc<Chan<T>>);

/// The receiving end.
pub struct Receiver<T> {
    chan: Arc<Chan<T>>,
    /// Same as in `Chan::waker`, so that waiting again as the same task takes no lock.
    waker: Option<Waker>,
}

/// A channel that holds at most `capacity` values (at least one).
pub fn channel<T>(capacity: usize) -> (Sender<T>, Receiver<T>) {
    let chan = Arc::new(Chan {
        queue: Ring::new(capacity.max(1)),
        drain: Mutex::new(()),
        senders: AtomicUsize::new(1),
        closed: AtomicBool::new(false),
        waiting: AtomicBool::new(false),
        waker: Mutex::new(None),
    });
    (Sender(chan.clone()), Receiver { chan, waker: None })
}

impl<T> Sender<T> {
    /// Never blocks. A full channel gives the value back: the sender decides whether to drop it or to try again.
    /// `Ok` means that the value is in the channel, not that it will be received: the receiver may go away before.
    pub fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        if self.0.closed.load(Ordering::Acquire) {
            return Err(TrySendError::Closed(value));
        }
        self.0.queue.push(value).map_err(TrySendError::Full)?;
        self.0.notify();
        // The receiver may have gone after the look above and before the push, and then it has not dropped this value.
        // Pairs with the swap in its `Drop`: either it sees that `push` has moved `tail`, or this sees `closed`.
        if self.0.closed.load(Ordering::SeqCst) {
            self.0.clear();
        }
        Ok(())
    }
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.0.senders.fetch_add(1, Ordering::Relaxed);
        Sender(self.0.clone())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        if self.0.senders.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.0.closed.swap(true, Ordering::SeqCst);
            self.0.notify();
        }
    }
}

impl<T> Receiver<T> {
    /// The next value, or `None` once every sender is gone and the channel is empty. A `recv` that is dropped before it
    /// is ready has taken nothing. Each value counts toward the 128 calls of the task's poll, as a read from a socket
    /// does. After them it says `Pending` once, although a value may be there; [`try_recv`](Self::try_recv) never does.
    pub async fn recv(&mut self) -> Option<T> {
        poll_fn(|cx| self.poll_recv(cx)).await
    }

    /// A value if one is there. `None` says nothing about the senders.
    pub fn try_recv(&mut self) -> Option<T> {
        self.take()
    }

    fn take(&mut self) -> Option<T> {
        // SAFETY: `&mut self` puts the receiver's calls one after another, and nobody else takes a value while it lives:
        // `clear` runs after its `Drop` has begun.
        unsafe { self.chan.queue.pop() }
    }

    /// See [`recv`](Self::recv).
    pub fn poll_recv(&mut self, cx: &mut Context<'_>) -> Poll<Option<T>> {
        // Outside of a runtime nobody counts.
        let full = super::with_local_if_present(|l| l.io.is_full().then(|| l.io.clone()));
        if let Some(io) = full.flatten() {
            io.refuse(cx);
            return Poll::Pending;
        }
        let got = self.look(cx);
        if got.is_ready() {
            super::with_local_if_present(|l| l.io.count());
        }
        got
    }

    fn look(&mut self, cx: &mut Context<'_>) -> Poll<Option<T>> {
        if let Some(v) = self.take() {
            return Poll::Ready(Some(v));
        }
        if !self.waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
            // Cloned before the lock and dropped after it: a waker can run any code.
            let (shared, own) = (cx.waker().clone(), cx.waker().clone());
            let old = self.chan.waker().replace(shared);
            drop((old, self.waker.replace(own)));
        }
        // Pairs with the look in `notify`: whoever has not seen this has sent or closed before the two looks below.
        self.chan.waiting.swap(true, Ordering::SeqCst);
        // `closed` before the last look: what was sent before the close is then in the queue.
        let closed = self.chan.closed.load(Ordering::SeqCst);
        match self.take() {
            Some(v) => {
                self.chan.waiting.store(false, Ordering::SeqCst);
                Poll::Ready(Some(v))
            }
            None if closed => Poll::Ready(None),
            None => Poll::Pending,
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        // Pairs with the last look at `closed` in `try_send`, which comes after its push: a sender that has not seen this
        // has claimed its place before `clear` looks, and `clear` waits for the value and drops it.
        self.chan.closed.swap(true, Ordering::SeqCst);
        // Taken before the values go, so that it goes too if the `Drop` of a value panics.
        let _waker = self.chan.waker().take();
        self.chan.clear();
    }
}

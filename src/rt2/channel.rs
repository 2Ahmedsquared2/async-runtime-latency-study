//! A bounded channel into the runtime's thread, from any thread.
//!
//! Values go through `crossbeam_queue::ArrayQueue`. While values keep coming, neither side takes a lock: the mutex
//! around the receiver's waker is touched only when the receiver has to wait, and by the one sender that ends the wait.
//!
//! Sending never waits. A task that wants to wait for room uses a channel of `tokio::sync`, which runs on `rt2` as it is.
//! If the kernel stops a sending thread in the few instructions in which it stores a value, a receiver that has come to
//! that value spins until the thread runs again: give senders and the runtime different cores.

mod ring;

use crossbeam_queue::ArrayQueue;
use std::future::poll_fn;
use std::sync::atomic::{fence, AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// Why a value was not sent, with the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrySendError<T> {
    /// The receiver is behind by the channel's whole capacity.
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
    queue: ArrayQueue<T>,
    senders: AtomicUsize,
    /// No sender is left, or the receiver is gone.
    closed: AtomicBool,
    /// The receiver found nothing and `waker` is to be woken.
    waiting: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl<T> Chan<T> {
    /// Drop what nobody can receive any more. Several threads may do it at the same time.
    fn clear(&self) {
        /// Goes on when the `Drop` of a value panics.
        struct Rest<'a, T>(&'a ArrayQueue<T>);
        impl<T> Drop for Rest<'_, T> {
            fn drop(&mut self) {
                while self.0.pop().is_some() {}
            }
        }
        let rest = Rest(&self.queue);
        while rest.0.pop().is_some() {}
    }

    fn waker(&self) -> MutexGuard<'_, Option<Waker>> {
        self.waker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// To be called after a change that the receiver must see.
    fn notify(&self) {
        // Pairs with the fence in `poll_recv`: either the receiver sees the change, or this sees `waiting`.
        fence(Ordering::SeqCst);
        if self.waiting.load(Ordering::Relaxed) && self.waiting.swap(false, Ordering::AcqRel) {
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
        queue: ArrayQueue::new(capacity.max(1)),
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
        // Pairs with the fence in its `Drop`: either it sees the value, or this sees `closed`.
        if self.0.closed.load(Ordering::Acquire) {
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
            self.0.closed.store(true, Ordering::Release);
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
        self.chan.queue.pop()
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
        if let Some(v) = self.chan.queue.pop() {
            return Poll::Ready(Some(v));
        }
        if !self.waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
            // Cloned before the lock and dropped after it: a waker can run any code.
            let (shared, own) = (cx.waker().clone(), cx.waker().clone());
            let old = self.chan.waker().replace(shared);
            drop((old, self.waker.replace(own)));
        }
        self.chan.waiting.store(true, Ordering::Relaxed);
        // Pairs with the fence in `notify`. `ArrayQueue::pop` happens to have one too, but after the look at `closed`.
        fence(Ordering::SeqCst);
        // `closed` before the last look: what was sent before the close is then in the queue.
        let closed = self.chan.closed.load(Ordering::Acquire);
        match self.chan.queue.pop() {
            Some(v) => {
                self.chan.waiting.store(false, Ordering::Relaxed);
                Poll::Ready(Some(v))
            }
            None if closed => Poll::Ready(None),
            None => Poll::Pending,
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        self.chan.closed.store(true, Ordering::Release);
        // Pairs with the fence in `notify`, which every `try_send` passes between its push and its last look at `closed`.
        fence(Ordering::SeqCst);
        // Taken before the values go, so that it goes too if the `Drop` of a value panics.
        let _waker = self.chan.waker().take();
        self.chan.clear();
    }
}

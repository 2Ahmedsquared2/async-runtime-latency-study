//! A bounded channel into the runtime's thread, from any thread.
//!
//! Values go through `crossbeam_queue::ArrayQueue`. While values keep coming, neither side takes a lock: the mutex
//! around the receiver's waker is touched only when the receiver has to wait, and by the one sender that ends the wait.

use crossbeam_queue::ArrayQueue;
use std::future::poll_fn;
use std::sync::atomic::{fence, AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

/// Why a value was not sent, with the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrySendError<T> {
    /// The receiver is behind by the channel's whole capacity.
    Full(T),
    /// The receiver is gone.
    Closed(T),
}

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
    /// To be called after a change that the receiver must see.
    fn notify(&self) {
        // Pairs with the fence in `poll_recv`: either the receiver sees the change, or this sees `waiting`.
        fence(Ordering::SeqCst);
        if self.waiting.load(Ordering::Relaxed) && self.waiting.swap(false, Ordering::AcqRel) {
            let waker = self.waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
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
    /// Values given since the task last had to wait.
    row: u32,
}

/// After this many values in a row `recv` lets the other tasks and the sockets have a turn. Without it a sender that is
/// never slower than the receiver would keep the core.
const MAX_ROW: u32 = 128;

/// A channel that holds at most `capacity` values (at least one).
pub fn channel<T>(capacity: usize) -> (Sender<T>, Receiver<T>) {
    let chan = Arc::new(Chan {
        queue: ArrayQueue::new(capacity.max(1)),
        senders: AtomicUsize::new(1),
        closed: AtomicBool::new(false),
        waiting: AtomicBool::new(false),
        waker: Mutex::new(None),
    });
    (Sender(chan.clone()), Receiver { chan, waker: None, row: 0 })
}

impl<T> Sender<T> {
    /// Never blocks. A full channel gives the value back: the sender decides whether to drop it or to try again.
    pub fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        if self.0.closed.load(Ordering::Acquire) {
            return Err(TrySendError::Closed(value));
        }
        self.0.queue.push(value).map_err(TrySendError::Full)?;
        self.0.notify();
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
    /// The next value, or `None` once every sender is gone and the channel is empty. Safe to cancel. Now and
    /// then it lets other tasks run first, although a value is there; [`try_recv`](Self::try_recv) never does.
    pub async fn recv(&mut self) -> Option<T> {
        poll_fn(|cx| self.poll_recv(cx)).await
    }

    pub fn try_recv(&mut self) -> Option<T> {
        self.chan.queue.pop()
    }

    pub fn poll_recv(&mut self, cx: &mut Context<'_>) -> Poll<Option<T>> {
        if self.row == MAX_ROW {
            self.row = 0;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        self.row += 1;
        if let Some(v) = self.chan.queue.pop() {
            return Poll::Ready(Some(v));
        }
        if !self.waker.as_ref().is_some_and(|w| w.will_wake(cx.waker())) {
            let old = self.chan.waker.lock().unwrap_or_else(PoisonError::into_inner).replace(cx.waker().clone());
            drop((old, self.waker.replace(cx.waker().clone())));
        }
        self.chan.waiting.store(true, Ordering::Relaxed);
        fence(Ordering::SeqCst);
        // `closed` before the last look: what was sent before the close is then in the queue.
        let closed = self.chan.closed.load(Ordering::Acquire);
        match self.chan.queue.pop() {
            Some(v) => {
                self.chan.waiting.store(false, Ordering::Relaxed);
                Poll::Ready(Some(v))
            }
            None if closed => Poll::Ready(None),
            None => {
                self.row = 0;
                Poll::Pending
            }
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        self.chan.closed.store(true, Ordering::Release);
    }
}

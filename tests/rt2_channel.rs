//! The channel of `rt2` alone: no runtime and no clock. The receiver is polled by hand with a waker that counts, so a lost
//! wake is a wrong number after the other threads have ended, not a time limit that passes.
//!
//! What has to hold: a receiver that was told `Pending` is woken by the next value and by the end of the last sender; a
//! value sent while the receiver goes away is dropped, once; and room made by a receive is there for the next send.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{channel, Receiver, Sender, TrySendError};
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe, RefUnwindSafe, UnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

/// Of a test in which threads meet. Under Miri every seed is one more order of the threads for each round.
const ROUNDS: usize = if cfg!(miri) { 6 } else { 20_000 };

#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

impl Wakes {
    fn new() -> (Arc<Wakes>, Waker) {
        let wakes = Arc::new(Wakes::default());
        (wakes.clone(), wakes.into())
    }

    fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// Lets its threads go together. Each then waits a number of turns that changes with the round, which moves the few
/// instructions that matter against each other.
struct Gate {
    here: AtomicUsize,
    all: usize,
    round: usize,
}

impl Gate {
    fn new(all: usize, round: usize) -> Self {
        Gate { here: AtomicUsize::new(0), all, round }
    }

    fn pass(&self, thread: usize) {
        self.here.fetch_add(1, Ordering::AcqRel);
        let mut looks = 0_u32;
        while self.here.load(Ordering::Acquire) < self.all {
            looks += 1;
            if cfg!(miri) || looks.is_multiple_of(256) {
                std::thread::yield_now();
            } else {
                std::hint::spin_loop();
            }
        }
        if !cfg!(miri) {
            (0..self.round / 16_usize.pow(u32::try_from(thread).unwrap()) % 16).for_each(|_| std::hint::spin_loop());
        }
    }
}

fn poll<T>(rx: &mut Receiver<T>, waker: &Waker) -> Poll<Option<T>> {
    rx.poll_recv(&mut Context::from_waker(waker))
}

/// Counts its drops.
struct Count(Arc<AtomicUsize>);

impl Drop for Count {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// `f` on a thread of its own: a lock taken twice is then a failed test and not a job that never ends.
fn ends(what: &str, f: impl FnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    let t = std::thread::spawn(move || {
        f();
        let _ = tx.send(());
    });
    // Miri says itself that every thread is stuck, and its clock is not the one on the wall.
    if !cfg!(miri) && rx.recv_timeout(Duration::from_secs(60)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
        panic!("{what} does not end");
    }
    if let Err(e) = t.join() {
        std::panic::resume_unwind(e);
    }
}

/// Each of `senders` threads sends one value while the receiver is polled once.
fn a_value_against_a_poll(senders: usize, other_waker_first: bool) {
    for round in 0..ROUNDS {
        let (tx, mut rx) = channel(senders);
        let (wakes, waker) = Wakes::new();
        if other_waker_first {
            assert!(poll(&mut rx, &Wakes::new().1).is_pending());
        }
        let gate = Gate::new(senders + 1, round);
        let first = std::thread::scope(|s| {
            for i in 0..senders {
                let (tx, gate) = (&tx, &gate);
                s.spawn(move || {
                    gate.pass(i + 1);
                    tx.try_send(i).unwrap();
                });
            }
            gate.pass(0);
            poll(&mut rx, &waker)
        });
        // Every sender has returned here.
        let mut got = Vec::new();
        match first {
            Poll::Pending => assert!(wakes.count() >= 1, "round {round}: a value was sent and the receiver that waits was not woken"),
            Poll::Ready(v) => got.push(v.expect("no sender has gone")),
        }
        while got.len() < senders {
            match poll(&mut rx, &waker) {
                Poll::Ready(Some(v)) => got.push(v),
                other => panic!("round {round}: {other:?} after {got:?}, and {senders} values were sent"),
            }
        }
        got.sort_unstable();
        assert_eq!(got, (0..senders).collect::<Vec<_>>());
        assert!(poll(&mut rx, &waker).is_pending());
    }
}

#[test]
fn a_value_sent_while_the_receiver_begins_to_wait_wakes_it() {
    a_value_against_a_poll(1, false);
}

#[test]
fn one_of_two_values_sent_while_the_receiver_begins_to_wait_wakes_it() {
    a_value_against_a_poll(2, false);
}

#[test]
fn a_value_wakes_the_waker_of_the_last_poll() {
    a_value_against_a_poll(1, true);
    a_value_against_a_poll(2, true);
}

#[test]
fn the_last_sender_that_goes_while_the_receiver_begins_to_wait_wakes_it() {
    for round in 0..ROUNDS {
        let (tx, mut rx) = channel::<u8>(1);
        let (wakes, waker) = Wakes::new();
        let gate = Gate::new(2, round);
        let first = std::thread::scope(|s| {
            s.spawn(|| {
                let tx = tx;
                gate.pass(1);
                drop(tx);
            });
            gate.pass(0);
            poll(&mut rx, &waker)
        });
        match first {
            Poll::Pending => assert!(wakes.count() >= 1, "round {round}: the last sender has gone and the receiver that waits was not woken"),
            Poll::Ready(v) => assert_eq!(v, None),
        }
        assert_eq!(poll(&mut rx, &waker), Poll::Ready(None));
    }
}

#[test]
fn what_was_sent_before_the_last_sender_went_comes_before_the_end() {
    for round in 0..ROUNDS {
        let (tx, mut rx) = channel(3);
        let (wakes, waker) = Wakes::new();
        let gate = Gate::new(2, round);
        let mut got = Vec::new();
        // The wakes before the poll that said `Pending`.
        let waits = std::thread::scope(|s| {
            s.spawn(|| {
                let tx = tx;
                gate.pass(1);
                (0..3).for_each(|i| tx.try_send(i).unwrap());
            });
            gate.pass(0);
            loop {
                let before = wakes.count();
                match poll(&mut rx, &waker) {
                    Poll::Pending => break Some(before),
                    Poll::Ready(v) => got.push(v),
                }
                if got.last() == Some(&None) {
                    break None;
                }
            }
        });
        if let Some(before) = waits {
            assert!(wakes.count() > before, "round {round}: the receiver waits after {got:?} and was not woken");
            while got.last() != Some(&None) {
                match poll(&mut rx, &waker) {
                    Poll::Ready(v) => got.push(v),
                    Poll::Pending => panic!("round {round}: the sender has gone and the receiver waits after {got:?}"),
                }
            }
        }
        assert_eq!(got, [Some(0), Some(1), Some(2), None], "round {round}");
    }
}

#[test]
fn values_sent_while_the_receiver_goes_are_all_dropped_before_the_senders_go() {
    for round in 0..ROUNDS {
        let (tx, rx) = channel(3);
        let n = Arc::new(AtomicUsize::new(0));
        let gate = Gate::new(3, round);
        std::thread::scope(|s| {
            for i in 1..3 {
                let (tx, n, gate) = (&tx, &n, &gate);
                s.spawn(move || {
                    gate.pass(i);
                    for _ in 0..2 {
                        // Refused or not: it has to go.
                        let _ = tx.try_send(Count(n.clone()));
                    }
                });
            }
            gate.pass(0);
            drop(rx);
        });
        assert_eq!(n.load(Ordering::Relaxed), 4, "round {round}: a value stays in a channel without a receiver, or is dropped twice");
        drop(tx);
        assert_eq!(n.load(Ordering::Relaxed), 4);
    }
}

/// Sends on its own channel when it is dropped.
struct SendsInDrop(Option<Sender<SendsInDrop>>, Arc<AtomicUsize>);

impl Drop for SendsInDrop {
    fn drop(&mut self) {
        self.1.fetch_add(1, Ordering::Relaxed);
        if let Some(tx) = self.0.take() {
            let sent = tx.try_send(SendsInDrop(None, self.1.clone()));
            assert!(matches!(sent, Err(TrySendError::Closed(_))), "a value was dropped by the channel while its receiver lives");
        }
    }
}

#[test]
fn a_value_may_send_on_its_own_channel_when_it_is_dropped() {
    ends("a channel whose values send in their drop", || {
        let n = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = channel(4);
        for _ in 0..3 {
            assert!(tx.try_send(SendsInDrop(Some(tx.clone()), n.clone())).is_ok());
        }
        drop(rx);
        assert_eq!(n.load(Ordering::Relaxed), 6);
        // The same against a sender, which may be the one that drops the value.
        for round in 0..ROUNDS {
            let (tx, rx) = channel(1);
            let gate = Gate::new(2, round);
            let n = Arc::new(AtomicUsize::new(0));
            std::thread::scope(|s| {
                s.spawn(|| {
                    let value = SendsInDrop(Some(tx.clone()), n.clone());
                    gate.pass(1);
                    let _ = tx.try_send(value);
                });
                gate.pass(0);
                drop(rx);
            });
            assert_eq!(n.load(Ordering::Relaxed), 2, "round {round}");
        }
    });
}

#[test]
fn a_value_that_panics_when_it_is_dropped_leaves_no_other_behind() {
    struct Panics(#[allow(dead_code)] Count, bool);
    impl Drop for Panics {
        fn drop(&mut self) {
            assert!(!self.1, "a value that panics");
        }
    }
    for which in 0..3 {
        let n = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = channel(3);
        for i in 0..3 {
            assert!(tx.try_send(Panics(Count(n.clone()), i == which)).is_ok());
        }
        assert!(catch_unwind(AssertUnwindSafe(|| drop(rx))).is_err());
        assert_eq!(n.load(Ordering::Relaxed), 3, "value {which} panics");
        // The channel still answers.
        assert!(matches!(tx.try_send(Panics(Count(n.clone()), false)), Err(TrySendError::Closed(_))));
    }
}

#[test]
fn a_value_may_drop_the_receiver_of_another_channel() {
    ends("a channel whose value holds a receiver", || {
        let n = Arc::new(AtomicUsize::new(0));
        let (inner_tx, inner_rx) = channel(3);
        for _ in 0..3 {
            assert!(inner_tx.try_send(Count(n.clone())).is_ok());
        }
        let (tx, rx) = channel(1);
        assert!(tx.try_send(inner_rx).is_ok());
        drop(rx);
        assert_eq!(n.load(Ordering::Relaxed), 3);
        assert!(matches!(inner_tx.try_send(Count(n.clone())), Err(TrySendError::Closed(_))));
    });
}

#[test]
fn a_receive_makes_room_for_the_next_send() {
    for capacity in [1, 2, 3] {
        // On one thread.
        let (tx, mut rx) = channel(capacity);
        for i in 0..capacity {
            assert_eq!(tx.try_send(i), Ok(()));
        }
        for i in 0..if cfg!(miri) { 20 } else { 1_000 } {
            assert_eq!(tx.try_send(usize::MAX), Err(TrySendError::Full(usize::MAX)), "capacity {capacity}");
            assert_eq!(rx.try_recv(), Some(i));
            assert_eq!(tx.try_send(capacity + i), Ok(()), "capacity {capacity}");
        }
        // The receive on another thread, which says how many it has done.
        let values = if cfg!(miri) { 40 } else { 200_000 };
        let (tx, mut rx) = channel(capacity);
        let received = AtomicUsize::new(0);
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 0..values {
                    let got = loop {
                        match rx.try_recv() {
                            Some(v) => break v,
                            None => std::thread::yield_now(),
                        }
                    };
                    assert_eq!(got, i);
                    received.store(i + 1, Ordering::Release);
                }
            });
            for i in 0..values {
                while i - received.load(Ordering::Acquire) >= capacity {
                    std::thread::yield_now();
                }
                assert_eq!(tx.try_send(i), Ok(()), "capacity {capacity}: full although a receive had made room");
            }
        });
    }
}

/// Compiles or not: what a program may do with the two ends.
fn _traits<T>() {
    fn needs<X: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe>() {}
    fn needs_threads<X: Send + Sync>() {}
    fn needs_unwind<X: UnwindSafe + RefUnwindSafe>() {}
    needs::<Sender<u8>>();
    needs::<Receiver<u8>>();
    // A value has to be `Send` for that and nothing more.
    needs_threads::<Sender<Cell<u8>>>();
    needs_threads::<Receiver<Cell<u8>>>();
    needs_unwind::<Sender<T>>();
    needs_unwind::<Receiver<T>>();
}

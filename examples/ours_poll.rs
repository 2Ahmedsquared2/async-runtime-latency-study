//! What a poll costs on `ours` (src/tpc.rs), at four loads. scripts/ours_poll_before_after.py builds this file with two versions of the runtime.
//!
//! Usage: ours_poll <case> <polls>, prints nanoseconds: the median and the 99th percentile over batches or wakes.
//! `main`: the main future alone, which yields; per poll, over batches of 1,000.
//! `expected`: one spawned task that yields beside a main future that waits; per poll, over batches of 1,000.
//! `peak`: 64 such tasks, as many as one turn of the loop may poll.
//! `idle`: another thread wakes the waiting main future every 20 us; from before the wake to the poll, per wake.
//! `burst`: another thread wakes 1,000 waiting tasks in a row; from before the first wake to the last poll, divided by 1,000, per burst.
use async_runtime_latency::tpc::{spawn_local, yield_now, Config, Pin, Runtime};
use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Release}};
use std::sync::{mpsc, Arc};
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

const BATCH: u64 = 1_000;

/// Notes the time of every 1,000th poll.
struct Batches { polls: Cell<u64>, last: Cell<Instant>, ns: RefCell<Vec<f64>> }
impl Batches {
    fn new() -> Self { Batches { polls: Cell::new(0), last: Cell::new(Instant::now()), ns: RefCell::default() } }
    fn poll(&self) {
        self.polls.set(self.polls.get() + 1);
        if self.polls.get().is_multiple_of(BATCH) {
            let now = Instant::now();
            self.ns.borrow_mut().push((now - self.last.replace(now)).as_nanos() as f64 / BATCH as f64);
        }
    }
}

fn yielding(rt: &Runtime, tasks: usize, polls: u64) -> Vec<f64> {
    let b = Rc::new(Batches::new());
    rt.block_on(async {
        if tasks == 0 {
            while b.polls.get() < polls { yield_now().await; b.poll(); }
            return;
        }
        let handles: Vec<_> = (0..tasks).map(|_| { let b = b.clone();
            spawn_local(async move { while b.polls.get() < polls { yield_now().await; b.poll(); } }).unwrap() }).collect();
        for h in handles { h.await; }
    });
    b.ns.take()
}

/// `tasks` futures wait; the other thread writes the time, wakes them all, and waits until each was polled. 0: the main future itself.
fn woken(rt: &Runtime, tasks: usize, rounds: u64) -> Vec<f64> {
    let base = Instant::now();
    let (sent, done) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let (tx, rx) = mpsc::channel::<Waker>();
    let n = tasks.max(1);
    let thread = std::thread::spawn({ let (sent, done) = (sent.clone(), done.clone()); move || {
        // It starts with the pin of the runtime's thread, and would share that CPU.
        assert!(core_affinity::set_for_current(core_affinity::CoreId { id: 2 }), "no CPU 2");
        let wakers: Vec<Waker> = (0..n).map(|_| rx.recv().unwrap()).collect();
        for round in 1..=rounds {
            let from = Instant::now();
            while from.elapsed() < Duration::from_micros(20) { std::hint::spin_loop(); }
            sent.store(base.elapsed().as_nanos() as u64, Release);
            for w in &wakers { w.wake_by_ref(); }
            while done.load(Acquire) != round { std::hint::spin_loop(); }
        }
    }});
    let (polled, ns) = (Rc::new(Cell::new(0u64)), Rc::new(RefCell::new(Vec::new())));
    let waiting = || { let (tx, sent, done, polled, ns) = (tx.clone(), sent.clone(), done.clone(), polled.clone(), ns.clone());
        let (mut first, mut mine) = (true, 0);
        poll_fn(move |cx| {
            if first { first = false; tx.send(cx.waker().clone()).unwrap(); return Poll::Pending; }
            mine += 1;
            polled.set(polled.get() + 1);
            if polled.get().is_multiple_of(n as u64) {
                ns.borrow_mut().push((base.elapsed().as_nanos() as u64 - sent.load(Acquire)) as f64 / n as f64);
                done.store(mine, Release);
            }
            if mine == rounds { Poll::Ready(()) } else { Poll::Pending }
        })
    };
    rt.block_on(async {
        if tasks == 0 { return waiting().await; }
        let handles: Vec<_> = (0..tasks).map(|_| spawn_local(waiting()).unwrap()).collect();
        for h in handles { h.await; }
    });
    thread.join().unwrap();
    ns.take()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let polls: u64 = a.get(2).and_then(|n| n.parse().ok()).unwrap_or(0);
    if a.len() != 3 || polls < 100 * BATCH { eprintln!("usage: ours_poll main|expected|peak|idle|burst <polls, at least 100000>"); std::process::exit(2); }
    let rt = Runtime::new(Config { core: Some(1), ..Config::default() });
    assert_eq!(rt.pin(), Pin::Pinned(1));
    let mut ns = match a[1].as_str() {
        "main" => yielding(&rt, 0, polls),
        "expected" => yielding(&rt, 1, polls),
        "peak" => yielding(&rt, 64, polls),
        "idle" => woken(&rt, 0, polls / 100), // a wake costs 20 us of waiting
        "burst" => woken(&rt, 1_000, polls / 1_000),
        other => { eprintln!("no case {other}"); std::process::exit(2) }
    };
    ns.remove(0); // from before the first poll
    ns.sort_by(f64::total_cmp);
    println!("{:.2} {:.2}", ns[ns.len() / 2], ns[ns.len() * 99 / 100]);
}

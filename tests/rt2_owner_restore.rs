//! Its own binary: it counts on the process-wide runtime id coming round (`--features rt2`).
#![cfg(feature = "rt2")]
use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::task::{Poll, Waker};
use std::time::Duration;

fn rt() -> Runtime {
    Runtime::with_config(Config { idle: Idle::NeverPark, ..Config::default() })
}

// A runtime dropped outside any `block_on` must leave the thread a non-owner. If it did not, a
// later runtime that reuses its id would lose a wake sent from this thread outside its `block_on`.
#[test]
#[cfg_attr(miri, ignore)] // 256 runtimes, each with an eventfd
#[allow(clippy::async_yields_async, reason = "the handle is returned unawaited on purpose")]
fn a_runtime_dropped_outside_block_on_leaves_the_thread_a_non_owner() {
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let a = rt(); // the first runtime of this process: id 1
        drop(a);
        let fillers: Vec<Runtime> = (0..254).map(|_| rt()).collect(); // ids 2..=255
        let b = rt(); // the id comes round, skips 0, and reuses 1
        let flag = Rc::new(Cell::new(false));
        let slot: Rc<RefCell<Option<Waker>>> = Rc::new(RefCell::new(None));
        let h = b.block_on({
            let (flag, slot) = (flag.clone(), slot.clone());
            async move {
                let h = rt2::spawn(std::future::poll_fn(move |cx| {
                    if flag.get() {
                        Poll::Ready(())
                    } else {
                        *slot.borrow_mut() = Some(cx.waker().clone());
                        Poll::Pending
                    }
                }));
                rt2::yield_now().await;
                h
            }
        });
        flag.set(true);
        slot.borrow_mut().take().expect("the task stored its waker").wake(); // outside b.block_on
        b.block_on(h);
        drop(b);
        drop(fillers);
        let _ = tx.send(());
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(()) => worker.join().unwrap(),
        Err(_) => panic!("the wake sent outside block_on was lost"),
    }
}

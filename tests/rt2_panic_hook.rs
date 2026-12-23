//! A panic hook is process-wide, so this check has its own binary (`--features rt2`).
#![cfg(feature = "rt2")]
use async_runtime_latency::rt2::{self, Config, Idle, Runtime};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Waker};

// A misuse panic in `JoinHandle::poll` (polled again after `Ready`) runs the panic hook. A hook
// that enters the runtime must not find `Local` still borrowed: the panic is raised only after
// the borrow ends. Miri judges the aliasing; natively this checks that the hook ran and the
// runtime still works afterwards.
#[test]
fn a_panic_hook_that_enters_the_runtime_during_a_join_handle_misuse_is_safe() {
    let hook_ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = hook_ran.clone();
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |_| {
        let _ = rt2::slab_capacity();
        seen.store(true, std::sync::atomic::Ordering::SeqCst);
    }));
    let rt = Runtime::with_config(Config { idle: Idle::NeverPark, ..Config::default() });
    rt.block_on(async {
        let mut h = rt2::spawn(async { 1u8 });
        assert_eq!((&mut h).await, 1);
        let mut cx = Context::from_waker(Waker::noop());
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = Pin::new(&mut h).poll(&mut cx);
        }));
        assert!(r.is_err(), "polling a handle after Ready must panic");
        assert_eq!(rt2::spawn(async { 2u8 }).await, 2, "the runtime still works after the misuse");
    });
    std::panic::set_hook(default);
    assert!(hook_ran.load(std::sync::atomic::Ordering::SeqCst), "the hook ran inside the runtime");
}

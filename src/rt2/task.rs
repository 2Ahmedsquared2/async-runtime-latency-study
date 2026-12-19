//! Task slab, join handles, and wakers for `rt2`.
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Await for the task's output.
pub struct JoinHandle<T> {
    _t: PhantomData<T>,
}

impl<T> Future for JoinHandle<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        panic!("rt2: JoinHandle is not implemented yet");
    }
}

/// Spawn `fut` onto the current runtime. The child goes through the run queue.
pub fn spawn<F: Future + 'static>(_fut: F) -> JoinHandle<F::Output> {
    panic!("rt2: spawn is not implemented yet");
}

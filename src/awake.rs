//! `awake: "turn"`: smol and compio kept awake by the loop that drives them, so that every turn looks at events once.
//! A task that is always ready (`spinner_us`) also keeps the thread awake, but both runtimes then run that task many times
//! between two looks: smol 200 times, compio `event_interval` times. Only public functions of the two libraries are used.
use std::future::Future;
use std::task::Poll;
use std::time::Duration;

/// The most tasks in one turn of smol. smol's own `run` lets in events after the same number.
const SMOL_TASKS: usize = 200;

/// Runs `body` and the tasks of `ex` on this thread until `body` ends. `turn` is called once per turn.
/// This future wakes itself, and `block_on` then polls the reactor without waiting before it polls the future again.
/// The exception: while another thread holds the reactor, that thread takes the events and wakes this one.
pub fn smol<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, mut turn: impl FnMut()) -> T {
    let mut body = std::pin::pin!(body);
    smol::block_on(std::future::poll_fn(|cx| {
        turn();
        if let Poll::Ready(v) = body.as_mut().poll(cx) { return Poll::Ready(v); }
        for _ in 0..SMOL_TASKS { if !ex.try_tick() { break; } }
        cx.waker().wake_by_ref();
        Poll::Pending
    }))
}

/// `Runtime::block_on` with one difference: it never waits for an event. `turn` is called once per turn.
/// A turn runs the ready tasks, at most `event_interval` of them.
pub fn compio<T: 'static>(rt: &compio::runtime::Runtime, body: impl Future<Output = T> + 'static, mut turn: impl FnMut()) -> T {
    rt.enter(|| {
        let body = rt.spawn(body);
        loop {
            turn();
            rt.run();
            if body.is_finished() { break; }
            rt.poll_with(Some(Duration::ZERO));
        }
        futures_lite::future::block_on(body).unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

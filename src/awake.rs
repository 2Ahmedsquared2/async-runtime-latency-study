//! `awake`: smol and compio kept awake so that every turn looks at events once. With `"turn"` the loop that drives them never waits.
//! With `"op"`, on compio only, its own loop runs and always has a finished operation to take.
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
/// smol's "async-io" thread holds it whenever no `block_on` runs, and a loop that never waits does not make it let go. A new timer does.
pub fn smol<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, mut turn: impl FnMut()) -> T {
    let mut body = std::pin::pin!(async {
        smol::Timer::after(Duration::from_millis(1)).await;
        body.await
    });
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

/// `Runtime::block_on` as it is, beside a task that waits again and again for an operation that is done at once: whether an empty
/// eventfd can be written to. The loop's wait for events then always ends at once. `turn` is called before each of these operations.
pub fn compio_op<T>(rt: &compio::runtime::Runtime, body: impl Future<Output = T>, mut turn: impl FnMut() + 'static) -> T {
    use compio::driver::{op::{Interest, PollOnce}, SharedFd};
    rt.block_on(async move {
        let fd = SharedFd::new(empty_eventfd());
        let awake = compio::runtime::spawn(async move {
            loop {
                turn();
                // Without the operation the thread would sleep, and be measured as if it did not.
                if let Err(e) = compio::runtime::submit(PollOnce::new(fd.clone(), Interest::Writable)).await.0 { refuse("poll", e); }
            }
        });
        let v = body.await;
        drop(awake); // cancels the task
        v
    })
}

fn empty_eventfd() -> std::os::fd::OwnedFd {
    use std::os::fd::FromRawFd;
    // SAFETY: no pointers; the descriptor is new, and nothing else owns it.
    unsafe {
        let fd = libc::eventfd(0, libc::EFD_CLOEXEC);
        if fd < 0 { refuse("eventfd", std::io::Error::last_os_error()); }
        std::os::fd::OwnedFd::from_raw_fd(fd)
    }
}

fn refuse(call: &str, e: std::io::Error) -> ! {
    eprintln!("awake=op: {call}: {e}");
    std::process::exit(2)
}

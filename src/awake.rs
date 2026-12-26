//! `awake`: smol and compio kept awake so that every turn looks at events once. With `"turn"` the loop that drives them never waits.
//! With `"op"`, on compio only, its own loop runs and always has a finished operation to take.
//! With `"helper"`, on smol only, the loop never waits either, and leaves the events to smol's own helper thread.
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
/// smol's "async-io" thread holds it whenever no `block_on` runs, and takes it when this loop stands still for some 10 ms, as when the kernel stops the
/// thread. A loop that never waits does not make it let go. A new timer does, so there is one before `body` and one every `LET_GO_TURNS` turns.
pub fn smol<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, mut turn: impl FnMut()) -> T {
    let mut turns = 0u32;
    smol::block_on(smol_turns(ex, async {
        smol::Timer::after(Duration::from_millis(1)).await;
        body.await
    }, move || {
        turn();
        turns = turns.wrapping_add(1);
        if turns % LET_GO_TURNS == 0 { let_go(); }
    }))
}

/// Some milliseconds of turns. Fewer would cost the measured thread more: each time takes it a few calls to the kernel.
const LET_GO_TURNS: u32 = 8192;

/// Whoever waits for events is woken when a timer is added. This one is removed at once: a timer that stays would cost the reactor work on every turn.
#[cold]
fn let_go() {
    let mut timer = smol::Timer::after(Duration::from_secs(1));
    let _ = std::pin::Pin::new(&mut timer).poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
}

/// The same turns under `smol::future::block_on`, which knows nothing of the reactor: this thread never looks at events. As long as no
/// `smol::block_on` runs in the process, the "async-io" thread waits for them all the time, takes each one and wakes its task here.
/// `smol::spawn` would end that: it starts smol's pool, and the pool's idle thread is such a `block_on`.
pub fn smol_helper<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, turn: impl FnMut()) -> T {
    smol::future::block_on(smol_turns(ex, body, turn))
}

async fn smol_turns<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, mut turn: impl FnMut()) -> T {
    let mut body = std::pin::pin!(body);
    std::future::poll_fn(|cx| {
        turn();
        if let Poll::Ready(v) = body.as_mut().poll(cx) { return Poll::Ready(v); }
        for _ in 0..SMOL_TASKS { if !ex.try_tick() { break; } }
        cx.waker().wake_by_ref();
        Poll::Pending
    }).await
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

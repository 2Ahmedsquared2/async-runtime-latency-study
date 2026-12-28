//! `awake`: smol, compio and monoio kept awake so that every turn looks at events once. With `"turn"`, on smol and compio, the loop
//! that drives them never waits. With `"op"`, on compio and monoio, their own loop runs and always has a finished operation to take.
//! `"op-null"`, on monoio only, is `"op"` with another file under the operation.
//! With `"helper"`, on smol only, the loop never waits either, and leaves the events to smol's own helper thread.
//! A task that is always ready (`spinner_us`) also keeps the thread awake, but smol then runs that task 200 times between two looks,
//! compio `event_interval` times, and monoio runs nothing else until that task stops.
//! Only public functions of the three libraries are used.
use std::future::Future;
use std::task::Poll;
use std::time::Duration;

/// The most tasks in one turn of smol. smol's own `run` lets in events after the same number.
const SMOL_TASKS: usize = 200;

/// Runs `body` and the tasks of `ex` on this thread until `body` ends. `turn` is called once per turn.
/// This future wakes itself, and `block_on` then polls the reactor without waiting before it polls the future again.
/// The exception: while another thread holds the reactor, that thread takes the events and wakes this one.
/// smol's "async-io" thread holds it whenever no `block_on` runs, and a loop that never waits does not make it let go. A new timer does.
pub fn smol<T>(ex: &smol::LocalExecutor<'_>, body: impl Future<Output = T>, turn: impl FnMut()) -> T {
    smol::block_on(smol_turns(ex, async {
        smol::Timer::after(Duration::from_millis(1)).await;
        body.await
    }, turn))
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

/// The same on monoio, with a poll for writing on a socket that nothing is written to. `turn` is called before each poll.
/// `block_on` fires timers and takes wakes from other threads only in its park, which it reaches when no task is ready. This task is
/// then waiting, and its poll is done as soon as the park hands it to the kernel, so the park looks at everything and does not block.
/// Each turn costs one `io_uring_enter`. Only for the io_uring driver: with epoll monoio remembers that the socket is writable, the
/// wait ends without a park, and timers and wakes would stay where they are.
pub fn monoio_op<D: monoio::Driver, T>(rt: &mut monoio::Runtime<D>, body: impl Future<Output = T>, turn: impl FnMut() + 'static) -> T {
    monoio_polls(rt, body, turn, || match monoio::net::UnixStream::pair() {
        Ok((socket, peer)) => (socket, Some(peer)),
        Err(e) => refuse("socketpair", e),
    })
}

/// `monoio_op` with the poll on `/dev/null`, which can always be written to. docs/knobs.md has where that was faster than the socket.
/// monoio only polls its own types, so the file goes in as a `UnixStream`, which it is not: nothing but the poll may be asked of it.
pub fn monoio_op_null<D: monoio::Driver, T>(rt: &mut monoio::Runtime<D>, body: impl Future<Output = T>, turn: impl FnMut() + 'static) -> T {
    monoio_polls(rt, body, turn, || {
        let null = std::fs::File::options().read(true).write(true).open("/dev/null").unwrap_or_else(|e| refuse("/dev/null", e));
        let null = std::os::unix::net::UnixStream::from(std::os::fd::OwnedFd::from(null));
        (monoio::net::UnixStream::from_std(null).unwrap_or_else(|e| refuse("/dev/null", e)), None)
    })
}

/// What `open` gives is polled; the second value is only kept open.
fn monoio_polls<D: monoio::Driver, T>(
    rt: &mut monoio::Runtime<D>, body: impl Future<Output = T>, mut turn: impl FnMut() + 'static,
    open: fn() -> (monoio::net::UnixStream, Option<monoio::net::UnixStream>),
) -> T {
    use std::{cell::Cell, rc::Rc};
    rt.block_on(async move {
        let over = Rc::new(Cell::new(false));
        let ended = over.clone();
        let awake = monoio::spawn(async move {
            let (socket, _peer) = open();
            while !ended.get() {
                turn();
                if let Err(e) = socket.writable(false).await { refuse("poll", e); }
            }
        });
        let v = body.await;
        // Dropping the handle would leave the task to a ring that is about to go, and the two hold each other.
        // A panic of `body` does leave it so, and that memory is lost: harmless here, where a process runs one trial.
        over.set(true);
        awake.await;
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
    eprintln!("awake: {call}: {e}");
    std::process::exit(2)
}

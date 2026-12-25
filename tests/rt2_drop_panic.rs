//! Panics while a `Runtime` is dropped, and in the middle of an unwind (`--features rt2`). Safe code only.
//! Miri's leak check refuses the tests that leak a payload on purpose, so they are ignored there. To run them under Miri too:
//! `-Zmiri-ignore-leaks` in MIRIFLAGS, and `-- --include-ignored --skip registry_entry`.
#![cfg(feature = "rt2")]
use async_runtime_latency::rt2::{self, Config, Idle, Runtime, TcpListener};
use std::any::Any;
use std::future::Future;
use std::io::Write;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Wake, Waker};
use std::time::Duration;
use tokio::sync::Notify;

type Payload = Box<dyn Any + Send>;

/// A panic payload whose own `Drop` panics. `resume_unwind` keeps the panic hook quiet.
struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        resume_unwind(Box::new("bomb dropped"));
    }
}

/// Panics when dropped, with a payload that panics when dropped.
struct DoubleBomb;

impl Drop for DoubleBomb {
    fn drop(&mut self) {
        resume_unwind(Box::new(Bomb));
    }
}

/// Owned by a task that never finishes: `Runtime::drop` drops it, and that raises the payload, if there is one.
struct RaiseOnDrop {
    payload: Option<Payload>,
    _alive: Rc<()>,
}

impl Drop for RaiseOnDrop {
    fn drop(&mut self) {
        if let Some(p) = self.payload.take() {
            resume_unwind(p);
        }
    }
}

/// A boxed runtime with one unfinished task per entry, dropped in this order. The `Rc` counts the tasks not dropped yet.
fn runtime_with(payloads: Vec<Option<Payload>>) -> (Box<Runtime>, Rc<()>) {
    let alive = Rc::new(());
    let rt = Box::new(Runtime::new());
    rt.block_on(async {
        for payload in payloads {
            let owned = RaiseOnDrop { payload, _alive: alive.clone() };
            drop(rt2::spawn(async move {
                let _owned = owned;
                std::future::pending::<()>().await;
            }));
        }
    });
    (rt, alive)
}

fn text(s: &'static str) -> Option<Payload> {
    Some(Box::new(s))
}

fn bomb() -> Option<Payload> {
    Some(Box::new(Bomb))
}

fn drop_and_catch(rt: Box<Runtime>) -> Payload {
    catch_unwind(AssertUnwindSafe(|| drop(rt))).expect_err("the panic of a task's Drop must reach the caller")
}

/// The message of a payload. A payload that is not a message is leaked, because it may be a `Bomb`.
fn message(p: Payload) -> &'static str {
    match p.downcast::<&'static str>() {
        Ok(s) => *s,
        Err(other) => {
            std::mem::forget(other);
            "not a message"
        }
    }
}

/// A thread of its own per test, so that a thread-local left behind cannot reach another test.
fn on_own_thread(f: impl FnOnce() + Send + 'static) {
    if let Err(p) = std::thread::spawn(f).join() {
        resume_unwind(p);
    }
}

// The use after free: the second payload was dropped inside `Runtime::drop`, its panic left that function early, and
// the thread kept a pointer to the freed runtime. AddressSanitizer reports it at the `spawn`.
#[test]
#[cfg_attr(miri, ignore = "leaks on purpose")]
fn after_a_surplus_payload_panics_in_its_drop_the_thread_is_outside_the_runtime() {
    on_own_thread(|| {
        let (rt, _alive) = runtime_with(vec![text("first"), bomb()]);
        std::mem::forget(drop_and_catch(rt));
        let spawned = catch_unwind(|| drop(rt2::spawn(async {})));
        assert!(spawned.is_err(), "spawn worked after the runtime was dropped");
        assert_eq!(Runtime::new().block_on(async { rt2::spawn(async { 7 }).await }), 7);
    });
}

// The same fault without a sanitizer and without touching freed memory.
#[test]
#[cfg_attr(miri, ignore = "leaks on purpose")]
fn a_surplus_payload_that_panics_in_its_drop_stops_nothing() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![text("first"), bomb(), None, bomb(), None]);
        let raised = message(drop_and_catch(rt));
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
        assert_eq!(raised, "first");
    });
}

// The payload that a payload raises is user code too.
#[test]
#[cfg_attr(miri, ignore = "leaks on purpose")]
fn a_surplus_payload_that_raises_a_payload_that_panics_stops_nothing() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![text("first"), Some(Box::new(DoubleBomb)), None]);
        let raised = message(drop_and_catch(rt));
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
        assert_eq!(raised, "first");
    });
}

// Every drop must give its registry entry back; there are 255. On failure the entries stay taken for the whole process.
#[test]
#[cfg_attr(miri, ignore)] // 300 runtimes, too slow
fn a_surplus_payload_that_panics_in_its_drop_leaves_no_registry_entry() {
    on_own_thread(|| {
        for _ in 0..300 {
            drop(Runtime::new()); // fails here if the entries run out, before there is a `Bomb` to unwind over
            let (rt, _alive) = runtime_with(vec![text("first"), bomb()]);
            std::mem::forget(drop_and_catch(rt));
        }
    });
}

// The first payload is not re-raised if the thread is unwinding already. Dropping it there aborts the process.
#[test]
#[cfg_attr(miri, ignore = "leaks on purpose")]
fn a_first_payload_that_panics_in_its_drop_does_not_abort_an_unwinding_thread() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![bomb(), bomb(), None]);
        let raised = catch_unwind(AssertUnwindSafe(move || {
            let _rt = rt;
            resume_unwind(Box::new("outer"));
        }));
        assert_eq!(message(raised.expect_err("the outer panic goes on")), "outer");
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
    });
}

#[test]
fn one_panic_is_raised_again_after_every_task_is_dropped() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![None, text("only"), None, None]);
        assert_eq!(message(drop_and_catch(rt)), "only");
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
        assert!(catch_unwind(|| drop(rt2::spawn(async {}))).is_err(), "still inside the runtime");
    });
}

#[test]
fn the_first_of_several_panics_is_raised_again() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![text("first"), None, text("second"), text("third"), None]);
        assert_eq!(message(drop_and_catch(rt)), "first");
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
    });
}

// Only a payload that panics in its own `Drop` may be leaked, and nothing of an ordinary one.
#[test]
fn an_ordinary_surplus_payload_is_dropped_and_not_leaked() {
    on_own_thread(|| {
        let held = Arc::new(());
        let (rt, _alive) = runtime_with(vec![text("first"), Some(Box::new(held.clone())), Some(Box::new(held.clone()))]);
        assert_eq!(message(drop_and_catch(rt)), "first");
        assert_eq!(Arc::strong_count(&held), 1, "a surplus payload was leaked");

        let (rt, _alive) = runtime_with(vec![Some(Box::new(held.clone()))]);
        let raised = catch_unwind(AssertUnwindSafe(move || {
            let _rt = rt;
            resume_unwind(Box::new("outer"));
        }));
        assert_eq!(message(raised.expect_err("the outer panic goes on")), "outer");
        assert_eq!(Arc::strong_count(&held), 1, "the payload of a drop on an unwinding thread was leaked");
    });
}

// Dropped inside the `block_on` of another runtime, it must hand the thread back to that one.
#[test]
#[cfg_attr(miri, ignore = "leaks on purpose")]
fn a_panicking_drop_inside_another_runtime_restores_the_outer_one() {
    on_own_thread(|| {
        let got = Runtime::new().block_on(async {
            let (rt, _alive) = runtime_with(vec![text("first"), bomb()]);
            std::mem::forget(drop_and_catch(rt));
            rt2::spawn(async { 7 }).await
        });
        assert_eq!(got, 7);
    });
}

#[test]
fn a_panicking_drop_does_not_abort_an_unwinding_thread() {
    on_own_thread(|| {
        let (rt, alive) = runtime_with(vec![text("first"), text("second"), None]);
        let raised = catch_unwind(AssertUnwindSafe(move || {
            let _rt = rt;
            resume_unwind(Box::new("outer"));
        }));
        assert_eq!(message(raised.expect_err("the outer panic goes on")), "outer");
        assert_eq!(Rc::strong_count(&alive), 1, "a task was never dropped");
    });
}

/// Run one of the ignored tests of this file in a process of its own and give back what it wrote to stderr. An abort ends
/// that process and not this one.
fn in_a_process(test: &str) -> String {
    let exe = std::env::current_exe().unwrap();
    let out = std::process::Command::new(exe).args([test, "--exact", "--ignored", "--nocapture"]).output().unwrap();
    let (told, err) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr).into_owned());
    assert!(out.status.success(), "{}: {err}", out.status);
    assert!(told.contains("1 passed"), "{test} did not run: {told}");
    err
}

/// A waker of another library that panics, with a payload that panics when dropped.
struct BombWaker;

impl Wake for BombWaker {
    fn wake(self: Arc<Self>) {
        resume_unwind(Box::new(Bomb));
    }
}

#[test]
#[cfg_attr(miri, ignore = "starts a process")]
fn a_joiner_whose_waker_raises_a_bomb_does_not_abort() {
    in_a_process("in_a_process_a_joiner");
}

#[test]
#[ignore = "run by the test above"]
fn in_a_process_a_joiner() {
    let rt = Runtime::new();
    let _h = rt.block_on(async {
        let mut h = rt2::spawn(async {
            rt2::yield_now().await;
            resume_unwind(Box::new("the task"));
        });
        assert!(Pin::new(&mut h).poll(&mut Context::from_waker(&Waker::from(Arc::new(BombWaker)))).is_pending());
        [h]
    });
    let raised = catch_unwind(AssertUnwindSafe(|| rt.block_on(rt2::sleep(Duration::from_secs(5)))));
    assert_eq!(message(raised.expect_err("the panic of the task goes on")), "the task");
}

#[test]
#[cfg_attr(miri, ignore = "starts a process")]
fn two_socket_wakers_that_raise_bombs_do_not_abort() {
    in_a_process("in_a_process_two_socket_wakers");
}

#[test]
#[ignore = "run by the test above"]
fn in_a_process_two_socket_wakers() {
    let spin = Config::default();
    for cfg in [spin.clone(), Config { direct_sockets: 0, ..spin.clone() }, Config { idle: Idle::Park, ..spin }] {
        let rt = Runtime::with_config(cfg);
        let raised = catch_unwind(AssertUnwindSafe(|| {
            rt.block_on(async {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                let (mut peers, mut streams) = (Vec::new(), Vec::new());
                for _ in 0..2 {
                    peers.push(std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap());
                    streams.push(listener.accept().await.unwrap().0);
                }
                let waker = Waker::from(Arc::new(BombWaker));
                for s in &mut streams {
                    assert!(s.poll_read(&mut Context::from_waker(&waker), &mut [0; 1]).is_pending());
                }
                // Both in one poll, so that one look at the sockets finds both.
                for p in &mut peers {
                    p.write_all(b"x").unwrap();
                }
                rt2::sleep(Duration::from_secs(5)).await;
            });
        }));
        std::mem::forget(raised.expect_err("the panic of the first waker goes on"));
    }
}

static BELL: Notify = Notify::const_new();

/// Starts the next task like its own when it is dropped, without end.
struct Again(Arc<AtomicUsize>);

impl Drop for Again {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
        start_again(self.0.clone());
    }
}

/// The task is polled once, on the spot. From then on `BELL` has a pointer to a waiter that lies inside the task.
fn start_again(drops: Arc<AtomicUsize>) {
    let mut h = rt2::spawn(async move {
        let _again = Again(drops);
        BELL.notified().await;
    });
    assert!(Pin::new(&mut h).poll(&mut Context::from_waker(Waker::noop())).is_pending());
}

#[test]
#[cfg_attr(miri, ignore = "starts a process")]
fn a_drop_that_always_spawns_does_not_keep_the_runtime_from_ending() {
    let said = in_a_process("in_a_process_a_drop_that_always_spawns");
    assert!(said.contains("rt2: 1 task left"), "{said}");
}

#[test]
#[ignore = "run by the test above"]
fn in_a_process_a_drop_that_always_spawns() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let drops = Arc::new(AtomicUsize::new(0));
        let rt = Runtime::new();
        rt.block_on(async { start_again(drops.clone()) });
        drop(rt);
        // The task that is left was never dropped, so its memory must still be there.
        BELL.notify_waiters();
        tx.send(drops.load(Ordering::SeqCst)).unwrap();
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(16), "rounds of drops");
}

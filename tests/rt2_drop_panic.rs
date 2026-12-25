//! Panics while a `Runtime` is dropped (`--features rt2`). Safe code only.
//! Miri's leak check refuses the tests that leak a payload on purpose, so they are ignored there. To run them under Miri too:
//! `-Zmiri-ignore-leaks` in MIRIFLAGS, and `-- --include-ignored --skip registry_entry`.
#![cfg(feature = "rt2")]
use async_runtime_latency::rt2::{self, Runtime};
use std::any::Any;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::Arc;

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

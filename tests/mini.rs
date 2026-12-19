//! TDD tests for the staged `mini` runtime (docs/mini-runtime.md).
use async_runtime_latency::mini::{self, Config};
use std::future::Future;
use std::time::{Duration, Instant};

fn rt(step: u8) -> mini::Runtime { mini::Runtime::new(Config::step(step, 1)) }

#[test]
fn s1_spawn_join_and_sleep() {
    let r = rt(1);
    let v = r.block_on(async {
        let h = mini::spawn(async { 7u32 });
        let t = Instant::now();
        mini::sleep(Duration::from_millis(2)).await;
        assert!(t.elapsed() >= Duration::from_millis(2));
        h.await
    });
    assert_eq!(v, 7);
}

#[test]
fn s1_remote_wake_from_other_thread() {
    let r = rt(1);
    r.block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(5)); e2.notify(1); });
        l.await;
        th.join().unwrap();
    });
}

#[test]
fn s1_tcp_echo_roundtrip() {
    let r = rt(1);
    r.block_on(async {
        let l = mini::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let a = l.local_addr().unwrap();
        mini::spawn(async move { let (mut s, _) = l.accept().await.unwrap(); let mut b = [0u8; 4096];
            s.read_exact(&mut b).await.unwrap(); s.write_all(&b).await.unwrap(); });
        let mut c = mini::TcpStream::connect(a).await.unwrap();
        c.set_nodelay(true).unwrap();
        let mut b = [3u8; 4096];
        c.write_all(&b).await.unwrap();
        b = [0u8; 4096];
        c.read_exact(&mut b).await.unwrap();
        assert!(b.iter().all(|&x| x == 3));
    });
}

#[test]
fn s1_parks_when_idle() {
    let r = rt(1);
    r.block_on(async { mini::sleep(Duration::from_millis(3)).await });
    assert!(r.stats().blocking_waits > 0, "step 1 must block in epoll when idle");
}

fn affinity() -> Vec<usize> {
    // SAFETY: zeroed cpu_set_t filled by sched_getaffinity for the calling thread.
    let mut s: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &mut s) }, 0);
    (0..libc::CPU_SETSIZE as usize).filter(|&i| unsafe { libc::CPU_ISSET(i, &s) }).collect()
}

#[test]
fn s2_pins_to_core() {
    let r = rt(2);
    assert_eq!(r.config().pin, Some(1));
    assert_eq!(affinity(), vec![1]);
    assert_eq!(rt(1).config().pin, None);
}

#[test]
fn s3_busy_poll_never_blocks() {
    let r = rt(3);
    assert!(r.config().busy_poll);
    let late = r.block_on(async { let t = Instant::now(); mini::sleep(Duration::from_micros(100)).await; t.elapsed() });
    assert_eq!(r.stats().blocking_waits, 0);
    assert!(late < Duration::from_micros(600), "busy-poll timer should not round to ms: {late:?}");
}

#[test]
fn s4_caches_one_waker_per_task() {
    let run = |step| { let r = rt(step);
        r.block_on(async { for _ in 0..100 { mini::spawn(async { mini::sleep(Duration::from_micros(1)).await }).await } });
        r.stats() };
    let (s3, s4) = (run(3), run(4));
    assert!(s3.waker_allocs >= s3.polls, "step 3 allocates a waker per poll");
    assert!(s4.waker_allocs <= 101 + 1, "step 4: one waker per task slot + main, got {}", s4.waker_allocs);
    assert!(rt(4).config().cached_wakers);
}

/// Runs `f` on its own thread and fails the test if it takes longer than `secs` (a hung runtime cannot hang CI).
fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = tx.send(f()); });
    rx.recv_timeout(Duration::from_secs(secs)).expect("test timed out")
}

#[test]
fn sleep_refreshes_waker_when_repolled() {
    use std::task::{Context, Waker};
    with_timeout(10, || for step in 1..=4 { rt(step).block_on(async {
        let mut s = Box::pin(mini::sleep(Duration::from_millis(2)));
        // First poll registers a no-op waker; the second poll's (real) waker must be the one woken.
        let mut first = true;
        std::future::poll_fn(|cx| {
            if first { first = false; let mut c = Context::from_waker(Waker::noop()); assert!(s.as_mut().poll(&mut c).is_pending()); }
            s.as_mut().poll(cx)
        }).await;
    }) });
}

#[test]
fn timers_fire_in_deadline_order() {
    let order = with_timeout(10, for_steps_order);
    for o in order { assert_eq!(o, vec![1, 2, 3]); }
}
fn for_steps_order() -> Vec<Vec<u32>> {
    (1..=4).map(|step| rt(step).block_on(async {
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let hs: Vec<_> = [3u32, 1, 2].into_iter().map(|ms| { let l = log.clone();
            mini::spawn(async move { mini::sleep(Duration::from_millis(ms as u64)).await; l.borrow_mut().push(ms) }) }).collect();
        for h in hs { h.await }
        let v = log.borrow().clone(); v
    })).collect()
}

// ---- mini-knob: each mechanism as its own switch (ARL_KNOBS, docs/mini-runtime.md) ----

fn knob(raw: &str) -> mini::Runtime { mini::Runtime::try_new(Config::knobs(raw).unwrap()).unwrap() }

/// Sleep 100 us on a runtime and return how long it took, best of `n`.
fn best_100us_sleep(r: &mini::Runtime, n: usize) -> Duration {
    r.block_on(async { let mut best = Duration::MAX;
        for _ in 0..n { let t = Instant::now(); mini::sleep(Duration::from_micros(100)).await; best = best.min(t.elapsed()); }
        best })
}

#[test]
fn knob_empty_is_the_base_and_changes_no_step() {
    let c = Config::knobs("{}").unwrap();
    let s1 = Config::step(1, 1);
    assert_eq!((c.pin, c.busy_poll, c.cached_wakers), (s1.pin, s1.busy_poll, s1.cached_wakers));
    assert_eq!(c.tuning, Default::default());
    assert_eq!(Config::step(4, 1).tuning, Default::default(), "MINI_STEP configs carry no tuning");
}

#[test]
fn knob_unknown_key_or_value_is_refused() {
    assert!(Config::knobs(r#"{"driver":"uring"}"#).is_err());
    assert!(Config::knobs(r#"{"timer":"wheel"}"#).is_err());
}

#[test]
fn knob_base_rounds_a_100us_sleep_up_to_the_millisecond() {
    let late = best_100us_sleep(&knob("{}"), 5);
    assert!(late >= Duration::from_micros(900), "base parks with a whole-millisecond timeout, got {late:?}");
}

#[test]
fn knob_pwait2_and_timerfd_wake_a_100us_sleep_in_under_a_millisecond() {
    for t in ["pwait2", "timerfd"] {
        let r = knob(&format!(r#"{{"timer":"{t}"}}"#));
        let late = best_100us_sleep(&r, 20);
        assert!(late < Duration::from_micros(800), "{t}: {late:?}");
        assert!(r.stats().blocking_waits > 0, "{t} still parks");
    }
}

#[test]
fn knob_timerfd_and_pwait2_keep_timers_in_deadline_order() {
    for t in ["pwait2", "timerfd"] {
        let order = with_timeout(10, move || knob(&format!(r#"{{"timer":"{t}"}}"#)).block_on(async {
            let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let hs: Vec<_> = [3u32, 1, 2].into_iter().map(|ms| { let l = log.clone();
                mini::spawn(async move { mini::sleep(Duration::from_millis(ms as u64)).await; l.borrow_mut().push(ms) }) }).collect();
            for h in hs { h.await }
            let v = log.borrow().clone(); v }));
        assert_eq!(order, vec![1, 2, 3], "{t}");
    }
}

#[test]
fn knob_slack_is_set_and_read_back() {
    let (set, got) = with_timeout(10, || {
        let r = knob(r#"{"timer_slack_ns":1}"#);
        // SAFETY: prctl with integer arguments only.
        (r.timer_slack_ns(), unsafe { libc::prctl(libc::PR_GET_TIMERSLACK, 0, 0, 0, 0) })
    });
    assert_eq!((set, got), (Some(1), 1));
    assert_eq!(knob("{}").timer_slack_ns(), None);
}

#[test]
fn knob_pin_core_pins_the_thread() {
    let r = knob(r#"{"pin_core":1}"#);
    assert_eq!(r.config().pin, Some(1));
    assert_eq!(affinity(), vec![1]);
}

/// One task that yields `n` times: the run queue never empties until it ends.
async fn yield_n(n: u32) {
    let mut left = n;
    std::future::poll_fn(|cx| { if left == 0 { return std::task::Poll::Ready(()); } left -= 1; cx.waker().wake_by_ref(); std::task::Poll::Pending }).await
}

/// Queue `tasks` ready tasks in one batch that starts on a chunk boundary, and record
/// `(spawn order, io_polls)` as each is polled. `yield_n(interval - 1)` is `interval` polls
/// (the last one spawns), so that poll fills the open chunk and the batch starts at zero.
fn io_seen_in_one_batch(interval: u32, tasks: u32) -> (Vec<(u32, u64)>, u64) {
    let r = knob(&format!(r#"{{"event_interval":{interval}}}"#));
    let p = std::ptr::from_ref(&r);
    r.block_on(async {
        yield_n(interval - 1).await;
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut hs = Vec::with_capacity(tasks as usize);
        for i in 0..tasks {
            let seen = seen.clone();
            hs.push(mini::spawn(async move {
                // SAFETY: `p` points at `r`, alive on this thread until `block_on` returns.
                // The task only reads counters.
                let io = unsafe { &*p }.stats().io_polls;
                seen.borrow_mut().push((i, io));
            }));
        }
        for h in hs { h.await; }
        // SAFETY: same pointer, still inside `block_on`.
        let after = unsafe { &*p }.stats().io_polls;
        let polled = seen.borrow().clone();
        (polled, after)
    })
}

#[test]
fn knob_event_interval_polls_io_once_per_n_task_polls() {
    let run = |raw: &str| { let r = knob(raw); r.block_on(async { mini::spawn(yield_n(1000)).await }); r.stats() };
    let (base, ei) = (run("{}"), run(r#"{"event_interval":61}"#));
    assert!(base.io_polls >= base.polls / 2, "base polls I/O after every batch: {base:?}");
    assert!(ei.io_polls <= ei.polls / 61 + 3, "event_interval 61: {ei:?}");
}

#[test]
fn knob_event_interval_acts_under_never_park() {
    // never_park only removes the blocking wait; the interval still decides how often I/O is polled.
    let r = knob(r#"{"never_park":true,"event_interval":61}"#);
    r.block_on(async { mini::spawn(yield_n(1000)).await });
    let s = r.stats();
    assert!(s.io_polls <= s.polls / 61 + 3, "{s:?}");
}

#[test]
fn knob_event_interval_exact_batch_polls_io_once_after_the_chunk() {
    let (log, after) = with_timeout(10, || io_seen_in_one_batch(4, 4));
    assert_eq!(log.iter().map(|t| t.0).collect::<Vec<_>>(), (0..4).collect::<Vec<_>>(), "FIFO");
    let io = log[0].1;
    assert!(log.iter().all(|t| t.1 == io), "a chunk of exactly the interval has no I/O inside it: {log:?}");
    assert_eq!(after, io + 1, "I/O is polled once, after that chunk");
}

#[test]
fn knob_event_interval_one_past_the_chunk_polls_io_before_the_extra_task() {
    let (log, after) = with_timeout(10, || io_seen_in_one_batch(4, 5));
    assert_eq!(log.iter().map(|t| t.0).collect::<Vec<_>>(), (0..5).collect::<Vec<_>>(), "FIFO");
    let io = log[0].1;
    assert!(log[..4].iter().all(|t| t.1 == io), "{log:?}");
    assert_eq!(log[4].1, io + 1, "the task past the interval runs after one I/O poll: {log:?}");
    assert_eq!(after, log[4].1, "the leftover task does not start another I/O poll: {log:?} after {after}");
}

#[test]
fn knob_event_interval_one_polls_io_between_every_task() {
    let (log, after) = with_timeout(10, || io_seen_in_one_batch(1, 3));
    assert_eq!(log.iter().map(|t| t.0).collect::<Vec<_>>(), vec![0, 1, 2], "FIFO");
    assert_eq!(log[1].1, log[0].1 + 1, "{log:?}");
    assert_eq!(log[2].1, log[1].1 + 1, "{log:?}");
    assert_eq!(after, log[2].1 + 1, "each task is its own chunk, so I/O is polled after the last one too: {log:?}");
}

#[test]
fn probe_failure_maps_missing_syscall_errnos_to_not_run() {
    for errno in [libc::ENOSYS, libc::EPERM, libc::EINVAL] {
        let m = mini::pwait2_probe_failure(errno, "x");
        assert!(m.starts_with("NOT RUN"), "errno {errno}: {m}");
    }
    for errno in [libc::EFAULT, libc::EBADF, libc::ENOMEM] {
        let m = mini::pwait2_probe_failure(errno, "x");
        assert!(!m.starts_with("NOT RUN"), "errno {errno} is a bug, not a missing syscall: {m}");
    }
}

#[test]
fn knob_event_interval_still_serves_io_while_the_queue_never_empties() {
    with_timeout(20, || knob(r#"{"event_interval":61}"#).block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(5)); e2.notify(1); });
        let done = std::rc::Rc::new(std::cell::Cell::new(false));
        let d2 = done.clone();
        mini::spawn(async move { l.await; d2.set(true) });
        // Spinner: only I/O (the eventfd) can wake the other task, so this ends only if I/O is polled.
        while !done.get() { yield_n(1).await }
        th.join().unwrap();
    }));
}

#[test]
fn knob_spin_catches_a_wake_inside_the_window_without_parking() {
    let r = knob(r#"{"spin_us":200000}"#);
    r.block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(5)); e2.notify(1); });
        l.await;
        th.join().unwrap();
    });
    assert_eq!(r.stats().blocking_waits, 0, "the wake came inside the spin window");
}

#[test]
fn knob_spin_parks_once_the_window_has_passed() {
    let r = knob(r#"{"spin_us":1000}"#);
    r.block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(40)); e2.notify(1); });
        l.await;
        th.join().unwrap();
    });
    assert!(r.stats().blocking_waits > 0, "40 ms is far past a 1 ms window");
}

#[test]
fn knob_cached_wakers_allocates_one_waker_per_slot() {
    let r = knob(r#"{"cached_wakers":true}"#);
    r.block_on(async { for _ in 0..100 { mini::spawn(async { mini::sleep(Duration::from_micros(1)).await }).await } });
    assert!(r.stats().waker_allocs <= 102, "{:?}", r.stats());
    let r = knob("{}");
    r.block_on(async { for _ in 0..100 { mini::spawn(async { mini::sleep(Duration::from_micros(1)).await }).await } });
    assert!(r.stats().waker_allocs >= r.stats().polls);
}

#[test]
fn knob_never_park_never_blocks() {
    let r = knob(r#"{"never_park":true}"#);
    r.block_on(async { mini::sleep(Duration::from_millis(3)).await });
    assert_eq!(r.stats().blocking_waits, 0);
    assert!(r.config().busy_poll);
}

/// The base path (no timer, slack, event_interval or spin switch) runs the loop `mini` step 1 always
/// had, with none of the switch code in it: PR 105's bench found the shared loop 4-8% slower on spawn.
#[test]
fn base_settings_take_the_base_loop_and_a_tuning_switch_takes_the_tuned_one() {
    assert!(rt(1).base_loop());
    assert!(knob("{}").base_loop());
    for raw in [r#"{"pin_core":1}"#, r#"{"cached_wakers":true}"#, r#"{"never_park":true}"#] {
        assert!(knob(raw).base_loop(), "{raw} acts outside the loop");
    }
    for raw in [r#"{"event_interval":8}"#, r#"{"spin_us":10}"#, r#"{"timer":"timerfd"}"#, r#"{"timer":"pwait2"}"#] {
        assert!(!knob(raw).base_loop(), "{raw} needs the tuned loop");
    }
}

/// `io_polls` is counted on the base loop too (a local counter), so the base and the tuned loop agree.
#[test]
fn base_loop_counts_io_polls_and_keeps_its_stats() {
    let r = knob("{}");
    r.block_on(async { mini::spawn(yield_n(100)).await });
    let s = r.stats();
    assert!(s.io_polls >= s.polls / 2 && s.io_polls > 0, "{s:?}");
    assert_eq!(s.blocking_waits, 0);
}

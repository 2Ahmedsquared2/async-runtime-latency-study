//! TDD tests for the staged `mini` runtime (docs/mini-runtime.md).
use async_runtime_latency::mini::{self, Config};
use std::future::Future;
use std::time::{Duration, Instant};

/// Default build leaves `mini-knob` out, so the name is an unknown runtime.
#[cfg(not(feature = "mini-knob"))]
#[test]
fn default_binary_refuses_mini_knob() {
    let out = std::env::temp_dir().join(format!("mini-knob-refused-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["mini-knob", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    // No refusal arm of its own: an extra arm in main() would change the default binary's
    // layout, so mini-knob takes the existing unknown-runtime path.
    assert!(!o.status.success(), "stderr: {err}");
    assert!(err.contains("unknown runtime mini-knob"), "stderr: {err}");
    assert!(!out.exists(), "refused run must not write {}", out.display());
}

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
    // The best of 20: rounding to the millisecond delays every sleep. A single sleep can also be late because its code
    // is read from disk for the first time, as in a fresh CI job: 600 to 780 us, in about 1 of 90 cold starts.
    let best = |r: &mini::Runtime| (0..20).map(|_| r.block_on(async { let t = Instant::now(); mini::sleep(Duration::from_micros(100)).await; t.elapsed() })).min().unwrap();
    let late = best(&r);
    assert_eq!(r.stats().blocking_waits, 0);
    assert!(late < Duration::from_micros(600), "busy-poll timer should not round to ms: {late:?}");
    // The step before it parks in epoll and does round up: the limit tells the two apart, also at their best.
    let parked = best(&rt(2));
    assert!(parked >= Duration::from_micros(600), "step 2 should round a 100 us sleep up to a millisecond: {parked:?}");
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

/// `mini`'s runtime file is the version on main. `mini-knob` is a copy, so a switch cannot
/// change the code that `mini` runs.
#[test]
fn mini_rs_matches_main() {
    let root = env!("CARGO_MANIFEST_DIR");
    let shown = std::process::Command::new("git").args(["-C", root, "show", "origin/main:src/mini.rs"]).output().unwrap();
    assert!(shown.status.success(), "git show origin/main:src/mini.rs failed: {}", String::from_utf8_lossy(&shown.stderr));
    let now = std::fs::read(format!("{root}/src/mini.rs")).unwrap();
    assert_eq!(now, shown.stdout, "src/mini.rs must stay byte-identical to origin/main");
}

// ---- mini-knob: each mechanism as its own switch (ARL_KNOBS, docs/mini-runtime.md) ----
// These cases need `--features mini-knob`; the default build does not compile the copy.

#[cfg(feature = "mini-knob")]
fn knob(raw: &str) -> async_runtime_latency::mini_knob::Runtime {
    async_runtime_latency::mini_knob::Runtime::try_new(async_runtime_latency::mini_knob::Config::knobs(raw).unwrap()).unwrap()
}

/// Sleep 100 us on a runtime and return how long it took, best of `n`.
#[cfg(feature = "mini-knob")]
fn best_100us_sleep(r: &async_runtime_latency::mini_knob::Runtime, n: usize) -> Duration {
    r.block_on(async { let mut best = Duration::MAX;
        for _ in 0..n { let t = Instant::now(); async_runtime_latency::mini_knob::sleep(Duration::from_micros(100)).await; best = best.min(t.elapsed()); }
        best })
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_empty_is_the_base() {
    let c = async_runtime_latency::mini_knob::Config::knobs("{}").unwrap();
    assert_eq!((c.pin, c.busy_poll, c.cached_wakers), (None, false, false));
    assert_eq!(c.tuning, Default::default());
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_unknown_key_or_value_is_refused() {
    assert!(async_runtime_latency::mini_knob::Config::knobs(r#"{"driver":"uring"}"#).is_err());
    assert!(async_runtime_latency::mini_knob::Config::knobs(r#"{"timer":"wheel"}"#).is_err());
    assert!(async_runtime_latency::mini_knob::Config::knobs(r#"{"timer_slack_ns":1}"#).is_err());
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_base_rounds_a_100us_sleep_up_to_the_millisecond() {
    let late = best_100us_sleep(&knob("{}"), 5);
    assert!(late >= Duration::from_micros(900), "base parks with a whole-millisecond timeout, got {late:?}");
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_pwait2_and_timerfd_wake_a_100us_sleep_in_under_a_millisecond() {
    for t in ["pwait2", "timerfd"] {
        let r = knob(&format!(r#"{{"timer":"{t}"}}"#));
        let late = best_100us_sleep(&r, 20);
        assert!(late < Duration::from_micros(800), "{t}: {late:?}");
        assert!(r.stats().blocking_waits > 0, "{t} still parks");
    }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_timerfd_and_pwait2_keep_timers_in_deadline_order() {
    for t in ["pwait2", "timerfd"] {
        let order = with_timeout(10, move || knob(&format!(r#"{{"timer":"{t}"}}"#)).block_on(async {
            let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let hs: Vec<_> = [3u32, 1, 2].into_iter().map(|ms| { let l = log.clone();
                async_runtime_latency::mini_knob::spawn(async move { async_runtime_latency::mini_knob::sleep(Duration::from_millis(ms as u64)).await; l.borrow_mut().push(ms) }) }).collect();
            for h in hs { h.await }
            let v = log.borrow().clone(); v }));
        assert_eq!(order, vec![1, 2, 3], "{t}");
    }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_pin_core_pins_the_thread() {
    let r = knob(r#"{"pin_core":1}"#);
    assert_eq!(r.config().pin, Some(1));
    assert_eq!(affinity(), vec![1]);
}

/// One task that yields `n` times: the run queue never empties until it ends.
#[cfg(feature = "mini-knob")]
async fn yield_n(n: u32) {
    let mut left = n;
    std::future::poll_fn(|cx| { if left == 0 { return std::task::Poll::Ready(()); } left -= 1; cx.waker().wake_by_ref(); std::task::Poll::Pending }).await
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_event_interval_polls_io_once_per_n_task_polls() {
    let run = |raw: &str| { let r = knob(raw); r.block_on(async { async_runtime_latency::mini_knob::spawn(yield_n(1000)).await }); r.stats() };
    let (base, ei) = (run("{}"), run(r#"{"event_interval":61}"#));
    assert!(base.io_polls >= base.polls / 2, "base polls I/O after every batch: {base:?}");
    assert!(ei.io_polls <= ei.polls / 61 + 3, "event_interval 61: {ei:?}");
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_event_interval_acts_under_never_park() {
    // never_park only removes the blocking wait; the interval still decides how often I/O is polled.
    let r = knob(r#"{"never_park":true,"event_interval":61}"#);
    r.block_on(async { async_runtime_latency::mini_knob::spawn(yield_n(1000)).await });
    let s = r.stats();
    assert!(s.io_polls <= s.polls / 61 + 3, "{s:?}");
}

#[cfg(feature = "mini-knob")]
#[test]
fn probe_failure_maps_missing_syscall_errnos_to_not_run() {
    for errno in [libc::ENOSYS, libc::EPERM, libc::EINVAL] {
        let m = async_runtime_latency::mini_knob::pwait2_probe_failure(errno, "x");
        assert!(m.starts_with("NOT RUN"), "errno {errno}: {m}");
    }
    for errno in [libc::EFAULT, libc::EBADF, libc::ENOMEM] {
        let m = async_runtime_latency::mini_knob::pwait2_probe_failure(errno, "x");
        assert!(!m.starts_with("NOT RUN"), "errno {errno} is a bug, not a missing syscall: {m}");
    }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_event_interval_still_serves_io_while_the_queue_never_empties() {
    with_timeout(20, || knob(r#"{"event_interval":61}"#).block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(5)); e2.notify(1); });
        let done = std::rc::Rc::new(std::cell::Cell::new(false));
        let d2 = done.clone();
        async_runtime_latency::mini_knob::spawn(async move { l.await; d2.set(true) });
        // Spinner: only I/O (the eventfd) can wake the other task, so this ends only if I/O is polled.
        while !done.get() { yield_n(1).await }
        th.join().unwrap();
    }));
}

#[cfg(feature = "mini-knob")]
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

#[cfg(feature = "mini-knob")]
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

#[cfg(feature = "mini-knob")]
#[test]
fn knob_cached_wakers_allocates_one_waker_per_slot() {
    let r = knob(r#"{"cached_wakers":true}"#);
    r.block_on(async { for _ in 0..100 { async_runtime_latency::mini_knob::spawn(async { async_runtime_latency::mini_knob::sleep(Duration::from_micros(1)).await }).await } });
    assert!(r.stats().waker_allocs <= 102, "{:?}", r.stats());
    let r = knob("{}");
    r.block_on(async { for _ in 0..100 { async_runtime_latency::mini_knob::spawn(async { async_runtime_latency::mini_knob::sleep(Duration::from_micros(1)).await }).await } });
    assert!(r.stats().waker_allocs >= r.stats().polls);
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_never_park_never_blocks() {
    let r = knob(r#"{"never_park":true}"#);
    r.block_on(async { async_runtime_latency::mini_knob::sleep(Duration::from_millis(3)).await });
    assert_eq!(r.stats().blocking_waits, 0);
    assert!(r.config().busy_poll);
}

// ---- fast queue switches: local_queue, reuse_batch, skip_idle_poll (docs/mini-runtime.md) ----

#[cfg(feature = "mini-knob")]
#[test]
fn knob_empty_keeps_fast_queue_switches_off() {
    let c = async_runtime_latency::mini_knob::Config::knobs("{}").unwrap();
    assert_eq!((c.pin, c.busy_poll, c.cached_wakers), (None, false, false));
    assert_eq!(c.tuning, Default::default());
    assert!(!c.local_queue);
    assert!(!c.reuse_batch);
    assert!(!c.skip_idle_poll);
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_fast_queue_switches_are_accepted() {
    let l = async_runtime_latency::mini_knob::Config::knobs(r#"{"local_queue":true}"#).unwrap();
    assert!(l.local_queue);
    assert!(!l.reuse_batch && !l.skip_idle_poll);
    let r = async_runtime_latency::mini_knob::Config::knobs(r#"{"reuse_batch":true}"#).unwrap();
    assert!(r.reuse_batch);
    let s = async_runtime_latency::mini_knob::Config::knobs(r#"{"skip_idle_poll":true}"#).unwrap();
    assert!(s.skip_idle_poll);
    assert_eq!(s.io_every, 61, "io_every defaults to 61 with skip_idle_poll");
    let n = async_runtime_latency::mini_knob::Config::knobs(r#"{"skip_idle_poll":true,"io_every":1}"#).unwrap();
    assert_eq!(n.io_every, 1);
    let m = async_runtime_latency::mini_knob::Config::knobs(r#"{"skip_idle_poll":true,"io_every":65536}"#).unwrap();
    assert_eq!(m.io_every, 65536);
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_fast_queue_unknown_values_are_refused() {
    for bad in [
        r#"{"local_queue":"yes"}"#, r#"{"local_queue":1}"#,
        r#"{"reuse_batch":"yes"}"#, r#"{"reuse_batch":1}"#,
        r#"{"skip_idle_poll":"yes"}"#, r#"{"skip_idle_poll":1}"#,
        r#"{"io_every":61}"#,
        r#"{"skip_idle_poll":false,"io_every":61}"#,
        r#"{"skip_idle_poll":true,"io_every":0}"#,
        r#"{"skip_idle_poll":true,"io_every":65537}"#,
        r#"{"skip_idle_poll":true,"io_every":"61"}"#,
        r#"{"skip_idle_poll":true,"io_every":1.5}"#,
        r#"{"event_interval":61,"skip_idle_poll":true}"#,
    ] {
        assert!(async_runtime_latency::mini_knob::Config::knobs(bad).is_err(), "{bad} must be refused");
    }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_skip_idle_poll_with_event_interval_is_refused() {
    let e = async_runtime_latency::mini_knob::Config::knobs(r#"{"event_interval":61,"skip_idle_poll":true}"#).unwrap_err();
    assert_eq!(e, "skip_idle_poll cannot act when event_interval is set");
    let e = async_runtime_latency::mini_knob::Config::knobs(r#"{"skip_idle_poll":true,"event_interval":61}"#).unwrap_err();
    assert_eq!(e, "skip_idle_poll cannot act when event_interval is set");
    assert!(async_runtime_latency::mini_knob::Config::knobs(r#"{"event_interval":61}"#).is_ok());
    assert!(async_runtime_latency::mini_knob::Config::knobs(r#"{"event_interval":61,"skip_idle_poll":false}"#).is_ok());
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_binary_refuses_skip_idle_poll_with_event_interval() {
    let out = std::env::temp_dir().join(format!("mini-knob-skip-ei-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .env("ARL_KNOBS", r#"{"event_interval":61,"skip_idle_poll":true}"#)
        .args(["mini-knob", "spawn", "0.02", "0.05", out.to_str().unwrap()])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(2), "stderr: {err}");
    assert!(err.contains("skip_idle_poll cannot act when event_interval is set"), "stderr: {err}");
    assert!(!out.exists(), "refused run must not write {}", out.display());
}

#[cfg(feature = "mini-knob")]
async fn spawn_await_n(n: usize) {
    for _ in 0..n { let _ = async_runtime_latency::mini_knob::spawn(async { 1u32 }).await; }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_fast_queue_spawn_heavy_completes() {
    for raw in [
        r#"{"local_queue":true}"#,
        r#"{"reuse_batch":true}"#,
        r#"{"skip_idle_poll":true}"#,
        r#"{"local_queue":true,"reuse_batch":true,"skip_idle_poll":true}"#,
    ] {
        with_timeout(20, move || knob(raw).block_on(spawn_await_n(10_000)));
    }
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_local_queue_cross_thread_wake_completes() {
    with_timeout(10, || knob(r#"{"local_queue":true}"#).block_on(async {
        let ev = std::sync::Arc::new(event_listener::Event::new());
        let l = ev.listen();
        let e2 = ev.clone();
        let th = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(5)); e2.notify(1); });
        l.await;
        th.join().unwrap();
    }));
}

#[cfg(feature = "mini-knob")]
#[test]
fn knob_skip_idle_poll_echo_progresses_while_tasks_keep_spawning() {
    with_timeout(20, || knob(r#"{"skip_idle_poll":true}"#).block_on(async {
        let stop = std::rc::Rc::new(std::cell::Cell::new(false));
        let s2 = stop.clone();
        async_runtime_latency::mini_knob::spawn(async move {
            while !s2.get() { let _ = async_runtime_latency::mini_knob::spawn(async { 1u32 }).await; }
        });
        let l = async_runtime_latency::mini_knob::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let a = l.local_addr().unwrap();
        async_runtime_latency::mini_knob::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut b = [0u8; 64];
            s.read_exact(&mut b).await.unwrap();
            s.write_all(&b).await.unwrap();
        });
        let mut c = async_runtime_latency::mini_knob::TcpStream::connect(a).await.unwrap();
        c.set_nodelay(true).unwrap();
        let mut b = [7u8; 64];
        c.write_all(&b).await.unwrap();
        b = [0u8; 64];
        c.read_exact(&mut b).await.unwrap();
        assert!(b.iter().all(|&x| x == 7));
        stop.set(true);
    }));
}

/// 1000 spawn+await: 2000 busy batches poll I/O on `{}`. `skip_idle_poll` polls once per
/// `io_every + 1` busy batches, so the default 61 gives 32 (2000/62) and `io_every` 1 gives 1000.
#[cfg(feature = "mini-knob")]
#[test]
fn knob_skip_idle_poll_io_counts_over_1000_spawns() {
    let io = |raw: &'static str| with_timeout(10, move || {
        let r = knob(raw);
        r.block_on(spawn_await_n(1000));
        r.stats().io_polls
    });
    assert_eq!(io("{}"), 2000, "base polls I/O after every busy batch");
    assert_eq!(io(r#"{"skip_idle_poll":true}"#), 32, "skip_idle_poll with default io_every 61");
    assert_eq!(io(r#"{"skip_idle_poll":true,"io_every":1}"#), 1000, "io_every 1 polls every other busy batch");
}

/// Task B parks, another thread wakes it and is joined, then the owner spawns A.
/// `{}` is FIFO on the shared queue. `local_queue` drains the owner spawn first.
#[cfg(feature = "mini-knob")]
#[test]
fn knob_local_queue_polls_owner_spawn_before_completed_remote_wake() {
    let order = |raw: &'static str| with_timeout(10, move || {
        knob(raw).block_on(async {
            let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let parked = std::rc::Rc::new(std::cell::Cell::new(false));
            let ev = std::sync::Arc::new(event_listener::Event::new());
            let listener = ev.listen();
            let log_b = log.clone();
            let parked_b = parked.clone();
            let hb = async_runtime_latency::mini_knob::spawn(async move {
                let mut listener = std::pin::pin!(listener);
                std::future::poll_fn(|cx| {
                    match std::future::Future::poll(listener.as_mut(), cx) {
                        std::task::Poll::Pending => { parked_b.set(true); std::task::Poll::Pending }
                        std::task::Poll::Ready(()) => std::task::Poll::Ready(()),
                    }
                }).await;
                log_b.borrow_mut().push("B-remote");
            });
            while !parked.get() { yield_n(1).await; }
            let e2 = ev.clone();
            std::thread::spawn(move || e2.notify(1)).join().unwrap();
            let log_a = log.clone();
            let ha = async_runtime_latency::mini_knob::spawn(async move { log_a.borrow_mut().push("A-owner"); });
            ha.await;
            hb.await;
            let order = log.borrow().clone();
            order
        })
    });
    assert_eq!(order("{}"), vec!["B-remote", "A-owner"]);
    assert_eq!(order(r#"{"local_queue":true}"#), vec!["A-owner", "B-remote"]);
}

/// Same 1000 spawn+await as the I/O counts: MAIN plus 1000 tasks is 2001 polls.
/// A reused batch that is not cleared re-polls stale ids and the count rises.
#[cfg(feature = "mini-knob")]
#[test]
fn knob_reuse_batch_polls_exactly_once_per_task_over_1000_spawns() {
    let polls = |raw: &'static str| with_timeout(10, move || {
        let r = knob(raw);
        r.block_on(spawn_await_n(1000));
        r.stats().polls
    });
    assert_eq!(polls(r#"{"reuse_batch":true}"#), 2001);
    assert_eq!(polls(r#"{"local_queue":true,"reuse_batch":true}"#), 2001);
}

/// Timing cannot tell a reused batch from a fresh `Vec`; the run loop must take the kept one.
#[cfg(feature = "mini-knob")]
#[test]
fn knob_reuse_batch_path_takes_the_kept_vec() {
    let s = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/mini_knob.rs")).unwrap();
    assert!(
        s.contains("if c.cfg.reuse_batch { std::mem::take(&mut *c.batch.borrow_mut()) }"),
        "reuse_batch must take the kept batch Vec"
    );
    assert!(s.contains("b.clear()"), "the reused batch must be cleared before refill");
}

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

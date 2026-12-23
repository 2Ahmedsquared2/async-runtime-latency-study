//! The settings `event_interval` and `global_queue_interval` of the rounds stage (A23) reach tokio. A file of its own: it counts every
//! epoll_wait of the process.
#![cfg(target_os = "linux")]
use async_runtime_latency::tuned_rt;

/// What the two intervals of tokio do, measured, because nothing in tokio reads them back: a chain of tasks on one worker, each
/// starting the next, never leaves it idle. Returns the polls of the driver for each 1,000 links, and the median number of links a
/// task from outside waits for.
fn intervals(more: serde_json::Value) -> (f64, u64) {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    static LINKS: AtomicU64 = AtomicU64::new(0);
    static STOP: AtomicBool = AtomicBool::new(false);
    fn link() {
        LINKS.fetch_add(1, Relaxed);
        if !STOP.load(Relaxed) { tokio::spawn(async { link() }); }
    }
    let mut s = serde_json::json!({"flavor":"multi_thread","worker_threads":1});
    s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let c = serde_json::from_value(serde_json::json!({"runtime":"tokio","use_case":"knob","tier":"knob",
        "allocator": tuned_rt::linked_allocator(), "settings": s, "rationale": ""})).unwrap();
    let rt = tuned_rt::tokio_runtime(&c, 1).unwrap();
    STOP.store(false, Relaxed);
    rt.spawn(async { link() });
    std::thread::sleep(std::time::Duration::from_millis(50));
    let (l0, p0) = (LINKS.load(Relaxed), EPOLLS.load(Relaxed));
    std::thread::sleep(std::time::Duration::from_millis(200));
    let polls = (EPOLLS.load(Relaxed) - p0) as f64 * 1000.0 / (LINKS.load(Relaxed) - l0) as f64;
    let mut waits: Vec<u64> = (0..101).map(|_| {
        let l0 = LINKS.load(Relaxed);
        rt.block_on(rt.spawn(async { LINKS.load(Relaxed) })).unwrap() - l0
    }).collect();
    STOP.store(true, Relaxed);
    waits.sort();
    (polls, waits[50])
}

static EPOLLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Stands in front of libc's, so that the test can count the polls of tokio's driver. Same arguments, same answer.
#[no_mangle]
extern "C" fn epoll_wait(fd: libc::c_int, ev: *mut libc::epoll_event, n: libc::c_int, ms: libc::c_int) -> libc::c_int {
    EPOLLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the caller's arguments, handed on as they came; no signal mask.
    unsafe { libc::epoll_pwait(fd, ev, n, ms, std::ptr::null()) }
}

#[test]
fn the_intervals_of_the_rounds_stage_reach_tokio() {
    let (base, _) = intervals(serde_json::json!({}));
    let (rare, _) = intervals(serde_json::json!({"event_interval":255}));
    let (_, q127) = intervals(serde_json::json!({"global_queue_interval":127}));
    let (_, q8128) = intervals(serde_json::json!({"global_queue_interval":8128}));
    println!("driver polls for 1,000 tasks: {base:.2} at the default 61, {rare:.2} at 255; median wait in tasks: {q127} at 127, {q8128} at 8128");
    // tokio counts a tick for a task and up to 3 more that it runs from the LIFO slot (MAX_LIFO_POLLS_PER_TICK), and each link here goes
    // to that slot: 4 tasks a tick. So 1000/(4*61) = 4.1 polls and 1000/(4*255) = 0.98; a wait is up to 4*127 = 508 tasks.
    assert!((3.5..4.8).contains(&base) && (0.8..1.2).contains(&rare), "{base} {rare}");
    assert!((1..=520).contains(&q127) && q8128 > 10 * q127, "{q127} {q8128}");
}

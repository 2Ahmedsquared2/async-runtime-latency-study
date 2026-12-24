//! What a program around the `rt2` loop needs: time limits, waiting for several things, a channel from other
//! threads, a stop signal, host names.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, channel, join, join_all, select, sleep, timeout, Config, Either, Elapsed, Idle, Runtime, Shutdown, TrySendError};
use std::cell::Cell;
use std::future::{pending, poll_fn, ready, Future};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);
/// Never passes in a test. Miri takes seconds for what is a millisecond otherwise.
const LONG: Duration = Duration::from_secs(if cfg!(miri) { 36_000 } else { 20 });

fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 test timed out")
}

/// Run `f` once per idle policy, each on a fresh runtime with a time limit.
fn on_each<Fut: Future<Output = ()> + 'static>(f: fn() -> Fut) {
    // Miri has no timerfd, so nothing can park there.
    let all = [Idle::NeverPark, Idle::Park, Idle::Prewake];
    for idle in all.into_iter().take(if cfg!(miri) { 1 } else { 3 }) {
        with_timeout(if cfg!(miri) { 600 } else { 30 }, move || Runtime::with_config(Config { idle, ..Config::default() }).block_on(f()));
    }
}

/// Sets its flag when it is dropped.
struct Flag(Rc<Cell<bool>>);
impl Drop for Flag {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

#[test]
fn timeout_ends_a_future_that_never_finishes_and_drops_it() {
    on_each(|| async {
        let dropped = Rc::new(Cell::new(false));
        let flag = Flag(dropped.clone());
        let t = Instant::now();
        let r = timeout(5 * MS, async move {
            let _flag = flag;
            pending::<()>().await;
        })
        .await;
        assert_eq!(r, Err(Elapsed));
        assert!(t.elapsed() >= 5 * MS);
        assert!(dropped.get(), "the future outlived its time limit");
    });
}

#[test]
fn timeout_returns_the_value_and_a_ready_future_beats_an_expired_limit() {
    on_each(|| async {
        assert_eq!(timeout(LONG, async { 7 }).await, Ok(7));
        assert_eq!(timeout(Duration::ZERO, ready(8)).await, Ok(8));
        assert_eq!(timeout(Duration::MAX, async { sleep(MS).await; 9 }).await, Ok(9));
        assert_eq!(timeout(Duration::ZERO, pending::<()>()).await, Err(Elapsed));
    });
}

#[test]
fn select_takes_the_first_and_drops_the_other() {
    on_each(|| async {
        let dropped = Rc::new(Cell::new(false));
        let flag = Flag(dropped.clone());
        let slow = async move {
            let _flag = flag;
            sleep(LONG).await;
        };
        assert_eq!(select(async { sleep(MS).await; 1 }, slow).await, Either::Left(1));
        assert!(dropped.get());
        assert_eq!(select(pending::<()>(), ready(2)).await, Either::Right(2));
        // Both ready: always the left one, so a stop signal put first is never passed over.
        for _ in 0..100 {
            assert_eq!(select(ready(1), ready(2)).await, Either::Left(1));
        }
    });
}

#[test]
fn select_keeps_a_future_that_was_lent() {
    on_each(|| async {
        // Its end stays where it was, however often it is lent.
        let mut tick = sleep(20 * MS);
        let t = Instant::now();
        while let Either::Left(()) = select(sleep(MS), &mut tick).await {}
        assert!(t.elapsed() >= 20 * MS);
        // Counted in rounds and not in time, because a busy machine can take longer than any limit for one round.
        let stop = Shutdown::new();
        let mut wait = stop.wait();
        let mut rounds = 0;
        while let Either::Right(()) = select(&mut wait, sleep(MS)).await {
            rounds += 1;
            if rounds == 3 {
                stop.trigger();
            }
        }
        assert_eq!(rounds, 3);
    });
}

#[test]
fn join_runs_its_futures_at_the_same_time() {
    on_each(|| async {
        // Every future has to begin before the first one ends.
        let log = std::cell::RefCell::new(Vec::new());
        let step = |i: u32| {
            let log = &log;
            async move {
                log.borrow_mut().push("begin");
                sleep((30 - i * 5) * MS).await;
                log.borrow_mut().push("end");
                i
            }
        };
        assert_eq!(join(step(0), step(1)).await, (0, 1));
        assert_eq!(log.take(), ["begin", "begin", "end", "end"]);
        assert_eq!(join_all((0..5).map(step)).await, [0, 1, 2, 3, 4], "results keep the order of the futures");
        assert_eq!(log.take(), [["begin"; 5], ["end"; 5]].concat());
        assert!(join_all(Vec::<std::future::Ready<()>>::new()).await.is_empty());
    });
}

#[test]
fn join_all_does_not_poll_a_finished_future_again() {
    on_each(|| async {
        let once = |n: u32| {
            let mut done = false;
            poll_fn(move |_| {
                assert!(!std::mem::replace(&mut done, true), "polled after it was ready");
                Poll::Ready(n)
            })
        };
        let v = join_all([once(1), once(2)]).await;
        assert_eq!(v, [1, 2]);
        assert_eq!(join(once(3), async { sleep(2 * MS).await; 4 }).await, (3, 4));
    });
}

#[test]
fn channel_carries_everything_from_several_threads_in_order() {
    on_each(|| async {
        let n = if cfg!(miri) { 60 } else { 20_000u32 };
        let (tx, mut rx) = channel::<(usize, u32)>(64);
        let threads: Vec<_> = (0..3)
            .map(|who| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    for i in 0..n {
                        let mut v = (who, i);
                        while let Err(e) = tx.try_send(v) {
                            let TrySendError::Full(back) = e else { panic!("closed") };
                            v = back;
                            std::thread::yield_now();
                        }
                    }
                })
            })
            .collect();
        drop(tx);
        let mut next = [0u32; 3];
        while let Some((who, i)) = rx.recv().await {
            assert_eq!(i, next[who]);
            next[who] += 1;
        }
        assert_eq!(next, [n; 3]);
        for t in threads {
            t.join().unwrap();
        }
    });
}

#[test]
fn channel_wakes_a_waiting_receiver_every_time() {
    on_each(|| async {
        // One value at a time, so nearly every receive has to wait: a lost wake hangs the test.
        let n = if cfg!(miri) { 40 } else { 3_000 };
        let (tx, mut rx) = channel::<u32>(1);
        let (ack, acked) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            for i in 0..n {
                tx.try_send(i).unwrap();
                acked.recv().unwrap();
            }
        });
        for i in 0..n {
            assert_eq!(rx.recv().await, Some(i));
            ack.send(()).unwrap();
        }
        assert_eq!(rx.recv().await, None);
        t.join().unwrap();
    });
}

#[test]
fn a_full_channel_gives_the_value_back_and_a_closed_one_says_so() {
    on_each(|| async {
        let (tx, mut rx) = channel(2);
        tx.try_send(1).unwrap();
        tx.try_send(2).unwrap();
        assert_eq!(tx.try_send(3), Err(TrySendError::Full(3)));
        assert_eq!(rx.try_recv(), Some(1));
        tx.try_send(4).unwrap();
        drop(tx);
        assert_eq!((rx.recv().await, rx.recv().await, rx.recv().await), (Some(2), Some(4), None), "values sent before the close arrive");
        let (tx, rx) = channel(2);
        drop(rx);
        assert_eq!(tx.try_send(1), Err(TrySendError::Closed(1)));
    });
}

#[test]
fn channel_drops_what_was_never_received() {
    struct Count(Arc<AtomicUsize>);
    impl Drop for Count {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let n = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = channel(4);
    for _ in 0..3 {
        assert!(tx.try_send(Count(n.clone())).is_ok());
    }
    drop(rx);
    drop(tx);
    assert_eq!(n.load(Ordering::SeqCst), 3);
}

#[test]
fn a_channel_that_is_never_empty_lets_other_tasks_run() {
    on_each(|| async {
        let other_ran = std::rc::Rc::new(std::cell::Cell::new(false));
        let (tx, mut rx) = channel(1);
        tx.try_send(0).unwrap();
        let ran = other_ran.clone();
        let receiver = rt2::spawn(async move {
            // Refill before each receive: there is always a value, as with a sender that is never slower.
            for i in 1..=10_000 {
                assert_eq!(rx.recv().await, Some(i - 1), "a value was lost or changed its place");
                tx.try_send(i).unwrap();
                if ran.get() {
                    return i;
                }
            }
            panic!("nobody else ran during 10000 receives");
        });
        rt2::spawn(async move { other_ran.set(true) });
        assert!(receiver.await <= 1_000);
    });
}

#[test]
fn shutdown_from_another_thread_ends_every_waiter() {
    on_each(|| async {
        let stop = Shutdown::new();
        let tasks: Vec<_> = (0..3)
            .map(|i| {
                let stop = stop.clone();
                rt2::spawn(async move {
                    let mut wait = stop.wait();
                    let mut turns = 0;
                    while let Either::Right(()) = select(&mut wait, sleep(MS)).await {
                        turns += 1;
                    }
                    (i, turns)
                })
            })
            .collect();
        // This one has no timer that polls it again by chance: only the signal can wake it.
        let only = stop.clone();
        let only = rt2::spawn(async move { only.wait().await });
        let from = stop.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(20 * MS);
            from.trigger();
            from.trigger();
        });
        assert!(!stop.is_triggered());
        let done = timeout(LONG, join_all(tasks)).await.expect("a task did not stop");
        timeout(LONG, only).await.expect("the signal did not wake a task that only waits");
        assert_eq!(done.iter().map(|d| d.0).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(done.iter().all(|d| d.1 > 0));
        // Later waiters see it at once.
        assert!(stop.is_triggered());
        assert_eq!(timeout(Duration::ZERO, stop.wait()).await, Ok(()));
        t.join().unwrap();
    });
}

#[test]
fn a_signal_triggers_the_shutdown() {
    // In a process of its own: signals belong to the whole process.
    if std::env::var_os("RT2_SIGNAL_CHILD").is_some() {
        let stop = Shutdown::on_signals().unwrap();
        println!("ready");
        let r = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
            // A task of its own, because `timeout` looks at its future once more at the end.
            timeout(LONG, rt2::spawn(async move { stop.wait().await })).await
        });
        println!("{}", if r.is_ok() { "clean end" } else { "no signal" });
        std::process::exit(0);
    }
    for sig in ["-INT", "-TERM"] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "a_signal_triggers_the_shutdown", "--nocapture"])
            .env("RT2_SIGNAL_CHILD", "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut seen = String::new();
        while !seen.contains("ready") {
            assert!(std::io::BufRead::read_line(&mut out, &mut seen).unwrap() > 0, "child ended early: {seen}");
        }
        assert!(std::process::Command::new("kill").args([sig, &child.id().to_string()]).status().unwrap().success());
        std::io::Read::read_to_string(&mut out, &mut seen).unwrap();
        assert!(child.wait().unwrap().success() && seen.contains("clean end"), "{sig}: {seen}");
    }
}

#[test]
fn a_host_name_is_looked_up_while_the_loop_runs_on() {
    on_each(|| async {
        let turns = Rc::new(Cell::new(0));
        let t = turns.clone();
        rt2::spawn(async move {
            loop {
                sleep(MS / 10).await;
                t.set(t.get() + 1);
            }
        });
        let v = rt2::resolve("localhost", 4321).await.unwrap();
        assert!(!v.is_empty() && v.iter().all(|a| a.ip().is_loopback() && a.port() == 4321), "{v:?}");
        // `.invalid` never exists (RFC 6761).
        assert!(timeout(Duration::from_secs(25), rt2::resolve("no-such-host.invalid", 1)).await.unwrap().is_err());
        assert_eq!(rt2::resolve("127.0.0.1", 5).await.unwrap(), ["127.0.0.1:5".parse().unwrap()]);
        assert_eq!(rt2::resolve("::1", 5).await.unwrap(), ["[::1]:5".parse().unwrap()]);
    });
}

#[test]
fn connect_host_tries_the_next_address_and_reports_a_refusal() {
    on_each(|| async {
        // Listens on IPv4 only, while `localhost` may give the IPv6 address first.
        let l = rt2::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let (c, s) = join(rt2::connect_host("localhost", port, Duration::from_secs(5)), l.accept()).await;
        assert_eq!(c.unwrap().peer_addr().unwrap().port(), port);
        drop((l, s));
        let e = rt2::connect_host("localhost", port, Duration::from_secs(5)).await.err().expect("nobody listens");
        assert_eq!(e.kind(), std::io::ErrorKind::ConnectionRefused);
    });
}

/// A helper thread started from a pinned core must not land on that core.
#[cfg(target_os = "linux")]
#[test]
fn a_lookup_does_not_run_on_the_pinned_core() {
    let ids = core_affinity::get_core_ids().unwrap();
    if ids.len() < 2 {
        eprintln!("one CPU: nothing to check");
        return;
    }
    let core = ids[0].id;
    let allowed = with_timeout(20, move || {
        Runtime::with_config(Config { pin_core: Some(core), ..Config::default() }).block_on(async {
            rt2::on_helper_thread(|| core_affinity::get_core_ids().unwrap().iter().map(|c| c.id).collect::<Vec<_>>()).await.unwrap()
        })
    });
    assert!(!allowed.contains(&core) && allowed.len() == ids.len() - 1, "{allowed:?}, pinned {core}");
}

//! What a program around the `rt2` loop needs: time limits, waiting for several things, a channel from other
//! threads, a stop signal, waits between tries.
#![cfg(feature = "rt2")]

use async_runtime_latency::rt2::{self, channel, join, join_all, select, sleep, timeout, Backoff, Config, Either, Elapsed, Idle, Runtime, Shutdown, TrySendError};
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

/// Not ready this many times, then ready. It uses no clock and none of the 128 calls.
struct Rounds(u32);
impl Future for Rounds {
    type Output = ();
    fn poll(mut self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> Poll<()> {
        if self.0 == 0 {
            return Poll::Ready(());
        }
        self.0 -= 1;
        Poll::Pending
    }
}

#[test]
fn select_keeps_a_future_that_was_lent() {
    on_each(|| async {
        // `yield_now` is not ready when it is first asked, so each round asks the lent one once.
        let (mut lent, mut rounds) = (Rounds(50), 0);
        while let Either::Left(()) = select(rt2::yield_now(), &mut lent).await {
            rounds += 1;
            assert!(rounds <= 50, "the lent future started again");
        }
        assert_eq!(rounds, 50);
        // Its end stays where it was, however often it is lent.
        // The clock first: read after the sleep is made, a pause between the two lines would make the time too short.
        let t = Instant::now();
        let mut tick = sleep(20 * MS);
        // The first future is never ready when it is first asked. A bare `sleep(MS)` can be: under Miri more than a
        // millisecond passes before its first poll. The next test shows what follows.
        let work = || async {
            rt2::yield_now().await;
            sleep(MS).await;
        };
        while let Either::Left(()) = select(work(), &mut tick).await {}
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
fn a_first_future_that_is_ready_every_time_hides_the_second() {
    on_each(|| async {
        let mut lent = Rounds(5);
        for _ in 0..1_000 {
            assert_eq!(select(ready(()), &mut lent).await, Either::Left(()));
        }
        assert_eq!(lent.0, 5, "the second future was asked");
        // The same loop the other way round.
        let mut rounds = 0;
        while let Either::Right(()) = select(&mut lent, ready(())).await {
            rounds += 1;
            assert!(rounds <= 5, "the first future was not asked");
        }
        assert_eq!(rounds, 5);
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
        // Tasks that have had a turn. The signal waits for all three, not for a time.
        let working = Arc::new(AtomicUsize::new(0));
        let tasks: Vec<_> = (0..3)
            .map(|i| {
                let (stop, working) = (stop.clone(), working.clone());
                rt2::spawn(async move {
                    let mut wait = stop.wait();
                    let mut turns = 0;
                    while let Either::Right(()) = select(&mut wait, sleep(MS)).await {
                        turns += 1;
                        if turns == 1 {
                            working.fetch_add(1, Ordering::SeqCst);
                        }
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
            while working.load(Ordering::SeqCst) < 3 {
                std::thread::sleep(MS);
            }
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
#[cfg_attr(miri, ignore = "starts processes")]
fn a_signal_triggers_the_shutdown() {
    // In a process of its own: signals belong to the whole process.
    if std::env::var_os("RT2_SIGNAL_CHILD").is_some() {
        let stop = Shutdown::on_signals().unwrap();
        // The stubborn child says it later: its waiters have to be there before the signal.
        if std::env::var_os("RT2_SIGNAL_STUBBORN").is_none() {
            println!("ready");
        }
        if std::env::var_os("RT2_SIGNAL_FORK").is_some() {
            // SAFETY: the child calls only `pause`, which a child of a program with threads may do.
            let child = unsafe { libc::fork() };
            if child == 0 {
                loop {
                    // SAFETY: `pause` has no conditions.
                    unsafe { libc::pause() };
                }
            }
            assert!(child > 0);
            // SAFETY: `child` is a child of this process that nobody has waited for.
            unsafe { libc::kill(child, libc::SIGINT) };
            let (mut status, t) = (0, Instant::now());
            // SAFETY: as above, and `status` is live.
            while unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) } == 0 {
                if t.elapsed() > LONG / 4 {
                    // SAFETY: as above.
                    unsafe { libc::kill(child, libc::SIGKILL) };
                    panic!("the signal did not end the forked child");
                }
                std::thread::sleep(MS);
            }
            assert!(libc::WIFSIGNALED(status) && libc::WTERMSIG(status) == libc::SIGINT);
            std::thread::sleep(50 * MS);
            println!("{}", if stop.is_triggered() { "the child's signal stopped the parent" } else { "clean end" });
            std::process::exit(0);
        }
        if std::env::var_os("RT2_SIGNAL_STUBBORN").is_some() {
            // A program that sees the signal and does not end: a waker that panics, and an `atexit` function that hangs.
            extern "C" fn hang() {
                std::thread::sleep(LONG);
            }
            // SAFETY: `hang` is a function of the right type and never unwinds.
            assert_eq!(unsafe { libc::atexit(hang) }, 0);
            let mut bad = [stop.wait(), stop.wait()];
            for (wait, waker) in bad.iter_mut().zip([Arc::new(WorseWake).into(), Arc::new(BadWake).into()]) {
                assert!(std::pin::Pin::new(wait).poll(&mut std::task::Context::from_waker(&waker)).is_pending());
            }
            println!("ready");
            Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(stop.wait());
            // The panic of the first waker ends in the signal thread, which has to drop its payload.
            let t = Instant::now();
            while BAD_PAYLOADS_DROPPED.load(Ordering::SeqCst) == 0 {
                assert!(t.elapsed() < LONG / 4, "the signal thread leaked the payload of a panic");
                std::thread::sleep(MS);
            }
            println!("stopping");
            std::thread::sleep(LONG);
            std::process::exit(0);
        }
        let r = Runtime::with_config(Config { idle: Idle::Park, ..Config::default() }).block_on(async {
            // A task of its own, because `timeout` looks at its future once more at the end.
            timeout(LONG, rt2::spawn(async move { stop.wait().await })).await
        });
        println!("{}", if r.is_ok() { "clean end" } else { "no signal" });
        std::process::exit(0);
    }
    for (sig, stubborn) in [("-INT", None), ("-TERM", None), ("-INT", Some(130)), ("-TERM", Some(143))] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "a_signal_triggers_the_shutdown", "--nocapture"])
            .env("RT2_SIGNAL_CHILD", "1")
            .envs(stubborn.map(|_| ("RT2_SIGNAL_STUBBORN", "1")))
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut seen = String::new();
        let mut until = |word: &str, seen: &mut String| {
            while !seen.contains(word) {
                assert!(std::io::BufRead::read_line(&mut out, seen).unwrap() > 0, "child ended early: {seen}");
            }
        };
        let kill = || assert!(std::process::Command::new("kill").args([sig, &child.id().to_string()]).status().unwrap().success());
        until("ready", &mut seen);
        kill();
        if let Some(code) = stubborn {
            until("stopping", &mut seen);
            let t = Instant::now();
            kill();
            assert_eq!(child.wait().unwrap().code(), Some(code), "the second signal did not end the process");
            assert!(t.elapsed() < LONG / 2, "the second signal took {:?}", t.elapsed());
            continue;
        }
        std::io::Read::read_to_string(&mut out, &mut seen).unwrap();
        assert!(child.wait().unwrap().success() && seen.contains("clean end"), "{sig}: {seen}");
    }
}

#[test]
#[cfg_attr(miri, ignore = "starts processes")]
fn a_signal_to_a_forked_child_does_not_stop_the_parent() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_signal_triggers_the_shutdown", "--nocapture"])
        .env("RT2_SIGNAL_CHILD", "1")
        .env("RT2_SIGNAL_FORK", "1")
        .output()
        .unwrap();
    let seen = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && seen.contains("clean end"), "{seen}{}", String::from_utf8_lossy(&out.stderr));
}

/// Completes sleeps for ever, so it uses up the 128 calls of every poll that it is given, as a socket that always has
/// more to read does.
async fn busy() {
    loop {
        sleep(Duration::ZERO).await;
    }
}

/// As a task of its own: `block_on` polls a spawned task and the main future in different places.
async fn within_limit<F: Future<Output = ()> + 'static>(what: &'static str, f: F) {
    let t = Instant::now();
    let task = rt2::spawn(f);
    // Polled first and by the main future, so nothing in the task can hold this back.
    match select(sleep(LONG / 2), task).await {
        Either::Left(()) => panic!("{what}: still waiting after {:?}", t.elapsed()),
        Either::Right(()) => {}
    }
}

#[test]
fn a_timeout_ends_a_future_that_uses_up_every_share() {
    on_each(|| async {
        within_limit("timeout", async {
            assert_eq!(timeout(5 * MS, busy()).await, Err(Elapsed));
            assert_eq!(rt2::timeout_at(Instant::now() + 5 * MS, busy()).await, Err(Elapsed));
        })
        .await;
    });
}

#[test]
#[cfg_attr(miri, ignore = "sockets")]
fn a_timeout_ends_the_reading_of_a_socket_that_always_has_more() {
    on_each(|| async {
        // 16 shares of 512 reads, all there before the first one, so no read ever finds the socket empty.
        const N: usize = 16 * 512;
        let l = rt2::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (c, a) = join(rt2::TcpStream::connect(l.local_addr().unwrap()), l.accept()).await;
        let (mut s, mut peer) = (c.unwrap(), a.unwrap().0);
        peer.write_all(&[1; N]).await.unwrap();
        sleep(20 * MS).await;
        rt2::yield_now().await; // the reading starts with a whole share
        let mut reads = 0;
        let all = async {
            while reads < N {
                assert_eq!(s.read(&mut [0]).await.unwrap(), 1);
                reads += 1;
            }
        };
        // Over from the start. The first poll still gives the reading its share.
        assert_eq!(timeout(Duration::ZERO, all).await, Err(Elapsed));
        // One call that takes everything, and the other 127 calls in reads from the buffer, four for one.
        assert_eq!(reads, 1 + 4 * 127);
    });
}

#[test]
fn a_loop_of_limits_that_are_over_at_once_leaves_its_poll() {
    on_each(|| async {
        let ran = Rc::new(Cell::new(false));
        let r = ran.clone();
        let spinner = rt2::spawn(async move {
            for i in 0..10_000 {
                if r.get() {
                    return i;
                }
                assert_eq!(timeout(Duration::ZERO, pending::<()>()).await, Err(Elapsed));
            }
            panic!("nobody else ran during 10000 limits");
        });
        rt2::spawn(async move { ran.set(true) });
        assert!(spinner.await <= 256);
    });
}

#[test]
fn the_clock_of_a_timeout_starts_when_it_is_made() {
    on_each(|| async {
        let limit = timeout(5 * MS, pending::<()>());
        std::thread::sleep(6 * MS);
        let t = Instant::now();
        // The limit is over, so its first poll says so.
        let mut limit = std::pin::pin!(limit);
        assert_eq!(poll_fn(|cx| Poll::Ready(limit.as_mut().poll(cx))).await, Poll::Ready(Err(Elapsed)), "after {:?}", t.elapsed());
    });
}

#[test]
fn select_reaches_its_second_future_behind_one_that_uses_up_every_share() {
    on_each(|| async {
        within_limit("select", async {
            assert_eq!(select(busy(), sleep(5 * MS)).await, Either::Right(()));
        })
        .await;
        // The first one is asked first again after the second had its turn.
        within_limit("select, the other way round", async {
            assert_eq!(select(sleep(5 * MS), busy()).await, Either::Left(()));
        })
        .await;
        // The first one loses its turn once, because it uses up a whole share, and has to get it back.
        within_limit("select, one share and then a sleep", async {
            rt2::yield_now().await; // starts with a whole share
            let first = async {
                for _ in 0..129 {
                    sleep(Duration::ZERO).await;
                }
                sleep(5 * MS).await;
            };
            assert_eq!(select(first, busy()).await, Either::Left(()));
        })
        .await;
    });
}

#[test]
fn a_loop_of_selects_asks_the_first_future_first_although_the_share_runs_out_between_them() {
    on_each(|| async {
        // Both are ready every time, and every 129th `select` starts with nothing left.
        for i in 0..1_000 {
            assert_eq!(select(sleep(Duration::ZERO), sleep(Duration::ZERO)).await, Either::Left(()), "round {i}");
        }
    });
}

#[test]
fn a_loop_of_selects_reaches_its_first_future_when_every_round_ends_with_the_share() {
    async fn calls(n: usize) {
        for _ in 0..n {
            sleep(Duration::ZERO).await;
        }
    }
    on_each(|| async {
        // Every new `select` starts with nothing left, and the second future is ready whenever it has a share.
        for (inside, after) in [(128, 0), (1, 127), (1, 255), (1, 511)] {
            within_limit("loop of selects", async move {
                rt2::yield_now().await; // the first round starts with a whole share
                let mut tick = sleep(MS);
                while let Either::Right(()) = select(&mut tick, calls(inside)).await {
                    calls(after).await;
                }
            })
            .await;
        }
        // The same with a channel that never runs empty.
        within_limit("loop of selects on a channel", async {
            let (tx, mut rx) = channel(128);
            rt2::yield_now().await;
            let mut tick = sleep(MS);
            loop {
                while tx.try_send(0u8).is_ok() {}
                let batch = async {
                    for _ in 0..128 {
                        rx.recv().await.unwrap();
                    }
                };
                if let Either::Left(()) = select(&mut tick, batch).await {
                    break;
                }
            }
        })
        .await;
    });
}

/// The loops that docs/rt2-guide.md gives for the cases in which a `select` that is made anew forgets whose turn it was.
#[test]
fn the_loops_of_the_guide_see_a_sleep_that_is_due() {
    on_each(|| async {
        // A `select` inside another one, with a channel that never runs empty.
        for lend in [false, true] {
            within_limit("select in a loop of selects", async move {
                let (tx, mut rx) = channel(1);
                let mut pump = std::pin::pin!(busy());
                let mut tick = sleep(MS);
                tx.try_send(0u8).unwrap();
                if lend {
                    let mut inner = select(&mut pump, &mut tick);
                    while let Either::Right(_) = select(&mut inner, rx.recv()).await {
                        tx.try_send(0u8).unwrap();
                    }
                } else {
                    while let Either::Right(_) = select(select(&mut tick, &mut pump), rx.recv()).await {
                        tx.try_send(0u8).unwrap();
                    }
                }
            })
            .await;
        }
        // The share is gone before each `select`, and the second future is ready without a call.
        within_limit("a turn before the select", async {
            let mut tick = sleep(MS);
            loop {
                for _ in 0..128 {
                    sleep(Duration::ZERO).await;
                }
                rt2::yield_now().await;
                if let Either::Left(()) = select(&mut tick, ready(())).await {
                    break;
                }
            }
        })
        .await;
    });
}

#[test]
fn nested_waits_reach_everything_behind_two_busy_futures() {
    on_each(|| async {
        within_limit("select in select", async {
            assert_eq!(select(busy(), select(busy(), sleep(5 * MS))).await, Either::Right(Either::Right(())));
        })
        .await;
        // The join asks `busy` first in every other poll, and the wait inside it then has no share at all: such a poll
        // must not count as the turn of either of its two futures.
        for inside in 0..4 {
            within_limit("wait in join", async move {
                let done = Rc::new(Cell::new(false));
                let d = done.clone();
                let inner = async move {
                    let until = |over: Rc<Cell<bool>>| async move {
                        while !over.get() {
                            sleep(Duration::ZERO).await;
                        }
                    };
                    let over = Rc::new(Cell::new(false));
                    let o = over.clone();
                    let ends = async move {
                        sleep(5 * MS).await;
                        o.set(true);
                    };
                    match inside {
                        0 => assert_eq!(select(sleep(5 * MS), busy()).await, Either::Left(())),
                        1 => assert_eq!(select(busy(), sleep(5 * MS)).await, Either::Right(())),
                        2 => drop(join(ends, until(over)).await),
                        _ => drop(join(until(over), ends).await),
                    }
                    d.set(true);
                };
                let outer = async move {
                    while !done.get() {
                        sleep(Duration::ZERO).await;
                    }
                };
                join(outer, inner).await;
            })
            .await;
        }
    });
}

#[test]
fn join_and_join_all_reach_everything_behind_busy_futures() {
    on_each(|| async {
        // `until` ends the busy ones once the sleep behind them has been ready.
        let until = |done: Rc<Cell<bool>>| async move {
            while !done.get() {
                sleep(Duration::ZERO).await;
            }
        };
        let over = |done: Rc<Cell<bool>>| async move {
            sleep(5 * MS).await;
            done.set(true);
        };
        within_limit("join", async move {
            let done = Rc::new(Cell::new(false));
            join(until(done.clone()), over(done)).await;
        })
        .await;
        within_limit("join_all", async move {
            let done = Rc::new(Cell::new(false));
            let mut all: Vec<std::pin::Pin<Box<dyn Future<Output = ()>>>> = Vec::new();
            for _ in 0..3 {
                all.push(Box::pin(until(done.clone())));
            }
            all.insert(2, Box::pin(over(done)));
            join_all(all).await;
        })
        .await;
    });
}

#[test]
fn join_drops_a_future_as_soon_as_it_is_ready() {
    on_each(|| async {
        let dropped = Rc::new(Cell::new(false));
        let flag = Flag(dropped.clone());
        // A future that keeps what it holds until it is dropped, unlike an `async` block, which drops it at its end.
        let holds = poll_fn(move |_| {
            let _keep = &flag;
            Poll::Ready(())
        });
        join(holds, async {
            sleep(MS).await;
            assert!(dropped.get(), "still there while the other one runs");
        })
        .await;
    });
}

#[test]
fn a_wait_adds_little_to_the_size_of_its_futures() {
    let big = || {
        let b = [0u8; 4096];
        async move {
            yield_twice().await;
            b[0]
        }
    };
    async fn yield_twice() {
        rt2::yield_now().await;
        rt2::yield_now().await;
    }
    let one = size_of_val(&big());
    for (what, size, futures) in [
        ("timeout", size_of_val(&timeout(MS, big())), 1),
        ("select", size_of_val(&select(big(), big())), 2),
        ("join", size_of_val(&join(big(), big())), 2),
        ("timeout of a select", size_of_val(&timeout(MS, select(big(), big()))), 2),
    ] {
        assert!(size <= futures * one + 128, "{what}: {size} bytes for {futures} futures of {one}");
    }
}

#[test]
fn receiving_counts_toward_the_share_of_the_task() {
    on_each(|| async {
        // Two channels that are never empty, read in turns: together they have one share, not one each.
        let polls = Rc::new(Cell::new(0));
        let (tx, mut rx) = channel(1);
        let (ty, mut ry) = channel(1);
        let mut work = std::pin::pin!(async {
            for i in 0..640 {
                tx.try_send(i).unwrap();
                ty.try_send(i).unwrap();
                assert_eq!((rx.recv().await, ry.recv().await), (Some(i), Some(i)), "a value was lost or changed its place");
            }
        });
        poll_fn(|cx| {
            polls.set(polls.get() + 1);
            work.as_mut().poll(cx)
        })
        .await;
        assert!(polls.get() >= 10, "{} polls for 1280 receives", polls.get());
    });
}

#[test]
fn a_receive_that_is_given_up_loses_nothing() {
    on_each(|| async {
        let n = if cfg!(miri) { 30 } else { 5_000u32 };
        let (tx, mut rx) = channel(8);
        let (go, wait) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            wait.recv().unwrap();
            for i in 0..n {
                while tx.try_send(i).is_err() {
                    std::thread::yield_now();
                }
            }
        });
        // The channel starts empty, so the first receive is given up for sure.
        let mut next = 0;
        assert_eq!(timeout(Duration::ZERO, rx.recv()).await, Err(Elapsed));
        go.send(()).unwrap();
        loop {
            match timeout(Duration::ZERO, rx.recv()).await {
                Ok(Some(v)) => {
                    assert_eq!(v, next);
                    next += 1;
                }
                Ok(None) => break,
                Err(Elapsed) => {}
            }
        }
        assert_eq!(next, n);
        t.join().unwrap();
    });
}

/// Counts its drops.
struct Count(Arc<AtomicUsize>);
impl Drop for Count {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_receiver_that_goes_away_drops_what_is_waiting_although_senders_live() {
    let n = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = channel(4);
    for _ in 0..3 {
        assert!(tx.try_send(Count(n.clone())).is_ok());
    }
    drop(rx);
    assert_eq!(n.load(Ordering::SeqCst), 3, "values nobody can receive stay until the last sender goes");
    assert!(matches!(tx.try_send(Count(n.clone())), Err(TrySendError::Closed(_))));
}

#[test]
fn a_value_sent_while_the_receiver_goes_away_does_not_stay_behind() {
    // One value and one receiver that goes, started together, with delays that move the two against each other: some
    // rounds hit the few instructions between the sender's look and its push.
    with_timeout(if cfg!(miri) { 600 } else { 60 }, || {
        let rounds = if cfg!(miri) { 40 } else { 100_000 };
        let (n, go, done) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let wait_for = |a: &AtomicUsize, at_least: usize| {
            while a.load(Ordering::Acquire) < at_least {
                std::thread::yield_now();
            }
        };
        let delay = |turns: usize| (0..turns).for_each(|_| std::hint::spin_loop());
        let (txs, rxs): (Vec<_>, Vec<_>) = (0..rounds).map(|_| channel(1)).unzip();
        let (count, g, d) = (n.clone(), go.clone(), done.clone());
        // The senders live until the end, so only the receiver or the sending itself can drop a value.
        let t = std::thread::spawn(move || {
            for (i, tx) in txs.iter().enumerate() {
                wait_for(&g, i + 1);
                delay(i % 32);
                let _ = tx.try_send(Count(count.clone()));
                d.store(i + 1, Ordering::Release);
            }
            txs
        });
        for (i, rx) in rxs.into_iter().enumerate() {
            go.store(i + 1, Ordering::Release);
            delay(i / 32 % 32);
            drop(rx);
            wait_for(&done, i + 1);
            assert_eq!(n.load(Ordering::SeqCst), i + 1, "a value sent while the receiver went away was kept");
        }
        drop(t.join().unwrap());
    });
}

#[test]
fn a_receiver_that_goes_away_lets_go_of_its_waker() {
    struct Noop;
    impl std::task::Wake for Noop {
        fn wake(self: Arc<Self>) {}
    }
    let task = Arc::new(Noop);
    let (tx, mut rx) = channel::<u8>(1);
    let waker = task.clone().into();
    assert!(rx.poll_recv(&mut std::task::Context::from_waker(&waker)).is_pending());
    drop(waker);
    assert!(Arc::strong_count(&task) > 1, "the channel has to keep the waker of a receiver that waits");
    drop(rx);
    assert_eq!(Arc::strong_count(&task), 1);
    drop(tx);
}

#[test]
fn backoff_doubles_up_to_its_limit_and_starts_again_after_a_reset() {
    let (first, max) = (100 * MS, 1_000 * MS);
    let mut b = Backoff::new(first, max);
    for round in 0..200 {
        for (i, step) in [100, 200, 400, 800, 1_000, 1_000, 1_000].into_iter().enumerate() {
            assert_eq!(usize::try_from(b.tries()).unwrap(), i);
            let (w, step) = (b.next_wait(), step * MS);
            assert!(w >= step / 2 && w <= step, "round {round}, wait {i}: {w:?}");
        }
        b.reset();
    }
    // A small first wait gets to its limit too, and neither the largest wait nor a very late try overflows.
    for (first, max) in [(Duration::from_nanos(1), Duration::from_secs(3_600)), (Duration::MAX, Duration::MAX), (MS, Duration::ZERO)] {
        let mut b = Backoff::new(first, max);
        for _ in 0..200 {
            assert!(b.next_wait() <= max);
        }
        assert!(b.next_wait() >= max / 2, "from {first:?}: {:?} of {max:?}", b.next_wait());
    }
}

#[test]
fn two_backoffs_do_not_wait_in_step() {
    let waits = |mut b: Backoff| (0..8).map(|_| b.next_wait()).collect::<Vec<_>>();
    let b = Backoff::new(100 * MS, 1_000 * MS);
    let (x, y) = (waits(b.clone()), waits(b.clone()));
    assert_ne!(x, y, "copies of one setting come back at the same time");
    assert_ne!(x, waits(Backoff::new(100 * MS, 1_000 * MS)));
}

/// A waker of another library that panics.
struct BadWake;
impl std::task::Wake for BadWake {
    fn wake(self: Arc<Self>) {
        panic!("a waker that panics");
    }
}

static BAD_PAYLOADS_DROPPED: AtomicUsize = AtomicUsize::new(0);
struct BadPayload;
impl Drop for BadPayload {
    fn drop(&mut self) {
        BAD_PAYLOADS_DROPPED.fetch_add(1, Ordering::SeqCst);
        panic!("a payload that panics");
    }
}

/// Panics with a payload that panics again when it is dropped.
struct WorseWake;
impl std::task::Wake for WorseWake {
    fn wake(self: Arc<Self>) {
        std::panic::panic_any(BadPayload);
    }
}

struct Woken(AtomicUsize);
impl std::task::Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn a_waker_that_panics_does_not_leave_the_other_waiters_asleep() {
    let stop = Shutdown::new();
    let woken = Arc::new(Woken(AtomicUsize::new(0)));
    let mut waits = Vec::new();
    for waker in [Arc::new(BadWake).into(), woken.clone().into(), Arc::new(BadWake).into(), woken.clone().into()] {
        let mut wait = stop.wait();
        assert!(std::pin::Pin::new(&mut wait).poll(&mut std::task::Context::from_waker(&waker)).is_pending());
        waits.push(wait);
    }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| stop.trigger()));
    assert_eq!(woken.0.load(Ordering::SeqCst), 2, "a waiter behind one whose waker panics was not woken");
    assert!(r.is_err(), "the panic was swallowed");
}

#[test]
#[cfg_attr(miri, ignore = "the panic of the payload's drop is leaked on purpose")]
fn a_payload_that_panics_in_its_drop_stops_no_other_waiter() {
    fn trigger(wakers: [std::task::Waker; 2]) -> Box<dyn std::any::Any + Send> {
        let stop = Shutdown::new();
        let woken = Arc::new(Woken(AtomicUsize::new(0)));
        let mut waits = Vec::new();
        for waker in wakers.into_iter().chain([woken.clone().into()]) {
            let mut wait = stop.wait();
            assert!(std::pin::Pin::new(&mut wait).poll(&mut std::task::Context::from_waker(&waker)).is_pending());
            waits.push(wait);
        }
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| stop.trigger()));
        assert_eq!(woken.0.load(Ordering::SeqCst), 1, "a waiter behind a payload that panics was not woken");
        r.unwrap_err()
    }
    // The first payload is handed on, the second is dropped inside `trigger`.
    fn both() {
        let first = trigger([Arc::new(BadWake).into(), Arc::new(WorseWake).into()]);
        assert_eq!(first.downcast_ref::<&str>(), Some(&"a waker that panics"));
        let first = trigger([Arc::new(WorseWake).into(), Arc::new(WorseWake).into()]);
        assert!(first.is::<BadPayload>());
        std::mem::forget(first);
    }
    both();
    // The same on a thread that is unwinding already, where a panic that leaves a `Drop` would end the process.
    struct InDrop;
    impl Drop for InDrop {
        fn drop(&mut self) {
            assert!(std::thread::panicking());
            both();
        }
    }
    let r = std::panic::catch_unwind(|| {
        let _in_drop = InDrop;
        panic!("the outer panic");
    });
    assert_eq!(r.unwrap_err().downcast_ref::<&str>(), Some(&"the outer panic"));
}

#[test]
fn a_value_that_panics_in_its_drop_does_not_keep_the_rest_in_the_channel() {
    struct Value(Arc<AtomicUsize>, bool);
    impl Drop for Value {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
            if self.1 {
                panic!("a value that panics");
            }
        }
    }
    let (n, task) = (Arc::new(AtomicUsize::new(0)), Arc::new(NoWake));
    let (tx, mut rx) = channel(4);
    let waker = task.clone().into();
    assert!(rx.poll_recv(&mut std::task::Context::from_waker(&waker)).is_pending());
    drop(waker);
    for i in 0..4 {
        assert!(tx.try_send(Value(n.clone(), i == 0)).is_ok());
    }
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(rx))).is_err());
    assert_eq!(n.load(Ordering::SeqCst), 4, "values stay behind one that panics");
    assert_eq!(Arc::strong_count(&task), 1, "the waker stays behind a value that panics");
    drop(tx);
}

#[test]
fn a_value_sent_between_the_first_look_and_the_wait_is_seen() {
    use std::task::{RawWaker, RawWakerVTable, Waker};
    // A waker that sends when it is cloned: the receiver has found the channel empty then, and has not said that it waits.
    static TABLE: RawWakerVTable = RawWakerVTable::new(
        |p| {
            // SAFETY: `p` is the `Sender` below, which outlives every clone in the test.
            unsafe { &*p.cast::<rt2::Sender<u8>>() }.try_send(7).unwrap();
            RawWaker::new(p, &TABLE)
        },
        |_| {},
        |_| {},
        |_| {},
    );
    let (tx, mut rx) = channel::<u8>(4);
    // SAFETY: the table's functions keep the contract of `RawWaker`: nothing is owned, so there is nothing to free.
    let waker = std::mem::ManuallyDrop::new(unsafe { Waker::from_raw(RawWaker::new(std::ptr::from_ref(&tx).cast(), &TABLE)) });
    assert_eq!(rx.poll_recv(&mut std::task::Context::from_waker(&waker)), Poll::Ready(Some(7)));
}

#[test]
fn a_close_while_the_receiver_begins_to_wait_is_seen() {
    on_each(|| async {
        for _ in 0..if cfg!(miri) { 30 } else { 2_000 } {
            let (tx, mut rx) = channel::<u8>(1);
            let gate = Arc::new(std::sync::Barrier::new(2));
            let g = gate.clone();
            let t = std::thread::spawn(move || {
                g.wait();
                drop(tx);
            });
            gate.wait();
            // Nothing else polls this task again by chance.
            within_limit("close", async move { assert_eq!(rx.recv().await, None) }).await;
            t.join().unwrap();
        }
    });
}

struct NoWake;
impl std::task::Wake for NoWake {
    fn wake(self: Arc<Self>) {}
}

#[test]
fn a_dropped_wait_leaves_nothing_in_the_stop_signal() {
    let stop = Shutdown::new();
    let (one, two) = (Arc::new(NoWake), Arc::new(NoWake));
    let mut w = stop.wait();
    for task in [&one, &two, &two] {
        let waker = task.clone().into();
        assert!(std::pin::Pin::new(&mut w).poll(&mut std::task::Context::from_waker(&waker)).is_pending());
    }
    assert_eq!(Arc::strong_count(&one), 1, "a wait that moved to another task still holds the first one");
    assert!(Arc::strong_count(&two) > 1);
    drop(w);
    assert_eq!(Arc::strong_count(&two), 1, "a wait that is gone still holds its task");
}

/// A waker that gives the stop signal when it is cloned: the signal comes after a wait has seen that it is not there, and
/// before the wait is in the list.
fn waker_that_stops(stop: &Shutdown) -> std::mem::ManuallyDrop<std::task::Waker> {
    use std::task::{RawWaker, RawWakerVTable, Waker};
    static TABLE: RawWakerVTable = RawWakerVTable::new(
        |p| {
            // SAFETY: `p` is the `Shutdown` below, which outlives every clone in the test.
            unsafe { &*p.cast::<Shutdown>() }.trigger();
            RawWaker::new(p, &TABLE)
        },
        |_| {},
        |_| {},
        |_| {},
    );
    // SAFETY: the table's functions keep the contract of `RawWaker`: nothing is owned, so there is nothing to free.
    std::mem::ManuallyDrop::new(unsafe { Waker::from_raw(RawWaker::new(std::ptr::from_ref(stop).cast(), &TABLE)) })
}

#[test]
fn a_stop_signal_between_the_look_and_the_list_is_seen() {
    let stop = Shutdown::new();
    let waker = waker_that_stops(&stop);
    let mut wait = stop.wait();
    let r = std::pin::Pin::new(&mut wait).poll(&mut std::task::Context::from_waker(&waker));
    assert!(stop.is_triggered());
    assert!(r.is_ready(), "the task waits for a signal that was given already");
}

#[test]
fn a_stop_signal_given_while_a_task_begins_to_wait_is_seen() {
    on_each(|| async {
        for _ in 0..if cfg!(miri) { 10 } else { 2_000 } {
            let stop = Shutdown::new();
            let gate = Arc::new(std::sync::Barrier::new(2));
            let (from, g) = (stop.clone(), gate.clone());
            let t = std::thread::spawn(move || {
                g.wait();
                from.trigger();
            });
            gate.wait();
            // No timer in this task polls it again by chance.
            within_limit("stop signal", async move { stop.wait().await }).await;
            t.join().unwrap();
        }
    });
}

#[test]
fn a_receiver_that_moves_to_another_task_is_woken_there() {
    on_each(|| async {
        let (tx, mut rx) = channel(1);
        assert_eq!(timeout(Duration::ZERO, rx.recv()).await, Err(Elapsed));
        let (go, wait) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            wait.recv().unwrap();
            std::thread::sleep(5 * MS);
            tx.try_send(7).unwrap();
        });
        within_limit("receive in another task", async move {
            go.send(()).unwrap();
            assert_eq!(rx.recv().await, Some(7));
        })
        .await;
        t.join().unwrap();
    });
}

#[test]
fn a_send_error_says_what_is_wrong_and_gives_the_value_back() {
    let (tx, rx) = channel(1);
    tx.try_send(1).unwrap();
    let full: Box<dyn std::error::Error> = tx.try_send(2).unwrap_err().into();
    assert_eq!(full.to_string(), "the channel is full");
    drop(rx);
    assert_eq!(tx.try_send(3).unwrap_err().to_string(), "the receiver is gone");
    assert_eq!(std::io::Error::from(Elapsed).kind(), std::io::ErrorKind::TimedOut);
}

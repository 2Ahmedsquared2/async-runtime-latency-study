//! The checks must be able to fail: each fault is made from tokio's timeout, or put into the counts by hand.
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::program::{shape, Counts, Patience, Plan, Program, HUNG, PATIENCE};
use crate::serve::{program, text};

fn plan(wl: &str) -> Plan {
    Plan { shape: shape(wl).unwrap(), warm: Duration::from_millis(50), measure: Duration::from_millis(200), sender_cpu: None, patience: PATIENCE }
}

/// The program on tokio, with the given way to wait for a message no longer than the limit. Also with another plan and another way to read.
macro_rules! on_tokio {
    (|$i:ident, $d:ident, $f:ident| $wait:expr) => {
        on_tokio!(plan("timers-100-usual"), |s, b| s.read_exact(&mut b).await.map(|_| ()).map_err(text), |$i, $d, $f| $wait)
    };
    ($plan:expr, |$s:ident, $b:ident| $read:expr, |$i:ident, $d:ident, $f:ident| $wait:expr) => {{
        #[allow(unused_imports)]
        use tokio::io::AsyncReadExt;
        async_runtime_latency::placement::remember_start_cpus();
        let p = Program::new($plan);
        let all = p.all.clone();
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async move {
            program!(
                p,
                |t| tokio::spawn(t),
                tokio::net::TcpStream::connect,
                |$s, $b| ($read, $b),
                |$i, $d, $f| $wait
            )
        });
        let o = all.outcome();
        (o.failures().join("; "), o.counts)
    }};
}

#[test]
fn a_timeout_that_does_its_work_passes() {
    let (why, c) = on_tokio!(|_i, d, f| tokio::time::timeout(d, f).await.ok());
    assert_eq!(why, "", "{c:?}");
    assert_eq!((c.timers, c.live_start, c.live_end, c.fired), (100, 100, 100, 100), "{c:?}");
    assert!(c.sent > 8192 && c.sent == c.handled, "{c:?}");
}

/// The old timer of connection 3 is kept: it is polled once, and never dropped.
#[test]
fn a_cancelled_timeout_that_stays_is_found() {
    static KEPT: Mutex<Vec<std::pin::Pin<Box<tokio::time::Sleep>>>> = Mutex::new(Vec::new());
    let (why, c) = on_tokio!(|i, d, f| {
        let mut s = Box::pin(tokio::time::sleep(d));
        let got = futures_lite::future::or(async { Some(f.await) }, async { s.as_mut().await; None }).await;
        if i == 3 {
            KEPT.lock().unwrap().push(s);
        }
        got
    });
    assert!(why.contains("woken for nothing") && c.empty_polls > 0, "{why:?} {c:?}");
}

#[test]
fn a_timeout_that_never_fires_is_found() {
    let (why, c) = on_tokio!(|i, d, f| if i == 3 { Some(f.await) } else { tokio::time::timeout(d, f).await.ok() });
    assert!(why.contains("99 of 100 timeouts fired") && c.fired == 99, "{why:?} {c:?}");
}

#[test]
fn a_timeout_that_fires_early_is_found() {
    let (why, c) = on_tokio!(|i, d, f| {
        let d = if i == 3 { d - Duration::from_millis(5) } else { d };
        tokio::time::timeout(d, f).await.ok()
    });
    assert!(why.contains("1 timeouts fired early") && c.early == 1, "{why:?} {c:?}");
    assert!((1..=5_000_000).contains(&c.early_by_max_ns), "{c:?}");
}

#[test]
fn a_timeout_that_fires_while_messages_run_is_found() {
    let (why, c) = on_tokio!(|i, d, f| {
        let d = if i == 3 { Duration::from_millis(5) } else { d };
        tokio::time::timeout(d, f).await.ok()
    });
    assert!(why.contains("while messages ran") && c.while_running > 0, "{why:?} {c:?}");
}

const SHORT: Patience = Patience { stop: Duration::from_millis(500), end: Duration::from_millis(500) };

/// Connection 3 never takes its message, so the flood waits for it forever.
#[test]
fn a_flood_that_hangs_is_stopped_and_says_so() {
    let start = Instant::now();
    let (why, c) = on_tokio!(
        Plan { patience: Patience { end: Duration::from_secs(60), ..SHORT }, ..plan("timers-100-usual") },
        |s, b| s.read_exact(&mut b).await.map(|_| ()).map_err(text),
        |i, d, f| if i == 3 { std::future::pending().await } else { tokio::time::timeout(d, f).await.ok() }
    );
    assert!(why.contains("the messages did not end") && !c.finished && c.handled < c.sent, "{why:?} {c:?}");
    assert!(start.elapsed() < Duration::from_secs(20), "it took {:?}", start.elapsed());
}

/// The first read never ends. That process cannot go on, so it is another one: this test again, with a variable set. It must also end when
/// nobody reads what it says: a write to a closed stderr fails.
#[test]
fn a_paced_part_that_hangs_ends_the_process() {
    const CHILD: &str = "MANY_TIMERS_TEST_HANGS";
    if std::env::var_os(CHILD).is_some() {
        let _ = on_tokio!(
            Plan { patience: SHORT, ..plan("timers-100-usual") },
            |s, b| {
                std::future::pending::<()>().await;
                s.read_exact(&mut b).await.map(|_| ()).map_err(text)
            },
            |_i, d, f| tokio::time::timeout(d, f).await.ok()
        );
        return;
    }
    for closed in [false, true] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["tests::a_paced_part_that_hangs_ends_the_process", "--exact", "--nocapture"])
            .envs([(CHILD, "1")])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if closed {
            drop(child.stderr.take());
        }
        let until = Instant::now() + Duration::from_secs(20);
        while child.try_wait().unwrap().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let o = child.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.code() == Some(HUNG) && (closed || err.contains("the run hangs")), "stderr closed: {closed}, {:?}: {err}", o.status);
    }
}

/// CPU 1023 fits in the set of CPUs, and no machine that runs this has it.
#[test]
fn a_sender_that_fails_is_the_reason() {
    let (why, _) = on_tokio!(
        Plan { sender_cpu: Some(1023), ..plan("timers-100-usual") },
        |s, b| s.read_exact(&mut b).await.map(|_| ()).map_err(text),
        |_i, d, f| tokio::time::timeout(d, f).await.ok()
    );
    assert!(why.contains("the sender: could not run on CPU 1023"), "{why:?}");
}

/// In a run as many connections wait without a timeout as with one, so a count of the wrong ones would look right. Here the numbers differ.
#[test]
fn the_live_count_is_of_the_connections_with_a_timeout() {
    let Program { all, mut conns, driver } = Program::new(plan("timers-100-usual"));
    let live = || {
        driver.live(|c, n| c.live_end = n);
        all.outcome().counts.live_end
    };
    for (timed, n) in [(true, 60), (false, 25)] {
        conns.iter_mut().filter(|c| c.timed == timed).take(n).for_each(|c| {
            c.arm();
        });
    }
    assert_eq!(live(), 60);
    for (timed, n) in [(true, 7), (false, 3)] {
        conns.iter_mut().filter(|c| c.timed == timed).take(n).for_each(|c| {
            c.took(None);
        });
    }
    assert_eq!(live(), 53);
}

/// Each count alone, one off.
#[test]
fn every_count_can_fail_the_run() {
    let good = Counts { timers: 100, live_start: 100, live_end: 100, fired: 100, sent: 9000, handled: 9000, finished: true, ..Counts::default() };
    assert_eq!(good.failures(), Vec::<String>::new());
    type Change = fn(&mut Counts);
    let one_off: [(&str, Change); 11] = [
        ("did not end", |c| c.finished = false),
        ("99 of 100 timeouts fired", |c| c.fired = 99),
        ("101 of 100 timeouts fired", |c| c.fired = 101),
        ("live at the start", |c| c.live_start = 99),
        ("live at the end", |c| c.live_end = 101),
        ("fired early", |c| c.early = 1),
        ("too late", |c| c.late_by_max_ns = 2_000_000_001),
        ("while messages ran", |c| c.while_running = 1),
        ("woken for nothing", |c| c.empty_polls = 1),
        ("wrong", |c| c.wrong = 1),
        ("8999 of 9000 messages", |c| c.handled = 8999),
    ];
    for (says, change) in one_off {
        let mut c = good.clone();
        change(&mut c);
        let f = c.failures();
        assert!(f.len() == 1 && f[0].contains(says), "{says}: {f:?}");
    }
    let mut c = good;
    c.late_by_max_ns = 2_000_000_000;
    assert_eq!(c.failures(), Vec::<String>::new());
}

#[test]
fn names_of_workloads() {
    for (wl, timers, mixed) in [("timers-100-usual", 100, false), ("timers-1000-mixed", 1000, true), ("timers-10000-usual", 10_000, false)] {
        assert_eq!(shape(wl).map(|s| (s.timers, s.mixed)), Some((timers, mixed)), "{wl}");
    }
    for wl in ["timers-100", "timers-0100-usual", "timers-10-usual", "timers-100-Usual", "100-usual", "timers-100-usual-"] {
        assert!(shape(wl).is_none(), "{wl}");
    }
}

/// Usual order: each deadline is later than all before it. Mixed: between once and twice the limit, and often before an earlier one.
#[test]
fn the_order_of_the_deadlines() {
    // 50 ms, 200 ms and one second more
    let least = Duration::from_millis(1250);
    for (wl, mixed) in [("timers-100-usual", false), ("timers-100-mixed", true)] {
        let mut p = Program::new(plan(wl));
        let (mut limits, mut deadlines) = (Vec::new(), Vec::new());
        for _ in 0..50 {
            for c in p.conns.iter_mut().filter(|c| c.timed) {
                limits.push(c.arm());
                deadlines.push(c.deadline());
            }
        }
        assert_eq!(limits.len(), 5000);
        let sooner = deadlines.windows(2).filter(|w| w[1] < w[0]).count();
        if mixed {
            assert!(limits.iter().all(|&l| l >= least && l < 2 * least));
            assert!(limits.iter().min().unwrap() < &least.mul_f64(1.05) && limits.iter().max().unwrap() > &least.mul_f64(1.95), "the whole range is used");
            assert!((2000..3000).contains(&sooner), "{sooner} of 4999 deadlines come before the last one");
        } else {
            assert!(limits.iter().all(|&l| l == least));
            assert_eq!(sooner, 0);
        }
    }
}

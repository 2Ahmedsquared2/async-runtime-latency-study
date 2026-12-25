//! Host lookup on other threads. Nothing here needs the internet: most tests bring a lookup of their own.
#![cfg(feature = "rt2-dns")]

use async_runtime_latency::rt2::{self, sleep, timeout, Config, Idle, Resolver, Runtime};
use std::cell::Cell;
use std::future::Future;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::pin::pin;
use std::process::Stdio;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);
/// Never passes in a test that is right.
const LONG: Duration = Duration::from_secs(if cfg!(miri) { 36_000 } else { 20 });

fn with_timeout<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(2 * LONG).expect("rt2 test timed out")
}

/// Run `f` once per idle policy, each on a fresh runtime with a time limit.
fn on_each<Fut: Future<Output = ()> + 'static>(f: fn() -> Fut) {
    // Miri has no timerfd, so nothing can park there.
    let all = [Idle::NeverPark, Idle::Park, Idle::Prewake];
    for idle in all.into_iter().take(if cfg!(miri) { 1 } else { 3 }) {
        with_timeout(move || Runtime::with_config(Config { idle, ..Config::default() }).block_on(f()));
    }
}

fn addr(s: &str) -> SocketAddr {
    s.parse().unwrap()
}

/// Until `done`, which other threads bring about.
fn wait_for(what: &str, done: impl Fn() -> bool) {
    let t = Instant::now();
    while !done() {
        assert!(t.elapsed() < LONG, "{what}");
        std::thread::sleep(MS);
    }
}

/// A resolver whose lookups hang until `Hung::release`, as with a name server that never answers.
struct Hung {
    begun: Arc<AtomicUsize>,
    /// Lookups wait for this lock.
    gate: Arc<Mutex<()>>,
}

impl Hung {
    /// Runs `f` with the resolver while every lookup hangs.
    fn run<T>(f: impl FnOnce(&Resolver, &Hung) -> T) -> (T, Resolver) {
        let hung = Hung { begun: Arc::default(), gate: Arc::default() };
        let (begun, gate) = (hung.begun.clone(), hung.gate.clone());
        let r = Resolver::with(&[], move |_, port| {
            begun.fetch_add(1, SeqCst);
            drop(gate.lock());
            Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
        })
        .unwrap();
        let held = hung.gate.lock().unwrap();
        let out = f(&r, &hung);
        drop(held);
        (out, r)
    }
}

#[test]
fn the_loop_runs_on_while_a_name_is_looked_up() {
    on_each(|| async {
        let (go, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let r = Resolver::with(&[], move |host, port| {
            wait.lock().unwrap().recv_timeout(LONG).expect("the loop stood still during the lookup");
            assert_eq!(host, "feed.example");
            Ok(vec![SocketAddr::from(([192, 0, 2, 1], port)), SocketAddr::from(([192, 0, 2, 2], port))])
        })
        .unwrap();
        let task = rt2::spawn(async move { r.resolve("feed.example", 443).await.unwrap() });
        for _ in 0..3 {
            sleep(MS).await;
        }
        go.send(()).unwrap();
        // In the order of the lookup.
        assert_eq!(task.await, [addr("192.0.2.1:443"), addr("192.0.2.2:443")]);
    });
}

#[test]
#[cfg_attr(miri, ignore = "Miri does not know every system's lookup")]
fn the_systems_lookup_finds_localhost() {
    on_each(|| async {
        let r = Resolver::new(&[]).unwrap();
        let v = r.resolve("localhost", 4321).await.unwrap();
        assert!(!v.is_empty() && v.iter().all(|a| a.ip().is_loopback() && a.port() == 4321), "{v:?}");
        // A name that the system refuses without asking anybody.
        assert!(r.resolve("a\0b", 1).await.is_err());
    });
}

#[test]
fn an_address_is_not_looked_up_and_an_empty_answer_is_an_error() {
    on_each(|| async {
        let r = Resolver::with(&[], |host, _| match host {
            "empty" => Ok(vec![]),
            "refused" => Err(ErrorKind::PermissionDenied.into()),
            _ => panic!("looked up {host}"),
        })
        .unwrap();
        assert_eq!(r.resolve("127.0.0.1", 5).await.unwrap(), [addr("127.0.0.1:5")]);
        assert_eq!(r.resolve("::1", 5).await.unwrap(), [addr("[::1]:5")]);
        assert_eq!(r.resolve("empty", 5).await.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(r.resolve("refused", 5).await.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(r.connect("empty", 5, LONG, LONG).await.err().unwrap().kind(), ErrorKind::NotFound);
    });
}

/// More panics than there may be lookups: each has to give its place back.
#[test]
fn a_lookup_that_panics_is_an_error_and_gives_its_place_back() {
    with_timeout(|| {
        Runtime::new().block_on(async {
            let r = Resolver::with(&[], |host, port| if host == "good" { Ok(vec![SocketAddr::from(([1, 2, 3, 4], port))]) } else { panic!("planned") }).unwrap();
            for _ in 0..Resolver::MAX_LOOKUPS + 1 {
                assert_eq!(r.resolve("bad", 1).await.unwrap_err().kind(), ErrorKind::Other);
            }
            assert_eq!(r.resolve("good", 1).await.unwrap(), [addr("1.2.3.4:1")]);
        });
    });
}

#[test]
fn one_lookup_too_many_is_refused_at_once_and_abandoned_ones_count() {
    with_timeout(|| {
        let (_, r) = Hung::run(|r, hung| {
            Runtime::new().block_on(async {
                for _ in 0..Resolver::MAX_LOOKUPS {
                    // Asked once, which starts the lookup, and then given up.
                    let mut asked = Box::pin(r.resolve("slow", 1));
                    assert!(std::future::poll_fn(|cx| Poll::Ready(asked.as_mut().poll(cx))).await.is_pending());
                }
                let mut more = pin!(r.resolve("slow", 1));
                match std::future::poll_fn(|cx| Poll::Ready(more.as_mut().poll(cx))).await {
                    Poll::Ready(Err(e)) => assert_eq!(e.kind(), ErrorKind::ResourceBusy),
                    other => panic!("not refused at once: {other:?}"),
                }
                // An address needs no lookup, so there is no limit for it.
                assert!(r.resolve("127.0.0.1", 1).await.is_ok());
            });
            wait_for("not every lookup began", || hung.begun.load(SeqCst) == Resolver::MAX_LOOKUPS);
        });
        // The system has answered: there is room again, for as many as before.
        Runtime::new().block_on(async {
            let t = Instant::now();
            let mut good = 0;
            while good < 2 * Resolver::MAX_LOOKUPS {
                match r.resolve("slow", 7).await {
                    Ok(v) => {
                        assert_eq!(v, [addr("127.0.0.1:7")]);
                        good += 1;
                    }
                    Err(e) => {
                        assert!(e.kind() == ErrorKind::ResourceBusy && t.elapsed() < LONG, "{e}");
                        sleep(MS).await;
                    }
                }
            }
        });
    });
}

/// The modes of `rt2_net.rs`: every way a runtime reaches its sockets, each on a fresh runtime with a time limit.
fn in_every_socket_mode<Fut: Future<Output = ()> + 'static>(f: impl Fn() -> Fut + Copy + Send + 'static) {
    let spin = Config { idle: Idle::NeverPark, ..Config::default() };
    let park = Config { idle: Idle::Park, ..Config::default() };
    for (name, cfg) in [
        ("spin, direct", Config { direct_sockets: 1024, ..spin.clone() }),
        ("spin, epoll", Config { direct_sockets: 0, ..spin.clone() }),
        ("spin, changes to epoll on the way", Config { direct_sockets: 2, ..spin }),
        ("park", park.clone()),
        ("spin, not reading ahead", Config { read_ahead: false, ..Config::default() }),
        ("park, not reading ahead", Config { read_ahead: false, ..park }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ] {
        println!("mode: {name}");
        with_timeout(move || Runtime::with_config(cfg).block_on(f()));
    }
}

/// A resolver with as many lookups under way as there may be. They end when the sender is dropped.
fn at_the_limit() -> (Resolver, mpsc::Sender<()>) {
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let r = Resolver::with(&[], move |_, port| {
        let _ = wait.lock().unwrap().recv();
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
    })
    .unwrap();
    for _ in 0..Resolver::MAX_LOOKUPS {
        // Asked once, which starts the lookup, and then given up.
        assert!(pin!(r.resolve("slow", 1)).poll(&mut Context::from_waker(Waker::noop())).is_pending());
    }
    (r, release)
}

/// Asks again and again until there is room, and counts the refusals.
async fn retry_resolve(r: &Resolver, refused: &Cell<u64>) -> Vec<SocketAddr> {
    loop {
        match r.resolve("slow", 7).await {
            Ok(found) => return found,
            Err(e) => assert_eq!(e.kind(), ErrorKind::ResourceBusy),
        }
        refused.set(refused.get() + 1);
    }
}

/// `tasks` tasks that retry at once, beside one that waits for a connection and a main future that sleeps.
fn tasks_that_retry_resolve(tasks: usize) {
    in_every_socket_mode(move || async move {
        let (r, release) = at_the_limit();
        let mut retry = Vec::new();
        for _ in 0..tasks {
            let (r, refused) = (r.clone(), Rc::new(Cell::new(0)));
            let n = refused.clone();
            retry.push((refused, rt2::spawn(async move { retry_resolve(&r, &n).await })));
        }
        let listener = rt2::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let to = listener.local_addr().unwrap();
        let waits = rt2::spawn(async move { listener.accept().await.map(drop) });
        sleep(20 * MS).await;
        let before: Vec<u64> = retry.iter().map(|(refused, _)| refused.get()).collect();
        let _client = TcpStream::connect(to).unwrap();
        timeout(LONG / 10, waits).await.expect("the client is not served").unwrap();
        sleep(5 * MS).await;
        for ((refused, _), before) in retry.iter().zip(before) {
            assert!(refused.get() > before, "a task that retries had no other turn after {before} refusals");
        }
        drop(release);
        for (_, task) in retry {
            assert_eq!(timeout(LONG / 2, task).await.expect("no lookup, though there is room again"), [addr("127.0.0.1:7")]);
        }
    });
}

#[test]
#[cfg_attr(miri, ignore = "opens sockets")]
fn a_task_that_retries_a_refused_lookup_at_once_does_not_stop_the_runtime() {
    tasks_that_retry_resolve(1);
}

#[test]
#[cfg_attr(miri, ignore = "opens sockets")]
fn two_tasks_that_retry_a_refused_lookup_at_once_do_not_stop_the_runtime() {
    tasks_that_retry_resolve(2);
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no timerfd for the modes that park")]
fn a_timeout_ends_a_loop_that_retries_a_refused_lookup_at_once() {
    in_every_socket_mode(|| async {
        let (r, _release) = at_the_limit();
        let t = Instant::now();
        assert!(timeout(20 * MS, retry_resolve(&r, &Cell::new(0))).await.is_err());
        assert!(t.elapsed() < LONG / 10, "ended after {:?}", t.elapsed());
    });
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no timerfd for the modes that park")]
fn one_poll_completes_128_refused_lookups() {
    in_every_socket_mode(|| async {
        let (r, _release) = at_the_limit();
        // The poll after this one starts with a whole share.
        rt2::yield_now().await;
        let refused = std::future::poll_fn(|cx| {
            let mut n = 0;
            while let Poll::Ready(found) = pin!(r.resolve("slow", 7)).poll(cx) {
                assert_eq!(found.unwrap_err().kind(), ErrorKind::ResourceBusy);
                n += 1;
                assert!(n < 1_000, "no lookup waits");
            }
            Poll::Ready(n)
        });
        assert_eq!(refused.await, 128);
    });
}

/// Nothing gives a new share of calls there, so the error must not wait for one.
#[test]
fn outside_a_runtime_a_refused_lookup_says_so_every_time() {
    let (r, _release) = at_the_limit();
    for n in 0..300 {
        let first = pin!(r.resolve("slow", 1)).poll(&mut Context::from_waker(Waker::noop()));
        assert!(matches!(&first, Poll::Ready(Err(e)) if e.kind() == ErrorKind::ResourceBusy), "call {n}: {first:?}");
    }
}

struct Count;
impl Wake for Count {
    fn wake(self: Arc<Self>) {}
}

/// The thread of a lookup cannot be stopped, so it must hold nothing of the caller, neither its waker nor its runtime.
#[test]
fn a_lookup_that_never_answers_holds_neither_its_caller_nor_the_runtime() {
    with_timeout(|| {
        Hung::run(|r, hung| {
            let count = Arc::new(Count);
            let waker = Waker::from(count.clone());
            let mut asked = Box::pin(r.resolve("slow", 1));
            assert!(asked.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
            drop(waker);
            assert!(Arc::strong_count(&count) > 1, "the test sees no waker at all");
            wait_for("the lookup did not begin", || hung.begun.load(SeqCst) == 1);
            drop(asked);
            assert_eq!(Arc::strong_count(&count), 1, "the lookup still holds the waker");

            // A time limit ends the wait, and the runtime ends with a lookup under way in a task that is left behind.
            let rt = Runtime::new();
            rt.block_on(async {
                assert!(timeout(5 * MS, r.resolve("slow", 1)).await.is_err());
                let left = r.clone();
                drop(rt2::spawn(async move { left.resolve("slow", 1).await.map(drop) }));
                while hung.begun.load(SeqCst) < 3 {
                    sleep(MS).await;
                }
                assert_eq!(r.connect("slow", 1, LONG, 5 * MS).await.err().unwrap().kind(), ErrorKind::TimedOut);
            });
            drop(rt);
            wait_for("the last lookup did not begin", || hung.begun.load(SeqCst) == 4);
        });
    });
}

/// Give up at the worst moment: answers come while callers go away. For AddressSanitizer and Miri.
#[test]
fn answers_may_come_while_their_callers_go_away() {
    with_timeout(|| {
        Runtime::new().block_on(async {
            let r = Resolver::with(&[], |_, port| Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])).unwrap();
            let (mut answered, mut gave_up, mut i) = (0, 0, 0);
            let (rounds, step) = if cfg!(miri) { (20, 10 * MS) } else { (500, Duration::from_micros(1)) };
            let t = Instant::now();
            // On until both have happened. On a slow machine that takes longer waits, so they grow.
            // Not under Miri: a lookup takes 40 ms and more there, not 30 us, and each one makes the next a little slower.
            // Measured with waits that start at 1 us: no answer in time in 8 minutes. A CI job did not end in 50; it
            // printed no counts, so that this was the reason is a conclusion. There it is now a fixed number of rounds,
            // with waits from 0 to 190 ms. Nothing checks how many answers came in time: on a slower machine, maybe none.
            while i < rounds || !cfg!(miri) && (answered == 0 || gave_up == 0) {
                assert!(t.elapsed() < LONG, "{answered} answers in time, {gave_up} too late");
                let wait = step * (i % 100 * (1 + i / rounds));
                i += 1;
                match timeout(wait, r.resolve("fast", 9)).await {
                    Ok(Ok(v)) => {
                        assert_eq!(v, [addr("127.0.0.1:9")]);
                        answered += 1;
                    }
                    Ok(Err(e)) => assert_eq!(e.kind(), ErrorKind::ResourceBusy),
                    Err(_) => gave_up += 1,
                }
            }
        });
    });
}

#[test]
fn the_thread_that_starts_lookups_ends_with_the_last_clone() {
    with_timeout(|| {
        let held = Arc::new(());
        let inside = held.clone();
        let r = Resolver::with(&[], move |_, port| {
            let _ = &inside;
            Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
        })
        .unwrap();
        let last = r.clone();
        drop(r);
        assert_eq!(Runtime::new().block_on(last.resolve("a", 3)).unwrap(), [addr("127.0.0.1:3")]);
        assert!(Arc::strong_count(&held) > 1, "the test sees no thread at all");
        drop(last);
        wait_for("the thread that starts lookups goes on", || Arc::strong_count(&held) == 1);
    });
}

/// Runs this test alone in a process of its own, with `RT2_DNS_CHILD` set, and gives what it printed.
fn in_a_process(test: &str, stack: Option<&str>) -> String {
    let mut c = std::process::Command::new(std::env::current_exe().unwrap());
    // If the harness cannot start a thread for the test, it runs it on the main thread.
    c.args(["--exact", test, "--nocapture", "--test-threads", "1"]).env("RT2_DNS_CHILD", "1");
    if let Some(bytes) = stack {
        c.env("RUST_MIN_STACK", bytes);
    }
    let t = Instant::now();
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    while child.try_wait().unwrap().is_none() {
        if t.elapsed() >= LONG {
            child.kill().unwrap();
            panic!("the process did not end: {:?}", child.wait_with_output());
        }
        std::thread::sleep(MS);
    }
    let out = child.wait_with_output().unwrap();
    let seen = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{seen}{}", String::from_utf8_lossy(&out.stderr));
    seen
}

fn is_child() -> bool {
    std::env::var_os("RT2_DNS_CHILD").is_some()
}

#[test]
#[cfg_attr(miri, ignore = "starts processes")]
fn a_process_ends_while_a_lookup_hangs() {
    if !is_child() {
        assert!(in_a_process("a_process_ends_while_a_lookup_hangs", None).contains("main is done"));
        return;
    }
    let (tx, begun) = mpsc::channel();
    let r = Resolver::with(&[], move |_, _| {
        tx.send(()).unwrap();
        loop {
            std::thread::park();
        }
    })
    .unwrap();
    Runtime::new().block_on(async { assert!(timeout(MS, r.resolve("slow", 1)).await.is_err()) });
    begun.recv_timeout(LONG).unwrap();
    println!("main is done");
}

/// The lookup threads get the default stack, which is far too large here. The thread that starts them asks for less.
#[test]
#[cfg_attr(miri, ignore = "starts processes")]
fn a_thread_that_cannot_start_is_an_error_and_gives_its_place_back() {
    if !is_child() {
        let seen = in_a_process("a_thread_that_cannot_start_is_an_error_and_gives_its_place_back", Some("1000000000000000"));
        assert!(seen.contains("no thread, no panic"), "{seen}");
        return;
    }
    let r = Resolver::with(&[], |_, _| panic!("a lookup ran")).unwrap();
    Runtime::new().block_on(async {
        for _ in 0..Resolver::MAX_LOOKUPS + 1 {
            let e = timeout(LONG, r.resolve("a", 1)).await.expect("no answer").unwrap_err();
            assert!(e.raw_os_error().is_some(), "not the system's error: {e:?}");
        }
    });
    println!("no thread, no panic");
}

#[cfg(target_os = "linux")]
fn cores_of_this_thread() -> Vec<usize> {
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap();
    let list = status.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:")).unwrap();
    // Such as "0-3,8".
    let range = |r: &str| {
        let (first, last) = r.split_once('-').unwrap_or((r, r));
        first.parse::<usize>().unwrap()..=last.parse().unwrap()
    };
    list.trim().split(',').flat_map(range).collect()
}

/// Every lookup tells where it may run.
#[cfg(target_os = "linux")]
fn watched(avoid: &[usize]) -> std::io::Result<(Resolver, mpsc::Receiver<Vec<usize>>)> {
    let (tx, rx) = mpsc::channel();
    let r = Resolver::with(avoid, move |_, port| {
        tx.send(cores_of_this_thread()).unwrap();
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
    })?;
    Ok((r, rx))
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(miri, ignore = "reads /proc")]
fn no_lookup_runs_on_the_pinned_core() {
    with_timeout(|| {
        let all = cores_of_this_thread();
        assert!(all.len() > 1, "this test needs two cores");
        let core = all[all.len() - 1];
        let config = Config { pin_core: Some(core), ..Config::default() };
        // One more that no machine has: it is not an error to avoid it.
        let (r, seen) = watched(&[core, usize::MAX]).unwrap();
        let rt = Runtime::with_config(config.clone());
        assert_eq!(cores_of_this_thread(), [core]);
        rt.block_on(async {
            for _ in 0..3 {
                r.resolve("a", 1).await.unwrap();
            }
        });
        let others: Vec<_> = all.iter().copied().filter(|c| *c != core).collect();
        assert_eq!(seen.try_iter().collect::<Vec<_>>(), [others.clone(), others.clone(), others]);

        // Too late: this thread is pinned by now, and so would be the lookups.
        let e = Resolver::new(config.pin_core.as_slice()).err().expect("made on the pinned core");
        assert!(e.kind() == ErrorKind::InvalidInput && e.to_string().contains("before the runtime is pinned"), "{e}");
        // Nobody said which core to avoid, so it works, there.
        let (r, seen) = watched(&[]).unwrap();
        assert!(rt.block_on(r.resolve("a", 1)).is_ok());
        assert_eq!(seen.recv().unwrap(), [core]);
    });
}

/// An address that refuses: the client's end of a connection. While both ends live, no listener gets the port.
fn refusing() -> (SocketAddr, [TcpStream; 2]) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let s = TcpStream::connect(l.local_addr().unwrap()).unwrap();
    (s.local_addr().unwrap(), [s, l.accept().unwrap().0])
}

/// An address that never answers: the queue of its listener is full, so the kernel drops what comes.
#[cfg(target_os = "linux")]
fn silent() -> (SocketAddr, TcpListener, Vec<TcpStream>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    // SAFETY: a plain call on a socket that is open.
    assert_eq!(unsafe { libc::listen(std::os::fd::AsRawFd::as_raw_fd(&l), 0) }, 0);
    let addr = l.local_addr().unwrap();
    let mut held = Vec::new();
    while let Ok(s) = TcpStream::connect_timeout(&addr, 200 * MS) {
        held.push(s);
        assert!(held.len() < 100, "the queue is never full");
    }
    (addr, l, held)
}

/// A resolver that gives these addresses for every name.
fn fixed(addrs: Vec<SocketAddr>) -> Resolver {
    Resolver::with(&[], move |_, _| Ok(addrs.clone())).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(miri, ignore = "opens sockets")]
fn connect_goes_on_to_the_next_address_after_a_refusal_and_after_the_time_limit() {
    on_each(|| async {
        let ((refuses, _r), (is_silent, _l, _h)) = (refusing(), silent());
        let works = TcpListener::bind("127.0.0.1:0").unwrap();
        let good = works.local_addr().unwrap();
        let t = Instant::now();
        let s = fixed(vec![refuses, is_silent, good]).connect("a", 1, 100 * MS, LONG).await.unwrap();
        assert_eq!(s.peer_addr().unwrap(), good);
        assert!(t.elapsed() >= 100 * MS && t.elapsed() < LONG / 2, "{:?}", t.elapsed());
        // The first that works is taken, and the others are left alone.
        let s = fixed(vec![good, is_silent]).connect("a", 1, LONG, LONG).await.unwrap();
        assert_eq!(s.peer_addr().unwrap(), good);
    });
}

#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(miri, ignore = "opens sockets")]
fn connect_reports_the_last_failure_and_keeps_to_the_overall_limit() {
    on_each(|| async {
        let ((refuses, _r), (is_silent, _l, _h)) = (refusing(), silent());
        let kind = |r: std::io::Result<rt2::TcpStream>| r.err().expect("nobody listens").kind();
        assert_eq!(kind(fixed(vec![is_silent, refuses]).connect("a", 1, 50 * MS, LONG).await), ErrorKind::ConnectionRefused);
        assert_eq!(kind(fixed(vec![refuses, is_silent]).connect("a", 1, 50 * MS, LONG).await), ErrorKind::TimedOut);
        // The kernel no longer tries the silent one (state 02, SYN sent): the socket of a failed try is closed.
        let trying = format!(":{:04X} 02 ", is_silent.port());
        assert!(!std::fs::read_to_string("/proc/net/tcp").unwrap().contains(&trying));
        // Each address alone would be within its limit.
        let t = Instant::now();
        assert_eq!(kind(fixed(vec![is_silent; 50]).connect("a", 1, 100 * MS, 250 * MS).await), ErrorKind::TimedOut);
        assert!(t.elapsed() >= 250 * MS && t.elapsed() < 2500 * MS, "{:?}", t.elapsed());
    });
}

/// TCP cannot connect to a multicast address, so the kernel refuses each one at once, without a wait.
#[cfg(target_os = "linux")]
#[test]
#[cfg_attr(miri, ignore = "opens sockets")]
fn a_long_list_of_addresses_that_fail_at_once_holds_up_neither_other_tasks_nor_the_overall_limit() {
    const MANY: usize = 70_000;
    on_each(|| async {
        let r = fixed(vec![addr("224.0.0.1:1"); MANY]);
        let e = r.connect("a", 1, LONG, 5 * MS).await.err().unwrap();
        assert_eq!(e.kind(), ErrorKind::TimedOut, "{e}");
        let turns = Rc::new(Cell::new(0));
        let mine = turns.clone();
        let other = rt2::spawn(async move {
            loop {
                mine.set(mine.get() + 1);
                rt2::yield_now().await;
            }
        });
        // Where a process may have fewer files open than this, it also shows that each socket is closed before the next try.
        let e = r.connect("a", 1, LONG, LONG).await.err().unwrap();
        assert_eq!(e.kind(), ErrorKind::NetworkUnreachable, "{e}");
        assert!(turns.get() >= MANY / 2, "the other task ran {} times", turns.get());
        drop(other);
    });
}

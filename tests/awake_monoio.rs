//! `awake` = `"op"` and `"op-null"` on monoio, against the two things they must not be: the sleeping monoio, and a task that only
//! wakes itself. The two differ in the file that is polled, a socket or `/dev/null`, and are asked the same questions.
//! Awake means three things here. (a) The thread uses a core while nothing happens. (b) It does not block in the kernel.
//! (c) A socket, a timer and a wake from another thread each reach their task within a few turns of the loop.
//! The sleeping monoio fails (a) and (b). The self-waking task fails (c): monoio puts a task that wakes itself while it runs at the
//! front of its queue, so no other task runs. It also never parks then, and only a park fires timers and takes wakes from other threads.
//! The turns are those that the task reports itself. What it does between two of them is held by the count of its `io_uring_enter`.
#![cfg(target_os = "linux")]
use async_runtime_latency::awake;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SAMPLES: u64 = 200;
/// The turn that sees the event, the trip that takes it, and one to spare.
const FEW: u64 = 3;
/// The self-waking task stops after this many turns with an event that is ready and not taken, or the event would never come.
const GIVE_UP: u64 = 1000;

type Due = Box<dyn FnMut() -> bool>;
#[derive(Clone, Default)]
struct Turns(Rc<Inner>);
#[derive(Default)]
struct Inner { now: Cell<u64>, due: RefCell<Option<Due>>, ready: Cell<Option<u64>>, late: RefCell<Vec<u64>>, over: Cell<bool> }
impl Turns {
    fn turn(&self) {
        self.0.now.set(self.0.now.get() + 1);
        let mut due = self.0.due.borrow_mut();
        if due.as_mut().is_some_and(|d| d()) { *due = None; self.0.ready.set(Some(self.0.now.get())); }
    }
    /// `due` is asked on every turn and says when the event is ready. It may also be what makes it ready.
    fn expect(&self, due: impl FnMut() -> bool + 'static) { *self.0.due.borrow_mut() = Some(Box::new(due)); }
    /// Turns that passed since the event of this sample was ready.
    fn waiting(&self) -> u64 { self.0.ready.get().map_or(0, |r| self.0.now.get() - r) }
    fn taken(&self) {
        self.0.due.borrow_mut().take();
        let late = self.waiting();
        self.0.ready.set(None);
        self.0.late.borrow_mut().push(late);
    }
    /// Nine in ten: a machine that stops a thread between two steps can spoil single samples.
    fn p90(&self, what: &str) -> u64 {
        let mut l = self.0.late.take();
        l.sort_unstable();
        assert_eq!(l.len() as u64, SAMPLES, "{what}");
        println!("{what}: turns until taken: median {}, p90 {}, max {}", l[l.len() / 2], l[l.len() * 9 / 10], l[l.len() - 1]);
        l[l.len() * 9 / 10]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way { Asleep, Spinner, Op, OpNull }
const AWAKE: [Way; 2] = [Way::Op, Way::OpNull];

type Rt = monoio::Runtime<monoio::time::TimeDriver<monoio::IoUringDriver>>;
fn runtime() -> Rt { monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().enable_timer().build().unwrap() }

fn on_monoio<T>(way: Way, turns: &Turns, body: impl Future<Output = T>) -> T {
    let (mut rt, t) = (runtime(), turns.clone());
    match way {
        Way::Asleep => rt.block_on(body),
        Way::Op => awake::monoio_op(&mut rt, body, move || t.turn()),
        Way::OpNull => awake::monoio_op_null(&mut rt, body, move || t.turn()),
        Way::Spinner => rt.block_on(async move {
            let u = t.clone();
            let spinner = monoio::spawn(async move {
                while !u.0.over.get() {
                    u.turn();
                    if u.waiting() < GIVE_UP { async_runtime_latency::w2::yield_once().await; }
                    else { monoio::time::sleep(Duration::from_millis(1)).await; }
                }
            });
            let v = body.await;
            t.0.over.set(true);
            spinner.await;
            v
        }),
    }
}
fn wait_of(sample: u64) -> Duration { Duration::from_micros(200 + sample * 7) }

fn socket(way: Way) -> u64 {
    let t = Turns::default();
    on_monoio(way, &t, async {
        use monoio::io::AsyncReadRentExt;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let peer = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        peer.set_nodelay(true).unwrap();
        let (peer, mut s) = (Rc::new(peer), monoio::net::TcpStream::from_std(l.accept().unwrap().0).unwrap());
        for i in 0..SAMPLES {
            let (mut left, peer) = (5 + i * 37 % 300, peer.clone());
            t.expect(move || { left -= 1; if left == 0 { (&*peer).write_all(&[7]).unwrap(); } left == 0 });
            s.read_exact(vec![0u8]).await.0.unwrap();
            t.taken();
        }
    });
    t.p90(&format!("{way:?} socket"))
}

/// A timerfd, as in the measured trial. `builtin_timer` below asks about monoio's own timer.
fn timerfd(way: Way) -> u64 {
    use async_runtime_latency::w2::timerfd_arm_deadline;
    use std::os::fd::{AsRawFd, FromRawFd};
    let t = Turns::default();
    on_monoio(way, &t, async {
        // Not nonblocking: on such a descriptor io_uring fails a read that is too early, and does not wait.
        // SAFETY: no pointers; the descriptor is new, and nothing else owns it.
        let f = unsafe {
            let fd = libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC);
            assert!(fd >= 0, "timerfd_create: {}", std::io::Error::last_os_error());
            monoio::fs::File::from_std(std::fs::File::from_raw_fd(fd)).unwrap()
        };
        for i in 0..SAMPLES {
            let due = Instant::now() + wait_of(i);
            timerfd_arm_deadline(f.as_raw_fd(), due).unwrap();
            t.expect(move || Instant::now() >= due);
            f.read_at(vec![0u8; 8], 0).await.0.unwrap();
            t.taken();
        }
    });
    t.p90(&format!("{way:?} timerfd"))
}

/// monoio's own timer counts whole milliseconds from its start and rounds up, and its start is not visible from outside. The deadlines
/// here are whole milliseconds apart, so all have the same distance to the tick that they wait for, which is less than 1 ms. No timer
/// fires before its tick, so the shortest delay of all samples is that distance or a little more. The turns after it are too many.
/// A timer that is always late by the same time would hide in that distance; one that is more than 1 ms late counts in `Turns`.
fn builtin_timer(way: Way) -> u64 {
    let (t, start) = (Turns::default(), Instant::now());
    let mut fired = Vec::new();
    on_monoio(way, &t, async {
        for i in 0..SAMPLES {
            let due = start + Duration::from_millis((start.elapsed() + wait_of(i)).as_millis() as u64 + 1);
            let turns = Rc::new(RefCell::new(Vec::new()));
            let seen = turns.clone();
            t.expect(move || {
                let past = Instant::now().checked_duration_since(due);
                seen.borrow_mut().extend(past);
                past.is_some_and(|p| p >= Duration::from_millis(1))
            });
            monoio::time::sleep_until(due.into()).await;
            let delay = Instant::now().checked_duration_since(due).expect("too early");
            t.taken();
            fired.push((delay, turns.take()));
        }
    });
    let tick = fired.iter().map(|(delay, _)| *delay).min().unwrap();
    let mut late: Vec<_> = fired.iter().map(|(_, turns)| turns.iter().filter(|&&at| at >= tick).count() as u64).collect();
    late.sort_unstable();
    let p90 = late[late.len() * 9 / 10];
    println!("{way:?} timer: turns after its tick: median {}, p90 {p90}, max {}", late[late.len() / 2], late[late.len() - 1]);
    p90.max(t.p90(&format!("{way:?} timer, 1 ms after its deadline")))
}

fn wake(way: Way) -> u64 {
    let (event, done) = (Arc::new(event_listener::Event::new()), Arc::new(AtomicU64::new(0)));
    let ((ask, asked), e, d) = (std::sync::mpsc::channel(), event.clone(), done.clone());
    let waker = std::thread::spawn(move || for wait in asked { std::thread::sleep(wait); e.notify(1); d.fetch_add(1, SeqCst); });
    let t = Turns::default();
    on_monoio(way, &t, async {
        for i in 0..SAMPLES {
            let (woken, done) = (event.listen(), done.clone());
            t.expect(move || done.load(SeqCst) > i);
            ask.send(wait_of(i)).unwrap();
            woken.await;
            t.taken();
        }
    });
    drop(ask);
    waker.join().unwrap();
    t.p90(&format!("{way:?} wake"))
}

#[test]
fn op_takes_a_ready_socket_within_a_few_turns() { for way in AWAKE { assert!(socket(way) <= FEW, "{way:?}"); } }
#[test]
fn op_takes_a_due_timerfd_within_a_few_turns() { for way in AWAKE { assert!(timerfd(way) <= FEW, "{way:?}"); } }
#[test]
fn op_fires_a_due_timer_within_a_few_turns() { for way in AWAKE { assert!(builtin_timer(way) <= FEW, "{way:?}"); } }
#[test]
fn op_takes_a_wake_from_another_thread_within_a_few_turns() { for way in AWAKE { assert!(wake(way) <= FEW, "{way:?}"); } }

/// The same questions put to the task that only wakes itself: it holds every event until it stops.
#[test]
fn a_self_waking_task_holds_back_every_event() {
    assert!(socket(Way::Spinner) >= GIVE_UP);
    assert!(timerfd(Way::Spinner) >= GIVE_UP);
    assert!(builtin_timer(Way::Spinner) >= GIVE_UP);
    assert!(wake(Way::Spinner) >= GIVE_UP);
}

thread_local!(static ENTERS: Cell<u64> = const { Cell::new(0) });

/// Stands in front of libc's `syscall` in this test program and counts the calls of `io_uring_enter`, which the io-uring crate makes
/// through it.
// SAFETY: every argument goes on as it came. The caller may give fewer than seven; the others are then registers that the kernel ignores.
#[no_mangle]
unsafe extern "C" fn syscall(n: libc::c_long, a: libc::c_long, b: libc::c_long, c: libc::c_long, d: libc::c_long, e: libc::c_long, f: libc::c_long) -> libc::c_long {
    type Real = unsafe extern "C" fn(libc::c_long, ...) -> libc::c_long;
    // Not a OnceLock: a thread that waits for one comes back here for its futex.
    static REAL: AtomicU64 = AtomicU64::new(0);
    let mut real = REAL.load(SeqCst);
    if real == 0 {
        real = libc::dlsym(libc::RTLD_NEXT, c"syscall".as_ptr()) as u64;
        if real == 0 { libc::abort(); }
        REAL.store(real, SeqCst);
    }
    if n == libc::SYS_io_uring_enter { ENTERS.set(ENTERS.get() + 1); }
    std::mem::transmute::<usize, Real>(real as usize)(n, a, b, c, d, e, f)
}

/// While nothing happens a turn is one operation, one run of the task and one `io_uring_enter`. A second operation is a second call.
/// So is a task that wakes itself three times or more: after three runs with a task still ready monoio makes that call in between.
/// Fewer are not seen here, and neither is work that does not wake the task, other kernel calls included: only `io_uring_enter` is counted.
#[test]
fn op_enters_the_kernel_once_a_turn() {
    for way in AWAKE {
        let t = Turns::default();
        let (enters, turns) = on_monoio(way, &t, async {
            monoio::time::sleep(Duration::from_millis(1)).await;
            let (enters, turns) = (ENTERS.get(), t.0.now.get());
            monoio::time::sleep(Duration::from_millis(50)).await;
            (ENTERS.get() - enters, t.0.now.get() - turns)
        });
        println!("{way:?} idle: {enters} io_uring_enter in {turns} turns");
        assert!(turns > 100, "{way:?}: {turns} turns in 50 ms");
        // One in a hundred to spare, for a call that a signal ends.
        assert!(enters.abs_diff(turns) <= turns / 100 + 1, "{way:?}: {enters} io_uring_enter in {turns} turns");
    }
}

/// Over 300 ms in which nothing happens: the share of the time in which the thread neither ran nor waited for a core, and how often
/// it went to sleep by itself. A busy machine adds waiting for a core and no sleep.
fn idle(way: Way) -> (f64, u64) {
    let ran_or_waited = || {
        let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
        s.split_whitespace().take(2).map(|n| n.parse::<u64>().unwrap()).sum::<u64>()
    };
    let got = on_monoio(way, &Turns::default(), async {
        let (busy, sleeps, start) = (ran_or_waited(), async_runtime_latency::thread_vcsw(), Instant::now());
        monoio::time::sleep(Duration::from_millis(300)).await;
        let (wall, busy) = (start.elapsed().as_nanos() as f64, (ran_or_waited() - busy) as f64);
        (1.0 - busy / wall, async_runtime_latency::thread_vcsw() - sleeps)
    });
    println!("{way:?} idle: asleep {:.1}% of the time, {} sleeps", got.0 * 100.0, got.1);
    got
}

#[test]
fn op_keeps_the_thread_on_its_core_while_nothing_happens() {
    for way in AWAKE {
        let (asleep, sleeps) = idle(way);
        assert!(asleep < 0.5 && sleeps < 10, "{way:?}: asleep {asleep}, {sleeps} sleeps");
    }
    let (asleep, sleeps) = idle(Way::Asleep);
    assert!(asleep > 0.5 && sleeps >= 1, "the plain runtime should sleep: asleep {asleep}, {sleeps} sleeps");
}

/// Spawned tasks run beside it, one that is always ready and one that never is, and what keeps the thread awake ends with the body.
#[test]
fn op_runs_spawned_tasks_and_ends_cleanly() {
    for way in AWAKE {
        let turns = Turns::default();
        let sum = on_monoio(way, &turns, async {
            drop(monoio::spawn(std::future::pending::<()>()));
            let tasks: Vec<_> = (0..1000u64).map(|i| monoio::spawn(async move {
                async_runtime_latency::w2::yield_once().await;
                if i % 100 == 0 { monoio::time::sleep(Duration::from_millis(1)).await; }
                i
            })).collect();
            let mut sum = 0;
            for t in tasks { sum += t.await; }
            sum
        });
        assert_eq!(sum, 499_500, "{way:?}");
        assert_eq!(Rc::strong_count(&turns.0), 1, "{way:?}: what kept the thread awake outlived its runtime");
    }
}

#[test]
fn a_panic_in_the_body_reaches_the_caller() {
    for way in AWAKE {
        let r = std::panic::catch_unwind(|| on_monoio(way, &Turns::default(), async { panic!("from the body") }));
        assert_eq!(r.unwrap_err().downcast_ref::<&str>(), Some(&"from the body"), "{way:?}");
    }
}

/// The program with at most `files` open files: its exit code, its stderr, and whether it left a record.
fn run_with_few_files(way: &str, files: libc::rlim_t) -> (Option<i32>, String, bool) {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    let out = std::env::temp_dir().join(format!("awake-monoio-{}-{way}-{files}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args(["monoio-knob", "timer1ms", "0.01", "0.05", out.to_str().unwrap()]).env("ARL_KNOBS", format!(r#"{{"awake":"{way}"}}"#));
    c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    // SAFETY: one system call with a value of its own, between fork and exec.
    unsafe {
        c.pre_exec(move || {
            let limit = libc::rlimit { rlim_cur: files, rlim_max: files };
            if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
        });
    }
    let (mut child, start) = (c.spawn().unwrap(), Instant::now());
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() { break s; }
        if start.elapsed() > Duration::from_secs(20) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{way} with {files} files does not end");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut err = String::new();
    child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    let record = out.exists();
    let _ = std::fs::remove_file(&out);
    (status.code(), err, record)
}

/// Without its file the task that keeps the thread awake cannot run, and the thread would sleep and be measured as awake. So the program
/// ends with 2, names the call and leaves no record. Which limit hits that call depends on what is open by then, so all small ones are tried.
#[test]
fn without_the_file_it_polls_the_program_ends_with_2_and_no_record() {
    for (way, call) in [("op", "awake: socketpair:"), ("op-null", "awake: /dev/null:")] {
        let (mut hit, mut whole) = (Vec::new(), 0);
        for files in 4..=24 {
            let (code, err, record) = run_with_few_files(way, files);
            assert_eq!(code == Some(0), record, "{way} with {files} files: exit {code:?}, a record: {record}, {err}");
            if err.contains(call) {
                assert_eq!(code, Some(2), "{way} with {files} files: {err}");
                hit.push(files);
            }
            whole += u32::from(record);
        }
        println!("{way}: '{call}' with {hit:?} files, {whole} whole runs");
        assert!(!hit.is_empty(), "{way}: no limit made the call fail");
        assert!(whole > 0, "{way}: no limit let the program run");
    }
}

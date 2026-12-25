//! The search against real sockets: message size, CPU accounting, an overloaded server, a broken server. Linux only.
#![cfg(target_os = "linux")]
use async_runtime_latency::adapters::Knobs;
use async_runtime_latency::tput::search::{observe_step, run_all, Mode, StepAsk};
use async_runtime_latency::tput::{start_server, ServerSpec};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// These tests read the busy time of a core, so they run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());
fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Three CPUs this process may use: server, sender, receiver. None on a smaller machine.
fn cores() -> Option<(usize, Vec<usize>)> {
    let ids: Vec<usize> = core_affinity::get_core_ids()?.iter().map(|c| c.id).collect();
    if ids.len() < 3 {
        println!("skip: needs 3 CPUs, has {}", ids.len());
        return None;
    }
    Some((ids[0], vec![ids[1], ids[2]]))
}

fn ask(rate: f64) -> StepAsk {
    StepAsk {
        rate,
        warmup: Duration::from_millis(200),
        measure: Duration::from_secs(1),
        burst_window: None,
    }
}

/// Echoes whatever it reads at once, as the null server does, and counts the bytes of each connection.
fn counting_echo() -> (SocketAddr, Arc<Mutex<Vec<u64>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let counts = Arc::new(Mutex::new(Vec::new()));
    let seen = counts.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, seen) = (s.unwrap(), seen.clone());
            std::thread::spawn(move || {
                s.set_nodelay(true).unwrap();
                let (mut b, mut n) = (vec![0u8; 64 * 1024], 0u64);
                while let Ok(k @ 1..) = s.read(&mut b) {
                    n += k as u64;
                    if s.write_all(&b[..k]).is_err() {
                        break;
                    }
                }
                seen.lock().unwrap().push(n);
            });
        }
    });
    (addr, counts)
}

// A server that echoes any bytes at once cannot be asked for its message size: it must be told to the search.
#[test]
fn run_all_sends_whole_messages_of_the_size_it_is_given() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let (addr, counts) = counting_echo();
    let out = run_all(addr, 4096, Mode::Mst, &[], &gen, server).unwrap();
    assert!((5..=12).contains(&out.steps.len()), "{} steps", out.steps.len());
    std::thread::sleep(Duration::from_millis(500)); // the last connections close
    let counts = counts.lock().unwrap();
    assert_eq!(counts.len(), 64 * (1 + out.steps.len()), "64 connections for the probe and for each step");
    for n in counts.iter() {
        assert!(*n > 0 && n % 4096 == 0, "a connection carried {n} bytes, not whole 4096-byte messages");
    }
}

/// Exact run time of this process's thread with that name, ns, from the scheduler.
///
/// One listing may lack a live thread. When the kernel reaches a thread that is just ending, it stops there (`next_tid` in
/// fs/proc/base.c), and the next read goes on by position in a list that is shorter by then: threads made after the ending
/// one are passed over. `join` returns a little before a thread is gone, so threads of the test before can still do this.
/// A thread that is really missing is missing from every listing.
fn thread_ns(name: &str) -> u64 {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        for t in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
            if std::fs::read_to_string(t.path().join("comm")).unwrap_or_default().trim() == name {
                let s = std::fs::read_to_string(t.path().join("schedstat")).unwrap();
                return s.split_whitespace().next().unwrap().parse().unwrap();
            }
        }
    }
    panic!("no {name} thread");
}

#[test]
fn a_live_thread_is_found_while_older_threads_end() {
    let _g = serial();
    for round in 0..500 {
        let end = Arc::new(AtomicBool::new(false));
        let ending = |end: Arc<AtomicBool>| std::thread::spawn(move || while !end.load(Relaxed) { std::thread::yield_now() });
        let older: Vec<_> = (0..8).map(|_| ending(end.clone())).collect();
        let (up, is_up) = std::sync::mpsc::channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let name = format!("live-{round}");
        let live = std::thread::Builder::new().name(name.clone()).spawn(move || { up.send(()).unwrap(); let _ = stopped.recv(); }).unwrap();
        is_up.recv().unwrap();
        end.store(true, Relaxed);
        thread_ns(&name);
        drop(stop);
        live.join().unwrap();
        older.into_iter().for_each(|t| t.join().unwrap());
    }
}

#[test]
fn a_step_reports_server_and_generator_cpu_time() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let spec = ServerSpec { runtime: "null".into(), msg_bytes: 4096, core: Some(server), knobs: Knobs::new() };
    let h = start_server(&spec).unwrap();
    let before = thread_ns("tput-null");
    let o = observe_step(h.addr, &ask(5_000.0), 4096, &gen, server).unwrap();
    let thread_ms = (thread_ns("tput-null") - before) / 1_000_000;
    assert_eq!(o.ops, 6_000, "every echo of the step, warm-up included");
    assert_eq!(o.lost, 0);
    // The core was busy at least as long as the server's thread ran on it, less the 10 ms steps of both readings.
    assert!(thread_ms > 0);
    assert!(o.server_cpu_ms > 0 && o.server_cpu_ms + 20 >= thread_ms, "server core {} ms, thread {thread_ms} ms", o.server_cpu_ms);
    assert!(o.wall_ms >= 1_200 && o.wall_ms >= o.server_cpu_ms, "the 1.2 s step took {} ms", o.wall_ms);
    assert!(o.server_cpu_ms <= 5_000, "server {} ms", o.server_cpu_ms);
    assert!(o.recv_busy > 0.0 && o.recv_busy <= 1.0, "receiver {}", o.recv_busy);
    // The sender has a core of its own and spins for the whole 1.2 s step.
    assert!(o.gen_cpu_ms >= 600, "generator {} ms", o.gen_cpu_ms);
    assert!(!o.histogram.is_empty() && !o.uncorrected_histogram.is_empty());
}

/// Accepts and then never reads (`close` false), or closes every connection at once.
fn bad_server(close: bool) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for s in l.incoming().flatten() {
            if !close {
                held.push(s);
            }
        }
    });
    addr
}

#[test]
fn a_server_that_does_not_keep_up_fails_the_step_and_does_not_void_the_run() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let mut a = ask(4_000.0);
    a.measure = Duration::from_millis(200);
    // 1 MB messages fill the sockets in a few sends, then the sender stays blocked past the drain time.
    let o = observe_step(bad_server(false), &a, 1 << 20, &gen, server).unwrap();
    assert!(o.valid && o.lost > 0 && o.corrected_p99 > 1_000_000, "{o:?}");
    // What is not known is null and not 0; what is known is kept.
    assert!(o.lag_p99.is_none() && o.blocked_ms.is_none() && o.gen_cpu_ms > 0, "{o:?}");
}

#[test]
fn a_server_that_closes_its_connections_is_an_error() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    assert!(observe_step(bad_server(true), &ask(1_000.0), 64, &gen, server).is_err());
}

/// The main thread connects the sockets and adds up the histograms, so on the server's core it would count as server CPU time.
#[test]
fn the_main_thread_leaves_the_servers_core() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args(["null", "echo64r"])
        .env("ARL_TPUT_SERVER_CPU", server.to_string())
        .env("ARL_TPUT_GEN_CPUS", format!("{},{}", gen[0], gen[1]))
        .env("ARL_TPUT_MODE", "mst")
        .env_remove("ARL_TPUT_LADDER")
        .env_remove("ARL_KNOBS")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // The probe alone takes 2 s, so a second after the start the run is under way.
    std::thread::sleep(Duration::from_secs(1));
    let task = format!("/proc/{0}/task", run.id());
    let allowed = |tid: &str| {
        let s = std::fs::read_to_string(format!("{task}/{tid}/status")).unwrap_or_default();
        s.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:").map(|v| v.trim().to_string())).unwrap_or_default()
    };
    let main = allowed(&run.id().to_string());
    let null = std::fs::read_dir(&task).unwrap().flatten().map(|t| t.file_name().into_string().unwrap())
        .find(|t| std::fs::read_to_string(format!("{task}/{t}/comm")).unwrap_or_default().trim() == "tput-null")
        .map(|t| allowed(&t));
    run.kill().unwrap();
    run.wait().unwrap();
    assert_eq!(main, gen[1].to_string(), "the main thread");
    assert_eq!(null, Some(server.to_string()), "the server's thread");
}

/// Runs the binary as a trial does, for a moment, and hands back what `look` finds in the live process.
fn trial<T>(rt: &str, knobs: &str, env: &[(&str, &str)], look: impl Fn(u32) -> Option<T>) -> (Option<T>, String) {
    let (server, gen) = cores().unwrap();
    let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, "echo64r"])
        .env("ARL_TPUT_SERVER_CPU", server.to_string())
        .env("ARL_TPUT_GEN_CPUS", format!("{},{}", gen[0], gen[1]))
        .env("ARL_TPUT_MODE", "mst")
        .env("ARL_KNOBS", knobs)
        .envs(env.iter().copied())
        .env_remove("ARL_TPUT_LADDER")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_secs(1)); // inside the 2 s probe, with 64 connections open
    let found = look(run.id());
    let _ = run.kill();
    let mut err = String::new();
    run.stderr.take().unwrap().read_to_string(&mut err).unwrap();
    run.wait().unwrap();
    (found, err)
}

/// TCP_NODELAY of the server's side of the open connections. The descriptors are copied out of the live process.
fn server_nodelay(pid: u32) -> Option<Vec<bool>> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
    assert!(pidfd >= 0, "pidfd_open: {}", std::io::Error::last_os_error());
    let pidfd = unsafe { OwnedFd::from_raw_fd(pidfd) };
    let mut socks = Vec::new();
    for e in std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?.flatten() {
        let n: i32 = e.file_name().to_str()?.parse().ok()?;
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_getfd, pidfd.as_raw_fd(), n, 0) } as i32;
        if fd < 0 { continue; }
        let s = unsafe { std::net::TcpStream::from_raw_fd(fd) };
        if let (Ok(a), Ok(b)) = (s.local_addr(), s.peer_addr()) { socks.push((a, b, s.nodelay().unwrap())); }
    }
    // The server's port is the one that every connection has on one side.
    let port = socks.iter().map(|s| s.0.port()).find(|p| socks.iter().filter(|s| s.0.port() == *p).count() > 1)?;
    Some(socks.iter().filter(|s| s.0.port() == port).map(|s| s.2).collect())
}

/// A final whose settings do not arrive would be measured as its own base. This goes the way of a trial: ARL_KNOBS, binary, socket.
#[test]
fn nodelay_of_the_trial_is_on_the_servers_sockets() {
    let _g = serial();
    if cores().is_none() { return; }
    let mut rts = vec![("tokio", r#""flavor":"multi_thread","#), ("smol", ""), ("null", ""), ("monoio", ""), ("glommio", ""), ("compio", "")];
    if cfg!(feature = "mini-knob") { rts.push(("mini-knob", "")); }
    if cfg!(feature = "rt2") { rts.push(("rt2", "")); }
    for (rt, more) in rts {
        for want in [true, false] {
            let (found, err) = trial(rt, &format!("{{{more}\"nodelay\":{want}}}"), &[], server_nodelay);
            let found = found.unwrap_or_else(|| panic!("{rt}: no server sockets: {err}"));
            assert!(found.len() >= 60 && found.iter().all(|n| *n == want), "{rt}, nodelay {want}: {found:?}");
        }
    }
    let (found, err) = trial("smol", "", &[("ARL_KNOBS", "{}")], server_nodelay);
    assert!(found.expect(&err).iter().all(|n| *n), "smol's base has TCP_NODELAY on");
}

#[test]
fn worker_threads_of_the_trial_is_the_number_of_workers() {
    let _g = serial();
    if cores().is_none() { return; }
    let workers = |pid: u32| Some(std::fs::read_dir(format!("/proc/{pid}/task")).ok()?.flatten()
        .filter(|t| std::fs::read_to_string(t.path().join("comm")).unwrap_or_default().starts_with("tokio")).count());
    for n in [1, 3] {
        let (found, err) = trial("tokio", &format!(r#"{{"flavor":"multi_thread","worker_threads":{n}}}"#), &[], workers);
        assert_eq!(found, Some(n), "{err}");
    }
}

/// The rings that a monoio trial sets up, as (flags, submission entries) the kernel accepted, from the preload library that
/// tests/uring_trace.rs uses too. None without a C compiler.
fn monoio_rings(knobs: &str) -> Option<Vec<(u32, u32)>> {
    let so = std::env::temp_dir().join(format!("tput_trace-{}.so", std::process::id()));
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/uring_trace/uring_setup_trace.c");
    if !std::process::Command::new("cc").args(["-shared", "-fPIC", "-O2", "-o"]).arg(&so).arg(src).arg("-ldl").status().is_ok_and(|s| s.success()) {
        println!("NOT RUN: no C compiler for the preload library");
        return None;
    }
    let (open, err) = trial("monoio", knobs, &[("LD_PRELOAD", so.to_str().unwrap())], server_nodelay);
    assert!(open.is_some_and(|c| c.len() >= 60), "{knobs}: the server does not serve: {err}");
    let word = |l: &str, k: &str| l.split_whitespace().find_map(|w| w.strip_prefix(k)).unwrap_or_else(|| panic!("no {k} in {l}")).to_string();
    Some(err.lines().filter(|l| l.starts_with("URING_SETUP ") && !l.ends_with("ret=-1"))
        .map(|l| (u32::from_str_radix(&word(l, "flags=0x"), 16).unwrap(), word(l, "sq_entries=").parse().unwrap())).collect())
}

#[test]
fn ring_settings_of_the_trial_reach_the_ring() {
    let _g = serial();
    if cores().is_none() { return; }
    const SQPOLL: u32 = 1 << 1;
    const COOP: u32 = 1 << 8;
    const SINGLE_DEFER: u32 = 1 << 12 | 1 << 13;
    let Some(base) = monoio_rings("{}") else { return };
    assert!(base.iter().all(|(f, n)| f & (SQPOLL | COOP | SINGLE_DEFER) == 0 && *n != 4096) && !base.is_empty(), "{base:x?}");
    let has = |knobs: &str, good: &dyn Fn(u32, u32) -> bool| {
        let r = monoio_rings(knobs).unwrap();
        assert!(!r.is_empty() && r.iter().all(|(f, n)| good(*f, *n)), "{knobs}: {r:x?}");
    };
    has(r#"{"timer":"timerfd","coop_taskrun":true}"#, &|f, _| f & COOP != 0);
    has(r#"{"defer_taskrun":true}"#, &|f, _| f & SINGLE_DEFER == SINGLE_DEFER);
    has(r#"{"sqpoll_idle_ms":0}"#, &|f, _| f & SQPOLL != 0);
    has(r#"{"entries":4096}"#, &|_, n| n == 4096);
    assert_eq!(monoio_rings(r#"{"driver":"legacy"}"#).unwrap(), [], "the legacy driver has no ring");
}

/// A23: the threads of a runtime by the start of their names, with the cores each may run on.
fn threads_named(pid: u32, start: &str) -> Vec<String> {
    let get = |s: &str, k: &str| s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
    std::fs::read_dir(format!("/proc/{pid}/task")).unwrap().flatten()
        .filter_map(|t| std::fs::read_to_string(t.path().join("status")).ok())
        .filter(|s| get(s, "Name:").starts_with(start)).map(|s| get(&s, "Cpus_allowed_list:")).collect()
}

/// The settings arrive the way a trial's do, and the extra threads stay on the server's core.
#[test]
fn thread_settings_of_the_rounds_stage_reach_the_server() {
    let _g = serial();
    let Some((server, _)) = cores() else { return };
    let look = |rt: &str, knobs: &str, env: &[(&str, &str)], name: &str, want: usize| {
        let (found, err) = trial(rt, knobs, env, |pid| Some(threads_named(pid, name)));
        assert_eq!(found.unwrap(), vec![server.to_string(); want], "{rt} {knobs} {env:?}: {err}");
    };
    // The base has one worker, because the server may use one core: rounds 1, 3 and 4 with one worker are the base here.
    look("tokio", r#"{"flavor":"multi_thread"}"#, &[], "tokio-", 1);
    look("tokio", r#"{"flavor":"multi_thread","worker_threads":4}"#, &[], "tokio-", 4);
    look("tokio", r#"{"flavor":"current_thread"}"#, &[], "tokio-", 0);
    // The kernel's submission thread: Linux 6.2 and later keep it on the cores of the thread that made it.
    look("monoio", "{}", &[], "iou-sqp-", 0);
    look("monoio", r#"{"sqpoll_idle_ms":0}"#, &[], "iou-sqp-", 1);
    look("smol", "{}", &[], "smol-", 1);
    look("smol", "{}", &[("SMOL_THREADS", "4")], "smol-", 4);
}

/// A18 calls a late step the server's failure only when the server's core was busy for 95% of the step's wall time.
/// The same load twice: once the server is the limit, once the sender stands still, because 60 busy threads share its core.
#[test]
fn only_a_saturated_server_is_busy_for_95_percent_of_the_wall_time() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let spec = ServerSpec { runtime: "smol".into(), msg_bytes: 4096, core: Some(server), knobs: Knobs::new() };
    let h = start_server(&spec).unwrap();
    let mut a = ask(400_000.0);
    a.measure = Duration::from_secs(2);
    let share = |what: &str| {
        let o = observe_step(h.addr, &a, 4096, &gen, server).unwrap();
        println!("{what}: server {} of {} ms, achieved {:.0}, lag p99 {:?}, blocked {:?} ms", o.server_cpu_ms, o.wall_ms, o.achieved, o.lag_p99, o.blocked_ms);
        o.server_cpu_ms as f64 / o.wall_ms as f64
    };
    let full = share("saturated");
    let stop = std::sync::atomic::AtomicBool::new(false);
    let still = std::thread::scope(|sc| {
        for _ in 0..60 {
            sc.spawn(|| {
                assert!(core_affinity::set_for_current(core_affinity::CoreId { id: gen[0] }));
                while !stop.load(std::sync::atomic::Ordering::Relaxed) { std::hint::spin_loop(); }
            });
        }
        let s = share("sender standing still");
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        s
    });
    assert!(full >= 0.95, "saturated server: {full}");
    assert!(still < 0.95, "sender standing still: {still}");
}

/// Reads what is there, waits, and answers it with one write: about 16 echoes a write at the rate below.
fn merging_echo() -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut b = vec![0u8; 64 * 1024];
                while let Ok(k @ 1..) = s.read(&mut b) {
                    std::thread::sleep(Duration::from_millis(20));
                    if s.write_all(&b[..k]).is_err() {
                        break;
                    }
                }
            });
        }
    });
    addr
}

/// A20, point 6, on the real counters: one segment for each request and one for each echo make 2, and echoes that share a
/// segment bring it down.
#[test]
fn data_segments_per_echo_are_2_and_fewer_when_echoes_share_one() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let per_echo = |addr: SocketAddr| {
        let o = observe_step(addr, &ask(50_000.0), 64, &gen, server).unwrap();
        let s = o.segments.expect("Linux has the counters");
        assert!(s.all >= s.data, "{s:?}");
        s.data as f64 / o.ops as f64
    };
    for rt in ["tokio", "smol", "glommio"] {
        let mut knobs = Knobs::new();
        if rt == "tokio" { knobs.insert("flavor".into(), "multi_thread".into()); }
        let h = start_server(&ServerSpec { runtime: rt.into(), msg_bytes: 64, core: Some(server), knobs }).unwrap();
        let n = per_echo(h.addr);
        assert!((1.95..2.05).contains(&n), "{rt}: {n}");
    }
    let n = per_echo(merging_echo());
    assert!((1.0..1.3).contains(&n), "merged: {n}");
}

/// A22 sets trials that never rest beside trials that sleep, and its tables name them by the "awake" lines of the trials file. Here every
/// server of that file, with its settings, is left with one open connection and nothing to do: only those named "always" may use the core.
#[test]
fn the_servers_of_the_rt2_stage_rest_or_stay_awake_as_their_trials_file_says() {
    let _g = serial();
    let Some((server, _)) = cores() else { return };
    let cpu = || {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: a valid clock and a valid place for the answer.
        assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) }, 0);
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    };
    let text = std::fs::read_to_string("configs/throughput/rt2.trials").unwrap();
    let mut seen = 0;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('|').collect();
        let (trial, runtime) = (f[0], f[2]);
        if runtime == "rt2" && !cfg!(feature = "rt2") { continue; }
        let says = text.lines().find_map(|l| l.strip_prefix("# awake: ")?.strip_prefix(trial)?.strip_prefix('|')).unwrap();
        let mut knobs: Knobs = f[3].strip_prefix("ARL_KNOBS=").map_or_else(Knobs::default, |k| serde_json::from_str(k).unwrap());
        if knobs.contains_key("pin_core") { knobs.insert("pin_core".into(), server.into()); }
        let h = start_server(&ServerSpec { runtime: runtime.into(), core: Some(server), msg_bytes: 64, knobs }).unwrap_or_else(|e| panic!("{trial}: {e}"));
        let mut c = std::net::TcpStream::connect(h.addr).unwrap();
        c.write_all(&[7; 64]).unwrap();
        c.read_exact(&mut [0; 64]).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let before = cpu();
        std::thread::sleep(Duration::from_millis(400));   // well inside the 1 s that glommio-awake spins for
        let share = (cpu() - before).as_secs_f64() / 0.4;
        println!("{trial}: {share:.2} of a core, the file says {says}");
        assert_eq!(share > 0.5, says.starts_with("always"), "{trial} used {share:.2} of a core with nothing to do, and the file says {says}");
        seen += 1;
    }
    assert_eq!(seen, if cfg!(feature = "rt2") { 15 } else { 11 });
}

/// A22: TCP_NODELAY is on in every trial. None of them names the setting, so this rests on the default of each server.
#[test]
fn every_trial_of_the_rt2_stage_has_tcp_nodelay_on() {
    let _g = serial();
    let Some((server, _)) = cores() else { return };
    let text = std::fs::read_to_string("configs/throughput/rt2.trials").unwrap();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('|').collect();
        if f[2] == "rt2" && !cfg!(feature = "rt2") { continue; }
        let knobs = f[3].strip_prefix("ARL_KNOBS=").unwrap_or("{}").replace("\"pin_core\":3", &format!("\"pin_core\":{server}"));
        let (found, err) = trial(f[2], &knobs, &[], server_nodelay);
        let found = found.unwrap_or_else(|| panic!("{}: no server sockets: {err}", f[0]));
        assert!(found.len() >= 60 && found.iter().all(|n| *n), "{}: {found:?}", f[0]);
    }
}

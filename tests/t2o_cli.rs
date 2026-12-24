//! Tick to order through the real binary: every runtime trades against the mock exchange, which checks each order itself.
use std::process::{Command, Output};

fn run(rt: &str, wl: &str, env: &[(&str, &str)]) -> (Output, Option<serde_json::Value>) {
    let out = std::env::temp_dir().join(format!("t2o-{rt}-{wl}-{}-{:?}.json", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_file(&out);
    let o = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, wl, "0.05", "0.3", out.to_str().unwrap()])
        .envs(env.iter().copied())
        .output()
        .unwrap();
    let j = std::fs::read_to_string(&out).ok().map(|t| serde_json::from_str(&t).unwrap());
    (o, j)
}

const TOKIO: &str = r#"{"flavor":"multi_thread"}"#;
const TOKIO_AWAKE: &str = r#"{"flavor":"multi_thread","worker_threads":1,"driven":true,"spinner_us":"forever"}"#;

fn trials() -> Vec<(&'static str, &'static str)> {
    let mut v = vec![
        ("tokio-knob", TOKIO),
        ("tokio-knob", TOKIO_AWAKE),
        ("smol", "{}"),
        ("smol", r#"{"spinner_us":"forever"}"#),
        ("glommio-knob", "{}"),
        ("monoio-knob", "{}"),
        ("compio-knob", "{}"),
        ("busypoll", "{}"),
    ];
    if cfg!(feature = "rt2") {
        v.push(("rt2", "{}"));
        v.push(("rt2", r#"{"idle":"park"}"#));
    }
    v
}

// One test, so that the runs do not take each other's cores.
#[test]
fn every_runtime_sends_the_same_orders_in_both_workloads() {
    for (wl, ticks) in [("t2o-steady", 3000), ("t2o-burst", 2976)] {
        let mut orders = None;
        for (rt, knobs) in trials() {
            let (o, j) = run(rt, wl, &[("ARL_KNOBS", knobs)]);
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            if o.status.code() == Some(3) {
                eprintln!("NOT RUN here: {rt}: {err}");
                continue;
            }
            assert!(o.status.success(), "{rt} {knobs} {wl}: {err}");
            let j = j.unwrap();
            assert_eq!(j["t2o_ticks"], ticks, "{rt} {wl}");
            let n = j["count"].as_u64().unwrap();
            assert!(n > 300, "{rt} {wl}: {n} orders");
            assert_eq!(*orders.get_or_insert(n), n, "{rt} {wl}: the ticks are the same, so the orders are too");
        }
    }
}

#[test]
fn a_trial_with_other_socket_options_is_refused() {
    for (rt, env) in [("monoio-knob", ("ARL_KNOBS", r#"{"nodelay":false}"#)), ("smol", ("ARL_SMOL_NODELAY", "0"))] {
        let (o, j) = run(rt, "t2o-steady", &[env]);
        assert_eq!(o.status.code(), Some(2), "{rt}");
        assert!(j.is_none() && String::from_utf8_lossy(&o.stderr).contains("TCP_NODELAY is on for every runtime"), "{rt}");
    }
}

/// A setting that this workload would not use, or that only one runtime has, must not end up in a record.
#[test]
fn a_trial_with_other_buffers_or_busy_polling_is_refused() {
    for (rt, env) in [
        ("smol", ("ARL_SMOL_RCVBUF", "65536")),
        ("smol", ("ARL_SMOL_SNDBUF", "65536")),
        ("smol", ("ARL_SMOL_BUSY_POLL_US", "50")),
        ("smol", ("ARL_SMOL_QUICKACK", "1")),
        ("busypoll", ("ARL_KNOBS", r#"{"busy_poll_us":50}"#)),
    ] {
        let (o, j) = run(rt, "t2o-steady", &[env]);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{rt} {env:?}: {err}");
        assert!(j.is_none() && err.contains("the same socket options"), "{rt} {env:?}: {err}");
    }
}

/// The options of every TCP socket of a run that is under way, read from the sockets themselves. None: this runtime does not run here.
fn socket_options(rt: &str, knobs: &str) -> Option<Vec<Vec<(&'static str, i32)>>> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    const SO_BUF_LOCK: i32 = 72; // Linux 5.14: which buffer sizes were set by hand
    const OPTIONS: [(&str, i32, i32); 8] = [
        ("TCP_NODELAY", libc::IPPROTO_TCP, libc::TCP_NODELAY),
        ("TCP_CORK", libc::IPPROTO_TCP, libc::TCP_CORK),
        ("SO_BUF_LOCK", libc::SOL_SOCKET, SO_BUF_LOCK),
        ("SO_BUSY_POLL", libc::SOL_SOCKET, libc::SO_BUSY_POLL),
        ("SO_KEEPALIVE", libc::SOL_SOCKET, libc::SO_KEEPALIVE),
        ("SO_PRIORITY", libc::SOL_SOCKET, libc::SO_PRIORITY),
        ("SO_LINGER", libc::SOL_SOCKET, libc::SO_LINGER),
        ("IP_TOS", libc::IPPROTO_IP, libc::IP_TOS),
    ];
    let get = |fd: &OwnedFd, level, name| {
        let (mut v, mut len) = (-1i32, 4u32);
        // SAFETY: a live descriptor, and a pointer to 4 bytes with their length. A longer option is cut to 4 bytes.
        let rc = unsafe { libc::getsockopt(fd.as_raw_fd(), level, name, std::ptr::addr_of_mut!(v).cast(), &mut len) };
        if rc == 0 { v } else { -1 }
    };
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, "t2o-steady", "0.05", "1.5", "/dev/null"])
        .env("ARL_KNOBS", knobs)
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(700));
    let mut found = Vec::new();
    // SAFETY: plain system calls on our own child; each descriptor that comes back is new and owned here.
    let own = |fd: libc::c_long| (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(i32::try_from(fd).unwrap()) });
    let child = own(unsafe { libc::syscall(libc::SYS_pidfd_open, c.id(), 0) }).expect("pidfd_open");
    for f in std::fs::read_dir(format!("/proc/{}/fd", c.id())).into_iter().flatten().flatten() {
        if !std::fs::read_link(f.path()).is_ok_and(|l| l.to_string_lossy().starts_with("socket:")) {
            continue;
        }
        let n: i32 = f.file_name().to_string_lossy().parse().unwrap();
        let s = own(unsafe { libc::syscall(libc::SYS_pidfd_getfd, child.as_raw_fd(), n, 0) })
            .unwrap_or_else(|| panic!("pidfd_getfd: {}", std::io::Error::last_os_error()));
        if get(&s, libc::SOL_SOCKET, libc::SO_PROTOCOL) == libc::IPPROTO_TCP {
            found.push(OPTIONS.iter().map(|&(name, level, o)| (name, get(&s, level, o))).collect());
        }
    }
    drop(child);
    let end = c.wait().unwrap();
    if end.code() == Some(3) {
        eprintln!("NOT RUN here: {rt}");
        return None;
    }
    assert!(end.success(), "{rt}");
    Some(found)
}

#[test]
fn every_runtime_has_the_same_options_on_its_sockets() {
    let mut first: Option<Vec<(&str, i32)>> = None;
    for (rt, knobs) in trials() {
        let Some(all) = socket_options(rt, knobs) else { continue };
        assert_eq!(all.len(), 4, "{rt} {knobs}: both ends of the feed and of the orders: {all:?}");
        for s in all {
            assert_eq!(s[0], ("TCP_NODELAY", 1), "{rt} {knobs}");
            assert_eq!(*first.get_or_insert_with(|| s.clone()), s, "{rt} {knobs}");
        }
    }
    assert!(first.is_some());
}

/// The allowed CPUs of every thread of a run that is under way.
fn masks(rt: &str, knobs: &str) -> Vec<String> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
        .args([rt, "t2o-steady", "0.05", "1.5", "/dev/null"])
        .envs([("ARL_KNOBS", knobs), ("ARL_T2O_CPU", "1")])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(700));
    let v = std::fs::read_dir(format!("/proc/{}/task", c.id()))
        .unwrap()
        .filter_map(|t| std::fs::read_to_string(t.unwrap().path().join("status")).ok())
        .filter_map(|s| s.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:").map(|x| x.trim().to_string())))
        .collect();
    assert!(c.wait().unwrap().success(), "{rt}");
    v
}

#[test]
fn the_exchange_has_its_cpu_for_itself() {
    for (rt, knobs) in [("tokio-knob", TOKIO), ("smol", "{}"), ("busypoll", "{}")] {
        let m = masks(rt, knobs);
        assert_eq!(m.iter().filter(|x| *x == "1").count(), 1, "{rt}: one exchange thread, alone on CPU 1: {m:?}");
        let on_it = |l: &str| l.split(',').any(|r| match r.split_once('-') {
            Some((a, b)) => (a.parse::<usize>().unwrap()..=b.parse().unwrap()).contains(&1),
            None => r == "1",
        });
        assert_eq!(m.iter().filter(|x| on_it(x)).count(), 1, "{rt}: no other thread may use CPU 1: {m:?}");
    }
}

#[test]
fn a_cpu_that_is_not_there_is_refused() {
    let (o, j) = run("busypoll", "t2o-steady", &[("ARL_T2O_CPU", "900")]);
    assert_eq!(o.status.code(), Some(2));
    assert!(j.is_none() && String::from_utf8_lossy(&o.stderr).contains("not one that this process may use"));
}

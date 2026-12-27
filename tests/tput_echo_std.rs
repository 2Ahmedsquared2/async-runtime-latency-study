//! Echo servers for tokio, smol, mini-knob and the null server: 64 connections round-trip,
//! the listen port is freed on drop, a mismatched `pin_core` is refused, and on Linux every
//! server thread stays on the server core.
#[cfg(target_os = "linux")]
#[path = "common/segments.rs"]
mod common;

use async_runtime_latency::adapters::Knobs;
use async_runtime_latency::loadgen::{self, Config};
use async_runtime_latency::tput::{start_server, ServerSpec, StartError};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// One echo server at a time: affinity is a process-wide view of `/proc/self/task`, and smol's
/// pool threads live for the rest of the process once they start.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn spec(runtime: &str, msg_bytes: usize, core: Option<usize>) -> ServerSpec {
    ServerSpec {
        runtime: runtime.into(),
        msg_bytes,
        core,
        knobs: Knobs::new(),
    }
}

fn runtimes() -> Vec<&'static str> {
    let mut v = vec!["tokio", "smol", "null"];
    if cfg!(feature = "mini-knob") {
        v.push("mini-knob");
    }
    if cfg!(feature = "rt2") {
        v.push("rt2");
    }
    v
}

fn skip_unless_linux(what: &str) -> bool {
    if cfg!(target_os = "linux") {
        true
    } else {
        eprintln!("skip {what}: Linux-only");
        false
    }
}

/// First CPU this process is allowed to run on. Used as the server core on Linux.
fn first_allowed_cpu() -> usize {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
        let list = s
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
            .expect("Cpus_allowed_list")
            .trim();
        let first = list.split(',').next().unwrap();
        first.split('-').next().unwrap().parse().unwrap()
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

fn start(runtime: &str, msg_bytes: usize, core: Option<usize>) -> async_runtime_latency::tput::ServerHandle {
    match start_server(&spec(runtime, msg_bytes, core)) {
        Ok(h) => h,
        Err(e) => panic!("{runtime} start: {e}"),
    }
}

/// Pin Linux servers to one core so leftover smol pool threads stay on that core across tests.
fn test_core() -> Option<usize> {
    if cfg!(target_os = "linux") {
        Some(first_allowed_cpu())
    } else {
        None
    }
}

fn round_trip(runtime: &str, msg_bytes: usize) {
    let _g = serial();
    if runtime == "null" && !cfg!(target_os = "linux") {
        eprintln!("skip null {msg_bytes}-byte echo: epoll is Linux-only");
        return;
    }
    let handle = start(runtime, msg_bytes, test_core());
    let mut cfg = Config::new(2_000, Duration::from_millis(20), Duration::from_millis(80));
    cfg.conns = 64;
    cfg.msg_len = msg_bytes;
    let r = loadgen::run_step(handle.addr, &cfg).unwrap_or_else(|e| panic!("{runtime} {msg_bytes}: {e}"));
    assert_eq!(r.sent, r.received, "{runtime} {msg_bytes}: sent {} received {}", r.sent, r.received);
    assert!(r.received > 0, "{runtime} {msg_bytes}: no echoes");
}

#[test]
fn tokio_echo_round_trips_64_connections_at_64_and_4096_bytes() {
    round_trip("tokio", 64);
    round_trip("tokio", 4096);
}

#[test]
fn smol_echo_round_trips_64_connections_at_64_and_4096_bytes() {
    round_trip("smol", 64);
    round_trip("smol", 4096);
}

#[test]
fn null_echo_round_trips_64_connections_at_64_and_4096_bytes() {
    round_trip("null", 64);
    round_trip("null", 4096);
}

#[cfg(feature = "mini-knob")]
#[test]
fn mini_knob_echo_round_trips_64_connections_at_64_and_4096_bytes() {
    round_trip("mini-knob", 64);
    round_trip("mini-knob", 4096);
}

#[cfg(not(feature = "mini-knob"))]
#[test]
fn mini_knob_without_its_feature_is_not_built() {
    let _g = serial();
    match start_server(&spec("mini-knob", 64, None)) {
        Err(StartError::NotBuilt) => {}
        other => panic!("mini-knob without feature: expected NotBuilt, got {other:?}"),
    }
}

#[test]
fn dropping_the_handle_frees_the_port() {
    let _g = serial();
    for runtime in runtimes() {
        if runtime == "null" && !cfg!(target_os = "linux") {
            eprintln!("skip null port free: epoll is Linux-only");
            continue;
        }
        let addr = {
            let handle = start(runtime, 64, test_core());
            handle.addr
        };
        TcpListener::bind(addr).unwrap_or_else(|e| panic!("{runtime}: port {addr} still held: {e}"));
    }
}

// A stop that comes just as the accept loop starts must not be lost: the drop below would then never return.
// Eight messages wait in the socket at once. A server that answers them with one write does less work per message than
// the others and cannot be compared with them.
#[cfg(target_os = "linux")]
#[test]
fn every_server_writes_once_per_message_when_several_wait() {
    let _g = serial();
    for rt in runtimes() {
        let h = start(rt, 64, test_core());
        assert_eq!(common::segments_for_eight_messages(h.addr), 8, "{rt}: segments for 8 messages");
    }
}

/// With `read_ahead` one read may take several messages; each is still answered with a write of its own.
#[cfg(all(target_os = "linux", feature = "rt2"))]
#[test]
fn rt2_writes_once_per_message_with_and_without_read_ahead() {
    let _g = serial();
    for on in [true, false] {
        let mut s = spec("rt2", 64, test_core());
        s.knobs.insert("read_ahead".into(), json!(on));
        let h = start_server(&s).unwrap();
        assert_eq!(common::segments_for_eight_messages(h.addr), 8, "read_ahead {on}");
    }
}

/// With `join_replies` the plain server answers eight messages that came together with one write. Without reading ahead
/// the runtime does not know that they came together, and nothing changes.
#[cfg(all(target_os = "linux", feature = "rt2"))]
#[test]
fn rt2_joins_the_replies_to_messages_that_came_together_when_a_trial_asks() {
    let _g = serial();
    for (read_ahead, want) in [(true, 1), (false, 8)] {
        let mut s = spec("rt2", 64, test_core());
        s.knobs.insert("join_replies".into(), json!(true));
        s.knobs.insert("read_ahead".into(), json!(read_ahead));
        let h = start_server(&s).unwrap();
        assert_eq!(common::segments_for_eight_messages(h.addr), want, "read_ahead {read_ahead}");
    }
}

#[cfg(feature = "rt2")]
#[test]
fn rt2_echo_round_trips_64_connections_at_64_and_4096_bytes() {
    round_trip("rt2", 64);
    round_trip("rt2", 4096);
}

#[cfg(not(feature = "rt2"))]
#[test]
fn rt2_without_its_feature_is_not_built() {
    let _g = serial();
    assert!(matches!(start_server(&spec("rt2", 64, None)), Err(StartError::NotBuilt)));
}

#[test]
fn tokio_settings_that_would_do_nothing_are_refused() {
    let _g = serial();
    for k in ["driven", "worker_driven", "spinner_us", "timer", "cfg"] {
        let mut knobs = Knobs::new();
        knobs.insert("flavor".into(), json!("multi_thread"));
        knobs.insert(k.into(), match k { "spinner_us" => json!(5), "timer" | "cfg" => json!("x"), _ => json!(true) });
        let mut s = spec("tokio", 64, None);
        s.knobs = knobs;
        match start_server(&s) {
            Err(StartError::Io(e)) => assert!(e.to_string().contains(&format!("unsupported setting {k}")), "{k}: {e}"),
            other => panic!("{k}: expected a refusal, got {other:?}"),
        }
    }
}

#[test]
fn smol_stops_when_dropped_at_once() {
    let _g = serial();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..200 {
            drop(start("smol", 64, test_core()));
        }
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(30)).expect("a dropped smol server did not stop");
}

#[test]
fn pin_core_on_another_core_is_refused() {
    let _g = serial();
    for runtime in runtimes() {
        let mut knobs = Knobs::new();
        knobs.insert("pin_core".into(), json!(2));
        let spec = ServerSpec {
            runtime: runtime.into(),
            msg_bytes: 64,
            core: Some(1),
            knobs,
        };
        match start_server(&spec) {
            Err(StartError::Io(e)) => {
                let msg = e.to_string();
                assert!(msg.contains("pin_core"), "{runtime}: {msg}");
            }
            other => panic!("{runtime}: expected Io refusal, got {other:?}"),
        }
    }
}

#[cfg(target_os = "linux")]
fn task_ids() -> Vec<String> {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

#[cfg(target_os = "linux")]
fn thread_name_and_cpus(tid: &str) -> (String, String) {
    let s = std::fs::read_to_string(format!("/proc/self/task/{tid}/status")).unwrap();
    let get = |k: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(k))
            .unwrap()
            .trim()
            .to_string()
    };
    (get("Name:"), get("Cpus_allowed_list:"))
}

#[cfg(target_os = "linux")]
fn is_runtime_thread(name: &str) -> bool {
    name.starts_with("tokio-")
        || name.starts_with("smol-")
        || name == "async-io"
        || name.starts_with("tput-")
}

#[test]
fn server_threads_stay_on_the_server_core() {
    if !skip_unless_linux("server thread affinity") {
        return;
    }
    // Every new thread counts as a server thread below, so this runs alone in its own process: beside other tests, the
    // harness starts threads for them at any moment, and those are not pinned.
    const ALONE: &str = "ARL_TEST_AFFINITY_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let o = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "server_threads_stay_on_the_server_core", "--test-threads=1", "--nocapture"])
            .env(ALONE, "1")
            .output()
            .unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success() && text.contains("1 passed"), "{text}");
        return;
    }
    let _g = serial();
    let core = first_allowed_cpu();
    #[cfg(target_os = "linux")]
    let want = core.to_string();
    for runtime in runtimes() {
        #[cfg(target_os = "linux")]
        let before: std::collections::BTreeSet<_> = task_ids().into_iter().collect();
        let handle = start(runtime, 64, Some(core));
        // Hold 64 connections so accept/spawn has run and runtime threads are up.
        // Do not use the generator here: its threads are not server threads.
        let mut held = Vec::new();
        for _ in 0..64 {
            let mut s = TcpStream::connect(handle.addr).unwrap_or_else(|e| panic!("{runtime} affinity connect: {e}"));
            s.set_nodelay(true).unwrap();
            s.write_all(&[7u8; 64]).unwrap();
            let mut b = [0u8; 64];
            s.read_exact(&mut b).unwrap();
            assert_eq!(b, [7u8; 64], "{runtime}: affinity probe echo mismatch");
            held.push(s);
        }
        #[cfg(target_os = "linux")]
        {
            let mut checked = 0usize;
            for tid in task_ids() {
                let (name, cpus) = thread_name_and_cpus(&tid);
                let new = !before.contains(&tid);
                if new || is_runtime_thread(&name) {
                    assert_eq!(
                        cpus, want,
                        "{runtime} thread {tid} ({name}) allowed CPUs {cpus}, want {want}"
                    );
                    checked += 1;
                }
            }
            assert!(checked > 0, "{runtime}: no server thread found");
        }
        drop(held);
        drop(handle);
    }
}

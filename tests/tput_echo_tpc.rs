//! Echo servers for monoio, glommio and compio: 64 connections, pin, stop, ring refusal.
#[cfg(target_os = "linux")]
#[path = "common/segments.rs"]
mod common;

use async_runtime_latency::adapters::Knobs;
use async_runtime_latency::loadgen::{self, Config};
use async_runtime_latency::tput::{start_server, ServerSpec, StartError};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const RUNTIMES: [&str; 3] = ["monoio", "glommio", "compio"];

fn skip_unless_linux() -> bool {
    if cfg!(target_os = "linux") {
        true
    } else {
        println!("skip: monoio, glommio and compio echo servers are Linux-only");
        false
    }
}

fn spec(runtime: &str, msg_bytes: usize, core: Option<usize>) -> ServerSpec {
    ServerSpec {
        runtime: runtime.into(),
        msg_bytes,
        core,
        knobs: Knobs::new(),
    }
}

fn first_core() -> usize {
    core_affinity::get_core_ids()
        .and_then(|ids| ids.first().map(|c| c.id))
        .unwrap_or(0)
}

fn start_or_panic(
    runtime: &str,
    msg_bytes: usize,
    core: Option<usize>,
) -> async_runtime_latency::tput::ServerHandle {
    match start_server(&spec(runtime, msg_bytes, core)) {
        Ok(h) => h,
        Err(e) => panic!("{runtime} start failed: {e}"),
    }
}

fn round_trip(runtime: &str, msg_bytes: usize) {
    if !skip_unless_linux() {
        return;
    }
    let handle = start_or_panic(runtime, msg_bytes, Some(first_core()));
    let mut cfg = Config::new(4_000, Duration::from_millis(50), Duration::from_millis(200));
    cfg.conns = 64;
    cfg.msg_len = msg_bytes;
    let result = loadgen::run_step(handle.addr, &cfg).unwrap_or_else(|e| {
        panic!("{runtime} {msg_bytes}-byte run_step: {e}");
    });
    assert_eq!(
        result.received, result.sent,
        "{runtime} {msg_bytes} bytes: sent {} received {}",
        result.sent, result.received
    );
    assert!(
        result.sent > 0,
        "{runtime} {msg_bytes} bytes: no request was sent"
    );
}

#[test]
fn non_linux_start_is_not_built() {
    if cfg!(target_os = "linux") {
        return;
    }
    println!("skip: monoio, glommio and compio echo servers are Linux-only");
    for runtime in RUNTIMES {
        match start_server(&spec(runtime, 64, None)) {
            Err(StartError::NotBuilt) => {}
            other => panic!("{runtime} on this system: expected NotBuilt, got {other:?}"),
        }
    }
}

#[test]
fn monoio_64_conns_echo_64_bytes() {
    round_trip("monoio", 64);
}
#[test]
fn monoio_64_conns_echo_4096_bytes() {
    round_trip("monoio", 4096);
}
#[test]
fn glommio_64_conns_echo_64_bytes() {
    round_trip("glommio", 64);
}
#[test]
fn glommio_64_conns_echo_4096_bytes() {
    round_trip("glommio", 4096);
}
#[test]
fn compio_64_conns_echo_64_bytes() {
    round_trip("compio", 64);
}
#[test]
fn compio_64_conns_echo_4096_bytes() {
    round_trip("compio", 4096);
}

#[cfg(target_os = "linux")]
fn echo_tpc_cpus() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        // A thread of another test may end between the listing and this read.
        let Ok(status) = std::fs::read_to_string(e.path().join("status")) else {
            continue;
        };
        let name = status
            .lines()
            .find_map(|l| l.strip_prefix("Name:"))
            .unwrap()
            .trim()
            .to_string();
        if name != "echo-tpc" {
            continue;
        }
        let cpus = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
            .unwrap()
            .trim()
            .to_string();
        out.push((e.file_name().to_string_lossy().into_owned(), cpus));
    }
    out
}

#[test]
fn server_thread_stays_on_the_server_core() {
    if !skip_unless_linux() {
        return;
    }
    let core = first_core();
    for runtime in RUNTIMES {
        let handle = start_or_panic(runtime, 64, Some(core));
        #[cfg(target_os = "linux")]
        {
            let found = echo_tpc_cpus();
            assert!(
                !found.is_empty(),
                "{runtime}: no echo-tpc thread while the server is up"
            );
            for (tid, cpus) in &found {
                assert_eq!(
                    cpus,
                    &core.to_string(),
                    "{runtime} thread {tid} Cpus_allowed_list {cpus}, want {core}"
                );
            }
        }
        drop(handle);
    }
}

#[test]
fn dropping_the_handle_frees_the_port() {
    if !skip_unless_linux() {
        return;
    }
    for runtime in RUNTIMES {
        let handle = start_or_panic(runtime, 64, Some(first_core()));
        let addr = handle.addr;
        drop(handle);
        TcpListener::bind(addr).unwrap_or_else(|e| {
            panic!("{runtime}: port {} still held after drop: {e}", addr.port());
        });
    }
}

fn start_with_timeout(
    spec: ServerSpec,
    limit: Duration,
) -> Result<async_runtime_latency::tput::ServerHandle, StartError> {
    let (tx, rx) = mpsc::channel();
    let runtime = spec.runtime.clone();
    thread::spawn(move || {
        let _ = tx.send(start_server(&spec));
    });
    match rx.recv_timeout(limit) {
        Ok(r) => r,
        Err(_) => panic!(
            "{runtime}: start did not return within {limit:?} (hang)"
        ),
    }
}

// As in tput_echo_std.rs: eight messages that wait together still get eight writes.
#[cfg(target_os = "linux")]
#[test]
fn every_server_writes_once_per_message_when_several_wait() {
    for runtime in RUNTIMES {
        let h = start_or_panic(runtime, 64, Some(first_core()));
        assert_eq!(common::segments_for_eight_messages(h.addr), 8, "{runtime}: segments for 8 messages");
    }
}

#[test]
fn a_ring_size_over_u32_is_refused_not_cut_off() {
    if !skip_unless_linux() {
        return;
    }
    // Cut to 32 bits this is 256 entries, a ring that starts and measures another setting.
    for runtime in ["monoio", "compio"] {
        let mut s = spec(runtime, 64, Some(first_core()));
        s.knobs
            .insert("entries".into(), serde_json::json!((1u64 << 32) + 256));
        match start_with_timeout(s, Duration::from_secs(5)) {
            Err(StartError::Io(e)) => assert!(e.to_string().contains("exceeds u32"), "{runtime}: {e}"),
            Err(StartError::NotBuilt) => panic!("{runtime}: NotBuilt"),
            Ok(_) => panic!("{runtime}: started with a ring of another size"),
        }
    }
}

#[test]
fn kernel_ring_refusal_is_an_error_not_a_hang() {
    if !skip_unless_linux() {
        return;
    }
    // Linux refuses io_uring_setup when entries is above IORING_MAX_ENTRIES (32768).
    for runtime in RUNTIMES {
        let mut s = spec(runtime, 64, Some(first_core()));
        s.knobs
            .insert("entries".into(), serde_json::json!(1_000_000u64));
        if runtime == "glommio" {
            s.knobs.remove("entries");
            s.knobs
                .insert("ring_depth".into(), serde_json::json!(1_000_000u64));
        }
        let t0 = Instant::now();
        match start_with_timeout(s, Duration::from_secs(5)) {
            Err(StartError::Io(_)) => {}
            Err(StartError::NotBuilt) => panic!("{runtime}: ring refusal returned NotBuilt"),
            Ok(handle) => {
                drop(handle);
                println!("skip: {runtime} accepted a ring of 1_000_000 entries on this kernel");
            }
        }
        assert!(
            t0.elapsed() < Duration::from_secs(5),
            "{runtime}: start took {:?}",
            t0.elapsed()
        );
    }
}

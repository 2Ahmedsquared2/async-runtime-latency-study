//! The echo servers with no runtime, `null-et` and `null-batch`, the runtimes with a buffer (`<runtime>-buffered` and `tokio-joined`), and the counter of the profile build (feature `floor-count`).
//!
//! What must hold, written before the code:
//! - every byte comes back, in order, on 64 connections, whatever pieces it was sent in, and when the client reads late;
//! - one message waiting: one read that gets it and one write. No read that fails, except on smol and monoio, which ask the
//!   socket once more before they sleep;
//! - eight waiting: `null-et` reads once and writes 8 times, `null-batch` and the servers with a buffer read once and write once;
//! - a part of a message is not answered before its rest is there;
//! - what came before the end of a connection is still answered, although one read may take both;
//! - the counter sees the calls of the runtimes too, and how many messages each read found.
#![cfg(all(target_os = "linux", feature = "floor-count"))]
#[path = "common/segments.rs"]
mod common;
#[path = "common/nodelay.rs"]
mod nodelay;

use async_runtime_latency::loadgen::{self, Config};
use async_runtime_latency::tput::calls::{self, Calls};
use async_runtime_latency::tput::{start_server, ServerHandle, ServerSpec, StartError};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// One server at a time: the counters belong to the process.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

const NULLS: [&str; 2] = ["null-et", "null-batch"];
const BUFFERED: [&str; 7] =
    ["tokio-buffered", "tokio-joined", "rt2-buffered", "smol-buffered", "glommio-buffered", "monoio-buffered", "compio-buffered"];
const ALL: [&str; 9] = [
    "null-et", "null-batch", "tokio-buffered", "tokio-joined", "rt2-buffered", "smol-buffered", "glommio-buffered", "monoio-buffered",
    "compio-buffered",
];

/// The settings under which a server's calls can be counted: an rt2 that spins tries its reads again at each idle turn.
fn quiet(rt: &str) -> Value {
    if rt == "rt2-buffered" { json!({"idle":"park"}) } else { json!({}) }
}

/// compio reads and writes through its ring, where the counter sees nothing. What it writes is told by the segments that arrive.
fn in_the_ring(rt: &str, c: &Calls) -> bool {
    if rt == "compio-buffered" {
        assert_eq!((c.reads, c.writes), (0, 0), "{rt} can be counted after all: {c:?}");
    }
    rt == "compio-buffered"
}

fn spec(runtime: &str, knobs: Value) -> ServerSpec {
    let Value::Object(knobs) = knobs else { panic!("knobs are an object") };
    ServerSpec { runtime: runtime.into(), msg_bytes: 64, core: None, knobs }
}

fn start_with(s: &ServerSpec) -> ServerHandle {
    start_server(s).unwrap_or_else(|e| panic!("{}: {e}", s.runtime))
}

fn start(runtime: &str) -> ServerHandle {
    start_with(&spec(runtime, json!({})))
}

fn connect(h: &ServerHandle) -> TcpStream {
    let s = TcpStream::connect(h.addr).unwrap();
    s.set_nodelay(true).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s
}

/// Bytes that differ by connection and place, so that a lost, doubled or swapped one shows.
fn bytes(seed: usize, n: usize) -> Vec<u8> {
    let mut x = (seed as u32).wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

/// `n` times: send `per` messages in one write, wait for all the echoes. Returns what the server did for them.
fn ping_pong(s: &ServerSpec, n: usize, per: usize) -> Calls {
    let h = start_with(s);
    let mut c = connect(&h);
    let mut b = vec![7u8; per * 64];
    c.write_all(&b).unwrap(); // the server has accepted once this one is back
    c.read_exact(&mut b).unwrap();
    // The server may still be at its last call for that message.
    std::thread::sleep(Duration::from_millis(50));
    calls::reset(64);
    for _ in 0..n {
        c.write_all(&b).unwrap();
        c.read_exact(&mut b).unwrap();
    }
    std::thread::sleep(Duration::from_millis(50));
    calls::snapshot()
}

#[test]
fn every_byte_comes_back_on_64_connections() {
    let _g = serial();
    for rt in ALL {
        let h = start(rt);
        let mut socks: Vec<TcpStream> = (0..64).map(|_| connect(&h)).collect();
        let sent: Vec<Vec<u8>> = (0..64).map(|c| bytes(c, 40 * 64)).collect();
        // Pieces that do not end where a message ends, on all connections in turn.
        for (from, to) in [(0, 1), (1, 63), (63, 64), (64, 200), (200, 1000), (1000, 1024), (1024, 2500), (2500, 2560)] {
            for (s, b) in socks.iter_mut().zip(&sent) {
                s.write_all(&b[from..to]).unwrap();
            }
        }
        for (c, (s, want)) in socks.iter_mut().zip(&sent).enumerate() {
            let mut got = vec![0u8; want.len()];
            s.read_exact(&mut got).unwrap_or_else(|e| panic!("{rt}, connection {c}: {e}"));
            assert!(got == *want, "{rt}, connection {c}: other bytes came back");
        }
    }
}

#[test]
fn the_generator_gets_every_echo_at_64_and_4096_bytes() {
    let _g = serial();
    for rt in ALL {
        for size in [64, 4096] {
            let h = start_with(&ServerSpec { msg_bytes: size, ..spec(rt, json!({})) });
            let mut cfg = Config::new(2_000, Duration::from_millis(20), Duration::from_millis(80));
            cfg.conns = 64;
            cfg.msg_len = size;
            let r = loadgen::run_step(h.addr, &cfg).unwrap_or_else(|e| panic!("{rt} {size}: {e}"));
            assert!(r.sent == r.received && r.received > 0, "{rt} {size}: sent {} received {}", r.sent, r.received);
        }
    }
}

/// 16 MB is more than the socket buffers hold, so the server's writes come to a stop until the client reads.
#[test]
fn a_client_that_reads_late_gets_everything_in_order() {
    let _g = serial();
    for rt in ALL {
        let h = start(rt);
        let mut c = connect(&h);
        let want = bytes(1, 16 << 20);
        let (mut w, b) = (c.try_clone().unwrap(), want.clone());
        // Half a message first: the reads after it are full and end inside a message.
        let writer = std::thread::spawn(move || {
            w.write_all(&b[..33])?;
            std::thread::sleep(Duration::from_millis(20));
            w.write_all(&b[33..])
        });
        std::thread::sleep(Duration::from_millis(300));
        assert!(!writer.is_finished(), "{rt}: the buffers took it all, so nothing was tested");
        let mut got = vec![0u8; want.len()];
        c.read_exact(&mut got).unwrap_or_else(|e| panic!("{rt}: {e}"));
        writer.join().unwrap().unwrap();
        assert!(got == want, "{rt}: other bytes came back");
    }
}

#[test]
fn a_part_of_a_message_waits_for_its_rest() {
    let _g = serial();
    for rt in ALL {
        let h = start(rt);
        let mut c = connect(&h);
        let (want, mut got) = (bytes(2, 128), [0u8; 128]);
        c.write_all(&want[..100]).unwrap();
        c.read_exact(&mut got[..64]).unwrap_or_else(|e| panic!("{rt}: {e}"));
        c.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let early = c.read(&mut got[64..]).map_err(|e| e.kind());
        assert_eq!(early, Err(std::io::ErrorKind::WouldBlock), "{rt}: the part was answered");
        c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        c.write_all(&want[100..]).unwrap();
        c.read_exact(&mut got[64..]).unwrap_or_else(|e| panic!("{rt}: {e}"));
        assert!(got[..] == want[..], "{rt}: other bytes came back");
    }
}

/// Edge-triggered: the end of the stream may come with the last bytes and then makes no event of its own.
#[test]
fn messages_sent_just_before_the_end_are_answered_and_the_socket_is_closed() {
    let _g = serial();
    for rt in ALL {
        let h = start(rt);
        for i in 0..200 {
            let mut c = connect(&h);
            let want = bytes(i, 3 * 64);
            c.write_all(&want).unwrap();
            c.shutdown(Shutdown::Write).unwrap();
            let mut got = Vec::new();
            c.read_to_end(&mut got).unwrap_or_else(|e| panic!("{rt}, connection {i}: {e}"));
            assert!(got == want, "{rt}, connection {i}: {} bytes back", got.len());
        }
    }
}

#[test]
fn one_message_waiting_is_two_kernel_calls() {
    let _g = serial();
    for rt in ALL {
        let c = ping_pong(&spec(rt, quiet(rt)), 100, 1);
        if in_the_ring(rt, &c) { continue; }
        assert_eq!((c.reads - c.reads_empty, c.writes), (100, 100), "{rt}: {c:?}");
        assert!(c.reads_empty == 0 || ["smol-buffered", "monoio-buffered"].contains(&rt), "{rt}: {c:?}");
        assert_eq!((c.bytes_read, c.bytes_written), (6_400, 6_400), "{rt}: {c:?}");
        assert_eq!(c.waiting, [100], "{rt}: {c:?}");
        // One wait an event, and one that was already under way.
        assert!(BUFFERED.contains(&rt) || (99..=102).contains(&c.epolls), "{rt}: {c:?}");
    }
}

#[test]
fn eight_messages_waiting_are_one_read_and_eight_writes_or_one() {
    let _g = serial();
    for rt in ALL {
        let writes = if rt == "null-et" { 8 } else { 1 };
        // What the peer sees, without the counter.
        let h = start(rt);
        assert_eq!(u64::from(common::segments_for_eight_messages(h.addr)), writes, "{rt}");
        drop(h);
        let c = ping_pong(&spec(rt, quiet(rt)), 50, 8);
        if in_the_ring(rt, &c) { continue; }
        assert_eq!((c.reads - c.reads_empty, c.writes), (50, 50 * writes), "{rt}: {c:?}");
        assert!(c.reads_empty == 0 || ["smol-buffered", "monoio-buffered"].contains(&rt), "{rt}: {c:?}");
        assert_eq!(c.waiting, [0, 0, 0, 0, 0, 0, 0, 50], "{rt}: {c:?}");
    }
}

/// As in tests/tput_run.rs: the setting goes the way of a trial, from ARL_KNOBS through the binary to the socket.
#[test]
fn nodelay_of_the_trial_is_on_the_sockets_of_the_servers_with_a_buffer() {
    let _g = serial();
    for rt in BUFFERED {
        let more = if rt.starts_with("tokio-") { r#""flavor":"multi_thread","# } else { "" };
        for want in [true, false] {
            let mut run = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"))
                .args([rt, "echo64r"])
                .env("ARL_KNOBS", format!("{{{more}\"nodelay\":{want}}}"))
                .envs([("ARL_TPUT_SERVER_CPU", "1"), ("ARL_TPUT_GEN_CPUS", "2,3"), ("ARL_TPUT_MODE", "mst")])
                .env_remove("ARL_TPUT_LADDER")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            std::thread::sleep(Duration::from_secs(1)); // inside the 2 s probe, with 64 connections open
            let found = nodelay::server_nodelay(run.id());
            let _ = run.kill();
            let err = String::from_utf8_lossy(&run.wait_with_output().unwrap().stderr).into_owned();
            let found = found.unwrap_or_else(|| panic!("{rt}: no server sockets: {err}"));
            assert!(found.len() >= 60 && found.iter().all(|n| *n == want), "{rt}, nodelay {want}: {found:?}");
        }
    }
}

/// monoio's best throughput is on epoll, so its server with a buffer has no other driver.
#[test]
fn the_servers_with_a_buffer_refuse_what_they_would_not_use() {
    let _g = serial();
    let mut cases: Vec<(&str, Value, &str)> = BUFFERED[2..].iter().map(|rt| (*rt, json!({"no_such":1}), "no_such")).collect();
    cases.push(("tokio-joined", json!({"flavor":"multi_thread","no_such":1}), "no_such"));
    cases.push(("monoio-buffered", json!({"driver":"uring"}), "driver"));
    cases.push(("monoio-buffered", json!({"entries":4096}), "entries"));
    for (rt, knobs, word) in cases {
        match start_server(&spec(rt, knobs)) {
            Err(StartError::Io(e)) => assert!(e.to_string().contains(word), "{rt}: {e}"),
            other => panic!("{rt}: {word} is not refused: {other:?}"),
        }
    }
    drop(start_with(&spec("monoio-buffered", json!({"driver":"legacy"}))));
}

/// The counter on servers whose calls are known from their source: with it a reader can trust the report of the profile.
#[test]
fn the_counter_sees_the_calls_of_the_runtimes() {
    let _g = serial();
    // Parked. An rt2 that spins and has at most 8 sockets tries every read again at each idle turn: tens of thousands here.
    let c = ping_pong(&spec("rt2", json!({"idle":"park"})), 100, 1);
    assert_eq!((c.reads, c.reads_empty, c.writes), (100, 0, 100), "rt2: {c:?}");
    // A read that fills its buffer does not tell tokio that the socket is empty, so it reads again and gets nothing. It
    // can happen that the next message is there by then.
    let c = ping_pong(&spec("tokio", json!({"flavor":"multi_thread"})), 100, 1);
    assert_eq!((c.reads - c.reads_empty, c.writes), (100, 100), "tokio: {c:?}");
    assert!(c.reads_empty >= 50, "tokio: {c:?}");
}

/// Three messages at once: a reader of one message finds 3, then 2, then 1. A reader with a large buffer finds 3 and is done.
#[test]
fn the_histogram_says_how_many_messages_a_read_found() {
    let _g = serial();
    for (rt, knobs, want) in [
        ("null-et", json!({}), [0, 0, 20]),
        ("rt2", json!({}), [0, 0, 20]),
        ("rt2", json!({"read_ahead":false}), [20, 20, 20]),
        ("tokio", json!({"flavor":"multi_thread"}), [20, 20, 20]),
    ] {
        let c = ping_pong(&spec(rt, knobs.clone()), 20, 3);
        assert_eq!(c.waiting, want, "{rt} {knobs}: {c:?}");
        assert_eq!(c.writes, 60, "{rt} {knobs}: {c:?}");
    }
}

/// Only a read that filled its buffer makes the counter ask the kernel for the rest. The table prints what that costs.
#[test]
fn the_counter_says_how_often_it_asked_the_kernel() {
    let _g = serial();
    for (rt, knobs, asked) in [("null-et", json!({}), 0), ("rt2", json!({"read_ahead":false}), 60), ("tokio", json!({"flavor":"multi_thread"}), 60)] {
        let c = serde_json::to_value(ping_pong(&spec(rt, knobs.clone()), 20, 3)).unwrap();
        assert_eq!(c["asked"], json!(asked), "{rt} {knobs}: {c}");
    }
}

/// The kernel refuses these before it looks at the list, so the counter must not look at it either.
#[test]
fn a_refused_readv_is_only_passed_on() {
    let _g = serial();
    for parts in [0, 1] {
        // SAFETY: -1 is no descriptor, so nothing is read.
        let n = unsafe { libc::readv(-1, std::ptr::null(), parts) };
        assert_eq!((n, std::io::Error::last_os_error().raw_os_error()), (-1, Some(libc::EBADF)), "{parts} parts");
    }
}

#[test]
fn settings_are_refused_or_used_and_the_port_is_freed() {
    let _g = serial();
    for rt in NULLS {
        for (knobs, word) in [(json!({"read_ahead":true}), "read_ahead"), (json!({"nodelay":3}), "nodelay"), (json!({"pin_core":2}), "pin_core")] {
            match start_server(&spec(rt, knobs)) {
                Err(StartError::Io(e)) => assert!(e.to_string().contains(word), "{rt}: {e}"),
                other => panic!("{rt}: {word} is not refused: {other:?}"),
            }
        }
        let addr = {
            let h = start_with(&spec(rt, json!({"nodelay":true})));
            let mut c = connect(&h);
            c.write_all(&[1; 64]).unwrap();
            c.read_exact(&mut [0; 64]).unwrap();
            h.addr
        };
        TcpListener::bind(addr).unwrap_or_else(|e| panic!("{rt}: port {addr} still held: {e}"));
    }
}

fn fixed(rt: &str, more: &[(&str, &str)]) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([rt, "echo64r"]).env_remove("ARL_KNOBS").env_remove("ARL_TPUT_LADDER");
    let usual = [("ARL_TPUT_SERVER_CPU", "1"), ("ARL_TPUT_GEN_CPUS", "2,3"), ("ARL_TPUT_MODE", "fixed"), ("ARL_TPUT_RATE", "5000"), ("ARL_TPUT_SECS", "1")];
    c.envs(usual).envs(more.iter().copied());
    let o = c.output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn fixed_mode_runs_one_step_and_prints_its_counts() {
    let _g = serial();
    for rt in ["null-et", "null-batch", "rt2"] {
        let (code, out, err) = fixed(rt, &[]);
        assert_eq!(code, 0, "{rt}: {err}");
        let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{rt}: {e}: {out}"));
        assert_eq!((&v["kind"], &v["runtime"], &v["lost"]), (&json!("tput-fixed"), &json!(rt), &json!(0)), "{v}");
        // With this a reader can tell senders that a slow server held up from a generator that was late by itself.
        assert!(v["blocked_ms"].is_u64(), "{v}");
        // Half a second of warm-up at 5,000 a second, then the second that was asked for.
        assert_eq!(v["echoes"], json!(7_500), "{v}");
        let c: Calls = serde_json::from_value(v["calls"].clone()).unwrap();
        // One system call: more than 10 ns and, also on a busy machine, less than 100 us.
        assert!(v["ask_ns"].as_f64().is_some_and(|n| (10.0..100_000.0).contains(&n)), "{v}");
        // These three take all that waits in one read, so the messages their reads found are the messages echoed.
        let found: u64 = c.waiting.iter().zip(1..).map(|(n, k)| n * k).sum();
        assert_eq!((found, c.bytes_read, c.bytes_written), (7_500, 7_500 * 64, 7_500 * 64), "{v}");
        assert_eq!(c.reads - c.reads_empty, c.waiting.iter().sum::<u64>(), "{v}");
        assert!(if rt == "null-batch" { c.writes <= c.reads } else { c.writes == 7_500 }, "{v}");
    }
}

#[test]
fn fixed_mode_names_a_bad_variable() {
    let _g = serial();
    for (k, v) in [("ARL_TPUT_RATE", "0"), ("ARL_TPUT_RATE", "x"), ("ARL_TPUT_SECS", "0"), ("ARL_TPUT_SECS", ""), ("ARL_TPUT_GEN_CPUS", "1,2"),
        // Two generator threads that spin on one core, and a setting that these servers do not read.
        ("ARL_TPUT_GEN_CPUS", "2,2"), ("ARL_SMOL_NODELAY", "1")] {
        let (code, _, err) = fixed("null-et", &[(k, v)]);
        assert!(code == 2 && err.contains(k), "{k}={v}: exit {code}: {err}");
    }
}

//! The search against real sockets: message size, CPU accounting, an overloaded server, a broken server. Linux only.
#![cfg(target_os = "linux")]
use async_runtime_latency::adapters::Knobs;
use async_runtime_latency::tput::search::{observe_step, run_all, Mode, StepAsk};
use async_runtime_latency::tput::{start_server, ServerSpec};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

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

/// Exact run time of the null server's thread, ns, from the scheduler.
fn null_server_ns() -> u64 {
    for t in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        if std::fs::read_to_string(t.path().join("comm")).unwrap_or_default().trim() == "tput-null" {
            let s = std::fs::read_to_string(t.path().join("schedstat")).unwrap();
            return s.split_whitespace().next().unwrap().parse().unwrap();
        }
    }
    panic!("no tput-null thread");
}

#[test]
fn a_step_reports_server_and_generator_cpu_time() {
    let _g = serial();
    let Some((server, gen)) = cores() else { return };
    let spec = ServerSpec { runtime: "null".into(), msg_bytes: 4096, core: Some(server), knobs: Knobs::new() };
    let h = start_server(&spec).unwrap();
    let before = null_server_ns();
    let o = observe_step(h.addr, &ask(5_000.0), 4096, &gen, server).unwrap();
    let thread_ms = (null_server_ns() - before) / 1_000_000;
    assert_eq!(o.ops, 6_000, "every echo of the step, warm-up included");
    assert_eq!(o.lost, 0);
    // The core was busy at least as long as the server's thread ran on it, less the 10 ms steps of both readings.
    assert!(thread_ms > 0);
    assert!(o.server_cpu_ms > 0 && o.server_cpu_ms + 20 >= thread_ms, "server core {} ms, thread {thread_ms} ms", o.server_cpu_ms);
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

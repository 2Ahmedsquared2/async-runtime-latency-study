//! Async runtime latency harness. One process run = one (runtime, workload) cell.
//! Usage: async-runtime-latency <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: tokio-mt, tokio-ct, smol
//! workloads: wake, spawn, timer100us, timer1ms, echo64, echo4k, fanout64, uneven
use async_runtime_latency::workloads as wl_lib;
use hdrhistogram::Histogram;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Serialize)]
struct Out { runtime: String, workload: String, unit: &'static str, count: u64,
    mean: f64, p50: u64, p90: u64, p99: u64, p999: u64, p9999: u64, max: u64,
    hist_base64_v2: String }

fn hist() -> Histogram<u64> { Histogram::new_with_bounds(1, 60_000_000_000, 3).unwrap() }

async fn measure<F, Fut>(warm: Duration, meas: Duration, mut op: F) -> Histogram<u64>
where F: FnMut() -> Fut, Fut: std::future::Future<Output = u64> {
    let end = Instant::now() + warm;
    while Instant::now() < end { op().await; }
    let mut h = hist();
    let end = Instant::now() + meas;
    while Instant::now() < end { let ns = op().await; h.record(ns.max(1)).unwrap(); }
    h
}

macro_rules! workloads {
    ($spawn:path, $detach:path, $sleep:expr, $listener:ty, $stream:ty, $rt:expr, $wl:expr, $w:expr, $m:expr) => {{
        match $wl {
            "spawn" => measure($w, $m, || async { let t = Instant::now(); $spawn(async {}).await; t.elapsed().as_nanos() as u64 }).await,
            "timer100us" | "timer1ms" => { let d = if $wl == "timer100us" { Duration::from_micros(100) } else { Duration::from_millis(1) };
                measure($w, $m, || async move { let t = Instant::now(); $sleep(d).await; t.elapsed().saturating_sub(d).as_nanos() as u64 }).await }
            "wake" => {
                // cross-thread: OS thread notifies, task measures notify->poll
                let ev = std::sync::Arc::new(event_listener::Event::new());
                measure($w, $m, || { let ev = ev.clone(); async move {
                    let l = ev.listen();
                    let ev2 = ev.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || { let t = Instant::now(); ev2.notify(1); tx.send(t).unwrap(); });
                    l.await; let now = Instant::now(); let t = rx.recv().unwrap(); now.duration_since(t).as_nanos() as u64 } }).await
            }
            w @ ("echo64" | "echo4k") => {
                let size = if w == "echo64" { 64 } else { 4096 };
                let l = <$listener>::bind("127.0.0.1:0").await.unwrap();
                let addr = l.local_addr().unwrap();
                $detach(async move { let (mut s, _) = l.accept().await.unwrap(); let mut b = vec![0u8; size];
                    loop { if read_exact(&mut s, &mut b).await.is_err() { break; } if write_all(&mut s, &b).await.is_err() { break; } } });
                let c = <$stream>::connect(addr).await.unwrap();
                let _ = c.set_nodelay(true);
                let mut b = vec![1u8; size];
                let c = std::cell::RefCell::new(c);
                measure($w, $m, || { let mut cc = c.borrow_mut(); let bb = &mut b as *mut Vec<u8>; async move {
                    let b = unsafe { &mut *bb };
                    let t = Instant::now(); write_all(&mut *cc, b).await.unwrap(); read_exact(&mut *cc, b).await.unwrap(); t.elapsed().as_nanos() as u64 } }).await
            }
            other => panic!("unknown workload {other} for {}", $rt),
        }
    }};
}

async fn tokio_spawn<F: std::future::Future<Output = ()> + Send + 'static>(f: F) { tokio::spawn(f).await.ok(); }
fn tokio_detach<F: std::future::Future<Output = ()> + Send + 'static>(f: F) { drop(tokio::spawn(f)); }
fn smol_detach<F: std::future::Future<Output = ()> + Send + 'static>(f: F) { smol::spawn(f).detach(); }
async fn smol_spawn<F: std::future::Future<Output = ()> + Send + 'static>(f: F) { smol::spawn(f).await }

async fn read_exact<S: AsyncRwAny>(s: &mut S, b: &mut [u8]) -> std::io::Result<()> { s.rexact(b).await }
async fn write_all<S: AsyncRwAny>(s: &mut S, b: &[u8]) -> std::io::Result<()> { s.wall(b).await }
#[allow(async_fn_in_trait)]
trait AsyncRwAny { async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()>; async fn wall(&mut self, b: &[u8]) -> std::io::Result<()>; }
impl AsyncRwAny for tokio::net::TcpStream {
    async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()> { tokio::io::AsyncReadExt::read_exact(self, b).await.map(|_| ()) }
    async fn wall(&mut self, b: &[u8]) -> std::io::Result<()> { tokio::io::AsyncWriteExt::write_all(self, b).await }
}
impl AsyncRwAny for smol::net::TcpStream {
    async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()> { futures_lite::AsyncReadExt::read_exact(self, b).await }
    async fn wall(&mut self, b: &[u8]) -> std::io::Result<()> { futures_lite::AsyncWriteExt::write_all(self, b).await }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 6 { eprintln!("usage: <runtime> <workload> <warmup_s> <measure_s> <out.json>"); std::process::exit(2); }
    let (rt, wl) = (a[1].as_str(), a[2].as_str());
    let w = Duration::from_secs_f64(a[3].parse().unwrap()); let m = Duration::from_secs_f64(a[4].parse().unwrap());
    let h = match (rt, wl) {
        ("tokio-mt" | "tokio-ct", "fanout64") => {
            let mut builder = if rt == "tokio-mt" {
                tokio::runtime::Builder::new_multi_thread()
            } else {
                tokio::runtime::Builder::new_current_thread()
            };
            builder.enable_all().build().unwrap().block_on(async {
                let _ = wl_lib::fanout_tokio(64, w).await;
                wl_lib::fanout_tokio(64, m).await
            })
        }
        ("tokio-mt" | "tokio-ct", "uneven") => {
            let mut builder = if rt == "tokio-mt" {
                tokio::runtime::Builder::new_multi_thread()
            } else {
                tokio::runtime::Builder::new_current_thread()
            };
            builder.enable_all().build().unwrap().block_on(async {
                let _ = wl_lib::uneven_tokio(w).await;
                wl_lib::uneven_tokio(m).await
            })
        }
        ("smol", "fanout64") => smol::block_on(async {
            let _ = wl_lib::fanout_smol(64, w).await;
            wl_lib::fanout_smol(64, m).await
        }),
        ("smol", "uneven") => smol::block_on(async {
            let _ = wl_lib::uneven_smol(w).await;
            wl_lib::uneven_smol(m).await
        }),
        ("tokio-mt", _) => tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
            .block_on(async { workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m) }),
        ("tokio-ct", _) => tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(async { workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m) }),
        ("smol", _) => smol::block_on(async { workloads!(smol_spawn, smol_detach, smol::Timer::after, smol::net::TcpListener, smol::net::TcpStream, rt, wl, w, m) }),
        (other, _) => panic!("unknown runtime {other}"),
    };
    let mut buf = Vec::new();
    use hdrhistogram::serialization::Serializer as _;
    hdrhistogram::serialization::V2Serializer::new().serialize(&h, &mut buf).unwrap();
    use std::io::Write as _;
    let enc = base64(&buf);
    let o = Out { runtime: rt.into(), workload: wl.into(), unit: "ns", count: h.len(), mean: h.mean(),
        p50: h.value_at_quantile(0.5), p90: h.value_at_quantile(0.9), p99: h.value_at_quantile(0.99),
        p999: h.value_at_quantile(0.999), p9999: h.value_at_quantile(0.9999), max: h.max(), hist_base64_v2: enc };
    std::fs::File::create(&a[5]).unwrap().write_all(serde_json::to_string(&o).unwrap().as_bytes()).unwrap();
}

fn base64(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { if i <= c.len() { s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char) } else { s.push('=') } } }
    s
}

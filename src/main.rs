//! Async runtime latency harness. One process run = one (runtime, workload) cell.
//! Usage: async-runtime-latency <runtime> <workload> <warmup_s> <measure_s> <out.json>
//! runtimes: glommio-knob, monoio-knob, compio-knob, busypoll (no-runtime control; ARL_KNOBS), floor (no-runtime measurement floor; FLOOR_CORE, default 1, core 0 refused), tokio-mt, tokio-ct, tokio-knob, tokio-tuned (TUNED_UC=u1..u6, frozen config), smol, smol-knob, mini (staged own runtime; MINI_STEP, MINI_CORE), mini-knob (copy of mini, one switch per mechanism; ARL_KNOBS; build with --features mini-knob), ours (own thread-per-core busy-poll; core from OURS_CORE, default 1, core 0 refused; no echo/fanout64/uneven yet)
//! workloads: wake, spawn, timer100us, timer1ms, echo64, echo4k, fanout64, uneven, echo64r, echo4kr
use async_runtime_latency::tpc;
#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
use async_runtime_latency::workloads as wl_lib;

use hdrhistogram::Histogram;
use std::time::{Duration, Instant};

static NOTIFIER_THREADS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn measure<F, Fut>(warm: Duration, meas: Duration, mut op: F) -> Histogram<u64>
where F: FnMut() -> Fut, Fut: std::future::Future<Output = u64> {
    let end = Instant::now() + warm;
    let mut warm_wakes = 0;
    while Instant::now() < end { op().await; async_runtime_latency::w2::mark_wake(); warm_wakes += 1; }
    async_runtime_latency::x_wake::WARM_WAKES.store(warm_wakes, std::sync::atomic::Ordering::Relaxed);
    wl_lib::EARLY_WAKEUPS.store(0, std::sync::atomic::Ordering::Relaxed);
    async_runtime_latency::w2::reset_timerfd_reads();
    let mut h = wl_lib::hist();
    let cpu = async_runtime_latency::proc_cpu_us();
    let vcsw = async_runtime_latency::thread_vcsw();
    let end = Instant::now() + meas;
    while Instant::now() < end { let ns = op().await; async_runtime_latency::w2::mark_wake(); wl_lib::record_ns(&mut h, ns); }
    async_runtime_latency::charge_measured_cpu(cpu);
    async_runtime_latency::charge_measured_vcsw(vcsw);
    h
}

/// Stands in for `RefCell` in the echo arm when the body is spawned onto a multi-thread runtime
/// (`worker_driven`): a `&RefCell` held across an await makes the future `!Send`. A second use while
/// one is held still panics. The tokio-knob echo cells never reach that arm (they use `echo_tokio`).
struct SendCell<T>(tokio::sync::Mutex<T>);
impl<T> SendCell<T> {
    fn new(v: T) -> Self { SendCell(tokio::sync::Mutex::new(v)) }
    fn borrow_mut(&self) -> tokio::sync::MutexGuard<'_, T> { self.0.try_lock().expect("a second op started while one runs") }
}

macro_rules! workloads {
    ($spawn:path, $detach:path, $sleep:expr, $listener:ty, $stream:ty, $rt:expr, $wl:expr, $w:expr, $m:expr, $cell:ty) => {{
        match $wl {
            "spawn" => measure($w, $m, || async { let t = Instant::now(); $spawn(async {}).await; t.elapsed().as_nanos() as u64 }).await,
            "timer100us" | "timer1ms" => { let d = if $wl == "timer100us" { Duration::from_micros(100) } else { Duration::from_millis(1) };
                measure($w, $m, || async move { let t = Instant::now(); $sleep(d).await; wl_lib::timer_late_ns(t.elapsed(), d, &wl_lib::EARLY_WAKEUPS) }).await }
            "wake" => {
                // Latency item 7: one long-lived notifier thread; it stamps the time, then
                // notifies. The task reads the stamp after waking (no blocking recv on the executor).
                let ev = std::sync::Arc::new(event_listener::Event::new());
                let stamp = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
                let base = Instant::now();
                let (tx, rx) = std::sync::mpsc::channel::<()>();
                let (ev2, st2) = (ev.clone(), stamp.clone());
                NOTIFIER_THREADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                // CI/CD r1 (PR #26): never inherit a single-core pin from the runtime thread.
                // Scratch: both threads go through a pointer, to the stamp in the `Arc` or to one with lines of its own.
                let own = async_runtime_latency::x_wake::is("X_STAMP", "own");
                let at = move |s: &std::sync::Arc<std::sync::atomic::AtomicU64>| -> *const std::sync::atomic::AtomicU64 {
                    if own { &async_runtime_latency::x_wake::OWN_STAMP.0 } else { std::sync::Arc::as_ptr(s) } };
                let th = async_runtime_latency::placement::spawn_notifier(move || {
                    async_runtime_latency::x_wake::place_notifier();
                    // SAFETY: `st2` or the static keeps the stamp alive for the whole closure.
                    let st = unsafe { &*at(&st2) };
                    for () in rx {
                    st.store(base.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Release); ev2.notify(1);
                    async_runtime_latency::x_wake::note_cpu(); }
                    async_runtime_latency::x_wake::notifier_done(); });
                // Some timers first: smol's block_on then gets hold of its reactor and sleeps in epoll, not on a futex.
                if async_runtime_latency::x_wake::is("X_PRE_TIMER", "1") { for _ in 0..20 { $sleep(Duration::from_millis(1)).await; } }
                let h = measure($w, $m, || { let l = ev.listen(); tx.send(()).unwrap(); let stamp = stamp.clone(); async move {
                    l.await; let now = base.elapsed().as_nanos() as u64;
                    // SAFETY: `stamp` or the static keeps it alive.
                    now.saturating_sub(unsafe { &*at(&stamp) }.load(std::sync::atomic::Ordering::Acquire)) } }).await;
                drop(tx); th.join().unwrap();
                h
            }
            w @ ("echo64" | "echo4k") => {
                let size = if w == "echo64" { 64 } else { 4096 };
                let l = <$listener>::bind("127.0.0.1:0").await.unwrap();
                let addr = l.local_addr().unwrap();
                $detach(async move { let (mut s, _) = l.accept().await.unwrap(); let _ = s.set_nodelay(true); let mut b = vec![0u8; size];
                    loop { if read_exact(&mut s, &mut b).await.is_err() { break; } if write_all(&mut s, &b).await.is_err() { break; } } });
                let c = <$stream>::connect(addr).await.unwrap();
                let _ = c.set_nodelay(true);
                // One cell for both: a second op while one runs panics here instead of sharing the buffer.
                let io = <$cell>::new((c, vec![1u8; size]));
                measure($w, $m, || { let mut io = io.borrow_mut(); async move {
                    let (c, b) = &mut *io;
                    let t = Instant::now(); write_all(c, b).await.unwrap(); read_exact(c, b).await.unwrap(); t.elapsed().as_nanos() as u64 } }).await
            }
            "t2o-steady" | "t2o-burst" => {
                let x = async_runtime_latency::t2o::Exchange::start($wl, $w, $m).unwrap_or_else(|e| knob_exit(&e));
                let mut feed = <$stream>::connect(x.feed).await.unwrap();
                let mut orders = <$stream>::connect(x.orders).await.unwrap();
                feed.set_nodelay(true).unwrap();
                orders.set_nodelay(true).unwrap();
                let (mut p, mut b) = (async_runtime_latency::t2o::Program::default(), [0u8; async_runtime_latency::t2o::MSG]);
                while read_exact(&mut feed, &mut b).await.is_ok() {
                    if let Some(o) = p.on_tick(&b) { if write_all(&mut orders, &o).await.is_err() { break; } }
                }
                x.finish().unwrap_or_else(|e| t2o_exit(&e))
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

impl AsyncRwAny for async_runtime_latency::mini::TcpStream {
    async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()> { self.read_exact(b).await }
    async fn wall(&mut self, b: &[u8]) -> std::io::Result<()> { self.write_all(b).await }
}
async fn mini_spawn<F: std::future::Future<Output = ()> + 'static>(f: F) { async_runtime_latency::mini::spawn(f).await }
fn mini_detach<F: std::future::Future<Output = ()> + 'static>(f: F) { drop(async_runtime_latency::mini::spawn(f)); }

#[cfg(feature = "mini-knob")]
impl AsyncRwAny for async_runtime_latency::mini_knob::TcpStream {
    async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()> { self.read_exact(b).await }
    async fn wall(&mut self, b: &[u8]) -> std::io::Result<()> { self.write_all(b).await }
}
#[cfg(feature = "mini-knob")]
async fn mini_knob_spawn<F: std::future::Future<Output = ()> + 'static>(f: F) { async_runtime_latency::mini_knob::spawn(f).await }
#[cfg(feature = "mini-knob")]
fn mini_knob_detach<F: std::future::Future<Output = ()> + 'static>(f: F) { drop(async_runtime_latency::mini_knob::spawn(f)); }

async fn ours_spawn<F: std::future::Future<Output = ()> + 'static>(f: F) { tpc::spawn_local(f).expect("tpc slab full").await }
fn ours_detach<F: std::future::Future<Output = ()> + 'static>(f: F) { drop(tpc::spawn_local(f).expect("tpc slab full")); }

#[cfg(feature = "rt2")]
async fn rt2_spawn<F: std::future::Future<Output = ()> + 'static>(f: F) { async_runtime_latency::rt2::spawn(f).await }
#[cfg(feature = "rt2")]
fn rt2_detach<F: std::future::Future<Output = ()> + 'static>(f: F) { drop(async_runtime_latency::rt2::spawn(f)); }

#[cfg(feature = "rt2")]
impl AsyncRwAny for async_runtime_latency::rt2::TcpStream {
    async fn rexact(&mut self, b: &mut [u8]) -> std::io::Result<()> { self.read_exact(b).await }
    async fn wall(&mut self, b: &[u8]) -> std::io::Result<()> { self.write_all(b).await }
}

fn main() {
    // Before any runtime thread, so every thread inherits the slack.
    let timerslack_ns = match std::env::var("ARL_TIMERSLACK_NS") {
        Ok(v) => async_runtime_latency::apply_timerslack(Some(&v)),
        Err(std::env::VarError::NotPresent) => async_runtime_latency::apply_timerslack(None),
        Err(std::env::VarError::NotUnicode(_)) => Err("ARL_TIMERSLACK_NS: not an integer".into()),
    }.unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2); });
    async_runtime_latency::placement::remember_start_cpus();
    let a: Vec<String> = std::env::args().collect();
    // Throughput workloads print one JSON line on stdout and take their times from ARL_TPUT_*, not from argv.
    if a.len() >= 3 && matches!(a[2].as_str(), "echo64r" | "echo4kr") {
        if a.len() != 3 { eprintln!("usage: <runtime> echo64r|echo4kr"); std::process::exit(2); }
        refuse_unknown_env();
        smol_helpers_ok("the throughput harness").unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
        std::process::exit(async_runtime_latency::tput::run(&a[1], &a[2]));
    }
    if a.len() != 6 { eprintln!("usage: <runtime> <workload> <warmup_s> <measure_s> <out.json>"); std::process::exit(2); }
    refuse_unknown_env();
    let (rt, wl) = (a[1].as_str(), a[2].as_str());
    smol_helpers_ok(rt).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
    async_runtime_latency::t2o::reserve_cpu(wl).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2); });
    let w = Duration::from_secs_f64(a[3].parse().unwrap()); let m = Duration::from_secs_f64(a[4].parse().unwrap());
    let mut tuned_meta: Option<serde_json::Value> = None;
    let mut cens: Option<hdrhistogram::Histogram<u64>> = None;
    // With ARL_KNOBS the arm below does it, once it has read which of smol's threads the settings want.
    if rt == "smol" && std::env::var_os("ARL_KNOBS").is_none() { smol_env(wl_lib::start_smol_threads); }
    let h = match (rt, wl) {
        ("tokio-mt" | "tokio-ct" | "tokio-tuned" | "ours" | "mini" | "busypoll" | "uring-fixed" | "floor", _)
            if w2_knob_present() => {
            eprintln!("timer, spinner_us, driven and awake are not {rt} settings");
            std::process::exit(2);
        }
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
            let u = builder.enable_all().build().unwrap().block_on(async {
                let _ = wl_lib::uneven_tokio(w).await;
                wl_lib::uneven_tokio(m).await
            });
            cens = Some(u.censored); u.measured
        }
        ("tokio-mt" | "tokio-ct", "echo64" | "echo4k") => {
            let size = if wl == "echo64" { 64 } else { 4096 };
            let mut builder = if rt == "tokio-mt" { tokio::runtime::Builder::new_multi_thread() } else { tokio::runtime::Builder::new_current_thread() };
            builder.enable_all().build().unwrap().block_on(async {
                wl_lib::echo_tokio(size, w, m).await
            })
        }
        ("smol", "echo64" | "echo4k") if std::env::var_os("ARL_KNOBS").is_none() => {
            let size = if wl == "echo64" { 64 } else { 4096 };
            smol::block_on(wl_lib::echo_smol(size, w, m))
        }
        ("smol", "fanout64") if std::env::var_os("ARL_KNOBS").is_none() => smol::block_on(async {
            let _ = wl_lib::fanout_smol(64, w).await;
            wl_lib::fanout_smol(64, m).await
        }),
        ("smol", "uneven") if std::env::var_os("ARL_KNOBS").is_none() => { let u = smol::block_on(async {
            let _ = wl_lib::uneven_smol(w).await;
            wl_lib::uneven_smol(m).await
        }); cens = Some(u.censored); u.measured }
        ("tokio-mt", _) => tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
            .block_on(async { workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) }),
        ("tokio-ct", _) => tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(async { workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) }),
        ("tokio-tuned", _) => {
            // Step 2: tuned tier from a frozen config (spec B1); use case from TUNED_UC.
            let uc = std::env::var("TUNED_UC").unwrap_or_else(|_| { eprintln!("tokio-tuned needs TUNED_UC=u1..u6"); std::process::exit(2) });
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("configs");
            let c = async_runtime_latency::tuned_rt::load_frozen(&root.join("FROZEN.lock"), &root.join("tuned"), "tokio", &uc)
                .unwrap_or_else(|e| { eprintln!("tuned config refused: {e}"); std::process::exit(2) });
            async_runtime_latency::tuned_rt::check_allocator(&c).unwrap_or_else(|e| { eprintln!("tuned config refused: {e}"); std::process::exit(2) });
            let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
            let r = async_runtime_latency::tuned_rt::tokio_runtime(&c, n).unwrap_or_else(|e| { eprintln!("tuned config refused: {e}"); std::process::exit(2) });
            let pin = async_runtime_latency::tuned_rt::pin_mode(&c);
            if pin == "block_on_thread" {
                let ok = core_affinity::get_core_ids().and_then(|v| v.first().copied()).map(core_affinity::set_for_current).unwrap_or(false);
                if !ok || async_runtime_latency::tuned_rt::forced_pin_fail("block_on") { eprintln!("tuned config refused: could not pin the block_on thread"); std::process::exit(2); }
            }
            let sha = async_runtime_latency::freeze::lock_line(&root.join("tuned"), &format!("tokio/{uc}.json")).unwrap();
            tuned_meta = Some(serde_json::json!({ "tuned_uc": uc, "config_sha256": &sha[..64], "pinned": pin,
                "allocator": async_runtime_latency::tuned_rt::linked_allocator() }));
            eprintln!("tuned config tokio/{uc} frozen");
            match wl {
                "fanout64" => r.block_on(async { let _ = wl_lib::fanout_tokio(64, w).await; wl_lib::fanout_tokio(64, m).await }),
                "uneven" => { let u = r.block_on(async { let _ = wl_lib::uneven_tokio(w).await; wl_lib::uneven_tokio(m).await }); cens = Some(u.censored); u.measured }
                "echo64" | "echo4k" => { let size = if wl == "echo64" { 64 } else { 4096 };
                    r.block_on(wl_lib::echo_tokio(size, w, m)) }
                _ => r.block_on(async { workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) }),
            }
        }
        ("tokio-knob", _) => {
            // Knob-sweep pilot (docs/knob-sweep-plan.md): one knob at a time on a fixed baseline.
            // Not a frozen tier: settings come from ARL_KNOBS (same keys as configs/tuned) and are recorded.
            let raw = std::env::var("ARL_KNOBS").unwrap_or_else(|_| { eprintln!("tokio-knob needs ARL_KNOBS"); std::process::exit(2) });
            let settings: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw).unwrap_or_else(|e| { eprintln!("ARL_KNOBS: {e}"); std::process::exit(2) });
            let c = async_runtime_latency::tuned_config::TunedConfig { runtime: "tokio".into(), use_case: "knob".into(), tier: "knob".into(),
                allocator: async_runtime_latency::tuned_rt::linked_allocator().into(), settings: settings.clone(), rationale: "knob sweep".into() };
            let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
            async_runtime_latency::w2::refuse_tokio_missing_flavor(&settings).unwrap_or_else(|e| knob_exit(&e));
            let timerfd = async_runtime_latency::w2::parse_timer(&settings, rt, wl).unwrap_or_else(|e| knob_exit(&e));
            let spinner_us = async_runtime_latency::w2::parse_spinner_us(&settings).unwrap_or_else(|e| knob_exit(&e));
            let driven = tokio_driven(&settings).unwrap_or_else(|e| knob_exit(&e));
            async_runtime_latency::w2::refuse_tokio_spinner_without_driven(spinner_us, driven, &settings).unwrap_or_else(|e| knob_exit(&e));
            async_runtime_latency::w2::refuse_tokio_pin_core(&settings, driven).unwrap_or_else(|e| knob_exit(&e));
            async_runtime_latency::w2::refuse_tokio_spinner_workers(spinner_us, &settings).unwrap_or_else(|e| knob_exit(&e));
            let r = async_runtime_latency::tuned_rt::tokio_runtime(&c, n).unwrap_or_else(|e| knob_exit(&e));
            if let Some(nd) = settings.get("nodelay").and_then(serde_json::Value::as_bool) { wl_lib::NODELAY.store(nd, std::sync::atomic::Ordering::Relaxed); }
            tuned_meta = Some(serde_json::json!({ "knobs": settings, "allocator": async_runtime_latency::tuned_rt::linked_allocator(),
                "position": async_runtime_latency::w2::position_name(driven) }));
            // Owned copies: a worker-driven body is spawned, so it cannot borrow from `a`.
            let (rt_s, wl_s) = (rt.to_string(), wl.to_string());
            let h = match wl {
                "fanout64" => async_runtime_latency::tuned_rt::block_on_driven(&r, driven, async move {
                    let _g = TokioSpinner::start(spinner_us);
                    let _ = wl_lib::fanout_tokio(64, w).await; wl_lib::fanout_tokio(64, m).await
                }),
                "uneven" => { let u = async_runtime_latency::tuned_rt::block_on_driven(&r, driven, async move {
                    let _g = TokioSpinner::start(spinner_us);
                    let _ = wl_lib::uneven_tokio(w).await; wl_lib::uneven_tokio(m).await
                }); cens = Some(u.censored); u.measured }
                "echo64" | "echo4k" => { let size = if wl == "echo64" { 64 } else { 4096 };
                    async_runtime_latency::tuned_rt::block_on_driven(&r, driven, async move {
                        let _g = TokioSpinner::start(spinner_us);
                        wl_lib::echo_tokio(size, w, m).await
                    }) }
                _ => async_runtime_latency::tuned_rt::block_on_driven(&r, driven, async move {
                    let _g = TokioSpinner::start(spinner_us);
                    if timerfd { tokio_timer1ms(w, m).await } else {
                        let (rt, wl) = (rt_s.as_str(), wl_s.as_str());
                        workloads!(tokio_spawn, tokio_detach, tokio::time::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m, SendCell<_>)
                    }
                }),
            };
            if driven {
                if let Some(t) = async_runtime_latency::tuned_rt::last_driven_thread() { tuned_meta.as_mut().unwrap()["measure_thread"] = t.into(); }
            }
            h
        }
        ("smol" | "smol-knob", _) if rt == "smol-knob" || std::env::var_os("ARL_KNOBS").is_some() => {
            let raw = std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into());
            let k: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw).unwrap_or_else(|e| { eprintln!("ARL_KNOBS: {e}"); std::process::exit(2) });
            smol_knobs_ok(&k).unwrap_or_else(|e| knob_exit(&e));
            let timerfd = async_runtime_latency::w2::parse_timer(&k, "smol", wl).unwrap_or_else(|e| knob_exit(&e));
            let spinner_us = async_runtime_latency::w2::parse_spinner_us(&k).unwrap_or_else(|e| knob_exit(&e));
            let local = async_runtime_latency::w2::parse_local_executor(&k, wl).unwrap_or_else(|e| knob_exit(&e));
            let awake = async_runtime_latency::w2::parse_awake(&k, wl).unwrap_or_else(|e| knob_exit(&e));
            if awake == Some(async_runtime_latency::w2::Awake::Op) { knob_exit("awake=op is a compio-knob setting"); }
            if awake.is_some() && !local { knob_exit("awake on smol needs local_executor=true: smol's own executor threads sleep"); }
            tuned_meta = Some(serde_json::json!({ "knobs": k, "allocator": async_runtime_latency::tuned_rt::linked_allocator() }));
            let helper = awake == Some(async_runtime_latency::w2::Awake::Helper);
            smol_env(if helper { wl_lib::start_smol_reactor } else { wl_lib::start_smol_threads });
            if awake.is_some() {
                let ex = smol::LocalExecutor::new();
                let body = smol_local_body(&ex, wl, w, m);
                if helper { async_runtime_latency::awake::smol_helper(&ex, body, || {}) } else { async_runtime_latency::awake::smol(&ex, body, || {}) }
            } else if local {
                smol::block_on(smol_local(wl, w, m))
            } else if wl == "uneven" {
                let u = smol::block_on(smol_with_spinner(spinner_us, async {
                    let _ = wl_lib::uneven_smol(w).await;
                    wl_lib::uneven_smol(m).await
                }));
                cens = Some(u.censored);
                u.measured
            } else {
                smol::block_on(smol_with_spinner(spinner_us, async {
                    if timerfd { smol_timer1ms(w, m).await } else { smol_workloads(wl, w, m).await }
                }))
            }
        }
        ("smol", _) => smol::block_on(async { workloads!(smol_spawn, smol_detach, smol::Timer::after, smol::net::TcpListener, smol::net::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) }),
        ("ours", _) => {
            // v1 has no I/O driver yet (spec B5: I/O is a later PR). The echo arm
            // still has to type-check, so it gets tokio types but is refused first.
            if wl.starts_with("echo") || wl == "fanout64" || wl == "uneven" { eprintln!("runtime ours: {wl} not supported yet (no I/O driver)"); std::process::exit(2); }
            // Latency item 6: never core 0 (it usually takes IRQs); default 1, matching run_matrix's PIN.
            let core: usize = std::env::var("OURS_CORE").ok().map(|c| c.parse().expect("OURS_CORE must be a core index")).unwrap_or(1);
            if core == 0 { eprintln!("runtime ours: OURS_CORE=0 refused (IRQ core); use the PIN core"); std::process::exit(2); }
            let r = tpc::Runtime::new(tpc::Config { core: Some(core), ..tpc::Config::default() });
            eprintln!("runtime ours: pin = {:?}", r.pin());
            if r.pin() != tpc::Pin::Pinned(core) { eprintln!("runtime ours: pinning to core {core} failed ({:?}); refusing to measure", r.pin()); std::process::exit(2); }
            r.block_on(async { workloads!(ours_spawn, ours_detach, tpc::sleep, tokio::net::TcpListener, tokio::net::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) })
        }
        #[cfg(feature = "rt2")]
        ("rt2", _) => {
            if matches!(wl, "fanout64" | "uneven") {
                eprintln!("runtime rt2: {wl} not supported yet");
                std::process::exit(2);
            }
            let raw = std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into());
            let k: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&raw).unwrap_or_else(|e| { eprintln!("ARL_KNOBS: {e}"); std::process::exit(2) });
            let cfg = async_runtime_latency::rt2::config_from_knobs(&k).unwrap_or_else(|e| { eprintln!("rt2 refused: {e}"); std::process::exit(2) });
            tuned_meta = Some(serde_json::json!({ "knobs": k, "allocator": async_runtime_latency::tuned_rt::linked_allocator() }));
            let r = async_runtime_latency::rt2::Runtime::try_with_config(cfg).unwrap_or_else(|e| { eprintln!("rt2 refused: {e}"); std::process::exit(2) });
            let h = r.block_on(async { workloads!(rt2_spawn, rt2_detach, async_runtime_latency::rt2::sleep, async_runtime_latency::rt2::TcpListener, async_runtime_latency::rt2::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) });
            async_runtime_latency::x_wake::PARKS.store(r.parks(), std::sync::atomic::Ordering::Relaxed);
            h
        }
        ("mini", _) => {
            // Staged own runtime (docs/mini-runtime.md): MINI_STEP selects the cumulative design.
            use async_runtime_latency::mini;
            let step: u8 = std::env::var("MINI_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or_else(|| { eprintln!("mini needs MINI_STEP"); std::process::exit(2) });
            let core: usize = std::env::var("MINI_CORE").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
            let r = mini::Runtime::new(mini::Config::step(step, core));
            let h = r.block_on(async { workloads!(mini_spawn, mini_detach, mini::sleep, mini::TcpListener, mini::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) });
            tuned_meta = Some(serde_json::json!({ "mini_step": step, "mini_config": format!("{:?}", r.config()), "mini_stats": format!("{:?}", r.stats()) }));
            h
        }
        ("floor", wl) => {
            // Control, not a runtime: pin like ours, then time the harness floor.
            if !async_runtime_latency::floor::supported(wl) {
                eprintln!("floor: unknown workload {wl}");
                std::process::exit(2);
            }
            if wl == "wake" {
                NOTIFIER_THREADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            async_runtime_latency::floor::pin_from_env();
            async_runtime_latency::floor::run(wl, w, m).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(2);
            })
        }
        #[cfg(feature = "mini-knob")]
        ("mini-knob", _) => {
            // Copy of mini with each mechanism as its own switch (ARL_KNOBS, docs/mini-runtime.md).
            use async_runtime_latency::mini_knob;
            let raw = std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into());
            let cfg = mini_knob::Config::knobs(&raw).unwrap_or_else(|e| { eprintln!("mini-knob refused: {e}"); std::process::exit(2) });
            let r = mini_knob::Runtime::try_new(cfg).unwrap_or_else(|e| { eprintln!("mini-knob refused: {e}"); std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 }) });
            let h = r.block_on(async { workloads!(mini_knob_spawn, mini_knob_detach, mini_knob::sleep, mini_knob::TcpListener, mini_knob::TcpStream, rt, wl, w, m, std::cell::RefCell<_>) });
            tuned_meta = Some(serde_json::json!({ "mini_knobs": serde_json::from_str::<serde_json::Value>(&raw).unwrap(), "mini_config": format!("{:?}", r.config()), "mini_stats": format!("{:?}", r.stats()) }));
            h
        }
        ("glommio-knob" | "monoio-knob" | "compio-knob" | "uring-fixed" | "busypoll", _) => {
            let raw = std::env::var("ARL_KNOBS").unwrap_or_else(|_| "{}".into());
            let k: async_runtime_latency::adapters::Knobs = serde_json::from_str(&raw).unwrap_or_else(|e| { eprintln!("ARL_KNOBS: {e}"); std::process::exit(2) });
            let f = match rt { "glommio-knob" => async_runtime_latency::adapters::glommio, "monoio-knob" => async_runtime_latency::adapters::monoio, "compio-knob" => async_runtime_latency::adapters::compio, "uring-fixed" => async_runtime_latency::adapters::uring_fixed, _ => async_runtime_latency::adapters::busypoll };
            // Each adapter charges cpu_ms around its measured loop, after warmup and before teardown.
            let h = f(wl, w, m, &k).unwrap_or_else(|e| { eprintln!("{rt} refused: {e}"); std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 }) });
            let mut meta = serde_json::json!({ "knobs": k, "allocator": async_runtime_latency::tuned_rt::linked_allocator() });
            if let Some(p) = async_runtime_latency::adapters::take_uring_probe() {
                if let Some(e) = p.get("enters_per_rt").cloned() { meta["enters_per_rt"] = e; }
                meta["uring_probe"] = p;
            }
            tuned_meta = Some(meta);
            h
        }
        (other, _) => panic!("unknown runtime {other}"),
    };
    if wl == "wake" { async_runtime_latency::x_wake::owner_done(h.len()); }
    if std::env::var_os("ARL_REPORT_THREADS").is_some() { eprintln!("notifier_threads={}", NOTIFIER_THREADS.load(std::sync::atomic::Ordering::Relaxed)); }
    let mut o = match cens {
        Some(c) => serde_json::to_value(async_runtime_latency::summarize_uneven(rt, wl, &wl_lib::Uneven { measured: h, censored: c })).unwrap(),
        None => serde_json::to_value(async_runtime_latency::summarize(rt, wl, &h)).unwrap(),
    };
    if wl.starts_with("timer") { o["early_wakeups"] = wl_lib::EARLY_WAKEUPS.load(std::sync::atomic::Ordering::Relaxed).into(); }
    if let (Some(serde_json::Value::Object(t)), Some(obj)) = (tuned_meta, o.as_object_mut()) { obj.extend(t); }
    let timerfd_used = o.get("knobs").and_then(|k| k.get("timer")).and_then(|t| t.as_str()) == Some("timerfd");
    if timerfd_used {
        o["timer_source"] = "timerfd".into();
        o["timerfd_reads"] = async_runtime_latency::w2::timerfd_reads().into();
    }
    for (k, v) in async_runtime_latency::t2o::record_fields().into_iter().flatten() { o[k] = v.into(); }
    use std::io::Write as _;
    let text = async_runtime_latency::append_record_fields(&o, &[
        ("timerslack_ns", match timerslack_ns { Some(n) => serde_json::Value::from(n), None => serde_json::Value::Null }),
        ("allocator", serde_json::Value::from(async_runtime_latency::tuned_rt::linked_allocator())),
        ("cpu_ms", serde_json::Value::from(async_runtime_latency::measured_cpu_ms())),
        ("measured_thread_vcsw", serde_json::Value::from(async_runtime_latency::measured_thread_vcsw())),
    ]);
    std::fs::File::create(&a[5]).unwrap().write_all(text.as_bytes()).unwrap();
}


/// Not a setting: the runtime lost, mixed up or never sent something.
fn t2o_exit(e: &str) -> ! {
    eprintln!("tick to order failed: {e}");
    std::process::exit(1);
}

fn knob_exit(e: &str) -> ! {
    eprintln!("knob refused: {e}");
    std::process::exit(if e.starts_with("NOT RUN") { 3 } else { 2 });
}

fn w2_knob_present() -> bool {
    let Ok(raw) = std::env::var("ARL_KNOBS") else { return false; };
    let Ok(k) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&raw) else { return false; };
    k.contains_key("timer") || k.contains_key("spinner_us") || k.contains_key("driven") || k.contains_key("awake")
}

fn tokio_driven(settings: &serde_json::Map<String, serde_json::Value>) -> Result<bool, String> {
    let worker = async_runtime_latency::tuned_rt::worker_driven(settings)?;
    match async_runtime_latency::w2::parse_driven(settings)? {
        None => Ok(worker),
        Some(d) => {
            if settings.contains_key("worker_driven") && worker != d {
                return Err("driven and worker_driven disagree".into());
            }
            if d && settings.get("flavor").and_then(serde_json::Value::as_str) != Some("multi_thread") {
                return Err("driven=true needs flavor=multi_thread".into());
            }
            Ok(d)
        }
    }
}

fn smol_knobs_ok(k: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    for key in k.keys() {
        if !["timer", "spinner_us", "local_executor", "awake"].contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); }
    }
    Ok(())
}

struct TokioSpinner;
impl TokioSpinner {
    fn start(us: u64) -> Self {
        if let Some(s) = async_runtime_latency::w2::activate_spinner(us) {
            tokio::spawn(async move { s.run(tokio::task::yield_now).await; });
        }
        TokioSpinner
    }
}
impl Drop for TokioSpinner { fn drop(&mut self) { async_runtime_latency::w2::deactivate_spinner(); } }

/// Drive the spinner on the same `block_on` thread as the measured body.
/// `smol::spawn` would run it on the global `smol-1` thread and leave this thread parking.
async fn smol_with_spinner<T>(us: u64, body: impl std::future::Future<Output = T>) -> T {
    let Some(s) = async_runtime_latency::w2::activate_spinner(us) else { return body.await; };
    let ex = smol::LocalExecutor::new();
    ex.spawn(async move { s.run(futures_lite::future::yield_now).await; }).detach();
    let v = ex.run(body).await;
    async_runtime_latency::w2::deactivate_spinner();
    v
}

/// `local_executor`: the body and the tasks it spawns share one `LocalExecutor` on the `block_on` thread.
async fn smol_local(wl: &str, w: Duration, m: Duration) -> hdrhistogram::Histogram<u64> {
    let ex = smol::LocalExecutor::new();
    ex.run(smol_local_body(&ex, wl, w, m)).await
}
async fn smol_local_body(ex: &smol::LocalExecutor<'_>, wl: &str, w: Duration, m: Duration) -> hdrhistogram::Histogram<u64> {
    match wl {
        "spawn" => async_runtime_latency::adapters::smol_local_spawn(ex, w, m).await,
        "echo64" | "echo4k" => async_runtime_latency::adapters::smol_local_echo(ex, wl, w, m).await,
        _ => smol_workloads(wl, w, m).await, // the others spawn nothing
    }
}

async fn tokio_timer1ms(w: Duration, m: Duration) -> hdrhistogram::Histogram<u64> {
    #[cfg(target_os = "linux")]
    {
        let raw = async_runtime_latency::w2::timerfd_open().unwrap_or_else(|e| knob_exit(&e));
        // SAFETY: `raw` is an open timerfd that stays open for the lifetime of `fd`.
        let fd = unsafe { tokio::io::unix::AsyncFd::register(raw) }.unwrap_or_else(|e| knob_exit(&format!("timerfd AsyncFd: {e}")));
        let d = Duration::from_millis(1);
        measure(w, m, || async {
            let deadline = async_runtime_latency::w2::tokio_timerfd_sleep(&fd, d).await.unwrap_or_else(|e| knob_exit(&e));
            async_runtime_latency::w2::late_after_deadline(deadline, d)
        }).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (w, m);
        knob_exit("NOT RUN: timer=timerfd is Linux-only");
    }
}

async fn smol_timer1ms(w: Duration, m: Duration) -> hdrhistogram::Histogram<u64> {
    #[cfg(target_os = "linux")]
    {
        let raw = async_runtime_latency::w2::timerfd_open().unwrap_or_else(|e| knob_exit(&e));
        let fd = smol::Async::new(raw).unwrap_or_else(|e| knob_exit(&format!("timerfd Async: {e}")));
        let d = Duration::from_millis(1);
        measure(w, m, || async {
            let deadline = async_runtime_latency::w2::smol_timerfd_sleep(&fd, d).await.unwrap_or_else(|e| knob_exit(&e));
            async_runtime_latency::w2::late_after_deadline(deadline, d)
        }).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (w, m);
        knob_exit("NOT RUN: timer=timerfd is Linux-only");
    }
}

async fn smol_workloads(wl: &str, w: Duration, m: Duration) -> hdrhistogram::Histogram<u64> {
    match wl {
        "echo64" | "echo4k" => {
            let size = if wl == "echo64" { 64 } else { 4096 };
            wl_lib::echo_smol(size, w, m).await
        }
        "fanout64" => {
            let _ = wl_lib::fanout_smol(64, w).await;
            wl_lib::fanout_smol(64, m).await
        }
        "uneven" => unreachable!("uneven is handled by the caller so the censored histogram stays in the record"),
        _ => workloads!(smol_spawn, smol_detach, smol::Timer::after, smol::net::TcpListener, smol::net::TcpStream, "smol", wl, w, m, std::cell::RefCell<_>),
    }
}

/// An ARL_* variable this binary does not read is refused: a trial whose knob is not wired must fail,
/// not measure its own baseline.
fn refuse_unknown_env() {
    const KNOWN: [&str; 18] = ["ARL_KNOBS", "ARL_REPORT_THREADS", "ARL_FORCE_PIN_FAIL", "ARL_SMOL_PIN_CORE", "ARL_SMOL_NODELAY",
        "ARL_SMOL_RCVBUF", "ARL_SMOL_SNDBUF", "ARL_SMOL_BUSY_POLL_US", "ARL_SMOL_QUICKACK", "ARL_TIMERSLACK_NS",
        "ARL_TPUT_SERVER_CPU", "ARL_TPUT_GEN_CPUS", "ARL_TPUT_MODE", "ARL_TPUT_LADDER", "ARL_TPUT_BURST", "ARL_TRIAL", "ARL_T2O_CPU", "ARL_SMOL_HELPERS"];
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy();
        #[cfg(feature = "floor")]
        if matches!(k.as_ref(), "ARL_TPUT_RATE" | "ARL_TPUT_SECS") { continue; }
        if k.starts_with("ARL_") && !KNOWN.contains(&k.as_ref()) { eprintln!("unsupported environment variable {k}"); std::process::exit(2); }
    }
}

/// ARL_SMOL_HELPERS is refused where it would not be used, or not as it reads.
fn smol_helpers_ok(rt: &str) -> Result<(), String> {
    let Some(v) = std::env::var_os("ARL_SMOL_HELPERS") else { return Ok(()) };
    if v != "same" && v != "away" { return Err(format!("ARL_SMOL_HELPERS must be same or away, got {v:?}")); }
    if !matches!(rt, "smol" | "smol-knob") { return Err(format!("ARL_SMOL_HELPERS is a setting of smol, not of {rt}")); }
    if std::env::var_os("ARL_SMOL_PIN_CORE").is_none() { return Err("ARL_SMOL_HELPERS needs ARL_SMOL_PIN_CORE: without a pin there is no core to keep free".into()); }
    Ok(())
}

/// smol has no builder, so its Round 1 knobs come from env vars:
/// ARL_SMOL_PIN_CORE pins the block_on thread only,
/// ARL_SMOL_HELPERS=same|away says where smol's own threads run beside that pin: `away`, also when it is not set, keeps them off the
/// pinned core. `same` starts them on this thread before it is pinned, so they may run there too, as in every run before A25,
/// ARL_SMOL_NODELAY=0 turns Nagle on for both ends of the echo,
/// ARL_SMOL_RCVBUF / SNDBUF / BUSY_POLL_US / QUICKACK set echo client socket options.
/// `start_threads` starts the threads of smol that the run uses.
fn smol_env(start_threads: fn()) {
    if let Ok(c) = std::env::var("ARL_SMOL_PIN_CORE") {
        let id: usize = c.parse().unwrap_or_else(|_| { eprintln!("ARL_SMOL_PIN_CORE: bad core {c}"); std::process::exit(2) });
        if std::env::var("ARL_SMOL_HELPERS").as_deref() == Ok("same") {
            start_threads();
        } else {
            async_runtime_latency::placement::start_off_cpu(id, start_threads).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(2) });
        }
        if !core_affinity::set_for_current(core_affinity::CoreId { id }) { eprintln!("could not pin to core {id}"); std::process::exit(2) }
    }
    match std::env::var("ARL_SMOL_NODELAY").as_deref() {
        Ok("0") => wl_lib::NODELAY.store(false, std::sync::atomic::Ordering::Relaxed),
        Ok("1") | Err(_) => {}
        Ok(v) => { eprintln!("ARL_SMOL_NODELAY must be 0 or 1, got {v}"); std::process::exit(2) }
    }
    for (var, slot) in [("ARL_SMOL_RCVBUF", &wl_lib::SMOL_RCVBUF), ("ARL_SMOL_SNDBUF", &wl_lib::SMOL_SNDBUF), ("ARL_SMOL_BUSY_POLL_US", &wl_lib::SMOL_BUSY_POLL_US)] {
        if let Ok(v) = std::env::var(var) {
            let n: i32 = v.parse().ok().filter(|n| *n > 0).unwrap_or_else(|| { eprintln!("{var}: want a positive integer, got {v}"); std::process::exit(2) });
            slot.store(n, std::sync::atomic::Ordering::Relaxed);
        }
    }
    match std::env::var("ARL_SMOL_QUICKACK").as_deref() {
        Ok("1") => wl_lib::SMOL_QUICKACK.store(true, std::sync::atomic::Ordering::Relaxed),
        Ok("0") | Err(_) => {}
        Ok(v) => { eprintln!("ARL_SMOL_QUICKACK must be 0 or 1, got {v}"); std::process::exit(2) }
    }
}

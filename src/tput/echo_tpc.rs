//! Echo servers for thread-per-core runtimes: monoio, glommio, and compio.
//!
//! Linux only. One thread, affinity set to `spec.core` before the runtime is
//! built, one task per connection, one receive and one send per message,
//! `TCP_NODELAY` on. Knobs follow `src/adapters.rs`.
use super::{ServerHandle, ServerSpec, StartError};

/// Start the echo server for `spec.runtime`.
pub fn start(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = spec;
        Err(StartError::NotBuilt)
    }
    #[cfg(target_os = "linux")]
    {
        linux::start(spec)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{ServerHandle, ServerSpec, StartError};
    use crate::adapters::Knobs;
    use serde_json::Value;
    use std::net::{SocketAddr, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    pub fn start(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
        if spec.msg_bytes == 0 {
            return Err(io_msg("msg_bytes must be above 0"));
        }
        match spec.runtime.as_str() {
            "monoio" => start_monoio(spec),
            "glommio" => start_glommio(spec),
            "compio" => start_compio(spec),
            #[cfg(feature = "floor")]
            "monoio-buffered" => start_monoio(spec),
            #[cfg(feature = "floor")]
            "glommio-buffered" => start_glommio(spec),
            #[cfg(feature = "floor")]
            "compio-buffered" => start_compio(spec),
            other => Err(io_msg(format!("unknown runtime {other}"))),
        }
    }

    fn io_msg(msg: impl Into<String>) -> StartError {
        StartError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            msg.into(),
        ))
    }

    fn num(k: &Knobs, n: &str) -> Option<u64> {
        k.get(n).and_then(Value::as_u64)
    }

    fn flag(k: &Knobs, n: &str) -> bool {
        k.get(n).and_then(Value::as_bool).unwrap_or(false)
    }

    fn nodelay(k: &Knobs) -> bool {
        k.get("nodelay").and_then(Value::as_bool).unwrap_or(true)
    }

    fn check(k: &Knobs, allowed: &[&str]) -> Result<(), StartError> {
        for (key, v) in k {
            if !allowed.contains(&key.as_str()) {
                return Err(io_msg(format!("unsupported setting {key}")));
            }
            let ok = match key.as_str() {
                "driver" | "timer" => v.is_string(),
                "nodelay" | "coop_taskrun" | "defer_taskrun" | "single_issuer" => v.is_boolean(),
                "spinner_us" => v.is_u64() || v.as_str() == Some("forever"),
                _ => v.is_u64(),
            };
            if !ok {
                return Err(io_msg(format!("unsupported value {key}={v}")));
            }
        }
        Ok(())
    }

    fn pin_thread(core: Option<usize>) -> Result<(), StartError> {
        let Some(c) = core else {
            return Ok(());
        };
        if core_affinity::set_for_current(core_affinity::CoreId { id: c }) {
            Ok(())
        } else {
            Err(io_msg(format!("could not pin to core {c}")))
        }
    }

    /// The connection that ends the wait of a stopped server. It ends with a reset, so whichever side closes first, no
    /// socket of the server stays behind in TIME_WAIT. It would hold the port: compio and glommio listen without
    /// `SO_REUSEADDR`.
    fn wake_accept(addr: SocketAddr) -> Option<TcpStream> {
        let s = TcpStream::connect_timeout(&addr, Duration::from_millis(200)).ok()?;
        let now = libc::linger { l_onoff: 1, l_linger: 0 };
        // SAFETY: valid fd, pointer to a live `linger` of the declared size.
        unsafe {
            libc::setsockopt(
                std::os::fd::AsRawFd::as_raw_fd(&s),
                libc::SOL_SOCKET,
                libc::SO_LINGER,
                &now as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::linger>() as libc::socklen_t,
            )
        };
        Some(s)
    }

    fn finish_start(
        rx: mpsc::Receiver<Result<SocketAddr, std::io::Error>>,
        thread: thread::JoinHandle<()>,
        stop_flag: Arc<AtomicBool>,
    ) -> Result<ServerHandle, StartError> {
        match rx.recv() {
            Ok(Ok(addr)) => {
                let stop = Box::new(move || {
                    stop_flag.store(true, Ordering::SeqCst);
                    drop(wake_accept(addr));
                });
                Ok(ServerHandle::new(addr, stop, Some(thread)))
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(StartError::Io(e))
            }
            Err(_) => {
                let _ = thread.join();
                Err(io_msg("server thread exited before listen"))
            }
        }
    }

    fn spawn_server<F>(body: F) -> Result<ServerHandle, StartError>
    where
        F: FnOnce(Arc<AtomicBool>, mpsc::Sender<Result<SocketAddr, std::io::Error>>)
            + Send
            + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let flag = stop_flag.clone();
        let thread = thread::Builder::new()
            .name("echo-tpc".into())
            .spawn(move || body(flag, tx))
            .map_err(StartError::Io)?;
        finish_start(rx, thread, stop_flag)
    }

    fn start_monoio(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
        let k = spec.knobs.clone();
        check(
            &k,
            &[
                "pin_core",
                "driver",
                "entries",
                "nodelay",
                "sqpoll_idle_ms",
                "sq_thread_cpu",
                "coop_taskrun",
                "defer_taskrun",
                "timer",
                "single_issuer",
                "cq_entries",
                "spinner_us",
            ],
        )?;
        let spinner_us = crate::w2::parse_spinner_us(&k).map_err(io_msg)?;
        let tfd = match k.get("timer").and_then(Value::as_str) {
            None | Some("builtin") => false,
            Some("timerfd") => true,
            Some(t) => return Err(io_msg(format!("unknown timer {t}"))),
        };
        crate::w2::refuse_monoio_spinner_on_builtin_timer(spinner_us, "echo64", tfd)
            .map_err(io_msg)?;
        crate::w2::refuse_never_ending_spinner("monoio-knob", spinner_us).map_err(io_msg)?;
        crate::w2::refuse_spinner_past_interval("monoio-knob", spinner_us, "echo64")
            .map_err(io_msg)?;
        let nd = nodelay(&k);
        let core = spec.core;
        let msg_bytes = spec.msg_bytes;
        let driver = k
            .get("driver")
            .and_then(Value::as_str)
            .unwrap_or("uring")
            .to_string();
        #[cfg(feature = "floor")]
        let joined = spec.runtime == "monoio-buffered";
        // The server with a buffer runs on epoll only, where monoio reached its best throughput.
        #[cfg(feature = "floor")]
        let driver = match (joined, k.contains_key("driver")) {
            (true, true) if driver != "legacy" => return Err(io_msg(format!("monoio-buffered has no driver {driver}, only legacy"))),
            (true, _) => "legacy".to_string(),
            (false, _) => driver,
        };
        spawn_server(move |stop, ready| {
            #[cfg(feature = "floor")]
            crate::tput::buffered::JOINED.set(joined);
            if let Err(e) = pin_thread(core) {
                let _ = ready.send(Err(std::io::Error::other(e.to_string())));
                return;
            }
            match driver.as_str() {
                "uring" => run_monoio_uring(&k, msg_bytes, nd, spinner_us, stop, ready),
                "legacy" => {
                    for x in [
                        "entries",
                        "sqpoll_idle_ms",
                        "sq_thread_cpu",
                        "coop_taskrun",
                        "defer_taskrun",
                        "timer",
                        "single_issuer",
                        "cq_entries",
                    ] {
                        if k.contains_key(x) {
                            let _ = ready.send(Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidInput,
                                format!("{x} applies only to driver=uring"),
                            )));
                            return;
                        }
                    }
                    run_monoio_legacy(msg_bytes, nd, spinner_us, stop, ready);
                }
                d => {
                    let _ = ready.send(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("unknown monoio driver {d}"),
                    )));
                }
            }
        })
    }

    fn run_monoio_uring(
        k: &Knobs,
        msg_bytes: usize,
        nd: bool,
        spinner_us: u64,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<SocketAddr, std::io::Error>>,
    ) {
        let mut urb = io_uring::IoUring::builder();
        if num(k, "sqpoll_idle_ms").is_some() && flag(k, "defer_taskrun") {
            let _ = ready.send(Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "defer_taskrun cannot be combined with sqpoll_idle_ms",
            )));
            return;
        }
        if num(k, "sqpoll_idle_ms").is_some() && flag(k, "coop_taskrun") {
            let _ = ready.send(Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "coop_taskrun cannot be combined with sqpoll_idle_ms",
            )));
            return;
        }
        if k.contains_key("sq_thread_cpu") && num(k, "sqpoll_idle_ms").is_none() {
            let _ = ready.send(Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "sq_thread_cpu needs sqpoll_idle_ms",
            )));
            return;
        }
        if let Some(i) = num(k, "sqpoll_idle_ms") {
            match u32::try_from(i) {
                Ok(v) => {
                    urb.setup_sqpoll(v);
                }
                Err(_) => {
                    let _ = ready.send(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("sqpoll_idle_ms {i} exceeds u32"),
                    )));
                    return;
                }
            }
        }
        if let Some(cpu) = num(k, "sq_thread_cpu") {
            match u32::try_from(cpu) {
                Ok(v) => {
                    urb.setup_sqpoll_cpu(v);
                }
                Err(_) => {
                    let _ = ready.send(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("sq_thread_cpu {cpu} exceeds u32"),
                    )));
                    return;
                }
            }
        }
        if flag(k, "coop_taskrun") {
            urb.setup_coop_taskrun();
        }
        if flag(k, "defer_taskrun") {
            urb.setup_single_issuer();
            urb.setup_defer_taskrun();
        }
        if flag(k, "single_issuer") {
            urb.setup_single_issuer();
        }
        if let Some(c) = num(k, "cq_entries") {
            match u32::try_from(c) {
                Ok(v) => {
                    urb.setup_cqsize(v);
                }
                Err(_) => {
                    let _ = ready.send(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("cq_entries {c} exceeds u32"),
                    )));
                    return;
                }
            }
        }
        let mut b = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().uring_builder(urb);
        if let Some(e) = num(k, "entries") {
            match u32::try_from(e) {
                Ok(v) => b = b.with_entries(v),
                Err(_) => {
                    let _ = ready.send(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("entries {e} exceeds u32"),
                    )));
                    return;
                }
            }
        }
        match b.enable_timer().build() {
            Ok(mut rt) => rt.block_on(monoio_accept_loop(msg_bytes, nd, spinner_us, stop, ready)),
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        }
    }

    fn run_monoio_legacy(
        msg_bytes: usize,
        nd: bool,
        spinner_us: u64,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<SocketAddr, std::io::Error>>,
    ) {
        match monoio::RuntimeBuilder::<monoio::LegacyDriver>::new()
            .enable_timer()
            .build()
        {
            Ok(mut rt) => rt.block_on(monoio_accept_loop(msg_bytes, nd, spinner_us, stop, ready)),
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        }
    }

    async fn monoio_accept_loop(
        msg_bytes: usize,
        nd: bool,
        spinner_us: u64,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<SocketAddr, std::io::Error>>,
    ) {
        use monoio::io::{AsyncReadRentExt, AsyncWriteRentExt};
        let spin = crate::w2::activate_spinner(spinner_us);
        if let Some(s) = spin.clone() {
            drop(monoio::spawn(async move {
                s.run(crate::w2::yield_once).await;
            }));
        }
        let listener = match monoio::net::TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => {
                let _ = ready.send(Err(e));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let addr = match listener.local_addr() {
            Ok(a) => a,
            Err(e) => {
                let _ = ready.send(Err(e));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let _ = ready.send(Ok(addr));
        while !stop.load(Ordering::SeqCst) {
            let (mut stream, _) = match listener.accept().await {
                Ok(x) => x,
                Err(_) => continue,
            };
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let _ = stream.set_nodelay(nd);
            #[cfg(feature = "floor")]
            if crate::tput::buffered::JOINED.get() {
                drop(monoio::spawn(crate::tput::buffered::echo_monoio(stream, msg_bytes)));
                continue;
            }
            drop(monoio::spawn(async move {
                let mut buf = vec![0u8; msg_bytes];
                loop {
                    let (r, b) = stream.read_exact(buf).await;
                    buf = b;
                    if r.is_err() {
                        break;
                    }
                    let (r, b) = stream.write_all(buf).await;
                    buf = b;
                    if r.is_err() {
                        break;
                    }
                }
            }));
        }
        drop(listener);
        crate::w2::deactivate_spinner();
    }

    /// The settings of a glommio trial on its builder. A function of its own, so that a test can read them back.
    fn glommio_builder(k: &Knobs, core: Option<usize>) -> std::io::Result<glommio::LocalExecutorBuilder> {
        use glommio::{LocalExecutorBuilder, Placement};
        let place = match (num(k, "pin_core"), core) {
            (Some(c), _) => Placement::Fixed(c as usize),
            (None, Some(c)) => Placement::Fixed(c),
            (None, None) => Placement::Unbound,
        };
        let mut b = LocalExecutorBuilder::new(place);
        if let Some(us) = num(k, "spin_before_park_us") {
            b = b.spin_before_park(Duration::from_micros(us));
        }
        if let Some(d) = num(k, "ring_depth") {
            if d == 0 {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "ring_depth must be above 0"));
            }
            b = b.ring_depth(d as usize);
        }
        if let Some(kb) = num(k, "io_memory_kb") {
            b = b.io_memory(kb as usize * 1024);
        }
        if let Some(us) = num(k, "preempt_timer_us") {
            b = b.preempt_timer(Duration::from_micros(us));
        }
        Ok(b)
    }

    fn start_glommio(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
        let k = spec.knobs.clone();
        check(
            &k,
            &[
                "pin_core",
                "spin_before_park_us",
                "nodelay",
                "ring_depth",
                "io_memory_kb",
                "preempt_timer_us",
                "spinner_us",
            ],
        )?;
        let spinner_us = crate::w2::parse_spinner_us(&k).map_err(io_msg)?;
        crate::w2::refuse_glommio_spinner_on_wake(spinner_us, "echo64").map_err(io_msg)?;
        crate::w2::refuse_never_ending_spinner("glommio-knob", spinner_us).map_err(io_msg)?;
        crate::w2::refuse_spinner_past_interval("glommio-knob", spinner_us, "echo64")
            .map_err(io_msg)?;
        let nd = nodelay(&k);
        let core = spec.core;
        let msg_bytes = spec.msg_bytes;
        #[cfg(feature = "floor")]
        let joined = spec.runtime == "glommio-buffered";
        spawn_server(move |stop, ready| {
            #[cfg(feature = "floor")]
            crate::tput::buffered::JOINED.set(joined);
            if let Err(e) = pin_thread(core) {
                let _ = ready.send(Err(std::io::Error::other(e.to_string())));
                return;
            }
            let b = match glommio_builder(&k, core) {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            match b.make() {
                Ok(ex) => {
                    ex.run(glommio_accept_loop(msg_bytes, nd, spinner_us, stop, ready));
                }
                Err(e) => {
                    let _ = ready.send(Err(std::io::Error::from(e)));
                }
            }
        })
    }

    async fn glommio_accept_loop(
        msg_bytes: usize,
        nd: bool,
        spinner_us: u64,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<SocketAddr, std::io::Error>>,
    ) {
        use futures_lite::{AsyncReadExt, AsyncWriteExt};
        let spin = crate::w2::activate_spinner(spinner_us);
        if let Some(s) = spin.clone() {
            glommio::spawn_local(async move {
                s.run(futures_lite::future::yield_now).await;
            })
            .detach();
        }
        let listener = match glommio::net::TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => {
                let _ = ready.send(Err(std::io::Error::from(e)));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let addr = match listener.local_addr() {
            Ok(a) => a,
            Err(e) => {
                let _ = ready.send(Err(std::io::Error::from(e)));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let _ = ready.send(Ok(addr));
        while !stop.load(Ordering::SeqCst) {
            let mut stream = match listener.accept().await {
                Ok(s) => s,
                Err(_) => continue,
            };
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let _ = stream.set_nodelay(nd);
            #[cfg(feature = "floor")]
            if crate::tput::buffered::JOINED.get() {
                glommio::spawn_local(crate::tput::buffered::echo(stream, msg_bytes)).detach();
                continue;
            }
            glommio::spawn_local(async move {
                let mut buf = vec![0u8; msg_bytes];
                while stream.read_exact(&mut buf).await.is_ok() {
                    if stream.write_all(&buf).await.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        drop(listener);
        crate::w2::deactivate_spinner();
    }

    /// The settings of a compio trial on its builder. A function of its own, so that a test can read them back.
    fn compio_builder(k: &Knobs) -> std::io::Result<compio::runtime::RuntimeBuilder> {
        let over = |name: &str, v: u64| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{name} {v} exceeds u32"));
        let mut b = compio::runtime::RuntimeBuilder::new();
        if let Some(e) = num(k, "event_interval") {
            b.event_interval(e as usize);
        }
        let mut p = compio::driver::ProactorBuilder::new();
        if let Some(i) = num(k, "sqpoll_idle_ms") {
            u32::try_from(i).map_err(|_| over("sqpoll_idle_ms", i))?;
            p.sqpoll_idle(Duration::from_millis(i));
        }
        if let Some(e) = num(k, "entries") {
            p.capacity(u32::try_from(e).map_err(|_| over("entries", e))?);
        }
        if let Some(t) = num(k, "thread_pool_limit") {
            p.thread_pool_limit(t as usize);
        }
        b.with_proactor(p);
        Ok(b)
    }

    fn start_compio(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
        let k = spec.knobs.clone();
        check(
            &k,
            &[
                "pin_core",
                "event_interval",
                "nodelay",
                "sqpoll_idle_ms",
                "entries",
                "thread_pool_limit",
                "spinner_us",
            ],
        )?;
        let spinner_us = crate::w2::parse_spinner_us(&k).map_err(io_msg)?;
        let nd = nodelay(&k);
        let core = spec.core;
        let msg_bytes = spec.msg_bytes;
        #[cfg(feature = "floor")]
        let joined = spec.runtime == "compio-buffered";
        spawn_server(move |stop, ready| {
            #[cfg(feature = "floor")]
            crate::tput::buffered::JOINED.set(joined);
            if let Err(e) = pin_thread(core) {
                let _ = ready.send(Err(std::io::Error::other(e.to_string())));
                return;
            }
            let b = match compio_builder(&k) {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            match b.build() {
                Ok(rt) => {
                    rt.block_on(compio_accept_loop(msg_bytes, nd, spinner_us, stop, ready));
                }
                Err(e) => {
                    let _ = ready.send(Err(e));
                }
            }
        })
    }

    async fn compio_accept_loop(
        msg_bytes: usize,
        nd: bool,
        spinner_us: u64,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<SocketAddr, std::io::Error>>,
    ) {
        use compio::io::{AsyncReadExt, AsyncWriteExt};
        let spin = crate::w2::activate_spinner(spinner_us);
        if let Some(s) = spin.clone() {
            compio::runtime::spawn(async move {
                s.run(crate::w2::yield_once).await;
            })
            .detach();
        }
        let listener = match compio::net::TcpListener::bind("127.0.0.1:0").await {
            Ok(l) => l,
            Err(e) => {
                let _ = ready.send(Err(e));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let addr = match listener.local_addr() {
            Ok(a) => a,
            Err(e) => {
                let _ = ready.send(Err(e));
                crate::w2::deactivate_spinner();
                return;
            }
        };
        let _ = ready.send(Ok(addr));
        while !stop.load(Ordering::SeqCst) {
            let (mut stream, _) = match listener.accept().await {
                Ok(x) => x,
                Err(_) => continue,
            };
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let _ = set_nodelay_fd(&stream, nd);
            #[cfg(feature = "floor")]
            if crate::tput::buffered::JOINED.get() {
                compio::runtime::spawn(crate::tput::buffered::echo_compio(stream, msg_bytes)).detach();
                continue;
            }
            compio::runtime::spawn(async move {
                let mut buf = vec![0u8; msg_bytes];
                loop {
                    let compio::BufResult(r, b) = stream.read_exact(buf).await;
                    buf = b;
                    if r.is_err() {
                        break;
                    }
                    let compio::BufResult(r, b) = stream.write_all(buf).await;
                    buf = b;
                    if r.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        drop(listener);
        crate::w2::deactivate_spinner();
    }

    fn set_nodelay_fd<S: std::os::fd::AsRawFd>(s: &S, nd: bool) -> Result<(), String> {
        let v: libc::c_int = nd as libc::c_int;
        // SAFETY: valid fd, pointer to a live c_int of the declared size.
        let r = unsafe {
            libc::setsockopt(
                s.as_raw_fd(),
                libc::IPPROTO_TCP,
                libc::TCP_NODELAY,
                &v as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if r != 0 {
            Err(format!("TCP_NODELAY: {}", std::io::Error::last_os_error()))
        } else {
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn knobs(s: &str) -> Knobs {
            serde_json::from_str(s).unwrap()
        }

        /// The server's side closes first when the thread that stops it is held up after its connect.
        #[test]
        fn the_connection_that_stops_a_server_never_holds_its_port() {
            for server_first in [true, false] {
                let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                let off: libc::c_int = 0;
                // As compio listens. SAFETY: valid fd, pointer to a live c_int of the declared size.
                let r = unsafe {
                    libc::setsockopt(
                        std::os::fd::AsRawFd::as_raw_fd(&listener),
                        libc::SOL_SOCKET,
                        libc::SO_REUSEADDR,
                        &off as *const _ as *const libc::c_void,
                        std::mem::size_of::<libc::c_int>() as libc::socklen_t,
                    )
                };
                assert_eq!(r, 0);
                let addr = listener.local_addr().unwrap();
                let client = wake_accept(addr).expect("a connection");
                let server = listener.accept().unwrap().0;
                if server_first {
                    drop(server);
                    drop(client);
                } else {
                    drop(client);
                    drop(server);
                }
                drop(listener);
                if let Err(e) = std::net::TcpListener::bind(addr) {
                    panic!("server first: {server_first}: {e}");
                }
            }
        }

        // The values are those of configs/throughput/t1.trials and rounds.trials.
        #[test]
        fn glommio_and_compio_settings_reach_their_builders() {
            let g = |k: &str| format!("{:?}", glommio_builder(&knobs(k), Some(3)).unwrap());
            let set = g(r#"{"pin_core":3,"spin_before_park_us":7}"#);
            assert!(set.contains("placement: Fixed(3)") && set.contains("spin_before_park: Some(7µs)"), "{set}");
            assert!(g("{}").contains("spin_before_park: None"));
            // Without pin_core the server's core is the placement, so glommio keeps the spin (A23).
            for us in [10, 32] {
                let set = g(&format!(r#"{{"spin_before_park_us":{us}}}"#));
                assert!(set.contains("placement: Fixed(3)") && set.contains(&format!("spin_before_park: Some({us}µs)")), "{set}");
            }
            assert!(g(r#"{"preempt_timer_us":1000}"#).contains("preempt_timer_duration: 1ms"), "{}", g(r#"{"preempt_timer_us":1000}"#));
            assert!(!g("{}").contains("preempt_timer_duration: 1ms"));
            let c = |k: &str| format!("{:?}", compio_builder(&knobs(k)).unwrap());
            let set = c(r#"{"event_interval":256,"pin_core":3}"#);
            assert!(set.contains("event_interval: 256"), "{set}");
            assert!(!c("{}").contains("event_interval: 256"));
            for n in [1, 153, 512] {
                let set = c(&format!(r#"{{"event_interval":{n}}}"#));
                assert!(set.contains(&format!("event_interval: {n} }}")), "{set}");
            }
        }
    }
}

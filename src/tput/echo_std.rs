//! Echo servers for tokio, smol, the own runtimes mini-knob and rt2, and the null server.
//!
//! Each server runs on its own thread. That thread pins itself to `spec.core` before the runtime is
//! built, so worker, pool and reactor threads inherit the same mask. One task (or, for `null`, one
//! epoll loop) echoes each connection: read bytes, write the same bytes. `TCP_NODELAY` is on unless
//! the `nodelay` knob says otherwise.
#[cfg(feature = "floor")]
use super::buffered::{self, FLOOR_BUF};
use super::{ServerHandle, ServerSpec, StartError};
use crate::adapters::Knobs;
use std::io;
use std::net::SocketAddr;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Start the echo server for `spec.runtime`.
pub fn start(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    match spec.runtime.as_str() {
        "tokio" => start_tokio(spec),
        "smol" => start_smol(spec),
        "mini-knob" => start_mini_knob(spec),
        "rt2" => start_rt2(spec),
        "null" => start_null(spec),
        #[cfg(feature = "floor")]
        "null-et" => start_floor(spec, false),
        #[cfg(feature = "floor")]
        "null-batch" => start_floor(spec, true),
        #[cfg(feature = "floor")]
        "tokio-buffered" | "tokio-joined" => start_tokio_buffered(spec),
        #[cfg(feature = "floor")]
        "smol-buffered" => start_smol(spec),
        #[cfg(feature = "floor")]
        "rt2-buffered" => start_rt2(spec),
        other => Err(fail(format!("unknown runtime {other}"))),
    }
}

fn fail(msg: impl Into<String>) -> StartError {
    StartError::Io(io::Error::new(io::ErrorKind::InvalidInput, msg.into()))
}

fn nodelay(k: &Knobs) -> Result<bool, StartError> {
    match k.get("nodelay") {
        None => Ok(true),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| fail(format!("unsupported value nodelay={v}"))),
    }
}

fn refuse_unknown(k: &Knobs, allowed: &[&str]) -> Result<(), StartError> {
    for key in k.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(fail(format!("unsupported setting {key}")));
        }
    }
    Ok(())
}

fn pin(core: Option<usize>) -> Result<(), StartError> {
    let Some(id) = core else {
        return Ok(());
    };
    if !core_affinity::set_for_current(core_affinity::CoreId { id }) {
        return Err(fail(format!("could not pin the server thread to core {id}")));
    }
    // Pool threads that outlive a previous runtime (smol, async-io) keep the mask they started
    // with. Re-apply this server's core so every runtime thread stays confined.
    pin_live_runtime_threads(id).map_err(StartError::Io)
}

#[cfg(target_os = "linux")]
fn pin_live_runtime_threads(core: usize) -> io::Result<()> {
    if core >= libc::CPU_SETSIZE as usize {
        return Err(io::Error::other(format!("no core {core}")));
    }
    for e in std::fs::read_dir("/proc/self/task")?.flatten() {
        let tid: i32 = match e.file_name().to_string_lossy().parse() {
            Ok(t) => t,
            Err(_) => continue,
        };
        let status = std::fs::read_to_string(e.path().join("status")).unwrap_or_default();
        let name = status
            .lines()
            .find_map(|l| l.strip_prefix("Name:"))
            .unwrap_or("")
            .trim();
        if !(name.starts_with("smol-") || name == "async-io" || name.starts_with("tokio-")) {
            continue;
        }
        // SAFETY: cpu_set_t is a plain bit mask; zero then CPU_SET fills it; tid is a thread of this process.
        let r = unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_SET(core, &mut set);
            libc::sched_setaffinity(tid, std::mem::size_of::<libc::cpu_set_t>(), &set)
        };
        let e = io::Error::last_os_error();
        // ESRCH: the thread ended meanwhile. Any other failure would leave a runtime thread on a generator core.
        if r != 0 && e.raw_os_error() != Some(libc::ESRCH) {
            return Err(io::Error::other(format!("could not pin the runtime thread {name} to core {core}: {e}")));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn pin_live_runtime_threads(_core: usize) -> io::Result<()> {
    Ok(())
}

fn spawn_server(
    name: &str,
    core: Option<usize>,
    body: impl FnOnce(mpsc::Sender<Result<SocketAddr, StartError>>) + Send + 'static,
) -> Result<(SocketAddr, JoinHandle<()>), StartError> {
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            if let Err(e) = pin(core) {
                let _ = tx.send(Err(e));
                return;
            }
            body(tx);
        })
        .map_err(StartError::from)?;
    match rx.recv() {
        Ok(Ok(addr)) => Ok((addr, thread)),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            let _ = thread.join();
            Err(fail("server thread exited before it was ready"))
        }
    }
}

fn tokio_runtime(knobs: &Knobs) -> Result<tokio::runtime::Runtime, StartError> {
    let mut settings = knobs.clone();
    settings.remove("nodelay");
    settings.remove("pin_core");
    // `pinned` would spread workers off `spec.core`. Confinement is the server core.
    if settings.contains_key("pinned") || settings.contains_key("pinned_cores") {
        return Err(fail(
            "pinned/pinned_cores would move tokio workers off the server core",
        ));
    }
    if settings.is_empty() {
        return tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(StartError::from);
    }
    if !settings.contains_key("flavor") {
        return Err(fail("tokio knobs need flavor"));
    }
    // The latency harness applies these around its own measuring future. This server has none, so they would do nothing here.
    for k in ["driven", "worker_driven", "spinner_us", "timer", "cfg"] {
        if settings.contains_key(k) {
            return Err(fail(format!("unsupported setting {k}: the tokio echo server does not apply it")));
        }
    }
    let n = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let c = crate::tuned_config::TunedConfig {
        runtime: "tokio".into(),
        use_case: "knob".into(),
        tier: "knob".into(),
        allocator: crate::tuned_rt::linked_allocator().into(),
        settings,
        rationale: "tput echo".into(),
    };
    crate::tuned_rt::tokio_runtime(&c, n).map_err(fail)
}

fn start_tokio(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    let nd = nodelay(&spec.knobs)?;
    let knobs = spec.knobs.clone();
    let size = spec.msg_bytes.max(1);
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let stop_tx = Arc::new(Mutex::new(Some(stop_tx)));
    let (addr, thread) = spawn_server("tput-tokio", spec.core, move |ready| {
        let rt = match tokio_runtime(&knobs) {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        rt.block_on(async move {
            let listener = match tokio::net::TcpListener::bind("127.0.0.1:0").await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            let addr = match listener.local_addr() {
                Ok(a) => a,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            if ready.send(Ok(addr)).is_err() {
                return;
            }
            let mut stop_rx = stop_rx;
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    acc = listener.accept() => {
                        let Ok((mut s, _)) = acc else { continue };
                        tokio::spawn(async move {
                            use tokio::io::{AsyncReadExt, AsyncWriteExt};
                            let _ = s.set_nodelay(nd);
                            let mut b = vec![0u8; size];
                            loop {
                                if s.read_exact(&mut b).await.is_err() { break; }
                                if s.write_all(&b).await.is_err() { break; }
                            }
                        });
                    }
                }
            }
        });
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            if let Some(tx) = stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = tx.send(());
            }
        }),
        Some(thread),
    ))
}

fn start_smol(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    refuse_unknown(&spec.knobs, &["nodelay", "pin_core"])?;
    let nd = nodelay(&spec.knobs)?;
    let size = spec.msg_bytes.max(1);
    #[cfg(feature = "floor")]
    let joined = spec.runtime == "smol-buffered";
    let stop = Arc::new(event_listener::Event::new());
    let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    let stopped2 = stopped.clone();
    let (addr, thread) = spawn_server("tput-smol", spec.core, move |ready| {
        smol::block_on(async move {
            let listener = match smol::net::TcpListener::bind("127.0.0.1:0").await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            let addr = match listener.local_addr() {
                Ok(a) => a,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            if ready.send(Ok(addr)).is_err() {
                return;
            }
            loop {
                // Listen first, then look at the flag: a stop between the two is seen by one of them.
                let stop_seen = stop.listen();
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                enum Ev {
                    Acc(io::Result<(smol::net::TcpStream, SocketAddr)>),
                    Stop,
                }
                let ev = futures_lite::future::or(
                    async { Ev::Acc(listener.accept().await) },
                    async {
                        stop_seen.await;
                        Ev::Stop
                    },
                )
                .await;
                match ev {
                    Ev::Stop => break,
                    Ev::Acc(Ok((mut s, _))) => {
                        if stopped.load(std::sync::atomic::Ordering::Acquire) {
                            break;
                        }
                        #[cfg(feature = "floor")]
                        if joined {
                            smol::spawn(async move {
                                let _ = s.set_nodelay(nd);
                                buffered::echo(s, size).await;
                            })
                            .detach();
                            continue;
                        }
                        smol::spawn(async move {
                            use futures_lite::{AsyncReadExt, AsyncWriteExt};
                            let _ = s.set_nodelay(nd);
                            let mut b = vec![0u8; size];
                            loop {
                                if s.read_exact(&mut b).await.is_err() {
                                    break;
                                }
                                if s.write_all(&b).await.is_err() {
                                    break;
                                }
                            }
                        })
                        .detach();
                    }
                    Ev::Acc(Err(_)) => continue,
                }
            }
        });
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            stopped2.store(true, std::sync::atomic::Ordering::Release);
            stop2.notify(usize::MAX);
        }),
        Some(thread),
    ))
}

fn start_mini_knob(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    #[cfg(not(feature = "mini-knob"))]
    {
        let _ = spec;
        Err(StartError::NotBuilt)
    }
    #[cfg(feature = "mini-knob")]
    {
        start_mini_knob_built(spec)
    }
}

#[cfg(feature = "mini-knob")]
fn start_mini_knob_built(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    let nd = nodelay(&spec.knobs)?;
    let mut rest = spec.knobs.clone();
    rest.remove("nodelay");
    let raw = serde_json::Value::Object(rest).to_string();
    let cfg = crate::mini_knob::Config::knobs(&raw).map_err(fail)?;
    let size = spec.msg_bytes.max(1);
    let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped2 = stopped.clone();
    let (addr, thread) = spawn_server("tput-mini-knob", spec.core, move |ready| {
        let rt = match crate::mini_knob::Runtime::try_new(cfg) {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready.send(Err(fail(e)));
                return;
            }
        };
        rt.block_on(async move {
            let listener = match crate::mini_knob::TcpListener::bind("127.0.0.1:0").await {
                Ok(l) => l,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            let addr = match listener.local_addr() {
                Ok(a) => a,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            if ready.send(Ok(addr)).is_err() {
                return;
            }
            loop {
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                let Ok((mut s, _)) = listener.accept().await else {
                    continue;
                };
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                drop(crate::mini_knob::spawn(async move {
                    let _ = s.set_nodelay(nd);
                    let mut b = vec![0u8; size];
                    loop {
                        if s.read_exact(&mut b).await.is_err() {
                            break;
                        }
                        if s.write_all(&b).await.is_err() {
                            break;
                        }
                    }
                }));
            }
        });
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            stopped2.store(true, std::sync::atomic::Ordering::Release);
            let _ = std::net::TcpStream::connect(addr);
        }),
        Some(thread),
    ))
}

/// Same accept loop, task per connection and calls as the servers above. What differs is inside `rt2`: see `Config::read_ahead`.
#[cfg(feature = "rt2")]
fn start_rt2(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    use crate::rt2;
    let nd = nodelay(&spec.knobs)?;
    let mut rest = spec.knobs.clone();
    rest.remove("nodelay");
    let cfg = rt2::config_from_knobs(&rest).map_err(fail)?;
    let size = spec.msg_bytes.max(1);
    #[cfg(feature = "floor")]
    let joined = spec.runtime == "rt2-buffered";
    let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped2 = stopped.clone();
    let (addr, thread) = spawn_server("tput-rt2", spec.core, move |ready| {
        let rt = match rt2::Runtime::try_with_config(cfg) {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready.send(Err(fail(e)));
                return;
            }
        };
        rt.block_on(async move {
            let bound = rt2::TcpListener::bind("127.0.0.1:0").await.and_then(|l| Ok((l.local_addr()?, l)));
            let (addr, listener) = match bound {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            if ready.send(Ok(addr)).is_err() {
                return;
            }
            loop {
                let accepted = listener.accept().await;
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                let Ok((mut s, _)) = accepted else { continue };
                #[cfg(feature = "floor")]
                if joined {
                    drop(rt2::spawn(async move {
                        let _ = s.set_nodelay(nd);
                        buffered::echo_rt2(s, size).await;
                    }));
                    continue;
                }
                drop(rt2::spawn(async move {
                    let _ = s.set_nodelay(nd);
                    let mut b = vec![0u8; size];
                    loop {
                        if s.read_exact(&mut b).await.is_err() {
                            break;
                        }
                        if s.write_all(&b).await.is_err() {
                            break;
                        }
                    }
                }));
            }
        });
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            stopped2.store(true, std::sync::atomic::Ordering::Release);
            let _ = std::net::TcpStream::connect(addr);
        }),
        Some(thread),
    ))
}

#[cfg(not(feature = "rt2"))]
fn start_rt2(_spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    Err(StartError::NotBuilt)
}

fn start_null(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    refuse_unknown(&spec.knobs, &["nodelay", "pin_core"])?;
    let nd = nodelay(&spec.knobs)?;
    #[cfg(not(target_os = "linux"))]
    {
        let _ = nd;
        Err(StartError::NotBuilt)
    }
    #[cfg(target_os = "linux")]
    {
        start_null_linux(spec, nd)
    }
}

#[cfg(target_os = "linux")]
fn start_null_linux(spec: &ServerSpec, nd: bool) -> Result<ServerHandle, StartError> {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, RawFd};

    let size = spec.msg_bytes.max(1);
    let stop_fd = Arc::new(Mutex::new(-1i32));
    let stop_fd2 = stop_fd.clone();
    let (addr, thread) = spawn_server("tput-null", spec.core, move |ready| {
        let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => {
                let _ = ready.send(Err(e.into()));
                return;
            }
        };
        if let Err(e) = listener.set_nonblocking(true) {
            let _ = ready.send(Err(e.into()));
            return;
        }
        let addr = match listener.local_addr() {
            Ok(a) => a,
            Err(e) => {
                let _ = ready.send(Err(e.into()));
                return;
            }
        };
        // SAFETY: plain syscalls; fds are closed when this thread leaves the loop.
        let epfd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
        let efd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
        if epfd < 0 || efd < 0 {
            let err = io::Error::last_os_error();
            unsafe {
                if epfd >= 0 {
                    libc::close(epfd);
                }
                if efd >= 0 {
                    libc::close(efd);
                }
            }
            let _ = ready.send(Err(err.into()));
            return;
        }
        *stop_fd.lock().unwrap_or_else(|e| e.into_inner()) = efd;
        let add = |fd: RawFd, events: u32| -> io::Result<()> {
            let mut ev = libc::epoll_event {
                events,
                u64: fd as u64,
            };
            // SAFETY: epfd and fd are live; ev is a live epoll_event.
            if unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        };
        if let Err(e) = add(listener.as_raw_fd(), libc::EPOLLIN as u32)
            .and_then(|_| add(efd, libc::EPOLLIN as u32))
        {
            unsafe {
                libc::close(epfd);
                libc::close(efd);
            }
            let _ = ready.send(Err(e.into()));
            return;
        }
        if ready.send(Ok(addr)).is_err() {
            unsafe {
                libc::close(epfd);
                libc::close(efd);
            }
            return;
        }

        struct Conn {
            sock: std::net::TcpStream,
            pending: Vec<u8>,
            /// Waiting for EPOLLOUT, and not reading meanwhile.
            armed: bool,
        }
        let mut conns: HashMap<RawFd, Conn> = HashMap::new();
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 128];
        let mut tmp = vec![0u8; size];
        let listen_fd = listener.as_raw_fd();

        let set_interest = |fd: RawFd, pending: bool| {
            let mut ev = libc::epoll_event {
                events: if pending { libc::EPOLLOUT as u32 } else { libc::EPOLLIN as u32 | libc::EPOLLRDHUP as u32 },
                u64: fd as u64,
            };
            unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_MOD, fd, &mut ev) };
        };

        'wait: loop {
            // SAFETY: epfd is live; evs is a live buffer of 128 events.
            let n = unsafe { libc::epoll_wait(epfd, evs.as_mut_ptr(), 128, -1) };
            if n < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            for ev in evs.iter().take(n as usize) {
                let fd = ev.u64 as RawFd;
                if fd == efd {
                    break 'wait;
                }
                if fd == listen_fd {
                    loop {
                        match listener.accept() {
                            Ok((s, _)) => {
                                let _ = s.set_nodelay(nd);
                                let _ = s.set_nonblocking(true);
                                let cfd = s.as_raw_fd();
                                if add(
                                    cfd,
                                    libc::EPOLLIN as u32 | libc::EPOLLRDHUP as u32,
                                )
                                .is_ok()
                                {
                                    conns.insert(
                                        cfd,
                                        Conn {
                                            sock: s,
                                            pending: Vec::new(),
                                            armed: false,
                                        },
                                    );
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(_) => break,
                        }
                    }
                    continue;
                }
                let Some(conn) = conns.get_mut(&fd) else {
                    continue;
                };
                let mut close = ev.events & (libc::EPOLLERR as u32 | libc::EPOLLHUP as u32) != 0;
                // One read and one write per message, as the runtimes do: no batching of messages that wait in the socket. Epoll is
                // level-triggered, so what is left wakes us again. Nothing is read while an echo is only partly written.
                if !close && conn.pending.is_empty() {
                    match conn.sock.read(&mut tmp) {
                        Ok(0) => close = true,
                        Ok(k) => conn.pending.extend_from_slice(&tmp[..k]),
                        Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {}
                        Err(_) => close = true,
                    }
                }
                if !close && !conn.pending.is_empty() {
                    let mut off = 0;
                    while off < conn.pending.len() {
                        match conn.sock.write(&conn.pending[off..]) {
                            Ok(0) => {
                                close = true;
                                break;
                            }
                            Ok(k) => off += k,
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(_) => {
                                close = true;
                                break;
                            }
                        }
                    }
                    if off > 0 {
                        conn.pending.drain(..off);
                    }
                }
                if close {
                    conns.remove(&fd);
                } else if conn.armed == conn.pending.is_empty() {
                    conn.armed = !conn.armed;
                    set_interest(fd, conn.armed);
                }
            }
        }
        unsafe {
            libc::close(epfd);
            libc::close(efd);
        }
        *stop_fd.lock().unwrap_or_else(|e| e.into_inner()) = -1;
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            let fd = *stop_fd2.lock().unwrap_or_else(|e| e.into_inner());
            if fd >= 0 {
                let one: u64 = 1;
                // SAFETY: fd is the live eventfd of the null server, or already closed.
                unsafe {
                    libc::eventfd_write(fd, one);
                }
            }
        }),
        Some(thread),
    ))
}

/// tokio with its own buffered reader and writer, and a flush when no whole message is left in the reader: what a user of
/// tokio writes to join replies. The twin of `null-batch`. Everything else is as in `start_tokio`.
/// `tokio-joined` is the same server with the loop of the other runtimes, `buffered.rs`, on each connection.
#[cfg(feature = "floor")]
fn start_tokio_buffered(spec: &ServerSpec) -> Result<ServerHandle, StartError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};
    let nd = nodelay(&spec.knobs)?;
    let knobs = spec.knobs.clone();
    let size = spec.msg_bytes.max(1);
    let joined = spec.runtime == "tokio-joined";
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
    let (addr, thread) = spawn_server("tput-tokio-buf", spec.core, move |ready| {
        let rt = match tokio_runtime(&knobs) {
            Ok(rt) => rt,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        rt.block_on(async move {
            let bound = tokio::net::TcpListener::bind("127.0.0.1:0").await.and_then(|l| Ok((l.local_addr()?, l)));
            let (addr, listener) = match bound {
                Ok(b) => b,
                Err(e) => {
                    let _ = ready.send(Err(e.into()));
                    return;
                }
            };
            if ready.send(Ok(addr)).is_err() {
                return;
            }
            loop {
                let accepted = tokio::select! {
                    _ = &mut stop_rx => break,
                    a = listener.accept() => a,
                };
                let Ok((s, _)) = accepted else { continue };
                if joined {
                    tokio::spawn(async move {
                        let _ = s.set_nodelay(nd);
                        buffered::echo_tokio(s, size).await;
                    });
                    continue;
                }
                tokio::spawn(async move {
                    let _ = s.set_nodelay(nd);
                    let (r, w) = s.into_split();
                    let (mut r, mut w) = (BufReader::with_capacity(FLOOR_BUF, r), BufWriter::with_capacity(FLOOR_BUF, w));
                    let mut b = vec![0u8; size];
                    while r.read_exact(&mut b).await.is_ok() {
                        if w.write_all(&b).await.is_err() {
                            break;
                        }
                        if r.buffer().len() < size && w.flush().await.is_err() {
                            break;
                        }
                    }
                });
            }
        });
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            let _ = stop_tx.send(());
        }),
        Some(thread),
    ))
}

/// `null-et` and `null-batch`: the least an echo server on epoll can do, to compare the runtimes with.
///
/// `null` above reached 0.83 and 0.81 of tokio's highest rate in the same run, one figure a host, and nobody knows why. It
/// takes one message an event, with level-triggered epoll and a map of connections. None of these is shown to be the cause: one
/// repetition on a shared CI machine did not show the gap at all. So `null` stays in the trials file beside these two.
///
/// Here an event is answered in full. A read that is not full says that the socket is empty and no failing read follows. nginx (`ngx_unix_recv`) and tokio
/// (`PollEvented::poll_read`) rely on the same rule, and like them this reads on after a hang-up, which has no later event.
#[cfg(feature = "floor")]
fn start_floor(spec: &ServerSpec, batch: bool) -> Result<ServerHandle, StartError> {
    refuse_unknown(&spec.knobs, &["nodelay", "pin_core"])?;
    let nd = nodelay(&spec.knobs)?;
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (nd, batch);
        Err(StartError::NotBuilt)
    }
    #[cfg(target_os = "linux")]
    {
        start_floor_linux(spec.core, spec.msg_bytes.max(1), nd, batch)
    }
}

#[cfg(all(feature = "floor", target_os = "linux"))]
fn start_floor_linux(core: Option<usize>, size: usize, nd: bool, batch: bool) -> Result<ServerHandle, StartError> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let owned = |fd: i32| {
        if fd < 0 {
            return Err(StartError::from(io::Error::last_os_error()));
        }
        // SAFETY: a new descriptor that nothing else owns.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    };
    // SAFETY: plain calls without pointers.
    let (epoll, stop) = unsafe { (owned(libc::epoll_create1(libc::EPOLL_CLOEXEC))?, owned(libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC))?) };
    let stop = Arc::new(stop);
    let stop2 = stop.clone();
    let name = if batch { "tput-null-batch" } else { "tput-null-et" };
    let (addr, thread) = spawn_server(name, core, move |ready| {
        let bound = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| {
            l.set_nonblocking(true)?;
            let ep = epoll.as_raw_fd();
            watch(ep, l.as_raw_fd(), libc::EPOLLIN)?;
            watch(ep, stop2.as_raw_fd(), libc::EPOLLIN)?;
            Ok((l.local_addr()?, l))
        });
        match bound {
            Ok((addr, listener)) => {
                if ready.send(Ok(addr)).is_ok() {
                    // An error of epoll itself ends the server; the generator then reports closed connections.
                    let _ = floor_loop(&epoll, &listener, &stop2, size, nd, batch);
                }
            }
            Err(e) => {
                let _ = ready.send(Err(e.into()));
            }
        }
    })?;
    Ok(ServerHandle::new(
        addr,
        Box::new(move || {
            // SAFETY: the descriptor is open as long as `stop` lives.
            unsafe { libc::eventfd_write(stop.as_raw_fd(), 1) };
        }),
        Some(thread),
    ))
}

#[cfg(all(feature = "floor", target_os = "linux"))]
fn watch(epoll: i32, fd: i32, events: i32) -> io::Result<()> {
    let mut ev = libc::epoll_event { events: events as u32, u64: fd as u64 };
    // SAFETY: both descriptors are open, and `ev` is alive.
    if unsafe { libc::epoll_ctl(epoll, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(feature = "floor", target_os = "linux"))]
fn floor_loop(epoll: &impl std::os::fd::AsRawFd, listener: &std::net::TcpListener, stop: &impl std::os::fd::AsRawFd, size: usize, nd: bool, batch: bool) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let (ep, stop, listen) = (epoll.as_raw_fd(), stop.as_raw_fd(), listener.as_raw_fd());
    // By descriptor. The kernel gives out the lowest free number, so this stays short.
    let mut conns: Vec<Option<FloorConn>> = Vec::new();
    let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 128];
    // One for all connections, so that it stays in the cache. Room for a message that a connection held back, and more.
    let mut buf = vec![0u8; FLOOR_BUF.max(2 * size)];
    loop {
        // SAFETY: `ep` is open, and `evs` has room for 128 events.
        let n = unsafe { libc::epoll_wait(ep, evs.as_mut_ptr(), 128, -1) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        for ev in &evs[..n as usize] {
            let fd = ev.u64 as i32;
            if fd == stop {
                return Ok(());
            }
            if fd == listen {
                while let Ok((s, _)) = listener.accept() {
                    let _ = s.set_nodelay(nd);
                    s.set_nonblocking(true)?;
                    let fd = s.as_raw_fd();
                    // Once, for both directions: with edges there is nothing to switch on and off later.
                    watch(ep, fd, libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP | libc::EPOLLET)?;
                    if conns.len() <= fd as usize {
                        conns.resize_with(fd as usize + 1, || None);
                    }
                    conns[fd as usize] = Some(FloorConn { sock: s, held: Vec::new(), unsent: 0, ending: false });
                }
                continue;
            }
            let slot = &mut conns[fd as usize];
            let Some(conn) = slot else { continue };
            conn.ending |= ev.events & (libc::EPOLLRDHUP | libc::EPOLLHUP | libc::EPOLLERR) as u32 != 0;
            if !conn.serve(&mut buf, size, batch) {
                *slot = None;
            }
        }
    }
}

#[cfg(all(feature = "floor", target_os = "linux"))]
struct FloorConn {
    sock: std::net::TcpStream,
    /// Bytes read and not answered yet: `unsent` of whole messages that did not fit into a full socket, then a part of one.
    held: Vec<u8>,
    unsent: usize,
    /// The peer has closed. No event follows, so only the end of the stream stops the reading.
    ending: bool,
}

#[cfg(all(feature = "floor", target_os = "linux"))]
impl FloorConn {
    /// Answer everything that is here. False when the connection is over.
    fn serve(&mut self, buf: &mut [u8], size: usize, batch: bool) -> bool {
        use std::io::Read;
        if self.unsent > 0 {
            match send_whole(&self.sock, &self.held[..self.unsent], size, batch) {
                Ok(n) => {
                    self.held.drain(..n);
                    self.unsent -= n;
                }
                Err(_) => return false,
            }
            if self.unsent > 0 {
                return true; // still full: EPOLLOUT comes when it is not
            }
        }
        loop {
            let old = self.held.len();
            let got = match self.sock.read(&mut buf[old..]) {
                Ok(0) => return false,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            };
            if old > 0 {
                buf[..old].copy_from_slice(&self.held);
                self.held.clear();
            }
            let all = old + got;
            let whole = all - all % size;
            let Ok(sent) = send_whole(&self.sock, &buf[..whole], size, batch) else { return false };
            if sent < all {
                self.held.extend_from_slice(&buf[sent..all]);
                self.unsent = whole - sent;
            }
            if self.unsent > 0 || (all < buf.len() && !self.ending) {
                return true;
            }
        }
    }
}

/// Write whole messages, one a call or all in one. Returns how many bytes went out: fewer when the socket is full.
#[cfg(all(feature = "floor", target_os = "linux"))]
fn send_whole(mut sock: &std::net::TcpStream, bytes: &[u8], size: usize, batch: bool) -> io::Result<usize> {
    use std::io::Write;
    let mut sent = 0;
    while sent < bytes.len() {
        // The end of the message that `sent` is in. What is left of `bytes` can start inside a message, and always ends with one.
        let to = if batch { bytes.len() } else { bytes.len() - (bytes.len() - sent - 1) / size * size };
        match sock.write(&bytes[sent..to]) {
            Ok(n) => sent += n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(sent)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_runtime_thread_that_cannot_be_pinned_is_an_error() {
        let (tx, rx) = mpsc::channel::<()>();
        let (up, is_up) = mpsc::channel::<()>();
        let t = std::thread::Builder::new()
            .name("tokio-test".into())
            .spawn(move || {
                let _ = up.send(());
                rx.recv()
            })
            .unwrap();
        is_up.recv().unwrap();   // a thread takes its name itself when it starts, and is found by it
        // CPU 1023 fits the mask and does not exist, so the kernel refuses it.
        let e = pin_live_runtime_threads(1023).unwrap_err().to_string();
        assert!(e.contains("tokio-test"), "{e}");
        assert!(pin_live_runtime_threads(5_000).is_err(), "a core that does not fit the mask");
        drop(tx);
        let _ = t.join();
    }
}

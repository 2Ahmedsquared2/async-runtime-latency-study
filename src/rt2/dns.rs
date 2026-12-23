//! Host names, looked up on a helper thread.
//!
//! The system's lookup (`getaddrinfo`) blocks, for seconds if a name server is slow, so it never runs on the
//! runtime's thread. Helper threads also stay off the core that the runtime is pinned to.

use super::channel::channel;
use super::combine::timeout;
use super::net::TcpStream;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Helper threads at a time. A lookup that was given up runs on until the system ends it, so with a dead name server
/// and many reconnects they would pile up.
const MAX_HELPERS: usize = 32;
static HELPERS: AtomicUsize = AtomicUsize::new(0);

struct Running;

impl Running {
    fn start() -> io::Result<Self> {
        if HELPERS.fetch_add(1, Ordering::Relaxed) >= MAX_HELPERS {
            drop(Running);
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "rt2: too many helper threads"));
        }
        Ok(Running)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        HELPERS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Run a blocking call on a thread of its own and wait for the result. If this future is dropped, the call runs to its
/// end and its result is thrown away.
pub async fn on_helper_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> io::Result<T> {
    let running = Running::start()?;
    let (tx, mut rx) = channel(1);
    #[cfg(target_os = "linux")]
    let cpus = affinity::for_helpers();
    std::thread::Builder::new().name("rt2-helper".into()).spawn(move || {
        let _running = running;
        #[cfg(target_os = "linux")]
        affinity::apply(cpus);
        // An error means that nobody waits any more.
        let _ = tx.try_send(f());
    })?;
    rx.recv().await.ok_or_else(|| io::Error::other("rt2: a helper thread panicked"))
}

/// All addresses of `host`, in the system's order. An IP address is not looked up.
pub async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let name = host.to_owned();
    let found = on_helper_thread(move || (name.as_str(), port).to_socket_addrs().map(Vec::from_iter)).await??;
    if found.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("rt2: {host} has no address")));
    }
    Ok(found)
}

/// Look `host` up and connect to the first of its addresses that answers within `per_address`.
pub async fn connect_host(host: &str, port: u16, per_address: Duration) -> io::Result<TcpStream> {
    let mut last = None;
    for addr in resolve(host, port).await? {
        match timeout(per_address, TcpStream::connect(addr)).await {
            Ok(Ok(s)) => return Ok(s),
            Ok(Err(e)) => last = Some(e),
            Err(e) => last = Some(e.into()),
        }
    }
    Err(last.expect("resolve gives at least one address"))
}

/// A thread inherits the CPU set of the thread that starts it. For a pinned runtime that is the one hot core.
#[cfg(target_os = "linux")]
pub(crate) mod affinity {
    use std::sync::OnceLock;

    /// The CPU set of the first thread that was about to be pinned.
    static BEFORE_PIN: OnceLock<Option<libc::cpu_set_t>> = OnceLock::new();

    fn current() -> Option<libc::cpu_set_t> {
        // SAFETY: cpu_set_t is a C struct of integers, for which zero is a valid value.
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        // SAFETY: 0 is this thread, and `set` is live and of the size given.
        let rc = unsafe { libc::sched_getaffinity(0, size_of::<libc::cpu_set_t>(), &mut set) };
        (rc == 0).then_some(set)
    }

    /// To be called right before the thread is pinned.
    pub(crate) fn remember() {
        BEFORE_PIN.get_or_init(current);
    }

    /// Every CPU this process started with, without those of the calling thread. `None`: leave it as it is.
    pub(super) fn for_helpers() -> Option<libc::cpu_set_t> {
        let mut set = (*BEFORE_PIN.get()?)?;
        let own = current()?;
        for cpu in 0..usize::try_from(libc::CPU_SETSIZE).expect("CPU_SETSIZE") {
            // SAFETY: `cpu` is below CPU_SETSIZE, the number of bits in a cpu_set_t.
            unsafe {
                if libc::CPU_ISSET(cpu, &own) {
                    libc::CPU_CLR(cpu, &mut set);
                }
            }
        }
        // SAFETY: only reads the set.
        (unsafe { libc::CPU_COUNT(&set) } > 0).then_some(set)
    }

    pub(super) fn apply(set: Option<libc::cpu_set_t>) {
        if let Some(set) = set {
            // If this fails the helper stays where it is: slower for the hot core, but still right.
            // SAFETY: 0 is this thread, and `set` is live and of the size given.
            unsafe { libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set) };
        }
    }
}

//! Host names, looked up without blocking the loop.
//!
//! The system's lookup (`getaddrinfo`) blocks, for many seconds if a name server is slow, so it never runs on the
//! runtime's thread. Each lookup gets a thread of its own. Nothing can stop such a thread before the system answers,
//! so it holds nothing of the runtime: only the name, the lookup function, its place among the lookups that may run at
//! a time, and one end of a channel whose other end the caller may drop.
//!
//! A new thread inherits the CPU set of the thread that starts it. A runtime pinned to a core would therefore start
//! its lookups on that core. Here they are started by a small thread that keeps off the cores it was told to avoid.

use super::channel::{channel, Sender};
use super::combine::timeout;
use super::net::{failed_at_once, TcpStream};
use super::yield_now;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::Builder;
use std::time::Duration;

type Found = io::Result<Vec<SocketAddr>>;

/// One of the lookups that may run at a time. A lookup that nobody waits for any more counts until the system ends it.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct Job {
    host: String,
    port: u16,
    slot: Slot,
    answer: Sender<Found>,
}

/// Looks up host names on other threads. Make one for the program and clone it into the tasks that connect: clones
/// share the thread that starts the lookups and the limit of [`Resolver::MAX_LOOKUPS`]. When the last clone is
/// dropped, that thread ends.
#[derive(Clone)]
pub struct Resolver {
    jobs: mpsc::Sender<Job>,
    running: Arc<AtomicUsize>,
}

impl Resolver {
    /// Most lookups at a time. One more is refused with [`io::ErrorKind::ResourceBusy`]; it does not wait in a queue.
    pub const MAX_LOOKUPS: usize = 32;

    /// Use the system's lookup. No lookup runs on a core of `avoid`: name the core of every pinned runtime there, for
    /// one runtime `config.pin_core.as_slice()`. The threads take those cores out of their own CPU set. If another
    /// program changes that set later, they go where it puts them.
    ///
    /// Call it before the thread is pinned. Afterwards the thread may use the pinned core only, and if that one is in
    /// `avoid`, no core is left and this is an error. With an empty `avoid` that mistake cannot be told from a machine
    /// with one core: the lookups work, and take their time from the pinned core.
    pub fn new(avoid: &[usize]) -> io::Result<Self> {
        Self::with(avoid, |host, port| Ok((host, port).to_socket_addrs()?.collect()))
    }

    /// Use `find` in place of the system's lookup, for fixed addresses or a library of your own. It may block.
    pub fn with(avoid: &[usize], find: impl Fn(&str, u16) -> Found + Send + Sync + 'static) -> io::Result<Self> {
        let (jobs, next) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(1);
        let (avoid, find) = (avoid.to_vec(), Arc::new(find));
        // It only starts threads, so it needs little stack.
        Builder::new().name("rt2-resolver".into()).stack_size(256 * 1024).spawn(move || {
            let kept_off = keep_off(&avoid);
            let failed = kept_off.is_err();
            let _ = ready.send(kept_off);
            if failed {
                return;
            }
            for Job { host, port, slot, answer } in next {
                let (find, to) = (find.clone(), answer.clone());
                let lookup = move || {
                    let found = {
                        let _slot = slot;
                        find(&host, port)
                    };
                    // The caller may be gone, and then the answer is of no use.
                    let _ = to.try_send(found);
                };
                if let Err(e) = Builder::new().name("rt2-lookup".into()).spawn(lookup) {
                    let _ = answer.try_send(Err(e));
                }
            }
        })?;
        started.recv().map_err(io::Error::other)??;
        Ok(Resolver { jobs, running: Arc::new(AtomicUsize::new(0)) })
    }

    /// All addresses of `host`, in the order of the lookup, at least one. An IP address is not looked up. There is no
    /// time limit: put it into a [`timeout`](super::timeout). If it is dropped, the lookup runs on and its answer is
    /// thrown away.
    pub async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        let one_more = |n: usize| (n < Self::MAX_LOOKUPS).then_some(n + 1);
        if self.running.fetch_update(Ordering::Relaxed, Ordering::Relaxed, one_more).is_err() {
            let e = io::Error::new(io::ErrorKind::ResourceBusy, "rt2: too many host lookups at a time");
            return Err(failed_at_once(e).await);
        }
        let slot = Slot(self.running.clone());
        let (answer, mut found) = channel(1);
        // If this fails the job is dropped, and with it the only sender.
        let _ = self.jobs.send(Job { host: host.to_owned(), port, slot, answer });
        let found = found.recv().await.ok_or_else(|| io::Error::other("rt2: a host lookup panicked"))??;
        if found.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("rt2: {host} has no address")));
        }
        Ok(found)
    }

    /// Look `host` up and connect to the first of its addresses that answers. Each address gets `per_address`, one
    /// after the other, and everything together, the lookup included, gets `overall`. The error is that of the last
    /// address, or `TimedOut` when `overall` has passed.
    pub async fn connect(&self, host: &str, port: u16, per_address: Duration, overall: Duration) -> io::Result<TcpStream> {
        timeout(overall, async {
            let mut last = None;
            for addr in self.resolve(host, port).await? {
                match timeout(per_address, TcpStream::connect(addr)).await {
                    Ok(Ok(stream)) => return Ok(stream),
                    Ok(Err(e)) => last = Some(e),
                    Err(e) => last = Some(e.into()),
                }
                // Some addresses fail at once. A long list of them must not hold up the other tasks and `overall`.
                yield_now().await;
            }
            Err(last.expect("resolve gives at least one address"))
        })
        .await?
    }
}

/// Take `cores` out of the CPU set of this thread and of the threads that it will start.
#[cfg(target_os = "linux")]
fn keep_off(cores: &[usize]) -> io::Result<()> {
    if cores.is_empty() {
        return Ok(());
    }
    let size = size_of::<libc::cpu_set_t>();
    // SAFETY: cpu_set_t is a C struct of integers, for which zero is a valid value.
    let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
    // SAFETY: 0 is this thread, and `set` is live and `size` bytes long.
    if unsafe { libc::sched_getaffinity(0, size, &mut set) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // A core that a cpu_set_t has no bit for is not in the set.
    for &core in cores.iter().filter(|c| **c < 8 * size) {
        // SAFETY: `core` is below the number of bits in `set`.
        unsafe { libc::CPU_CLR(core, &mut set) };
    }
    // SAFETY: only reads the set.
    if unsafe { libc::CPU_COUNT(&set) } == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "rt2: no core is left for host lookups; make the Resolver before the runtime is pinned",
        ));
    }
    // SAFETY: 0 is this thread, and `set` is live and `size` bytes long.
    if unsafe { libc::sched_setaffinity(0, size, &set) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn keep_off(cores: &[usize]) -> io::Result<()> {
    if cores.is_empty() { Ok(()) } else { Err(io::ErrorKind::Unsupported.into()) }
}

//! Kernel calls of the echo server, and how many messages its reads found waiting. Only the profile build (feature
//! `floor-count`) has this: it costs time in every call, so a figure of speed never comes from that build.
//!
//! The functions at the end stand in front of libc's in the whole program. std, and through it tokio and rt2, call them
//! for every socket, so all servers are counted at the same place and none of them is changed. Only calls of server
//! threads count: the load generator runs in the same process.
use libc::{c_int, c_void, epoll_event, iovec, size_t, ssize_t};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Reads that found more messages than this are counted as if they had found this many.
const MOST: usize = 512;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Calls {
    /// Reads of a socket, with those that got nothing.
    pub reads: u64,
    /// Reads that found the socket empty, or at its end.
    pub reads_empty: u64,
    pub bytes_read: u64,
    /// Writes to a socket, with those that found it full.
    pub writes: u64,
    pub bytes_written: u64,
    pub epolls: u64,
    /// Reads that filled their buffer. After each the counter makes one more kernel call, so it slows a server that takes one
    /// message a read more than one with a large buffer. `ask_ns` says by how much.
    pub asked: u64,
    /// How many reads found 1 message waiting, 2 messages, and so on. A part of a message counts as one. A server that takes
    /// one message a read meets the same message again: three at once are 3, then 2, then 1 for it, and one 3 for a server
    /// that takes them all.
    pub waiting: Vec<u64>,
}

struct Counters {
    msg_bytes: AtomicU64,
    reads: AtomicU64,
    reads_empty: AtomicU64,
    bytes_read: AtomicU64,
    writes: AtomicU64,
    bytes_written: AtomicU64,
    epolls: AtomicU64,
    asked: AtomicU64,
    waiting: [AtomicU64; MOST],
}

static C: Counters = Counters {
    msg_bytes: AtomicU64::new(64),
    reads: AtomicU64::new(0),
    reads_empty: AtomicU64::new(0),
    bytes_read: AtomicU64::new(0),
    writes: AtomicU64::new(0),
    bytes_written: AtomicU64::new(0),
    epolls: AtomicU64::new(0),
    asked: AtomicU64::new(0),
    waiting: [const { AtomicU64::new(0) }; MOST],
};

/// Start again at 0, for messages of `msg_bytes`.
pub fn reset(msg_bytes: usize) {
    C.msg_bytes.store(msg_bytes.max(1) as u64, Relaxed);
    for c in [&C.reads, &C.reads_empty, &C.bytes_read, &C.writes, &C.bytes_written, &C.epolls, &C.asked].into_iter().chain(&C.waiting) {
        c.store(0, Relaxed);
    }
}

pub fn snapshot() -> Calls {
    let mut waiting: Vec<u64> = C.waiting.iter().map(|c| c.load(Relaxed)).collect();
    waiting.truncate(waiting.iter().rposition(|&n| n > 0).map_or(0, |last| last + 1));
    Calls {
        reads: C.reads.load(Relaxed),
        reads_empty: C.reads_empty.load(Relaxed),
        bytes_read: C.bytes_read.load(Relaxed),
        writes: C.writes.load(Relaxed),
        bytes_written: C.bytes_written.load(Relaxed),
        epolls: C.epolls.load(Relaxed),
        asked: C.asked.load(Relaxed),
        waiting,
    }
}

/// Nanoseconds of one FIONREAD on this thread's core: the mean over a socket that nobody else uses. Under load it can take
/// longer, because the sender's half may hold the socket.
pub fn ask_ns() -> std::io::Result<f64> {
    const N: u32 = 100_000;
    let l = TcpListener::bind("127.0.0.1:0")?;
    let s = TcpStream::connect(l.local_addr()?)?;
    let mut left: c_int = 0;
    let t = Instant::now();
    for _ in 0..N {
        // SAFETY: FIONREAD writes one int, and `s` is open.
        if unsafe { libc::ioctl(s.as_raw_fd(), libc::FIONREAD, &mut left) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(t.elapsed().as_nanos() as f64 / f64::from(N))
}

/// The servers' own threads are called `tput-<runtime>` or `echo-tpc`, tokio's workers `tokio-...`, and smol runs its tasks on
/// `smol-1`. Asked once a thread. What goes through an io_uring makes no call of its own and is not seen.
fn counts() -> bool {
    thread_local!(static SERVER: Cell<Option<bool>> = const { Cell::new(None) });
    SERVER.get().unwrap_or_else(|| {
        let mut name = [0u8; 16];
        // SAFETY: PR_GET_NAME writes at most 16 bytes, the last of them 0.
        unsafe { libc::prctl(libc::PR_GET_NAME, name.as_mut_ptr()) };
        let yes = [&b"tput-"[..], b"echo-tpc", b"tokio-", b"smol-"].iter().any(|n| name.starts_with(n));
        SERVER.set(Some(yes));
        yes
    })
}

/// `got` is what a read of at most `room` bytes gave.
fn count_read(fd: c_int, got: ssize_t, room: usize) {
    if !counts() {
        return;
    }
    C.reads.fetch_add(1, Relaxed);
    let Some(got) = usize::try_from(got).ok().filter(|&n| n > 0) else {
        C.reads_empty.fetch_add(1, Relaxed);
        return;
    };
    C.bytes_read.fetch_add(got as u64, Relaxed);
    let mut left: c_int = 0;
    if got == room {
        // The read was full, so there may be more. A byte that came since the read counts too.
        C.asked.fetch_add(1, Relaxed);
        // SAFETY: FIONREAD writes one int.
        unsafe { libc::ioctl(fd, libc::FIONREAD, &mut left) };
    }
    let found = (got + usize::try_from(left).unwrap_or(0)).div_ceil(C.msg_bytes.load(Relaxed) as usize);
    C.waiting[found.min(MOST) - 1].fetch_add(1, Relaxed);
}

fn count_write(put: ssize_t) {
    if counts() {
        C.writes.fetch_add(1, Relaxed);
        C.bytes_written.fetch_add(u64::try_from(put).unwrap_or(0), Relaxed);
    }
}

/// `errno` belongs to the call that the caller made, not to those of the counter.
fn keep_errno(count: impl FnOnce()) {
    // SAFETY: the address of this thread's errno is always valid.
    unsafe {
        let e = *libc::__errno_location();
        count();
        *libc::__errno_location() = e;
    }
}

// Each hands its arguments to the kernel as they came and returns what the kernel said, as libc's function does.
// SAFETY of all four: the caller keeps the rules of libc's function of that name, and the kernel checks every pointer it is given.
// They look at memory of the caller themselves in one place only, in `readv`.

#[no_mangle]
unsafe extern "C" fn recv(fd: c_int, buf: *mut c_void, len: size_t, flags: c_int) -> ssize_t {
    let none = std::ptr::null_mut::<c_void>();
    let n = libc::syscall(libc::SYS_recvfrom, fd, buf, len, flags, none, none) as ssize_t;
    if flags & libc::MSG_PEEK == 0 {
        keep_errno(|| count_read(fd, n, len));
    }
    n
}

#[no_mangle]
unsafe extern "C" fn readv(fd: c_int, iov: *const iovec, parts: c_int) -> ssize_t {
    let n = libc::syscall(libc::SYS_readv, fd, iov, parts) as ssize_t;
    let mut room = 0;
    if n > 0 {
        // SAFETY: the kernel has read these `parts` entries and filled buffers of theirs, so `iov` points to them.
        room = std::slice::from_raw_parts(iov, usize::try_from(parts).unwrap_or(0)).iter().map(|v| v.iov_len).sum();
    }
    keep_errno(|| count_read(fd, n, room));
    n
}

#[no_mangle]
unsafe extern "C" fn send(fd: c_int, buf: *const c_void, len: size_t, flags: c_int) -> ssize_t {
    let n = libc::syscall(libc::SYS_sendto, fd, buf, len, flags, std::ptr::null::<c_void>(), 0) as ssize_t;
    keep_errno(|| count_write(n));
    n
}

#[no_mangle]
unsafe extern "C" fn epoll_wait(fd: c_int, evs: *mut epoll_event, most: c_int, ms: c_int) -> c_int {
    if counts() {
        C.epolls.fetch_add(1, Relaxed);
    }
    libc::epoll_pwait(fd, evs, most, ms, std::ptr::null())
}

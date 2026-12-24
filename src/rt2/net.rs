//! Non-blocking TCP for `rt2`.
//!
//! A runtime reaches its sockets in one of two ways.
//!
//! - **Direct**: a spinning runtime with few sockets (`Config::direct_sockets`) retries the call of
//!   every waiting task on each idle turn. No epoll, so nothing sits between the kernel's receive
//!   queue and the task.
//! - **Epoll**: every other case. Each socket is registered once, edge-triggered, and its readiness is
//!   cached, so a call is made only when it can do something. One `epoll_wait` covers all sockets:
//!   with a zero timeout while the runtime spins, blocking when it parks.
//!
//! A spinning runtime starts direct and changes to epoll, for good, when one socket too many is opened.
//!
//! With `Config::read_ahead` a stream reads what the socket holds into a buffer of its own, up to 32 KB at a time.
//!
//! With `Config::batch_io` it does that too, and holds a small write back only while it still has unread input in hand: the answers to requests that arrived together leave together. A write with no more input
//! waiting goes out at once, and nothing is held past the end of the task's poll. There is no timer in this
//! and it does not depend on `TCP_NODELAY`.

use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
#[cfg(not(target_os = "linux"))]
use std::io::Read;
use std::io::{self, Write};
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::net::{Shutdown, SocketAddr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::ptr;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// Read-ahead of a stream. A read of at least this size goes straight to the caller's buffer.
const READ_AHEAD: usize = 32 * 1024;
/// Most bytes a stream holds back before it writes.
const HOLD_MAX: usize = 64 * 1024;
/// Socket calls and sleeps a task may complete in one poll before it has to let the others run.
pub(crate) const CALLS_PER_POLL: u32 = 128;

/// Token of the eventfd that wakes a parked runtime.
pub(crate) const TOKEN_WAKE: u64 = u64::MAX;
/// Token of the timerfd.
pub(crate) const TOKEN_TIMER: u64 = u64::MAX - 1;

#[derive(Default)]
struct Dir {
    /// A call may do something: the last one did not empty the socket, or an event (epoll) or the next idle
    /// turn (direct) came since.
    ready: bool,
    /// Epoll only: the peer closed this direction or the socket failed. That edge comes once, so it is kept.
    closed: bool,
    waker: Option<Waker>,
}

struct Source {
    generation: u32,
    /// -1 when the slot is free.
    fd: RawFd,
    read: Dir,
    write: Dir,
    out: Out,
}

/// Bytes a stream has accepted and not yet given to the kernel.
#[derive(Default)]
struct Out {
    buf: Vec<u8>,
    sent: usize,
    /// In `Inner::dirty`: to be written when the running task's poll ends.
    dirty: bool,
    /// The kernel took only a part. The runtime writes the rest when the socket has room.
    stuck: bool,
    /// A write that failed after its caller had gone on. The next call on the stream returns it.
    error: Option<io::Error>,
    /// Close the write direction when the rest is out.
    shut: bool,
    /// The stream was dropped with bytes still here: the runtime keeps the socket until they are out.
    lingering: Option<std::net::TcpStream>,
}

impl Out {
    fn held(&self) -> usize {
        self.buf.len() - self.sent
    }

    /// Write what is held until it is out or the socket is full.
    fn flush(&mut self, fd: RawFd) {
        // SAFETY: `fd` is open: its owner is the stream or `lingering`. `ManuallyDrop` leaves closing it to them.
        let s = ManuallyDrop::new(unsafe { std::net::TcpStream::from_raw_fd(fd) });
        while self.sent < self.buf.len() {
            match (&*s).write(&self.buf[self.sent..]) {
                Ok(n) if n > 0 => self.sent += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                r => {
                    self.error = Some(r.err().unwrap_or_else(|| io::ErrorKind::WriteZero.into()));
                    break;
                }
            }
        }
        self.buf.clear();
        self.sent = 0;
        if std::mem::take(&mut self.shut) {
            // The peer may have closed already; there is nobody left to tell.
            let _ = s.shutdown(Shutdown::Write);
        }
    }
}

impl Source {
    fn dir(&mut self, write: bool) -> &mut Dir {
        if write {
            &mut self.write
        } else {
            &mut self.read
        }
    }
}

struct Inner {
    sources: Vec<Source>,
    free: Vec<u32>,
    live: usize,
    epoll: Option<OwnedFd>,
    /// Streams that hold bytes back, by index.
    dirty: Vec<u32>,
    /// Streams the kernel took only a part from.
    stuck: usize,
}

impl Inner {
    fn flush(&mut self, index: u32) {
        let s = &mut self.sources[at(index)];
        s.out.flush(s.fd);
        let stuck = s.out.held() > 0;
        if stuck != s.out.stuck {
            s.out.stuck = stuck;
            if stuck {
                self.stuck += 1;
            } else {
                self.stuck -= 1;
            }
        }
        if !stuck && s.out.lingering.is_some() {
            self.free(index);
        }
    }

    /// Give the slot back. The wakers must be out already.
    fn free(&mut self, index: u32) {
        let s = &mut self.sources[at(index)];
        s.fd = -1;
        s.generation = s.generation.wrapping_add(1);
        s.out = Out { dirty: s.out.dirty, ..Out::default() };
        self.free.push(index);
        self.live -= 1;
    }
}

/// The sockets of one runtime. No user code runs while `inner` is borrowed: wakers are cloned, woken
/// and dropped outside.
pub(crate) struct Io {
    uid: u64,
    direct_max: usize,
    inner: RefCell<Inner>,
    /// Stored wakers.
    waiting: Cell<usize>,
    /// `Inner::dirty` is not empty. Read after every task poll, so it must cost nothing.
    has_dirty: Cell<bool>,
    read_ahead: bool,
    batch: bool,
    /// Times the loop looked at the sockets.
    #[cfg(test)]
    pub(crate) looks: Cell<u64>,
    /// Calls and sleeps that the running poll has completed. At most `CALLS_PER_POLL`.
    calls: Cell<u32>,
    /// Reused by `retry_direct`.
    scratch: Cell<Vec<Waker>>,
}

/// What an `epoll_wait` saw apart from sockets.
#[derive(Default)]
pub(crate) struct Seen {
    pub woke: bool,
    pub timer: bool,
}

fn at(index: u32) -> usize {
    usize::try_from(index).expect("socket index")
}

#[cfg(target_os = "linux")]
fn bits(flags: i32) -> u32 {
    // libc gives epoll flags as i32, and EPOLLET is bit 31, so it is negative: reinterpret, do not convert.
    flags.cast_unsigned()
}

#[cfg(target_os = "linux")]
pub(crate) fn epoll_create() -> io::Result<OwnedFd> {
    // SAFETY: a plain syscall; the result is checked before it is owned.
    let fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` is a new descriptor that nothing else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

#[cfg(target_os = "linux")]
pub(crate) fn epoll_add(ep: RawFd, fd: RawFd, flags: i32, token: u64) -> io::Result<()> {
    let mut ev = libc::epoll_event { events: bits(flags | libc::EPOLLET), u64: token };
    // SAFETY: both descriptors are live and `ev` is a live epoll_event that the kernel copies.
    if unsafe { libc::epoll_ctl(ep, libc::EPOLL_CTL_ADD, fd, &mut ev) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn register(ep: RawFd, source: &Source, index: u32) -> io::Result<()> {
    // Adding a descriptor that is already ready reports it, so an edge from before this call is not lost.
    let flags = libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP;
    epoll_add(ep, source.fd, flags, u64::from(index) | (u64::from(source.generation) << 32))?;
    Ok(())
}

/// Wake what is left of a batch when a foreign waker panicked in the middle of it, before the panic goes on: a waker or
/// an edge that is dropped here would leave its task waiting for good.
#[cold]
fn wake_all(wakers: impl Iterator<Item = Waker>) {
    for w in wakers {
        let _ = catch_unwind(AssertUnwindSafe(|| w.wake()));
    }
}

/// Wakers that are being woken one after the other.
struct Wakers<'a>(std::vec::Drain<'a, Waker>);

impl Drop for Wakers<'_> {
    fn drop(&mut self) {
        if self.0.len() > 0 {
            wake_all(&mut self.0);
        }
    }
}

/// What an `epoll_wait` returned and is not recorded yet, and the writer of a socket whose reader is woken first.
#[cfg(target_os = "linux")]
struct Events<'a> {
    io: &'a Io,
    left: &'a [libc::epoll_event],
    writer: Option<Waker>,
}

#[cfg(target_os = "linux")]
impl Drop for Events<'_> {
    fn drop(&mut self) {
        if !self.left.is_empty() || self.writer.is_some() {
            let (io, left) = (self.io, self.left);
            wake_all(self.writer.take().into_iter().chain(left.iter().flat_map(|ev| io.on_ready(ev.u64, ev.events).into_iter().flatten())));
        }
    }
}

impl Io {
    pub(crate) fn new(uid: u64, direct_max: usize, read_ahead: bool, batch: bool, epoll: Option<OwnedFd>) -> Self {
        Io {
            uid,
            direct_max,
            inner: RefCell::new(Inner { sources: Vec::new(), free: Vec::new(), live: 0, epoll, dirty: Vec::new(), stuck: 0 }),
            waiting: Cell::new(0),
            has_dirty: Cell::new(false),
            read_ahead: read_ahead || batch,
            batch,
            #[cfg(test)]
            looks: Cell::new(0),
            calls: Cell::new(0),
            scratch: Cell::new(Vec::new()),
        }
    }

    pub(crate) fn has_waiters(&self) -> bool {
        self.waiting.get() > 0 || self.inner.borrow().stuck > 0
    }

    /// To be called when a task's poll has ended: write what its streams held back. Returns the units of
    /// work in what it completed: four calls are one.
    #[inline]
    pub(crate) fn end_of_poll(&self) -> usize {
        if self.has_dirty.replace(false) {
            self.flush_dirty();
        }
        usize::try_from(self.calls.replace(0) / 4).expect("at most CALLS_PER_POLL")
    }

    fn flush_dirty(&self) {
        let mut inner = self.inner.borrow_mut();
        while let Some(index) = inner.dirty.pop() {
            let s = &mut inner.sources[at(index)];
            s.out.dirty = false;
            if s.fd >= 0 && s.out.held() > 0 {
                inner.flush(index);
            }
        }
    }

    /// False: the running task has had its share of this turn, and it is queued again behind the others.
    #[inline]
    pub(crate) fn may_go_on(&self, cx: &mut Context<'_>) -> bool {
        if self.is_full() {
            cx.waker().wake_by_ref();
            return false;
        }
        true
    }

    #[inline]
    pub(crate) fn is_full(&self) -> bool {
        self.calls.get() >= CALLS_PER_POLL
    }

    /// Count one call or sleep that is complete. One that has to wait is free: a task that waits for more sockets than
    /// a share has calls must still get to the last of them.
    #[inline]
    pub(crate) fn count(&self) {
        self.calls.set(self.calls.get() + 1);
    }

    pub(crate) fn uses_epoll(&self) -> bool {
        self.inner.borrow().epoll.is_some()
    }

    fn is_current(&self) -> bool {
        crate::rt2::with_local_if_present(|l| l.uid == self.uid).unwrap_or(false)
    }

    #[cfg(target_os = "linux")]
    fn switch_to_epoll(inner: &mut Inner) -> io::Result<()> {
        let ep = epoll_create()?;
        for (i, s) in inner.sources.iter().enumerate().filter(|(_, s)| s.fd >= 0) {
            // On an error the new epoll fd is closed, which removes what was added, and the runtime stays direct.
            register(ep.as_raw_fd(), s, u32::try_from(i).expect("socket index"))?;
        }
        inner.epoll = Some(ep);
        Ok(())
    }

    fn add(self: &Rc<Self>, fd: RawFd) -> io::Result<Reg> {
        let mut inner = self.inner.borrow_mut();
        let inner = &mut *inner;
        #[cfg(target_os = "linux")]
        if inner.epoll.is_none() && inner.live >= self.direct_max {
            Self::switch_to_epoll(inner)?;
        }
        let index = inner.free.pop().unwrap_or_else(|| {
            inner.sources.push(Source { generation: 0, fd: -1, read: Dir::default(), write: Dir::default(), out: Out::default() });
            u32::try_from(inner.sources.len() - 1).expect("socket index fits in u32")
        });
        let source = &mut inner.sources[at(index)];
        source.fd = fd;
        source.read = Dir { ready: true, ..Dir::default() };
        source.write = Dir { ready: true, ..Dir::default() };
        #[cfg(target_os = "linux")]
        if let Some(ep) = &inner.epoll {
            if let Err(e) = register(ep.as_raw_fd(), source, index) {
                source.fd = -1;
                inner.free.push(index);
                return Err(e);
            }
        }
        inner.live += 1;
        Ok(Reg { io: self.clone(), index, _not_send: PhantomData })
    }

    /// Direct mode: wake every waiting task, so that each makes its call again.
    fn retry_direct(&self) {
        let mut wakers = self.scratch.take();
        {
            let mut inner = self.inner.borrow_mut();
            for i in 0..inner.sources.len() {
                let s = &mut inner.sources[i];
                for d in [&mut s.read, &mut s.write] {
                    if let Some(w) = d.waker.take() {
                        d.ready = true;
                        wakers.push(w);
                    }
                }
                if s.out.stuck {
                    inner.flush(u32::try_from(i).expect("socket index"));
                }
            }
        }
        self.waiting.set(0);
        {
            let mut batch = Wakers(wakers.drain(..));
            for w in batch.0.by_ref() {
                w.wake();
            }
        }
        self.scratch.set(wakers);
    }

    /// Look at the sockets once, without blocking. Returns true if a task may have been woken.
    pub(crate) fn poll_now(&self) -> bool {
        #[cfg(test)]
        self.looks.set(self.looks.get() + 1);
        if !self.has_waiters() {
            return false;
        }
        #[cfg(target_os = "linux")]
        if self.uses_epoll() {
            return self.epoll_wait(0).woke;
        }
        self.retry_direct();
        true
    }

    /// `timeout_ms` as in `epoll_wait(2)`. The runtime must be in epoll mode.
    #[cfg(target_os = "linux")]
    pub(crate) fn epoll_wait(&self, timeout_ms: i32) -> Seen {
        #[cfg(test)]
        self.looks.set(self.looks.get() + 1);
        let ep = self.inner.borrow().epoll.as_ref().expect("epoll mode").as_raw_fd();
        let mut evs = [libc::epoll_event { events: 0, u64: 0 }; 64];
        let mut seen = Seen::default();
        // SAFETY: `ep` is this runtime's epoll fd and `evs` a live buffer of 64 events.
        let n = unsafe { libc::epoll_wait(ep, evs.as_mut_ptr(), 64, timeout_ms) };
        if n < 0 {
            let e = io::Error::last_os_error();
            assert!(e.kind() == io::ErrorKind::Interrupted, "rt2: epoll_wait: {e}");
            return seen;
        }
        let mut batch = Events { io: self, left: &evs[..usize::try_from(n).expect("epoll_wait count")], writer: None };
        while let Some((ev, left)) = batch.left.split_first() {
            batch.left = left;
            match ev.u64 {
                TOKEN_WAKE => seen.woke = true,
                TOKEN_TIMER => seen.timer = true,
                token => {
                    let [reader, writer] = self.on_ready(token, ev.events);
                    seen.woke |= reader.is_some() || writer.is_some();
                    batch.writer = writer;
                    if let Some(w) = reader {
                        w.wake();
                    }
                    if let Some(w) = batch.writer.take() {
                        w.wake();
                    }
                }
            }
        }
        drop(batch);
        seen
    }

    #[cfg(target_os = "linux")]
    fn on_ready(&self, token: u64, events: u32) -> [Option<Waker>; 2] {
        let index = usize::try_from(token & 0xffff_ffff).expect("low 32 bits");
        let mut inner = self.inner.borrow_mut();
        if inner.sources.get(index).is_some_and(|s| s.out.stuck && u64::from(s.generation) == token >> 32) {
            inner.flush(u32::try_from(index).expect("socket index"));
        }
        let Some(s) = inner.sources.get_mut(index).filter(|s| s.fd >= 0 && u64::from(s.generation) == token >> 32) else {
            return [None, None];
        };
        let has = |f: i32| events & bits(f) != 0;
        let failed = has(libc::EPOLLERR | libc::EPOLLHUP);
        let mut out = [None, None];
        if failed || has(libc::EPOLLIN | libc::EPOLLRDHUP) {
            s.read.ready = true;
            s.read.closed |= failed || has(libc::EPOLLRDHUP);
            out[0] = s.read.waker.take();
        }
        if failed || has(libc::EPOLLOUT) {
            s.write.ready = true;
            s.write.closed |= failed;
            out[1] = s.write.waker.take();
        }
        self.waiting.set(self.waiting.get() - out.iter().flatten().count());
        out
    }
}

/// One socket's place in its runtime's `Io`.
struct Reg {
    io: Rc<Io>,
    index: u32,
    // The epoll registration and the wakers belong to one thread. `Rc` says so already; this keeps it if `Rc` goes.
    _not_send: PhantomData<*const ()>,
}

impl Reg {
    fn new(fd: RawFd) -> io::Result<Self> {
        let io = crate::rt2::with_local(|l| l.io.clone());
        io.add(fd)
    }

    /// Make the call if it can do something, and store the waker if it would block.
    fn poll<T>(&self, cx: &mut Context<'_>, write: bool, mut call: impl FnMut() -> io::Result<T>) -> Poll<io::Result<T>> {
        if !self.io.is_current() {
            return Poll::Ready(Err(outside()));
        }
        if !self.io.may_go_on(cx) {
            return Poll::Pending;
        }
        let attempt = {
            let mut inner = self.io.inner.borrow_mut();
            let d = inner.sources[at(self.index)].dir(write);
            d.ready || d.closed
        };
        if attempt {
            loop {
                match call() {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    r => {
                        self.io.count();
                        return Poll::Ready(r);
                    }
                }
            }
        }
        self.wait(cx, write);
        Poll::Pending
    }

    fn held(&self) -> usize {
        self.io.inner.borrow().sources[at(self.index)].out.held()
    }

    fn take_error(&self) -> Option<io::Error> {
        self.io.inner.borrow_mut().sources[at(self.index)].out.error.take()
    }

    fn flush(&self) -> io::Result<()> {
        self.io.inner.borrow_mut().flush(self.index);
        self.take_error().map_or(Ok(()), Err)
    }

    /// Keep `b` until `flush` or the end of the poll.
    fn hold(&self, b: &[u8]) {
        let mut inner = self.io.inner.borrow_mut();
        let inner = &mut *inner;
        let out = &mut inner.sources[at(self.index)].out;
        out.buf.extend_from_slice(b);
        if !out.dirty {
            out.dirty = true;
            inner.dirty.push(self.index);
            self.io.has_dirty.set(true);
        }
    }

    /// Nothing more to do in this direction until the next event. An edge that comes after the last call is kept
    /// by the kernel until the next `epoll_wait`, which only this thread makes, so storing the waker loses nothing.
    fn wait(&self, cx: &mut Context<'_>, write: bool) {
        let same = {
            let mut inner = self.io.inner.borrow_mut();
            let d = inner.sources[at(self.index)].dir(write);
            d.ready = false;
            d.closed = false;
            d.waker.as_ref().is_some_and(|w| w.will_wake(cx.waker()))
        };
        if same {
            return;
        }
        let waker = cx.waker().clone();
        let old = self.io.inner.borrow_mut().sources[at(self.index)].dir(write).waker.replace(waker);
        if old.is_none() {
            self.io.waiting.set(self.io.waiting.get() + 1);
        }
        drop(old);
    }

    /// A read that returned less than it asked for emptied the socket: skip the call that would only say so.
    fn emptied(&self) {
        // `closed` stays: if the peer closed, the next call returns the end of the stream.
        self.io.inner.borrow_mut().sources[at(self.index)].read.ready = false;
    }
}

impl Drop for Reg {
    fn drop(&mut self) {
        let wakers = {
            let mut inner = self.io.inner.borrow_mut();
            let s = &mut inner.sources[at(self.index)];
            let wakers = [s.read.waker.take(), s.write.waker.take()];
            // A lingering stream keeps its slot until its last bytes are out.
            if s.out.lingering.is_none() {
                inner.free(self.index);
            }
            wakers
        };
        self.io.waiting.set(self.io.waiting.get() - wakers.iter().flatten().count());
        // Closing the descriptor, which the owner of this `Reg` does next, takes it out of epoll.
        drop(wakers);
    }
}

fn outside() -> io::Error {
    io::Error::other("rt2: a socket was used outside the runtime that opened it")
}

fn os(rc: libc::c_int) -> io::Result<()> {
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn sockaddr(addr: SocketAddr) -> (libc::sockaddr_storage, libc::socklen_t) {
    // SAFETY: sockaddr_storage is a C struct of integers, for which zero is a valid value.
    let mut storage: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
    let len = match addr {
        SocketAddr::V4(v4) => {
            let sin = libc::sockaddr_in {
                sin_family: libc::sa_family_t::try_from(libc::AF_INET).expect("AF_INET"),
                sin_port: v4.port().to_be(),
                sin_addr: libc::in_addr { s_addr: u32::from_ne_bytes(v4.ip().octets()) },
                sin_zero: [0; 8],
                #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
                sin_len: 0,
            };
            // SAFETY: sockaddr_storage is large and aligned enough for every sockaddr type.
            unsafe { ptr::from_mut(&mut storage).cast::<libc::sockaddr_in>().write(sin) };
            size_of::<libc::sockaddr_in>()
        }
        SocketAddr::V6(v6) => {
            let sin6 = libc::sockaddr_in6 {
                sin6_family: libc::sa_family_t::try_from(libc::AF_INET6).expect("AF_INET6"),
                sin6_port: v6.port().to_be(),
                sin6_flowinfo: v6.flowinfo(),
                sin6_addr: libc::in6_addr { s6_addr: v6.ip().octets() },
                sin6_scope_id: v6.scope_id(),
                #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
                sin6_len: 0,
            };
            // SAFETY: as above.
            unsafe { ptr::from_mut(&mut storage).cast::<libc::sockaddr_in6>().write(sin6) };
            size_of::<libc::sockaddr_in6>()
        }
    };
    (storage, libc::socklen_t::try_from(len).expect("socklen"))
}

/// Start a connection without waiting for it.
fn start_connect(addr: SocketAddr) -> io::Result<std::net::TcpStream> {
    let domain = if addr.is_ipv4() { libc::AF_INET } else { libc::AF_INET6 };
    #[cfg(target_os = "linux")]
    let kind = libc::SOCK_STREAM | libc::SOCK_CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let kind = libc::SOCK_STREAM;
    // SAFETY: a plain syscall; the result is checked before it is owned.
    let fd = unsafe { libc::socket(domain, kind, 0) };
    os(fd)?;
    // SAFETY: `fd` is a new TCP socket that nothing else owns.
    let stream = unsafe { std::net::TcpStream::from_raw_fd(fd) };
    stream.set_nonblocking(true)?;
    let (sa, len) = sockaddr(addr);
    // SAFETY: `fd` is our socket and `sa` holds a socket address of `len` bytes.
    match os(unsafe { libc::connect(fd, ptr::from_ref(&sa).cast(), len) }) {
        Err(e) if e.raw_os_error() != Some(libc::EINPROGRESS) => Err(e),
        _ => Ok(stream),
    }
}

/// One receive. Also tells how many bytes the socket still holds, if the kernel says so: Linux does once
/// `TCP_INQ` is set, and then a message that fills `b` exactly needs no second call to learn that nothing is left.
#[cfg(target_os = "linux")]
fn recv(s: &std::net::TcpStream, b: &mut [u8]) -> io::Result<(usize, Option<libc::c_int>)> {
    #[repr(C, align(8))]
    struct Control([u8; 64]);
    let mut control = Control([0; 64]);
    let mut iov = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() };
    // SAFETY: msghdr is a C struct of integers and pointers, for which zero is a valid value.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.0.as_mut_ptr().cast();
    msg.msg_controllen = 64;
    // SAFETY: `msg` points at one live buffer, `b`, and at a live control buffer of the length it names.
    let n = unsafe { libc::recvmsg(s.as_raw_fd(), &mut msg, 0) };
    let n = usize::try_from(n).map_err(|_| io::Error::last_os_error())?;
    // SAFETY: `msg` was filled by the kernel; the first header, if any, is inside `control`, which is aligned for it.
    let left = unsafe {
        let c = libc::CMSG_FIRSTHDR(&msg);
        if c.is_null() || (*c).cmsg_level != libc::IPPROTO_TCP || (*c).cmsg_type != TCP_CM_INQ {
            None
        } else {
            Some(libc::CMSG_DATA(c).cast::<libc::c_int>().read_unaligned())
        }
    };
    Ok((n, left))
}

/// `TCP_INQ` and `TCP_CM_INQ` of the kernel's `linux/tcp.h`.
#[cfg(target_os = "linux")]
const TCP_CM_INQ: libc::c_int = 36;

#[cfg(target_os = "linux")]
fn ask_for_inq(fd: RawFd) {
    let on: libc::c_int = 1;
    let len = libc::socklen_t::try_from(size_of::<libc::c_int>()).expect("socklen");
    // A kernel before 4.18 refuses. Reads then work as they do without it, so the result does not matter.
    // SAFETY: `fd` is a live socket and `on` a live c_int of `len` bytes.
    let _ = unsafe { libc::setsockopt(fd, libc::IPPROTO_TCP, TCP_CM_INQ, ptr::from_ref(&on).cast(), len) };
}

#[cfg(not(target_os = "linux"))]
fn recv(mut s: &std::net::TcpStream, b: &mut [u8]) -> io::Result<(usize, Option<libc::c_int>)> {
    Ok((s.read(b)?, None))
}

/// Async TCP listener. One task at a time may wait in [`TcpListener::accept`]: of two, only the last is woken.
pub struct TcpListener {
    // Before `inner`, so that the socket leaves the runtime before its descriptor is closed.
    reg: Reg,
    inner: std::net::TcpListener,
}

impl TcpListener {
    /// `addr` is an IP address and a port. A host name is refused, since looking it up would block the core.
    #[allow(clippy::unused_async, reason = "same shape as the other runtimes' listeners, which the harness macro awaits")]
    pub async fn bind(addr: &str) -> io::Result<Self> {
        let addr: SocketAddr = addr
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "rt2: bind needs an IP address and a port"))?;
        let inner = std::net::TcpListener::bind(addr)?;
        inner.set_nonblocking(true)?;
        Ok(TcpListener { reg: Reg::new(inner.as_raw_fd())?, inner })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        let (s, a) = poll_fn(|cx| self.reg.poll(cx, false, || self.inner.accept())).await?;
        s.set_nonblocking(true)?;
        Ok((TcpStream::from_std(s)?, a))
    }
}

/// Async TCP stream. It belongs to the runtime that opened it.
/// One task at a time may wait to read, and one to write: of two that wait for the same, only the last is woken.
///
/// With `Config::batch_io`, `write_all` may return before the kernel has the bytes. They go out when the task has
/// no more input in hand, at the latest when its poll ends; [`TcpStream::flush`] waits for that. An error shows up
/// in the next call. Dropping the stream does not lose accepted bytes while its runtime runs.
pub struct TcpStream {
    // Before `inner`, as in `TcpListener`.
    reg: Reg,
    /// `None` only while dropping.
    inner: Option<std::net::TcpStream>,
    /// Bytes read ahead of the caller: `ahead[from..to]`. Allocated by the first read that uses it.
    ahead: Box<[u8]>,
    from: usize,
    to: usize,
}

impl TcpStream {
    /// `s` must be non-blocking.
    fn from_std(s: std::net::TcpStream) -> io::Result<Self> {
        #[cfg(target_os = "linux")]
        ask_for_inq(s.as_raw_fd());
        Ok(TcpStream { reg: Reg::new(s.as_raw_fd())?, inner: Some(s), ahead: Box::default(), from: 0, to: 0 })
    }

    fn sock(&self) -> &std::net::TcpStream {
        self.inner.as_ref().expect("only drop takes the socket")
    }

    pub async fn connect(addr: SocketAddr) -> io::Result<Self> {
        let s = Self::from_std(start_connect(addr)?)?;
        poll_fn(|cx| {
            s.reg.poll(cx, true, || {
                if let Some(e) = s.sock().take_error()? {
                    return Err(e);
                }
                match s.sock().peer_addr() {
                    // Not connected and no error: still on its way.
                    Err(e) if e.kind() == io::ErrorKind::NotConnected => Err(io::ErrorKind::WouldBlock.into()),
                    r => r.map(drop),
                }
            })
        })
        .await?;
        Ok(s)
    }

    pub fn set_nodelay(&self, v: bool) -> io::Result<()> {
        self.sock().set_nodelay(v)
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.sock().local_addr()
    }

    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.sock().peer_addr()
    }

    /// Close one or both directions. The peer sees the end of the stream after the data written so far.
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        if how != Shutdown::Read && self.reg.held() > 0 {
            self.reg.flush()?;
            if self.reg.held() > 0 {
                self.reg.io.inner.borrow_mut().sources[at(self.reg.index)].out.shut = true;
                return if how == Shutdown::Both { self.sock().shutdown(Shutdown::Read) } else { Ok(()) };
            }
        }
        self.sock().shutdown(how)
    }

    /// Bytes that have been read ahead and can be taken without a call into the kernel.
    pub fn buffered(&self) -> usize {
        self.to - self.from
    }

    fn poll_socket_read(reg: &Reg, sock: &std::net::TcpStream, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        let (n, left) = match reg.poll(cx, false, || recv(sock, b)) {
            Poll::Ready(Ok(r)) => r,
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Pending => return Poll::Pending,
        };
        if n < b.len() || left == Some(0) {
            reg.emptied();
        }
        Poll::Ready(Ok(n))
    }

    pub fn poll_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        if self.buffered() == 0 {
            if let Some(e) = self.reg.take_error() {
                return Poll::Ready(Err(e));
            }
            let sock = self.inner.as_ref().expect("only drop takes the socket");
            if !self.reg.io.read_ahead || b.len() >= READ_AHEAD || b.is_empty() {
                return Self::poll_socket_read(&self.reg, sock, cx, b);
            }
            if self.ahead.is_empty() {
                self.ahead = vec![0; READ_AHEAD].into_boxed_slice();
            }
            (self.from, self.to) = (0, 0);
            match Self::poll_socket_read(&self.reg, sock, cx, &mut self.ahead) {
                Poll::Ready(Ok(n)) => self.to = n,
                r => return r,
            }
        } else if !self.reg.io.is_current() {
            return Poll::Ready(Err(outside()));
        } else if !self.reg.io.may_go_on(cx) {
            return Poll::Pending;
        } else {
            self.reg.io.count();
        }
        let n = b.len().min(self.buffered());
        b[..n].copy_from_slice(&self.ahead[self.from..self.from + n]);
        self.from += n;
        Poll::Ready(Ok(n))
    }

    pub fn poll_write(&mut self, cx: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        let more_input = self.reg.io.batch && self.buffered() > 0;
        let held = self.reg.held();
        if held == 0 && (!more_input || b.len() >= HOLD_MAX) {
            if let Some(e) = self.reg.take_error() {
                return Poll::Ready(Err(e));
            }
            let sock = self.sock();
            return self.reg.poll(cx, true, || (&*sock).write(b));
        }
        if !self.reg.io.is_current() {
            return Poll::Ready(Err(outside()));
        }
        if !self.reg.io.may_go_on(cx) {
            return Poll::Pending;
        }
        if held + b.len() > HOLD_MAX {
            // Make room first. What is held must leave before `b`.
            return match self.poll_flush(cx) {
                Poll::Ready(Ok(())) => self.poll_write(cx, b),
                Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
                Poll::Pending => Poll::Pending,
            };
        }
        self.reg.io.count();
        self.reg.hold(b);
        if !more_input {
            if let Err(e) = self.reg.flush() {
                return Poll::Ready(Err(e));
            }
        }
        Poll::Ready(Ok(b.len()))
    }

    /// Ready when the kernel has every byte written so far.
    pub fn poll_flush(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.reg.held() > 0 {
            self.reg.flush()?;
        }
        if self.reg.held() == 0 {
            return Poll::Ready(self.reg.take_error().map_or(Ok(()), Err));
        }
        if !self.reg.io.is_current() {
            return Poll::Ready(Err(outside()));
        }
        self.reg.wait(cx, true);
        Poll::Pending
    }

    pub async fn flush(&mut self) -> io::Result<()> {
        poll_fn(|cx| self.poll_flush(cx)).await
    }

    /// Read what is there, at least one byte. 0 is the end of the stream (or an empty `b`).
    pub fn read<'a>(&'a mut self, b: &'a mut [u8]) -> impl Future<Output = io::Result<usize>> + 'a {
        poll_fn(move |cx| self.poll_read(cx, b))
    }

    /// Not safe to cancel: bytes read before the future is dropped are lost.
    pub async fn read_exact(&mut self, b: &mut [u8]) -> io::Result<()> {
        let mut n = 0;
        while n < b.len() {
            match poll_fn(|cx| self.poll_read(cx, &mut b[n..])).await? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                k => n += k,
            }
        }
        Ok(())
    }

    /// Not safe to cancel: a part of `b` may have been written.
    pub async fn write_all(&mut self, b: &[u8]) -> io::Result<()> {
        let mut n = 0;
        while n < b.len() {
            match poll_fn(|cx| self.poll_write(cx, &b[n..])).await? {
                0 => return Err(io::ErrorKind::WriteZero.into()),
                k => n += k,
            }
        }
        Ok(())
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        if self.reg.held() == 0 {
            return;
        }
        let mut inner = self.reg.io.inner.borrow_mut();
        inner.flush(self.reg.index);
        let out = &mut inner.sources[at(self.reg.index)].out;
        if out.held() > 0 {
            out.lingering = self.inner.take();
        }
    }
}

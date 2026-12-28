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
//! A read offers the kernel the caller's buffer and, behind it, a spare one of the runtime (`Config::read_ahead`).
//! What the caller asked for lands where it belongs without a second copy, and what came with it is served to the
//! next reads without a call. A stream holds such a buffer only while it has unread bytes in it.

// Not `mod io`: that name is `std::io` here.
#[cfg(feature = "rt2-io")]
#[path = "net/io.rs"]
pub(super) mod std_io;

use std::cell::{Cell, RefCell};
use std::future::{poll_fn, Future};
use std::io::{self, IoSliceMut, Read, Write};
use std::marker::PhantomData;
use std::net::{Shutdown, SocketAddr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::ptr;
use std::rc::Rc;
use std::task::{ready, Context, Poll, Waker};

/// Most bytes a stream reads ahead of its caller. A read of at least this size does not read ahead.
const READ_AHEAD: usize = 32 * 1024;
/// Socket calls and sleeps a task may complete in one poll before it has to let the others run.
const CALLS_PER_POLL: u32 = 128;
/// The share is kept in parts of a call. A read that takes bytes out of the runtime's buffer costs one part, since it
/// does not enter the kernel, and all else costs a whole call. Such a read must not be free: the share is also what
/// brings a task back to its other futures and the loop back to its timers.
const PARTS_PER_CALL: u32 = 4;
const SHARE: u32 = CALLS_PER_POLL * PARTS_PER_CALL;

/// Token of the eventfd that wakes a parked runtime.
pub(crate) const TOKEN_WAKE: u64 = u64::MAX;
/// Token of the timerfd.
pub(crate) const TOKEN_TIMER: u64 = u64::MAX - 1;

#[derive(Default)]
struct Dir {
    /// A call may do something: the last one did not empty the socket, or an event (epoll) or the next idle
    /// turn (direct) came since.
    ready: bool,
    /// Epoll only: the peer closed this direction, the socket failed or it has urgent data, at which a read ends early.
    /// That edge comes once, so it is kept until a call finds nothing: a short read does not mean "empty" here.
    closed: bool,
    waker: Option<Waker>,
}

struct Source {
    generation: u32,
    /// -1 when the slot is free.
    fd: RawFd,
    read: Dir,
    write: Dir,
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
}

impl Inner {
    /// Give the slot back. The wakers must be out already.
    fn free(&mut self, index: u32) {
        let s = &mut self.sources[at(index)];
        s.fd = -1;
        s.generation = s.generation.wrapping_add(1);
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
    read_ahead: bool,
    /// Read-ahead buffers that no stream holds. Never more than one above the most streams that had unread bytes at one time.
    spare: RefCell<Vec<Box<[u8]>>>,
    /// Times the loop looked at the sockets.
    #[cfg(test)]
    pub(crate) looks: Cell<u64>,
    /// Calls that sockets made into the kernel.
    #[cfg(test)]
    pub(crate) kernel_calls: Cell<u64>,
    /// Parts of a call that the running poll has used. At most `SHARE`.
    used: Cell<u32>,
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
    let flags = libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP | libc::EPOLLPRI;
    epoll_add(ep, source.fd, flags, u64::from(index) | (u64::from(source.generation) << 32))?;
    Ok(())
}

/// Wake what is left of a batch when a foreign waker panicked in the middle of it, before the panic goes on: a waker or
/// an edge that is dropped here would leave its task waiting for good.
#[cold]
fn wake_all(wakers: impl Iterator<Item = Waker>) {
    for w in wakers {
        if let Err(p) = catch_unwind(AssertUnwindSafe(|| w.wake())) {
            super::discard(p);
        }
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
    pub(crate) fn new(uid: u64, direct_max: usize, read_ahead: bool, epoll: Option<OwnedFd>) -> Self {
        Io {
            uid,
            direct_max,
            inner: RefCell::new(Inner { sources: Vec::new(), free: Vec::new(), live: 0, epoll }),
            waiting: Cell::new(0),
            read_ahead,
            spare: RefCell::new(Vec::new()),
            #[cfg(test)]
            looks: Cell::new(0),
            #[cfg(test)]
            kernel_calls: Cell::new(0),
            used: Cell::new(0),
            scratch: Cell::new(Vec::new()),
        }
    }

    pub(crate) fn has_waiters(&self) -> bool {
        self.waiting.get() > 0
    }

    /// To be called when a task's poll has ended. Returns the units of work in what it completed: four calls are one.
    #[inline]
    pub(crate) fn end_of_poll(&self) -> usize {
        usize::try_from(self.used.replace(0) / (4 * PARTS_PER_CALL)).expect("at most SHARE")
    }

    /// False: the running task has had its share of this turn, and it is queued again behind the others.
    #[inline]
    fn may_go_on(&self, cx: &mut Context<'_>) -> bool {
        self.may_use(PARTS_PER_CALL, cx)
    }

    /// As `may_go_on`, for something that costs `parts` of a call.
    #[inline]
    fn may_use(&self, parts: u32, cx: &mut Context<'_>) -> bool {
        if self.used.get() + parts > SHARE {
            self.refuse(cx);
            return false;
        }
        true
    }

    /// Something has to wait for the next poll of the running task for want of share. So has everything after it that
    /// counts: if a read from a buffer still went through, a `select` in a loop could take the read each time and never
    /// come back to a sleep that it asked first.
    #[cold]
    pub(crate) fn refuse(&self, cx: &mut Context<'_>) {
        self.use_up_rest();
        cx.waker().wake_by_ref();
    }

    /// As `refuse`, for a place that must not run a waker.
    pub(crate) fn use_up_rest(&self) {
        self.used.set(SHARE);
    }

    /// No whole call is left. Up to three reads from a buffer may be, if nothing was refused yet.
    #[inline]
    pub(crate) fn is_full(&self) -> bool {
        self.used.get() + PARTS_PER_CALL > SHARE
    }

    /// Count one call or sleep that is complete. One that has to wait is free: a task that waits for more sockets than
    /// a share has calls must still get to the last of them.
    #[inline]
    pub(crate) fn count(&self) {
        self.use_up(PARTS_PER_CALL);
    }

    #[inline]
    fn use_up(&self, parts: u32) {
        self.used.set(self.used.get() + parts);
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
            inner.sources.push(Source { generation: 0, fd: -1, read: Dir::default(), write: Dir::default() });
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
            for s in &mut inner.sources {
                for d in [&mut s.read, &mut s.write] {
                    if let Some(w) = d.waker.take() {
                        d.ready = true;
                        wakers.push(w);
                    }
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
        let Some(s) = inner.sources.get_mut(index).filter(|s| s.fd >= 0 && u64::from(s.generation) == token >> 32) else {
            return [None, None];
        };
        let has = |f: i32| events & bits(f) != 0;
        let failed = has(libc::EPOLLERR | libc::EPOLLHUP);
        let mut out = [None, None];
        if failed || has(libc::EPOLLIN | libc::EPOLLRDHUP | libc::EPOLLPRI) {
            s.read.ready = true;
            s.read.closed |= failed || has(libc::EPOLLRDHUP | libc::EPOLLPRI);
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
            ready!(count_call(cx));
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
                #[cfg(test)]
                self.io.kernel_calls.set(self.io.kernel_calls.get() + 1);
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
            inner.free(self.index);
            wakers
        };
        self.io.waiting.set(self.io.waiting.get() - wakers.iter().flatten().count());
        // The owner of this `Reg` closes the descriptor next, which takes it out of epoll unless there is a duplicate.
        // With one, events still come and may end a park, but `on_ready` drops them: the generation is an old one.
        drop(wakers);
    }
}

/// The error for a call on a socket of another runtime. The caller counts it first, on the runtime that runs now.
/// It does not count by itself, because in that form every read and write was a few instructions longer.
#[cold]
#[inline(never)]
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

/// The `accept` calls that wait on one listener, and the waker of the task that makes them.
#[derive(Default)]
struct Accepting {
    count: Cell<usize>,
    waker: Cell<Option<Waker>>,
}

/// One `accept` call.
struct Accept<'a> {
    on: &'a Accepting,
    counted: bool,
}

impl Accept<'_> {
    /// False if the calls before this one are to wake another task. The socket has room for one waker, so with this
    /// task's in it they would never be woken.
    fn may_wait(&mut self, waker: &Waker) -> bool {
        let others = self.on.count.get() > usize::from(self.counted);
        // Out of the cell while `will_wake` and `clone` run, which may be code of another library.
        let old = self.on.waker.take();
        let same = old.as_ref().is_some_and(|w| w.will_wake(waker));
        if others && !same {
            self.on.waker.set(old);
            return false;
        }
        self.on.waker.set(if same { old } else { Some(waker.clone()) });
        if !self.counted {
            self.counted = true;
            self.on.count.set(self.on.count.get() + 1);
        }
        true
    }
}

impl Drop for Accept<'_> {
    fn drop(&mut self) {
        if self.counted {
            self.on.count.set(self.on.count.get() - 1);
            if self.on.count.get() == 0 {
                drop(self.on.waker.take());
            }
        }
    }
}

/// Count a `bind`, or an error that comes without a wait, like a call that `Reg::poll` makes: a task that tries again at
/// once has to leave its poll at some point, or the others never get their turn. Outside a runtime nothing gives a new
/// share, so there it is not counted.
#[cold]
fn count_call(cx: &mut Context<'_>) -> Poll<()> {
    if let Some(io) = crate::rt2::with_local_if_present(|l| l.io.clone()) {
        if !io.may_go_on(cx) {
            return Poll::Pending;
        }
        io.count();
    }
    Poll::Ready(())
}

/// Gives `e` back, an error that came without a wait, once the task has a call left for it.
pub(super) async fn failed_at_once(e: io::Error) -> io::Error {
    poll_fn(count_call).await;
    e
}

/// The answer to an `accept` that may not wait.
#[cold]
fn refuse<T>(io: &Io, cx: &mut Context<'_>) -> Poll<io::Result<T>> {
    ready!(count_call(cx));
    // First: on another runtime that is the error that helps, not that another task waits.
    if !io.is_current() {
        return Poll::Ready(Err(outside()));
    }
    Poll::Ready(Err(io::Error::new(io::ErrorKind::ResourceBusy, "rt2: another accept waits on this listener with another waker")))
}

/// Async TCP listener. One task at a time may wait in [`TcpListener::accept`].
pub struct TcpListener {
    // Before `inner`, so that the socket leaves the runtime before its descriptor is closed.
    reg: Reg,
    inner: std::net::TcpListener,
    accepting: Accepting,
}

impl TcpListener {
    /// `addr` is an IP address and a port. A host name is refused, since looking it up would block the core.
    ///
    /// It never waits for the network, but it counts as one of the 128 calls a task has in one poll. When they are used
    /// up it answers `Pending`, and binds in the next poll.
    pub async fn bind(addr: &str) -> io::Result<Self> {
        // Before the socket is opened, so that nothing has to be kept or closed if the task waits here.
        poll_fn(count_call).await;
        let addr: SocketAddr = addr
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "rt2: bind needs an IP address and a port"))?;
        let inner = std::net::TcpListener::bind(addr)?;
        inner.set_nonblocking(true)?;
        Ok(TcpListener { reg: Reg::new(inner.as_raw_fd())?, inner, accepting: Accepting::default() })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    /// While one task waits here, a call from another task is an error of the kind `ResourceBusy`: only one of them
    /// could be woken. Calls that one task polls with one waker, as `join` and `select` do, may wait together.
    /// A call keeps its place until it is done or dropped, also if nobody polls it any more.
    pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        let mut call = Accept { on: &self.accepting, counted: false };
        let (s, a) = poll_fn(|cx| {
            if !call.may_wait(cx.waker()) {
                return refuse(&self.reg.io, cx);
            }
            self.reg.poll(cx, false, || self.inner.accept())
        })
        .await?;
        s.set_nonblocking(true)?;
        Ok((TcpStream::from_std(s)?, a))
    }
}

/// For socket options.
impl AsFd for TcpListener {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.inner.as_fd()
    }
}

/// Async TCP stream. It belongs to the runtime that opened it.
/// One task at a time may wait to read, and one to write: of two that wait for the same, only the last is woken.
pub struct TcpStream {
    // Before `inner`, as in `TcpListener`.
    reg: Reg,
    inner: std::net::TcpStream,
    /// Bytes read ahead of the caller: `ahead[from..to]`. Empty, without memory, when there are none.
    ahead: Box<[u8]>,
    from: usize,
    to: usize,
    /// The write side was ended through `AsyncWrite::poll_close`.
    #[cfg(feature = "rt2-io")]
    write_closed: bool,
}

impl TcpStream {
    /// `s` must be non-blocking.
    fn from_std(s: std::net::TcpStream) -> io::Result<Self> {
        Ok(TcpStream {
            reg: Reg::new(s.as_raw_fd())?,
            inner: s,
            ahead: Box::default(),
            from: 0,
            to: 0,
            #[cfg(feature = "rt2-io")]
            write_closed: false,
        })
    }

    pub async fn connect(addr: SocketAddr) -> io::Result<Self> {
        let s = match start_connect(addr).and_then(Self::from_std) {
            Ok(s) => s,
            Err(e) => return Err(failed_at_once(e).await),
        };
        poll_fn(|cx| {
            s.reg.poll(cx, true, || {
                if let Some(e) = s.inner.take_error()? {
                    return Err(e);
                }
                match s.inner.peer_addr() {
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
        self.inner.set_nodelay(v)
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.inner.peer_addr()
    }

    /// Close one or both directions. The peer sees the end of the stream after the data written so far.
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        self.inner.shutdown(how)
    }

    /// Bytes that have been read ahead and can be taken without a call into the kernel.
    pub fn buffered(&self) -> usize {
        self.to - self.from
    }

    /// One call into the kernel, for `b` and for what waits behind it.
    fn poll_socket_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        let mut sock = &self.inner;
        let io = &self.reg.io;
        if !io.read_ahead || b.len() >= READ_AHEAD || b.is_empty() {
            let r = self.reg.poll(cx, false, || sock.read(b));
            if matches!(r, Poll::Ready(Ok(n)) if n < b.len()) {
                self.reg.emptied();
            }
            return r;
        }
        let mut spare = io.spare.borrow_mut().pop().unwrap_or_else(|| vec![0; READ_AHEAD].into_boxed_slice());
        let r = self.reg.poll(cx, false, || sock.read_vectored(&mut [IoSliceMut::new(b), IoSliceMut::new(&mut spare)]));
        let more = match r {
            Poll::Ready(Ok(n)) => {
                if n < b.len() + READ_AHEAD {
                    self.reg.emptied();
                }
                n.saturating_sub(b.len())
            }
            _ => 0,
        };
        if more > 0 {
            (self.ahead, self.from, self.to) = (spare, 0, more);
        } else {
            io.spare.borrow_mut().push(spare);
        }
        r.map_ok(|n| n.min(b.len()))
    }

    pub fn poll_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        if self.buffered() == 0 {
            return self.poll_socket_read(cx, b);
        }
        if !self.reg.io.is_current() {
            ready!(count_call(cx));
            return Poll::Ready(Err(outside()));
        }
        // An empty read leaves the buffer as it was, so nothing but the share would end a loop of them.
        let parts = if b.is_empty() { PARTS_PER_CALL } else { 1 };
        if !self.reg.io.may_use(parts, cx) {
            return Poll::Pending;
        }
        self.reg.io.use_up(parts);
        let n = b.len().min(self.buffered());
        b[..n].copy_from_slice(&self.ahead[self.from..self.from + n]);
        self.from += n;
        if self.buffered() == 0 {
            self.give_back();
        }
        Poll::Ready(Ok(n))
    }

    /// The read-ahead buffer goes back to the runtime.
    fn give_back(&mut self) {
        if !self.ahead.is_empty() {
            self.reg.io.spare.borrow_mut().push(std::mem::take(&mut self.ahead));
            (self.from, self.to) = (0, 0);
        }
    }

    pub fn poll_write(&mut self, cx: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        self.reg.poll(cx, true, || (&self.inner).write(b))
    }

    /// Always ready: the kernel has the bytes of a write when the write returns. For code that works with streams which
    /// hold bytes back, such as TLS.
    #[allow(clippy::unused_self, reason = "same shape as the streams that do have something to flush")]
    pub fn poll_flush(&mut self, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    pub async fn flush(&mut self) -> io::Result<()> {
        poll_fn(|cx| self.poll_flush(cx)).await
    }

    /// Read what is there, at least one byte. 0 is the end of the stream (or an empty `b`).
    pub fn read<'a>(&'a mut self, b: &'a mut [u8]) -> impl Future<Output = io::Result<usize>> + 'a {
        poll_fn(move |cx| self.poll_read(cx, b))
    }

    /// Not safe to cancel: bytes read before the future is dropped are lost.
    pub fn read_exact<'a>(&'a mut self, b: &'a mut [u8]) -> impl Future<Output = io::Result<()>> + 'a {
        ReadExact { stream: self, buf: b, done: 0 }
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

/// Written by hand, because an `async fn` moves its arguments on the first poll: two stores of 8 bytes that one load of 16
/// reads back. The CPU cannot pass them on that way, so every message waited for it: about 14 ns on the Xeons we tried.
struct ReadExact<'a> {
    stream: &'a mut TcpStream,
    buf: &'a mut [u8],
    done: usize,
}

impl Future for ReadExact<'_> {
    type Output = io::Result<()>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let me = self.get_mut();
        while me.done < me.buf.len() {
            match ready!(me.stream.poll_read(cx, &mut me.buf[me.done..]))? {
                0 => return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into())),
                k => me.done += k,
            }
        }
        Poll::Ready(Ok(()))
    }
}

/// For socket options, such as keepalive and buffer sizes.
impl AsFd for TcpStream {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.inner.as_fd()
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        self.give_back();
    }
}

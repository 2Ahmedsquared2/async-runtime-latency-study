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
use std::mem::ManuallyDrop;
use std::net::{Shutdown, SocketAddr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::ptr;
use std::rc::Rc;
use std::task::{ready, Context, Poll, Waker};
use std::time::{Duration, Instant};

/// Most bytes a stream reads ahead of its caller. A read of at least this size does not read ahead.
const READ_AHEAD: usize = 32 * 1024;
/// Most bytes a stream keeps for a joined send. A write that would pass it goes to the kernel, with the kept bytes.
const JOIN_MAX: usize = READ_AHEAD;
/// How long the runtime goes on sending for a stream that was dropped while its socket was full. A peer that never reads
/// would hold the socket for good otherwise. Short in the unit tests, which wait for it.
const ORPHAN_WAIT: Duration = if cfg!(test) { Duration::from_millis(500) } else { Duration::from_secs(30) };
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
    /// New streams join their replies: see `TcpStream::set_join_replies`.
    join_replies: bool,
    /// Read-ahead buffers that no stream holds. Never more than one above the most streams that had unread bytes at one time.
    spare: RefCell<Vec<Box<[u8]>>>,
    /// Times the loop looked at the sockets.
    #[cfg(test)]
    pub(crate) looks: Cell<u64>,
    /// Calls that sockets made into the kernel.
    #[cfg(test)]
    pub(crate) kernel_calls: Cell<u64>,
    /// Calls and sleeps that the running poll has completed. At most `CALLS_PER_POLL`.
    calls: Cell<u32>,
    /// Reused by `retry_direct`.
    scratch: Cell<Vec<Waker>>,
    /// Streams that kept bytes in the poll that runs now. They are sent when it ends.
    unsent: RefCell<Vec<Rc<Joined>>>,
    /// `unsent` is not empty: one load at the end of every poll.
    has_unsent: Cell<bool>,
    /// Streams whose socket was full at such a send. They are tried again when the sockets are looked at, and each
    /// counts in `waiting`, so that a spinning runtime keeps looking.
    stuck: RefCell<Vec<Rc<Joined>>>,
    stuck_n: Cell<usize>,
    /// The runtime is gone: nothing sends for a stream any more.
    closed: Cell<bool>,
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
    pub(crate) fn new(uid: u64, direct_max: usize, read_ahead: bool, join_replies: bool, epoll: Option<OwnedFd>) -> Self {
        Io {
            uid,
            direct_max,
            inner: RefCell::new(Inner { sources: Vec::new(), free: Vec::new(), live: 0, epoll }),
            waiting: Cell::new(0),
            read_ahead,
            join_replies,
            spare: RefCell::new(Vec::new()),
            #[cfg(test)]
            looks: Cell::new(0),
            #[cfg(test)]
            kernel_calls: Cell::new(0),
            calls: Cell::new(0),
            scratch: Cell::new(Vec::new()),
            unsent: RefCell::new(Vec::new()),
            has_unsent: Cell::new(false),
            stuck: RefCell::new(Vec::new()),
            stuck_n: Cell::new(0),
            closed: Cell::new(false),
        }
    }

    pub(crate) fn has_waiters(&self) -> bool {
        self.waiting.get() > 0
    }

    /// To be called when a task's poll has ended. Returns the units of work in what it completed: four calls are one.
    #[inline]
    pub(crate) fn end_of_poll(&self) -> usize {
        if self.has_unsent.get() {
            self.send_unsent();
        }
        usize::try_from(self.calls.replace(0) / 4).expect("at most CALLS_PER_POLL")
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

    /// `j` has bytes that are to leave when the poll ends.
    fn keep(&self, j: &Rc<Joined>) {
        if !j.listed.replace(true) {
            self.unsent.borrow_mut().push(j.clone());
            self.has_unsent.set(true);
        }
    }

    /// The poll has ended: send what its streams kept. A stream whose socket is full goes on the list of those.
    #[inline(never)]
    fn send_unsent(&self) {
        self.has_unsent.set(false);
        let mut list = self.unsent.take();
        for j in list.drain(..) {
            j.listed.set(false);
            if self.send_kept(&j, false) {
                self.wait_for_room(j);
            }
        }
        // Nothing was listed meanwhile, since no code of the program ran. The memory of the list is kept.
        self.unsent.replace(list);
    }

    /// The socket of `j` is full. The runtime sends the rest when there is room.
    fn wait_for_room(&self, j: Rc<Joined>) {
        if !j.stuck.replace(true) {
            self.stuck.borrow_mut().push(j);
            self.stuck_n.set(self.stuck_n.get() + 1);
            self.waiting.set(self.waiting.get() + 1);
        }
    }

    /// Try the streams whose socket was full. `anyway`: also those that no event has reported as having room, for a
    /// runtime that has no events.
    #[cold]
    fn retry_stuck(&self, anyway: bool) {
        let mut list = self.stuck.take();
        list.retain(|j| {
            let mut still = self.send_kept(j, anyway);
            if still && j.until.get().is_some_and(|t| Instant::now() >= t) {
                // The stream is gone and its peer has not read for too long: the rest is lost, the socket closes.
                j.clear();
                let orphan = j.orphan.borrow_mut().take();
                drop(orphan);
                still = false;
            }
            j.stuck.set(still);
            still
        });
        let gone = self.stuck_n.get() - list.len();
        self.stuck_n.set(list.len());
        self.waiting.set(self.waiting.get() - gone);
        self.stuck.replace(list);
    }

    /// Send what `j` holds, without waiting. True if bytes are left because the socket is full. An error is kept for
    /// the next write or flush of the stream, and the bytes are dropped.
    fn send_kept(&self, j: &Joined, anyway: bool) -> bool {
        if j.held() == 0 {
            return false;
        }
        let index = at(j.index.get());
        if !anyway {
            let inner = self.inner.borrow();
            let d = &inner.sources[index].write;
            if !(d.ready || d.closed) {
                return true;
            }
        }
        // SAFETY: the descriptor is open, since its stream, or the duplicate in `j.orphan`, lives as long as `j` holds
        // bytes. `ManuallyDrop` keeps this borrowed view from closing it.
        let sock = ManuallyDrop::new(unsafe { std::net::TcpStream::from_raw_fd(j.fd.get()) });
        let result = loop {
            #[cfg(test)]
            self.kernel_calls.set(self.kernel_calls.get() + 1);
            let sent = (&*sock).write(&j.buf.borrow());
            match sent {
                Ok(0) => break Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    j.advance(n);
                    if j.held() == 0 {
                        break Ok(());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    let mut inner = self.inner.borrow_mut();
                    // Only an event sets these again. A runtime without events would never try this socket at the end of
                    // a poll again, so there they stay as they are.
                    if inner.epoll.is_some() {
                        let d = &mut inner.sources[index].write;
                        (d.ready, d.closed) = (false, false);
                    }
                    return true;
                }
                Err(e) => break Err(e),
            }
        };
        if let Err(e) = result {
            j.clear();
            j.end_write.set(false);
            *j.err.borrow_mut() = Some(e);
        }
        if j.end_write.replace(false) {
            // Nobody is left to tell about an error.
            let _ = sock.shutdown(Shutdown::Write);
        }
        // The stream is gone: this closes its socket, now that the last byte is out or will never be.
        let orphan = j.orphan.borrow_mut().take();
        drop(orphan);
        false
    }

    /// The runtime is dropped. Bytes that full sockets still refuse are lost, and the sockets of streams that are gone
    /// are closed.
    pub(crate) fn close(&self) {
        self.closed.set(true);
        self.has_unsent.set(false);
        let lists = [self.unsent.take(), self.stuck.take()];
        self.waiting.set(self.waiting.get() - self.stuck_n.replace(0));
        for j in lists.iter().flatten() {
            j.clear();
            j.listed.set(false);
            j.stuck.set(false);
            let orphan = j.orphan.borrow_mut().take();
            drop(orphan);
        }
    }

    /// Streams whose socket was full when the runtime sent for them.
    #[cfg(test)]
    pub(crate) fn stuck(&self) -> usize {
        self.stuck_n.get()
    }

    /// Before the loop waits: send what was kept outside the poll of a task, by a waker of another library that polls
    /// when it is woken. No end of a poll follows such a write.
    #[inline]
    pub(crate) fn before_wait(&self) {
        if self.has_unsent.get() {
            self.send_unsent();
        }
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

    /// `in_place`: the socket takes the place of one that is about to go, so it is not one too many for direct calls.
    fn add(self: &Rc<Self>, fd: RawFd, in_place: bool) -> io::Result<Reg> {
        let mut inner = self.inner.borrow_mut();
        let inner = &mut *inner;
        #[cfg(target_os = "linux")]
        if inner.epoll.is_none() && inner.live >= self.direct_max && !in_place {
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
        self.waiting.set(self.stuck_n.get());
        {
            let mut batch = Wakers(wakers.drain(..));
            for w in batch.0.by_ref() {
                w.wake();
            }
        }
        self.scratch.set(wakers);
        if self.stuck_n.get() > 0 {
            self.retry_stuck(true);
        }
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
        if self.stuck_n.get() > 0 {
            // An event may have said that one of the full sockets has room, or its stream has sent the bytes itself.
            // A socket that is still full costs no call here.
            self.retry_stuck(false);
        }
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

/// What a stream that joins its replies has kept back: bytes that a write reported as written and the kernel does not
/// have yet. The runtime shares it, to send them when the poll ends and, after a full socket, when there is room.
struct Joined {
    /// The choice is on. Bytes may be left after it was turned off.
    on: Cell<bool>,
    /// What is still to go, in the order of the writes.
    buf: RefCell<Vec<u8>>,
    /// The socket and its place in `Io`: those of the stream, or of `orphan`.
    fd: Cell<RawFd>,
    index: Cell<u32>,
    /// In `Io::unsent`.
    listed: Cell<bool>,
    /// In `Io::stuck`.
    stuck: Cell<bool>,
    /// The error of a send that the runtime made. The next write or flush of the stream returns it.
    err: RefCell<Option<io::Error>>,
    /// The write side has ended or is to end: nothing more is kept.
    ended: Cell<bool>,
    /// The write side ends when the last byte is out: it was to end while the socket was full.
    end_write: Cell<bool>,
    /// For an orphan: when the runtime gives up.
    until: Cell<Option<Instant>>,
    /// The stream was dropped while its socket was full: a duplicate of the socket with a place of its own, which the
    /// runtime closes when the last byte is out. The kernel does the same for a socket that is closed with bytes unsent.
    orphan: RefCell<Option<(Reg, std::net::TcpStream)>>,
}

impl Joined {
    fn held(&self) -> usize {
        self.buf.borrow().len()
    }

    fn clear(&self) {
        self.buf.borrow_mut().clear();
    }

    /// The kernel took `n` of the held bytes. The rest moves to the front, so the memory is bounded by what may be held:
    /// at most 32 KB to move, and only after a socket was full.
    fn advance(&self, n: usize) {
        self.buf.borrow_mut().drain(..n);
    }

    /// Nothing held, nothing to report, and the write side is open: a write is an ordinary write.
    fn is_quiet(&self) -> bool {
        self.held() == 0 && !self.ended.get() && self.err.borrow().is_none()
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
        io.add(fd, false)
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
    /// Set once the program has chosen to join replies on this stream.
    joined: Option<Rc<Joined>>,
    /// The write side was ended through `AsyncWrite::poll_close`.
    #[cfg(feature = "rt2-io")]
    write_closed: bool,
}

impl TcpStream {
    /// `s` must be non-blocking.
    fn from_std(s: std::net::TcpStream) -> io::Result<Self> {
        let mut stream = TcpStream {
            reg: Reg::new(s.as_raw_fd())?,
            inner: s,
            ahead: Box::default(),
            from: 0,
            to: 0,
            joined: None,
            #[cfg(feature = "rt2-io")]
            write_closed: false,
        };
        if stream.reg.io.join_replies {
            stream.set_join_replies(true);
        }
        Ok(stream)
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
    ///
    /// Bytes that a joined stream kept go first. If the socket is full, the write side ends when the runtime has sent
    /// them.
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        if let Some(j) = &self.joined {
            if !matches!(how, Shutdown::Read) {
                j.ended.set(true);
                if j.held() > 0 {
                    return self.shutdown_behind_kept(j, how);
                }
            }
        }
        self.inner.shutdown(how)
    }

    #[cold]
    fn shutdown_behind_kept(&self, j: &Rc<Joined>, how: Shutdown) -> io::Result<()> {
        let io = &self.reg.io;
        if !io.send_kept(j, true) {
            let ended = self.inner.shutdown(how);
            // This call made the send, so it is the one that says how it went.
            return match j.err.borrow_mut().take() {
                Some(e) => Err(e),
                None => ended,
            };
        }
        if io.closed.get() {
            j.clear();
            return self.inner.shutdown(how);
        }
        j.end_write.set(true);
        io.wait_for_room(j.clone());
        if matches!(how, Shutdown::Both) {
            return self.inner.shutdown(Shutdown::Read);
        }
        Ok(())
    }

    /// Join replies: while this stream holds bytes that were read ahead, so that more requests of its peer are already
    /// here, a write to it is kept and reported as written. Kept bytes leave in one call, at the first of: the next
    /// write that finds nothing read ahead (it goes with them), the next read that has to ask the kernel, a
    /// [`flush`](Self::flush), 32 KB of them, and the end of the task's poll. Off unless the setting `join_replies` is on.
    ///
    /// The price: a reply waits for the work on the requests behind it in that poll, so call `flush` after a message
    /// that must not wait. An error of a send that comes after its write shows at the next write or flush. Nothing is
    /// kept on a runtime that does not read ahead. Turning it off leaves what is kept to leave as above.
    pub fn set_join_replies(&mut self, on: bool) {
        match &self.joined {
            Some(j) => j.on.set(on),
            None if on => {
                self.joined = Some(Rc::new(Joined {
                    on: Cell::new(true),
                    buf: RefCell::new(Vec::new()),
                    fd: Cell::new(self.inner.as_raw_fd()),
                    index: Cell::new(self.reg.index),
                    listed: Cell::new(false),
                    stuck: Cell::new(false),
                    err: RefCell::new(None),
                    ended: Cell::new(false),
                    end_write: Cell::new(false),
                    until: Cell::new(None),
                    orphan: RefCell::new(None),
                }));
            }
            None => {}
        }
    }

    /// Whether this stream joins its replies.
    pub fn join_replies(&self) -> bool {
        self.joined.as_ref().is_some_and(|j| j.on.get())
    }

    /// Bytes that writes to a joined stream reported as written and the kernel does not have yet.
    pub fn kept(&self) -> usize {
        self.joined.as_ref().map_or(0, |j| j.held())
    }

    /// Memory that the kept bytes hold.
    #[cfg(test)]
    pub(crate) fn kept_capacity(&self) -> usize {
        self.joined.as_ref().map_or(0, |j| j.buf.borrow().capacity())
    }

    /// As if the kernel had taken `n` of the kept bytes.
    #[cfg(test)]
    pub(crate) fn kernel_took(&self, n: usize) {
        self.joined.as_ref().expect("a joined stream").advance(n);
    }

    /// Bytes that have been read ahead and can be taken without a call into the kernel.
    pub fn buffered(&self) -> usize {
        self.to - self.from
    }

    /// One call into the kernel, for `b` and for what waits behind it.
    fn poll_socket_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        let mut sock = &self.inner;
        let io = &self.reg.io;
        if let Some(j) = &self.joined {
            // Nothing is read ahead any more, so nothing more will join what is kept.
            io.send_kept(j, false);
        }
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
        if !self.reg.io.may_go_on(cx) {
            return Poll::Pending;
        }
        self.reg.io.count();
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
        if let Some(j) = &self.joined {
            return self.poll_write_joined(j, cx, b);
        }
        self.reg.poll(cx, true, || (&self.inner).write(b))
    }

    /// A write to a stream that joins its replies.
    fn poll_write_joined(&self, j: &Rc<Joined>, cx: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        let keeps = j.on.get() && self.to > self.from && !b.is_empty();
        if !keeps && j.is_quiet() {
            // One request at a time: what a stream without the choice does.
            return self.reg.poll(cx, true, || (&self.inner).write(b));
        }
        let io = &self.reg.io;
        if !io.is_current() {
            ready!(count_call(cx));
            return Poll::Ready(Err(outside()));
        }
        if !io.may_go_on(cx) {
            return Poll::Pending;
        }
        if let Some(e) = self.failed_or_ended(j) {
            io.count();
            return Poll::Ready(Err(e));
        }
        let held = j.held();
        if j.ended.get() || b.is_empty() || held + b.len() > JOIN_MAX {
            // Not to be kept: behind what is held, in a call of its own. The kernel says what it thinks of a write
            // after the end of the write side.
            ready!(self.poll_send_kept(j, cx))?;
            return self.reg.poll(cx, true, || (&self.inner).write(b));
        }
        j.buf.borrow_mut().extend_from_slice(b);
        io.keep(j);
        io.count();
        if !keeps {
            // Nothing is read ahead any more: this is the last reply of its batch, and it takes the others with it in
            // one call. If the socket is full, the runtime sends the rest, as for every kept byte.
            io.send_kept(j, false);
            if let Some(e) = j.err.borrow_mut().take() {
                return Poll::Ready(Err(e));
            }
        }
        Poll::Ready(Ok(b.len()))
    }

    /// The error of a send that the runtime made for this stream, once; or that its write side is to end.
    fn failed_or_ended(&self, j: &Joined) -> Option<io::Error> {
        if let Some(e) = j.err.borrow_mut().take() {
            return Some(e);
        }
        j.end_write.get().then(|| io::Error::new(io::ErrorKind::BrokenPipe, "rt2: write after the end of the write side"))
    }

    /// Ready at once unless the stream joins its replies and has kept some: the kernel has the bytes of every other
    /// write when the write returns. With kept bytes it sends them, and waits if the socket is full. For code that
    /// works with streams which hold bytes back, such as TLS.
    pub fn poll_flush(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &self.joined {
            Some(j) if j.held() > 0 || j.err.borrow().is_some() => self.poll_send_kept(j, cx),
            _ => Poll::Ready(Ok(())),
        }
    }

    fn poll_send_kept(&self, j: &Joined, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let io = &self.reg.io;
        if !io.is_current() {
            ready!(count_call(cx));
            return Poll::Ready(Err(outside()));
        }
        if !io.may_go_on(cx) {
            return Poll::Pending;
        }
        if let Some(e) = j.err.borrow_mut().take() {
            io.count();
            return Poll::Ready(Err(e));
        }
        while j.held() > 0 {
            let r = {
                let buf = j.buf.borrow();
                self.reg.poll(cx, true, || (&self.inner).write(&buf))
            };
            match ready!(r) {
                Ok(0) => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                Ok(n) => j.advance(n),
                Err(e) => {
                    j.clear();
                    j.end_write.set(false);
                    return Poll::Ready(Err(e));
                }
            }
        }
        if j.end_write.replace(false) {
            // The write side was to end behind these bytes.
            self.inner.shutdown(Shutdown::Write)?;
        }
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

/// For socket options, such as keepalive and buffer sizes.
impl AsFd for TcpStream {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.inner.as_fd()
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        self.give_back();
        if let Some(j) = self.joined.take() {
            if j.held() > 0 {
                self.leave_kept(&j);
            }
        }
    }
}

impl TcpStream {
    /// The stream goes away with kept bytes: one attempt to send. If the socket is full, the runtime gets a duplicate of
    /// it and sends the rest when there is room, for `ORPHAN_WAIT` at most. Without a runtime, or without a descriptor
    /// for the duplicate, the rest is lost.
    #[cold]
    fn leave_kept(&self, j: &Rc<Joined>) {
        let io = &self.reg.io;
        if !io.send_kept(j, true) {
            return;
        }
        let orphan = if io.closed.get() { None } else { self.inner.try_clone().ok().and_then(|dup| Some((io.add(dup.as_raw_fd(), true).ok()?, dup))) };
        let Some((reg, dup)) = orphan else {
            j.clear();
            return;
        };
        j.fd.set(dup.as_raw_fd());
        j.index.set(reg.index);
        j.until.set(Some(Instant::now() + ORPHAN_WAIT));
        *j.orphan.borrow_mut() = Some((reg, dup));
        io.wait_for_room(j.clone());
    }
}

//! Non-blocking TCP for `rt2`, same surface as `mini`'s listener and stream.
//!
//! While the owner spins (`idle: never_park`) a WouldBlock stores the waker and
//! the run loop retries the call on the next turn: poll mode, no epoll. In
//! `park` and `prewake` the fd is registered with edge-triggered epoll and the
//! owner waits in `epoll_wait` with the eventfd and the timerfd.

use std::collections::HashMap;
use std::future::Future;
use std::io::{self, Read, Write};
use std::mem::MaybeUninit;
use std::net::{SocketAddr, ToSocketAddrs};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::pin::Pin;
use std::ptr;
use std::task::{Context, Poll, Waker};

struct Wait {
    read: Option<Waker>,
    write: Option<Waker>,
}

pub(crate) struct Io {
    waits: HashMap<RawFd, Wait>,
    registered: HashMap<RawFd, ()>,
}

impl Io {
    pub(crate) fn new() -> Self {
        Io { waits: HashMap::new(), registered: HashMap::new() }
    }

    fn wait(&mut self, fd: RawFd, write: bool, waker: &Waker) {
        let slot = self.waits.entry(fd).or_insert(Wait { read: None, write: None });
        if write {
            slot.write = Some(waker.clone());
        } else {
            slot.read = Some(waker.clone());
        }
    }

    fn take_all(&mut self) -> Vec<Waker> {
        let mut out = Vec::new();
        for wait in self.waits.values_mut() {
            if let Some(w) = wait.read.take() {
                out.push(w);
            }
            if let Some(w) = wait.write.take() {
                out.push(w);
            }
        }
        out
    }

    #[cfg(target_os = "linux")]
    fn take_ready(&mut self, fd: RawFd, events: u32) -> Vec<Waker> {
        let Some(wait) = self.waits.get_mut(&fd) else {
            return Vec::new();
        };
        let err = events & ev_bits(epoll_err_flags());
        let mut out = Vec::new();
        if events & ev_bits(libc::EPOLLIN) != 0 || err != 0 {
            if let Some(w) = wait.read.take() {
                out.push(w);
            }
        }
        if events & ev_bits(libc::EPOLLOUT) != 0 || err != 0 {
            if let Some(w) = wait.write.take() {
                out.push(w);
            }
        }
        out
    }

    pub(crate) fn has_waiters(&self) -> bool {
        self.waits.values().any(|w| w.read.is_some() || w.write.is_some())
    }

    fn remove(&mut self, fd: RawFd) {
        self.waits.remove(&fd);
        self.registered.remove(&fd);
    }
}

#[cfg(target_os = "linux")]
fn ev_bits(flags: i32) -> u32 {
    // libc gives epoll flags as i32, and EPOLLET is bit 31, so it is negative: reinterpret the bits, do not convert.
    flags.cast_unsigned()
}

#[cfg(target_os = "linux")]
fn epoll_err_flags() -> i32 {
    libc::EPOLLERR | libc::EPOLLHUP | libc::EPOLLRDHUP
}

fn would_block(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock
}

pub(crate) fn poll_mode() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    crate::rt2::with_local(|l| !crate::rt2::idle_parks(l.idle))
}

fn wait_io(fd: RawFd, write: bool, cx: &mut Context<'_>) {
    crate::rt2::with_local(|l| l.io.wait(fd, write, cx.waker()));
}

fn register(fd: RawFd) -> io::Result<()> {
    if poll_mode() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        crate::rt2::with_local(|l| {
            if l.io.registered.contains_key(&fd) {
                return Ok(());
            }
            let epfd = l.epfd;
            let mut ev = libc::epoll_event {
                events: ev_bits(libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLET | libc::EPOLLRDHUP),
                u64: u64::try_from(fd).expect("fd fits in u64"),
            };
            // SAFETY: `epfd` is this runtime's epoll fd; `fd` is a live socket; `ev` is a live epoll_event.
            let rc = unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut ev) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }
            l.io.registered.insert(fd, ());
            Ok(())
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = fd;
        Ok(())
    }
}

fn deregister(fd: RawFd) {
    crate::rt2::with_local_if_present(|l| {
        #[cfg(target_os = "linux")]
        if l.epfd >= 0 && l.io.registered.contains_key(&fd) {
            // SAFETY: removing an fd we registered. Errors ignored: close removes it too.
            unsafe {
                libc::epoll_ctl(l.epfd, libc::EPOLL_CTL_DEL, fd, ptr::null_mut());
            }
        }
        l.io.remove(fd);
    });
}

pub(crate) fn retry_waiters() {
    let wakers = crate::rt2::with_local(|l| l.io.take_all());
    for w in wakers {
        w.wake();
    }
}

pub(crate) fn has_waiters() -> bool {
    crate::rt2::with_local(|l| l.io.has_waiters())
}

#[cfg(target_os = "linux")]
pub(crate) fn on_ready(fd: RawFd, events: u32) {
    let wakers = crate::rt2::with_local(|l| l.io.take_ready(fd, events));
    for w in wakers {
        w.wake();
    }
}

fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: F_GETFL / F_SETFL on a live socket we own.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: as above; OR in O_NONBLOCK.
    let rc = unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn so_error(fd: RawFd) -> io::Result<()> {
    let mut err: libc::c_int = 0;
    let mut len = libc::socklen_t::try_from(std::mem::size_of::<libc::c_int>()).expect("socklen");
    // SAFETY: getsockopt SO_ERROR writes a c_int into `err` and updates `len`.
    let rc = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_ERROR,
            ptr::from_mut(&mut err).cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    if err != 0 {
        return Err(io::Error::from_raw_os_error(err));
    }
    Ok(())
}

fn sockaddr(addr: SocketAddr) -> (libc::sockaddr_storage, libc::socklen_t) {
    // SAFETY: sockaddr_storage is a C struct of integers; zero is a valid start.
    let mut storage = unsafe { MaybeUninit::<libc::sockaddr_storage>::zeroed().assume_init() };
    match addr {
        SocketAddr::V4(v4) => {
            let sin = libc::sockaddr_in {
                sin_family: libc::sa_family_t::try_from(libc::AF_INET).expect("AF_INET"),
                sin_port: v4.port().to_be(),
                sin_addr: libc::in_addr { s_addr: u32::from_ne_bytes(v4.ip().octets()) },
                sin_zero: [0; 8],
                #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
                sin_len: 0,
            };
            // SAFETY: storage is large enough for sockaddr_in; we copy the bytes of `sin`.
            unsafe {
                ptr::write(ptr::from_mut(&mut storage).cast::<libc::sockaddr_in>(), sin);
            }
            let len = libc::socklen_t::try_from(std::mem::size_of::<libc::sockaddr_in>()).expect("socklen");
            (storage, len)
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
            // SAFETY: storage is large enough for sockaddr_in6; we copy the bytes of `sin6`.
            unsafe {
                ptr::write(ptr::from_mut(&mut storage).cast::<libc::sockaddr_in6>(), sin6);
            }
            let len = libc::socklen_t::try_from(std::mem::size_of::<libc::sockaddr_in6>()).expect("socklen");
            (storage, len)
        }
    }
}

fn connect_fd(addr: SocketAddr) -> io::Result<(std::net::TcpStream, bool)> {
    let domain = match addr {
        SocketAddr::V4(_) => libc::AF_INET,
        SocketAddr::V6(_) => libc::AF_INET6,
    };
    // SAFETY: creating a TCP socket owned by the returned stream.
    let fd = unsafe { libc::socket(domain, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    if let Err(e) = set_nonblocking(fd) {
        // SAFETY: closing the fd we just created after a failed setup.
        unsafe { libc::close(fd) };
        return Err(e);
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: FD_CLOEXEC on our new socket.
        let _ = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    let (sa, len) = sockaddr(addr);
    // SAFETY: `fd` is our socket; `sa` holds a sockaddr of `len` bytes.
    let rc = unsafe { libc::connect(fd, ptr::from_ref(&sa).cast(), len) };
    let in_progress = if rc == 0 {
        false
    } else {
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::EINPROGRESS) || e.kind() == io::ErrorKind::WouldBlock {
            true
        } else {
            // SAFETY: connect failed; close the unused fd.
            unsafe { libc::close(fd) };
            return Err(e);
        }
    };
    // SAFETY: `fd` is a connected or connecting TCP socket; TcpStream takes ownership.
    let stream = unsafe { std::net::TcpStream::from_raw_fd(fd) };
    Ok((stream, in_progress))
}

/// Async TCP listener. Bind/accept match `mini::TcpListener`.
pub struct TcpListener {
    inner: std::net::TcpListener,
}

impl TcpListener {
    pub async fn bind(a: &str) -> io::Result<Self> {
        let addr = a
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "rt2: bind address"))?;
        let inner = std::net::TcpListener::bind(addr)?;
        inner.set_nonblocking(true)?;
        register(inner.as_raw_fd())?;
        Ok(TcpListener { inner })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    pub async fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        std::future::poll_fn(|cx| match self.inner.accept() {
            Ok((s, a)) => Poll::Ready(TcpStream::from_std(s).map(|s| (s, a))),
            Err(e) if would_block(&e) => {
                wait_io(self.inner.as_raw_fd(), false, cx);
                // Recheck: an ET edge can arrive between WouldBlock and storing the waker.
                match self.inner.accept() {
                    Ok((s, a)) => Poll::Ready(TcpStream::from_std(s).map(|s| (s, a))),
                    Err(e) if would_block(&e) => Poll::Pending,
                    Err(e) => Poll::Ready(Err(e)),
                }
            }
            Err(e) => Poll::Ready(Err(e)),
        })
        .await
    }
}

impl Drop for TcpListener {
    fn drop(&mut self) {
        deregister(self.inner.as_raw_fd());
    }
}

/// Async TCP stream. connect/read_exact/write_all/set_nodelay match `mini`.
pub struct TcpStream {
    inner: std::net::TcpStream,
}

impl TcpStream {
    fn from_std(s: std::net::TcpStream) -> io::Result<Self> {
        s.set_nonblocking(true)?;
        register(s.as_raw_fd())?;
        Ok(TcpStream { inner: s })
    }

    pub async fn connect(a: SocketAddr) -> io::Result<Self> {
        let (inner, in_progress) = connect_fd(a)?;
        register(inner.as_raw_fd())?;
        if in_progress {
            Connect { stream: Some(inner) }.await
        } else {
            so_error(inner.as_raw_fd())?;
            Ok(TcpStream { inner })
        }
    }

    pub fn set_nodelay(&self, v: bool) -> io::Result<()> {
        self.inner.set_nodelay(v)
    }

    pub async fn read_exact(&mut self, b: &mut [u8]) -> io::Result<()> {
        let mut n = 0;
        std::future::poll_fn(|cx| loop {
            if n == b.len() {
                return Poll::Ready(Ok(()));
            }
            match self.inner.read(&mut b[n..]) {
                Ok(0) => return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into())),
                Ok(k) => n += k,
                Err(e) if would_block(&e) => {
                    wait_io(self.inner.as_raw_fd(), false, cx);
                    match self.inner.read(&mut b[n..]) {
                        Ok(0) => return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into())),
                        Ok(k) => n += k,
                        Err(e) if would_block(&e) => return Poll::Pending,
                        Err(e) => return Poll::Ready(Err(e)),
                    }
                }
                Err(e) => return Poll::Ready(Err(e)),
            }
        })
        .await
    }

    pub async fn write_all(&mut self, b: &[u8]) -> io::Result<()> {
        let mut n = 0;
        std::future::poll_fn(|cx| loop {
            if n == b.len() {
                return Poll::Ready(Ok(()));
            }
            match self.inner.write(&b[n..]) {
                Ok(0) => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                Ok(k) => n += k,
                Err(e) if would_block(&e) => {
                    wait_io(self.inner.as_raw_fd(), true, cx);
                    match self.inner.write(&b[n..]) {
                        Ok(0) => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                        Ok(k) => n += k,
                        Err(e) if would_block(&e) => return Poll::Pending,
                        Err(e) => return Poll::Ready(Err(e)),
                    }
                }
                Err(e) => return Poll::Ready(Err(e)),
            }
        })
        .await
    }
}

impl Drop for TcpStream {
    fn drop(&mut self) {
        deregister(self.inner.as_raw_fd());
    }
}

struct Connect {
    stream: Option<std::net::TcpStream>,
}

impl Future for Connect {
    type Output = io::Result<TcpStream>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let fd = self.stream.as_ref().expect("connect stream").as_raw_fd();
        match so_error(fd) {
            Ok(()) => {
                if self.stream.as_ref().expect("connect stream").peer_addr().is_ok() {
                    let inner = self.stream.take().expect("connect stream");
                    Poll::Ready(Ok(TcpStream { inner }))
                } else {
                    wait_io(fd, true, cx);
                    if self.stream.as_ref().expect("connect stream").peer_addr().is_ok() {
                        match so_error(fd) {
                            Ok(()) => {
                                let inner = self.stream.take().expect("connect stream");
                                Poll::Ready(Ok(TcpStream { inner }))
                            }
                            Err(e) => Poll::Ready(Err(e)),
                        }
                    } else {
                        Poll::Pending
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                wait_io(fd, true, cx);
                Poll::Pending
            }
            Err(e) => Poll::Ready(Err(e)),
        }
    }
}

impl Drop for Connect {
    fn drop(&mut self) {
        if let Some(s) = self.stream.take() {
            deregister(s.as_raw_fd());
        }
    }
}

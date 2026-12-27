//! The standard `futures-io` traits on [`TcpStream`], and its two halves (feature `rt2-io`).

use super::TcpStream;
use futures_io::{AsyncRead, AsyncWrite};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::io::{self, ErrorKind, IoSlice, Write};
use std::net::{Shutdown, SocketAddr};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

impl AsyncRead for TcpStream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        TcpStream::poll_read(self.get_mut(), cx, buf)
    }
}

impl TcpStream {
    /// The kernel refuses a write after a close too, also on a full socket. But while the runtime remembers the socket as
    /// full it does not ask the kernel, so without this the write would wait for the next event and only then fail.
    fn check_open(&self) -> io::Result<()> {
        if self.write_closed {
            return Err(io::Error::new(ErrorKind::BrokenPipe, "rt2: write after close"));
        }
        Ok(())
    }
}

impl AsyncWrite for TcpStream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        self.check_open()?;
        TcpStream::poll_write(self.get_mut(), cx, buf)
    }

    /// Never kept: on a stream that joins its replies, what was kept goes first, in a call of its own.
    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.check_open()?;
        std::task::ready!(TcpStream::poll_flush(&mut self, cx))?;
        self.reg.poll(cx, true, || (&self.inner).write_vectored(bufs))
    }

    /// Ready at once, unless the stream joins its replies and has kept some: see [`TcpStream::poll_flush`].
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        TcpStream::poll_flush(&mut self, cx)
    }

    /// Ends the write side only: what the peer still sends can be read. What a joined stream kept is sent first.
    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if !self.write_closed {
            std::task::ready!(TcpStream::poll_flush(&mut self, cx))?;
            match self.inner.shutdown(Shutdown::Write) {
                // The peer has reset the connection: there is nothing left to end.
                Err(e) if e.kind() != ErrorKind::NotConnected => return Poll::Ready(Err(e)),
                _ => {
                    self.write_closed = true;
                    if let Some(j) = &self.joined {
                        j.ended.set(true);
                    }
                }
            }
        }
        Poll::Ready(Ok(()))
    }
}

/// A stream that its two halves share. It is borrowed for the length of one call.
///
/// A waker that uses the other half from inside its own `wake`, `clone` or `drop` can meet that borrow, and then the
/// `RefCell` panics. That is a bug in the waker. The wakers of `rt2` do none of this. If such a waker drops the write
/// half, the write side is not ended there and then, since a panic inside a drop can abort the process: it ends when
/// the socket closes, with the read half.
struct Shared {
    stream: RefCell<TcpStream>,
    /// The write half goes away because the stream is whole again, so it must not end the write side.
    reunited: Cell<bool>,
}

/// The reading side of a [`TcpStream`], from [`TcpStream::split`].
pub struct ReadHalf {
    shared: Rc<Shared>,
}

/// The writing side of a [`TcpStream`], from [`TcpStream::split`]. Dropping it ends the write side, as closing it does.
///
/// One exception: if a waker drops it while the read half is being polled, the write side ends only when the read half
/// is dropped too. The wakers of `rt2` never do that.
pub struct WriteHalf {
    shared: Rc<Shared>,
}

/// The two halves given to [`ReadHalf::reunite`] belong to different streams. Both are in here, unchanged.
pub struct ReuniteError(pub ReadHalf, pub WriteHalf);

impl fmt::Debug for ReuniteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReuniteError").finish_non_exhaustive()
    }
}

impl fmt::Display for ReuniteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("rt2: the two halves belong to different streams")
    }
}

impl std::error::Error for ReuniteError {}

impl TcpStream {
    /// Two halves for two tasks of the same runtime. The socket closes when both are gone.
    pub fn split(self) -> (ReadHalf, WriteHalf) {
        let shared = Rc::new(Shared { stream: RefCell::new(self), reunited: Cell::new(false) });
        (ReadHalf { shared: shared.clone() }, WriteHalf { shared })
    }
}

impl ReadHalf {
    /// The whole stream again. Nothing is closed, and bytes that were read ahead are kept.
    pub fn reunite(self, write: WriteHalf) -> Result<TcpStream, ReuniteError> {
        if !Rc::ptr_eq(&self.shared, &write.shared) {
            return Err(ReuniteError(self, write));
        }
        self.shared.reunited.set(true);
        drop(write);
        match Rc::try_unwrap(self.shared) {
            Ok(shared) => Ok(shared.stream.into_inner()),
            Err(_) => unreachable!("a stream has two halves"),
        }
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.shared.stream.borrow().local_addr()
    }

    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.shared.stream.borrow().peer_addr()
    }
}

impl WriteHalf {
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.shared.stream.borrow().local_addr()
    }

    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.shared.stream.borrow().peer_addr()
    }

    pub fn set_nodelay(&self, v: bool) -> io::Result<()> {
        self.shared.stream.borrow().set_nodelay(v)
    }

    /// As [`TcpStream::set_join_replies`].
    pub fn set_join_replies(&self, on: bool) {
        self.shared.stream.borrow_mut().set_join_replies(on);
    }

    /// Whether Nagle's algorithm is off on the socket, read from the socket itself.
    pub fn nodelay(&self) -> io::Result<bool> {
        self.shared.stream.borrow().inner.nodelay()
    }
}

impl Drop for WriteHalf {
    fn drop(&mut self) {
        if !self.shared.reunited.get() {
            if let Ok(stream) = self.shared.stream.try_borrow() {
                // Nobody is left to tell about an error.
                let _ = stream.shutdown(Shutdown::Write);
            }
        }
    }
}

impl AsyncRead for ReadHalf {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        AsyncRead::poll_read(Pin::new(&mut *self.shared.stream.borrow_mut()), cx, buf)
    }
}

impl AsyncWrite for WriteHalf {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        AsyncWrite::poll_write(Pin::new(&mut *self.shared.stream.borrow_mut()), cx, buf)
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[IoSlice<'_>]) -> Poll<io::Result<usize>> {
        AsyncWrite::poll_write_vectored(Pin::new(&mut *self.shared.stream.borrow_mut()), cx, bufs)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_flush(Pin::new(&mut *self.shared.stream.borrow_mut()), cx)
    }

    fn poll_close(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_close(Pin::new(&mut *self.shared.stream.borrow_mut()), cx)
    }
}

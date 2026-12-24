//! [`HyperIo`]: hyper's read and write traits for any stream with the standard ones (feature `rt2-hyper`).

use futures_io::{AsyncRead, AsyncWrite};
use hyper::rt::ReadBufCursor;
use std::io;
use std::pin::Pin;
use std::task::{ready, Context, Poll};

/// Most bytes one read takes from the stream.
const SCRATCH: usize = 16 * 1024;

/// Gives `hyper::rt::Read` and `hyper::rt::Write` to a stream that has `AsyncRead` and `AsyncWrite` of `futures-io`:
/// a [`TcpStream`](super::TcpStream), or a TLS stream on top of one.
///
/// hyper hands out memory that may not be initialised, and the standard trait wants a plain slice. A read therefore
/// goes to a buffer of the wrapper first and is copied from there, which needs no `unsafe`.
pub struct HyperIo<T> {
    inner: T,
    scratch: Box<[u8]>,
}

impl<T> HyperIo<T> {
    pub fn new(inner: T) -> Self {
        HyperIo { inner, scratch: vec![0; SCRATCH].into_boxed_slice() }
    }

    /// The stream. Nothing is lost: the wrapper keeps no bytes between two calls.
    pub fn into_inner(self) -> T {
        self.inner
    }

    pub fn get_ref(&self) -> &T {
        &self.inner
    }

    pub fn get_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

impl<T: AsyncRead + Unpin> hyper::rt::Read for HyperIo<T> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, mut buf: ReadBufCursor<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let room = buf.remaining().min(this.scratch.len());
        if room == 0 {
            return Poll::Ready(Ok(()));
        }
        let n = ready!(Pin::new(&mut this.inner).poll_read(cx, &mut this.scratch[..room]))?;
        buf.put_slice(&this.scratch[..n]);
        Poll::Ready(Ok(()))
    }
}

impl<T: AsyncWrite + Unpin> hyper::rt::Write for HyperIo<T> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_close(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::io::Cursor;
    use hyper::rt::{Read, ReadBuf, Write};
    use std::collections::VecDeque;
    use std::io::ErrorKind;
    use std::task::Waker;

    /// Answers each call with the next step of a script, and writes down what it was asked.
    #[derive(Default)]
    struct Script {
        steps: VecDeque<Step>,
        calls: Vec<String>,
        written: Vec<u8>,
    }

    enum Step {
        Data(&'static [u8]),
        Take(usize),
        Pending,
        Fail(ErrorKind),
        Done,
    }

    impl Script {
        fn new(steps: impl IntoIterator<Item = Step>) -> HyperIo<Script> {
            HyperIo::new(Script { steps: steps.into_iter().collect(), ..Script::default() })
        }

        /// `Some` for a step that ends the call here.
        fn next(&mut self, call: String) -> Result<Step, Poll<ErrorKind>> {
            self.calls.push(call);
            match self.steps.pop_front().expect("one call more than the script has") {
                Step::Pending => Err(Poll::Pending),
                Step::Fail(kind) => Err(Poll::Ready(kind)),
                step => Ok(step),
            }
        }
    }

    impl AsyncRead for Script {
        fn poll_read(mut self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
            match self.next(format!("read {}", buf.len())) {
                Ok(Step::Data(d)) => {
                    buf[..d.len()].copy_from_slice(d);
                    Poll::Ready(Ok(d.len()))
                }
                Ok(_) => panic!("not a step of a read"),
                Err(p) => p.map(|kind| Err(kind.into())),
            }
        }
    }

    impl AsyncWrite for Script {
        fn poll_write(mut self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
            match self.next(format!("write {}", buf.len())) {
                Ok(Step::Take(n)) => {
                    self.written.extend_from_slice(&buf[..n]);
                    Poll::Ready(Ok(n))
                }
                Ok(_) => panic!("not a step of a write"),
                Err(p) => p.map(|kind| Err(kind.into())),
            }
        }

        fn poll_flush(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.next("flush".into()).map_or_else(|p| p.map(|kind| Err(kind.into())), |_| Poll::Ready(Ok(())))
        }

        fn poll_close(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.next("close".into()).map_or_else(|p| p.map(|kind| Err(kind.into())), |_| Poll::Ready(Ok(())))
        }
    }

    fn cx() -> Context<'static> {
        Context::from_waker(Waker::noop())
    }

    /// One read with room for `room` bytes, and what it gave.
    fn read<T: AsyncRead + Unpin>(io: &mut HyperIo<T>, room: usize) -> Poll<io::Result<Vec<u8>>> {
        let mut mem = vec![0xEE; room];
        let mut buf = ReadBuf::new(&mut mem);
        let r = Pin::new(io).poll_read(&mut cx(), buf.unfilled());
        r.map(|r| r.map(|()| buf.filled().to_vec()))
    }

    fn ok<T>(p: Poll<io::Result<T>>) -> T {
        match p {
            Poll::Ready(r) => r.unwrap(),
            Poll::Pending => panic!("pending"),
        }
    }

    fn kind<T>(p: Poll<io::Result<T>>) -> Option<ErrorKind> {
        match p {
            Poll::Ready(Err(e)) => Some(e.kind()),
            _ => None,
        }
    }

    #[test]
    fn every_byte_arrives_in_order_for_reads_of_any_size() {
        let sent: Vec<u8> = (0..100_000u32).map(|i| u8::try_from(i % 251).unwrap()).collect();
        for room in [1, 7, 4096, SCRATCH - 1, SCRATCH, SCRATCH + 1, 3 * SCRATCH, 200_000] {
            let mut io = HyperIo::new(Cursor::new(sent.clone()));
            let mut got = Vec::new();
            loop {
                let part = ok(read(&mut io, room));
                assert!(part.len() <= room);
                if part.is_empty() {
                    break;
                }
                got.extend(part);
            }
            assert!(got == sent, "room {room}: {} of {} bytes, or not the same ones", got.len(), sent.len());
        }
    }

    #[test]
    fn a_read_asks_for_no_more_than_there_is_room_for() {
        let mut io = Script::new([Step::Data(b"abc"), Step::Data(b"")]);
        assert_eq!(ok(read(&mut io, 10)), b"abc");
        assert_eq!(ok(read(&mut io, SCRATCH + 5)), b"");
        assert_eq!(io.get_ref().calls, ["read 10".to_string(), format!("read {SCRATCH}")]);
    }

    #[test]
    fn a_read_goes_behind_what_the_buffer_holds() {
        let mut io = Script::new([Step::Data(b"ab"), Step::Pending, Step::Data(b"c"), Step::Data(b"de")]);
        let mut mem = [0u8; 5];
        let mut buf = ReadBuf::new(&mut mem);
        ok(Pin::new(&mut io).poll_read(&mut cx(), buf.unfilled()));
        assert!(Pin::new(&mut io).poll_read(&mut cx(), buf.unfilled()).is_pending());
        assert_eq!(buf.filled(), b"ab", "a read that waits gives nothing");
        ok(Pin::new(&mut io).poll_read(&mut cx(), buf.unfilled()));
        ok(Pin::new(&mut io).poll_read(&mut cx(), buf.unfilled()));
        assert_eq!(buf.filled(), b"abcde");
        // Full now: the stream has no step left and would panic if it were asked.
        ok(Pin::new(&mut io).poll_read(&mut cx(), buf.unfilled()));
        assert_eq!(io.get_ref().calls, ["read 5", "read 3", "read 3", "read 2"]);
    }

    #[test]
    fn errors_pass_through() {
        let mut io = Script::new([ErrorKind::ConnectionReset, ErrorKind::BrokenPipe, ErrorKind::TimedOut, ErrorKind::Other].map(Step::Fail));
        assert_eq!(kind(read(&mut io, 8)), Some(ErrorKind::ConnectionReset));
        assert_eq!(kind(Pin::new(&mut io).poll_write(&mut cx(), b"x")), Some(ErrorKind::BrokenPipe));
        assert_eq!(kind(Pin::new(&mut io).poll_flush(&mut cx())), Some(ErrorKind::TimedOut));
        assert_eq!(kind(Pin::new(&mut io).poll_shutdown(&mut cx())), Some(ErrorKind::Other));
    }

    #[test]
    fn writes_flushes_and_the_shutdown_reach_the_stream() {
        let mut io = Script::new([Step::Take(2), Step::Pending, Step::Take(3), Step::Pending, Step::Done, Step::Pending, Step::Done]);
        assert_eq!(ok(Pin::new(&mut io).poll_write(&mut cx(), b"hello")), 2, "a short write is reported as one");
        assert!(Pin::new(&mut io).poll_write(&mut cx(), b"llo").is_pending());
        assert_eq!(ok(Pin::new(&mut io).poll_write(&mut cx(), b"llo")), 3);
        assert!(Pin::new(&mut io).poll_flush(&mut cx()).is_pending());
        ok(Pin::new(&mut io).poll_flush(&mut cx()));
        assert!(Pin::new(&mut io).poll_shutdown(&mut cx()).is_pending());
        ok(Pin::new(&mut io).poll_shutdown(&mut cx()));
        assert!(!io.is_write_vectored());
        io.get_mut().calls.push("end".into());
        let inner = io.into_inner();
        assert_eq!(inner.written, b"hello");
        assert_eq!(inner.calls, ["write 5", "write 3", "write 3", "flush", "flush", "close", "close", "end"]);
    }
}

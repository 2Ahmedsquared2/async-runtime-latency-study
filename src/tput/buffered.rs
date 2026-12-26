//! What a connection of `rt2-buffered`, `tokio-joined`, `smol-buffered`, `glommio-buffered`, `monoio-buffered` and `compio-buffered`
//! does: read up to 32 KB, answer every whole message with one write, keep a part of a message for the next read. The same loop for
//! all six. Everything else is as in the plain server of the runtime.
//!
//! `tokio-buffered` in `echo_std.rs` is older and uses tokio's own `BufReader` and `BufWriter`. It makes the same calls, but copies each
//! message twice, which these do not. That is why tokio is here too, under another name.

/// Bytes the servers with a buffer take in one read: as much as the read-ahead of rt2.
pub(super) const FLOOR_BUF: usize = 32 * 1024;

#[cfg(target_os = "linux")]
thread_local! {
    /// Whether the server of this thread is one with a buffer, for monoio, glommio and compio, whose servers are one thread.
    /// Not an argument of their accept loops: that would change the machine code of the plain servers.
    pub(super) static JOINED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How many of `have` bytes are whole messages.
fn whole(have: usize, size: usize) -> usize {
    have - have % size
}

/// The loop, for streams that borrow the buffer. A macro, because their `read` and `write_all` come from different traits.
macro_rules! echo_loop {
    ($s:ident, $size:ident) => {
        let mut buf = vec![0u8; $size + FLOOR_BUF];
        let mut have = 0;
        while let Ok(n @ 1..) = $s.read(&mut buf[have..have + FLOOR_BUF]).await {
            have += n;
            let done = whole(have, $size);
            if $s.write_all(&buf[..done]).await.is_err() {
                break;
            }
            buf.copy_within(done..have, 0);
            have -= done;
        }
    };
}

/// smol and glommio, whose streams have the same traits.
pub(super) async fn echo(mut s: impl futures_lite::AsyncRead + futures_lite::AsyncWrite + Unpin, size: usize) {
    use futures_lite::{AsyncReadExt, AsyncWriteExt};
    echo_loop!(s, size);
}

pub(super) async fn echo_tokio(mut s: tokio::net::TcpStream, size: usize) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    echo_loop!(s, size);
}

/// rt2's own calls: its streams have the traits only with the feature `rt2-io`.
#[cfg(feature = "rt2")]
pub(super) async fn echo_rt2(mut s: crate::rt2::TcpStream, size: usize) {
    echo_loop!(s, size);
}

/// The loop with a buffer that goes to the kernel and comes back. Its length is what `have` is above.
#[cfg(target_os = "linux")]
pub(super) async fn echo_monoio(mut s: monoio::net::TcpStream, size: usize) {
    use monoio::buf::{IoBuf, IoBufMut};
    use monoio::io::{AsyncReadRent, AsyncWriteRentExt};
    let mut buf: Vec<u8> = Vec::with_capacity(size + FLOOR_BUF);
    loop {
        let have = buf.len();
        let (r, b) = s.read(buf.slice_mut(have..have + FLOOR_BUF)).await;
        buf = b.into_inner();
        if !matches!(r, Ok(1..)) {
            break;
        }
        let done = whole(buf.len(), size);
        let (r, b) = s.write_all(buf.slice(..done)).await;
        buf = b.into_inner();
        if r.is_err() {
            break;
        }
        buf.drain(..done);
    }
}

/// As `echo_monoio`, with compio's traits.
#[cfg(target_os = "linux")]
pub(super) async fn echo_compio(mut s: compio::net::TcpStream, size: usize) {
    use compio::buf::{IntoInner, IoBuf};
    use compio::io::{AsyncRead, AsyncWriteExt};
    let mut buf: Vec<u8> = Vec::with_capacity(size + FLOOR_BUF);
    loop {
        let have = buf.len();
        let compio::BufResult(r, b) = s.read(buf.slice(have..have + FLOOR_BUF)).await;
        buf = b.into_inner();
        if !matches!(r, Ok(1..)) {
            break;
        }
        let done = whole(buf.len(), size);
        let compio::BufResult(r, b) = s.write_all(buf.slice(..done)).await;
        buf = b.into_inner();
        if r.is_err() {
            break;
        }
        buf.drain(..done);
    }
}

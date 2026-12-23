//! TLS client on `rustls`, and the one stream type that HTTP and WebSocket use: plain TCP or TLS on top of it.
//!
//! The server's certificate is always checked: against the Mozilla roots in `webpki-roots`, or against roots that the
//! caller gives. There is no way to turn the check off.

use super::net::TcpStream;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore};
use std::future::poll_fn;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::task::{ready, Context, Poll};

/// Roots and sessions for TLS connections. Cloning it is cheap, and connections made from clones resume each other's
/// sessions, which makes a reconnect cheaper.
#[derive(Clone)]
pub struct TlsConfig(Arc<ClientConfig>);

impl Default for TlsConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl TlsConfig {
    /// Trust the public certificate authorities that Mozilla trusts.
    pub fn new() -> Self {
        Self::with_roots(webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect())
    }

    /// Trust these authorities and no others, for a private gateway.
    pub fn with_roots(roots: RootCertStore) -> Self {
        let config = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .expect("ring supports the default TLS versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        TlsConfig(Arc::new(config))
    }
}

/// `ring` is what the other clients in this repository use, so it adds no crate. `rustls` marks it as deprecated since
/// 0.23.48 because it has no post-quantum key exchange; its successor `aws-lc-rs` is a large C library.
#[allow(deprecated, reason = "see above")]
fn provider() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Fill `b` from the system's random source.
pub(crate) fn random(b: &mut [u8]) -> io::Result<()> {
    provider().secure_random.fill(b).map_err(|_| io::Error::other("rt2: no random bytes"))
}

/// The TCP stream as `rustls` wants it: a blocked call is an error of kind `WouldBlock`, and the task's waker is then
/// registered.
struct Calls<'a, 'b>(&'a mut TcpStream, &'a mut Context<'b>);

fn or_would_block<T>(p: Poll<io::Result<T>>) -> io::Result<T> {
    match p {
        Poll::Ready(r) => r,
        Poll::Pending => Err(io::ErrorKind::WouldBlock.into()),
    }
}

impl Read for Calls<'_, '_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        or_would_block(self.0.poll_read(self.1, b))
    }
}

impl Write for Calls<'_, '_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        or_would_block(self.0.poll_write(self.1, b))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A TLS connection. Same shape of use as `tokio-rustls`: records go through `ClientConnection`'s buffers.
pub struct TlsStream {
    tcp: TcpStream,
    tls: ClientConnection,
}

impl TlsStream {
    /// Do the handshake and check that the certificate is valid for `host`. The signature checks run on
    /// this thread, so other tasks wait for them.
    pub async fn connect(tcp: TcpStream, host: &str, config: &TlsConfig) -> io::Result<Self> {
        let name = ServerName::try_from(host.to_owned())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, format!("rt2: not a server name: {host}")))?;
        let tls = ClientConnection::new(config.0.clone(), name).map_err(io::Error::other)?;
        let mut s = TlsStream { tcp, tls };
        poll_fn(|cx| {
            while s.tls.is_handshaking() {
                ready!(s.poll_records_out(cx))?;
                if s.tls.is_handshaking() && ready!(s.poll_records_in(cx))? == 0 {
                    return Poll::Ready(Err(io::Error::new(io::ErrorKind::UnexpectedEof, "rt2: closed during the TLS handshake")));
                }
            }
            s.poll_records_out(cx)
        })
        .await?;
        Ok(s)
    }

    /// Read from the socket once and decrypt. 0 is the end of the TCP stream.
    fn poll_records_in(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        let n = match self.tls.read_tls(&mut Calls(&mut self.tcp, cx)) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Poll::Pending,
            r => r?,
        };
        if let Err(e) = self.tls.process_new_packets() {
            // Tell the peer why, if the socket takes it now.
            let _ = self.poll_records_out(cx);
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::InvalidData, e)));
        }
        Poll::Ready(Ok(n))
    }

    /// Give the socket every record that is ready.
    fn poll_records_out(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while self.tls.wants_write() {
            match self.tls.write_tls(&mut Calls(&mut self.tcp, cx)) {
                Ok(0) => return Poll::Ready(Err(io::ErrorKind::WriteZero.into())),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Poll::Pending,
                r => r?,
            };
        }
        self.tcp.poll_flush(cx)
    }

    fn poll_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        loop {
            match self.tls.reader().read(b) {
                // No bytes yet. 0 is the peer's `close_notify`; an end without one is the error `UnexpectedEof`.
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                r => return Poll::Ready(r),
            }
            let read = self.poll_records_in(cx)?;
            // A key update, for one, needs an answer.
            if self.tls.wants_write() {
                let _ = self.poll_records_out(cx)?;
            }
            ready!(read);
        }
    }

    fn poll_write(&mut self, cx: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        // Empty the buffer first, so that there is room and it cannot grow without end.
        ready!(self.poll_records_out(cx))?;
        let n = self.tls.writer().write(b)?;
        let _ = self.poll_records_out(cx)?;
        Poll::Ready(Ok(n))
    }
}

/// Plain TCP, or TLS on top of it.
pub enum Conn {
    Plain(TcpStream),
    Tls(Box<TlsStream>),
}

impl Conn {
    /// 0 is the end of the stream. With TLS an end that the peer did not announce is an error, so a cut is noticed.
    pub fn poll_read(&mut self, cx: &mut Context<'_>, b: &mut [u8]) -> Poll<io::Result<usize>> {
        match self {
            Conn::Plain(s) => s.poll_read(cx, b),
            Conn::Tls(s) => s.poll_read(cx, b),
        }
    }

    /// What was accepted is on its way only after [`Conn::poll_flush`].
    pub fn poll_write(&mut self, cx: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        match self {
            Conn::Plain(s) => s.poll_write(cx, b),
            Conn::Tls(s) => s.poll_write(cx, b),
        }
    }

    pub fn poll_flush(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self {
            Conn::Plain(s) => s.poll_flush(cx),
            Conn::Tls(s) => s.poll_records_out(cx),
        }
    }

    pub async fn write_all(&mut self, b: &[u8]) -> io::Result<()> {
        let mut sent = 0;
        while sent < b.len() {
            match poll_fn(|cx| self.poll_write(cx, &b[sent..])).await? {
                0 => return Err(io::ErrorKind::WriteZero.into()),
                n => sent += n,
            }
        }
        poll_fn(|cx| self.poll_flush(cx)).await
    }

    /// Read more into `buf`, at most until it holds `max` bytes. 0 is the end of the stream, or a full `buf`.
    pub(crate) async fn read_more(&mut self, buf: &mut Vec<u8>, max: usize) -> io::Result<usize> {
        let old = buf.len();
        buf.resize(old.saturating_add(16 * 1024).min(max), 0);
        let r = poll_fn(|cx| self.poll_read(cx, &mut buf[old..])).await;
        buf.truncate(old + r.as_ref().map_or(0, |n| *n));
        r
    }
}

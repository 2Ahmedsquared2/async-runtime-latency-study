//! Local servers for the tests that run ordinary libraries on `rt2` (`rt2_ws_lib.rs`, `rt2_http_lib.rs`,
//! `rt2_lib_limits.rs`), and what those files, `rt2_deadline.rs` and `rt2_soak_local.rs` share. Each server is one `std`
//! thread that takes one connection with blocking calls, plain or behind TLS. There is no async runtime on this side.
#![allow(dead_code)]

use async_runtime_latency::rt2::{Config, Idle, Runtime, TcpStream};
use futures_rustls::TlsConnector;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{AlertDescription, ClientConfig, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use std::future::Future;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener};
use std::os::fd::AsRawFd;
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;
use tungstenite::{Message, WebSocket};

/// No server waits longer than this for its client, so its thread ends also when a test has failed.
const PATIENCE: Duration = Duration::from_secs(8);

pub fn with_timeout<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(secs)).expect("rt2 library test failed or timed out")
}

/// Every way a runtime reaches its sockets, as in `rt2_net.rs`.
pub fn modes() -> Vec<(&'static str, Config)> {
    let spin = Config { idle: Idle::NeverPark, ..Config::default() };
    vec![
        ("spin, direct", Config { direct_sockets: 1024, ..spin.clone() }),
        ("spin, epoll", Config { direct_sockets: 0, ..spin }),
        ("park", Config { idle: Idle::Park, ..Config::default() }),
        ("spin, not reading ahead", Config { read_ahead: false, ..Config::default() }),
        ("park, not reading ahead", Config { idle: Idle::Park, read_ahead: false, ..Config::default() }),
        ("prewake", Config { idle: Idle::Prewake, ..Config::default() }),
    ]
}

/// Run `f` once in every mode, each on a fresh runtime with a time limit.
pub fn in_every_mode<Fut: Future<Output = ()> + 'static>(secs: u64, f: impl Fn() -> Fut + Copy + Send + 'static) {
    for (name, cfg) in modes() {
        println!("mode: {name}");
        with_timeout(secs, move || Runtime::with_config(cfg).block_on(f()));
    }
}

struct Tls {
    server: Arc<ServerConfig>,
    client: TlsConnector,
    unknown_issuer: Arc<ServerConfig>,
    wrong_name: Arc<ServerConfig>,
    expired: Arc<ServerConfig>,
}

/// A certificate that `issuer` signed for itself, good until the start of the year `until`, and a server that shows it.
fn certificate(issuer: &str, host: &str, until: i32) -> (CertificateDer<'static>, Arc<ServerConfig>) {
    let key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new([host.to_string()]).unwrap();
    params.not_after = rcgen::date_time_ymd(until, 1, 1);
    params.distinguished_name.push(rcgen::DnType::CommonName, issuer);
    let cert = params.self_signed(&key).unwrap().der().clone();
    let key = PrivatePkcs8KeyDer::from(key.serialize_der());
    let server = ServerConfig::builder().with_no_client_auth().with_single_cert(vec![cert.clone()], key.into()).unwrap();
    (cert, Arc::new(server))
}

/// The certificates, made when the test process first needs one. The client trusts the one for `localhost` that all
/// servers show, one for another host, which it must refuse for its name, and one that has expired. It does not know the
/// fourth, which is for `localhost` too. No certificate and no key is ever written anywhere.
fn tls() -> &'static Tls {
    static TLS: OnceLock<Tls> = OnceLock::new();
    TLS.get_or_init(|| {
        let (good, server) = certificate("the tests", "localhost", 4096);
        let (misnamed, wrong_name) = certificate("the tests, another host", "other.localhost", 4096);
        let (old, expired) = certificate("the tests, long ago", "localhost", 2001);
        let (_, unknown_issuer) = certificate("a stranger", "localhost", 4096);
        let mut roots = RootCertStore::empty();
        for trusted in [good, misnamed, old] {
            roots.add(trusted).unwrap();
        }
        let client = ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
        Tls { server, client: TlsConnector::from(Arc::new(client)), unknown_issuer, wrong_name, expired }
    })
}

/// A client that trusts the certificate of these servers.
pub fn client_tls() -> TlsConnector {
    tls().client.clone()
}

/// What is wrong with a certificate that the client must refuse.
#[derive(Clone, Copy)]
pub enum Bad {
    Issuer,
    Name,
    Expired,
}

/// The server's end of the one connection.
pub enum Conn {
    Plain(std::net::TcpStream),
    Tls(Box<StreamOwned<ServerConnection, std::net::TcpStream>>),
}

impl Read for Conn {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(b),
            Conn::Tls(s) => s.read(b),
        }
    }
}

impl Write for Conn {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(b),
            Conn::Tls(s) => s.write(b),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

impl Conn {
    /// A connection just taken from a listener. No call on it waits for longer than [`PATIENCE`].
    pub fn new(over_tls: bool, s: std::net::TcpStream) -> Self {
        s.set_nodelay(true).unwrap();
        s.set_read_timeout(Some(PATIENCE)).unwrap();
        s.set_write_timeout(Some(PATIENCE)).unwrap();
        if over_tls {
            Conn::Tls(Box::new(StreamOwned::new(ServerConnection::new(tls().server.clone()).unwrap(), s)))
        } else {
            Conn::Plain(s)
        }
    }

    /// Shows a bad certificate on a connection on which nothing was sent yet, and waits for the client to refuse it
    /// for the right reason.
    pub fn is_refused(&mut self, bad: Bad) {
        let (config, wanted) = match bad {
            Bad::Issuer => (&tls().unknown_issuer, AlertDescription::UnknownCA),
            Bad::Name => (&tls().wrong_name, AlertDescription::BadCertificate),
            Bad::Expired => (&tls().expired, AlertDescription::CertificateExpired),
        };
        let Conn::Tls(s) = self else { panic!("a certificate needs TLS") };
        s.conn = ServerConnection::new(config.clone()).unwrap();
        let e = s.read(&mut [0; 1]).expect_err("the client took a bad certificate");
        let said = e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>());
        assert_eq!(said, Some(&rustls::Error::AlertReceived(wanted)), "{e}");
    }

    pub fn tcp(&self) -> &std::net::TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(s) => &s.sock,
        }
    }

    /// Ends the server's side the way the protocol wants it: the client sees everything, then the end.
    pub fn end(&mut self) {
        if let Conn::Tls(s) = self {
            s.conn.send_close_notify();
            let _ = s.flush();
        }
        let _ = self.tcp().shutdown(Shutdown::Write);
    }

    /// Waits for the client to end its side, with nothing more to say. Under TLS an end without the client's
    /// `close_notify` is an error here, and the TCP stream must end after it.
    pub fn client_end(&mut self) -> io::Result<()> {
        let mut n = self.read(&mut [0u8; 64])?;
        if let (0, Conn::Tls(s)) = (n, &mut *self) {
            n = s.sock.read(&mut [0u8; 64])?;
        }
        match n {
            0 => Ok(()),
            n => Err(io::Error::new(ErrorKind::InvalidData, format!("{n} bytes more from the client"))),
        }
    }
}

pub struct Server<T> {
    pub addr: SocketAddr,
    thread: JoinHandle<T>,
}

impl<T: Send + 'static> Server<T> {
    pub fn start(over_tls: bool, serve: impl FnOnce(Conn) -> T + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let thread = std::thread::spawn(move || {
            let s = listener.accept().unwrap().0;
            serve(Conn::new(over_tls, s))
        });
        Server { addr, thread }
    }

    pub async fn connect(&self) -> TcpStream {
        let s = TcpStream::connect(self.addr).await.unwrap();
        s.set_nodelay(true).unwrap();
        s
    }

    /// Needs the standard traits on the stream. The rest of this file does not.
    #[cfg(feature = "rt2-io")]
    pub async fn connect_tls(&self) -> futures_rustls::client::TlsStream<TcpStream> {
        let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        tls().client.connect(name, self.connect().await).await.unwrap()
    }

    /// What the server saw. Blocks the thread, so the client must have done its part.
    pub fn join(self) -> T {
        self.thread.join().expect("the server thread panicked")
    }
}

/// How a connection ended on the server's side.
pub struct WsEnd {
    /// What the library of the server said at the end. `ConnectionClosed` is a finished close handshake.
    pub ws: tungstenite::Error,
    /// Whether the client then ended the stream too.
    pub stream: io::Result<()>,
}

/// Runs `serve` on a WebSocket connection until it returns the error that ended it.
fn ws_server(over_tls: bool, serve: impl FnOnce(&mut WebSocket<Conn>) -> tungstenite::Error + Send + 'static) -> Server<WsEnd> {
    Server::start(over_tls, |conn| {
        let mut ws = tungstenite::accept(conn).unwrap();
        let end = serve(&mut ws);
        ws.get_mut().end();
        WsEnd { ws: end, stream: ws.get_mut().client_end() }
    })
}

/// Sends every text and binary message back.
pub fn ws_echo(over_tls: bool) -> Server<WsEnd> {
    ws_server(over_tls, |ws| loop {
        match ws.read() {
            Ok(m @ (Message::Text(_) | Message::Binary(_))) => {
                if let Err(e) = ws.send(m) {
                    return e;
                }
            }
            Ok(_) => {}
            Err(e) => return e,
        }
    })
}

/// Sends a ping, waits for the pong with the same bytes, and only then says so with a text message.
pub fn ws_ping(payload: &'static [u8]) -> Server<WsEnd> {
    ws_server(false, move |ws| {
        ws.send(Message::Ping(payload.into())).unwrap();
        let pong = ws.read().unwrap();
        assert_eq!(pong, Message::Pong(payload.into()));
        ws.send(Message::text("got the pong")).unwrap();
        loop {
            if let Err(e) = ws.read() {
                return e;
            }
        }
    })
}

/// Keeps the kernel's buffers between the clients of `listener` and the server small, so that a client soon has to
/// wait when the server does not read.
pub fn small_buffers(listener: &TcpListener) {
    for (level, option, value) in [(libc::SOL_SOCKET, libc::SO_RCVBUF, 32 << 10), (libc::IPPROTO_TCP, libc::TCP_MAXSEG, 1_000)] {
        let value: libc::c_int = value;
        let size = libc::socklen_t::try_from(std::mem::size_of_val(&value)).unwrap();
        // SAFETY: the socket is open, and the option is a `c_int` that lives through the call.
        let rc = unsafe { libc::setsockopt(listener.as_raw_fd(), level, option, std::ptr::from_ref(&value).cast(), size) };
        assert_eq!(rc, 0, "{}", io::Error::last_os_error());
    }
}

/// Everything up to and with the empty line that ends a request head. `None` if the client ends before a request.
pub fn request_head(c: &mut Conn) -> io::Result<Option<String>> {
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if c.read(&mut b)? == 0 {
            return if head.is_empty() { Ok(None) } else { Err(ErrorKind::UnexpectedEof.into()) };
        }
        head.push(b[0]);
    }
    Ok(Some(String::from_utf8(head).expect("a request head in ASCII")))
}

/// The right answer to a WebSocket handshake with this head.
pub fn ws_answer(head: &str) -> String {
    let key = head
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("sec-websocket-key"))
        .map(|(_, v)| v.trim().to_string())
        .expect("a key");
    let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
    format!("HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {accept}\r\n\r\n")
}

/// The server's part of the WebSocket handshake. Returns the head of the request.
pub fn ws_handshake(c: &mut Conn) -> String {
    let head = request_head(c).unwrap().expect("a handshake");
    c.write_all(ws_answer(&head).as_bytes()).unwrap();
    head
}

/// A WebSocket server without a library: after the handshake `serve` writes the bytes of the frames itself.
fn ws_raw<T: Send + 'static>(serve: impl FnOnce(&mut Conn) -> T + Send + 'static) -> Server<T> {
    Server::start(false, |mut c| {
        ws_handshake(&mut c);
        serve(&mut c)
    })
}

const CONTINUATION: u8 = 0;
pub const TEXT: u8 = 1;
pub const CLOSE: u8 = 8;
pub const PING: u8 = 9;
pub const PONG: u8 = 10;

/// The start of a frame of a server, which is not masked: everything before its `len` bytes of payload.
pub fn frame_head(last: bool, opcode: u8, len: usize) -> Vec<u8> {
    let mut head = vec![u8::from(last) << 7 | opcode];
    match (u8::try_from(len), u16::try_from(len)) {
        (Ok(n @ 0..=125), _) => head.push(n),
        (_, Ok(n)) => {
            head.push(126);
            head.extend(n.to_be_bytes());
        }
        _ => {
            head.push(127);
            head.extend(u64::try_from(len).unwrap().to_be_bytes());
        }
    }
    head
}

pub fn frame(last: bool, opcode: u8, payload: &[u8]) -> Vec<u8> {
    [&frame_head(last, opcode, payload.len()), payload].concat()
}

/// The opcode and the unmasked payload of one frame of the client.
pub fn client_frame(c: &mut Conn) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    c.read_exact(&mut head)?;
    assert!(head[0] & 0x80 != 0 && head[1] & 0x80 != 0, "a client frame that is whole and masked: {head:?}");
    let mut len = [0u8; 8];
    match head[1] & 0x7f {
        126 => c.read_exact(&mut len[6..])?,
        127 => c.read_exact(&mut len)?,
        n => len[7] = n,
    }
    let mut mask = [0u8; 4];
    c.read_exact(&mut mask)?;
    let mut payload = vec![0; usize::try_from(u64::from_be_bytes(len)).unwrap()];
    c.read_exact(&mut payload)?;
    for (b, mask) in payload.iter_mut().zip(mask.iter().cycle()) {
        *b ^= mask;
    }
    Ok((head[0] & 0x0f, payload))
}

/// One text message in three frames, each sent on its own, then a close handshake.
pub fn ws_fragments(parts: [&'static str; 3]) -> Server<io::Result<()>> {
    ws_raw(move |c| {
        for (i, part) in parts.iter().enumerate() {
            c.write_all(&frame(i == 2, if i == 0 { TEXT } else { CONTINUATION }, part.as_bytes())).unwrap();
            // Long enough for the client to go back to waiting.
            std::thread::sleep(Duration::from_millis(5));
        }
        let (opcode, payload) = client_frame(c)?;
        assert_eq!(opcode, CLOSE);
        c.write_all(&frame(true, CLOSE, &payload)).unwrap();
        c.end();
        c.client_end()
    })
}

/// Sends `bytes` after the handshake and waits for the client to go. The client may go before it has read them all.
pub fn ws_sends(bytes: Vec<u8>) -> Server<()> {
    ws_raw(move |c| {
        let _ = c.write_all(&bytes);
        while matches!(c.read(&mut [0; 512]), Ok(n) if n > 0) {}
    })
}

/// Waits for a message, answers with the first bytes of a longer frame, and goes away. With `reset` the kernel sends
/// a reset in place of an ordinary end, because the client's message was never read.
pub fn ws_cut(reset: bool) -> Server<()> {
    ws_raw(move |c| {
        if reset {
            assert!(c.tcp().peek(&mut [0u8; 1]).unwrap() > 0);
        } else {
            client_frame(c).unwrap();
        }
        c.write_all(&frame(true, TEXT, &[b'x'; 100])[..12]).unwrap();
    })
}

/// Starts the close handshake with `code` and `reason`. Returns the payload of the client's close frame and how the
/// client ended the stream.
pub fn ws_server_closes(code: u16, reason: &'static str) -> Server<(Vec<u8>, io::Result<()>)> {
    ws_raw(move |c| {
        let payload = [&code.to_be_bytes(), reason.as_bytes()].concat();
        c.write_all(&frame(true, CLOSE, &payload)).unwrap();
        let (opcode, answer) = client_frame(c).unwrap();
        assert_eq!(opcode, CLOSE);
        c.end();
        (answer, c.client_end())
    })
}

/// What an HTTP connection asked for, and how it ended.
pub struct HttpEnd {
    pub paths: Vec<String>,
    /// `Ok` when the client ended the stream between two requests.
    pub stream: io::Result<()>,
}

/// The bytes of a body: not a repetition that a shifted copy would still match.
pub fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| u8::try_from((i + i / 251) % 251).unwrap()).collect()
}

/// An HTTP/1.1 server that keeps the connection until the client ends it.
///
/// - `/length/N`: `N` bytes of [`pattern`] with `Content-Length`.
/// - `/chunked/N`: the same in chunks of many sizes, some sent in pieces.
/// - `/cut`: 100 bytes announced, 10 sent, connection closed.
/// - `/none`: connection closed with no answer.
pub fn http(over_tls: bool) -> Server<HttpEnd> {
    Server::start(over_tls, |mut c| {
        let mut paths = Vec::new();
        let stream = loop {
            let head = match request_head(&mut c) {
                Ok(Some(head)) => head,
                Ok(None) => break c.client_end(),
                Err(e) => break Err(e),
            };
            let path = head.strip_prefix("GET ").and_then(|h| h.split(' ').next()).expect("a GET").to_string();
            assert!(head.to_ascii_lowercase().contains("\r\nhost: localhost\r\n"), "{head}");
            paths.push(path.clone());
            let size = |n: &str| pattern(n.parse().unwrap());
            if let Some(n) = path.strip_prefix("/length/") {
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {n}\r\n\r\n").unwrap();
                c.write_all(&size(n)).unwrap();
            } else if let Some(n) = path.strip_prefix("/chunked/") {
                write!(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
                let body = size(n);
                let mut rest = &body[..];
                for len in [1, 2, 500, 9_000, 40_000].into_iter().cycle() {
                    let (chunk, after) = rest.split_at(len.min(rest.len()));
                    // The empty chunk is the end of the body.
                    let raw = [format!("{:x}\r\n", chunk.len()).as_bytes(), chunk, b"\r\n"].concat();
                    let (a, b) = raw.split_at(raw.len() / 2);
                    c.write_all(a).unwrap();
                    c.write_all(b).unwrap();
                    if chunk.is_empty() {
                        break;
                    }
                    rest = after;
                }
            } else if path == "/cut" {
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n").unwrap();
                c.write_all(&pattern(10)).unwrap();
                break Ok(());
            } else {
                assert_eq!(path, "/none");
                break Ok(());
            }
        };
        c.end();
        HttpEnd { paths, stream }
    })
}

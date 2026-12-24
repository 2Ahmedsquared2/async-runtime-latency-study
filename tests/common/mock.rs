//! Servers for the client tests: one blocking thread each, which writes exactly the bytes that a test asks for.
#![allow(dead_code)]

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

/// Anything a server can talk through: a socket, or TLS on one.
pub trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

thread_local! {
    /// The servers that this thread started with `serve`.
    static SERVERS: RefCell<Vec<JoinHandle<()>>> = const { RefCell::new(Vec::new()) };
}

/// Wait until every server that this thread started has had its connections, and pass on what it panicked with. A
/// test that does not call this ignores what its servers assert.
pub fn join_servers() {
    for s in SERVERS.take() {
        if let Err(e) = s.join() {
            std::panic::resume_unwind(e);
        }
    }
}

/// Accept `n` connections one after the other and give each to `f` with its number. Returns the port.
pub fn serve(n: usize, f: impl Fn(usize, TcpStream) + Send + 'static) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || (0..n).for_each(|i| f(i, accept(&l))));
    SERVERS.with_borrow_mut(|v| v.push(t));
    port
}

/// The client went away. At the end of a test it may, so `serve_forever` goes on; what the client reported is checked
/// by the test itself. Under `serve` it is a failure like any other.
struct Left;

pub fn left() -> ! {
    std::panic::resume_unwind(Box::new(Left))
}

/// Write everything, unless the client has left.
pub fn put(s: &mut dyn Stream, b: &[u8]) {
    if s.write_all(b).is_err() {
        left();
    }
}

/// The same for any number of connections, until the test process ends. A failed assertion ends the process.
pub fn serve_forever(f: impl Fn(usize, TcpStream) + Send + 'static) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for i in 0.. {
            let s = accept(&l);
            if let Err(e) = std::panic::catch_unwind(AssertUnwindSafe(|| f(i, s))) {
                if e.is::<Left>() {
                    continue;
                }
                let why = e.downcast_ref::<String>().map(String::as_str).or(e.downcast_ref::<&str>().copied());
                // Not `eprintln`, whose text the test harness keeps and `exit` throws away.
                let _ = writeln!(std::io::stderr(), "a mock server failed: {why:?}");
                std::process::exit(101);
            }
        }
    });
    port
}

fn accept(l: &TcpListener) -> TcpStream {
    let (s, _) = l.accept().unwrap();
    s.set_nodelay(true).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s
}

/// Like `serve`, with TLS and this certificate.
pub fn serve_tls(cert: &'static Cert, n: usize, f: impl Fn(usize, rustls::StreamOwned<rustls::ServerConnection, TcpStream>) + Send + 'static) -> u16 {
    #[allow(deprecated, reason = "the provider of the client under test")]
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.clone()], cert.key.clone_key())
        .unwrap();
    let config = Arc::new(config);
    serve(n, move |i, s| f(i, rustls::StreamOwned::new(rustls::ServerConnection::new(config.clone()).unwrap(), s)))
}

/// Read a request up to its empty line.
pub fn read_request(s: &mut dyn Stream) -> String {
    let mut head = Vec::new();
    let mut b = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if s.read_exact(&mut b).is_err() {
            left();
        }
        head.push(b[0]);
    }
    String::from_utf8(head).unwrap()
}

pub fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    request.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v)
}

/// The answer that opens a WebSocket, for a request.
pub fn upgrade(request: &str) -> Vec<u8> {
    let key = header(request, "sec-websocket-key").expect("the request has a key");
    let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(key.as_bytes());
    format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").into_bytes()
}

/// Do the server's side of the handshake. Returns the request.
pub fn accept_ws(s: &mut dyn Stream) -> String {
    let request = read_request(s);
    put(s, &upgrade(&request));
    s.flush().unwrap();
    request
}

/// A server's frame. `first` is the whole first byte: 0x81 is a complete text.
pub fn frame(first: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![first];
    match payload.len() {
        n @ 0..=125 => f.push(u8::try_from(n).unwrap()),
        n @ 126..=0xffff => {
            f.push(126);
            f.extend_from_slice(&u16::try_from(n).unwrap().to_be_bytes());
        }
        n => {
            f.push(127);
            f.extend_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
        }
    }
    f.extend_from_slice(payload);
    f
}

pub fn text(s: &str) -> Vec<u8> {
    frame(0x81, s.as_bytes())
}

/// The client's next frame: its first byte and its payload without the mask. `None` at the end of the stream.
pub fn read_frame(s: &mut dyn Stream) -> Option<(u8, Vec<u8>)> {
    let mut h = [0; 2];
    s.read_exact(&mut h).ok()?;
    assert!(h[1] & 0x80 != 0, "a client must mask its frames");
    let n = match h[1] & 0x7f {
        126 => {
            let mut l = [0; 2];
            s.read_exact(&mut l).unwrap();
            usize::from(u16::from_be_bytes(l))
        }
        127 => {
            let mut l = [0; 8];
            s.read_exact(&mut l).unwrap();
            usize::try_from(u64::from_be_bytes(l)).unwrap()
        }
        n => usize::from(n),
    };
    let mut mask = [0; 4];
    s.read_exact(&mut mask).unwrap();
    let mut p = vec![0; n];
    s.read_exact(&mut p).unwrap();
    p.iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
    Some((h[0], p))
}

pub struct Cert {
    pub cert: CertificateDer<'static>,
    pub key: PrivateKeyDer<'static>,
}

pub struct Certs {
    pub ca: CertificateDer<'static>,
    /// Valid for `localhost`.
    pub good: Cert,
    /// Valid for `elsewhere.test` only.
    pub other_name: Cert,
    /// For `localhost`, but its time is over.
    pub expired: Cert,
    /// For `localhost`, signed by itself and by nobody else.
    pub self_signed: Cert,
}

impl Certs {
    pub fn roots(&self) -> rustls::RootCertStore {
        let mut r = rustls::RootCertStore::empty();
        r.add(self.ca.clone()).unwrap();
        r
    }
}

fn openssl(dir: &Path, args: &str) {
    let out = Command::new("openssl").current_dir(dir).args(args.split_whitespace()).output().expect("the TLS tests need the openssl command");
    assert!(out.status.success(), "openssl {args}: {}", String::from_utf8_lossy(&out.stderr));
}

/// Certificates made for this run, so no key is in the repository.
pub fn certs() -> &'static Certs {
    static CERTS: OnceLock<Certs> = OnceLock::new();
    CERTS.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("rt2-certs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let new = "req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes";
        openssl(&dir, &format!("{new} -keyout ca.key -out ca.pem -days 2 -subj /CN=rt2-test-ca -addext basicConstraints=critical,CA:TRUE"));
        openssl(&dir, "x509 -in ca.pem -outform DER -out ca.der");
        let make = |file: &str, name: &str, by: &str, time: &str| {
            openssl(&dir, &format!("{new} {by} -keyout {file}.key -out {file}.pem {time} -subj /CN={name} -addext subjectAltName=DNS:{name} -addext basicConstraints=critical,CA:FALSE"));
            openssl(&dir, &format!("x509 -in {file}.pem -outform DER -out {file}.der"));
            openssl(&dir, &format!("pkcs8 -topk8 -nocrypt -in {file}.key -outform DER -out {file}.key.der"));
            Cert {
                cert: std::fs::read(dir.join(format!("{file}.der"))).unwrap().into(),
                key: PrivatePkcs8KeyDer::from(std::fs::read(dir.join(format!("{file}.key.der"))).unwrap()).into(),
            }
        };
        let ca = "-CA ca.pem -CAkey ca.key";
        let c = Certs {
            ca: std::fs::read(dir.join("ca.der")).unwrap().into(),
            good: make("good", "localhost", ca, "-days 2"),
            other_name: make("other", "elsewhere.test", ca, "-days 2"),
            expired: make("expired", "localhost", ca, "-not_before 20200101000000Z -not_after 20200102000000Z"),
            self_signed: make("own", "localhost", "", "-days 2"),
        };
        std::fs::remove_dir_all(&dir).unwrap();
        c
    })
}

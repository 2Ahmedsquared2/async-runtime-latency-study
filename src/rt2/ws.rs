//! WebSocket client (RFC 6455) without extensions.
//!
//! Reading and writing go through one state machine, [`WebSocket::poll_next`], in the manner of `tungstenite`: every
//! future here can be dropped at any point and no byte is lost, so it is safe inside `select` and `timeout`. A message
//! that came in one frame is handed out as a view of the read buffer, as in `fastwebsockets`.

use super::backoff::Backoff;
use super::combine::{timeout, Elapsed};
use super::http::{read_head, Url};
use super::tls::{random, Conn, TlsConfig};
use sha1::{Digest, Sha1};
use std::future::poll_fn;
use std::io;
use std::ops::Range;
use std::task::{ready, Context, Poll};
use std::time::{Duration, Instant};

/// Limits of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Largest message, in one frame or in many. A larger one ends the connection before it is read.
    pub max_message: usize,
    /// Most bytes that wait to be sent, pongs included. A peer that does not read ends the connection.
    pub max_backlog: usize,
    /// For everything up to the open WebSocket: lookup, TCP, TLS, handshake.
    pub connect_time: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config { max_message: 16 << 20, max_backlog: 1 << 20, connect_time: Duration::from_secs(10) }
    }
}

#[derive(Debug)]
pub enum Error {
    /// The connection failed, or ended without a closing handshake.
    Io(io::Error),
    /// The server answered the handshake with this status and not with a WebSocket.
    Refused { status: u16, retry_after: Option<Duration> },
    /// The peer broke the protocol.
    Protocol(&'static str),
    TooLarge { size: u64, max: usize },
    /// More than `Config::max_backlog` bytes wait to be sent.
    Backlog,
    /// The connection was closed before this call.
    Closed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "connection: {e}"),
            Error::Refused { status, .. } => write!(f, "handshake refused with status {status}"),
            Error::Protocol(what) => write!(f, "protocol error: {what}"),
            Error::TooLarge { size, max } => write!(f, "message of {size} bytes, the limit is {max}"),
            Error::Backlog => f.write_str("the peer does not read"),
            Error::Closed => f.write_str("closed"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<Elapsed> for Error {
    fn from(e: Elapsed) -> Self {
        Error::Io(e.into())
    }
}

/// What the peer sent. A ping was already answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    Text(&'a str),
    Binary(&'a [u8]),
    Ping(&'a [u8]),
    Pong(&'a [u8]),
    /// The peer's closing handshake with its code and reason. Every later call returns [`Error::Closed`].
    Close(Option<(u16, &'a str)>),
}

const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// First size of the read buffer. It grows with the largest frame and stays that large.
const BUFFER: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    /// Our close frame is out or queued, the peer's is not here yet.
    Closing,
    /// Nothing more is read. What is queued may still go out.
    Closed,
}

/// A frame that is complete in the read buffer.
struct Frame {
    fin: bool,
    op: u8,
    payload: Range<usize>,
}

/// Where the message to hand out is.
enum Found {
    /// One frame in the read buffer.
    Whole(u8, Range<usize>),
    /// Put together in `parts`.
    Joined(u8),
}

/// An open WebSocket.
pub struct WebSocket {
    conn: Conn,
    config: Config,
    state: State,
    /// Bytes from the peer: `input[from..to]` are not used yet.
    input: Vec<u8>,
    from: usize,
    to: usize,
    /// A fragmented message so far, and its opcode while it is not complete.
    parts: Vec<u8>,
    parts_op: Option<u8>,
    /// Frames for the peer: `output[sent..]` waits.
    output: Vec<u8>,
    sent: usize,
    /// Random bytes for masks, used from the end.
    masks: [u8; 256],
    masks_left: usize,
}

impl WebSocket {
    /// Connect to a `wss://` or `ws://` URL.
    pub async fn connect(url: &str, tls: &TlsConfig, config: Config) -> Result<Self, Error> {
        let url = Url::parse(url)?;
        timeout(config.connect_time, Self::open(&url, tls, config)).await?
    }

    async fn open(url: &Url, tls: &TlsConfig, config: Config) -> Result<Self, Error> {
        let mut conn = url.open(tls, config.connect_time / 2).await?;
        let mut nonce = [0; 16];
        random(&mut nonce)?;
        let key = base64(&nonce);
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: rt2\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\n\r\n",
            url.path, url.authority
        );
        conn.write_all(request.as_bytes()).await?;
        let mut input = Vec::new();
        let head = read_head(&mut conn, &mut input).await?;
        if head.status != 101 {
            return Err(Error::Refused { status: head.status, retry_after: head.retry_after() });
        }
        if !head.has_token("upgrade", "websocket") || !head.has_token("connection", "upgrade") {
            return Err(Error::Protocol("the handshake answer has no upgrade"));
        }
        if head.header("sec-websocket-accept").map(str::trim) != Some(&accept_key(&key)) {
            return Err(Error::Protocol("the handshake answer is for another request"));
        }
        if head.header("sec-websocket-extensions").is_some() || head.header("sec-websocket-protocol").is_some() {
            return Err(Error::Protocol("the server uses an extension or a protocol that was not asked for"));
        }
        let to = input.len();
        input.resize(BUFFER.max(to), 0);
        Ok(WebSocket {
            conn,
            config,
            state: State::Open,
            input,
            from: 0,
            to,
            parts: Vec::new(),
            parts_op: None,
            output: Vec::new(),
            sent: 0,
            masks: [0; 256],
            masks_left: 0,
        })
    }

    /// The next message. Safe to cancel. After an error the connection is of no more use.
    pub async fn next(&mut self) -> Result<Message<'_>, Error> {
        let found = poll_fn(|cx| self.poll_found(cx)).await?;
        self.view(&found)
    }

    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Result<Message<'_>, Error>> {
        let found = ready!(self.poll_found(cx))?;
        Poll::Ready(self.view(&found))
    }

    fn poll_found(&mut self, cx: &mut Context<'_>) -> Poll<Result<Found, Error>> {
        loop {
            let output = self.poll_output(cx)?;
            if self.state == State::Closed {
                // The answer to the peer's close still has to go out.
                ready!(output);
                return Poll::Ready(Err(Error::Closed));
            }
            match self.take_message() {
                Ok(Some(found)) => {
                    // A pong should not wait until the caller comes back.
                    let _ = self.poll_output(cx)?;
                    return Poll::Ready(Ok(found));
                }
                Ok(None) => {}
                Err(e) => {
                    self.fail(&e);
                    let _ = self.poll_output(cx);
                    return Poll::Ready(Err(e));
                }
            }
            self.make_room();
            let n = ready!(self.conn.poll_read(cx, &mut self.input[self.to..]))?;
            if n == 0 {
                self.state = State::Closed;
                return Poll::Ready(Err(Error::Io(io::Error::new(io::ErrorKind::UnexpectedEof, "ended without a close frame"))));
            }
            self.to += n;
        }
    }

    /// Room for at least one more byte behind `to`.
    fn make_room(&mut self) {
        if self.from == self.to {
            (self.from, self.to) = (0, 0);
        } else if self.to == self.input.len() {
            if self.from > 0 {
                self.input.copy_within(self.from..self.to, 0);
                self.to -= self.from;
                self.from = 0;
            } else {
                // One frame is larger than the buffer. `take_frame` has checked its size against the limit.
                self.input.resize(self.input.len() * 2, 0);
            }
        }
    }

    /// Take frames until a message is complete or the bytes run out.
    fn take_message(&mut self) -> Result<Option<Found>, Error> {
        while let Some(Frame { fin, op, payload }) = self.take_frame()? {
            match op {
                0 => {
                    let op = self.parts_op.ok_or(Error::Protocol("a continuation of nothing"))?;
                    self.parts.extend_from_slice(&self.input[payload]);
                    if fin {
                        self.parts_op = None;
                        if op == TEXT {
                            text(&self.parts)?;
                        }
                        return Ok(Some(Found::Joined(op)));
                    }
                }
                TEXT | BINARY => {
                    if self.parts_op.is_some() {
                        return Err(Error::Protocol("a new message inside a fragmented one"));
                    }
                    if fin {
                        if op == TEXT {
                            text(&self.input[payload.clone()])?;
                        }
                        return Ok(Some(Found::Whole(op, payload)));
                    }
                    self.parts.clear();
                    self.parts.extend_from_slice(&self.input[payload]);
                    self.parts_op = Some(op);
                }
                PING => {
                    if self.state == State::Open {
                        let start = self.output.len();
                        self.put_frame(PONG, payload.len(), start)?;
                        self.output.extend_from_slice(&self.input[payload.clone()]);
                        self.mask_from(start);
                    }
                    return Ok(Some(Found::Whole(PING, payload)));
                }
                PONG => return Ok(Some(Found::Whole(PONG, payload))),
                _ => {
                    let code = close_code(&self.input[payload.clone()])?;
                    if self.state == State::Open {
                        self.queue(CLOSE, code.map(u16::to_be_bytes).as_ref().map_or(&[], |c| &c[..]))?;
                    }
                    self.state = State::Closed;
                    return Ok(Some(Found::Whole(CLOSE, payload)));
                }
            }
        }
        Ok(None)
    }

    /// Take the next frame if all of it is here. Checks everything that its header can tell first, so a frame that
    /// is too large is refused before its payload is read.
    fn take_frame(&mut self) -> Result<Option<Frame>, Error> {
        let b = &self.input[self.from..self.to];
        let &[first, second, ..] = b else { return Ok(None) };
        if first & 0x70 != 0 {
            return Err(Error::Protocol("a reserved bit is set"));
        }
        if second & 0x80 != 0 {
            return Err(Error::Protocol("a server's frame is masked"));
        }
        let (fin, op) = (first & 0x80 != 0, first & 0x0f);
        if !matches!(op, 0 | TEXT | BINARY | CLOSE | PING | PONG) {
            return Err(Error::Protocol("an unknown opcode"));
        }
        let (head, size) = match second {
            126 => match b.get(2..4) {
                Some(l) => (4, u64::from(u16::from_be_bytes(l.try_into().expect("2 bytes")))),
                None => return Ok(None),
            },
            127 => match b.get(2..10) {
                Some(l) => (10, u64::from_be_bytes(l.try_into().expect("8 bytes"))),
                None => return Ok(None),
            },
            n => (2, u64::from(n)),
        };
        if op >= CLOSE && (!fin || size > 125) {
            return Err(Error::Protocol("a control frame is fragmented or too long"));
        }
        let before = if op == 0 { self.parts.len() } else { 0 };
        let max = self.config.max_message;
        let Some(size) = usize::try_from(size).ok().filter(|s| *s <= max.saturating_sub(before)) else {
            return Err(Error::TooLarge { size: size.saturating_add(u64::try_from(before).expect("a length")), max });
        };
        if b.len() - head < size {
            return Ok(None);
        }
        let start = self.from + head;
        self.from = start + size;
        Ok(Some(Frame { fin, op, payload: start..start + size }))
    }

    fn view(&self, found: &Found) -> Result<Message<'_>, Error> {
        let (op, b) = match found {
            Found::Whole(op, r) => (*op, &self.input[r.clone()]),
            Found::Joined(op) => (*op, &self.parts[..]),
        };
        Ok(match op {
            // SAFETY: `take_message` checked exactly these bytes, and nothing has touched them since: `Found` is made
            // and used within one call that holds `self`.
            TEXT => Message::Text(unsafe { std::str::from_utf8_unchecked(b) }),
            BINARY => Message::Binary(b),
            PING => Message::Ping(b),
            PONG => Message::Pong(b),
            _ => Message::Close(close_code(b)?.map(|c| (c, std::str::from_utf8(&b[2..]).expect("close_code checked it")))),
        })
    }

    /// Queue a message. It leaves with the next call of `next` or `flush`.
    pub fn queue_text(&mut self, s: &str) -> Result<(), Error> {
        self.queue_open(TEXT, s.as_bytes())
    }

    pub fn queue_binary(&mut self, b: &[u8]) -> Result<(), Error> {
        self.queue_open(BINARY, b)
    }

    /// Queue a ping with at most 125 bytes. The peer sends them back as [`Message::Pong`].
    pub fn queue_ping(&mut self, b: &[u8]) -> Result<(), Error> {
        if b.len() > 125 {
            return Err(Error::Protocol("a ping holds at most 125 bytes"));
        }
        self.queue_open(PING, b)
    }

    /// Send a message. If this is cancelled the message stays queued.
    pub async fn send_text(&mut self, s: &str) -> Result<(), Error> {
        self.queue_text(s)?;
        self.flush().await
    }

    /// Ready when the kernel has everything that was queued.
    pub async fn flush(&mut self) -> Result<(), Error> {
        poll_fn(|cx| self.poll_output(cx)).await
    }

    /// Close in order: send a close frame, wait at most `wait` for the peer's, and drop what comes before it.
    pub async fn close(mut self, code: u16, wait: Duration) -> Result<(), Error> {
        if self.state == State::Open {
            self.queue(CLOSE, &code.to_be_bytes())?;
            self.state = State::Closing;
        }
        timeout(wait, async {
            loop {
                match self.next().await {
                    Err(Error::Closed) => return Ok(()),
                    Err(e) => return Err(e),
                    Ok(_) => {}
                }
            }
        })
        .await?
    }

    fn queue_open(&mut self, op: u8, b: &[u8]) -> Result<(), Error> {
        if self.state != State::Open {
            return Err(Error::Closed);
        }
        self.queue(op, b)
    }

    fn queue(&mut self, op: u8, b: &[u8]) -> Result<(), Error> {
        let start = self.output.len();
        self.put_frame(op, b.len(), start)?;
        self.output.extend_from_slice(b);
        self.mask_from(start);
        Ok(())
    }

    /// Header and mask of a frame; its payload has to follow, then `mask_from`.
    fn put_frame(&mut self, op: u8, len: usize, start: usize) -> Result<(), Error> {
        if start - self.sent + len > self.config.max_backlog {
            return Err(Error::Backlog);
        }
        self.output.push(0x80 | op);
        if let Ok(short @ 0..=125) = u8::try_from(len) {
            self.output.push(0x80 | short);
        } else if let Ok(medium) = u16::try_from(len) {
            self.output.push(0x80 | 126);
            self.output.extend_from_slice(&medium.to_be_bytes());
        } else {
            self.output.push(0x80 | 127);
            self.output.extend_from_slice(&u64::try_from(len).expect("a length").to_be_bytes());
        }
        // The mask must not be predictable (RFC 6455, 10.3). One call for the system's random bytes covers 64 frames.
        if self.masks_left == 0 {
            if let Err(e) = random(&mut self.masks) {
                self.output.truncate(start);
                return Err(e.into());
            }
            self.masks_left = self.masks.len();
        }
        self.output.extend_from_slice(&self.masks[self.masks_left - 4..self.masks_left]);
        self.masks_left -= 4;
        Ok(())
    }

    /// Apply the mask to the payload of the frame that starts at `start` and is the last in `output`.
    fn mask_from(&mut self, start: usize) {
        let head = match self.output[start + 1] & 0x7f {
            126 => 4,
            127 => 10,
            _ => 2,
        };
        let (mask, payload) = self.output[start + head..].split_at_mut(4);
        let word: [u8; 4] = (&*mask).try_into().expect("4 bytes");
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= word[i & 3];
        }
    }

    fn poll_output(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        while self.sent < self.output.len() {
            match ready!(self.conn.poll_write(cx, &self.output[self.sent..]))? {
                0 => return Poll::Ready(Err(io::Error::from(io::ErrorKind::WriteZero).into())),
                n => self.sent += n,
            }
        }
        self.output.clear();
        self.sent = 0;
        self.conn.poll_flush(cx).map_err(Error::Io)
    }

    /// Tell the peer why the connection ends, as far as that goes.
    fn fail(&mut self, e: &Error) {
        let code: u16 = match e {
            Error::Protocol("text is not UTF-8") => 1007,
            Error::Protocol(_) => 1002,
            Error::TooLarge { .. } => 1009,
            _ => 1011,
        };
        if self.state == State::Open {
            let _ = self.queue(CLOSE, &code.to_be_bytes());
        }
        self.state = State::Closed;
    }
}

fn text(b: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(b).map_err(|_| Error::Protocol("text is not UTF-8"))
}

/// Check a close frame's payload and return its code.
fn close_code(b: &[u8]) -> Result<Option<u16>, Error> {
    match *b {
        [] => Ok(None),
        [_] => Err(Error::Protocol("half a close code")),
        [x, y, ref reason @ ..] => {
            let code = u16::from_be_bytes([x, y]);
            if !matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999) {
                return Err(Error::Protocol("a close code that must not be sent"));
            }
            text(reason)?;
            Ok(Some(code))
        }
    }
}

fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = c.iter().fold(0usize, |n, b| n << 8 | usize::from(*b)) << (8 * (3 - c.len()));
        for i in 0..4 {
            s.push(if i <= c.len() { char::from(ABC[n >> (18 - 6 * i) & 63]) } else { '=' });
        }
    }
    s
}

fn accept_key(key: &str) -> String {
    base64(&Sha1::new().chain_update(key).chain_update("258EAFA5-E914-47DA-95CA-C5AB0DC85B11").finalize())
}

/// Connects again and again to one URL, with waits between the tries.
pub struct Reconnector {
    url: String,
    tls: TlsConfig,
    config: Config,
    backoff: Backoff,
    /// When the last connection was opened. `None`: the last try failed, or there was none.
    opened: Option<Instant>,
    tried: bool,
    /// A wait that the server asked for.
    server_wait: Duration,
}

/// A connection that lived this long was a good one: the waits start small again. A server that accepts and then
/// closes at once must not be asked in a tight loop.
const STABLE: Duration = Duration::from_secs(30);
/// Longest `Retry-After` that is followed as it is.
const MAX_SERVER_WAIT: Duration = Duration::from_secs(300);

impl Reconnector {
    pub fn new(url: &str, tls: TlsConfig, config: Config, backoff: Backoff) -> Self {
        Reconnector { url: url.to_owned(), tls, config, backoff, opened: None, tried: false, server_wait: Duration::ZERO }
    }

    /// How long to wait before a try that would start `now`. `None`: it is the first.
    fn next_wait(&mut self, now: Instant) -> Option<Duration> {
        if self.opened.take().is_some_and(|t| now - t >= STABLE) {
            self.backoff.reset();
        }
        if !std::mem::replace(&mut self.tried, true) {
            return None;
        }
        Some(self.backoff.next_wait().max(std::mem::take(&mut self.server_wait)))
    }

    /// Wait if there was a try before, then try once. Safe to cancel, a cancelled try counts as failed.
    pub async fn connect(&mut self) -> Result<WebSocket, Error> {
        if let Some(wait) = self.next_wait(Instant::now()) {
            super::timer::sleep(wait).await;
        }
        let r = WebSocket::connect(&self.url, &self.tls, self.config).await;
        match &r {
            Ok(_) => self.opened = Some(Instant::now()),
            Err(Error::Refused { retry_after: Some(w), .. }) => self.server_wait = (*w).min(MAX_SERVER_WAIT),
            Err(_) => {}
        }
        r
    }

    /// Try until it works. `failed` hears of every error.
    pub async fn connect_until_ok(&mut self, mut failed: impl FnMut(&Error)) -> WebSocket {
        loop {
            match self.connect().await {
                Ok(ws) => return ws,
                Err(e) => failed(&e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_start_over_only_after_a_connection_that_lasted() {
        let (first, max) = (Duration::from_millis(100), Duration::from_secs(100));
        let mut r = Reconnector::new("ws://127.0.0.1:1/", TlsConfig::new(), Config::default(), Backoff::new(first, max));
        let now = Instant::now();
        assert_eq!(r.next_wait(now), None, "the first try does not wait");
        for i in 0..5 {
            // Opened, and cut just before it counts as good.
            r.opened = Some(now);
            assert!(r.next_wait(now + STABLE - Duration::from_millis(1)).unwrap() >= first * 2u32.pow(i) / 2, "try {i}");
        }
        r.opened = Some(now);
        assert!(r.next_wait(now + STABLE).unwrap() <= first);
        // What the server asked for counts if it is longer, once.
        r.server_wait = Duration::from_secs(7);
        assert_eq!(r.next_wait(now), Some(Duration::from_secs(7)));
        assert!(r.next_wait(now).unwrap() <= first * 4);
    }

    #[test]
    fn the_handshake_example_of_the_rfc() {
        assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert_eq!((base64(b"").as_str(), base64(b"f").as_str(), base64(b"fo").as_str(), base64(b"foo").as_str()), ("", "Zg==", "Zm8=", "Zm9v"));
    }
}

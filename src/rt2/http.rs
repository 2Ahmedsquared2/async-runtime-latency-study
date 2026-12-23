//! A small HTTP/1.1 client: one GET on a connection of its own, for a snapshot next to a stream.
//!
//! No redirects, no compression, no connection reuse, no cookies. Every size has a limit.

use super::combine::timeout;
use super::dns::connect_host;
use super::tls::{Conn, TlsConfig, TlsStream};
use std::io;
use std::time::Duration;

/// Most bytes of a status line with its headers.
pub(crate) const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;

pub(crate) fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

/// The parts of a `ws`, `wss`, `http` or `https` URL that a request needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    pub tls: bool,
    /// A name or an IP address, an IPv6 address without its brackets.
    pub host: String,
    pub port: u16,
    /// Path and query, at least `/`.
    pub path: String,
    /// Host and port as they stand in the `Host` header.
    pub authority: String,
}

impl Url {
    pub fn parse(url: &str) -> io::Result<Self> {
        let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidInput, format!("rt2: bad URL ({why}): {url:?}"));
        // Everything else could smuggle a header into the request.
        if !url.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(bad("only visible ASCII is allowed, encode the rest"));
        }
        let (scheme, rest) = url.split_once("://").ok_or_else(|| bad("no scheme"))?;
        let tls = match scheme {
            "wss" | "https" => true,
            "ws" | "http" => false,
            _ => return Err(bad("scheme")),
        };
        if rest.contains('#') {
            return Err(bad("fragment"));
        }
        let cut = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(cut);
        if authority.contains('@') {
            return Err(bad("user name"));
        }
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let (h, p) = v6.split_once(']').ok_or_else(|| bad("bracket"))?;
            (h, if p.is_empty() { None } else { Some(p.strip_prefix(':').ok_or_else(|| bad("port"))?) })
        } else {
            authority.split_once(':').map_or((authority, None), |(h, p)| (h, Some(p)))
        };
        let port = match port {
            None if tls => 443,
            None => 80,
            Some(p) if p.bytes().all(|b| b.is_ascii_digit()) => p.parse().map_err(|_| bad("port"))?,
            Some(_) => return Err(bad("port")),
        };
        if host.is_empty() {
            return Err(bad("host"));
        }
        let path = if path.starts_with('/') { path.to_owned() } else { format!("/{path}") };
        Ok(Url { tls, host: host.to_owned(), port, path, authority: authority.to_owned() })
    }

    /// Look the host up, connect, and do the TLS handshake if the scheme asks for it.
    pub(crate) async fn open(&self, tls: &TlsConfig, per_address: Duration) -> io::Result<Conn> {
        let tcp = connect_host(&self.host, self.port, per_address).await?;
        tcp.set_nodelay(true)?;
        if !self.tls {
            return Ok(Conn::Plain(tcp));
        }
        Ok(Conn::Tls(Box::new(TlsStream::connect(tcp, &self.host, tls).await?)))
    }
}

/// Status and headers of a response.
#[derive(Clone, Debug)]
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

impl Head {
    /// The first header of that name, in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.0.eq_ignore_ascii_case(name)).map(|h| h.1.as_str())
    }

    pub(crate) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.headers.iter().filter(move |h| h.0.eq_ignore_ascii_case(name)).map(|h| h.1.as_str())
    }

    /// Whether a header that is a comma-separated list has `token` in it, in any case.
    pub(crate) fn has_token(&self, name: &str, token: &str) -> bool {
        self.all(name).flat_map(|v| v.split(',')).any(|t| t.trim().eq_ignore_ascii_case(token))
    }

    /// `Retry-After`, if it is given in seconds.
    pub fn retry_after(&self) -> Option<Duration> {
        self.header("retry-after")?.trim().parse().ok().map(Duration::from_secs)
    }
}

/// Read a response's head. What came after it stays in `buf`.
pub(crate) async fn read_head(conn: &mut Conn, buf: &mut Vec<u8>) -> io::Result<Head> {
    loop {
        {
            let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
            let mut res = httparse::Response::new(&mut headers);
            if let httparse::Status::Complete(len) = res.parse(buf).map_err(|e| invalid(format!("rt2: bad HTTP response: {e}")))? {
                let headers = res
                    .headers
                    .iter()
                    .map(|h| {
                        let v = std::str::from_utf8(h.value).map_err(|_| invalid("rt2: a header is not UTF-8"))?;
                        Ok((h.name.to_owned(), v.to_owned()))
                    })
                    .collect::<io::Result<_>>()?;
                let head = Head { status: res.code.expect("a complete response has a status"), headers };
                buf.drain(..len);
                return Ok(head);
            }
        }
        if buf.len() >= MAX_HEAD {
            return Err(invalid("rt2: the HTTP headers are too long"));
        }
        if conn.read_more(buf, MAX_HEAD).await? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "rt2: closed before the HTTP headers ended"));
        }
    }
}

/// A response with its whole body.
#[derive(Clone, Debug)]
pub struct Response {
    pub head: Head,
    pub body: Vec<u8>,
}

/// Limits of one request.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// For everything, from the lookup of the name to the last byte.
    pub time: Duration,
    pub max_body: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { time: Duration::from_secs(10), max_body: 16 << 20 }
    }
}

/// GET `url`. A status such as 404 or 429 is a response, not an error.
pub async fn get(url: &str, tls: &TlsConfig, limits: Limits) -> io::Result<Response> {
    let url = Url::parse(url)?;
    timeout(limits.time, exchange(&url, tls, limits)).await?
}

async fn exchange(url: &Url, tls: &TlsConfig, limits: Limits) -> io::Result<Response> {
    let mut conn = url.open(tls, limits.time / 2).await?;
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: rt2\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        url.path, url.authority
    );
    conn.write_all(request.as_bytes()).await?;
    let mut buf = Vec::new();
    let head = loop {
        let head = read_head(&mut conn, &mut buf).await?;
        if head.status >= 200 {
            break head;
        }
        if head.status == 101 {
            return Err(invalid("rt2: the server changed the protocol"));
        }
    };
    let body = read_body(&mut conn, buf, &head, limits.max_body).await?;
    Ok(Response { head, body })
}

fn too_large(max: usize) -> io::Error {
    invalid(format!("rt2: the body is larger than {max} bytes"))
}

async fn read_body(conn: &mut Conn, mut buf: Vec<u8>, head: &Head, max: usize) -> io::Result<Vec<u8>> {
    if matches!(head.status, 204 | 304) {
        return Ok(Vec::new());
    }
    let length = {
        let mut all = head.all("content-length");
        let first = all.next();
        if all.any(|other| Some(other) != first) {
            return Err(invalid("rt2: two different content lengths"));
        }
        first
    };
    if let Some(coding) = head.header("transfer-encoding") {
        if length.is_some() || !coding.trim().eq_ignore_ascii_case("chunked") {
            return Err(invalid(format!("rt2: transfer encoding {coding:?}, length {length:?}")));
        }
        return read_chunks(conn, buf, max).await;
    }
    let cut = || io::Error::new(io::ErrorKind::UnexpectedEof, "rt2: the body ended early");
    if let Some(length) = length {
        let digits = !length.is_empty() && length.bytes().all(|b| b.is_ascii_digit());
        let length: usize = length.parse().ok().filter(|_| digits).ok_or_else(|| invalid(format!("rt2: content length {length:?}")))?;
        if length > max {
            return Err(too_large(max));
        }
        while buf.len() < length {
            if conn.read_more(&mut buf, length).await? == 0 {
                return Err(cut());
            }
        }
        buf.truncate(length);
        return Ok(buf);
    }
    // No length: the body lasts until the connection ends. With TLS a cut is an error from `poll_read`.
    while buf.len() <= max {
        if conn.read_more(&mut buf, max + 1).await? == 0 {
            return if buf.len() <= max { Ok(buf) } else { Err(too_large(max)) };
        }
    }
    Err(too_large(max))
}

async fn read_chunks(conn: &mut Conn, mut buf: Vec<u8>, max: usize) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut at = 0;
    loop {
        // Size line. `httparse` accepts and skips chunk extensions.
        let (line, size) = loop {
            match httparse::parse_chunk_size(&buf[at..]).map_err(|_| invalid("rt2: bad chunk size"))? {
                httparse::Status::Complete(r) => break r,
                httparse::Status::Partial if buf.len() - at > 1024 => return Err(invalid("rt2: a chunk size line is too long")),
                httparse::Status::Partial => more(conn, &mut buf, &mut at).await?,
            }
        };
        at += line;
        if size == 0 {
            // Trailers, if any, up to an empty line. The connection is not used again, so nothing has to follow it.
            return Ok(body);
        }
        let size = usize::try_from(size).ok().filter(|s| *s <= max - body.len()).ok_or_else(|| too_large(max))?;
        let mut left = size;
        while left > 0 {
            if at == buf.len() {
                more(conn, &mut buf, &mut at).await?;
            }
            let n = left.min(buf.len() - at);
            body.extend_from_slice(&buf[at..at + n]);
            at += n;
            left -= n;
        }
        while buf.len() - at < 2 {
            more(conn, &mut buf, &mut at).await?;
        }
        if &buf[at..at + 2] != b"\r\n" {
            return Err(invalid("rt2: a chunk is longer than its size"));
        }
        at += 2;
    }
}

/// Drop what was used from `buf` and read on.
async fn more(conn: &mut Conn, buf: &mut Vec<u8>, at: &mut usize) -> io::Result<()> {
    buf.drain(..*at);
    *at = 0;
    let room = buf.len() + 16 * 1024;
    if conn.read_more(buf, room).await? == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "rt2: the body ended early"));
    }
    Ok(())
}

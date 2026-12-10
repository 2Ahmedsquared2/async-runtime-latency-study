//! Record Hyperliquid PUBLIC websocket market data (trades, l2Book). No keys, no orders.
//! Usage: hl_record <out.jsonl> <seconds> <COIN>...
#[path = "../hl.rs"] #[allow(dead_code)] mod hl;
use futures_util::{SinkExt, StreamExt};
use std::io::Write;
use tokio_tungstenite::tungstenite::Message;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 { eprintln!("usage: hl_record <out.jsonl> <seconds> <COIN>..."); std::process::exit(2); }
    // ring: pure-Rust build (no cmake); PQ key exchange is irrelevant for public market data.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let secs: u64 = a[2].parse().expect("seconds");
    let coins: Vec<&str> = a[3..].iter().map(String::as_str).collect();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[1]).expect("create out"));
    let (mut ws, _) = connect().await;
    for m in hl::subscribe_msgs(&coins) { ws.send(Message::Text(m)).await.expect("subscribe"); }
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(secs);
    let mut t0 = None; let mut n = 0u64;
    while let Ok(Some(Ok(msg))) = tokio::time::timeout_at(deadline, ws.next()).await {
        if let Message::Text(txt) = msg {
            let now = std::time::Instant::now();
            let t_ns = now.duration_since(*t0.get_or_insert(now)).as_nanos() as u64;
            serde_json::to_writer(&mut out, &hl::Record { t_ns, msg: txt.to_string() }).unwrap();
            out.write_all(b"\n").unwrap(); n += 1;
        }
    }
    out.flush().unwrap();
    eprintln!("recorded {n} messages to {}", a[1]);
}

/// Connect directly, or through an HTTP CONNECT proxy when HTTPS_PROXY is set (Reason cloud has no DNS).
async fn connect() -> (tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, tokio_tungstenite::tungstenite::handshake::client::Response) {
    let proxy = std::env::var("HTTPS_PROXY").or_else(|_| std::env::var("https_proxy")).ok();
    let Some(proxy) = proxy else { return tokio_tungstenite::connect_async(hl::WS_URL).await.expect("connect") };
    let rest = proxy.split("://").last().unwrap().trim_end_matches('/');
    let (auth, hostport) = match rest.rsplit_once('@') { Some((a, h)) => (Some(a), h), None => (None, rest) };
    let mut tcp = tokio::net::TcpStream::connect(hostport).await.expect("proxy connect");
    let mut req = "CONNECT api.hyperliquid.xyz:443 HTTP/1.1\r\nHost: api.hyperliquid.xyz:443\r\n".to_string();
    if let Some(a) = auth { req += &format!("Proxy-Authorization: Basic {}\r\n", b64(&pct_decode(a))); }
    req += "\r\n";
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    tcp.write_all(req.as_bytes()).await.expect("proxy write");
    let mut head = Vec::new(); let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") { tcp.read_exact(&mut b).await.expect("proxy read"); head.push(b[0]); }
    let status = String::from_utf8_lossy(&head);
    assert!(status.split_whitespace().nth(1) == Some("200"), "proxy refused: {}", status.lines().next().unwrap_or(""));
    tokio_tungstenite::client_async_tls(hl::WS_URL, tcp).await.expect("ws handshake")
}

fn pct_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes(); let mut o = Vec::new(); let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { o.push(v); i += 3; continue; }
        }
        o.push(b[i]); i += 1;
    }
    o
}

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    o
}

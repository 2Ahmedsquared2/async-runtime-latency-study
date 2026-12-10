//! Local fake exchange for harness tests. No network venue.
//!
//! The [`ThrowawayKey`] is throwaway and never a real venue key.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::io::Read;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

type HmacSha256 = Hmac<Sha256>;

/// Throwaway HMAC key material (32 bytes). Never a real venue key.
#[derive(Clone)]
pub struct ThrowawayKey([u8; 32]);

impl ThrowawayKey {
    /// Fill 32 bytes from `/dev/urandom` (no crypto RNG crate).
    pub fn generate() -> Self {
        let mut buf = [0u8; 32];
        let mut f = std::fs::File::open("/dev/urandom").expect("open /dev/urandom");
        f.read_exact(&mut buf).expect("read /dev/urandom");
        Self(buf)
    }

    fn sign(&self, msg: &[u8]) -> [u8; 32] {
        let mut mac = HmacSha256::new_from_slice(&self.0).expect("hmac key");
        mac.update(msg);
        let result = mac.finalize().into_bytes();
        let mut out = [0u8; 32];
        out.copy_from_slice(&result);
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub cloid: u64,
    pub coin: String,
    pub is_buy: bool,
    pub px: f64,
    pub sz: f64,
}

#[derive(Deserialize)]
struct SignedLine {
    cloid: u64,
    coin: String,
    is_buy: bool,
    px: f64,
    sz: f64,
    sig: String,
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(format!("bad hex digit {}", b as char)),
    }
}

/// One JSON line: order fields plus `"sig"` = hex HMAC-SHA256 over canonical
/// `serde_json` of the order.
pub fn encode(key: &ThrowawayKey, order: &Order) -> String {
    let mut canonical = serde_json::to_string(order).expect("order json");
    let sig = hex_encode(&key.sign(canonical.as_bytes()));
    canonical.pop();
    canonical.push_str(&format!(r#","sig":"{sig}"}}"#));
    canonical.push('\n');
    canonical
}

/// Returns exactly `{"ack":<cloid>}` on valid signature, else `{"reject":"<reason>"}`.
pub fn handle(key: &ThrowawayKey, line: &str) -> String {
    let line = line.trim();
    let signed: SignedLine = match serde_json::from_str(line) {
        Ok(s) => s,
        Err(e) => return format!(r#"{{"reject":"{e}"}}"#),
    };
    let order = Order {
        cloid: signed.cloid,
        coin: signed.coin,
        is_buy: signed.is_buy,
        px: signed.px,
        sz: signed.sz,
    };
    let canonical = match serde_json::to_string(&order) {
        Ok(c) => c,
        Err(e) => return format!(r#"{{"reject":"{e}"}}"#),
    };
    let sig_bytes = match hex_decode(&signed.sig) {
        Ok(b) => b,
        Err(e) => return format!(r#"{{"reject":"{e}"}}"#),
    };
    let expected = key.sign(canonical.as_bytes());
    if sig_bytes.as_slice() != expected.as_slice() {
        return r#"{"reject":"bad signature"}"#.to_string();
    }
    format!(r#"{{"ack":{}}}"#, order.cloid)
}

/// Line-based TCP server: each line is `handle`d; response written back with newline.
///
/// The key is throwaway and never a real venue key.
pub async fn serve_tokio(listener: TcpListener, key: ThrowawayKey) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let key = key.clone();
        tokio::spawn(async move {
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            loop {
                line.clear();
                match stream.read_line(&mut line).await {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
                let resp = handle(&key, &line);
                let writer = stream.get_mut();
                if writer.write_all(resp.as_bytes()).await.is_err() {
                    break;
                }
                if writer.write_all(b"\n").await.is_err() {
                    break;
                }
            }
        });
    }
}

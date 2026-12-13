//! Raw io_uring echo pair for the registered-buffers knob (A2). monoio 0.2.4 exposes no
//! registered-buffer API, so this measures the knob without a runtime: a client thread
//! and a server thread, each with its own ring, doing one blocking submit_and_wait per
//! op. `registered_buffers=false` uses Read/Write; `true` registers each side's single
//! buffer and uses ReadFixed/WriteFixed. Only that differs between the two trials.
use crate::adapters::{check, refusal, Knobs};
use hdrhistogram::Histogram;
use io_uring::{opcode, types, IoUring};
use serde_json::Value;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

const ENTRIES: u32 = 8;

struct Side { ring: IoUring, buf: Vec<u8>, fixed: bool, fd: types::Fd }
impl Side {
    fn new(s: &std::net::TcpStream, size: usize, fixed: bool, fill: u8) -> Result<Self, String> {
        let ring = refusal(IoUring::new(ENTRIES))?;
        let mut buf = vec![fill; size];
        if fixed {
            let iov = [libc::iovec { iov_base: buf.as_mut_ptr().cast(), iov_len: buf.len() }];
            // SAFETY: `buf` is owned by this Side, never reallocated, and outlives the ring
            // registration (the ring is dropped with the Side, before or with the buffer).
            refusal(unsafe { ring.submitter().register_buffers(&iov) })?;
        }
        Ok(Side { ring, buf, fixed, fd: types::Fd(s.as_raw_fd()) })
    }
    /// One read or write op covering buf[off..]; returns the byte count.
    fn op(&mut self, write: bool, off: usize) -> std::io::Result<usize> {
        let (p, n) = (self.buf[off..].as_mut_ptr(), (self.buf.len() - off) as u32);
        let e = match (write, self.fixed) {
            (false, false) => opcode::Read::new(self.fd, p, n).offset(u64::MAX).build(),
            (true, false) => opcode::Write::new(self.fd, p, n).offset(u64::MAX).build(),
            (false, true) => opcode::ReadFixed::new(self.fd, p, n, 0).offset(u64::MAX).build(),
            (true, true) => opcode::WriteFixed::new(self.fd, p, n, 0).offset(u64::MAX).build(),
        };
        // SAFETY: the buffer and fd stay alive until the completion is reaped below.
        unsafe { self.ring.submission().push(&e).map_err(|_| std::io::Error::other("sq full"))?; }
        self.ring.submit_and_wait(1)?;
        let c = self.ring.completion().next().ok_or_else(|| std::io::Error::other("no cqe"))?;
        if c.result() < 0 { return Err(std::io::Error::from_raw_os_error(-c.result())); }
        Ok(c.result() as usize)
    }
    fn all(&mut self, write: bool) -> std::io::Result<()> {
        let mut off = 0;
        while off < self.buf.len() {
            match self.op(write, off)? { 0 => return Err(std::io::ErrorKind::UnexpectedEof.into()), k => off += k }
        }
        Ok(())
    }
}

/// Server core: the next allowed CPU after the client's (wrapping), never the client's own.
pub fn server_core(client: usize, allowed: &[usize]) -> Option<usize> {
    let mut a: Vec<usize> = allowed.iter().copied().filter(|&c| c != client).collect();
    a.sort_unstable();
    a.iter().copied().find(|&c| c > client).or_else(|| a.first().copied())
}

pub fn uring_raw(wl: &str, w: Duration, m: Duration, k: &Knobs) -> Result<Histogram<u64>, String> {
    check(k, &["pin_core", "registered_buffers", "nodelay"])?;
    let size = match wl { "echo64" => 64, "echo4k" => 4096, o => return Err(format!("uring-raw: workload {o} not supported (echo64/echo4k only)")) };
    let fixed = match k.get("registered_buffers") { None => false, Some(Value::Bool(b)) => *b, Some(v) => return Err(format!("registered_buffers must be a bool, got {v}")) };
    let nd = k.get("nodelay").and_then(Value::as_bool).unwrap_or(true);
    let pin = k.get("pin_core").and_then(Value::as_u64);
    // Allowed CPUs are read before pinning: after it, the process mask is one core.
    let allowed: Vec<usize> = core_affinity::get_core_ids().unwrap_or_default().into_iter().map(|c| c.id).collect();
    let srv_core = match pin { Some(c) => Some(server_core(c as usize, &allowed).ok_or_else(|| format!("no allowed core distinct from {c} for the server"))?), None => None };
    if let Some(c) = pin { if !core_affinity::set_for_current(core_affinity::CoreId { id: c as usize }) { return Err(format!("could not pin to core {c}")); } }
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let addr = l.local_addr().map_err(|e| e.to_string())?;
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let srv = std::thread::spawn(move || {
        if let Some(c) = srv_core { if !core_affinity::set_for_current(core_affinity::CoreId { id: c }) { let _ = ready_tx.send(Err(format!("could not pin server to core {c}"))); return; } }
        let (s, _) = match l.accept() { Ok(x) => x, Err(e) => { let _ = ready_tx.send(Err(e.to_string())); return; } };
        let _ = s.set_nodelay(nd);
        let mut side = match Side::new(&s, size, fixed, 0) { Ok(x) => { let _ = ready_tx.send(Ok(())); x } Err(e) => { let _ = ready_tx.send(Err(e)); return; } };
        while side.all(false).is_ok() { if side.all(true).is_err() { break; } }
    });
    let c = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
    c.set_nodelay(nd).map_err(|e| e.to_string())?;
    let side = Side::new(&c, size, fixed, 1);
    let srv_ready = ready_rx.recv().map_err(|_| "server thread died".to_string())?;
    let mut side = match (side, srv_ready) { (Ok(s), Ok(())) => s, (Err(e), _) | (_, Err(e)) => { drop(c); let _ = srv.join(); return Err(e); } };
    let mut h = Histogram::<u64>::new_with_bounds(1, 60_000_000_000, 3).unwrap();
    let mut rt = |rec: bool, h: &mut Histogram<u64>| -> Result<(), String> {
        let t = Instant::now(); side.all(true).map_err(|e| e.to_string())?; side.all(false).map_err(|e| e.to_string())?;
        if rec { h.record((t.elapsed().as_nanos() as u64).max(1)).unwrap(); } Ok(())
    };
    let end = Instant::now() + w; while Instant::now() < end { rt(false, &mut h)?; }
    let end = Instant::now() + m; while Instant::now() < end { rt(true, &mut h)?; }
    drop(side); drop(c); srv.join().map_err(|_| "server panicked".to_string())?;
    Ok(h)
}

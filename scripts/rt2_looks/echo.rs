// For measure.py. `rt2_echo <spin|park> <load> <seconds> <server cpu> <client cpu> <out.json>`: an echo server on rt2 in epoll mode, and a
// client with plain sockets on another core. Times are round trips of 64 bytes in ns, from when the message was due, not from when it went out.
use async_runtime_latency::rt2::{spawn, Config, Idle, Runtime, TcpListener};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const SIZE: usize = 64;

fn pin(cpu: usize) {
    // SAFETY: cpu_set_t is a plain bit mask for which zero is valid, and the call reads it only.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_SET(cpu, &mut set);
        assert_eq!(libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set), 0, "no CPU {cpu}");
    }
}

fn serve(idle: Idle, cpu: usize, tell: std::sync::mpsc::Sender<SocketAddr>) {
    Runtime::with_config(Config { direct_sockets: 0, idle, pin_core: Some(cpu), ..Config::default() }).block_on(async move {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        tell.send(l.local_addr().unwrap()).unwrap();
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            s.set_nodelay(true).unwrap();
            drop(spawn(async move {
                let mut b = [0u8; SIZE];
                while s.read_exact(&mut b).await.is_ok() && s.write_all(&b).await.is_ok() {}
            }));
        }
    });
}

struct Conn {
    s: TcpStream,
    have: usize,
    due: Instant,
}

impl Conn {
    fn send(&mut self, due: Instant) {
        self.due = due;
        self.s.write_all(&[7; SIZE]).unwrap();
    }

    /// True once the whole reply is in.
    fn replied(&mut self) -> bool {
        match self.s.read(&mut [0u8; SIZE][self.have..]) {
            Ok(n) => {
                assert!(n > 0, "the server closed a connection");
                self.have = (self.have + n) % SIZE;
                self.have == 0
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => false,
            Err(e) => panic!("{e}"),
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let idle = match a[1].as_str() {
        "spin" => Idle::NeverPark,
        "park" => Idle::Park,
        x => panic!("no mode {x}"),
    };
    // Connections, messages that are due together, and the time between two sends. None: the next goes when the reply is in.
    let (conns, together, gap) = match a[2].as_str() {
        "idle" => (2, 1, Some(Duration::from_millis(1))),
        "expected" => (16, 1, Some(Duration::from_micros(100))),
        "peak" => (16, 16, None),
        "burst" => (100, 100, Some(Duration::from_millis(3))),
        x => panic!("no load {x}"),
    };
    let seconds: f64 = a[3].parse().expect("seconds");
    let (server, client): (usize, usize) = (a[4].parse().expect("cpu"), a[5].parse().expect("cpu"));
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || serve(idle, server, tell));
    let addr = told.recv().unwrap();
    pin(client);
    let mut cs: Vec<Conn> = (0..conns)
        .map(|_| {
            let mut s = TcpStream::connect(addr).unwrap();
            s.set_nodelay(true).unwrap();
            s.write_all(&[7; SIZE]).unwrap();
            s.read_exact(&mut [0u8; SIZE]).unwrap();
            s.set_nonblocking(true).unwrap();
            Conn { s, have: 0, due: Instant::now() }
        })
        .collect();
    let mut ns: Vec<u64> = Vec::with_capacity(1 << 20);
    let warm = Instant::now() + Duration::from_millis(200);
    let end = warm + Duration::from_secs_f64(seconds);
    let mut late = 0;
    if let Some(gap) = gap {
        let (mut due, mut next) = (Instant::now() + gap, 0);
        while due < end {
            // The replies of the last send took longer than the gap.
            late += u32::from(due >= warm && Instant::now() > due + gap);
            while Instant::now() < due {
                std::hint::spin_loop();
            }
            let mut left: Vec<usize> = (0..together).map(|i| (next + i) % conns).collect();
            next = (next + together) % conns;
            for &i in &left {
                cs[i].send(due);
            }
            while !left.is_empty() {
                left.retain(|&i| {
                    let done = cs[i].replied();
                    if done && due >= warm {
                        ns.push(u64::try_from(due.elapsed().as_nanos()).unwrap());
                    }
                    !done
                });
            }
            due += gap;
        }
    } else {
        for c in &mut cs {
            c.send(Instant::now());
        }
        while Instant::now() < end {
            for c in &mut cs {
                if c.replied() {
                    let now = Instant::now();
                    if c.due >= warm {
                        ns.push(u64::try_from((now - c.due).as_nanos()).unwrap());
                    }
                    c.send(now);
                }
            }
        }
    }
    ns.sort_unstable();
    let q = |per_mille: usize| ns[(ns.len() - 1) * per_mille / 1000];
    let json = format!("{{\"replies\": {}, \"late\": {late}, \"p50\": {}, \"p99\": {}, \"p999\": {}}}", ns.len(), q(500), q(990), q(999));
    std::fs::write(&a[6], json).unwrap();
    // The server never ends.
    std::process::exit(0);
}

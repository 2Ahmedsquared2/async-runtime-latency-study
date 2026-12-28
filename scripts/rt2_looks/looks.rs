// For measure.py. `rt2_looks <ready> <rounds> <cpu or -> <out.json>`: looks of a spinning runtime on epoll that find `ready` events.
//
// ready 0: a round is 200 us in which nothing comes, and a sample is one look. Otherwise a round writes one byte to each of `ready`
// sockets and waits until all their readers have it, and a sample is a round, timed from the last write. Needs epoll.c in LD_PRELOAD.
use async_runtime_latency::rt2::{sleep, spawn, Config, Runtime, TcpListener};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

fn counts() -> [u64; 65] {
    // SAFETY: looks a name up; the result is checked. epoll.c defines it as an array of 65 unsigned longs, and only this thread changes it.
    unsafe {
        let p = libc::dlsym(libc::RTLD_DEFAULT, c"look_counts".as_ptr()).cast::<[u64; 65]>();
        assert!(!p.is_null(), "run it with epoll.c in LD_PRELOAD");
        p.read_volatile()
    }
}

fn looks() -> u64 {
    counts().iter().sum()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (ready, rounds): (usize, u32) = (a[1].parse().expect("ready"), a[2].parse().expect("rounds"));
    let pin_core = (a[3] != "-").then(|| a[3].parse().expect("cpu"));
    let mut ns: Vec<f64> = Vec::with_capacity(rounds as usize);
    let (before, after) = Runtime::with_config(Config { direct_sockets: 0, pin_core, ..Config::default() }).block_on(async {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (got, main) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(None::<Waker>)));
        let mut far = Vec::new();
        // One reader waits in the case with nothing ready too: a runtime with no waiting socket does not look.
        for _ in 0..ready.max(1) {
            let s = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
            s.set_nodelay(true).unwrap();
            far.push(s);
            let (mut near, _) = l.accept().await.unwrap();
            let (got, main) = (got.clone(), main.clone());
            drop(spawn(async move {
                while near.read_exact(&mut [0u8; 1]).await.is_ok() {
                    got.set(got.get() + 1);
                    if got.get() == ready {
                        main.take().expect("the main task waits").wake();
                    }
                }
            }));
        }
        sleep(Duration::from_millis(1)).await;
        let before = counts();
        for _ in 0..rounds {
            if ready == 0 {
                let (n, start) = (looks(), Instant::now());
                sleep(Duration::from_micros(200)).await;
                ns.push(start.elapsed().as_nanos() as f64 / (looks() - n) as f64);
                continue;
            }
            got.set(0);
            for s in &mut far {
                s.write_all(&[1]).unwrap();
            }
            let start = Instant::now();
            std::future::poll_fn(|cx| {
                if got.get() == ready {
                    return Poll::Ready(());
                }
                main.replace(Some(cx.waker().clone()));
                Poll::Pending
            })
            .await;
            ns.push(start.elapsed().as_nanos() as f64);
        }
        (before, counts())
    });
    let by: Vec<(usize, u64)> = (0..65).map(|n| (n, after[n] - before[n])).filter(|x| x.1 > 0).collect();
    let samples = if ready == 0 { by.iter().map(|x| x.1).sum() } else { u64::from(rounds) };
    let looks: Vec<String> = by.iter().map(|(n, c)| format!("\"{n}\": {c}")).collect();
    ns.sort_unstable_by(f64::total_cmp);
    let q = |p: usize| ns[(ns.len() - 1) * p / 100];
    let json = format!("{{\"samples\": {samples}, \"looks\": {{{}}}, \"p50\": {:.2}, \"p99\": {:.2}}}", looks.join(", "), q(50), q(99));
    std::fs::write(&a[4], json).unwrap();
}

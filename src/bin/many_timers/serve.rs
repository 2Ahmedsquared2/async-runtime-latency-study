//! The program on each runtime. The tasks are the same text for all; only the calls differ, and each runtime uses its own timeout.
use serde_json::{Map, Value};

use crate::program::Program;

type Done = Result<(), String>;

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Run the program inside a runtime: how it starts a task, connects, reads a whole buffer, and waits for a message no longer than a limit.
/// A wait gives the message, or `None` when the time was over.
macro_rules! program {
    (
        $program:expr,
        |$t:ident| $spawn:expr,
        $connect:path,
        |$s:ident, $b:ident| $read:expr,
        |$id:ident, $limit:ident, $recv:ident| $wait:expr
    ) => {{
        use $crate::program::{watched, Program, BURST_BYTES};
        let Program { conns, mut driver, .. } = $program;
        let mut tasks = Vec::with_capacity(conns.len());
        for mut c in conns {
            let (all, timed) = (c.all.clone(), c.timed);
            tasks.push(if timed {
                let $t = watched(all, timed, async move {
                    loop {
                        let $limit = c.arm();
                        let got = {
                            let ($id, $recv) = (c.id, c.mail.recv());
                            $wait
                        };
                        if !c.took(got) {
                            break;
                        }
                    }
                });
                $spawn
            } else {
                let $t = watched(all, timed, async move {
                    loop {
                        c.arm();
                        let got = Some(c.mail.recv().await);
                        if !c.took(got) {
                            break;
                        }
                    }
                });
                $spawn
            });
        }
        let $t = async move {
            if !driver.flood().await {
                return;
            }
            let at = match driver.listen() {
                Ok(at) => at,
                Err(e) => return driver.fail(e),
            };
            let mut $s = match $connect(at).await {
                Ok(s) => s,
                Err(e) => return driver.lost(text(e)),
            };
            let mut $b = vec![0u8; BURST_BYTES];
            for _ in 0..driver.bursts() {
                let (r, back): (Result<(), String>, Vec<u8>) = $read;
                $b = back;
                if let Err(e) = r {
                    return driver.lost(e);
                }
                driver.burst(&$b);
            }
            driver.silence().await;
        };
        let _ = $spawn.await;
        // To drop a task ends it in some runtimes, so they are kept until here.
        drop(tasks);
    }};
}
pub(crate) use program;

/// The settings of each runtime.
const RUNTIMES: [(&str, &[&str]); 6] =
    [("tokio", &["pin_core"]), ("smol", &["pin_core"]), ("glommio", &["pin_core"]), ("monoio", &["pin_core"]), ("compio", &["pin_core"]), ("rt2", &["pin_core", "idle"])];

pub struct Setup {
    rt: &'static str,
    #[cfg_attr(not(feature = "rt2"), allow(dead_code))]
    knobs: Map<String, Value>,
    pub pin: Option<usize>,
}

/// A kernel that refuses io_uring is NOT RUN (exit 3), as in the study's program.
fn uring(e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::EINVAL | libc::EPERM | libc::ENOSYS) => format!("NOT RUN: kernel refused io_uring setup: {e}"),
        _ => format!("io_uring setup failed: {e}"),
    }
}

impl Setup {
    pub fn new(rt: &str, knobs: &Map<String, Value>) -> Result<Self, String> {
        let (rt, settings) = *RUNTIMES.iter().find(|r| r.0 == rt).ok_or_else(|| format!("no runtime {rt}"))?;
        if rt == "rt2" && !cfg!(feature = "rt2") {
            return Err("this binary was built without --features rt2".into());
        }
        for (k, v) in knobs {
            if !settings.contains(&k.as_str()) {
                return Err(format!("unsupported setting {k}"));
            }
            if !(if k == "pin_core" { v.is_u64() } else { v.is_string() }) {
                return Err(format!("unsupported value {k}={v}"));
            }
        }
        let pin = knobs.get("pin_core").and_then(Value::as_u64).map(|c| usize::try_from(c).expect("64 bit"));
        if let Some(cpu) = pin.filter(|&id| !core_affinity::get_core_ids().unwrap_or_default().contains(&core_affinity::CoreId { id })) {
            return Err(format!("pin_core: CPU {cpu} is not one that this process may use"));
        }
        Ok(Setup { rt, knobs: knobs.clone(), pin })
    }

    fn pin_here(&self) -> Done {
        match self.pin {
            Some(id) if !core_affinity::set_for_current(core_affinity::CoreId { id }) => Err(format!("could not pin to CPU {id}")),
            _ => Ok(()),
        }
    }

    pub fn serve(&self, p: Program) -> Done {
        match self.rt {
            "tokio" => self.tokio(p),
            "smol" => self.smol(p),
            "glommio" => self.glommio(p),
            "monoio" => self.monoio(p),
            "compio" => self.compio(p),
            _ => self.rt2(p),
        }
    }

    fn tokio(&self, p: Program) -> Done {
        use tokio::io::AsyncReadExt;
        self.pin_here()?;
        tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(text)?.block_on(async move {
            program!(
                p,
                |t| tokio::spawn(t),
                tokio::net::TcpStream::connect,
                |s, b| (s.read_exact(&mut b).await.map(|_| ()).map_err(text), b),
                |_id, limit, recv| tokio::time::timeout(limit, recv).await.ok()
            )
        });
        Ok(())
    }

    /// smol ships no timeout function. Its documentation builds one from `Timer::after` and `or`, and so does this.
    fn smol(&self, p: Program) -> Done {
        use futures_lite::{AsyncReadExt, FutureExt};
        use async_runtime_latency::{placement::spawn_notifier, workloads::start_smol_threads};
        self.pin_here()?;
        // smol's own threads get the CPUs of the thread that starts them, so that is a thread placed like the watch: not on the runtime's CPU.
        spawn_notifier(start_smol_threads).join().map_err(|_| "smol's threads did not start")?;
        // One thread, as for the others: the executor runs where `block_on` is.
        let ex = smol::LocalExecutor::new();
        smol::block_on(ex.run(async {
            program!(
                p,
                |t| ex.spawn(t),
                smol::net::TcpStream::connect,
                |s, b| (s.read_exact(&mut b).await.map_err(text), b),
                |_id, limit, recv| async { Some(recv.await) }.or(async { smol::Timer::after(limit).await; None }).await
            )
        }));
        Ok(())
    }

    fn glommio(&self, p: Program) -> Done {
        use futures_lite::AsyncReadExt;
        use glommio::{LocalExecutorBuilder, Placement};
        let b = LocalExecutorBuilder::new(self.pin.map_or(Placement::Unbound, Placement::Fixed));
        b.spawn(move || async move {
            program!(
                p,
                |t| glommio::spawn_local(t),
                glommio::net::TcpStream::connect,
                |s, b| (s.read_exact(&mut b).await.map_err(text), b),
                |_id, limit, recv| glommio::timer::timeout(limit, async { Ok(recv.await) }).await.ok()
            )
        })
        .map_err(text)?
        .join()
        .map_err(text)
    }

    fn monoio(&self, p: Program) -> Done {
        use monoio::io::AsyncReadRentExt;
        self.pin_here()?;
        monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().enable_timer().build().map_err(uring)?.block_on(async move {
            program!(
                p,
                |t| monoio::spawn(t),
                monoio::net::TcpStream::connect,
                |s, b| {
                    let (r, back) = s.read_exact(b).await;
                    (r.map(|_| ()).map_err(text), back)
                },
                |_id, limit, recv| monoio::time::timeout(limit, recv).await.ok()
            )
        });
        Ok(())
    }

    fn compio(&self, p: Program) -> Done {
        use compio::io::AsyncReadExt;
        self.pin_here()?;
        compio::runtime::RuntimeBuilder::new().build().map_err(uring)?.block_on(async move {
            program!(
                p,
                |t| compio::runtime::spawn(t),
                compio::net::TcpStream::connect,
                |s, b| {
                    let compio::BufResult(r, back) = s.read_exact(b).await;
                    (r.map(|_| ()).map_err(text), back)
                },
                |_id, limit, recv| compio::runtime::time::timeout(limit, recv).await.ok()
            )
        });
        Ok(())
    }

    #[cfg(not(feature = "rt2"))]
    fn rt2(&self, _: Program) -> Done {
        Err("this binary was built without --features rt2".into())
    }

    #[cfg(feature = "rt2")]
    fn rt2(&self, p: Program) -> Done {
        use async_runtime_latency::rt2;
        rt2::Runtime::try_with_config(rt2::config_from_knobs(&self.knobs)?)?.block_on(async move {
            program!(
                p,
                |t| rt2::spawn(t),
                rt2::TcpStream::connect,
                |s, b| (s.read_exact(&mut b).await.map(|_| ()).map_err(text), b),
                |_id, limit, recv| rt2::timeout(limit, recv).await.ok()
            )
        });
        Ok(())
    }
}

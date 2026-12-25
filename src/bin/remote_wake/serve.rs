//! The task on each runtime, one runtime to a thread and one thread to a CPU. The task is the same for all; only the call that starts it
//! differs.
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Waker};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::program::{drive, All, Node, Sent, Tally};

type Done = Result<(), String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The settings of each runtime. `floor` is the control: the same task on a thread that polls it again and again, with no runtime.
const RUNTIMES: [(&str, &[&str]); 7] =
    [("floor", &[]), ("tokio", &[]), ("smol", &[]), ("glommio", &[]), ("monoio", &[]), ("compio", &[]), ("rt2", &["idle"])];

#[derive(Clone)]
pub struct Setup {
    pub rt: &'static str,
    #[cfg_attr(not(feature = "rt2"), allow(dead_code))]
    knobs: Map<String, Value>,
    /// The CPU of each runtime.
    cpus: Option<Vec<usize>>,
}

/// A kernel that refuses io_uring is NOT RUN (exit 3), as in the study's program.
fn uring(e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::EINVAL | libc::EPERM | libc::ENOSYS) => format!("NOT RUN: kernel refused io_uring setup: {e}"),
        _ => format!("io_uring setup failed: {e}"),
    }
}

pub fn pin(cpu: usize) -> Done {
    if core_affinity::set_for_current(core_affinity::CoreId { id: cpu }) { Ok(()) } else { Err(format!("could not pin to CPU {cpu}")) }
}

impl Setup {
    pub fn new(rt: &str, knobs: &Map<String, Value>, cpus: Option<Vec<usize>>) -> Result<Self, String> {
        let (rt, settings) = *RUNTIMES.iter().find(|r| r.0 == rt).ok_or_else(|| format!("no runtime {rt}"))?;
        if rt == "rt2" && !cfg!(feature = "rt2") {
            return Err("this binary was built without --features rt2".into());
        }
        if let Some(k) = knobs.keys().find(|k| !settings.contains(&k.as_str())) {
            return Err(format!("unsupported setting {k}"));
        }
        #[cfg(feature = "rt2")]
        async_runtime_latency::rt2::config_from_knobs(knobs)?;
        Ok(Setup { rt, knobs: knobs.clone(), cpus })
    }

    /// Start the runtimes one after the other, so that each is made in the same order in every run, then send the messages from this thread.
    pub fn run(&self, all: &Arc<All>, nodes: Vec<Node>, warm: Duration, measure: Duration) -> Result<(Sent, Vec<Tally>), String> {
        let mut threads = Vec::with_capacity(nodes.len());
        let mut started = Ok(());
        for (i, node) in nodes.into_iter().enumerate() {
            let setup = self.clone();
            threads.push(std::thread::spawn(move || {
                if let Some(cpus) = &setup.cpus {
                    pin(cpus[node.id])?;
                }
                setup.serve(node)
            }));
            let limit = Instant::now() + Duration::from_secs(10);
            while all.ready() <= i && !threads[i].is_finished() && Instant::now() < limit {
                std::thread::sleep(Duration::from_micros(100));
            }
            if all.ready() <= i {
                started = Err(format!("{}: runtime {i} did not start", self.rt));
                break;
            }
        }
        let sent = started.map(|()| drive(all, warm, measure));
        let limit = Instant::now() + Duration::from_secs(10);
        while threads.iter().any(|t| !t.is_finished()) && Instant::now() < limit {
            all.stop();
            std::thread::sleep(Duration::from_millis(1));
        }
        // One that hangs is left behind. Its counts are missing, so the run fails, and the end of the program ends it.
        for t in threads.into_iter().filter(JoinHandle::is_finished) {
            t.join().map_err(|_| format!("{}: a runtime panicked", self.rt))??;
        }
        let (sent, tallies) = (sent?, all.tallies());
        let changed: u64 = tallies.iter().map(|t| t.other_waker).sum();
        if changed > 0 {
            return Err(format!("NOT RUN: {}: the waker of a task changed, in {changed} polls", self.rt));
        }
        Ok((sent, tallies))
    }

    fn serve(&self, node: Node) -> Done {
        match self.rt {
            "floor" => floor(node),
            "tokio" => tokio(node),
            "smol" => smol(node),
            "glommio" => glommio(node),
            "monoio" => monoio(node),
            "compio" => compio(node),
            _ => self.rt2(node),
        }
    }

    #[cfg(not(feature = "rt2"))]
    fn rt2(&self, _: Node) -> Done {
        Err("this binary was built without --features rt2".into())
    }

    #[cfg(feature = "rt2")]
    fn rt2(&self, node: Node) -> Done {
        use async_runtime_latency::rt2;
        rt2::Runtime::try_with_config(rt2::config_from_knobs(&self.knobs)?)?.block_on(async move { rt2::spawn(node).await });
        Ok(())
    }
}

fn floor(mut node: Node) -> Done {
    let mut cx = Context::from_waker(Waker::noop());
    while Pin::new(&mut node).poll(&mut cx).is_pending() {
        std::hint::spin_loop();
    }
    Ok(())
}

fn tokio(node: Node) -> Done {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(text)?;
    rt.block_on(async move { tokio::spawn(node).await }).map_err(text)
}

fn smol(node: Node) -> Done {
    // One thread, as for the others: the executor runs where `block_on` is.
    let ex = smol::LocalExecutor::new();
    let task = ex.spawn(node);
    smol::block_on(ex.run(task));
    Ok(())
}

fn glommio(node: Node) -> Done {
    use glommio::{GlommioError, LocalExecutorBuilder, Placement};
    // Unbound: the thread has its CPU already.
    let ex = LocalExecutorBuilder::new(Placement::Unbound).make().map_err(|e| match e {
        GlommioError::IoError(e) => uring(e),
        e => text(e),
    })?;
    ex.run(async move { glommio::spawn_local(node).await });
    Ok(())
}

fn monoio(node: Node) -> Done {
    let mut rt = monoio::RuntimeBuilder::<monoio::IoUringDriver>::new().enable_timer().build().map_err(uring)?;
    rt.block_on(async move { monoio::spawn(node).await });
    Ok(())
}

fn compio(node: Node) -> Done {
    let rt = compio::runtime::RuntimeBuilder::new().build().map_err(uring)?;
    rt.block_on(async move { compio::runtime::spawn(node).await }).map_err(|_| "the task panicked".into())
}

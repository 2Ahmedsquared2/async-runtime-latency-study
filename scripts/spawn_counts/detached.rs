// For count.py. `spawn_detached <rounds>`: each round starts 100 tasks, drops each handle at once and lets the tasks run.
use async_runtime_latency::rt2::{spawn, Runtime};
use std::{future::poll_fn, task::Poll};

fn main() {
    let rounds: u32 = std::env::args().nth(1).expect("rounds").parse().expect("a number");
    Runtime::new().block_on(async move {
        for _ in 0..rounds {
            for _ in 0..100 {
                drop(spawn(async {}));
            }
            let mut again = true;
            poll_fn(|cx| {
                if !std::mem::take(&mut again) {
                    return Poll::Ready(());
                }
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
        }
    });
}

//! Not written yet.
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Shape {
    pub timers: usize,
    pub mixed: bool,
}

pub fn shape(_: &str) -> Option<Shape> {
    Some(Shape { timers: 0, mixed: false })
}

pub struct Plan {
    pub shape: Shape,
    pub warm: Duration,
    pub measure: Duration,
    pub sender_cpu: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub timers: u64,
    pub live_start: u64,
    pub live_end: u64,
    pub fired: u64,
    pub early: u64,
    pub early_by_max_ns: u64,
    pub late_by_max_ns: u64,
    pub while_running: u64,
    pub empty_polls: u64,
    pub wrong: u64,
    pub sent: u64,
    pub handled: u64,
    pub finished: bool,
}

impl Counts {
    pub fn failures(&self) -> Vec<String> {
        Vec::new()
    }
}

pub struct Conn {
    pub timed: bool,
}

impl Conn {
    pub fn arm(&mut self) -> Duration {
        Duration::ZERO
    }
    pub fn deadline(&self) -> Instant {
        Instant::now()
    }
}

pub struct Outcome {
    pub counts: Counts,
}

pub struct Shared;

impl Shared {
    pub fn outcome(&self) -> Outcome {
        Outcome { counts: Counts::default() }
    }
}

pub struct Program {
    pub all: Arc<Shared>,
    pub conns: Vec<Conn>,
}

impl Program {
    pub fn new(_: Plan) -> Self {
        Program { all: Arc::new(Shared), conns: Vec::new() }
    }
}

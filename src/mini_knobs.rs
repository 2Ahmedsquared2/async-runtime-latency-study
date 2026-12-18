//! `mini-knob` settings: each mechanism of the `mini` runtime as its own switch, read from
//! `ARL_KNOBS` (docs/mini-runtime.md). This file holds only what needs no Linux call (parsing and
//! the decisions the run loop makes), so it builds and is tested on any host.
use serde_json::{Map, Value};
use std::time::Duration;

/// How the idle thread waits for the next timer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TimerMode {
    /// `epoll_wait` with a whole-millisecond timeout, rounded up (today's step 1).
    #[default]
    Base,
    /// `epoll_pwait2` with a nanosecond timeout.
    Pwait2,
    /// One timerfd in the epoll set, armed to the earliest deadline.
    Timerfd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tuning {
    pub timer: TimerMode,
    /// `prctl(PR_SET_TIMERSLACK)` on the thread that creates the runtime (later threads inherit it), in ns.
    pub slack_ns: Option<u64>,
    /// Poll I/O after every N task polls (and when idle); `None` polls after every batch.
    pub event_interval: Option<u32>,
    /// Spin this long on the run queue and a zero-timeout poll before parking.
    pub spin_us: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed { pub tuning: Tuning, pub pin_core: Option<usize>, pub cached_wakers: bool, pub never_park: bool }

/// Upper bounds: a value past one is a typo, and would make the switch act as another one
/// (a huge `spin_us` is `never_park`, a huge `event_interval` never polls I/O).
pub const SPIN_US_MAX: u64 = 1_000_000;
pub const EVENT_INTERVAL_MAX: u64 = 65_536;
/// `CPU_SETSIZE`: `core_affinity` panics on a core at or above it.
pub const PIN_CORE_MAX: u64 = 1023;

const KEYS: [&str; 7] = ["timer", "timer_slack_ns", "event_interval", "spin_us", "pin_core", "cached_wakers", "never_park"];

/// A key or value that is not understood is refused: a trial whose knob is silently ignored would
/// measure the base under another name.
pub fn parse(raw: &str) -> Result<Parsed, String> {
    let k: Map<String, Value> = serde_json::from_str(raw).map_err(|e| format!("ARL_KNOBS: {e}"))?;
    for key in k.keys() {
        if !KEYS.contains(&key.as_str()) { return Err(format!("unsupported setting {key}")); }
    }
    let bad = |key: &str, v: &Value| format!("unsupported value {key}={v}");
    let pos = |key: &str| -> Result<Option<u64>, String> {
        match k.get(key) { None => Ok(None), Some(v) => match v.as_u64() { Some(n) if n > 0 => Ok(Some(n)), _ => Err(bad(key, v)) } }
    };
    let flag = |key: &str| -> Result<bool, String> {
        match k.get(key) { None => Ok(false), Some(v) => v.as_bool().ok_or_else(|| bad(key, v)) }
    };
    let timer = match k.get("timer") {
        None => TimerMode::Base,
        Some(v) => match v.as_str() { Some("builtin") => TimerMode::Base, Some("pwait2") => TimerMode::Pwait2, Some("timerfd") => TimerMode::Timerfd, _ => return Err(bad("timer", v)) },
    };
    let capped = |key: &str, max: u64| -> Result<Option<u64>, String> {
        match pos(key)? { Some(n) if n > max => Err(format!("{key} {n} is above the limit {max}")), v => Ok(v) }
    };
    let event_interval = capped("event_interval", EVENT_INTERVAL_MAX)?.map(|n| n as u32);
    let pin_core = capped("pin_core", PIN_CORE_MAX)?.map(|c| c as usize);
    let p = Parsed {
        tuning: Tuning { timer, slack_ns: capped("timer_slack_ns", crate::slack::MAX_NS)?, event_interval, spin_us: capped("spin_us", SPIN_US_MAX)?.unwrap_or(0) },
        pin_core, cached_wakers: flag("cached_wakers")?, never_park: flag("never_park")?,
    };
    // A switch that cannot act must not look like one that did.
    if p.never_park && (timer != TimerMode::Base || p.tuning.spin_us > 0) {
        return Err("never_park never parks: timer and spin_us have nothing to act on".into());
    }
    Ok(p)
}

impl Tuning {
    /// Called after each task poll: is it time to poll I/O? With no interval, I/O is polled once per batch instead.
    pub fn io_due(&self, polls_since_io: u32) -> bool { self.event_interval.is_some_and(|n| polls_since_io >= n) }
}

/// What the idle thread asks the kernel for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Park {
    /// `epoll_wait(timeout_ms)`; -1 waits for ever.
    Millis(i32),
    /// `epoll_pwait2` with this timeout in ns.
    Nanos(u64),
    /// Wait for ever in `epoll_wait`; the timerfd is armed to `arm_ns` first (None: disarmed).
    Timerfd { arm_ns: Option<u64> },
}

/// `remaining` is the time to the earliest timer, `None` with no timer. A timerfd given 0 ns is
/// disarmed, so an overdue timer arms for 1 ns.
pub fn park(mode: TimerMode, remaining: Option<Duration>) -> Park {
    match (mode, remaining) {
        (TimerMode::Base, None) => Park::Millis(-1),
        (TimerMode::Base, Some(d)) => Park::Millis(d.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as i32),
        (TimerMode::Pwait2, None) => Park::Millis(-1),
        (TimerMode::Pwait2, Some(d)) => Park::Nanos(d.as_nanos().min(u64::MAX as u128) as u64),
        (TimerMode::Timerfd, None) => Park::Timerfd { arm_ns: None },
        (TimerMode::Timerfd, Some(d)) => Park::Timerfd { arm_ns: Some(d.as_nanos().clamp(1, u64::MAX as u128) as u64) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_knobs_are_the_base() {
        let p = parse("{}").unwrap();
        assert_eq!(p, Parsed { tuning: Tuning::default(), pin_core: None, cached_wakers: false, never_park: false });
        assert_eq!(p.tuning.timer, TimerMode::Base);
    }

    #[test]
    fn every_switch_parses() {
        let p = parse(r#"{"timer":"timerfd","timer_slack_ns":1,"event_interval":61,"spin_us":50,"pin_core":3,"cached_wakers":true}"#).unwrap();
        assert_eq!(p.tuning, Tuning { timer: TimerMode::Timerfd, slack_ns: Some(1), event_interval: Some(61), spin_us: 50 });
        assert_eq!((p.pin_core, p.cached_wakers, p.never_park), (Some(3), true, false));
        assert_eq!(parse(r#"{"timer":"pwait2"}"#).unwrap().tuning.timer, TimerMode::Pwait2);
        assert!(parse(r#"{"never_park":true}"#).unwrap().never_park);
    }

    #[test]
    fn unknown_key_and_bad_values_are_refused() {
        assert!(parse(r#"{"driver":"uring"}"#).unwrap_err().contains("unsupported setting driver"));
        assert!(parse(r#"{"event_interval":"61"}"#).unwrap_err().contains("unsupported value event_interval"));
        for bad in [r#"{"timer":"wheel"}"#, r#"{"timer":1}"#, r#"{"timer_slack_ns":0}"#, r#"{"event_interval":0}"#, r#"{"spin_us":0}"#,
            r#"{"spin_us":-5}"#, r#"{"spin_us":1.5}"#, r#"{"pin_core":0}"#, r#"{"cached_wakers":"yes"}"#, r#"{"never_park":1}"#,
            r#"{"event_interval":4294967296}"#, "[]", "not json"] {
            assert!(parse(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn values_above_their_caps_are_refused_and_the_caps_themselves_pass() {
        assert!(parse(&format!(r#"{{"spin_us":{}}}"#, SPIN_US_MAX)).is_ok());
        assert!(parse(&format!(r#"{{"spin_us":{}}}"#, SPIN_US_MAX + 1)).unwrap_err().contains("spin_us"));
        assert!(parse(&format!(r#"{{"event_interval":{}}}"#, EVENT_INTERVAL_MAX)).is_ok());
        assert!(parse(&format!(r#"{{"event_interval":{}}}"#, EVENT_INTERVAL_MAX + 1)).unwrap_err().contains("event_interval"));
        assert!(parse(&format!(r#"{{"timer_slack_ns":{}}}"#, crate::slack::MAX_NS)).is_ok());
        assert!(parse(&format!(r#"{{"timer_slack_ns":{}}}"#, crate::slack::MAX_NS + 1)).unwrap_err().contains("timer_slack_ns"));
        // The truncating case from the review: 2^32 + 1 would read back from prctl as 1.
        assert!(parse(r#"{"timer_slack_ns":4294967297}"#).is_err());
        assert!(parse(&format!(r#"{{"pin_core":{}}}"#, PIN_CORE_MAX)).is_ok());
        assert!(parse(&format!(r#"{{"pin_core":{}}}"#, PIN_CORE_MAX + 1)).unwrap_err().contains("pin_core"));
    }

    #[test]
    fn never_park_with_timer_or_spin_is_refused() {
        assert!(parse(r#"{"never_park":true,"spin_us":10}"#).is_err());
        assert!(parse(r#"{"never_park":true,"timer":"pwait2"}"#).is_err());
        assert!(parse(r#"{"never_park":true,"event_interval":61,"pin_core":3,"timer_slack_ns":1}"#).is_ok());
        assert!(parse(r#"{"never_park":false,"spin_us":10}"#).is_ok());
    }

    #[test]
    fn io_due_every_n_polls_and_never_without_an_interval() {
        let t = Tuning { event_interval: Some(61), ..Tuning::default() };
        assert!(!t.io_due(60)); assert!(t.io_due(61)); assert!(t.io_due(500));
        assert!(!Tuning::default().io_due(1_000_000));
    }

    #[test]
    fn park_base_rounds_up_to_a_whole_millisecond() {
        let us = Duration::from_micros;
        assert_eq!(park(TimerMode::Base, Some(us(100))), Park::Millis(1));
        assert_eq!(park(TimerMode::Base, Some(us(1000))), Park::Millis(1));
        assert_eq!(park(TimerMode::Base, Some(us(1001))), Park::Millis(2));
        assert_eq!(park(TimerMode::Base, Some(Duration::ZERO)), Park::Millis(0));
        assert_eq!(park(TimerMode::Base, None), Park::Millis(-1));
    }

    #[test]
    fn park_pwait2_keeps_the_nanoseconds() {
        assert_eq!(park(TimerMode::Pwait2, Some(Duration::from_micros(100))), Park::Nanos(100_000));
        assert_eq!(park(TimerMode::Pwait2, Some(Duration::from_nanos(1))), Park::Nanos(1));
        assert_eq!(park(TimerMode::Pwait2, None), Park::Millis(-1));
    }

    #[test]
    fn park_timerfd_never_arms_zero_because_zero_disarms() {
        assert_eq!(park(TimerMode::Timerfd, Some(Duration::from_micros(100))), Park::Timerfd { arm_ns: Some(100_000) });
        assert_eq!(park(TimerMode::Timerfd, Some(Duration::ZERO)), Park::Timerfd { arm_ns: Some(1) });
        assert_eq!(park(TimerMode::Timerfd, None), Park::Timerfd { arm_ns: None });
    }
}

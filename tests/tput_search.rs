//! MST search against a simulated queue: no socket. wrk2-style corrected latency.
use async_runtime_latency::loadgen::{StepResult, StepTimedOut};
use async_runtime_latency::tput::search::{add_common_burst, kernel_counter, obs_of, search, step_config, timed_out_obs, try_search, Mode, Segments, StepAsk, StepObs};
use async_runtime_latency::workloads::hist;
use async_runtime_latency::tput::{Phase, SearchOutcome};
use std::time::Duration;

const MS: u64 = 1_000_000;
const CAPACITY: f64 = 100_000.0;
const PROBE: f64 = 110_000.0; // closed-loop seed; the first range step is 1.2 * probe

fn pass_obs(rate: f64) -> StepObs {
    StepObs {
        achieved: rate,
        corrected_p50: 20_000,
        corrected_p75: 30_000,
        corrected_p99: 200_000,
        corrected_p999: 400_000,
        samples: 50_000,
        ops: 90_000,
        uncorrected_p99: 180_000,
        lag_p99: Some(10_000),
        lost: 0,
        valid: true,
        server_cpu_ms: 3_000,
        gen_cpu_ms: 1_000,
        blocked_ms: Some(7),
        recv_busy: 0.3,
        wall_ms: 3_600,
        histogram: "HIST".into(),
        uncorrected_histogram: "RAW".into(),
        segments: Some(Segments { data: 180_000, all: 200_000 }),
    }
}

/// Offered at or below `cap` is served in full with p99 under 1 ms; above it the queue
/// saturates: achieved sticks at `cap` and corrected p99 goes over 1 ms.
fn queue(cap: f64) -> impl FnMut(&StepAsk) -> StepObs {
    move |ask| {
        if ask.rate <= cap {
            pass_obs(ask.rate)
        } else {
            let mut o = pass_obs(cap);
            o.corrected_p99 = 5 * MS;
            o
        }
    }
}

#[test]
fn simulated_queue_capacity_is_found_within_two_percent() {
    let out = search(Mode::Mst, &[], PROBE, queue(CAPACITY));
    assert_eq!(out.closed_ops_s, PROBE);
    assert!(
        (out.mst1ms - CAPACITY).abs() / CAPACITY <= 0.02,
        "mst {} vs capacity {CAPACITY}",
        out.mst1ms
    );
    assert_eq!(phases(&out), (1, 7), "A14: one range step that fails, then the 7-step bisection");
    assert!(out.points.is_empty(), "mst mode runs no curve");
    assert_eq!(out.dropped, 0);
    assert!(!out.gen_invalid);
    assert!(!out.mst_capped);
}

#[test]
fn a_search_where_every_step_passes_says_so() {
    // The server is faster than the last range step: what the search returns is the end of its range.
    let out = search(Mode::Mst, &[], PROBE, queue(10.0 * PROBE));
    assert!(out.steps.iter().all(|s| s.passed));
    assert!(out.mst_capped);
    assert!(!out.gen_limited);
    assert_eq!(phases(&out), (5, 0), "nothing to bisect");
    for (s, times) in out.steps.iter().zip([1.2, 1.8, 2.7, 4.05, 6.075]) {
        assert!((s.offered_rate / PROBE - times).abs() < 1e-9, "{} times the probe", s.offered_rate / PROBE);
    }
    assert_eq!(out.mst1ms, out.steps[4].offered_rate);
}

/// Range steps and bisection steps; the range steps come first.
fn phases(out: &SearchOutcome) -> (usize, usize) {
    let range = out.steps.iter().take_while(|s| s.phase == Phase::Range).count();
    assert!(out.steps[range..].iter().all(|s| s.phase == Phase::Bisect));
    (range, out.steps.len() - range)
}

#[test]
fn a_capacity_from_half_to_five_times_the_probe_is_found_within_two_percent() {
    for (times, range) in [(0.5, 1), (1.1, 1), (2.0, 3), (5.0, 5)] {
        let out = search(Mode::Mst, &[], PROBE, queue(times * PROBE));
        assert!((out.mst1ms / PROBE / times - 1.0).abs() <= 0.02, "capacity {times} probes, found {}", out.mst1ms / PROBE);
        assert_eq!(phases(&out), (range, 7), "capacity {times} probes");
        assert!(!out.mst_capped && !out.gen_limited);
        // Seven halvings of the gap between the last range step that passed (or 0) and the first that did not.
        let top = out.steps[range - 1].offered_rate;
        let bottom = if range > 1 { out.steps[range - 2].offered_rate } else { 0.0 };
        assert!(times * PROBE - out.mst1ms <= (top - bottom) / 128.0 + 1e-6);
    }
}

/// A generator that is late above `reach`, in front of a server that takes `cap`.
fn late_above(reach: f64, cap: f64) -> impl FnMut(&StepAsk) -> StepObs {
    move |ask| {
        let mut o = queue(cap)(ask);
        if ask.rate > reach {
            o.valid = false;
            o.lag_p99 = Some(80_000);
        }
        o
    }
}

#[test]
fn a_sender_that_runs_out_first_marks_the_run_generator_limited() {
    let out = search(Mode::Mst, &[], PROBE, late_above(1.5 * PROBE, 3.0 * PROBE));
    assert!(out.gen_limited && !out.mst_capped);
    assert!((out.mst1ms / PROBE / 1.5 - 1.0).abs() <= 0.02, "a lower bound at the generator's reach: {}", out.mst1ms / PROBE);
    assert_eq!((out.dropped, out.gen_invalid), (0, false), "A14: a search step does not void the run");
    assert!(out.steps.iter().all(|s| s.valid == s.passed), "the late steps are still written down as invalid");
    // The lag figure alone is enough.
    let out = search(Mode::Mst, &[], PROBE, |ask| {
        let mut o = pass_obs(ask.rate);
        o.lag_p99 = Some(if ask.rate > PROBE { 50_001 } else { 50_000 });
        o
    });
    assert!(out.gen_limited && out.mst1ms <= PROBE);
}

#[test]
fn a_receiver_that_runs_out_first_marks_the_run_generator_limited() {
    let busy_above = |cap: f64, busy: f64| move |ask: &StepAsk| {
        let mut o = queue(cap)(ask);
        o.recv_busy = if ask.rate > 1.5 * PROBE { busy } else { 0.5 };
        o
    };
    let out = search(Mode::Mst, &[], PROBE, busy_above(3.0 * PROBE, 0.81));
    assert!(out.gen_limited && !out.mst_capped);
    assert!((out.mst1ms / PROBE / 3.0 - 1.0).abs() <= 0.02, "A14 point 5: a step that meets the rules passes, however busy the receiver: {}", out.mst1ms / PROBE);
    assert_eq!((out.dropped, out.gen_invalid), (0, false));
    assert!(out.steps.iter().all(|s| s.valid), "valid is about lag only");
    assert!(out.steps.iter().any(|s| s.passed && s.recv_busy == 0.81));
    // At exactly 80% the receiver is not the limit.
    let out = search(Mode::Mst, &[], PROBE, busy_above(3.0 * PROBE, 0.80));
    assert!(!out.gen_limited && (out.mst1ms / PROBE / 3.0 - 1.0).abs() <= 0.02);
}

#[test]
fn an_invalid_high_step_above_valid_failures_is_not_generator_limited() {
    let out = search(Mode::Mst, &[], PROBE, late_above(1.1 * PROBE, 0.5 * PROBE));
    assert!(!out.steps[0].valid, "the first step is past the generator's reach");
    assert!(!out.gen_limited, "the lowest rate that did not pass is the server's own failure");
    assert_eq!((out.dropped, out.gen_invalid), (0, false));
    assert!((out.mst1ms / PROBE / 0.5 - 1.0).abs() <= 0.02);
}

#[test]
fn a_lag_hiccup_never_raises_the_result() {
    for times in [0.5, 1.1, 2.0, 5.0, 10.0] {
        let clean = search(Mode::Mst, &[], PROBE, queue(times * PROBE));
        for k in 0..clean.steps.len() {
            let mut n = 0;
            let out = search(Mode::Mst, &[], PROBE, |ask| {
                let mut o = queue(times * PROBE)(ask);
                if n == k {
                    o.valid = false;
                    o.lag_p99 = Some(80_000);
                }
                n += 1;
                o
            });
            assert!(out.mst1ms <= clean.mst1ms, "capacity {times}, hiccup at step {k}: {} above {}", out.mst1ms, clean.mst1ms);
            assert!(!out.steps[k].passed && !out.mst_capped);
            // Where the hiccup did lower the result, the run says that it is a lower bound.
            assert!(out.mst1ms == clean.mst1ms || out.gen_limited, "capacity {times}, hiccup at step {k}");
        }
    }
}

/// Whether a step with this observation passes: the first step gets it, all others pass.
fn first_step_passes(change: impl Fn(&mut StepObs)) -> bool {
    let mut n = 0;
    let out = search(Mode::Mst, &[], PROBE, |ask| {
        let mut o = pass_obs(ask.rate);
        if n == 0 {
            change(&mut o);
        }
        n += 1;
        o
    });
    assert_eq!(out.steps[0].blocked_ms, Some(7), "the blocked time is written down");
    out.steps[0].passed
}

#[test]
fn each_pass_rule_decides_on_its_own_at_its_limit() {
    let offered = 1.2 * PROBE;
    assert!(first_step_passes(|o| o.corrected_p99 = MS));
    assert!(!first_step_passes(|o| o.corrected_p99 = MS + 1));
    assert!(first_step_passes(|o| o.achieved = 0.99 * offered + 1.0));
    assert!(!first_step_passes(|o| o.achieved = 0.99 * offered - 1.0));
    assert!(!first_step_passes(|o| o.lost = 1));
    assert!(first_step_passes(|o| o.lag_p99 = Some(50_000)));
    assert!(!first_step_passes(|o| o.lag_p99 = Some(50_001)));
}

#[test]
fn a_step_error_ends_the_search() {
    let mut n = 0;
    let out = try_search(Mode::Full, &[1, 2, 3, 4], PROBE, |ask| {
        n += 1;
        if n == 3 { Err("connection reset") } else { Ok(queue(CAPACITY)(ask)) }
    });
    assert_eq!(out.unwrap_err(), "connection reset");
    assert_eq!(n, 3, "no step runs after an error");
}

#[test]
fn a_failing_step_never_raises_the_lower_bound() {
    let mut lo = 0.0f64;
    let out = search(Mode::Mst, &[], PROBE, |ask| {
        let obs = queue(CAPACITY)(ask);
        let passed = obs.achieved >= 0.99 * ask.rate
            && obs.corrected_p99 <= MS
            && obs.lost == 0
            && obs.valid
            && obs.lag_p99.unwrap() <= 50_000;
        if passed {
            lo = lo.max(ask.rate);
        }
        obs
    });
    for s in &out.steps {
        if !s.passed {
            assert!(
                out.mst1ms < s.offered_rate,
                "fail at {} raised or kept MST at {}",
                s.offered_rate,
                out.mst1ms
            );
        }
    }
    assert!(out.mst1ms <= lo + 1e-6, "MST {} above last pass {lo}", out.mst1ms);
}

#[test]
fn an_invalid_curve_or_ladder_point_drops_the_run() {
    let ladder = [10_000, 20_000, 30_000, 40_000];
    for bad in 0..10 {
        let mut n = 0;
        let out = search(Mode::Full, &ladder, PROBE, |ask| {
            let mut o = queue(CAPACITY)(ask);
            if ask.measure == Duration::from_secs(4) {
                if n == bad {
                    o.valid = false;
                    o.lag_p99 = Some(80_000);
                }
                n += 1;
            }
            o
        });
        assert_eq!((out.dropped, out.gen_invalid), (1, true), "point {bad}");
        assert!(!out.points[bad].valid);
        assert!(!out.gen_limited, "that is about the search");
    }
}

#[test]
fn mst_mode_runs_no_curve() {
    let mut curve_asks = 0u32;
    let out = search(Mode::Mst, &[1, 2, 3, 4], PROBE, |ask| {
        if ask.measure == Duration::from_secs(4) {
            curve_asks += 1;
        }
        queue(CAPACITY)(ask)
    });
    assert_eq!(curve_asks, 0);
    assert!(out.points.is_empty());
}

#[test]
fn full_mode_walks_the_curve_and_the_ladder() {
    let ladder = [10_000, 20_000, 30_000, 40_000];
    let mut names = Vec::new();
    let mut warmups = Vec::new();
    let out = search(Mode::Full, &ladder, PROBE, |ask| {
        names.push((ask.rate, ask.measure, ask.burst_window));
        warmups.push(ask.warmup);
        let mut o = queue(CAPACITY)(ask);
        o.samples = if ask.rate >= 30_000.0 { 120_000 } else { 4_000 };
        o
    });
    assert_eq!(phases(&out), (1, 7));
    let point_names: Vec<&str> = out.points.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        point_names,
        ["idle", "c25", "c50", "c75", "c90", "burst", "ladder1", "ladder2", "ladder3", "ladder4"]
    );
    let idle = &out.points[0];
    assert_eq!(idle.offered, 1_000.0);
    assert!(idle.p999.is_none(), "p99.9 only above 100,000 samples");
    let burst = out.points.iter().find(|p| p.name == "burst").unwrap();
    assert!((burst.offered - 0.5 * out.mst1ms).abs() < 1.0);
    assert!(out.points.iter().any(|p| p.p999.is_some()), "p99.9 above 100,000 samples");
    for p in &out.points {
        // 90,000 echoes over 3,000 ms of server CPU, both over the whole step.
        assert_eq!(p.ops_per_cpu_s, 30_000.0);
        assert_eq!((p.blocked_ms, p.recv_busy, p.wall_ms), (Some(7), 0.3, 3_600));
        assert_eq!(p.histogram, "HIST");
        assert_eq!(p.uncorrected_histogram, "RAW");
    }
    for s in &out.steps {
        assert_eq!((s.server_cpu_ms, s.gen_cpu_ms, s.ops_per_cpu_s), (3_000, 1_000, 30_000.0));
    }
    // One range step and 7 bisection steps of 3 s, plus 10 curve points of 4 s.
    assert_eq!(names.iter().filter(|(_, m, _)| *m == Duration::from_secs(3)).count(), 8);
    assert_eq!(names.iter().filter(|(_, m, _)| *m == Duration::from_secs(4)).count(), 10);
    // A12: the whole list after the search, in order: idle, 25, 50, 75 and 90% of the run's own MST1ms, the burst, the ladder.
    let (m, s4) = (out.mst1ms, Duration::from_secs(4));
    let mut want: Vec<_> = [1_000.0, 0.25 * m, 0.5 * m, 0.75 * m, 0.9 * m].iter().map(|r| (*r, s4, None)).collect();
    want.push((0.5 * m, s4, Some(Duration::from_millis(10))));
    want.extend(ladder.iter().map(|r| (*r as f64, s4, None)));
    assert_eq!(names[8..], want[..]);
    assert!(warmups.iter().all(|w| *w == Duration::from_millis(500)), "{warmups:?}");
    let offered: Vec<f64> = out.points.iter().map(|p| p.offered).collect();
    assert_eq!(offered, want.iter().map(|w| w.0).collect::<Vec<_>>(), "each point stores the rate it asked for");
}

#[test]
fn a_step_that_timed_out_has_no_lag_and_is_the_servers_failure() {
    let out = search(Mode::Mst, &[], PROBE, |ask| {
        let mut o = queue(CAPACITY)(ask);
        if ask.rate > CAPACITY {
            (o.achieved, o.lost, o.lag_p99, o.blocked_ms) = (0.0, 1, None, None);
        }
        o
    });
    let s = serde_json::to_value(&out.steps[0]).unwrap();
    assert!(s["lag_p99"].is_null() && s["blocked_ms"].is_null() && s["valid"] == true && s["passed"] == false, "{s}");
    assert!(!out.gen_limited && out.mst1ms > 0.97 * CAPACITY);
}

/// Every figure of a generator step is another number here, so a mix-up or a constant shows.
#[test]
fn a_generator_step_is_read_figure_by_figure() {
    let h = |values: &[u64]| {
        let mut h = hist();
        for v in values { h.record(*v).unwrap(); }
        h
    };
    // 1,000 samples each: 50, 75, 99 and 99.9% fall on different values.
    let ranks = |k: u64| -> Vec<u64> { (1..=1_000u64).map(|i| k * if i <= 500 { 1 } else if i <= 750 { 2 } else if i <= 990 { 3 } else if i <= 999 { 4 } else { 5 }).collect() };
    let mut r = StepResult {
        corrected: h(&ranks(1_000)), uncorrected: h(&ranks(100)), lag: h(&ranks(10)), offered_rate: 9.0, achieved_rate: 8.5, sent: 1_300, received: 1_200,
        blocked_ns: 17_000_000, last_send_ns: 1, window_write: hist(), gen_cpu_ns: 23_000_000, recv_busy: 0.61, gen_invalid: false,
    };
    let near = |a: u64, b: u64| assert!(a.abs_diff(b) <= b / 500 + 1, "{a} is not {b}");
    let o = obs_of(&r, 29, 31);
    near(o.corrected_p50, 1_000);
    near(o.corrected_p75, 2_000);
    near(o.corrected_p99, 3_000);
    near(o.corrected_p999, 4_000);
    near(o.uncorrected_p99, 300);
    near(o.lag_p99.unwrap(), 30);
    assert_eq!((o.achieved, o.samples, o.ops, o.lost, o.valid), (8.5, 1_000, 1_200, 100, true));
    assert_eq!((o.server_cpu_ms, o.gen_cpu_ms, o.blocked_ms, o.recv_busy), (29, 23, Some(17), 0.61));
    assert_eq!(o.wall_ms, 31);
    assert!(!o.histogram.is_empty() && o.histogram != o.uncorrected_histogram);
    (r.gen_invalid, r.lag) = (true, hist());
    let o = obs_of(&r, 29, 31);
    assert_eq!((o.valid, o.lag_p99), (false, Some(u64::MAX)), "a step without lag samples is not valid");
}

#[test]
fn the_generator_gets_the_step_that_was_asked_for() {
    let ask = StepAsk { rate: 1234.6, warmup: Duration::from_millis(500), measure: Duration::from_secs(4), burst_window: Some(Duration::from_millis(10)) };
    let c = step_config(&ask, 4096, &[5, 6, 7]);
    assert_eq!((c.rate, c.warmup, c.measure, c.burst_window), (1235, ask.warmup, ask.measure, ask.burst_window));
    assert_eq!((c.conns, c.msg_len, c.lag_p99_limit_ns, c.cores), (64, 4096, 50_000, vec![5, 6, 7]));
}

#[test]
fn a_time_out_keeps_what_is_known_of_the_step() {
    let ask = StepAsk { rate: 1_000.0, warmup: Duration::from_millis(500), measure: Duration::from_secs(3), burst_window: None };
    let o = timed_out_obs(&StepTimedOut { recv_busy: 0.97, gen_cpu_ns: 41_000_000 }, &ask, 29, 31);
    assert_eq!((o.recv_busy, o.gen_cpu_ms, o.server_cpu_ms), (0.97, 41, 29), "a busy receiver can be the cause");
    assert_eq!((o.achieved, o.lost, o.ops, o.corrected_p99, o.valid), (0.0, 3_500, 0, u64::MAX, true));
    assert_eq!((o.lag_p99, o.blocked_ms, o.wall_ms), (None, None, 31));
}

/// A20, point 5: one more point after the search, at a given rate, in groups every 10 ms. The search itself does not know of it.
#[test]
fn the_common_burst_is_one_more_point_and_changes_nothing_else() {
    let mut out = search(Mode::Full, &[1_000, 2_000, 3_000, 4_000], PROBE, queue(CAPACITY));
    let before = out.clone();
    let mut asked = Vec::new();
    add_common_burst(&mut out, 2_000, |ask| {
        asked.push(ask.clone());
        Ok::<_, ()>(pass_obs(ask.rate))
    })
    .unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].rate, asked[0].burst_window), (2_000.0, Some(Duration::from_millis(10))));
    // The warm-up and the measured time of T1's own burst point.
    assert_eq!((asked[0].warmup, asked[0].measure), (Duration::from_millis(500), Duration::from_secs(4)));
    let last = out.points.pop().unwrap();
    assert_eq!((last.name.as_str(), last.offered, last.valid), ("burst-common", 2_000.0, true));
    assert_eq!(out, before);
}

#[test]
fn a_late_common_burst_drops_the_run_as_every_other_point_does() {
    let mut out = search(Mode::Full, &[1_000, 2_000, 3_000, 4_000], PROBE, queue(CAPACITY));
    add_common_burst(&mut out, 2_000, |ask| {
        let mut o = pass_obs(ask.rate);
        o.lag_p99 = Some(50_001);
        Ok::<_, ()>(o)
    })
    .unwrap();
    assert_eq!((out.dropped, out.gen_invalid), (1, true));
}

/// A20, point 6: the raw counts and the echoes they are divided by are stored with every point.
#[test]
fn a_point_holds_its_echoes_and_segments() {
    let out = search(Mode::Full, &[1_000, 2_000, 3_000, 4_000], PROBE, queue(CAPACITY));
    for p in &out.points {
        assert_eq!((p.echoes, p.data_segs, p.all_segs), (Some(90_000), Some(180_000), Some(200_000)), "{}", p.name);
    }
}

#[test]
fn a_kernel_counter_is_found_by_its_name_and_not_by_its_place() {
    let text = "Ip: Forwarding OutSegs\nIp: 1 7\nTcp: MaxConn InSegs OutSegs\nTcp: -1 10 42\n";
    assert_eq!(kernel_counter(text, "Tcp", "OutSegs"), Some(42));
    assert_eq!(kernel_counter(text, "Ip", "OutSegs"), Some(7));
    assert_eq!(kernel_counter(text, "Tcp", "MaxConn"), None, "-1 is not a count");
    assert_eq!(kernel_counter(text, "Tcp", "Segs"), None);
    assert_eq!(kernel_counter("Tcp: OutSegs\n", "Tcp", "OutSegs"), None);
}

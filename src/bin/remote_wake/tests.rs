//! The checks must be able to fail: each fault is planted in one message of a run, or put into the counts by hand.
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Wake, Waker};
use std::time::Duration;

use serde_json::Map;

use crate::cpus_from;
use crate::program::{shape, All, Counts, Fault, Link, Msg, Node, Sent, Tally};
use crate::serve::Setup;

/// One run at a time: each has five threads.
static TURN: Mutex<()> = Mutex::new(());

/// The second message of a link. For a fault in a closed loop with one message: how far that comes in a run depends on the machine, and beside
/// other work the 100th of a link was never sent.
const SECOND: u64 = 1;

/// A short run, with a fault in the `nth` message from one runtime to another. What the checks say, and the counts.
fn run(rt: &str, wl: &str, fault: Option<(usize, usize, u64, Fault)>) -> (String, Counts, Vec<Tally>) {
    let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
    let all = Arc::new(All::new(shape(wl).unwrap()));
    let mut nodes = Node::all(&all);
    if let Some((from, to, nth, fault)) = fault {
        nodes[from].plant(to, nth, fault);
    }
    let setup = Setup::new(rt, &Map::new(), None).unwrap();
    let (sent, tallies) = setup.run(&all, nodes, Duration::from_millis(32), Duration::from_millis(64)).unwrap();
    let c = Counts::of(&sent, &tallies);
    (c.failures().join("; "), c, tallies)
}

#[test]
fn a_run_with_no_fault_passes() {
    for wl in ["ring4-idle", "pairs2-peak", "fanin-burst"] {
        let (why, c, tallies) = run("tokio", wl, None);
        assert_eq!(why, "", "{wl}: {c:?}");
        assert!(c.sent > c.issued && tallies.len() == 4, "{wl}: {c:?}");
    }
}

/// In each load, and at the first message, a later one, and in a paced load the last one.
#[test]
fn a_lost_message_is_found() {
    for (wl, from, to, nth) in [("ring4-idle", 1, 2, SECOND), ("pairs2-peak", 3, 2, 100), ("fanin-burst", 2, 0, 0), ("ring4-expected", 3, 0, 500), ("fanin-expected", 3, 0, 959)] {
        let (why, c, _) = run("tokio", wl, Some((from, to, nth, Fault::Lost)));
        assert_eq!((c.sent - c.taken, c.issued - c.ended, c.finished), (1, 1, false), "{wl}: {why}: {c:?}");
        assert!(why.contains("did not end") && why.contains("sent messages were taken"), "{wl}: {why}");
        // The gap shows at the next message, when there is one.
        assert_eq!(c.wrong, u64::from(!["ring4-idle", "fanin-expected"].contains(&wl)), "{wl}: {why}");
    }
}

#[test]
fn a_doubled_message_is_found() {
    for (wl, from, to, nth) in [("ring4-idle", 1, 2, SECOND), ("pairs2-peak", 3, 2, 100), ("fanin-burst", 2, 0, 0), ("fanin-expected", 3, 0, 959)] {
        let (why, c, _) = run("tokio", wl, Some((from, to, nth, Fault::Twice)));
        assert_eq!(c.wrong, 1, "{wl}: {why}: {c:?}");
        assert!(why.contains("lost, doubled or out of order"), "{wl}: {why}");
    }
}

/// Otherwise the sender takes the links for full and stops early.
#[test]
fn a_message_that_ends_twice_does_not_stop_the_sender() {
    for (issued, ended, on_the_way) in [(130, 2, 128), (5, 5, 0), (5, 6, 0)] {
        let s = Sent { issued, ended, finished: false, late: async_runtime_latency::workloads::hist() };
        assert_eq!(s.on_the_way(), on_the_way, "{issued} sent, {ended} ended");
    }
}

/// The task sleeps on with a message in its link. In a closed loop nothing else comes, and at a steady rate nothing after the last one.
#[test]
fn a_wake_that_is_not_sent_is_found() {
    let mut runtimes = vec!["tokio", "smol"];
    if cfg!(feature = "rt2") {
        runtimes.push("rt2");
    }
    for rt in runtimes {
        for (wl, from, to, nth) in [("ring4-idle", 1, 2, SECOND), ("pair1-busy-idle", 0, 1, SECOND), ("pair1-expected", 0, 1, 959)] {
            let (why, c, _) = run(rt, wl, Some((from, to, nth, Fault::NoWake)));
            assert!(why.contains("did not end") && why.contains("took over 1 s"), "{rt} {wl}: {why}: {c:?}");
            assert_eq!((c.over_1s, c.wrong), (1, 0), "{rt} {wl}: {why}: {c:?}");
        }
    }
    // The control polls all the time and needs no wake: what is found above is the wake, not the message.
    let (why, c, _) = run("floor", "ring4-idle", Some((1, 2, SECOND, Fault::NoWake)));
    assert_eq!(why, "", "{c:?}");
    assert!(c.sent >= 7, "the message without a wake is the seventh, and the run ended before it: {c:?}");
}

/// The program turns this into a record with the reason. Only what begins with NOT RUN leaves none.
#[test]
fn a_panic_in_a_runtime_is_a_failed_run() {
    let mut runtimes = vec!["floor", "tokio", "smol", "glommio", "monoio", "compio"];
    if cfg!(feature = "rt2") {
        runtimes.push("rt2");
    }
    for rt in runtimes {
        let _turn = TURN.lock().unwrap_or_else(|failed| failed.into_inner());
        let all = Arc::new(All::new(shape("pair1-idle").unwrap()));
        let mut nodes = Node::all(&all);
        nodes[0].plant(1, SECOND, Fault::Panic);
        let setup = Setup::new(rt, &Map::new(), None).unwrap();
        let ran = setup.run(&all, nodes, Duration::from_millis(32), Duration::from_millis(64));
        let why = ran.err().unwrap_or_else(|| panic!("{rt}: a good run"));
        eprintln!("PANIC {rt}: {why}");
        if ["glommio", "monoio", "compio"].contains(&rt) && why.starts_with("NOT RUN: kernel refused io_uring") {
            continue;
        }
        assert!(why.contains("panicked"), "{rt}: {why}");
    }
}

#[test]
fn the_cpus_of_a_run() {
    let ok = |v: &str, nodes, want: &[usize]| assert_eq!(cpus_from(v, nodes).as_deref(), Ok(want), "{v} for {nodes}");
    ok("1,2,3,4,5", 4, &[1, 2, 3, 4, 5]);
    ok("1,2,3,4,5", 2, &[1, 2, 5]);
    ok("7,0,3", 2, &[7, 0, 3]);
    for (v, nodes, says) in [
        ("1,2,3", 4, "5 CPUs are needed here, not 3"),
        ("1,2,3,4", 2, "3 or 5 CPUs are needed here, not 4"),
        ("1,2,3,4,5,6", 2, "3 or 5 CPUs are needed here, not 6"),
        // Two that `pair1` does not use.
        ("1,2,3,3,5", 2, "CPU 3 is there twice"),
        ("1,2,-3", 2, "not a list of CPUs"),
        ("", 2, "not a list of CPUs"),
    ] {
        let why = cpus_from(v, nodes).expect_err(v);
        assert!(why.starts_with("ARL_WAKE_CPUS: ") && why.contains(says), "{v} for {nodes}: {why}");
    }
}

/// The program tells padding from no padding, so what its own threads write must not share a line either.
#[test]
fn what_a_runtime_counts_of_its_links_is_alone_on_its_lines() {
    for wl in ["ring4-idle", "fanin-peak"] {
        let nodes = Node::all(&Arc::new(All::new(shape(wl).unwrap())));
        let at: Vec<(usize, usize)> = nodes.iter().flat_map(Node::ins_at).collect();
        // From outside, and between the runtimes: in `fanin` 0 has three and the others two.
        assert_eq!(at.len(), if wl == "ring4-idle" { 5 } else { 9 }, "{wl}");
        for (address, size) in at {
            assert_eq!((address % 128, size), (0, 128), "{wl}");
        }
    }
}

/// Each count alone, one off.
#[test]
fn every_count_can_fail_the_run() {
    let good = Counts { issued: 10, ended: 10, sent: 50, taken: 50, finished: true, hop_max_ns: 1_000_000_000, ..Counts::default() };
    assert_eq!(good.failures(), Vec::<String>::new());
    type Change = fn(&mut Counts);
    let one_off: [(&str, Change); 7] = [
        ("did not end", |c| c.finished = false),
        ("9 of 10 messages came to their end", |c| c.ended = 9),
        ("11 of 10 messages came to their end", |c| c.ended = 11),
        ("49 of 50 sent messages were taken", |c| c.taken = 49),
        ("51 of 50 sent messages were taken", |c| c.taken = 51),
        ("lost, doubled or out of order", |c| c.wrong = 1),
        ("took over 1 s", |c| c.over_1s = 1),
    ];
    for (says, change) in one_off {
        let mut c = good.clone();
        change(&mut c);
        let f = c.failures();
        assert!(f.len() == 1 && f[0].contains(says), "{says}: {f:?}");
    }
}

#[test]
fn names_of_workloads() {
    for layout in ["ring4", "pairs2", "pair1", "pair1-busy", "fanin"] {
        for load in ["idle", "expected", "burst", "peak"] {
            let s = shape(&format!("{layout}-{load}")).unwrap_or_else(|| panic!("{layout}-{load}"));
            assert_eq!(s.nodes(), if layout == "pair1" { 2 } else { 4 }, "{layout}");
        }
    }
    for wl in ["ring4", "ring4-", "ring-idle", "pair1-busy", "pair1-Idle", "-idle", "pair1-idle-idle", "fanin-idle "] {
        assert!(shape(wl).is_none(), "{wl}");
    }
}

/// The way of one message, from where it comes in until it has no next runtime or the list is full.
#[test]
fn the_way_of_a_message() {
    const OUTSIDE: usize = 4;
    for (wl, entry, way) in [
        ("ring4-idle", 0, vec![0, 1, 2, 3, 0, 1, 2, 3]),
        ("ring4-expected", 0, vec![0, 1, 2, 3, 0]),
        ("pairs2-peak", 2, vec![2, 3, 2, 3, 2, 3, 2, 3]),
        ("pairs2-burst", 2, vec![2, 3, 2]),
        ("pair1-idle", 0, vec![0, 1, 0, 1, 0, 1, 0, 1]),
        ("pair1-busy-expected", 0, vec![0, 1, 0]),
        ("fanin-idle", 1, vec![1, 0, 2, 0, 3, 0, 1, 0]),
        ("fanin-peak", 3, vec![3, 0, 3, 0, 3, 0, 3, 0]),
        ("fanin-burst", 3, vec![3, 0]),
    ] {
        let s = shape(wl).unwrap();
        let (mut from, mut at, mut went) = (OUTSIDE, entry, vec![entry]);
        while let Some(to) = s.next(at, from).filter(|_| went.len() < 8) {
            (from, at) = (at, to);
            went.push(to);
        }
        assert_eq!(went, way, "{wl}");
    }
    let s = shape("fanin-peak").unwrap();
    assert!(s.counts(1, 0) && !s.counts(0, 1) && !s.counts(OUTSIDE, 0));
    let s = shape("ring4-peak").unwrap();
    assert!(s.counts(1, 2) && s.counts(3, 0) && !s.counts(OUTSIDE, 0));
}

#[test]
fn a_link_gives_each_message_once_and_none_from_the_future() {
    let link = Link::new();
    // More than twice round the slots.
    for at in 0..600 {
        let m = Msg { nth: at, sent: 1000 + at };
        assert_eq!(link.take(at, u64::MAX), None, "{at}: not there yet");
        link.put(at, m);
        assert_eq!(link.take(at, m.sent - 1), None, "{at}: sent after the poll began");
        assert_eq!(link.take(at, m.sent), Some(m), "{at}");
        assert_eq!(link.take(at + 1, u64::MAX), None, "{at}: only one");
    }
}

/// A runtime that hands its task another waker would be woken through an old one, so its polls are counted and the run is refused.
#[test]
fn another_waker_is_counted() {
    struct Mine;
    impl Wake for Mine {
        fn wake(self: Arc<Self>) {}
    }
    let all = Arc::new(All::new(shape("pair1-idle").unwrap()));
    let mut node = Node::all(&all).remove(0);
    let (first, second) = (Waker::from(Arc::new(Mine)), Waker::from(Arc::new(Mine)));
    for w in [&first, &first.clone(), &second, &first, &second] {
        assert!(Pin::new(&mut node).poll(&mut Context::from_waker(w)).is_pending());
    }
    assert_eq!(all.ready(), 1);
    all.stop();
    assert!(Pin::new(&mut node).poll(&mut Context::from_waker(&first)).is_ready());
    let t = &all.tallies()[0];
    assert_eq!((t.polls, t.empty_polls, t.other_waker), (6, 6, 2));
}

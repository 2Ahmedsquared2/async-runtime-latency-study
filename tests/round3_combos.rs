//! Round 3 merges the settings of one runtime that won. Every pair of settings of rounds 1 and 2 that change different
//! keys is merged here and given to the real binary with a warm-up and a measured time of 0 s: the binary must take it, or
//! configs/round3/incompatible must list it. This asks the code only. Whether a kernel takes the ring (exit 3) is the question
//! of scripts/round3_combo_check.sh. The allocator is another build, not a key, so it is not part of this test.
use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most one run of the binary may take. scripts/round3_combo_check.sh uses the same 30 s. A run with a warm-up and a measured
/// time of 0 s takes milliseconds, so a child that is still there after this is hung (round 2 host check, 2026-12-18: one
/// `glommio-knob spawn` process stood still for 80 minutes, because nothing here ended it).
const LIMIT: Duration = Duration::from_secs(30);

/// What a trial sets: ("knob", key) for a key of ARL_KNOBS, ("env", name) for any other variable.
type Flat = BTreeMap<(&'static str, String), String>;
struct Setting { names: Vec<String>, rt: String, change: Flat }

fn file(p: &str) -> String { std::fs::read_to_string(format!("{}/configs/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap() }
fn flat(envs: &str) -> Flat {
    let mut f = Flat::new();
    for kv in envs.split(';').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap();
        if k != "ARL_KNOBS" { f.insert(("env", k.into()), v.into()); continue; }
        let m: serde_json::Map<String, serde_json::Value> = serde_json::from_str(v).unwrap();
        for (k, v) in m { f.insert(("knob", k), v.to_string()); }
    }
    f
}
/// The base of each runtime, and every different change against it (the same change under two names is one setting).
fn settings() -> (BTreeMap<String, Flat>, Vec<Setting>) {
    let text = file("round1/screening.trials") + "\n" + &file("round2/trials");
    let rows: Vec<Vec<&str>> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('|').collect()).collect();
    let bases: BTreeMap<String, Flat> = rows.iter().filter(|r| r[0].ends_with("-base")).map(|r| (r[2].to_string(), flat(r[3]))).collect();
    let mut out: Vec<Setting> = vec![];
    for r in &rows {
        let base = &bases[r[2]];
        let change: Flat = flat(r[3]).into_iter().filter(|(k, v)| base.get(k) != Some(v)).collect();
        if change.is_empty() { continue; } // the base itself, or only another binary
        match out.iter_mut().find(|s| s.rt == r[2] && s.change == change) {
            Some(s) => s.names.push(r[0].into()),
            None => out.push(Setting { names: vec![r[0].into()], rt: r[2].into(), change }),
        }
    }
    (bases, out)
}
fn table() -> Vec<(String, BTreeSet<String>, String)> {
    file("round3/incompatible").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let f: Vec<&str> = l.splitn(4, '|').collect();
        (f[0].to_string(), [f[1].to_string(), f[2].to_string()].into(), f[3].to_string())
    }).collect()
}
/// How many pairs there are to ask, counted another way than the loop below does: the number of settings comes from the text of the
/// trials files (each env column that is not the base's, once), so a reader that loses trials gives another number. Every setting
/// changes one key, so the pairs to leave out are those inside one key.
/// configs/round3/skip: runtime|setting|reason. The settings that scripts/round3_combo_check.sh and this test leave out of every pair.
fn skip_list(text: &str) -> Vec<(String, String, String)> {
    text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let f: Vec<&str> = l.splitn(3, '|').collect();
        assert!(f.len() == 3 && !f[2].trim().is_empty(), "a skip row is runtime|setting|reason, with a reason: {l:?}");
        (f[0].to_string(), f[1].to_string(), f[2].to_string())
    }).collect()
}
fn is_skipped(list: &[(String, String, String)], s: &Setting) -> bool {
    list.iter().any(|(rt, name, _)| *rt == s.rt && s.names.contains(name))
}
struct Ran { code: Option<i32>, stderr: String, hung: bool }
/// Runs the child and kills it when it is still there after `limit`. Standard error goes to a file, so that the child cannot
/// fill a pipe that nobody reads while this loop waits.
fn run_limited(c: &mut Command, limit: Duration) -> Ran {
    let err = std::env::temp_dir().join(format!("r3-combo-err-{}-{:?}", std::process::id(), std::thread::current().id()));
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(std::fs::File::create(&err).unwrap()).spawn().unwrap();
    let start = Instant::now();
    let (code, hung) = loop {
        if let Some(st) = child.try_wait().unwrap() { break (st.code(), false); }
        if start.elapsed() >= limit { let _ = child.kill(); let _ = child.wait(); break (None, true); }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stderr = std::fs::read_to_string(&err).unwrap_or_default();
    let _ = std::fs::remove_file(&err);
    Ran { code, stderr, hung }
}
fn pairs(all: &[Setting]) -> usize {
    let two = |n: usize| n * n.saturating_sub(1) / 2;
    let text = file("round1/screening.trials") + "\n" + &file("round2/trials");
    let mut envs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for l in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (head, env) = l.rsplit_once('|').unwrap();
        envs.entry(head.rsplit_once('|').unwrap().1).or_default().insert(env);
    }
    let mut keys: BTreeMap<(&str, &(&str, String)), usize> = BTreeMap::new();
    for s in all {
        assert_eq!(s.change.len(), 1, "{:?} changes more than one key: count its pairs in another way", s.names);
        *keys.entry((&s.rt, s.change.keys().next().unwrap())).or_default() += 1;
    }
    envs.values().map(|e| two(e.len() - 1)).sum::<usize>() - keys.values().map(|&n| two(n)).sum::<usize>()
}
/// The exit code and the error text of the binary with both changes on top of the base, and whether it had to be killed.
fn parse(n: usize, base: &Flat, a: &Setting, b: &Setting) -> Ran {
    let mut all = base.clone();
    all.extend(a.change.clone()); all.extend(b.change.clone());
    let knobs: serde_json::Map<String, serde_json::Value> = all.iter().filter(|(k, _)| k.0 == "knob")
        .map(|(k, v)| (k.1.clone(), serde_json::from_str(v).unwrap())).collect();
    let out = std::env::temp_dir().join(format!("r3-combo-{n}-{}.json", std::process::id()));
    let wl = if a.rt == "uring-fixed" { "echo64" } else { "spawn" };
    let mut c = Command::new(env!("CARGO_BIN_EXE_async-runtime-latency"));
    c.args([a.rt.as_str(), wl, "0", "0", out.to_str().unwrap()]);
    if a.rt != "smol" { c.env("ARL_KNOBS", serde_json::to_string(&knobs).unwrap()); }
    for (k, v) in all.iter().filter(|(k, _)| k.0 == "env") { c.env(&k.1, v); }
    let r = run_limited(&mut c, LIMIT);
    let _ = std::fs::remove_file(&out);
    r
}

#[test]
fn every_pair_is_accepted_by_the_parser_or_is_in_the_table() {
    let (bases, all) = settings();
    let table = table();
    let skip = skip_list(&file("round3/skip"));
    let (mut asked, mut skipped, mut bad) = (0, 0, vec![]);
    let mut seen = BTreeSet::new();
    for (i, a) in all.iter().enumerate() {
        for b in all[i + 1..].iter().filter(|b| b.rt == a.rt && !b.change.keys().any(|k| a.change.contains_key(k))) {
            // A skipped setting is not asked; a row of the table about it still has to match a pair, so mark that row as seen.
            let row = table.iter().position(|(rt, p, _)| *rt == a.rt && a.names.iter().any(|x| b.names.iter().any(|y| *p == [x.clone(), y.clone()].into())));
            if is_skipped(&skip, a) || is_skipped(&skip, b) { skipped += 1; seen.extend(row); continue; }
            let Ran { code, stderr: err, hung } = parse(asked, &bases[&a.rt], a, b);
            asked += 1;
            if hung { bad.push(format!("hung, killed after {} s: {} + {}", LIMIT.as_secs(), a.names[0], b.names[0])); continue; }
            let refused = !matches!(code, Some(0) | Some(3));
            let pair = format!("{} + {}: exit {code:?} {}", a.names[0], b.names[0], err.trim());
            match row {
                None if refused => bad.push(format!("refused and not in the table: {pair}")),
                // A row says who refuses the pair, so the table cannot name the code for what the code takes.
                Some(r) => {
                    seen.insert(r);
                    if table[r].2.starts_with("the code refuses it") != refused { bad.push(format!("the reason is wrong: {pair}")); }
                }
                None => {}
            }
        }
    }
    for (r, t) in table.iter().enumerate() { if !seen.contains(&r) { bad.push(format!("a row that matches no pair: {t:?}")); } }
    println!("{asked} pairs asked, {skipped} skipped, {} in the table", table.len());
    assert_eq!(asked + skipped, pairs(&all), "pairs asked and skipped, and pairs the trials files have");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_listed_setting_is_skipped_and_an_unlisted_one_is_not() {
    let list = skip_list("# a comment\n\nglommio-knob|glommio-preempt10us|round 1: hangs\n");
    let s = |rt: &str, names: &[&str]| Setting { names: names.iter().map(|n| n.to_string()).collect(), rt: rt.into(), change: Flat::new() };
    assert!(is_skipped(&list, &s("glommio-knob", &["glommio-preempt10us"])));
    assert!(is_skipped(&list, &s("glommio-knob", &["glommio-preempt10us-b", "glommio-preempt10us"])), "one of its names is listed");
    assert!(!is_skipped(&list, &s("glommio-knob", &["glommio-ring32"])));
    assert!(!is_skipped(&list, &s("compio-knob", &["glommio-preempt10us"])), "another runtime's setting of the same name");
}

#[test]
fn the_skip_list_holds_only_preempt10us_with_a_reason_and_names_a_setting_that_exists() {
    let list = skip_list(&file("round3/skip"));
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!((list[0].0.as_str(), list[0].1.as_str()), ("glommio-knob", "glommio-preempt10us"));
    assert!(list[0].2.contains("62 of 80"), "the reason must give the round 1 count: {}", list[0].2);
    let (_, all) = settings();
    assert!(all.iter().any(|s| is_skipped(&list, s)), "a listed setting that matches no setting of the trials files");
}

#[test]
fn a_child_that_does_not_end_is_killed_and_reported_as_hung() {
    let t = std::time::Instant::now();
    let mut c = Command::new("sleep");
    c.arg("30");
    let r = run_limited(&mut c, Duration::from_millis(300));
    assert!(r.hung, "a sleep of 30 s under a limit of 0.3 s");
    assert!(t.elapsed().as_secs() < 5, "took {:?}", t.elapsed());
    let mut c = Command::new("sh");
    c.args(["-c", "echo said >&2; exit 3"]);
    let r = run_limited(&mut c, Duration::from_secs(10));
    assert!(!r.hung);
    assert_eq!(r.code, Some(3));
    assert_eq!(r.stderr.trim(), "said");
}

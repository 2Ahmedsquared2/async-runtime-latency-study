"""scripts/order_burst_table.py on made-up runs. By hand: a flood p99 of 300 us over 100 us with one feed is 3.00x."""
import json, os, subprocess, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TRIALS = os.path.join(ROOT, "configs/order-burst/trials")
FLOODS = ("order-burst-8", "order-burst-32", "order-burst-64")
HEAD = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"


FEW = ("compio-one", "rt2-base", "rt2-aa", "rt2-park", "plain", "plain-held")


def trial_lines():
    with open(TRIALS) as f:
        return [l for l in f if l.strip() and not l.startswith("#")]


def report(tmp_path, p99={}, extra={}, hosts=("host-0", "host-1"), reps=8, drop=(), only=FEW):
    """p99: {(trial, workload): us} over 100 us everywhere. extra: {(trial, workload): fields of the raw record}.
    only: the trials, of those in the real file; a few by default, because each one costs a bootstrap per workload and host."""
    lines = [l for l in trial_lines() if only is None or l.split("|")[0] in only]
    names = [l.split("|")[0] for l in lines]
    assert only is None or set(names) == set(only)
    trials = tmp_path / "trials"
    trials.write_text("".join(lines))
    indexes = []
    for h in hosts:
        d = tmp_path / h
        d.mkdir()
        rows = [HEAD]
        for t in names:
            for wl in ("order-calm", "order-alone", *FLOODS):
                if (h, t) in drop:
                    continue
                for r in range(1, reps + 1):
                    us = p99.get((h, t, wl), p99.get((t, wl), 900 if t == "plain-held" and wl in FLOODS else 100)) * (1 + r / 1000)
                    more = extra.get((t, wl), {})
                    raw = {"cpu_ms": 5000, "order_from_sent_p99_ns": int(us * 990), "order_send_lag_p99_ns": 2000, "order_feed_kept_up_pct": 100.0,
                           "order_feed_read_per_s": 400000, "order_feed_delay_p99_ns": 500000, **(more(r) if callable(more) else more)}
                    f = d / f"{t}-{wl}-{r}.json"
                    f.write_text(json.dumps(raw))
                    rows.append(f'v,aws,{t},x,{wl},{r},"",{int(us * 500)},{int(us * 1000)},{int(us * 1100)},900,m,c,{f},10,b,0,{r},1')
        (d / "index.csv").write_text("\n".join(rows) + "\n")
        indexes.append(str(d / "index.csv"))
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), *indexes, "--trials", str(trials)], capture_output=True, text=True)


def decision(r):
    assert r.returncode == 0, r.stderr
    return next(l for l in r.stdout.splitlines() if l.startswith("DECISION"))


def test_no_delay_against_the_control_stops_the_work(tmp_path):
    r = report(tmp_path, only=None)
    assert decision(r) == "DECISION: STOP: rt2-base shows no delay at p99 against order-alone on any host at any number of feeds"
    assert "EXPLORATORY" in r.stdout and "NOT RUN" not in r.stdout
    assert all(r.stdout.count(f"\n| {l.split('|')[0]} | order-burst-") == 6 for l in trial_lines())


def test_a_delay_on_every_host_goes_on(tmp_path):
    r = report(tmp_path, {("rt2-base", "order-burst-64"): 300})
    assert decision(r).startswith("DECISION: GO ON: order-burst-64")
    assert "| rt2-base | order-burst-64 | 3.00 |" in r.stdout


def test_a_delay_on_one_host_only_decides_nothing(tmp_path):
    assert decision(report(tmp_path, {("host-0", "rt2-base", "order-burst-64"): 300})).startswith("DECISION: OPEN")


def test_a_run_in_which_the_planted_fault_does_not_show_says_nothing(tmp_path):
    assert decision(report(tmp_path, {("plain-held", "order-burst-32"): 100})).startswith("DECISION: NONE: plain-held")


def test_a_run_in_which_plain_is_slow_says_nothing(tmp_path):
    assert decision(report(tmp_path, {("plain", "order-burst-8"): 400})).startswith("DECISION: NONE: plain")


def test_a_runtime_that_did_not_keep_up_with_the_feeds_has_no_result(tmp_path):
    r = report(tmp_path, {("compio-one", "order-burst-64"): 10}, {("compio-one", "order-burst-64"): {"order_feed_kept_up_pct": 90.0}})
    assert decision(r).startswith("DECISION: STOP")
    line = next(l for l in r.stdout.split("## host-0, order-burst-64")[1].splitlines() if l.startswith("| compio-one"))
    assert "FEEDS BEHIND" in line and "90.0" in line
    assert "| compio-one | order-burst-64 | no result: FEEDS BEHIND |" in r.stdout


def test_an_exchange_that_sent_late_gives_no_result(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): {"order_send_lag_p99_ns": 60000}})
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-8 | no result: SENT LATE |" in r.stdout


def test_a_control_without_a_result_leaves_no_ratio(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-alone"): {"order_send_lag_p99_ns": 60000}})
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-64 | no result: SENT LATE |" in r.stdout


def row(r, trial, wl):
    return next(l for l in r.stdout.split(f"## host-0, {wl}\n")[1].splitlines() if l.startswith(f"| {trial} |")).split(" | ")


def test_the_headline_counts_from_the_due_time_and_the_ratio_from_the_hand_over(tmp_path):
    # Due time: 400 us over 100 us. From the hand-over: 110 over 99 us, which is no delay of the runtime.
    r = report(tmp_path, {("rt2-base", "order-burst-32"): 400},{("rt2-base", "order-burst-32"): {"order_from_sent_p99_ns": 110000}})
    assert decision(r).startswith("DECISION: STOP")
    assert row(r, "rt2-base", "order-burst-32")[4:6] == ["401.8", "110.0"]
    assert "| rt2-base | order-burst-32 | 1.11 |" in r.stdout


def test_a_late_run_is_left_out_and_counted_and_more_than_a_tenth_leave_no_result(tmp_path):
    def late_until(n):
        return lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 590000} if r <= n else {}
    (tmp_path / "two").mkdir()
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): late_until(2)}, reps=20)
    assert decision(r).startswith("DECISION: STOP") and row(r, "rt2-base", "order-burst-8")[1:3] == ["20", "2"]
    assert row(r, "rt2-base", "order-burst-8")[5] == "100.1"
    r = report(tmp_path / "two", extra={("rt2-base", "order-burst-8"): late_until(3)}, reps=20)
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-8 | no result: SENT LATE |" in r.stdout


def test_the_limit_for_late_sending_is_10_us_and_a_tenth_of_the_delay_from_the_hand_over(tmp_path):
    lag = lambda late, delay: {"order_send_lag_p99_ns": late, "order_from_sent_p99_ns": delay}
    r = report(tmp_path, {("rt2-aa", "order-calm"): 900}, extra={
        ("rt2-base", "order-calm"): lag(10000, 20000), ("rt2-park", "order-calm"): lag(10001, 20000),
        ("plain", "order-calm"): lag(40000, 400000), ("plain-held", "order-calm"): lag(40001, 400000), ("rt2-aa", "order-calm"): lag(40001, 400000)})
    assert [row(r, t, "order-calm")[2] for t in ("rt2-base", "rt2-park", "plain", "plain-held", "rt2-aa")] == ["0", "8", "0", "8", "8"]


def test_an_interval_across_the_limit_is_open(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): lambda r: {"order_from_sent_p99_ns": 100000 if r % 2 else 200000}})
    assert decision(r).startswith("DECISION: OPEN: rt2-base order-burst-8: open, open")


def test_a_run_that_is_there_twice_is_an_error(tmp_path):
    report(tmp_path, hosts=("host-0",))
    i = str(tmp_path / "host-0/index.csv")
    r = subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), i, i, "--trials", TRIALS], capture_output=True, text=True)
    assert r.returncode != 0 and "is there twice" in r.stderr


def test_missing_or_few_runs_decide_nothing(tmp_path):
    assert decision(report(tmp_path, drop={("host-1", "rt2-base")})).startswith("DECISION: OPEN")
    (tmp_path / "few").mkdir()
    assert decision(report(tmp_path / "few", reps=4)).startswith("DECISION: NONE")

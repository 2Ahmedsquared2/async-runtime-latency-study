"""scripts/order_burst_table.py on made-up runs. By hand: a flood p99 of 300 us over 100 us with one feed is 3.00x."""
import json, os, shutil, subprocess, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TRIALS = os.path.join(ROOT, "configs/order-burst/trials")
FLOODS = ("order-burst-8", "order-burst-32", "order-burst-64")
HEAD = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"


FEW = ("compio-one", "rt2-base", "rt2-aa", "rt2-park", "plain", "plain-held")


def trial_lines():
    with open(TRIALS) as f:
        return [l for l in f if l.strip() and not l.startswith("#")]


def feeds(wl):
    return int(wl.rsplit("-", 1)[1]) if wl in FLOODS else 8


def report(tmp_path, p99={}, extra={}, hosts=("host-0", "host-1"), reps=20, drop=(), only=FEW, cwd=None):
    """p99: {(trial, workload): us} over 100 us everywhere. extra: {(trial, workload): fields of the raw record}.
    only: the trials, of those in the real file; a few by default, because each one costs a bootstrap per workload and host.
    The files are where a host's archive has them: beside the index, which names them from the folder that the sweep ran in."""
    lines = [l for l in trial_lines() if only is None or l.split("|")[0] in only]
    names = [l.split("|")[0] for l in lines]
    assert only is None or set(names) == set(only)
    trials = tmp_path / "trials"
    trials.write_text("".join(lines))
    indexes = []
    for h in hosts:
        d = tmp_path / h / "results/order-burst"
        d.mkdir(parents=True)
        rows = [HEAD]
        for t in names:
            for wl in ("order-calm", "order-alone", *FLOODS):
                (d / "aws" / t / wl).mkdir(parents=True)
                for r in range(1, reps + 1):
                    if (h, t) in drop or (h, t, wl, r) in drop:
                        continue
                    us = p99.get((h, t, wl), p99.get((t, wl), 900 if t == "plain-held" and wl in FLOODS else 100)) * (1 + r / 1000)
                    more = extra.get((h, t, wl), extra.get((t, wl), {}))
                    raw = {"runtime": "x", "workload": wl, "p99": int(us * 1000), "cpu_ms": 5000, "order_from_sent_p99_ns": int(us * 990),
                           "order_send_lag_p99_ns": 2000, "order_feed_kept_up_pct": 100.0, "order_feed_read_per_s": 400000,
                           "order_feed_delay_p99_ns": 500000, "order_feeds": feeds(wl), "order_waiting_feeds_p50": feeds(wl) // 2 if wl in FLOODS else 0,
                           **(more(r) if callable(more) else more)}
                    f = f"aws/{t}/{wl}/rep{r}.json"
                    (d / f).write_text(json.dumps(raw))
                    rows.append(f'v,aws,{t},x,{wl},{r},"",{int(us * 500)},{int(us * 1000)},{int(us * 1100)},900,m,c,results/order-burst/{f},10,b,0,{r},1')
        (d / "index.csv").write_text("\n".join(rows) + "\n")
        indexes.append(str(d / "index.csv"))
    return table(indexes, trials, cwd)


def table(indexes, trials=TRIALS, cwd=None):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), *indexes, "--trials", str(trials)], capture_output=True, text=True, cwd=cwd)


def decision(r):
    got = next((l for l in r.stdout.splitlines() if l.startswith("DECISION")), r.stderr)
    assert r.returncode == (1 if got.startswith("DECISION: NO RESULT") else 0), r.stderr
    return got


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


# ---- a queue: without other feeds that wait, nothing can hold an order back ----

def test_no_verdict_without_other_feeds_waiting_when_the_marked_message_came(tmp_path):
    # rt2-base is flat, as in STOP, and had no queue in one flood on one host
    r = report(tmp_path, extra={("host-1", "rt2-base", "order-burst-32"): {"order_waiting_feeds_p50": 0}})
    assert decision(r).startswith("DECISION: NONE: rt2-base had no queue on host-1, order-burst-32")
    assert "NO QUEUE" in next(l for l in r.stdout.split("## host-1: each flood")[1].splitlines() if l.startswith("| rt2-base | order-burst-32 |"))
    (tmp_path / "on").mkdir()
    r = report(tmp_path / "on", {("rt2-base", "order-burst-64"): 300}, {("rt2-base", "order-burst-64"): {"order_waiting_feeds_p50": 0}})
    assert decision(r).startswith("DECISION: NONE: rt2-base had no queue"), "nor may it go on"


def test_a_control_without_a_queue_says_nothing(tmp_path):
    for t in ("plain", "plain-held"):
        (tmp_path / t).mkdir()
        assert decision(report(tmp_path / t, extra={(t, "order-burst-8"): {"order_waiting_feeds_p50": 0}})).startswith(f"DECISION: NONE: {t} had no queue")


def test_a_queue_is_a_quarter_of_the_other_feeds_in_half_of_the_orders_of_every_run(tmp_path):
    # 63 other feeds: 16 are a quarter, 15 are not
    waits = lambda n: {("rt2-base", "order-burst-64"): lambda r: {"order_waiting_feeds_p50": n if r == 7 else 40}}
    for n, want in ((16, "STOP"), (15, "NONE: rt2-base had no queue")):
        (tmp_path / str(n)).mkdir()
        assert decision(report(tmp_path / str(n), extra=waits(n))).startswith(f"DECISION: {want}")


# ---- not enough to decide ----

def test_one_host_does_not_decide(tmp_path):
    assert decision(report(tmp_path, hosts=("host-0",))).startswith("DECISION: NO RESULT: 1 of 2 hosts")


def test_an_empty_index_is_no_result(tmp_path):
    for text in (HEAD + "\n", ""):
        i = tmp_path / "index.csv"
        i.write_text(text)
        assert decision(table([str(i)])).startswith("DECISION: NO RESULT: 0 of 2 hosts")


def test_five_runs_of_twenty_do_not_decide(tmp_path):
    r = report(tmp_path, reps=5)
    assert decision(r).startswith("DECISION: NO RESULT: ") and "5 of 20 RUNS" in decision(r)


def test_two_missing_runs_are_allowed_and_three_are_not(tmp_path):
    gone = lambda n: {("host-1", "rt2-base", "order-burst-64", r) for r in range(1, n + 1)}
    for n, want in ((2, "STOP"), (3, "NO RESULT: rt2-base on host-1, order-burst-64: 17 of 20 RUNS")):
        (tmp_path / str(n)).mkdir()
        assert decision(report(tmp_path / str(n), drop=gone(n))).startswith(f"DECISION: {want}")


def test_a_missing_control_or_trial_is_no_result(tmp_path):
    for t in ("rt2-base", "plain", "plain-held"):
        (tmp_path / t).mkdir()
        assert decision(report(tmp_path / t, drop={("host-1", t)})).startswith(f"DECISION: NO RESULT: {t} on host-1, order-alone: 0 of 20 RUNS")


def test_a_run_above_the_twentieth_is_an_error(tmp_path):
    r = report(tmp_path, reps=21, only=("plain",))
    assert r.returncode != 0 and "21" in r.stderr and "DECISION" not in r.stdout


def test_a_runtime_that_did_not_keep_up_with_the_feeds_has_no_result(tmp_path):
    r = report(tmp_path, {("compio-one", "order-burst-64"): 10}, {("compio-one", "order-burst-64"): {"order_feed_kept_up_pct": 90.0}})
    assert decision(r).startswith("DECISION: STOP")
    line = next(l for l in r.stdout.split("## host-0, order-burst-64")[1].splitlines() if l.startswith("| compio-one"))
    assert "FEEDS BEHIND" in line and "90.0" in line
    assert "| compio-one | order-burst-64 | no result: FEEDS BEHIND |" in r.stdout


def test_an_exchange_that_sent_late_gives_no_result(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): {"order_send_lag_p99_ns": 60000}})
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-8 | no result: SENT LATE |" in r.stdout


def test_both_reasons_are_given(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): {"order_send_lag_p99_ns": 60000, "order_feed_kept_up_pct": 50.0}})
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-8 | no result: SENT LATE, FEEDS BEHIND |" in r.stdout


def test_a_control_without_a_result_leaves_no_ratio(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-alone"): {"order_send_lag_p99_ns": 60000}})
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-64 | no result: SENT LATE |" in r.stdout


def row(r, trial, wl):
    return next(l for l in r.stdout.split(f"## host-0, {wl}\n")[1].splitlines() if l.startswith(f"| {trial} |")).split(" | ")


def test_the_headline_counts_from_the_due_time_and_the_ratio_from_the_hand_over(tmp_path):
    # Due time: 400 us over 100 us. From the hand-over: 110 over 99 us, which is no delay of the runtime.
    r = report(tmp_path, {("rt2-base", "order-burst-32"): 400},{("rt2-base", "order-burst-32"): {"order_from_sent_p99_ns": 110000}})
    assert decision(r).startswith("DECISION: STOP")
    assert row(r, "rt2-base", "order-burst-32")[4:6] == ["404.2", "110.0"]
    assert "| rt2-base | order-burst-32 | 1.10 |" in r.stdout


def test_a_late_run_is_left_out_and_counted_and_more_than_a_tenth_leave_no_result(tmp_path):
    def late_until(n):
        return lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 590000} if r <= n else {}
    (tmp_path / "two").mkdir()
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): late_until(2)}, reps=20)
    assert decision(r).startswith("DECISION: STOP") and row(r, "rt2-base", "order-burst-8")[1:3] == ["20", "2"]
    assert row(r, "rt2-base", "order-burst-8")[5] == "100.1"
    r = report(tmp_path / "two", extra={("rt2-base", "order-burst-8"): late_until(3)}, reps=20)
    assert decision(r).startswith("DECISION: OPEN") and "| rt2-base | order-burst-8 | no result: SENT LATE |" in r.stdout


def test_the_limit_for_late_sending_is_one_number_whatever_the_delay_was(tmp_path):
    # A fast run and a slow one, each at the limit and just above it: the result does not decide which run counts.
    lag = lambda late, delay: {"order_send_lag_p99_ns": late, "order_from_sent_p99_ns": delay}
    r = report(tmp_path, extra={
        ("rt2-base", "order-calm"): lag(50000, 20000), ("rt2-park", "order-calm"): lag(50001, 20000),
        ("plain", "order-calm"): lag(50000, 9000000), ("plain-held", "order-calm"): lag(50001, 9000000)})
    assert [row(r, t, "order-calm")[2] for t in ("rt2-base", "rt2-park", "plain", "plain-held")] == ["0", "20", "0", "20"]


def test_an_interval_across_the_limit_is_open(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8"): lambda r: {"order_from_sent_p99_ns": 100000 if r % 2 else 200000}})
    assert decision(r).startswith("DECISION: OPEN: rt2-base order-burst-8: open, open")


def test_a_run_that_is_there_twice_is_an_error(tmp_path):
    report(tmp_path, hosts=("host-0",))
    i = str(tmp_path / "host-0/results/order-burst/index.csv")
    r = table([i, i])
    assert r.returncode != 0 and "is there twice" in r.stderr


# ---- never the files of another host ----

def test_started_inside_one_hosts_folder_every_host_still_reads_its_own_files(tmp_path):
    slow = {("host-1", "rt2-base", "order-burst-64"): 300}
    want = report(tmp_path, slow).stdout
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials", tmp_path / "host-0")
    assert r.stdout == want and decision(r).startswith("DECISION: OPEN: ")


def test_a_run_file_that_is_not_beside_its_index_is_an_error_wherever_it_is_started(tmp_path):
    report(tmp_path)
    shutil.rmtree(tmp_path / "host-1/results/order-burst/aws/plain")
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials", tmp_path / "host-0")
    assert r.returncode != 0 and "DECISION" not in r.stdout and "host-1" in r.stderr


def test_a_run_file_that_does_not_belong_to_its_row_is_an_error(tmp_path):
    report(tmp_path, {("host-1", "rt2-base", "order-burst-64"): 300})
    f = "results/order-burst/aws/rt2-base/order-burst-64/rep3.json"
    shutil.copy(tmp_path / "host-0" / f, tmp_path / "host-1" / f)
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials")
    assert r.returncode != 0 and "is not the run" in r.stderr and "DECISION" not in r.stdout


def test_p999_is_said_to_be_undecided(tmp_path):
    assert "p99.9 is not decided" in report(tmp_path, hosts=("host-0",), only=("plain",)).stdout

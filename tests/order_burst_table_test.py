"""scripts/order_burst_table.py on made-up runs. By hand: a flood p99 of 300 us over 100 us with one feed is 3.00x."""
import json, os, shutil, subprocess, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TRIALS = os.path.join(ROOT, "configs/order-burst/trials")
FLOODS = ("order-burst-8x10", "order-burst-32x10", "order-burst-64x10", "order-burst-32x200")
CONTROLS = ("order-alone-10", "order-alone-200")
HEAD = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"


FEW = ("compio-one", "rt2-base", "rt2-aa", "rt2-park", "rt2-biased", "plain", "plain-held")


def trial_lines():
    with open(TRIALS) as f:
        return [l for l in f if l.strip() and not l.startswith("#")]


def feeds(wl):
    return int(wl.rsplit("-", 1)[1].split("x")[0]) if wl in FLOODS else 8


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
            for wl in ("order-calm", *CONTROLS, *FLOODS):
                (d / "aws" / t / wl).mkdir(parents=True)
                for r in range(1, reps + 1):
                    if (h, t) in drop or (h, t, wl) in drop or (h, t, wl, r) in drop:
                        continue
                    us = p99.get((h, t, wl), p99.get((t, wl), 900 if t == "plain-held" and wl in FLOODS else 100)) * (1 + r / 1000)
                    more = extra.get((h, t, wl), extra.get((t, wl), {}))
                    raw = {"runtime": "x", "workload": wl, "p99": int(us * 1000), "cpu_ms": 5000, "order_from_sent_p99_ns": int(us * 990),
                           "order_from_sent_p50_ns": int(us * 495), "order_send_lag_p99_ns": 2000, "order_feed_kept_up_pct": 100.0,
                           "order_feed_read_per_s": 400000, "order_feed_delay_p99_ns": 500000, "order_feeds": feeds(wl),
                           "order_waiting_feeds_p50": feeds(wl) // 2 if wl in FLOODS else 0, **(more(r) if callable(more) else more)}
                    f = f"aws/{t}/{wl}/rep{r}.json"
                    (d / f).write_text(json.dumps(raw))
                    rows.append(f'v,aws,{t},x,{wl},{r},"",{int(us * 500)},{int(us * 1000)},{int(us * 1100)},900,m,c,results/order-burst/{f},10,b,0,{r},1')
        (d / "index.csv").write_text("\n".join(rows) + "\n")
        indexes.append(str(d / "index.csv"))
    return table(indexes, trials, cwd)


def table(indexes, trials=TRIALS, cwd=None):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), *indexes, "--trials", str(trials)], capture_output=True, text=True, cwd=cwd)


def result(r):
    """The first line, which says whether the run counts. Only a run without a result has exit code 1."""
    got = r.stdout.splitlines()[0] if r.stdout else r.stderr
    assert got.startswith(("RESULT: valid", "NO RESULT: ", "NONE: ")), got
    assert r.returncode == (1 if got.startswith("NO RESULT") else 0), r.stderr
    return got


def ratio(r, trial, wl, host="host-0"):
    return next(l for l in r.stdout.split(f"## {host}: each flood")[1].splitlines() if l.startswith(f"| {trial} | {wl} |"))


def test_a_run_with_all_its_parts_is_valid_whatever_it_shows(tmp_path):
    r = report(tmp_path, only=None)
    assert result(r) == "RESULT: valid"
    assert "EXPLORATORY" in r.stdout and "NOT RUN" not in r.stdout and "no result" not in r.stdout
    assert all(r.stdout.count(f"\n| {l.split('|')[0]} | order-burst-") == 8 for l in trial_lines())


def test_a_slow_rt2_is_a_valid_result_and_the_table_decides_nothing_about_building(tmp_path):
    r = report(tmp_path, {("rt2-base", "order-burst-64x10"): 300, ("host-0", "rt2-base", "order-burst-8x10"): 300})
    assert result(r) == "RESULT: valid" and "| rt2-base | order-burst-64x10 | 3.00 |" in r.stdout
    assert not any(w in r.stdout for w in ("GO ON", "STOP", "DECISION", "OPEN"))


def test_each_flood_is_against_the_control_with_its_own_burst_size(tmp_path):
    r = report(tmp_path, {("rt2-base", "order-alone-200"): 50, ("rt2-base", "order-alone-10"): 25})
    assert [ratio(r, "rt2-base", wl).split(" | ")[2] for wl in FLOODS] == ["4.00", "4.00", "4.00", "2.00"]


def test_a_run_in_which_the_planted_fault_does_not_show_says_nothing(tmp_path):
    for wl in FLOODS:
        (tmp_path / wl).mkdir()
        assert result(report(tmp_path / wl, {("plain-held", wl): 100})).startswith("NONE: plain-held")


def test_a_run_in_which_plain_is_slow_says_nothing(tmp_path):
    assert result(report(tmp_path, {("plain", "order-burst-8x10"): 400})).startswith("NONE: plain")


# ---- what a lane could save: rt2-base minus rt2-biased ----

def test_the_page_says_how_much_later_rt2_base_is_than_rt2_biased_for_each_workload_and_host(tmp_path):
    # From the hand-over: 0.99 of 300 and of 100 us, times 1.0105 for the median of 20 runs. 300.1 - 100.0 = 200.1.
    r = report(tmp_path, {("rt2-base", "order-burst-32x10"): 300, ("host-1", "rt2-base", "order-burst-32x10"): 100, ("rt2-base", "order-calm"): 80})
    assert result(r) == "RESULT: valid"
    assert row(r, "rt2-base", "order-burst-32x10")[-2] == "200.1" and row(r, "rt2-base", "order-burst-32x10", "host-1")[-2] == "0.0"
    assert row(r, "rt2-base", "order-calm")[-2] == "-20.0", "every workload has one, and it can be below 0"
    assert row(r, "rt2-biased", "order-burst-32x10")[-2] == row(r, "plain", "order-burst-32x10")[-2] == "-"


def test_the_saving_comes_from_the_valid_runs_and_needs_both_trials(tmp_path):
    late = lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 9000000} if r <= 2 else {}
    r = report(tmp_path, {("rt2-base", "order-burst-8x10"): 300}, {("rt2-base", "order-burst-8x10"): late, ("rt2-biased", "order-calm"): {"order_send_lag_p99_ns": 60000}})
    assert result(r) == "RESULT: valid"
    assert 199 < float(row(r, "rt2-base", "order-burst-8x10")[-2]) < 202
    assert row(r, "rt2-base", "order-calm")[-2] == "no result"


# ---- a queue: without other feeds that wait, nothing can hold an order back ----

def test_no_result_counts_without_other_feeds_waiting_when_the_marked_message_came(tmp_path):
    r = report(tmp_path, extra={("host-1", "rt2-base", "order-burst-32x10"): {"order_waiting_feeds_p50": 0}})
    assert result(r).startswith("NONE: rt2-base had no queue on host-1, order-burst-32x10")
    assert "NO QUEUE" in ratio(r, "rt2-base", "order-burst-32x10", "host-1") and "NO QUEUE" not in ratio(r, "rt2-base", "order-burst-32x10")


def test_a_control_without_a_queue_says_nothing(tmp_path):
    for t in ("plain", "plain-held", "rt2-biased"):
        (tmp_path / t).mkdir()
        assert result(report(tmp_path / t, extra={(t, "order-burst-8x10"): {"order_waiting_feeds_p50": 0}})).startswith(f"NONE: {t} had no queue")


def test_a_queue_is_a_quarter_of_the_other_feeds_in_half_of_the_orders_of_every_run(tmp_path):
    # 63 other feeds: 16 are a quarter, 15 are not
    waits = lambda n: {("rt2-base", "order-burst-64x10"): lambda r: {"order_waiting_feeds_p50": n if r == 7 else 40}}
    for n, want in ((16, "RESULT: valid"), (15, "NONE: rt2-base had no queue")):
        (tmp_path / str(n)).mkdir()
        assert result(report(tmp_path / str(n), extra=waits(n))).startswith(want)


def test_a_trial_that_does_not_decide_is_marked_too_and_the_result_stays_valid(tmp_path):
    r = report(tmp_path, extra={("compio-one", "order-burst-8x10"): {"order_waiting_feeds_p50": 1}})
    assert result(r) == "RESULT: valid" and "NO QUEUE" in ratio(r, "compio-one", "order-burst-8x10")


def test_smol_biased_reads_the_queue_first_and_has_a_note_of_its_own(tmp_path):
    # It finds few feeds waiting because it has read them, and the order paid for it: over twice the p50 with one feed.
    few, only = {"order_waiting_feeds_p50": 1}, (*FEW, "smol-biased")
    r = report(tmp_path, {("smol-biased", "order-burst-32x10"): 210, ("smol-biased", "order-burst-32x200"): 199, ("compio-one", "order-burst-32x10"): 210},
               {("smol-biased", w): few for w in FLOODS} | {("compio-one", "order-burst-32x10"): few}, only=only)
    assert result(r) == "RESULT: valid"
    line = ratio(r, "smol-biased", "order-burst-32x10")
    assert "FEEDS READ FIRST" in line and "NO QUEUE" not in line
    # just under twice is not enough, and an order that did not wait had no queue
    for wl in ("order-burst-32x200", "order-burst-64x10"):
        assert "NO QUEUE" in ratio(r, "smol-biased", wl) and "FEEDS READ FIRST" not in ratio(r, "smol-biased", wl)
    # no other trial gets the note, however long its order waited
    line = ratio(r, "compio-one", "order-burst-32x10")
    assert "NO QUEUE" in line and "FEEDS READ FIRST" not in line


def test_the_waiting_feeds_are_on_the_page(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-64x10"): {"order_waiting_feeds_p50": 62}})
    assert row(r, "rt2-base", "order-burst-64x10")[-3] == "62 of 63" and row(r, "rt2-base", "order-alone-10")[-3] == "0 of 7"


# ---- not enough for a result ----

def test_one_host_is_no_result(tmp_path):
    assert result(report(tmp_path, hosts=("host-0",))).startswith("NO RESULT: 1 of 2 hosts")


def test_an_empty_index_is_no_result(tmp_path):
    for text in (HEAD + "\n", ""):
        i = tmp_path / "index.csv"
        i.write_text(text)
        assert result(table([str(i)])).startswith("NO RESULT: 0 of 2 hosts")


def test_five_runs_of_twenty_are_no_result(tmp_path):
    r = report(tmp_path, reps=5)
    assert result(r).startswith("NO RESULT: ") and "5 of 20 RUNS" in result(r)


def test_two_missing_runs_are_allowed_and_three_are_not(tmp_path):
    gone = lambda n: {("host-1", "rt2-base", "order-burst-64x10", r) for r in range(1, n + 1)}
    for n, want in ((2, "RESULT: valid"), (3, "NO RESULT: rt2-base on host-1, order-burst-64x10: 17 of 20 RUNS")):
        (tmp_path / str(n)).mkdir()
        assert result(report(tmp_path / str(n), drop=gone(n))).startswith(want)


def test_a_missing_control_or_trial_is_no_result(tmp_path):
    for t in ("rt2-base", "rt2-biased", "plain", "plain-held"):
        (tmp_path / t).mkdir()
        assert result(report(tmp_path / t, drop={("host-1", t)})).startswith(f"NO RESULT: {t} on host-1, order-alone-10: 0 of 20 RUNS")
    for wl in (CONTROLS[1], *FLOODS):
        (tmp_path / wl).mkdir()
        assert result(report(tmp_path / wl, drop={("host-0", "plain", wl)})) == f"NO RESULT: plain on host-0, {wl}: 0 of 20 RUNS"


def test_a_run_above_the_twentieth_is_an_error(tmp_path):
    r = report(tmp_path, reps=21, only=("plain",))
    assert r.returncode != 0 and "21" in r.stderr and not r.stdout


def test_a_runtime_that_did_not_keep_up_with_the_feeds_has_no_result(tmp_path):
    r = report(tmp_path, {("compio-one", "order-burst-64x10"): 10}, {("compio-one", "order-burst-64x10"): {"order_feed_kept_up_pct": 90.0}})
    assert result(r) == "RESULT: valid"
    line = next(l for l in r.stdout.split("## host-0, order-burst-64x10")[1].splitlines() if l.startswith("| compio-one"))
    assert "FEEDS BEHIND" in line and "90.0" in line
    assert "| compio-one | order-burst-64x10 | no result: FEEDS BEHIND |" in r.stdout


def test_an_exchange_that_sent_late_gives_no_result(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): {"order_send_lag_p99_ns": 60000}})
    assert result(r) == "NO RESULT: rt2-base on host-0, order-burst-8x10: SENT LATE"
    assert "| rt2-base | order-burst-8x10 | no result: SENT LATE |" in r.stdout


def test_both_reasons_are_given(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): {"order_send_lag_p99_ns": 60000, "order_feed_kept_up_pct": 50.0}})
    assert result(r).endswith(": SENT LATE, FEEDS BEHIND") and "| rt2-base | order-burst-8x10 | no result: SENT LATE, FEEDS BEHIND |" in r.stdout


def test_a_control_without_a_result_leaves_no_ratio(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-alone-10"): {"order_send_lag_p99_ns": 60000}})
    assert result(r) == "NO RESULT: rt2-base on host-0, order-alone-10: SENT LATE"
    assert "| rt2-base | order-burst-64x10 | no result: SENT LATE |" in r.stdout and "no result" not in ratio(r, "rt2-base", "order-burst-32x200")


def row(r, trial, wl, host="host-0"):
    return next(l for l in r.stdout.split(f"## {host}, {wl}\n")[1].splitlines() if l.startswith(f"| {trial} |")).split(" | ")


def test_the_headline_counts_from_the_due_time_and_the_ratio_from_the_hand_over(tmp_path):
    # Due time: 400 us over 100 us. From the hand-over: 110 over 99 us, which is no delay of the runtime.
    r = report(tmp_path, {("rt2-base", "order-burst-32x10"): 400}, {("rt2-base", "order-burst-32x10"): {"order_from_sent_p99_ns": 110000}})
    assert result(r) == "RESULT: valid"
    assert row(r, "rt2-base", "order-burst-32x10")[4:6] == ["404.2", "110.0"]
    assert "| rt2-base | order-burst-32x10 | 1.10 |" in r.stdout


def test_a_late_run_is_left_out_and_counted_and_more_than_a_tenth_leave_no_result(tmp_path):
    def late_until(n):
        return lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 590000} if r <= n else {}
    (tmp_path / "two").mkdir()
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): late_until(2)}, reps=20)
    assert result(r) == "RESULT: valid" and row(r, "rt2-base", "order-burst-8x10")[1:3] == ["20", "2"]
    assert row(r, "rt2-base", "order-burst-8x10")[5] == "100.1"
    r = report(tmp_path / "two", extra={("rt2-base", "order-burst-8x10"): late_until(3)}, reps=20)
    assert result(r).startswith("NO RESULT") and "| rt2-base | order-burst-8x10 | no result: SENT LATE |" in r.stdout


def test_late_and_missing_runs_count_together(tmp_path):
    late = {("rt2-base", "order-burst-8x10"): lambda r: {"order_send_lag_p99_ns": 60000} if r == 20 else {}}
    for n, want in ((1, "RESULT: valid"), (2, "NO RESULT: rt2-base on host-0, order-burst-8x10: SENT LATE, 18 of 20 RUNS")):
        (tmp_path / str(n)).mkdir()
        assert result(report(tmp_path / str(n), extra=late, drop={("host-0", "rt2-base", "order-burst-8x10", r) for r in range(1, n + 1)})) == want


def test_the_limit_for_late_sending_is_one_number_whatever_the_delay_was(tmp_path):
    # A fast run and a slow one, each at the limit and just above it: the result does not decide which run counts.
    lag = lambda late, delay: {"order_send_lag_p99_ns": late, "order_from_sent_p99_ns": delay}
    r = report(tmp_path, extra={
        ("rt2-base", "order-calm"): lag(50000, 20000), ("rt2-park", "order-calm"): lag(50001, 20000),
        ("plain", "order-calm"): lag(50000, 9000000), ("plain-held", "order-calm"): lag(50001, 9000000)})
    assert [row(r, t, "order-calm")[2] for t in ("rt2-base", "rt2-park", "plain", "plain-held")] == ["0", "20", "0", "20"]


def test_an_interval_across_the_limit_is_open(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): lambda r: {"order_from_sent_p99_ns": 100000 if r % 2 else 200000}})
    assert result(r) == "RESULT: valid" and ratio(r, "rt2-base", "order-burst-8x10").endswith("| open |")


def test_a_run_that_is_there_twice_is_an_error(tmp_path):
    report(tmp_path, hosts=("host-0",))
    i = str(tmp_path / "host-0/results/order-burst/index.csv")
    r = table([i, i])
    assert r.returncode != 0 and "is there twice" in r.stderr


# ---- never the files of another host ----

def test_started_inside_one_hosts_folder_every_host_still_reads_its_own_files(tmp_path):
    slow = {("host-1", "rt2-base", "order-burst-64x10"): 300}
    want = report(tmp_path, slow).stdout
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials", tmp_path / "host-0")
    assert r.stdout == want and result(r) == "RESULT: valid"
    assert [ratio(r, "rt2-base", "order-burst-64x10", h).split(" | ")[2] for h in ("host-0", "host-1")] == ["1.00", "3.00"]


def test_a_run_file_that_is_not_beside_its_index_is_an_error_wherever_it_is_started(tmp_path):
    report(tmp_path)
    shutil.rmtree(tmp_path / "host-1/results/order-burst/aws/plain")
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials", tmp_path / "host-0")
    assert r.returncode != 0 and not r.stdout and "host-1" in r.stderr


def test_a_run_file_that_does_not_belong_to_its_row_is_an_error(tmp_path):
    report(tmp_path, {("host-1", "rt2-base", "order-burst-64x10"): 300})
    f = "results/order-burst/aws/rt2-base/order-burst-64x10/rep3.json"
    shutil.copy(tmp_path / "host-0" / f, tmp_path / "host-1" / f)
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials")
    assert r.returncode != 0 and "is not the run" in r.stderr and not r.stdout


def test_p999_is_said_to_be_undecided(tmp_path):
    assert "p99.9 is not decided" in report(tmp_path, hosts=("host-0",), only=("plain",)).stdout

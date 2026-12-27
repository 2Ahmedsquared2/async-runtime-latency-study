"""scripts/order_burst_table.py on made-up runs. By hand: a flood p99 of 300 us over 100 us with one feed is 3.00x."""
import json, os, shutil, subprocess, sys

import pytest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TRIALS = os.path.join(ROOT, "configs/order-burst/trials")
FLOODS = ("order-burst-8x10", "order-burst-64x10", "order-burst-32x200")
CONTROLS = ("order-alone-10", "order-alone-64x10", "order-alone-32x200")   # each with the feeds and the burst of its flood
WORKLOADS = ("order-calm", "order-alone-10", "order-alone-200", *CONTROLS[1:], *FLOODS)
SLEEP = ("tokio-one", "smol-one", "glommio-one", "monoio-one", "compio-one", "rt2-park")
# Part A, with the idle states on: configs/order-burst/idle-on.trials.
IDLE_ON = [(t, "order-calm") for t in (*SLEEP, "plain")] + [(t, "order-alone-10") for t in ("tokio-one", "smol-one")]
HEAD = "version,label,trial,runtime,workload,rep,settings,p50_ns,p99_ns,p999_ns,count,host,commit,file,measure_s,bin_sha256,tail_ok,block,seed"


FEW = ("tokio-one", "compio-one", "rt2-base", "rt2-park", "rt2-biased", "plain", "plain-held")


# What scripts/round2_host_tune.sh writes with TUNE_ONLY=idle.
TUNED = "tune_exit=0\ntune_only=idle\nisolated_cpus=2,3,4\npinned_cpus=2,3,4\nidle_states_off=9 of 9 on the pinned CPUs\n"


def trial_lines():
    with open(TRIALS) as f:
        return [l for l in f if l.strip() and not l.startswith("#")]


def feeds(wl):
    return int(wl.rsplit("-", 1)[1].split("x")[0]) if "x" in wl else 8


def idle(off=True, **entered):
    """order_idle of a record: what each measured CPU can sleep in, all of it off or on. entered: {state: times that the runtime's CPU was in it}."""
    state = lambda cpu, n: {"name": n, "off_start": off, "off_end": off, "entered": entered.get(n, 0) if cpu == "3" else 0, "us": 0}
    return {cpu: [{"name": "POLL", "off_start": False, "off_end": False, "entered": 9, "us": 40}, *(state(cpu, n) for n in ("C1", "C1E", "C6"))] for cpu in "234"}


def threads(trial, *more, wait=20000):
    """order_threads of a record: the runtime's own thread, smol's helpers where the program puts them, and any others as (name, CPUs, CPU time)."""
    helpers = [(n, "0-1,5-9,11,13-15", 700000) for n in ("async-io", "smol-1")] if trial.startswith("smol") else []
    return [{"name": "order_burst", "cpus": "3", "last_cpu": 3, "run_ns": 9000000000, "wait_ns": wait, "main": True, "runtime": True}] + [
        {"name": n, "cpus": c, "last_cpu": 11, "run_ns": ns, "wait_ns": 0, "main": False, "runtime": False} for n, c, ns in (*helpers, *more)]


def glommio_threads(own=True, main_marked=False, main_wait=888000000):
    """order_threads of a glommio record: its idle main thread, and the thread that did the work if the record has it."""
    main = {"name": "order_burst", "cpus": "0-1,3,5-9,11,13-15", "last_cpu": 5, "run_ns": 400000, "wait_ns": main_wait, "main": True, "runtime": main_marked}
    return [main] + [{"name": "unnamed-3", "cpus": "3", "last_cpu": 3, "run_ns": 9000000000, "wait_ns": 3000000, "main": False, "runtime": not main_marked}] * own


def in_two_groups(r):
    """A sleeping trial in part A: every other run wakes slowly, and in those the runtime's CPU was in a deep state."""
    return {"order_from_sent_p50_ns": 140000 if r % 2 else 20000, "order_idle": idle(False, C1=900, C6=800 if r % 2 else 4)}


def report(tmp_path, p99={}, extra={}, hosts=("host-0", "host-1"), reps=20, drop=(), only=FEW, cwd=None, failed={}, idle_on=None, files={}, order=lambda h, rows: rows):
    """p99: {(trial, workload): us} over 100 us everywhere. extra: {(trial, workload): fields of the raw record}.
    failed: {(host, trial, workload, run): (what status.txt adds to the line, what the program said)}, in place of the run's record.
    only: the trials, of those in the real file; a few by default, because each one costs a bootstrap per workload and host.
    idle_on: {(host, trial, workload) or (trial, workload): fields} of part A, or None: planned like the rest, and none of its runs is there.
    files: {(host, name): text, or None to take it away} beside the index. order: (host, rows) -> the rows as the index has them.
    The files are where a host's archive has them: beside the index, which names them from the folder that the sweep ran in."""
    lines = [l for l in trial_lines() if only is None or l.split("|")[0] in only]
    names = [l.split("|")[0] for l in lines]
    assert only is None or set(names) == set(only)
    trials = tmp_path / "trials"
    trials.write_text("".join(lines))
    indexes = []
    for seed, h in enumerate(hosts, 1):   # as the launcher gives them
        d = tmp_path / h / "results/order-burst"
        d.mkdir(parents=True)
        rows, status = [], {"aws": [], "aws-idle-on": []}
        first = [(t, wl) for t in names if t in ("plain", "plain-held") for wl in WORKLOADS]
        rest = [(t, wl) for t in names if t not in ("plain", "plain-held") for wl in WORKLOADS]
        for label, part, runs in (("aws-idle-on", "idle-on", IDLE_ON), ("aws", "first", first), ("aws", "rest", rest)):
            planned = [(t, wl, r) for r in range(1, reps + 1) for t, wl in runs]   # in blocks, as the sweep has them
            (d / f"order-{label}-seed{seed}-{part}.txt").write_text("".join(f"{t}|bin|x|A=1;B=2|{wl}|{r}\n" for t, wl, r in planned))
            for t, wl, r in planned:
                k, a = (h, t, wl, r), label == "aws"
                to = d / label / t / wl
                to.mkdir(parents=True, exist_ok=True)
                if a and k in failed or (label, *k) in failed:
                    why, said = failed[k if a else (label, *k)]
                    status[label].append(f"FAILED {t}/{wl}/rep{r}{why}\n")
                    (to / f"rep{r}.err").write_text(said)
                    continue
                if any(x in drop for x in ((h, t), (h, t, wl), k)) if a else idle_on is None or (label, *k) in drop:
                    continue
                us = (p99.get((h, t, wl), p99.get((t, wl), 900 if t == "plain-held" and wl in FLOODS else 100)) if a else 100) * (1 + r / 1000)
                by = extra if a else idle_on
                more = by.get((h, t, wl), by.get((t, wl), in_two_groups if not a and wl == "order-calm" and t in SLEEP else {}))
                raw = {"runtime": "x", "workload": wl, "p99": int(us * 1000), "cpu_ms": 5000, "order_from_sent_p99_ns": int(us * 990),
                       "order_from_sent_p50_ns": int(us * 495), "order_send_lag_p99_ns": 2000, "order_feed_kept_up_pct": 100.0,
                       "order_feed_read_per_s": 400000, "order_feed_delay_p99_ns": 500000, "order_feed_delay_max_ns": 3000000, "order_feeds": feeds(wl),
                       "order_waiting_feeds_p50": feeds(wl) // 2 if wl in FLOODS else 0, "order_idle": idle(a), "order_threads": threads(t),
                       **(more(r) if callable(more) else more)}
                f = f"{label}/{t}/{wl}/rep{r}.json"
                (d / f).write_text(json.dumps({n: v for n, v in raw.items() if v is not None}))
                rows.append(f'v,{label},{t},{raw["runtime"]},{wl},{r},"",{int(us * 500)},{int(us * 1000)},{int(us * 1100)},900,m,c,results/order-burst/{f},10,b,0,{r},{seed}')
        (d / "index.csv").write_text("\n".join([HEAD, *order(h, rows)]) + "\n")
        (d / "status.txt").write_text("".join(status["aws"]))
        (d / "order-status-idle-on.txt").write_text("".join(status["aws-idle-on"]))
        (d / "order-tune.txt").write_text(TUNED)
        for (_, name), text in ((k, v) for k, v in files.items() if k[0] == h):
            (d / name).unlink() if text is None else (d / name).write_text(text)
        indexes.append(str(d / "index.csv"))
    return table(indexes, trials, cwd)


def table(indexes, trials=TRIALS, cwd=None):
    return subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), *indexes, "--trials", str(trials)], capture_output=True, text=True, cwd=cwd)


VALID = "RESULT: valid for plain, plain-held, rt2-base and rt2-biased on 2 hosts. Rows with a note or without a figure: "


def result(r):
    """The first line, which says whether the run counts. Only a run without a result has exit code 1."""
    got = r.stdout.splitlines()[0] if r.stdout else r.stderr
    assert got.startswith(("RESULT: valid", "NO RESULT: ", "NONE: ")), got
    assert r.returncode == (1 if got.startswith("NO RESULT") else 0), r.stderr
    return got


def valid(r):
    return result(r).startswith(VALID)


def named(r):
    """The rows that the first line names."""
    return result(r).removeprefix(VALID).split(", ")


def ratio(r, trial, wl, host="host-0"):
    return next(l for l in r.stdout.split(f"## {host}: each flood")[1].splitlines() if l.startswith(f"| {trial} | {wl} |"))


def test_a_run_with_all_its_parts_is_valid_whatever_it_shows(tmp_path):
    r = report(tmp_path, only=None)
    assert named(r) == ["none"]
    assert "EXPLORATORY" in r.stdout and "NOT RUN" not in r.stdout and "no result" not in r.stdout
    assert all(r.stdout.count(f"\n| {l.split('|')[0]} | order-burst-") >= 6 for l in trial_lines())


def test_a_slow_rt2_is_a_valid_result_and_the_table_decides_nothing_about_building(tmp_path):
    r = report(tmp_path, {("rt2-base", "order-burst-64x10"): 300, ("host-0", "rt2-base", "order-burst-8x10"): 300})
    assert valid(r) and "| rt2-base | order-burst-64x10 | 3.00 |" in r.stdout
    assert not any(w in r.stdout for w in ("GO ON", "STOP", "DECISION", "OPEN"))


def test_each_flood_is_against_the_control_with_its_own_feeds_and_burst(tmp_path):
    r = report(tmp_path, {("rt2-base", "order-alone-10"): 25, ("rt2-base", "order-alone-64x10"): 50, ("rt2-base", "order-alone-32x200"): 20, ("rt2-base", "order-alone-200"): 10})
    assert [ratio(r, "rt2-base", wl).split(" | ")[2] for wl in FLOODS] == ["4.00", "2.00", "5.00"]


def test_a_run_in_which_the_planted_fault_does_not_show_says_nothing(tmp_path):
    for wl in FLOODS:
        (tmp_path / wl).mkdir()
        assert result(report(tmp_path / wl, {("plain-held", wl): 100})).startswith("NONE: plain-held")


def test_a_run_in_which_plain_is_slow_says_nothing(tmp_path):
    assert result(report(tmp_path, {("plain", "order-burst-8x10"): 400})).startswith("NONE: plain")


# ---- the saving: rt2-base minus rt2-biased ----

def test_the_page_says_how_much_later_rt2_base_is_than_rt2_biased_for_each_workload_and_host(tmp_path):
    # From the hand-over: 0.99 of 300 and of 100 us, times 1.0105 for the median of 20 runs. 300.1 - 100.0 = 200.1.
    r = report(tmp_path, {("rt2-base", "order-burst-64x10"): 300, ("host-1", "rt2-base", "order-burst-64x10"): 100, ("rt2-base", "order-calm"): 80})
    assert valid(r)
    assert row(r, "rt2-base", "order-burst-64x10")[-2] == "200.1" and row(r, "rt2-base", "order-burst-64x10", "host-1")[-2] == "0.0"
    assert row(r, "rt2-base", "order-calm")[-2] == "-20.0", "every workload has one, and it can be below 0"
    assert row(r, "rt2-biased", "order-burst-64x10")[-2] == row(r, "plain", "order-burst-64x10")[-2] == "-"


def test_the_saving_comes_from_the_valid_runs_and_needs_both_trials(tmp_path):
    late = lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 9000000} if r <= 2 else {}
    r = report(tmp_path, {("rt2-base", "order-burst-8x10"): 300}, {("rt2-base", "order-burst-8x10"): late, ("rt2-biased", "order-calm"): {"order_send_lag_p99_ns": 60000}})
    assert valid(r)
    assert 199 < float(row(r, "rt2-base", "order-burst-8x10")[-2]) < 202
    assert row(r, "rt2-base", "order-calm")[-2] == "no result"


# ---- a queue: without other feeds that wait, nothing can hold an order back ----

def test_no_result_counts_without_other_feeds_waiting_when_the_marked_message_came(tmp_path):
    r = report(tmp_path, extra={("host-1", "rt2-base", "order-burst-64x10"): {"order_waiting_feeds_p50": 0}})
    assert result(r).startswith("NONE: rt2-base had no queue on host-1, order-burst-64x10")
    assert "NO QUEUE" in ratio(r, "rt2-base", "order-burst-64x10", "host-1") and "NO QUEUE" not in ratio(r, "rt2-base", "order-burst-64x10")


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
    assert valid(r) and "NO QUEUE" in ratio(r, "compio-one", "order-burst-8x10")


def test_two_named_trials_read_the_queue_first_and_have_a_note_of_their_own(tmp_path):
    # They find few feeds waiting because they have read them, and the order paid for it: over twice the p50 with one feed.
    few, two = {"order_waiting_feeds_p50": 1}, ("smol-biased", "glommio-latency")
    r = report(tmp_path, {(t, "order-burst-8x10"): 210 for t in (*two, "compio-one")} | {(t, "order-burst-32x200"): 199 for t in two},
               {(t, w): few for w in FLOODS for t in two} | {("compio-one", "order-burst-8x10"): few}, only=(*FEW, *two))
    assert valid(r)
    for t in two:
        line = ratio(r, t, "order-burst-8x10")
        assert "FEEDS READ FIRST" in line and "NO QUEUE" not in line
        # just under twice is not enough, and an order that did not wait had no queue
        for wl in ("order-burst-32x200", "order-burst-64x10"):
            assert "NO QUEUE" in ratio(r, t, wl) and "FEEDS READ FIRST" not in ratio(r, t, wl)
    # no other trial gets the note, however long its order waited
    line = ratio(r, "compio-one", "order-burst-8x10")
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
    assert valid(r)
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
    assert "| rt2-base | order-burst-8x10 | no result: SENT LATE |" in r.stdout
    assert [ratio(r, "rt2-base", wl).split(" | ")[2] for wl in FLOODS[1:]] == ["1.00", "1.00"], "each has a control of its own"
    assert ratio(r, "rt2-base", "order-burst-64x10").split(" | ")[4:] == ["no result: SENT LATE", "none |"], "the one with 8 feeds is beside the verdict"


def row(r, trial, wl, host="host-0"):
    return next(l for l in r.stdout.split(f"## {host}, {wl}\n")[1].splitlines() if l.startswith(f"| {trial} |")).split(" | ")


def test_the_headline_counts_from_the_due_time_and_the_ratio_from_the_hand_over(tmp_path):
    # Due time: 400 us over 100 us. From the hand-over: 110 over 99 us, which is no delay of the runtime.
    r = report(tmp_path, {("rt2-base", "order-burst-64x10"): 400}, {("rt2-base", "order-burst-64x10"): {"order_from_sent_p99_ns": 110000}})
    assert valid(r)
    assert row(r, "rt2-base", "order-burst-64x10")[6:8] == ["404.2", "110.0"]
    assert "| rt2-base | order-burst-64x10 | 1.10 |" in r.stdout


def test_a_late_run_is_left_out_and_counted_and_more_than_a_tenth_leave_no_result(tmp_path):
    def late_until(n):
        return lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p99_ns": 590000} if r <= n else {}
    (tmp_path / "two").mkdir()
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): late_until(2)}, reps=20)
    assert valid(r) and row(r, "rt2-base", "order-burst-8x10")[1:5] == ["20", "0", "0", "2"]
    assert row(r, "rt2-base", "order-burst-8x10")[7] == "100.1"
    r = report(tmp_path / "two", extra={("rt2-base", "order-burst-8x10"): late_until(3)}, reps=20)
    assert result(r).startswith("NO RESULT") and "| rt2-base | order-burst-8x10 | no result: SENT LATE |" in r.stdout


def test_late_and_missing_runs_count_together(tmp_path):
    late = {("rt2-base", "order-burst-8x10"): lambda r: {"order_send_lag_p99_ns": 60000} if r == 20 else {}}
    for n, want in ((1, "RESULT: valid"), (2, "NO RESULT: rt2-base on host-0, order-burst-8x10: SENT LATE, 18 of 20 RUNS")):
        (tmp_path / str(n)).mkdir()
        assert result(report(tmp_path / str(n), extra=late, drop={("host-0", "rt2-base", "order-burst-8x10", r) for r in range(1, n + 1)})).startswith(want)


def test_the_limit_for_late_sending_is_one_number_whatever_the_delay_was(tmp_path):
    # A fast run and a slow one, each at the limit and just above it: the result does not decide which run counts.
    lag = lambda late, delay: {"order_send_lag_p99_ns": late, "order_from_sent_p99_ns": delay}
    r = report(tmp_path, extra={
        ("rt2-base", "order-calm"): lag(50000, 20000), ("rt2-park", "order-calm"): lag(50001, 20000),
        ("plain", "order-calm"): lag(50000, 9000000), ("plain-held", "order-calm"): lag(50001, 9000000)})
    assert [row(r, t, "order-calm")[4] for t in ("rt2-base", "rt2-park", "plain", "plain-held")] == ["0", "20", "0", "20"]


def test_an_interval_across_the_limit_is_open(tmp_path):
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): lambda r: {"order_from_sent_p99_ns": 100000 if r % 2 else 200000}})
    assert valid(r) and ratio(r, "rt2-base", "order-burst-8x10").endswith("| open |")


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
    assert r.stdout == want and valid(r)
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


# ---- which files make one run of two hosts ----

def refused(r, *says):
    assert r.returncode == 1 and not r.stdout and all(s in r.stderr for s in says), r.stdout[:200] + r.stderr


def after(tmp_path, change, host="host-1", hosts=("host-0", "host-1")):
    """The page of a good run after `change` (text of the index -> text) on one host's index."""
    report(tmp_path, hosts=hosts)
    i = tmp_path / host / "results/order-burst/index.csv"
    was = i.read_text()
    i.write_text(change(was))
    assert i.read_text() != was
    return table([str(tmp_path / h / "results/order-burst/index.csv") for h in hosts], tmp_path / "trials")


def test_two_indexes_count_only_from_folders_named_after_their_host(tmp_path):
    # The first is what `collect` calls the folder of a host whose files are not all there.
    for name in ("partial-host-0", "host-0-copy", "b"):
        (tmp_path / name).mkdir()
        refused(report(tmp_path / name, hosts=("host-0", name)), f"/{name}/results/order-burst/index.csv", "host-<n>")


def test_runs_of_more_than_one_commit_are_refused(tmp_path):
    for name, change in (("host", lambda s: s.replace(",m,c,", ",m,d,")), ("run", lambda s: s.replace(",m,c,", ",m,c-dirty,", 1))):
        (tmp_path / name).mkdir()
        refused(after(tmp_path / name, change), "host-1", "more than one commit")


def test_two_hosts_with_one_seed_are_refused(tmp_path):
    # The launcher gives each host its own, so these are the files of one host under two names.
    refused(after(tmp_path, lambda s: s.replace(",2\n", ",1\n")), "host-0 and host-1", "the same seed")


def test_more_than_one_binary_within_a_host_is_refused_and_another_one_on_the_other_host_is_not(tmp_path):
    for name in ("run", "host"):
        (tmp_path / name).mkdir()
    refused(after(tmp_path / "run", lambda s: s.replace(",10,b,0,", ",10,x,0,", 1)), "host-1", "more than one binary")
    # Nobody has shown that two hosts build the same bytes from one commit.
    assert valid(after(tmp_path / "host", lambda s: s.replace(",10,b,0,", ",10,x,0,")))


# ---- the repeat: labels, and what refuses a host ----

def test_the_runs_with_the_idle_states_on_are_in_no_other_figure_and_another_label_is_an_error(tmp_path):
    slow = lambda r: {"order_from_sent_p99_ns": 9000000, "order_idle": idle(False)}
    (tmp_path / "with").mkdir(), (tmp_path / "without").mkdir()
    r = report(tmp_path / "with", idle_on={k: slow for k in IDLE_ON})
    without = report(tmp_path / "without")
    assert valid(r) and row(r, "tokio-one", "order-calm") == row(without, "tokio-one", "order-calm")
    assert ratio(r, "tokio-one", "order-burst-8x10") == ratio(without, "tokio-one", "order-burst-8x10")
    (tmp_path / "other").mkdir()
    refused(after(tmp_path / "other", lambda s: s.replace("v,aws,", "v,gha,", 1)), "host-1", "the label gha")


def test_a_failed_run_of_part_a_is_not_one_of_the_same_trial_with_the_idle_states_off(tmp_path):
    r = report(tmp_path, idle_on={}, failed={("aws-idle-on", "host-0", "tokio-one", "order-calm", 3): HUNG})
    assert valid(r) and row(r, "tokio-one", "order-calm")[1:4] == ["20", "0", "0"]


def test_a_record_of_the_first_run_is_an_error(tmp_path):
    for field in ("order_idle", "order_threads", "order_feed_delay_max_ns"):
        (tmp_path / field).mkdir()
        refused(report(tmp_path / field, extra={("rt2-base", "order-calm"): lambda r: {field: None} if r == 4 else {}}), "rep4.json", field)


def test_a_host_counts_only_if_its_idle_states_were_read_back_as_off(tmp_path):
    for name, text in (("part", TUNED.replace("9 of 9", "6 of 9")), ("none", TUNED.replace("9 of 9", "0 of 0")), ("exit", TUNED.replace("exit=0", "exit=1")), ("empty", ""), ("gone", None)):
        (tmp_path / name).mkdir()
        got = result(report(tmp_path / name, files={("host-1", "order-tune.txt"): text}))
        assert got.startswith("NO RESULT: host-1: idle states: order-tune.txt "), got


def test_a_host_counts_only_if_no_run_with_the_idle_states_off_shows_one_on_or_entered(tmp_path):
    def with_state(cpu, at, **new):
        states = idle()
        states[cpu][at] |= new
        return states
    faults = {"entered": idle(C6=3), "on at the end": with_state("2", 1, off_end=False), "on at the start": with_state("4", 3, off_start=False), "not read": with_state("4", 2, entered=None),
              "no list": idle() | {"3": []}, "only polling": idle() | {"3": idle()["3"][:1]}, "no CPU": {c: s for c, s in idle().items() if c != "3"}}
    for name, states in faults.items():
        (tmp_path / name).mkdir()
        # in one run of a trial that decides nothing
        got = result(report(tmp_path / name, extra={("host-1", "compio-one", "order-alone-200"): lambda r: {"order_idle": states} if r == 11 else {}}))
        assert got.startswith("NO RESULT: host-1: idle states: compio-one, order-alone-200, run 11: "), got


def test_polling_may_be_on_and_entered(tmp_path):
    states = idle()
    states["3"][0]["entered"] = 5000
    assert valid(report(tmp_path, extra={("rt2-base", "order-calm"): {"order_idle": states}}))


def swapped(at, by):
    def order(host, rows):
        rows = list(rows)
        rows[at], rows[at + by] = rows[at + by], rows[at]
        return rows
    return order


def test_a_run_out_of_its_planned_order_is_no_result(tmp_path):
    assert result(report(tmp_path, order=swapped(400, 1))).startswith("NO RESULT: host-0: order of runs: ")


def test_a_run_of_part_c_before_one_of_part_b_is_no_result(tmp_path):
    first = 20 * 2 * len(WORKLOADS)
    r = report(tmp_path, order=lambda h, rows: rows if h == "host-0" else rows[:first - 1] + [rows[first], rows[first - 1]] + rows[first + 1:])
    assert result(r).startswith("NO RESULT: host-1: order of runs: ")
    # and a part A that ran last
    (tmp_path / "a").mkdir()
    r = report(tmp_path / "a", idle_on={}, order=lambda h, rows: rows[180:] + rows[:180])
    assert result(r).startswith("NO RESULT: host-0: order of runs: ")


def test_every_part_needs_the_order_that_was_written_before_it(tmp_path):
    for name in ("aws-idle-on-seed2-idle-on", "aws-seed2-first", "aws-seed2-rest"):
        (tmp_path / name).mkdir()
        assert result(report(tmp_path / name, files={("host-1", f"order-{name}.txt"): None})).startswith("NO RESULT: host-1: order of runs: ")


def test_a_run_that_nobody_planned_is_no_result(tmp_path):
    r = report(tmp_path, files={("host-0", "order-aws-seed1-rest.txt"): "rt2-base|bin|x||order-calm|1\n"})
    assert result(r).startswith("NO RESULT: host-0: order of runs: ") and "is in no order file" in result(r)


def test_a_planned_run_that_is_not_there_is_a_missing_run_and_no_fault_of_the_order(tmp_path):
    k = ("host-0", "rt2-base", "order-burst-8x10")
    assert valid(report(tmp_path, drop={(*k, 7)}, failed={(*k, 9): HUNG}))
    (tmp_path / "three").mkdir()
    assert result(report(tmp_path / "three", drop={(*k, 7), (*k, 8)}, failed={(*k, 9): HUNG})) == "NO RESULT: rt2-base on host-0, order-burst-8x10: 17 of 20 RUNS"


def test_a_host_that_stopped_after_its_first_stage_has_no_order_of_the_last_part(tmp_path):
    r = report(tmp_path, {("plain", "order-burst-8x10"): 400}, only=FIRST, files={(h, f"order-aws-seed{n}-rest.txt"): None for n, h in enumerate(("host-0", "host-1"), 1)})
    assert result(r).startswith("NONE: plain")


def cut_in_part_c(tmp_path, rounds, rename=True, **k):
    """The page when the deadline cut host-1 off in part C after so many rounds: the sweep gives its order file the name of the part only when the part ends."""
    tmp_path.mkdir()
    report(tmp_path, idle_on={}, drop={("host-1", t, wl, r) for t in FEW if t not in FIRST for wl in WORKLOADS for r in range(rounds + 1, 21)}, **k)
    there = tmp_path / "host-1/results/order-burst"
    if rename:
        (there / "order-aws-seed2-rest.txt").rename(there / "order-aws-seed2.txt")
    return table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials")


def test_a_host_that_was_cut_off_in_part_c_is_judged_by_the_runs_that_it_has(tmp_path):
    r = cut_in_part_c(tmp_path / "18", 18)
    assert valid(r) and "is in no order file" not in r.stdout
    assert r.stdout == cut_in_part_c(tmp_path / "ended", 18, rename=False).stdout, "the name of the order file is no difference"
    r = cut_in_part_c(tmp_path / "7", 7)
    assert result(r) == "NO RESULT: rt2-base on host-1, order-alone-10: 7 of 20 RUNS"
    assert (held(r)["P1"], held(r)["P3"]) == ("held", "held"), "part A was over before"
    slow = {("host-0", "plain", "order-burst-8x10"): 400}
    assert result(cut_in_part_c(tmp_path / "slow", 7, p99=slow)).startswith("NONE: plain")


def test_a_host_that_was_cut_off_in_part_c_still_has_to_keep_its_order(tmp_path):
    first = len(IDLE_ON) * 20 + 2 * len(WORKLOADS) * 20
    r = cut_in_part_c(tmp_path / "swapped", 18, order=lambda h, rows: rows if h == "host-0" else swapped(first + 5, 1)(h, rows))
    assert result(r).startswith("NO RESULT: host-1: order of runs: ") and "planned behind it" in result(r)
    # the same name without the file of part B is that of a host that was cut off there: B has no order then
    there = tmp_path / "swapped/host-1/results/order-burst"
    (there / "order-aws-seed2-first.txt").unlink()
    r = table([str(tmp_path / "swapped" / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "swapped/trials")
    assert result(r) == "NO RESULT: host-1: order of runs: order-aws-seed2-first.txt is missing"


def test_a_refused_host_is_named_before_a_slow_plain_and_stops_at_the_first_stage(tmp_path):
    slow, on = {("plain", "order-burst-8x10"): 400}, {("plain", "order-calm"): {"order_idle": idle(False)}}
    assert result(report(tmp_path, slow, on)).startswith("NO RESULT: host-0: idle states: plain, order-calm, run 1: ")
    (tmp_path / "s").mkdir()
    assert stage(tmp_path / "s", extra=on).startswith("stop: NO RESULT: one host: idle states: ")
    (tmp_path / "o").mkdir()
    assert stage(tmp_path / "o", order=swapped(3, 5)).startswith("stop: NO RESULT: one host: order of runs: ")


# ---- a burst is read before the next one ----

def until(n, **fields):
    """These fields in the first n runs."""
    return lambda r: fields if r <= n else {}


def test_two_runs_whose_bursts_ran_together_are_left_out_and_three_leave_no_figure(tmp_path):
    # 64 feeds are held for 1.6 ms: a feed that is read 14.4 ms late is read as the next burst comes
    k, far = ("rt2-base", "order-burst-64x10"), {"order_feed_delay_max_ns": 14400000, "order_from_sent_p99_ns": 9000000}
    r = report(tmp_path, extra={k: until(2, **far)})
    assert valid(r) and row(r, *k)[11] == "2" and row(r, *k)[7] == "100.1", "their figures are in no median"
    (tmp_path / "3").mkdir()
    r = report(tmp_path / "3", extra={k: until(3, **far)})
    assert result(r) == "NO RESULT: rt2-base on host-0, order-burst-64x10: BURSTS RAN TOGETHER"
    assert row(r, *k)[5:9] == ["-"] * 4 and "no result: BURSTS RAN TOGETHER" in ratio(r, *k)


def test_the_time_for_a_burst_is_the_period_less_the_hold_of_its_feeds(tmp_path):
    at = {"order-calm": 16000000, "order-alone-10": 15800000, "order-alone-200": 15800000, "order-burst-32x200": 15200000, "order-alone-32x200": 15200000, "order-alone-64x10": 14400000}
    r = report(tmp_path, extra={(t, wl): {"order_feed_delay_max_ns": ns - less} for wl, ns in at.items() for t, less in (("compio-one", 0), ("tokio-one", 1))})
    assert valid(r)
    assert [(row(r, "compio-one", wl)[11], row(r, "tokio-one", wl)[11]) for wl in at] == [("20", "0")] * len(at)


def test_late_together_and_missing_runs_count_once_each_and_together(tmp_path):
    k, both = ("rt2-base", "order-burst-8x10"), {"order_send_lag_p99_ns": 60000, "order_feed_delay_max_ns": 20000000}
    assert valid(report(tmp_path, extra={k: until(2, **both)})), "two runs, each with both faults"
    (tmp_path / "3").mkdir()
    r = report(tmp_path / "3", extra={k: lambda r: {1: {"order_send_lag_p99_ns": 60000}, 2: {"order_feed_delay_max_ns": 20000000}}.get(r, {})}, drop={("host-0", *k, 3)})
    assert result(r) == "NO RESULT: rt2-base on host-0, order-burst-8x10: SENT LATE, BURSTS RAN TOGETHER, 19 of 20 RUNS"


# ---- two groups of runs ----

def at_us(*groups):
    """p50 from the hand-over: (runs, us) one group after the other, and p99 twice as much."""
    v = [us for n, us in groups for _ in range(n)]
    return lambda r: {"order_from_sent_p50_ns": int(v[r - 1] * 1000), "order_from_sent_p99_ns": int(v[r - 1] * 2000)}


def test_runs_in_two_groups_have_no_median_and_no_ratio(tmp_path):
    k = ("compio-one", "order-burst-8x10")
    for name, fields, words in (("10", at_us((10, 20), (10, 140)), ("10 runs with p50 20.0 and p99 40.0 us", "10 runs with p50 140.0 and p99 280.0 us")),
                                ("18", at_us((18, 20), (2, 140)), ("18 runs with p50 20.0 ", "2 runs with p50 140.0 ")),
                                ("2", at_us((2, 20), (18, 40)), ("2 runs with p50 20.0 ", "18 runs with p50 40.0 "))):
        (tmp_path / name).mkdir()
        r = report(tmp_path / name, extra={k: fields})
        assert valid(r) and "TWO GROUPS" in row(r, *k)[-1] and all(w in row(r, *k)[-1] for w in words), row(r, *k)
        assert row(r, *k)[5:9] == ["-"] * 4 and "no result: TWO GROUPS" in ratio(r, *k)


def test_a_step_under_two_times_or_one_run_apart_is_not_two_groups(tmp_path):
    k = ("rt2-base", "order-burst-8x10")
    for name, fields in (("step", at_us((10, 20), (10, 39.9))), ("one", at_us((19, 20), (1, 140))), ("first", at_us((1, 5), (19, 20)))):
        (tmp_path / name).mkdir()
        r = report(tmp_path / name, extra={k: fields})
        assert valid(r) and "TWO GROUPS" not in r.stdout.split("## host-0, ")[1] and row(r, *k)[7] != "-", name
        assert ("ONE RUN APART: run 20 with p50 140.0 us" in row(r, *k)[-1], "ONE RUN APART: run 1 with p50 5.0 us" in row(r, *k)[-1]) == (name == "one", name == "first")


def test_one_far_run_does_not_hide_that_the_others_are_two_groups(tmp_path):
    # the widest step of all is the last one, 9 times
    r = report(tmp_path, extra={("compio-one", "order-calm"): at_us((8, 20), (11, 100), (1, 900))})
    assert "TWO GROUPS, 8 runs with p50 20.0 and p99 40.0 us from the hand-over; 12 runs with p50 100.0 " in row(r, "compio-one", "order-calm")[-1]


def test_groups_are_looked_for_among_the_valid_runs_only(tmp_path):
    late = lambda r: {"order_send_lag_p99_ns": 60000, "order_from_sent_p50_ns": 900000} if r <= 2 else {}
    r = report(tmp_path, extra={("rt2-base", "order-burst-8x10"): late})
    assert valid(r) and "TWO GROUPS" not in row(r, "rt2-base", "order-burst-8x10")[-1]


def test_a_needed_trial_in_two_groups_is_no_result_in_a_flood_and_in_its_control(tmp_path):
    for wl in ("order-burst-32x200", "order-alone-32x200"):
        (tmp_path / wl).mkdir()
        got = result(report(tmp_path / wl, extra={("host-1", "rt2-biased", wl): at_us((10, 20), (10, 140))}))
        assert got == f"NO RESULT: rt2-biased on host-1, {wl}: TWO GROUPS"
    # the control with 8 feeds is beside the verdict, and quiet runs too
    (tmp_path / "beside").mkdir()
    assert valid(report(tmp_path / "beside", extra={("rt2-biased", wl): at_us((10, 20), (10, 140)) for wl in ("order-alone-200", "order-calm")}))


# ---- the threads of the process ----

def test_a_smol_row_has_a_figure_only_if_its_threads_stay_off_the_measured_cores(tmp_path):
    k = ("smol-one", "order-burst-8x10")
    for name, cpus, helper in (("runtime", "0-1,3,5-9", "async-io"), ("all", "0-15", "smol-1"), ("exchange", "2", "smol-1"), ("sibling", "0-1,12-15", "async-io"), ("sibling-2", "10", "smol-2"), ("unread", None, "smol-1")):
        (tmp_path / name).mkdir()
        # in one run
        r = report(tmp_path / name, extra={k: lambda r: {"order_threads": threads("smol-one", (helper, cpus, 1))} if r == 13 else {}}, only=(*FEW, "smol-one"))
        assert valid(r) and row(r, *k)[-1].startswith("HELPERS ON A MEASURED CPU") and row(r, *k)[5:9] == ["-"] * 4, name
        assert "no result: HELPERS ON A MEASURED CPU" in ratio(r, *k)
        assert "HELPERS" not in row(r, "smol-one", "order-calm")[-1]


def test_smol_may_use_the_sibling_of_the_runtime_and_its_runtime_thread_the_runtimes_cpu(tmp_path):
    r = report(tmp_path, only=(*FEW, "smol-one"))
    assert valid(r) and "HELPERS" not in r.stdout.split("## host-0, ")[1]


def test_every_row_says_which_other_threads_could_use_the_runtimes_cpu(tmp_path):
    more = lambda r: {"order_threads": threads("x", ("order_burst", "3", 1500000), ("order_burst", "0-15", 500000), ("exchange", "2", 9), wait=7000000 if r == 5 else 1000)}
    unread = [t | {"run_ns": None, "wait_ns": None} for t in threads("x", ("order_burst", "3", 1))]
    r = report(tmp_path, extra={("compio-one", "order-calm"): more, ("rt2-park", "order-calm"): {"order_threads": unread}})
    assert row(r, "compio-one", "order-calm")[14:16] == ["2 (2.0 ms)", "7.00"]
    assert row(r, "tokio-one", "order-calm")[14:16] == ["0", "0.02"]
    assert row(r, "rt2-park", "order-calm")[14:16] == ["1 (time not read)", "not read"]


NOT_SEEN = ["runtime's thread not seen"] * 2


def test_the_wait_of_a_glommio_row_is_that_of_the_thread_that_ran_it(tmp_path):
    # The main thread waits 888 ms in these records and may use CPU 3: it is one of the others.
    k = ("glommio-one", "order-calm")
    r = report(tmp_path, extra={k: {"runtime": "glommio", "order_threads": glommio_threads()}}, only=(*FEW, "glommio-one"))
    assert valid(r) and row(r, *k)[14:16] == ["1 (0.4 ms)", "3.00"]


def test_a_glommio_record_without_its_own_thread_gives_no_wait_and_keeps_its_delays(tmp_path):
    gone, k, flood = glommio_threads(own=False), ("glommio-one", "order-calm"), ("glommio-one", "order-burst-8x10")
    no_field = [{n: v for n, v in t.items() if n != "runtime"} for t in glommio_threads()]
    cases = {"gone": gone, "main marked": glommio_threads(own=False, main_marked=True), "main marked beside its own": glommio_threads(main_marked=True), "no field": no_field}
    for name, bad in cases.items():
        (tmp_path / name).mkdir()
        # in one run of the 20
        some = lambda r, bad=bad: {"runtime": "glommio", "order_threads": bad if r == 13 else glommio_threads()}
        r = report(tmp_path / name, {flood: 300}, {k: some, flood: some}, only=(*FEW, "glommio-one"))
        assert valid(r) and row(r, *k)[14:16] == row(r, *flood)[14:16] == NOT_SEEN, name
        assert "888" not in r.stdout, f"{name}: the wait of the main thread is on the page"
        assert row(r, *k)[5:8] == row(r, "tokio-one", "order-calm")[5:8] and "| 3.00 |" in ratio(r, *flood) and ratio(r, *flood).endswith("| delay |"), name


def test_any_row_without_one_marked_thread_says_that_it_was_not_seen(tmp_path):
    one = threads("x")[0]
    r = report(tmp_path, extra={("compio-one", "order-calm"): {"order_threads": [one | {"runtime": False}]},
                                ("rt2-park", "order-calm"): {"order_threads": [one, one | {"main": False}]}})
    assert row(r, "compio-one", "order-calm")[14:16] == row(r, "rt2-park", "order-calm")[14:16] == NOT_SEEN
    assert row(r, "tokio-one", "order-calm")[14:16] == ["0", "0.02"]


def test_a_record_without_a_main_thread_is_an_error(tmp_path):
    refused(report(tmp_path, extra={("rt2-base", "order-calm"): {"order_threads": []}}), "main thread")


# ---- the first line names what it does not cover, and the hosts are set side by side ----

def test_the_first_line_names_every_row_with_a_note_or_without_a_figure(tmp_path):
    r = report(tmp_path, only=(*FEW, "smol-one"), failed={("host-0", "tokio-one", "order-calm", n): HUNG for n in (1, 2, 3)}, extra={
        ("host-1", "smol-one", "order-burst-64x10"): {"order_waiting_feeds_p50": 0}, ("host-0", "compio-one", "order-alone-10"): at_us((10, 20), (10, 140)),
        ("host-1", "rt2-park", "order-alone-200"): at_us((19, 20), (1, 140))})
    # a flood whose control has no figure has no ratio
    assert named(r) == ["tokio-one order-calm host-0", "smol-one order-burst-64x10 host-1", "compio-one order-alone-10 host-0", "compio-one order-burst-8x10 host-0", "rt2-park order-alone-200 host-1"]


def test_a_trial_that_never_ran_is_named_in_the_first_line(tmp_path):
    r = report(tmp_path, drop={("host-1", "compio-one")})
    assert named(r) == [f"compio-one {wl} host-1" for wl in WORKLOADS]


def both(r, trial, wl):
    return next(l for l in r.stdout.split("## Both hosts")[1].splitlines() if l.startswith(f"| {trial} | {wl} |")).split(" | ")[2:]


def test_a_verdict_that_differs_between_the_hosts_is_listed_as_such(tmp_path):
    r = report(tmp_path, {("host-0", "compio-one", "order-burst-64x10"): 300, ("compio-one", "order-burst-8x10"): 300},
               drop={("host-1", "tokio-one", "order-burst-8x10")}, extra={("host-1", "rt2-base", "order-burst-32x200"): {"order_from_sent_p99_ns": 300000}})
    assert both(r, "compio-one", "order-burst-64x10") == ["delay", "none", "hosts differ: delay on host-0, none on host-1 |"]
    assert both(r, "rt2-base", "order-burst-32x200")[2] == "hosts differ: none on host-0, delay on host-1 |"
    assert both(r, "compio-one", "order-burst-8x10") == ["delay", "delay", "delay |"] and both(r, "plain", "order-burst-8x10") == ["none", "none", "none |"]
    assert both(r, "tokio-one", "order-burst-8x10") == ["none", "no result", "no verdict |"]
    assert {f"{t} {wl} host-{h}" for t, wl in (("compio-one", "order-burst-64x10"), ("rt2-base", "order-burst-32x200")) for h in (0, 1)} < set(named(r))
    assert not any(n.startswith("compio-one order-burst-8x10") for n in named(r))


def test_the_ratio_against_8_feeds_stands_beside_the_verdict_and_changes_nothing(tmp_path):
    k = "rt2-base"
    r = report(tmp_path, {(k, "order-alone-10"): 25, (k, "order-burst-8x10"): 25}, {(k, "order-alone-200"): at_us((10, 20), (10, 140))})
    assert ratio(r, k, "order-burst-64x10").split(" | ")[4:] == ["4.00", "none |"]
    assert ratio(r, k, "order-burst-8x10").split(" | ")[4] == "the same" and ratio(r, k, "order-burst-32x200").split(" | ")[4:] == ["no result: TWO GROUPS", "none |"]


# ---- part A and the three predictions ----

def held(r):
    return {l[2:4]: l.split("): **")[1].split("**")[0] for l in r.stdout.splitlines() if l.startswith(("- P1 (", "- P2 (", "- P3 ("))}


def test_the_three_predictions_hold_on_a_run_as_they_say_it(tmp_path):
    r = report(tmp_path, only=(*FEW, "smol-one"), idle_on={})
    assert valid(r) and held(r) == {"P1": "held", "P2": "held", "P3": "held"}
    part = r.stdout.split("## Idle states on")[1]
    assert "| host-1 | rt2-park | order-calm | 20 | 0 | - | - | TWO GROUPS, 10 runs with p50 20.0 " in part and "| host-0 | plain | order-calm | 20 | 0 | 50.0 | 100.0 |  |" in part
    assert "tokio-one on host-0: C1E 0 against 0, C6 800 against 4" in part


def test_without_part_a_two_predictions_are_not_shown_and_the_rest_is_judged(tmp_path):
    r = report(tmp_path)
    assert valid(r) and held(r) == {"P1": "NOT SHOWN", "P2": "held", "P3": "NOT SHOWN"}


ONE = {"order_idle": idle(False)}   # one group


def test_p1_needs_five_of_the_six_on_each_host_and_plain_in_one_group(tmp_path):
    calm = lambda *trials, host="host-1": {(host, t, "order-calm"): ONE for t in trials}
    for name, on, want in (("five", calm("tokio-one"), "held"), ("four", calm("tokio-one", "rt2-park"), "not held"), ("plain", {("plain", "order-calm"): in_two_groups}, "not held")):
        (tmp_path / name).mkdir()
        assert held(report(tmp_path / name, idle_on=on))["P1"] == want, name


def test_p1_and_p3_are_not_shown_when_part_a_did_not_have_its_idle_states_on(tmp_path):
    states = {"off": idle(), "one off": idle(False) | {"2": idle()["2"]}, "none": {c: [] for c in "234"}, "not read": idle(False) | {"4": [s | {"off_end": None} for s in idle(False)["4"]]}}
    for name, s in states.items():
        (tmp_path / name).mkdir()
        r = report(tmp_path / name, idle_on={("host-1", "smol-one", "order-alone-10"): lambda r: {"order_idle": s if r == 9 else idle(False)}})
        assert valid(r) and held(r) == {"P1": "NOT SHOWN", "P2": "held", "P3": "NOT SHOWN"}, name


def test_p1_is_not_shown_when_a_cell_has_too_few_runs(tmp_path):
    lost = {("aws-idle-on", "host-0", "glommio-one", "order-calm", n): HUNG for n in (1, 2, 3)}
    r = report(tmp_path, idle_on={}, failed=lost)
    assert valid(r) and held(r)["P1"] == "NOT SHOWN" and "glommio-one on host-0: 17 of 20 RUNS" in r.stdout
    assert "With the idle states on, failed: 3." in r.stdout and "- hung: glommio-one, order-calm, run 2 on host-0: 7 orders did not arrive" in r.stdout


def test_p2_does_not_hold_as_soon_as_one_trial_is_in_two_groups(tmp_path):
    k = ("host-1", "compio-one", "order-calm")
    r = report(tmp_path, extra={k: at_us((18, 20), (2, 140))}, drop={("host-0", "tokio-one", "order-calm")})
    assert valid(r) and held(r)["P2"] == "not held"
    (tmp_path / "few").mkdir()
    assert held(report(tmp_path / "few", drop={k}))["P2"] == "NOT SHOWN"
    (tmp_path / "on").mkdir()
    r = report(tmp_path / "on", extra={k: at_us((10, 20), (10, 140))}, files={("host-0", "order-tune.txt"): None}, idle_on={})
    assert held(r) == {"P1": "held", "P2": "NOT SHOWN", "P3": "held"}, "nobody knows that the states were off"


def test_p3_needs_a_deeper_state_ten_times_as_often_in_the_slower_group_of_every_trial(tmp_path):
    def entered(fast, slow, name="C6"):
        return lambda r: in_two_groups(r) | {"order_idle": idle(False, **{"C1": 5000 if r % 2 else 1, name: slow if r % 2 else fast})}
    for name, fields, want in (("ten", entered(4, 40), "held"), ("nine", entered(4, 39), "not held"), ("from none", entered(0, 1), "held"), ("none", entered(0, 0), "not held"),
                               ("C1E", entered(3, 30, "C1E"), "held"), ("faster", entered(40, 4), "not held")):
        (tmp_path / name).mkdir()
        r = report(tmp_path / name, idle_on={("host-1", "monoio-one", "order-calm"): fields})
        assert held(r) == {"P1": "held", "P2": "held", "P3": want}, name
    (tmp_path / "one group").mkdir()
    assert held(report(tmp_path / "one group", idle_on={("host-1", t, "order-calm"): ONE for t in SLEEP})) == {"P1": "not held", "P2": "held", "P3": "NOT SHOWN"}


def test_p999_is_said_to_be_undecided(tmp_path):
    assert "p99.9 is not decided" in report(tmp_path, hosts=("host-0",), only=("plain",)).stdout


# ---- runs that failed or hung: counted and named, never dropped or run again without a word ----

HUNG = ("", "order-burst: glommio order-burst-8x10: 7 orders did not arrive\n")


def test_a_run_that_hangs_is_counted_in_the_table_and_named_with_its_reason(tmp_path):
    wl = "order-burst-8x10"
    r = report(tmp_path, only=(*FEW, "glommio-latency"), failed={
        ("host-1", "glommio-latency", wl, 3): HUNG,
        ("host-1", "glommio-latency", wl, 9): (" (stopped after 66s)", ""),
        ("host-0", "glommio-latency", "order-alone-10", 4): ("", "order-burst: glommio order-alone-10: the program did not read its feeds to the end\n"),
        ("host-0", "compio-one", "order-calm", 5): ("", "order-burst: feed 3: message 7 is not the one that was sent\n")})
    assert valid(r)
    assert r.stdout.splitlines()[2] == "Failed runs: 4, of these hung: 3. Each one is named at the end of this page."
    assert row(r, "glommio-latency", wl, "host-1")[1:4] == ["18", "2", "2"] and row(r, "glommio-latency", wl)[1:4] == ["20", "0", "0"]
    assert row(r, "compio-one", "order-calm")[1:4] == ["19", "1", "0"], "a failed run that did not hang"
    end = r.stdout.split("## Failed runs")[1]
    assert "| host-1 | glommio-latency | order-burst-8x10 | 3 | hung | 7 orders did not arrive |" in end
    assert "| host-1 | glommio-latency | order-burst-8x10 | 9 | hung | stopped after 66s |" in end
    assert "| host-0 | glommio-latency | order-alone-10 | 4 | hung | the program did not read its feeds to the end |" in end
    assert "| host-0 | compio-one | order-calm | 5 | failed | feed 3: message 7 is not the one that was sent |" in end


def test_a_run_that_had_to_be_killed_is_hung_too(tmp_path):
    # knob_sweep.sh writes this when a run does not even end at the first signal.
    r = report(tmp_path, failed={("host-1", "compio-one", "order-calm", 2): (" (killed: over 71s, or out of memory)", "")})
    assert "Failed runs: 1, of these hung: 1." in r.stdout
    assert "| host-1 | compio-one | order-calm | 2 | hung | killed: over 71s, or out of memory |" in r.stdout


def test_without_a_failed_run_the_page_says_that_too(tmp_path):
    assert "Failed runs: 0, of these hung: 0." in report(tmp_path).stdout


def test_more_than_two_hung_runs_leave_the_trial_without_a_figure_and_say_so(tmp_path):
    r = report(tmp_path, only=(*FEW, "glommio-latency"), failed={("host-0", "glommio-latency", "order-burst-64x10", n): HUNG for n in (1, 2, 3)})
    assert valid(r)
    assert "| glommio-latency | order-burst-64x10 | no result: 17 of 20 RUNS |" in r.stdout


def test_a_trial_of_which_every_run_hung_still_has_its_count(tmp_path):
    r = report(tmp_path, only=(*FEW, "glommio-latency"), failed={("host-0", "glommio-latency", "order-calm", n): HUNG for n in range(1, 21)})
    assert row(r, "glommio-latency", "order-calm")[1:4] == ["0", "20", "20"]


def test_the_ratio_says_which_runs_it_does_not_have(tmp_path):
    wl, wrong = "order-burst-8x10", ("", "order-burst: feed 3: message 7 is not the one that was sent\n")
    r = report(tmp_path, only=(*FEW, "glommio-latency"), failed={
        **{("host-0", "glommio-latency", wl, n): HUNG for n in (1, 2)}, ("host-0", "glommio-latency", "order-alone-32x200", 3): wrong,
        ("host-0", "compio-one", wl, 4): wrong, ("host-0", "compio-one", "order-alone-10", 5): HUNG,
        **{("host-0", "rt2-park", wl, n): HUNG for n in (6, 7, 8)}}, drop={("host-0", "compio-one", wl, 9), ("host-0", "tokio-one", "order-alone-10", 1)})
    assert valid(r)
    last = lambda t, w, h="host-0": ratio(r, t, w, h).split(" | ")[-1]
    assert last("glommio-latency", wl) == "none, 2 hung |"
    assert last("glommio-latency", "order-burst-32x200") == "none, 1 failed in the control |"
    assert last("compio-one", wl) == "none, 1 failed, 1 missing, 1 hung in the control |"
    assert last("tokio-one", wl) == "none, 1 missing in the control |"
    assert last("rt2-park", wl) == "3 hung |", "a trial without a figure too"
    # nothing lost there: another workload, and the other host
    assert last("glommio-latency", "order-burst-64x10") == last("glommio-latency", wl, "host-1") == "none |"


def test_a_run_that_is_neither_there_nor_failed_is_named_as_missing(tmp_path):
    r = report(tmp_path, drop={("host-1", "rt2-park", "order-calm", 6)})
    assert "| host-1 | rt2-park | order-calm | 6 | missing | no record and no line in status.txt |" in r.stdout
    assert "Failed runs: 0, of these hung: 0. Missing without a word: 1." in r.stdout


def test_a_failed_run_that_was_run_again_is_an_error(tmp_path):
    report(tmp_path)
    (tmp_path / "host-1/results/order-burst/status.txt").write_text("FAILED plain/order-calm/rep4\n")
    r = table([str(tmp_path / h / "results/order-burst/index.csv") for h in ("host-0", "host-1")], tmp_path / "trials")
    assert r.returncode != 0 and "failed and is there too" in r.stderr and not r.stdout


# ---- the first stage: plain and plain-held alone; the rest runs only if plain is within its limit ----

FIRST = ("plain", "plain-held")


def stage(tmp_path, *a, **k):
    """What a host prints after its first stage. It has one index, in a folder without a host's name."""
    report(tmp_path, *a, hosts=("b",), only=FIRST, **k)
    r = subprocess.run([sys.executable, os.path.join(ROOT, "scripts/order_burst_table.py"), str(tmp_path / "b/results/order-burst/index.csv"), "--first-stage"], capture_output=True, text=True)
    assert r.returncode == 0 and r.stdout.count("\n") == 1, r.stderr
    return r.stdout.strip()


def test_the_rest_runs_when_plain_is_within_its_limit_in_every_flood(tmp_path):
    assert stage(tmp_path).startswith("go on: plain ")


def test_the_run_stops_when_plain_is_above_its_limit_in_any_flood_or_may_be(tmp_path):
    for wl in FLOODS:
        (tmp_path / wl).mkdir()
        assert stage(tmp_path / wl, {("plain", wl): 160}).startswith("stop: NONE: plain should be 'none' and is 'delay'")
    (tmp_path / "open").mkdir()
    got = stage(tmp_path / "open", extra={("plain", "order-burst-64x10"): lambda r: {"order_from_sent_p99_ns": 100000 if r % 2 else 200000}})
    assert got.startswith("stop: NONE: plain should be 'none' and is 'open'") and got.count("order-burst-64x10") == 1


def test_a_good_host_is_not_stopped_while_the_last_part_has_not_started(tmp_path):
    """As a host is at its first stage: parts A and B are there with their orders, and part C has neither an order file nor a row."""
    got = stage(tmp_path, idle_on={}, files={("b", "order-aws-seed1-rest.txt"): None})
    assert got.startswith("go on: plain "), got
    there = tmp_path / "b/results/order-burst"
    assert not (there / "order-aws-seed1-rest.txt").exists() and ",aws-idle-on," in (there / "index.csv").read_text()


def test_the_run_stops_when_plain_had_no_queue_in_a_flood(tmp_path):
    for name in ("s", "page", "late"):
        (tmp_path / name).mkdir()
    none = {("plain", "order-burst-64x10"): {"order_waiting_feeds_p50": 0}}
    assert stage(tmp_path / "s", extra=none) == "stop: NONE: plain had no queue on one host, order-burst-64x10"
    # the page of such a run says that too, and not that the trials of part C are missing
    r = report(tmp_path / "page", extra=none, only=FIRST, files={(h, f"order-aws-seed{n}-rest.txt"): None for n, h in enumerate(("host-0", "host-1"), 1)})
    assert result(r) == "NONE: plain had no queue on host-0, order-burst-64x10"
    # a control has no queue, and a plain without a figure is named for that
    late = {("plain", "order-burst-64x10"): {"order_waiting_feeds_p50": 0, "order_send_lag_p99_ns": 60000}}
    assert stage(tmp_path / "late", extra=late).endswith("order-burst-64x10: SENT LATE")


@pytest.mark.parametrize("wl", ["order-alone-64x10", "order-alone-10", "order-burst-8x10"])   # the control of that flood, another control, another flood
def test_a_missing_figure_of_plain_is_named_before_its_missing_queue_on_the_page_too(tmp_path, wl):
    for name in ("s", "page"):
        (tmp_path / name).mkdir()
    fields = {("plain", "order-burst-64x10"): {"order_waiting_feeds_p50": 0}, ("plain", wl): {"order_send_lag_p99_ns": 60000}}
    assert stage(tmp_path / "s", extra=fields) == f"stop: NO RESULT: plain on one host, {wl}: SENT LATE"
    assert result(report(tmp_path / "page", extra=fields)) == f"NO RESULT: plain on host-0, {wl}: SENT LATE"


def test_a_missing_figure_of_plain_on_one_host_does_not_hide_its_missing_queue_on_the_other(tmp_path):
    r = report(tmp_path, extra={("host-0", "plain", "order-alone-64x10"): {"order_send_lag_p99_ns": 60000}, ("host-1", "plain", "order-burst-64x10"): {"order_waiting_feeds_p50": 0}})
    assert result(r) == "NONE: plain had no queue on host-1, order-burst-64x10"


def test_just_under_the_limit_goes_on(tmp_path):
    assert stage(tmp_path, {("plain", "order-burst-64x10"): 145}).startswith("go on: ")


def test_a_plain_without_a_figure_has_not_kept_its_limit(tmp_path):
    for name, k, why in (("late", {"extra": {("plain", "order-burst-64x10"): {"order_send_lag_p99_ns": 60000}}}, "order-burst-64x10: SENT LATE"),
                         ("few", {"drop": {("b", "plain", "order-alone-64x10", r) for r in (1, 2, 3)}}, "order-alone-64x10: 17 of 20 RUNS"),
                         ("none", {"drop": {("b", "plain")}}, "order-alone-10: 0 of 20 RUNS")):
        (tmp_path / name).mkdir()
        got = stage(tmp_path / name, **k)
        assert got.startswith("stop: NO RESULT: plain ") and got.endswith(why), got


def test_only_plain_can_stop_the_run(tmp_path):
    assert stage(tmp_path, {("plain-held", wl): 100 for wl in FLOODS}).startswith("go on: ")


def test_a_run_that_stopped_after_the_first_stage_is_none_with_both_hosts_or_one(tmp_path):
    slow = {("host-0", "plain", "order-burst-64x10"): 160}
    for hosts in (("host-0", "host-1"), ("host-0",)):
        (tmp_path / str(len(hosts))).mkdir()
        got = result(report(tmp_path / str(len(hosts)), slow, hosts=hosts, only=FIRST))
        assert got.startswith("NONE: plain should be 'none' and is 'delay' on host-0, order-burst-64x10")


def test_the_first_stage_and_the_page_judge_plain_with_the_same_numbers(tmp_path):
    # An interval near the limit: another seed for the page could turn "go on" into NONE.
    r = report(tmp_path, extra={("plain", "order-burst-64x10"): lambda r: {"order_from_sent_p99_ns": 130000 + 1500 * r}})
    at = [ratio(r, "plain", "order-burst-64x10", h).split(" | ")[3] for h in ("host-0", "host-1")]
    (tmp_path / "s").mkdir()
    assert at[0] == at[1] and at[0] in stage(tmp_path / "s", extra={("plain", "order-burst-64x10"): lambda r: {"order_from_sent_p99_ns": 130000 + 1500 * r}})

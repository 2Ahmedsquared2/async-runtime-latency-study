"""scripts/one_launch.py: whether the env.txt files of the hosts name one launch, one commit and a host each."""
import os
import sys
import time
import tracemalloc

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import one_launch

SOUND = [{"sha": "a" * 40, "host_index": "0", "run_id": "run-1"}, {"sha": "a" * 40, "host_index": "1", "run_id": "run-1"}]
ODD = ["\r", "\v", "\f", "\x1c", "\x1d", "\x1e", "\x85", "\u2028", "\u2029"]   # where Python ends a line, and an env.txt does not


def hosts(tmp_path, *envs):
    """{host 0: env.txt, ...}. An env is a dict, the text of the file, or None for a host without that file."""
    out = {}
    for i, env in enumerate(envs):
        d = tmp_path / f"h{i}"
        d.mkdir()
        out[f"host {i}"] = str(d / "env.txt")
        if env is not None:
            text = env if isinstance(env, str) else "".join(f"{k}={v}\n" for k, v in env.items()) + "rustc 1.88.0\n6.18\ncpu1 governor=none idle_off=none\n"
            (d / "env.txt").write_text(text)
    return out


def test_two_hosts_of_one_launch(tmp_path):
    assert one_launch.compare(hosts(tmp_path, *SOUND)) == ([], [])


@pytest.mark.parametrize("change, says", [
    ({"run_id": "run-2"}, "the hosts are of 2 launches (run_id): run-1, run-2"),
    ({"sha": "b" * 40}, f"the hosts are of 2 commits (sha): {'a' * 40}, {'b' * 40}"),
    ({"host_index": "0"}, "host 0 and host 1 have the same host_index 0")])
def test_what_does_not_belong_together_is_wrong(tmp_path, change, says):
    assert one_launch.compare(hosts(tmp_path, SOUND[0], SOUND[1] | change)) == ([says], [])


def test_the_third_host_is_compared_too(tmp_path):
    third = SOUND[1] | {"sha": "b" * 40}
    assert one_launch.compare(hosts(tmp_path, *SOUND, third))[0] == [
        f"the hosts are of 2 commits (sha): {'a' * 40}, {'b' * 40}", "host 1 and host 2 have the same host_index 1"]


@pytest.mark.parametrize("key", ["run_id", "sha", "host_index"])
def test_two_values_in_one_file_are_wrong(tmp_path, key):
    text = "".join(f"{k}={v}\n" for k, v in SOUND[1].items())
    assert one_launch.compare(hosts(tmp_path, SOUND[0], text + f"{key}=7\n"))[0] == [f"the env.txt of host 1 has 2 values of {key}: {SOUND[1][key]}, 7"]


@pytest.mark.parametrize("line", [" sha={}", "\tsha={}", "sha ={}", "sha= {}", "sha={}-dirty"])
def test_a_second_commit_with_spaces_or_dirty_is_seen(tmp_path, line):
    """Only a damaged or edited file has such a line, and it must not pass as one commit."""
    text = "".join(f"{k}={v}\n" for k, v in SOUND[1].items())
    wrong, _ = one_launch.compare(hosts(tmp_path, SOUND[0], text + line.format("b" * 40) + "\n"))
    assert len(wrong) == 1 and wrong[0].startswith(f"the env.txt of host 1 has 2 values of sha: {'a' * 40}, {'b' * 40}"), wrong


def test_two_values_in_the_file_of_a_single_host_are_wrong(tmp_path):
    assert one_launch.compare(hosts(tmp_path, "sha=a\nsha=b\n")) == (["the env.txt of host 0 has 2 values of sha: a, b"], [])


def test_a_value_is_shown_without_control_characters_and_cut(tmp_path):
    """It goes to the terminal of the person who scores the run."""
    (wrong,), _ = one_launch.compare(hosts(tmp_path, f"sha=\x1b[2J\nsha={'z' * 5000}\n"))
    assert wrong == f"the env.txt of host 0 has 2 values of sha: \\x1b[2J, {'z' * 80}"
    (tmp_path / "two").mkdir()
    (wrong,), _ = one_launch.compare(hosts(tmp_path / "two", SOUND[0], SOUND[1] | {"run_id": "\x1b[2J" + "z" * 5000}))
    assert wrong == f"the hosts are of 2 launches (run_id): run-1, \\x1b[2J{'z' * 73}"
    (tmp_path / "same").mkdir()
    (wrong,), _ = one_launch.compare(hosts(tmp_path / "same", *[env | {"host_index": "\x1b[2J"} for env in SOUND]))
    assert wrong == "host 0 and host 1 have the same host_index \\x1b[2J"


@pytest.mark.parametrize("before", ["\ufeff", "\f", "\r", "\u00a0", "\x1c", " ", "\t"])
def test_a_second_value_behind_an_odd_character_counts(tmp_path, before):
    assert one_launch.compare(hosts(tmp_path, f"sha=a\n{before}sha=b\n"))[0] == ["the env.txt of host 0 has 2 values of sha: a, b"]


@pytest.mark.parametrize("odd", ODD)
def test_what_follows_an_odd_line_break_belongs_to_the_value(tmp_path, odd):
    """Python ends a line at each of these, and what came after it, such as -dirty, was lost. Both hosts have it here, so comparing them shows nothing."""
    wrong, _ = one_launch.compare(hosts(tmp_path, *[env | {"sha": f"{'a' * 40}{odd}-dirty"} for env in SOUND]))
    assert [w.split(": ")[0] for w in wrong] == ["the env.txt of host 0 has 2 values of sha", "the env.txt of host 1 has 2 values of sha"]
    assert all("-dirty" in w for w in wrong), wrong


@pytest.mark.parametrize("behind", ODD)
@pytest.mark.parametrize("before", ODD)
def test_an_odd_line_break_on_both_sides_hides_nothing(tmp_path, before, behind):
    """The key does not begin the line here, and what follows the commit still belongs to it."""
    wrong, _ = one_launch.compare(hosts(tmp_path, f"x{before}sha={'a' * 40}{behind}-dirty\n"))
    assert len(wrong) == 1 and wrong[0].startswith("the env.txt of host 0 has 2 values of sha: ") and "-dirty" in wrong[0], wrong


def test_the_value_goes_on_to_the_end_of_the_line():
    assert one_launch.values("x\rsha=a\r\v-dirty\rhost_index=0\nsha=b\n", "sha") == ["a\r\v-dirty\rhost_index=0", "a", "b"]


def test_a_line_is_read_until_it_has_two_different_values():
    """More of them would say nothing new, and each is as long as the rest of the line."""
    assert one_launch.values("sha=\rsha=a\rsha=b\rsha=c\nsha=d\n", "sha") == ["\rsha=a\rsha=b\rsha=c", "", "a\rsha=b\rsha=c", "a", "d"]


def test_the_key_and_its_equals_sign_can_be_on_two_sides_of_an_odd_break():
    assert one_launch.values("x\rsha\r \r=a\rb\n", "sha") == ["a\rb"]
    assert one_launch.values("sha\rx\r=a\n", "sha") == []


def test_a_long_line_takes_little_memory():
    text = "sha=x\r" * 10_000   # 60 KB
    tracemalloc.start()
    try:
        assert len(one_launch.values(text, "sha")) == 2
        assert tracemalloc.get_traced_memory()[1] < 5_000_000
    finally:
        tracemalloc.stop()


@pytest.mark.parametrize("piece", ["x=1\r", "\r", "sha\r"])
def test_the_time_does_not_grow_with_the_square_of_the_breaks(piece):
    text, start = piece * 400_000 + "=", time.process_time()
    one_launch.values(text, "sha")
    assert time.process_time() - start < 5


def test_windows_line_ends_are_no_second_value(tmp_path):
    text = ["".join(f"{k}={v}\r\n" for k, v in env.items()) for env in SOUND]
    assert one_launch.compare(hosts(tmp_path, *text)) == ([], [])


def test_the_same_line_twice_is_one_value(tmp_path):
    assert one_launch.compare(hosts(tmp_path, SOUND[0], "".join(f"{k}={v}\n" for k, v in SOUND[1].items()) * 2)) == ([], [])


@pytest.mark.parametrize("key", ["run_id", "sha", "host_index"])
@pytest.mark.parametrize("empty", [False, True])
def test_a_missing_key_is_not_checked(tmp_path, key, empty):
    env = {k: v for k, v in SOUND[1].items() if k != key} | ({key: ""} if empty else {})
    assert one_launch.compare(hosts(tmp_path, SOUND[0], env)) == ([], [f"the env.txt of host 1 has no {key}"])


def test_older_files_without_a_run_id_are_still_compared_by_commit_and_host(tmp_path):
    old = [{k: v for k, v in env.items() if k != "run_id"} for env in SOUND]
    none = ["the env.txt of host 0 has no run_id", "the env.txt of host 1 has no run_id"]
    assert one_launch.compare(hosts(tmp_path, *old)) == ([], none)
    (tmp_path / "again").mkdir()
    wrong, open_ = one_launch.compare(hosts(tmp_path / "again", old[0], old[0] | {"sha": "b" * 40}))
    assert len(wrong) == 2 and open_ == none


def test_no_file_is_not_checked(tmp_path):
    assert one_launch.compare(hosts(tmp_path, SOUND[0], None)) == ([], ["host 1 has no env.txt that can be read"])
    assert one_launch.compare({"host 0": None, "host 1": None})[0] == []


def test_a_file_that_is_no_text_is_not_checked(tmp_path):
    found = hosts(tmp_path, *SOUND)
    with open(found["host 1"], "wb") as f:
        f.write(b"\xff\xfe\n")
    assert one_launch.compare(found) == ([], ["host 1 has no env.txt that can be read"])


def test_one_file_for_two_hosts_is_not_checked(tmp_path):
    """Two host files in one folder: the env.txt can be that of either."""
    path = hosts(tmp_path, SOUND[0])["host 0"]
    (tmp_path / "link").symlink_to(tmp_path / "h0")
    for other in (path, str(tmp_path / "link" / "env.txt")):
        assert one_launch.compare({"host 0": path, "host 1": other}) == ([], ["host 0 and host 1 have the same env.txt file"])


def test_the_note_is_one_line_and_empty_when_all_was_checked():
    assert one_launch.note([]) == ""
    assert one_launch.note(["a", "b"]) == "Not checked in full, whether the hosts are of one launch and commit: a; b."

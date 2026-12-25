"""scripts/ci/check_timing_split.py: a load-sensitive test is skipped by the blocking pieces only if the piece `timing` runs it."""
import os, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHECK = os.path.join(ROOT, "scripts", "ci", "check_timing_split.py")

RUST = """
#[test]
fn quick() {}

#[cfg(target_os = "linux")]
#[test]
#[allow(clippy::unwrap_used, reason = "a test")]
// a comment
fn slow_clock() {}

#[test] fn on_one_line() {}

fn helper() {}
"""
LIST = "knobs slow_clock # parks are counted\n"
HARNESS = "+ cargo test --release --locked --no-fail-fast -- --skip slow_clock"
TIMING = "+ cargo test --release --locked --test knobs -- --test-threads 1 --exact slow_clock"


def check(tmp_path, listed=LIST, rust=RUST, other="#[test]\nfn other() {}\n", src="", **pieces):
    """A made-up repo whose piece.sh prints the given commands; returns (exit code, output)."""
    pieces = {"harness": HARNESS, "timing": TIMING, "shell": "+ bash tests/sh/x.sh", **pieces}
    for d in ("scripts/ci", "tests", "src"):
        (tmp_path / d).mkdir(parents=True, exist_ok=True)
    (tmp_path / "tests" / "knobs.rs").write_text(rust)
    (tmp_path / "tests" / "other.rs").write_text(other)
    (tmp_path / "src" / "lib.rs").write_text(src)
    (tmp_path / "scripts" / "ci" / "timing-tests.txt").write_text(listed)
    cases = "".join(f"  '--show {n}') cat <<'E'\npiece {n}: made up\n{c}\nE\n  ;;\n" for n, c in pieces.items() if c is not None)
    names = "\\n".join(pieces)
    (tmp_path / "scripts" / "ci" / "piece.sh").write_text(
        f"case \"$*\" in\n  --list) printf '{names}\\n' ;;\n{cases}  *) echo 'broken piece' >&2; exit 1 ;;\nesac\n")
    r = subprocess.run([sys.executable, CHECK, str(tmp_path)], capture_output=True, text=True)
    return r.returncode, r.stdout + r.stderr


def test_a_good_split_passes(tmp_path):
    rc, out = check(tmp_path)
    assert rc == 0, out
    assert "1 timing test" in out


def test_a_listed_name_that_is_no_test_fails(tmp_path):
    for name in ("gone", "helper"):
        rc, out = check(tmp_path, listed=f"knobs {name} # why\n", harness=HARNESS.replace("slow_clock", name), timing=TIMING.replace("slow_clock", name))
        assert rc == 1 and f"knobs {name}: no such test" in out, out


def test_a_test_that_exists_only_in_another_target_fails(tmp_path):
    rc, out = check(tmp_path, listed="other slow_clock # why\n")
    assert rc == 1 and "other slow_clock: no such test" in out, out


def test_a_target_that_does_not_exist_fails(tmp_path):
    rc, out = check(tmp_path, listed="nowhere slow_clock # why\n")
    assert rc == 1 and "tests/nowhere.rs" in out, out


def test_an_ignored_test_fails_because_timing_would_not_run_it(tmp_path):
    rc, out = check(tmp_path, rust=RUST.replace("#[allow(clippy::unwrap_used, reason = \"a test\")]", "#[ignore]"))
    assert rc == 1 and "slow_clock" in out and "#[ignore]" in out, out


def test_ignore_above_the_test_attribute_fails_too(tmp_path):
    for attrs in ("#[ignore]\n#[test]\n", "#[ignore = \"slow\"]\n// why\n#[test]\n", "#[test]\n#[cfg_attr(target_os = \"linux\", ignore)]\n"):
        rc, out = check(tmp_path, rust=f"#[test]\nfn quick() {{}}\n\n{attrs}fn slow_clock() {{}}\n")
        assert rc == 1 and "slow_clock" in out and "ignore" in out, (attrs, out)
    fine = "#[ignore]\n#[test]\nfn quick() {}\n\n#[cfg_attr(miri, ignore)] // ignore\n#[test]\nfn slow_clock() {}\n"
    rc, out = check(tmp_path, rust=fine)
    assert rc == 0, out


def test_the_same_name_in_a_source_file_of_the_same_name_fails(tmp_path):
    (tmp_path / "src").mkdir()
    (tmp_path / "src" / "knobs.rs").write_text("#[test]\nfn slow_clock() {}\n")
    rc, out = check(tmp_path)
    assert rc == 1 and "src/knobs.rs" in out, out


def test_a_name_inside_another_test_s_name_fails(tmp_path):
    longer = "#[test]\nfn a_slow_clock_too() {}\n"
    rc, out = check(tmp_path, rust=RUST + longer)
    assert rc == 1 and "a_slow_clock_too" in out, out
    # the harness runs every target, so the name reaches tests of other targets and of the library
    rc, out = check(tmp_path, other=longer)
    assert rc == 1 and "a_slow_clock_too" in out, out
    rc, out = check(tmp_path, src="mod x {\n    #[test]\n    fn a_slow_clock_too() {}\n}\n")
    assert rc == 1 and "a_slow_clock_too" in out, out


def test_a_name_inside_a_module_s_name_fails(tmp_path):
    rc, out = check(tmp_path, src="#[cfg(test)]\nmod slow_clock_tests {\n    #[test]\n    fn fine() {}\n}\n")
    assert rc == 1 and "slow_clock_tests" in out, out


def test_the_same_name_in_another_target_fails(tmp_path):
    rc, out = check(tmp_path, other="#[test]\nfn slow_clock() {}\n")
    assert rc == 1 and "tests/other.rs" in out, out


def test_a_name_of_a_target_the_piece_does_not_build_is_no_matter(tmp_path):
    only = "+ cargo test --release --locked --test knobs -- --skip slow_clock"
    rc, out = check(tmp_path, other="#[test]\nfn a_slow_clock_too() {}\n", harness=only)
    assert rc == 0, out


def test_doc_tests_build_no_listed_test(tmp_path):
    rc, out = check(tmp_path, i="+ cargo test --release --locked --features x --doc")
    assert rc == 0, out
    # after `--` the word is a filter, and the command still builds every target
    rc, out = check(tmp_path, i="+ cargo test --release --locked -- --doc")
    assert rc == 1 and "piece i" in out and "slow_clock" in out, out


def test_a_skip_that_timing_does_not_run_fails(tmp_path):
    rc, out = check(tmp_path, harness=HARNESS + " --skip quick")
    assert rc == 1 and "harness" in out and "quick" in out, out
    rc, out = check(tmp_path, b="+ cargo test --locked --lib -- --skip=quick")
    assert rc == 1 and "piece b" in out and "quick" in out, out


def test_a_listed_test_that_timing_leaves_out_fails(tmp_path):
    two = LIST + "knobs quick # why\n"
    rc, out = check(tmp_path, listed=two, harness=HARNESS + " --skip quick")
    assert rc == 1 and "timing does not run knobs quick" in out, out


def test_timing_without_exact_fails(tmp_path):
    rc, out = check(tmp_path, timing=TIMING.replace("--exact ", ""))
    assert rc == 1 and "--exact" in out, out


def test_a_blocking_piece_that_builds_the_target_without_the_skip_fails(tmp_path):
    rc, out = check(tmp_path, b="+ cargo test --release --locked --test knobs")
    assert rc == 1 and "piece b" in out and "slow_clock" in out, out


def test_bad_lines_fail(tmp_path):
    for line in ("knobs slow_clock\n", "knobs slow_clock #  \n", "slow_clock # why\n", "knobs slow-clock # why\n", LIST + LIST, "", "# only a comment\n"):
        rc, out = check(tmp_path, listed=line)
        assert rc == 1 and "timing-tests.txt" in out, (line, out)


def test_a_piece_that_cannot_be_shown_fails(tmp_path):
    rc, out = check(tmp_path, shell=None)
    assert rc == 1 and "broken piece" in out, out


def test_this_repository_s_split_is_right():
    r = subprocess.run([sys.executable, CHECK], capture_output=True, text=True)
    assert r.returncode == 0, r.stdout + r.stderr
    assert "5 timing tests" in r.stdout


def test_this_repository_s_check_sees_a_renamed_test(tmp_path):
    """The real scripts and tests, with one listed test renamed."""
    # what the pieces need, from their own table; Cargo.toml is where they look up a feature
    table = subprocess.run(["bash", os.path.join(ROOT, "scripts", "ci", "piece.sh"), "--table"], capture_output=True, text=True, check=True)
    paths = [line.split()[2] for line in table.stdout.splitlines()]
    for top in sorted({p.split("/")[0] for p in paths if not p.startswith("feature:")} | {"Cargo.toml"}):
        source = os.path.join(ROOT, top)
        if os.path.isdir(source):
            shutil.copytree(source, tmp_path / top)
        else:
            shutil.copy(source, tmp_path)
    f = tmp_path / "tests" / "w2_knobs.rs"
    f.write_text(f.read_text().replace("fn spinner_stops()", "fn spinner_ends()"))
    r = subprocess.run([sys.executable, CHECK, str(tmp_path)], capture_output=True, text=True)
    assert r.returncode == 1 and "w2_knobs spinner_stops: no such test" in r.stdout + r.stderr, r.stdout + r.stderr

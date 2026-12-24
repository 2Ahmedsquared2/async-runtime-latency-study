#!/usr/bin/env python3
"""Fail when a test could be left out of every CI job: check scripts/ci/timing-tests.txt against the pieces.

A line of the list is `<test target> <test name> # reason`. The blocking pieces skip these tests, the piece `timing` runs them.
Fails if a listed name is no test in its target or is ignored there; if its --skip would also take another test out of a
piece (libtest skips by substring); if a blocking piece skips a test that `timing` does not run, or builds a listed test
without skipping it. The commands come from `piece.sh --list` and `piece.sh --show`. Usage: check_timing_split.py [REPO]
"""

from __future__ import annotations

import re
import shlex
import subprocess
import sys
from pathlib import Path

LINE = re.compile(r"(\w+)\s+(\w+)\s+#\s*\S.*")
# a function with the attributes and comments above it
FUNCTION = re.compile(r"((?:#\[(?:[^\[\]]|\[[^\]]*\])*\]\s*|//[^\n]*\n\s*)+)(?:pub\s+)?(?:async\s+)?fn\s+(\w+)")
MODULE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)", re.MULTILINE)


def tests_in(text: str) -> dict[str, bool]:
    """The #[test] functions of a file: name, and whether it is ignored (outside Miri)."""
    out = {}
    for m in FUNCTION.finditer(text):
        attributes = re.sub(r"//[^\n]*", "", m[1])
        if "#[test]" in attributes:
            out[m[2]] = bool(re.search(r"#\[ignore\b|#\[cfg_attr\((?!\s*miri\s*,)[^\]]*\bignore\b", attributes))
    return out


class Split:
    def __init__(self, root: Path) -> None:
        self.root, self.errors = root, []
        self.listed = self.read_list()
        self.pieces = {name: self.commands(name) for name in self.piece_sh("--list").split()}

    def read_list(self) -> list[tuple[str, str]]:
        out = []
        for n, line in enumerate((self.root / "scripts/ci/timing-tests.txt").read_text().splitlines(), 1):
            if not line.strip() or line.startswith("#"):
                continue
            m = LINE.fullmatch(line.strip())
            if not m:
                self.errors.append(f"timing-tests.txt:{n}: not `<test target> <test name> # reason`")
            elif m.groups() in out:
                self.errors.append(f"timing-tests.txt:{n}: {m[1]} {m[2]} is listed twice")
            else:
                out.append((m[1], m[2]))
        if not out:
            self.errors.append("timing-tests.txt: no test is listed")
        return out

    def piece_sh(self, *args: str) -> str:
        r = subprocess.run(["bash", str(self.root / "scripts/ci/piece.sh"), *args], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"piece.sh {' '.join(args)} failed: {r.stdout}{r.stderr}")
        return r.stdout

    def commands(self, piece: str) -> list[list[str]]:
        """The `cargo ... test` commands of a piece, as lists of words."""
        lines = [shlex.split(x[2:]) for x in self.piece_sh("--show", piece).splitlines() if x.startswith("+ ")]
        return [words for words in lines if "cargo" in words and "test" in words]

    def sources(self, words: list[str]) -> list[Path]:
        """The files whose tests a cargo command builds."""
        cargo = words[: words.index("--")] if "--" in words else words
        if "--doc" in cargo:  # cargo takes no other target beside it
            return []
        files = [self.root / "tests" / f"{t}.rs" for t in values(cargo, "--test")]
        src = sorted((self.root / "src").rglob("*.rs"))
        if "--lib" in cargo:
            files += src
        return files or src + sorted((self.root / "tests").rglob("*.rs"))

    def check(self) -> None:
        for target, name in self.listed:
            path = self.root / "tests" / f"{target}.rs"
            if not path.is_file():
                self.errors.append(f"{target} {name}: there is no tests/{target}.rs")
                continue
            found = tests_in(path.read_text())
            if name not in found:
                self.errors.append(f"{target} {name}: no such test in tests/{target}.rs")
            elif found[name]:
                self.errors.append(f"{target} {name}: has #[ignore], so timing would not run it")
        timed = set()
        for words in self.pieces.get("timing", []):
            if "--exact" not in words or "--" not in words:
                self.errors.append("timing: a command without --exact also runs tests that are not listed")
                continue
            after = words[words.index("--") + 1 :]
            names = [w for i, w in enumerate(after) if not w.startswith("-") and after[i - 1] != "--test-threads"]
            timed |= {(t, n) for t in values(words, "--test") for n in names}
        for target, name in sorted(set(self.listed) - timed):
            self.errors.append(f"timing does not run {target} {name}")
        for target, name in sorted(timed - set(self.listed)):
            self.errors.append(f"timing runs {target} {name}, which is not listed")
        for piece, commands in self.pieces.items():
            for words in commands if piece != "timing" else []:
                self.check_skips(piece, words, timed)

    def check_skips(self, piece: str, words: list[str], timed: set[tuple[str, str]]) -> None:
        skips, files = values(words, "--skip"), self.sources(words)
        for target, name in self.listed:
            if self.root / "tests" / f"{target}.rs" in files and name not in skips:
                self.errors.append(f"piece {piece} runs {target} {name}, a timing test, without --skip {name}")
        for skip in skips:
            if skip not in {n for _, n in timed}:
                self.errors.append(f"piece {piece} skips {skip}, and timing does not run it")
            for path in files:
                text, shown = path.read_text(), path.relative_to(self.root)
                for name in tests_in(text):
                    if skip in name and not (path.parent == self.root / "tests" and (path.stem, name) in timed):
                        self.errors.append(f"piece {piece}: --skip {skip} also skips {name} in {shown}")
                for name in MODULE.findall(text):
                    if skip in name:
                        self.errors.append(f"piece {piece}: --skip {skip} also skips the module {name} in {shown}")


def values(words: list[str], option: str) -> list[str]:
    """What follows an option, as `--x v` or `--x=v`."""
    out = [words[i + 1] for i, w in enumerate(words[:-1]) if w == option]
    return out + [w.split("=", 1)[1] for w in words if w.startswith(option + "=")]


def main() -> int:
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    split = Split(root)
    split.check()
    for e in split.errors:
        print(f"ERROR: {e}", file=sys.stderr)
    n = len(split.listed)
    if not split.errors:
        print(f"check_timing_split: ok, {n} timing test{'s' if n != 1 else ''} in {len(split.pieces)} pieces")
    return 1 if split.errors else 0


if __name__ == "__main__":
    sys.exit(main())

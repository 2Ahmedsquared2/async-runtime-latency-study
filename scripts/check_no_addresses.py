#!/usr/bin/env python3
"""Fail when a host address is about to be published.

Looks at what git has staged or committed: every file name, and the contents of files under results/ and data/.
An address is IPv4, dotted or in the EC2 host name form (ip-a-b-c-d, ec2-a-b-c-d).
Allowed on purpose: 127.x.x.x and 0.0.0.0, which name no host. Version strings with three or five parts, or with a
part above 255, do not match; one with four small parts looks the same as an address and is refused.
Not looked at: IPv6, older commits, the inside of compressed files.
The output names the file and line, never the address. Usage: check_no_addresses.py [REPO]
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ADDRESS = re.compile(
    rb"(?<![0-9])(?<![0-9]\.)(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?!\.?[0-9])"
    rb"|(?<![a-z0-9])(?:ip|ec2)-(\d{1,3})-(\d{1,3})-(\d{1,3})-(\d{1,3})(?![0-9])",
    re.IGNORECASE,
)
# The same shapes, looser, for git grep to pick the lines worth a closer look.
CANDIDATE = r"[0-9]{1,3}([.][0-9]{1,3}){3}|(ip|ec2)(-[0-9]{1,3}){4}"


def is_host(match: re.Match[bytes]) -> bool:
    parts = [int(g) for g in match.groups() if g is not None]
    return max(parts) <= 255 and parts[0] != 127 and parts != [0, 0, 0, 0]


def has_address(text: bytes) -> bool:
    return any(is_host(m) for m in ADDRESS.finditer(text))


def shown(path: bytes) -> str:
    """The path with its addresses taken out, on one line."""
    hidden = ADDRESS.sub(lambda m: b"<address>" if is_host(m) else m[0], path)
    return hidden.decode("utf-8", "backslashreplace").replace("\n", "\\n")


def git(repo: Path, *args: str, ok: tuple[int, ...] = (0,)) -> bytes:
    # C locale: in a UTF-8 one, git grep passes over a line with bytes that are not UTF-8.
    done = subprocess.run(["git", "-C", str(repo), *args], stdout=subprocess.PIPE, check=False,
                          env={**os.environ, "LC_ALL": "C"})
    if done.returncode not in ok:
        sys.exit(f"check_no_addresses: git {args[0]} failed")
    return done.stdout


def findings(repo: Path) -> list[str]:
    names = git(repo, "ls-files", "-z", "--full-name", ":/").split(b"\0")
    found = [f"{shown(name)}: address in the file name" for name in names if has_address(name)]
    # 1 is git grep's exit status for "no line matches". Each record is: name NUL line number NUL text newline.
    lines = git(repo, "grep", "--cached", "-a", "-n", "-z", "-i", "-E", "--full-name", "--no-color",
                "-e", CANDIDATE, "--", ":/results", ":/data", ok=(0, 1))
    for name, number, text in re.findall(rb"([^\0]+)\0(\d+)\0([^\n]*)\n", lines):
        if has_address(text):
            found.append(f"{shown(name)}:{int(number)}: address in the file")
    return found


def main() -> int:
    repo = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent
    found = findings(repo)
    for line in found:
        print(line, file=sys.stderr)
    if found:
        print(f"ERROR: {len(found)} host address(es) in tracked files; use host-0, host-1, ... instead", file=sys.stderr)
        return 1
    print("no host addresses in tracked file names, results/ or data/")
    return 0


if __name__ == "__main__":
    sys.exit(main())

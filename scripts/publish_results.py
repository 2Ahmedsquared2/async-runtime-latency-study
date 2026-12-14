#!/usr/bin/env python3
"""Copy a collected run to a results branch, as one local commit, or refuse before anything is written. Start it with publish_results.sh.

RUN      results/<round dir>/<run id>, after `round2_launch.sh collect` and round2_all.sh (it needs unpacked/ and report/)
CHECKOUT a git checkout on a branch whose name starts with results-
Written: CHECKOUT/results/<round dir>/<run id>/ with host-<i>/phase<n>/, report/, hosts_launched, NOTE.md and SHA256SUMS.

Every file is read once into memory, checked (name and contents), and only then are those same bytes written. A finding names the file,
the line and the kind, never the value. The kinds are in RULES. No archive is opened and none is published: the tarballs stay behind, and
one among the files to publish is refused like every file that is not plain text. Not seen: a value that is encoded (base64).
docs/publishing-results.md says how to use it and what to do after a refusal."""
from __future__ import annotations

import argparse
import csv
import hashlib
import html
import io
import ipaddress
import os
import re
import shlex
import shutil
import subprocess
import sys
import urllib.parse
from collections import Counter
from collections.abc import Callable
from pathlib import Path

from check_no_addresses import has_address

ROUNDS = {"r1": "round1", "r2": "round2", "r3": "round3", "r4": "round4", "cmp": "comparison"}   # as round_files in round2_launch.sh
NEEDED = ("index.csv", "status.txt", "env.txt")
# What a phase folder gives. The rest of it (files of the host's clone, empty .err) stays behind.
KEEP = re.compile(r"(index\.csv|(status|env|tune)\.txt|order-[^/]*\.txt|[^/]+/[^/]+/[^/]+/rep\d+\.(json|err))", re.DOTALL)
KEEP_PARTIAL = re.compile(r"(DONE|STARTED|trials/(.+/)?rep\d+\.(json|err))", re.DOTALL)
MOST_FINDINGS = 40
NO_REPLY = "@users.noreply.github.com"


class Refused(Exception):
    """Its text is printed, so it never holds a value that was found."""


def has_ipv6(text: str) -> bool:
    for run in re.findall(r"[0-9A-Za-z_]*:[0-9A-Za-z_:]*:[0-9A-Za-z_:]*", text):
        groups = run.split(":")   # "addr:2001:..." and "a::b::c" are no address as a whole: try every stretch of groups
        for i in range(len(groups)):
            for j in range(i + 3, min(i + 9, len(groups)) + 1):
                try:
                    found = ipaddress.IPv6Address(":".join(groups[i:j]))
                except ValueError:
                    continue
                if not (found.is_loopback or found.is_unspecified):   # like 127.x and 0.0.0.0 in check_no_addresses.py
                    return True
    return False


def pattern(regex: str) -> Callable[[str], bool]:
    return lambda text: re.search(regex, text, re.IGNORECASE) is not None


RULES: list[tuple[str, Callable[[str], bool]]] = [
    ("host address", lambda text: has_address(text.encode("utf-8", "surrogateescape"))),   # the rule of check_no_addresses.py
    ("IPv6 address", has_ipv6),
    ("AWS account id", pattern(r"((account|owner)[\s_-]?(id|number)?\W{0,4}|arn:[a-z0-9-]+:[^\s\"']*)(?<!\d)\d{4}(-?)\d{4}\4\d{4}(?!\d)|([\"'])\d{12}\5")),
    ("ARN", pattern(r"arn:aws[a-z-]*:")),
    # The prefix is what tells an id from a commit, a checksum or a histogram: hex and base64 have no "-".
    ("AWS resource id", pattern(r"(?<![a-z0-9])(i|vol|snap|ami|sg|subnet|vpc|vpce|eni|eipalloc|igw|rtb|lt)-[0-9a-f]{8}")),
    ("AWS access key", lambda text: re.search(r"(?<![A-Z0-9])(A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z0-9]{16}(?![A-Z0-9])", text) is not None),
    ("private key or token", pattern(r"-----BEGIN [A-Z ]*PRIVATE KEY|aws_?(secret_?access_?key|session_?token)|(?<![a-z0-9])(gh[pousr]|github_pat)_[a-z0-9]{30}")),
    ("email address", pattern(r"[a-z0-9._%+-]@[a-z0-9-]+\.[a-z0-9]")),
    ("EC2 host name", pattern(r"\b(compute|ec2)\.internal\b|amazonaws\.com")),
    ("internal host name", pattern(r"[a-z0-9]\.(internal|local|lan|corp|intranet|home\.arpa)(?![\w-])")),
    ("bucket URL", pattern(r"s3[an]?://[a-z0-9]")),
]
# An account id with no label looks like a measured count. No file name holds such a count, and no file but these kinds does.
BARE_ID = ("12-digit number", pattern(r"(?<![a-z0-9.])\d{12}(?![a-z0-9])"))
WITH_COUNTS = (".json", ".csv", ".svg")


def bucket_rule(name: str) -> tuple[str, Callable[[str], bool]]:
    return "bucket name", lambda text: name.lower() in text.lower()


def views(line: str) -> set[str]:
    """The line as it is and as a reader of JSON, SVG or a URL would see it."""
    plain = re.sub(r"\\(?:u([0-9a-fA-F]{4})|([/\"\\])|.)", lambda m: chr(int(m[1], 16)) if m[1] else m[2] or " ", line)
    return {line, plain, html.unescape(line), urllib.parse.unquote(line)}


def kinds(line: str, rules: list[tuple[str, Callable[[str], bool]]]) -> list[str]:
    seen = views(line)
    return [kind for kind, hit in rules if any(hit(v) for v in seen)]


def shown(name: str, rules: list[tuple[str, Callable[[str], bool]]]) -> str:
    """The path, on one line, without the parts of it that hold a private value."""
    parts = [f"<hidden: {', '.join(k)}>" if (k := kinds(p, rules)) else p for p in name.split("/")]
    return "/".join(parts).encode("ascii", "backslashreplace").decode().replace("\n", "\\n").replace("\r", "\\r").replace("\x1b", "\\x1b")


def findings(files: dict[str, bytes], rules: list[tuple[str, Callable[[str], bool]]]) -> list[str]:
    found, strict = [], [*rules, BARE_ID]
    for name, data in sorted(files.items()):
        path = shown(name, strict)
        found += [f"{path}: {k} in the file name" for k in kinds(name, strict)]
        if not name.isprintable():
            found.append(f"{path}: a character that is not printable in the file name")
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            text = "\0"
        if "\0" in text:
            found.append(f"{path}: not plain UTF-8 text, so it cannot be checked")
            continue
        first: dict[str, int] = {}
        for number, line in enumerate(text.split("\n"), 1):
            for kind in kinds(line, rules if name.endswith(WITH_COUNTS) else strict):
                first.setdefault(kind, number)
        found += [f"{path}:{number}: {kind}" for kind, number in first.items()]
    return found


def tree(top: Path) -> list[str]:
    """Every file and link under top, as relative paths. Links are not followed."""
    out = []
    for base, dirs, names in os.walk(top):
        links = [d for d in dirs if os.path.islink(os.path.join(base, d))]
        out += [Path(base, n).relative_to(top).as_posix() for n in names + links]
    return sorted(out)


class Run:
    """A collected run folder: what of it is published, and what is wrong with it."""

    def __init__(self, folder: Path) -> None:
        self.folder, self.id = folder, folder.name
        m = re.fullmatch(r"art2-(r[1-4]|cmp)-[0-9]+-[0-9]+", self.id, re.ASCII)
        if not m:
            raise Refused("the run folder's name is not a run id (art2-<round>-<number>-<number>)")
        self.round = ROUNDS[m[1]]
        self.files: dict[str, bytes] = {}
        self.links: list[str] = []
        self.left_out = 0
        self.missing: dict[str, list[str]] = {}   # host -> what is not there
        self.hosts = self.launched()
        self.phases = self.unpacked()
        self.take("report", "report", lambda name: not Path(name).name.startswith("."))
        if not any(name.startswith("report/") for name in [*self.files, *self.links]):
            raise Refused("no report/ in the run folder: run scripts/round2_all.sh on it first")
        self.partial_hosts()

    def launched(self) -> int:
        path = self.folder / "hosts_launched"
        data = b"" if path.is_symlink() or not path.is_file() else path.read_bytes()
        if not re.fullmatch(rb"[1-9][0-9]{0,5}\n?", data):
            raise Refused("hosts_launched is missing or is not a number of hosts: collect the run again")
        self.files["hosts_launched"] = data
        return int(data)

    def take(self, source: str, target: str, keep: Callable[[str], object]) -> None:
        top = self.folder / source
        for at in (top, *top.parents):
            if at == self.folder:
                break
            if at.is_symlink():
                raise Refused(f"{at.relative_to(self.folder).as_posix()} is a link")
        for name in tree(top):
            path = top / name
            if path.is_symlink():   # before keep: the name of a linked folder says nothing about the raw files behind it
                self.links.append(f"{target}/{name}")
            elif not keep(name) or (name.endswith(".err") and path.stat().st_size == 0):
                self.left_out += 1
            elif not path.is_file():
                self.links.append(f"{target}/{name}")
            else:
                self.files[f"{target}/{name}"] = path.read_bytes()

    def names(self, pattern: str, where: Path) -> set[str]:
        return {p.name for p in where.glob("*") if re.fullmatch(pattern, p.name, re.ASCII)}

    def unpacked(self) -> dict[str, list[str]]:
        top, phases = self.folder / "unpacked", {}
        expected = [f"host-{i}" for i in range(self.hosts)]
        for host in sorted(self.names(r"host-\d+", top) | self.names(r"host-\d+", self.folder)):
            if host not in expected:
                raise Refused(f"{host} is not one of the {self.hosts} hosts in hosts_launched")
            phases[host] = sorted(self.names(r"phase\d+", top / host))
            if [p + ".tgz" for p in phases[host]] != sorted(self.names(r"phase\d+\.tgz", self.folder / host)):
                raise Refused(f"{host}: its phase<n>.tgz files and unpacked/ do not match: run scripts/round2_all.sh again")
        rounds = {d.name for d in top.glob("host-*/phase*/results/*") if d.is_dir()}
        if len(rounds) > 1:
            raise Refused("the run folder holds results of more than one round")
        if rounds != {self.round}:
            raise Refused(f"the run id says {self.round}, and unpacked/ has no results of that round")
        every = sorted({p for found in phases.values() for p in found})
        for host in expected:
            if gone := [p for p in every if p not in phases.get(host, [])]:
                self.missing[host] = gone
        for host, found in phases.items():
            for phase in found:
                self.take(f"unpacked/{host}/{phase}/results/{self.round}", f"{host}/{phase}", KEEP.fullmatch)
                for name in NEEDED:
                    if f"{host}/{phase}/{name}" not in self.files:
                        raise Refused(f"{host}/{phase} has no {name}")
        return {h: p for h, p in phases.items() if p}

    def partial_hosts(self) -> None:
        for partial in sorted(self.names(r"partial-host-\d+", self.folder)):
            host = partial.removeprefix("partial-")
            if host in self.phases or int(host.removeprefix("host-")) >= self.hosts:
                raise Refused(f"{partial} does not fit the other folders of the run: collect it again")
            self.missing.setdefault(host, [])
            self.take(partial, partial, KEEP_PARTIAL.fullmatch)

    def commit(self) -> str:
        found = {m[1] if (m := re.search(rb"^sha=([0-9a-f]{40})$", data, re.MULTILINE)) else None
                 for name, data in self.files.items() if re.fullmatch(r"host-\d+/phase\d+/env\.txt", name)}
        if len(found) != 1 or None in found:
            raise Refused("the env.txt files do not give one commit (sha=) for the whole run")
        return next(iter(found)).decode()   # type: ignore[union-attr]

    def runs_per_cell(self) -> str:
        cells: list[int] = []
        failed = 0
        for host, phases in self.phases.items():   # the last phase repeats the rows and the status of the one before it
            rows = list(csv.DictReader(io.StringIO(self.files[f"{host}/{phases[-1]}/index.csv"].decode("utf-8"))))
            if any(row.get("version") != self.round for row in rows):
                raise Refused(f"{host}/{phases[-1]}/index.csv has rows of more than one round, or of another one")
            cells += Counter((row.get("label"), row.get("trial"), row.get("workload")) for row in rows).values()
            failed += len(re.findall(rb"^FAILED ", self.files[f"{host}/{phases[-1]}/status.txt"], re.MULTILINE))
        most = max(cells, default=0)
        fewer = sum(n < most for n in cells)
        return (f"{most}" + (f"; {fewer} cell(s) that ran have fewer" if fewer else "")
                + (f"; {failed} failed run(s) are in status.txt" if failed else ""))

    def note(self, bucket_check: str) -> str:
        hosts = f"{self.hosts} host{'s' if self.hosts > 1 else ''}, exploratory"
        name = self.round.replace("round", "Round ") if self.round != "comparison" else "Comparison between runtimes"
        gone = "".join(f"- INCOMPLETE RUN: {h} ({'no ' + ', '.join(p) if p else 'only a partial upload'})\n" for h, p in sorted(self.missing.items()))
        return (f"# {name}, run {self.id}: {hosts}\n\n{gone}- Commit that was measured: {self.commit()}\n- Hosts launched: {self.hosts}\n"
                f"- Runs per cell: {self.runs_per_cell()}\n- Bucket name: {bucket_check}\n\n"
                "`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state\n"
                "of the host. The last phase repeats the rows of the one before it. `report/` was made from them by `scripts/round2_all.sh`.\n"
                "Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;\n"
                "`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.\n")


def checksums(files: dict[str, bytes]) -> bytes:
    return "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())).encode()


def bucket_name(state: Path, run_id: str) -> str:
    """From the state file that round2_launch.sh wrote. It is never run, and no message holds a value of it."""
    if not state.is_file():
        raise Refused("the state file is not there")
    found = dict(re.findall(r"^([A-Z_]+)=(.*)$", state.read_text("utf-8"), re.MULTILINE))
    if found.get("RUN_ID") != run_id:
        raise Refused("the state file is not of this run")
    name = found.get("RESULTS_BUCKET", "").strip("'\" \r")
    if not re.fullmatch(r"[a-z0-9.-]{3,63}", name):
        raise Refused("the state file has no RESULTS_BUCKET that can be compared")
    return name


class Checkout:
    def __init__(self, folder: Path) -> None:
        self.folder = folder
        top = self.git("rev-parse", "--show-toplevel", may_fail=True).rstrip("\n")
        if not folder.is_dir() or not top or Path(top).resolve() != folder:
            raise Refused("the destination is not the top folder of a git checkout")
        self.branch = self.git("symbolic-ref", "--quiet", "--short", "HEAD", may_fail=True).strip()
        if not self.branch.startswith("results-"):
            raise Refused("the destination is not on a branch whose name starts with results-")
        if self.git("diff", "--cached", "--name-only"):
            raise Refused("the destination has staged changes: commit or unstage them first")
        for who in ("GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"):
            if not re.search(re.escape(NO_REPLY) + r"> \d+ [+-]\d+$", self.git("var", who).strip()):
                raise Refused("the commit would carry an email address that is not GitHub's no-reply one: set user.email in the destination")

    def git(self, *args: str, may_fail: bool = False) -> str:
        env = {k: v for k, v in os.environ.items() if k not in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE")}
        done = subprocess.run(["git", "-C", str(self.folder), *args], capture_output=True, check=False, env=env)
        if done.returncode and not may_fail:
            raise Refused(f"git {args[0]} failed in the destination")   # its own message can hold a path or a hook's output
        return "" if done.returncode else os.fsdecode(done.stdout)

    def check_free(self, base: str) -> None:
        at = self.folder
        for part in base.split("/")[:-1]:
            at /= part
            if at.is_symlink():
                raise Refused("a folder on the way to the new one is a link")
        if os.path.lexists(self.folder / base) or self.git("ls-files", "--", base):
            raise Refused(f"{base} is already there: a run is never mixed or overwritten")

    def commit(self, base: str, files: dict[str, bytes], message: str) -> None:
        top = self.folder / base
        new = [p for p in top.parents if not p.exists()]
        try:
            for name, data in files.items():
                (top / name).parent.mkdir(parents=True, exist_ok=True)
                (top / name).write_bytes(data)
            self.git("add", "-f", "--", base)   # -f: .gitignore keeps collected runs out of every other branch
            staged = self.git("diff", "--cached", "--name-only", "--no-renames", "-z").split("\0")[:-1]
            if sorted(staged) != sorted(f"{base}/{name}" for name in files):
                raise Refused("git add did not stage exactly the new files")
            stored = dict(reversed(line.split("\t", 1)) for line in self.git("ls-files", "-s", "-z", "--", base).split("\0")[:-1])
            for name, data in files.items():   # core.autocrlf or a filter can change what git stores
                blob = stored[f"{base}/{name}"].split()[1]
                if hashlib.new("sha1" if len(blob) == 40 else "sha256", b"blob %d\0" % len(data) + data).hexdigest() != blob:
                    raise Refused(f"git would not store {name} byte for byte: set core.autocrlf to false in the destination and look at .gitattributes")
            self.git("commit", "-q", "-m", message)
        except BaseException:
            self.git("reset", "-q", "--", base, may_fail=True)
            shutil.rmtree(top, ignore_errors=True)
            for folder in new:
                if folder.is_dir():
                    folder.rmdir()
            raise


def publish(args: argparse.Namespace) -> None:
    run = Run(args.run.resolve())
    rules = list(RULES)
    if args.state:
        rules.append(bucket_rule(bucket_name(args.state, run.id)))
        checked = "compared with every file, not found"
    elif args.no_bucket_check and (reason := " ".join(args.no_bucket_check.split())):
        checked = f"NOT compared with the files. Reason given: {reason}"
    else:
        raise Refused("give --state <file>, or --no-bucket-check with a reason")
    if run.missing and not args.incomplete:
        raise Refused("; ".join(f"{h}: {'no ' + ', '.join(p) if p else 'only a partial upload'}" for h, p in sorted(run.missing.items()))
                      + ". Collect the run again, or give --incomplete")
    if args.incomplete and not run.missing:
        raise Refused("--incomplete was given, and no host or phase is missing")
    base = f"results/{run.round}/{run.id}"
    files = {**run.files, "NOTE.md": b""}
    found = [f"{shown(name, rules)}: a link or a special file" for name in run.links] + findings({base: b""}, rules) + findings(files, rules)
    if not found:   # the note reads index.csv and env.txt, which are known to be text now
        files["NOTE.md"] = run.note(checked).encode("utf-8", "replace")
        found = findings({"NOTE.md": files["NOTE.md"]}, rules)
    if found:
        more = [f"and {len(found) - MOST_FINDINGS} more"] if len(found) > MOST_FINDINGS else []
        raise Refused("\n  ".join([f"{len(found)} finding(s), the values are not shown:", *found[:MOST_FINDINGS], *more]))
    files["SHA256SUMS"] = checksums(files)
    dest = Checkout(args.checkout.resolve())
    if bad := kinds(dest.branch, [*rules, BARE_ID]):
        raise Refused(f"the name of the destination's branch holds a private value: {', '.join(bad)}")
    dest.check_free(base)
    state = ", incomplete" if run.missing else ""
    dest.commit(base, files, f"results: {run.round}, run {run.id}, {run.hosts} host{'s' if run.hosts > 1 else ''}{state}")
    print(f"{dest.folder / base}\n{len(files)} files in one local commit; {run.left_out} others of the unpacked run left out.")
    at = f"git -C {shlex.quote(str(dest.folder))}"
    print(f"Nothing was pushed. First read the commit:\n  {at} show --stat\n  {at} show")
    print(f"Then a person, and nobody else, runs:\n  {at} push origin {shlex.quote(dest.branch)}:{shlex.quote(dest.branch)}")


def main() -> int:
    p = argparse.ArgumentParser(prog="publish_results.sh", description=__doc__, allow_abbrev=False, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("run", type=Path, metavar="RUN")
    p.add_argument("checkout", type=Path, metavar="CHECKOUT")
    bucket = p.add_mutually_exclusive_group()
    bucket.add_argument("--state", type=Path, help="state file of the run (.round2/<run id>.state), for the bucket name")
    bucket.add_argument("--no-bucket-check", metavar="REASON", help="go on without the bucket name; the reason goes into NOTE.md")
    p.add_argument("--incomplete", action="store_true", help="publish a run with a missing host or phase, and say so in NOTE.md")
    try:
        publish(p.parse_args())
    except Refused as e:
        print(f"REFUSED: {e}\nNothing was published.", file=sys.stderr)
        return 1
    except Exception as e:   # its text could hold a value from a file or a file name
        print(f"error: {type(e).__name__}; nothing was published", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Copy a collected run to a results branch, as one local commit, or refuse before anything is written. Start it with publish_results.sh.

RUN      results/<round dir>/<run id>, after `round2_launch.sh collect` and round2_all.sh (it needs unpacked/ and report/)
CHECKOUT a git checkout on a branch whose name starts with results-
Written: CHECKOUT/results/<round dir>/<run id>/ with host-<i>/phase<n>/, report/ (and report-aa/), hosts_launched, NOTE.md and SHA256SUMS.

Every file is read once into memory, checked (name and contents), and only then are those same bytes written. A finding names the file,
the line and the kind, never the value. The kinds are in RULES. No archive is opened and none is published: the tarballs stay behind, and
one among the files to publish is refused like every file that is not plain text. Encoded values (base64, hex) are seen only for what is
in the --private-values file. After the commit, what git has is compared with what was checked, since a hook can change a commit.
docs/publishing-results.md says how to use it and what to do after a refusal.

With --check FILE... instead of RUN and CHECKOUT, it applies the same rules to files that are committed by hand (the CPU table, figures, a
throughput run) and writes nothing. A PNG passes only beside its SVG, which holds the same text and is read in its place. Every run that the
files name needs its state file."""
from __future__ import annotations

import argparse
import base64
import csv
import hashlib
import html
import io
import ipaddress
import json
import math
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import urllib.parse
import zlib
from collections import Counter
from collections.abc import Callable
from functools import lru_cache
from pathlib import Path

import one_launch
from check_no_addresses import has_address

ROUNDS = {"r1": "round1", "r2": "round2", "r3": "round3", "r4": "round4", "r5": "round5", "rcmp": "comparison", "rnext": "screening-next"}   # as round_files in round2_launch.sh
NEEDED = ("index.csv", "status.txt", "env.txt")
# What a phase folder gives. The rest of it (files of the host's clone, empty .err) stays behind.
KEEP = re.compile(r"(index\.csv|(status|env|tune)\.txt|order-[^/]*\.txt|[^/]+/[^/]+/[^/]+/rep\d+\.(json|err))", re.DOTALL)
KEEP_PARTIAL = re.compile(r"(DONE|STARTED|trials/(.+/)?rep\d+\.(json|err))", re.DOTALL)
MOST_FINDINGS = 40
NO_REPLY = "@users.noreply.github.com"
GROWING = ("index.csv", "status.txt")   # the runner adds lines to them, so the next phase has the earlier lines and then its own
SHORTEST = 4   # characters of a private value; a shorter one is in every histogram
LONG = 8   # letters and digits from which on a value does not stand in base64 by chance


class Refused(Exception):
    """Its text is printed, so it never holds a value that was found."""


class Stopped(Exception):
    """The commit was made and is not what was checked. It stays, so nothing here may say that nothing was published."""


# The rules look at lines of any length, so none of them may start a long search again at each character.
def has_ipv6(text: str) -> bool:
    for run in re.findall(r"[0-9A-Za-z_:]+", text):
        groups = run.split(":")   # "addr:2001:..." and "a::b::c" are no address as a whole: try every stretch of groups
        for i in range(len(groups) - 2):
            for j in range(i + 1, min(i + 9, len(groups)) + 1):
                if not re.fullmatch(r"[0-9A-Fa-f]{0,4}", groups[j - 1]):
                    break
                if j < i + 3 or not any(groups[i:j]) or (j != i + 8 and "" not in groups[i:j]):   # fewer than 8 groups need a "::"
                    continue
                try:
                    found = ipaddress.IPv6Address(":".join(groups[i:j]))
                except ValueError:
                    continue
                if not (found.is_loopback or found.is_unspecified):   # like 127.x and 0.0.0.0 in check_no_addresses.py
                    return True
    return False


ACCOUNT_ID = re.compile(r"(account|owner)[\s_-]?(id|number)?\W{0,4}\d{12}(?!\d)|([\"'])\d{12}\3|(?<!\d)\d{4}-\d{4}-\d{4}(?!\d)", re.IGNORECASE)
ARN_START = re.compile(r"arn:[a-z0-9-]+:", re.IGNORECASE)
TWELVE = re.compile(r"(?<!\d)\d{12}(?!\d)")


def has_account(text: str) -> bool:
    """With a label, in quotes, written with hyphens, or anywhere behind the start of an ARN."""
    if ACCOUNT_ID.search(text):
        return True
    return any((arn := ARN_START.search(word)) and TWELVE.search(word, arn.end()) for word in re.split(r"[\s\"']+", text))


def pattern(regex: str) -> Callable[[str], bool]:
    return lambda text: re.search(regex, text, re.IGNORECASE) is not None


RULES: list[tuple[str, Callable[[str], bool]]] = [
    ("host address", lambda text: has_address(text.encode("utf-8", "surrogateescape"))),   # the rule of check_no_addresses.py
    ("IPv6 address", has_ipv6),
    ("AWS account id", has_account),
    ("ARN", pattern(r"arn:aws[a-z-]*:")),
    # The prefix is what tells an id from a commit, a checksum or a histogram: hex and base64 have no "-".
    ("AWS resource id", pattern(r"(?<![a-z0-9])((i|r|vol|snap|ami|sg|subnet|vpc|vpce|eni|eipalloc|igw|rtb|lt|nat|acl)-[0-9a-f]{8}|sir-[a-z0-9]{8})|vol[0-9a-f]{17}")),   # the last: a volume's serial number
    # 21 characters and no more: a histogram in base64 has the same letters inside a longer word.
    ("AWS identity id", lambda text: re.search(r"(?<![A-Za-z0-9+])A(ROA|IDA|GPA|NPA|IPA)[A-Z0-9]{17}(?![A-Za-z0-9+/=])", text) is not None),
    # Not /hOME/ and the like: base64 has them now and then, and nobody writes them. The two that may stand there name nobody.
    ("home folder", lambda text: re.search(r"/(home|Home|HOME|(?i:users))/(?!(ec2-user|runner)(?![\w.-]))[A-Za-z0-9._-]", text) is not None),
    ("password", pattern(r"passw(or)?d[\"']?\s*[=:]\s*[^\s,;]")),
    ("IPv4 address with _ or -", pattern(r"(?<!\d)(?<!\d[_-])(?=(\d{1,3})([_-])\d{1,3}\2\d{1,3}\2\d{1,3}(?!\d)(?![_-]\d))((25[0-5]|2[0-4]\d|1?\d?\d)([_-]|(?!\d))){4}")),
    ("MAC address", pattern(r"(?<![0-9a-f])([0-9a-f]{2}[:-]){5}[0-9a-f]{2}(?![0-9a-f])")),
    ("AWS access key", lambda text: re.search(r"(?<![A-Z0-9])(AKIA|ASIA)[A-Z0-9]{16}(?![A-Z0-9])", text) is not None),
    ("private key or token", pattern(r"-----BEGIN [A-Z ]*PRIVATE KEY|secret[\s_-]?access[\s_-]?key|aws_?session_?token|(?<![a-z0-9])(gh[pousr]_[a-z0-9]{30}|github_pat_[a-z0-9_]{30}|sk-ant-[a-z0-9])|bearer\s+[a-z0-9._~+/-]{16}")),
    ("email address", pattern(r"[a-z0-9._%+-]@[a-z0-9-]+\.[a-z0-9]")),
    ("user and host name", pattern(r"[a-z0-9._%+-]@[a-z0-9-]*[a-z]")),   # also with no dot; "100@200" is neither
    ("EC2 host name", pattern(r"\b(compute|ec2)\.internal\b|amazonaws\.com")),
    ("internal host name", pattern(r"[a-z0-9]\.(internal|local|lan|corp|intranet|home\.arpa)(?![\w-])")),
    ("bucket URL", pattern(r"s3[an]?://[a-z0-9]")),
]
# An account id with no label looks like a measured count. No file name holds such a count, and no file but these kinds does.
BARE_ID = ("12-digit number", pattern(r"(?<![a-z0-9.])\d{12}(?![a-z0-9])"))
WITH_COUNTS = (".json", ".jsonl", ".csv", ".svg")


@lru_cache(maxsize=8)   # one line is compared with every value
def bare(text: str) -> str:
    return re.sub("[-:]", "", text.lower())


LONG_VALUES: set[str] = set()   # the kinds of the values that are long enough to be looked for in the text of a histogram too


def value_rule(kind: str, value: str) -> tuple[str, Callable[[str], bool]]:
    """Finds the value in any letter case, with or without hyphens and colons, reversed, in hex, URL-encoded and in base64."""
    spellings = {form for v in (value, re.sub("[-:]", "", value)) for form in (v, v.lower(), v.upper())}
    plain = {bare(value), bare(value)[::-1], bare(urllib.parse.quote_plus(value))}   # %xx is read by views(), a "+" for a space is not
    plain |= {v.encode().hex() for v in spellings}
    encoded = set()
    for data in (v.encode() for v in spellings):
        for before in range(3):   # bytes in front of the value in its group of three: they change the first characters, what follows changes the last
            whole = base64.b64encode(bytes(before) + data)[(0, 2, 3)[before]:(before + len(data)) * 8 // 6].decode()
            encoded |= {whole, whole.replace("+", "-").replace("/", "_")}
    if len(re.sub(r"[\W_]", "", value)) >= LONG:
        LONG_VALUES.add(kind)
    return kind, lambda text: any(p in bare(text) for p in plain) or any(e in text for e in encoded)


def private_rules(path: Path) -> list[tuple[str, Callable[[str], bool]]]:
    """One rule per line of the file. No message holds a value or the path, which can have a user name in it."""
    try:
        path = path.resolve(strict=True)
        if not path.is_file():
            raise Refused("the private values file is not a regular file")
        with open(path, "rb") as fh:
            about, data = os.fstat(fh.fileno()), fh.read()
    except OSError:
        raise Refused("the private values file is not there or cannot be read") from None
    if about.st_mode & 0o077 or about.st_uid != os.getuid():
        raise Refused("the private values file is open to other users: it has to be yours, with chmod 600")
    if any(os.path.lexists(folder / ".git") for folder in path.parents):
        raise Refused("the private values file is inside a git checkout: keep it outside every repository")
    try:
        lines = [line.strip() for line in data.decode("utf-8-sig").split("\n")]
    except UnicodeDecodeError:
        raise Refused("the private values file is not plain UTF-8 text") from None
    if not any(lines):
        raise Refused("the private values file is empty")
    if short := [str(n) for n, line in enumerate(lines, 1) if line and len(bare(line)) < SHORTEST]:
        raise Refused(f"the private values file has a value of fewer than {SHORTEST} letters and digits, too short to compare: line {', '.join(short)}")
    return [value_rule(f"private value (line {n} of the values file)", line) for n, line in enumerate(lines, 1) if line]


def views(line: str) -> set[str]:
    """The line as it is and as a reader of JSON, SVG or a URL would see it."""
    plain = re.sub(r"\\(?:u([0-9a-fA-F]{4})|([/\"\\])|.)", lambda m: chr(int(m[1], 16)) if m[1] else m[2] or " ", line)
    return {line, plain, html.unescape(line), urllib.parse.unquote(line)}


def kinds(line: str, rules: list[tuple[str, Callable[[str], bool]]]) -> list[str]:
    seen = views(line)
    return [kind for kind, hit in rules if any(hit(v) for v in seen)]


def shown(name: str, rules: list[tuple[str, Callable[[str], bool]]]) -> str:
    """The path, on one line, without the parts of it that hold a private value."""
    path = "/".join(f"<hidden: {', '.join(k)}>" if (k := kinds(p, rules)) else p for p in name.split("/"))
    if kinds(path, rules):   # a value that goes over more than one part
        path = f"<hidden: {', '.join(kinds(name, rules))}>"
    return path.encode("ascii", "backslashreplace").decode().replace("\n", "\\n").replace("\r", "\\r").replace("\x1b", "\\x1b")


# What an SVG can hold that no rule reads: a picture or a file inside it, a page of HTML, or text put together from pieces.
SVG_TAGS = re.compile(r"<\s*([\w.-]+:)?(image|feimage|foreignobject)(?![\w.-])|<!ENTITY", re.IGNORECASE)
SVG_DATA = re.compile(r"data:[a-z0-9.+-]+/[a-z0-9.+-]+[;,]|;base64,", re.IGNORECASE)


def svg_hides(text: str) -> bool:
    return SVG_TAGS.search(text) is not None or any(SVG_DATA.search(re.sub(r"\s+", "", v)) for v in views(text))


# The histograms of a throughput host file. Base64 holds every short run of capital letters by chance, so these two fields of a point are
# read as what they are and not as text (docs/publishing-results.md). Everything else in the file is read as text.
HOST_FILE = re.compile(r"(.*/)?host-\d+\.jsonl", re.ASCII | re.DOTALL)
HISTOGRAMS = {"histogram": {"p50": .5, "p75": .75, "p99": .99}, "uncorrected_histogram": {"uncorrected_p99": .99}}   # and the figures that the record has from each
HIST_COOKIE = 0x1c849313   # HdrHistogram V2
HIST_HEAD = struct.pack(">IIQQd", 0, 3, 1, 60 * 10 ** 9, 1.0)   # hist() in src/workloads.rs: no offset, 3 digits, 1 ns to 60 s, and a ratio of 1
HIST_SUB = 2048   # places in the first bucket; each later one adds half as many
HIST_PLACES = range(1, 25 * 1024 + (60 * 10 ** 9 >> 25) + 1)   # the place of 1 ns to the one of 60 s: record_ns() in src/workloads.rs keeps no other
HIST_MOST = 1 << 40   # echoes; a step has under 10 million
# Shapes of a few characters, which the counts of a histogram have by chance: "b@d" is 49, 32 and 50 echoes. They are not looked for in its bytes.
IN_COUNTS = ("host address", "IPv6 address", "email address", "user and host name", "12-digit number")


def zigzag(n: int) -> bytes:
    n, out = 2 * n if n >= 0 else -2 * n - 1, bytearray()
    while n > 127:
        out.append(n & 127 | 128)
        n >>= 7
    return bytes([*out, n])


def histogram(text: object) -> tuple[bytes, dict[int, int]] | None:
    """(its bytes, {place: count}) when the text is exactly what the harness writes for some counts, else None. There is one spelling of each
    histogram: the counts that were read are written again, and that has to give the same text."""
    if not isinstance(text, str):
        return None
    try:
        raw = base64.b64decode(text, validate=True)
    except ValueError:
        return None
    counts, place, at, start = {}, 0, 40, struct.pack(">II", HIST_COOKIE, max(len(raw) - 40, 0)) + HIST_HEAD
    if raw[:40] != start:
        return None
    while at < len(raw):
        n = shift = 0
        while True:
            if at == len(raw) or shift > 42:
                return None
            n, shift, at = n | (raw[at] & 127) << shift, shift + 7, at + 1
            if raw[at - 1] < 128:
                break
        n = -(n + 1) // 2 if n & 1 else n // 2   # below 0: that many places with no count
        if n > 0:
            if place not in HIST_PLACES or n > HIST_MOST:
                return None
            counts[place] = n
        place += -n if n < 0 else 1
    again, last = bytearray(start), -1
    for place, n in counts.items():
        if gap := place - last - 1:
            again += zigzag(-gap if gap > 1 else 0)
        again += zigzag(n)
        last = place
    if not counts:
        again += b"\0"   # the harness writes the first place always
    return (raw, counts) if bytes(again) == raw and base64.b64encode(raw).decode() == text else None


def fits(point: dict, field: str, counts: dict[int, int]) -> bool:
    """The record's own figures agree with the histogram: its percentiles, and no more in it than the echoes of the step."""
    total = sum(counts.values())

    def at_share(share: float) -> int:   # as value_at_quantile in the hdrhistogram crate: the highest value that counts as equal
        seen, need = 0, max(1, math.ceil(share * total))
        for place, n in counts.items():
            seen += n
            if seen >= need:
                half = HIST_SUB // 2
                bucket, pos = (0, place) if place < HIST_SUB else (place // half - 1, place % half + half)
                return ((pos + 1) << bucket) - 1
        return 0
    if any(type(point.get(name)) is not int or point[name] != at_share(share) for name, share in HISTOGRAMS[field].items()):
        return False
    if field == "histogram" and point.get("p99.9") != (at_share(.999) if total > 100_000 else None):
        return False
    return point.get("echoes") is None or type(point["echoes"]) is int and total <= point["echoes"]


def without_histograms(line: str, rules: list[tuple[str, Callable[[str], bool]]]) -> tuple[str, list[str]]:
    """The line of a host file without its histograms, and what is wrong with them. One is taken out only where it stands as a histogram: when the
    same text is in the line once more, all of them stay in and are read as text."""
    try:
        points = json.loads(line)["points"]
        points = [p for p in points if isinstance(p, dict)] if isinstance(points, list) else []
    except (ValueError, TypeError, KeyError, RecursionError):
        return line, []
    good: Counter[str] = Counter()
    wrong: dict[str, None] = {}
    for point in points:
        for field in HISTOGRAMS:
            text = point.get(field, "")
            if text == "":   # a step that timed out has none
                continue
            read = histogram(text)
            if read is None or not fits(point, field, read[1]):
                wrong["a point whose histogram is not the histogram that the harness writes for it"] = None
                continue
            seen = f"{read[0].decode('latin-1')}\n{read[0].decode('utf-8', 'replace')}"
            wrong |= dict.fromkeys(f"{kind} in the bytes of a histogram" for kind in kinds(seen, [rule for rule in rules if rule[0] not in IN_COUNTS]))
            wrong |= dict.fromkeys(kind for kind, hit in rules if kind in LONG_VALUES and hit(text))   # spelled in the letters of the base64
            good[text] += 1
    for text, times in good.items():
        if line.count(f'"{text}"') == times:
            line = line.replace(f'"{text}"', '""')
    return line, list(wrong)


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
        if name.lower().endswith(".svg") and svg_hides(text):
            found.append(f"{path}: an SVG with a picture, a file or an entity in it, which cannot be read")
        first: dict[str, int] = {}
        for number, line in enumerate(text.split("\n"), 1):
            if HOST_FILE.fullmatch(name):
                line, wrong = without_histograms(line, rules)
                for kind in wrong:
                    first.setdefault(kind, number)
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


def differs(row: dict[str, str], data: bytes) -> list[str]:
    """The figures that a row of index.csv does not have as the JSON file of its run has them."""
    try:
        run = json.loads(data)
    except ValueError:
        run = None
    out = []
    for name, column in (("p50", "p50_ns"), ("p99", "p99_ns"), ("p999", "p999_ns"), ("count", "count")):
        try:
            if float(row[column]) != float(run[name]):
                out.append(name)
        except (KeyError, TypeError, ValueError, OverflowError):   # the last: a whole number of over 308 digits
            out.append(name)
    return out


def said(env: bytes, key: str) -> list[str]:
    """Every value that an env.txt has for a key, as it stands there."""
    return one_launch.values(env.decode("utf-8", "surrogateescape"), key)


class Run:
    """A collected run folder: what of it is published, and what is wrong with it."""

    def __init__(self, folder: Path) -> None:
        self.folder, self.id = folder, folder.name
        m = re.fullmatch(r"art2-(r[1-5]|rcmp|rnext)-[0-9]+-[0-9]+", self.id, re.ASCII)
        if not m:
            raise Refused("the run folder's name is not a run id (art2-<round>-<number>-<number>)")
        self.round = ROUNDS[m[1]]
        self.files: dict[str, bytes] = {}
        self.links: list[str] = []
        self.left_out = 0
        self.repeated: list[tuple[str, str, int]] = []   # an earlier phase that stays behind, the one that holds it, its number of files
        self.without_row: dict[str, int] = {}   # host and phase -> its JSON files that index.csv does not name
        self.no_run_id: list[str] = []   # host and phase whose env.txt does not name its run
        self.missing: dict[str, list[str]] = {}   # host -> what is not there
        self.hosts = self.launched()
        self.phases = self.unpacked()
        for folder in ("report", "report-aa"):   # the second: the A/A verdicts of the comparison
            self.take(folder, folder, lambda name: not Path(name).name.startswith("."))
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

    def leave_out_repeated(self) -> None:
        """Takes out every phase but the last one of each host, or refuses: the last one has to hold each of its files. Call it after the
        files were checked, since a message names one."""
        if not any(len(phases) > 1 for phases in self.phases.values()):
            raise Refused("--leave-out-repeated-phases was given, and every host has one phase")
        for host, phases in self.phases.items():
            last = phases[-1]
            for phase in phases[:-1]:
                names = [name for name in self.files if name.startswith(f"{host}/{phase}/")]
                for name in names:
                    rest = name.removeprefix(f"{host}/{phase}/")
                    old, new = self.files[name], self.files.get(f"{host}/{last}/{rest}")
                    grown = rest in GROWING and new is not None and new.startswith(old) and (not old or old.endswith(b"\n"))
                    if new != old and not grown:
                        raise Refused(f"{name} is not repeated in {last}, so {phase} cannot be left out")
                self.repeated.append((f"{host}/{phase}", f"{host}/{last}", len(names)))
                self.left_out += len(names)
                for name in names:
                    del self.files[name]
            self.phases[host] = [last]

    def partial_hosts(self) -> None:
        for partial in sorted(self.names(r"partial-host-\d+", self.folder)):
            host = partial.removeprefix("partial-")
            if host in self.phases or int(host.removeprefix("host-")) >= self.hosts:
                raise Refused(f"{partial} does not fit the other folders of the run: collect it again")
            self.missing.setdefault(host, [])
            self.take(partial, partial, KEEP_PARTIAL.fullmatch)

    def commit(self) -> str:
        found = {sha for name, data in self.files.items() if re.fullmatch(r"host-\d+/phase\d+/env\.txt", name) for sha in said(data, "sha") or [""]}
        if len(found) != 1 or not re.fullmatch(r"[0-9a-f]{40}", sha := next(iter(found))):
            raise Refused("the env.txt files do not give one commit (sha=) for the whole run")
        return sha

    def check_rows(self) -> None:
        """Each row of an index.csv belongs to this run and has the figures of its JSON file. The messages give the line of a row and nothing that stands
        in it, since a CSV can hold what the rules let through or cannot see."""
        sha = self.commit()
        written = Counter("/".join(name.split("/")[:2]) for name in self.files if name.endswith(".json"))
        for at in [f"{host}/{phase}" for host, phases in self.phases.items() for phase in phases]:
            runs = said(self.files[f"{at}/env.txt"], "run_id")
            if any(run.strip() != self.id for run in runs):
                raise Refused(f"{at}/env.txt is of another run")
            if not runs:   # the hosts write it since December 2026
                self.no_run_id.append(at)
            wrong: list[str] = []
            seen: dict[str, int] = {}   # the JSON file of a row -> its line
            rows = csv.DictReader(io.StringIO(self.files[f"{at}/index.csv"].decode("utf-8")))
            for row in rows:
                if row.get("version") != self.round:
                    raise Refused(f"{at}/index.csv has rows of more than one round, or of another one")
                name = f"{at}/{row.get('label')}/{row.get('trial')}/{row.get('workload')}/rep{row.get('rep')}.json"
                if name in seen:
                    wrong.append(f"line {rows.line_num} is the run of line {seen[name]} again")
                    continue
                seen[name] = rows.line_num
                if row.get("commit") != sha:
                    wrong.append(f"line {rows.line_num} has another commit than env.txt")
                if name not in self.files:
                    wrong.append(f"line {rows.line_num} has no JSON file")
                elif other := differs(row, self.files[name]):
                    wrong.append(f"line {rows.line_num} differs from its JSON file in {', '.join(other)}")
            if wrong:
                more = [f"and {len(wrong) - MOST_FINDINGS} more"] if len(wrong) > MOST_FINDINGS else []
                raise Refused("\n  ".join([f"{at}/index.csv does not fit the other files of the run:", *wrong[:MOST_FINDINGS], *more]))
            self.without_row[at] = written[at] - len(seen)   # each row has its file, or it was refused

    def runs_per_cell(self) -> str:
        cells: list[int] = []
        failed = 0
        for host, phases in self.phases.items():   # the last phase repeats the rows and the status of the one before it
            rows = list(csv.DictReader(io.StringIO(self.files[f"{host}/{phases[-1]}/index.csv"].decode("utf-8"))))
            cells += Counter((row.get("label"), row.get("trial"), row.get("workload")) for row in rows).values()
            failed += len(re.findall(rb"^FAILED ", self.files[f"{host}/{phases[-1]}/status.txt"], re.MULTILINE))
        most = max(cells, default=0)
        fewer = sum(n < most for n in cells)
        alone = sum(self.without_row[f"{host}/{phases[-1]}"] for host, phases in self.phases.items())
        return (f"{most}" + (f"; {fewer} cell(s) that ran have fewer" if fewer else "")
                + (f"; {alone} JSON file(s) have no row in index.csv" if alone else "")
                + (f"; {failed} failed run(s) are in status.txt" if failed else ""))

    def note(self, bucket_check: str) -> str:
        hosts = f"{self.hosts} host{'s' if self.hosts > 1 else ''}, exploratory"
        name = self.round.replace("round", "Round ") if self.round != "comparison" else "Comparison between runtimes"
        gone = "".join(f"- INCOMPLETE RUN: {h} ({'no ' + ', '.join(p) if p else 'only a partial upload'})\n" for h, p in sorted(self.missing.items()))
        gone_phases = "".join(f"- Phase left out: {phase} ({n} files). {last} has each of them: byte for byte, or, for index.csv and status.txt, as its first lines\n"
                              for phase, last, n in self.repeated)
        unsaid = f"- Not checked, whether the files are of this run: the env.txt of {', '.join(self.no_run_id)} has no run_id\n" if self.no_run_id else ""
        rows = ""   # one phase per host: there is nothing that it repeats
        if self.repeated:
            rows = "Only the last phase of each host is here, since it repeats the earlier one. "
        elif any(len(phases) > 1 for phases in self.phases.values()):
            rows = "The last phase repeats the rows of the one before it. "
        made = f"`report/` was made from them by `scripts/{'screening_next_score.py' if self.round == 'screening-next' else 'round2_all.sh'}`.\n"
        if any(f.startswith("report-aa/") for f in self.files):
            made += "`report-aa/` was made in the same way, with the A/A contrasts of `configs/comparison/aa.trials`.\n"
        if self.repeated:
            made += ("The report was made before the repeated phases were left out. So `index_sha256` in `report/PERCENTILES.md`, a checksum of all the\n"
                     "`index.csv` files that were read, is not the one of the files here. A repeated row is counted once, so no other value depends on it.\n")
        return (f"# {name}, run {self.id}: {hosts}\n\n{gone}- Commit that was measured: {self.commit()}\n- Hosts launched: {self.hosts}\n"
                f"- Runs per cell: {self.runs_per_cell()}\n- Bucket name: {bucket_check}\n{unsaid}{gone_phases}\n"
                "`host-<i>/phase<n>/` has the raw files of each host: one JSON file per run, `index.csv`, the order of the runs, and the state\n"
                f"of the host. {rows}{made}"
                "Left out: the tarballs these files came in, and empty `.err` files. Every file is here byte for byte as it was collected;\n"
                "`shasum -a 256 -c SHA256SUMS`, run in this folder, checks that.\n")


def checksums(files: dict[str, bytes]) -> bytes:
    return "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())).encode()


# As `launch` makes it: the rounds of check_run_id in round2_launch.sh, and cmp, which rcmp was called before. Not a private value.
RUN_ID = re.compile(r"(?<![A-Za-z0-9])art2-(?:r[1-5]|rcmp|cmp|rnext|rrt2|rp1|rtput|rorder|rtimers|rwake)-[0-9]{1,11}-[0-9]{1,11}(?![0-9])")


def bucket_name(state: Path, run_id: str | None = None) -> tuple[str, str]:
    """(run id, bucket name) from the state file that round2_launch.sh wrote. It is never run, and no message holds its bucket name."""
    if not state.is_file():
        raise Refused("the state file is not there")
    found = dict(re.findall(r"^([A-Z_]+)=(.*)$", state.read_text("utf-8"), re.MULTILINE))
    if run_id is not None and found.get("RUN_ID") != run_id:
        raise Refused("the state file is not of this run")
    name = found.get("RESULTS_BUCKET", "").strip("'\" \r")
    if not re.fullmatch(r"[a-z0-9.-]{3,63}", name):
        raise Refused("the state file has no RESULTS_BUCKET that can be compared")
    if not RUN_ID.fullmatch(found.get("RUN_ID", "")):
        raise Refused("the state file has no RUN_ID of the form that launch writes")
    return found["RUN_ID"], name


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
        self.people = [self.git("var", who).strip().rsplit(" ", 2)[0] for who in ("GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT")]   # without the time
        for who in self.people:
            if not who.endswith(NO_REPLY + ">"):
                raise Refused("the commit would carry an email address that is not GitHub's no-reply one: set user.email in the destination")

    def raw(self, *args: str, may_fail: bool = False, given: bytes = b"") -> bytes:
        env = {k: v for k, v in os.environ.items() if k not in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE")}
        done = subprocess.run(["git", "-C", str(self.folder), *args], input=given, capture_output=True, check=False, env=env)
        if done.returncode and not may_fail:
            raise Refused(f"git {args[0]} failed in the destination")   # its own message can hold a path or a hook's output
        return b"" if done.returncode else done.stdout

    def git(self, *args: str, may_fail: bool = False) -> str:
        return os.fsdecode(self.raw(*args, may_fail=may_fail))

    def head(self) -> str:
        return self.git("rev-parse", "--verify", "--quiet", "HEAD", may_fail=True).strip()

    def check_free(self, base: str) -> None:
        at = self.folder
        for part in base.split("/")[:-1]:
            at /= part
            if at.is_symlink():
                raise Refused("a folder on the way to the new one is a link")
        if os.path.lexists(self.folder / base) or self.git("ls-files", "--", base):
            raise Refused(f"{base} is already there: a run is never mixed or overwritten")

    def commit(self, base: str, files: dict[str, bytes], message: str, show: Callable[[str], str]) -> None:
        top, before = self.folder / base, self.head()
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
            if self.head() != before:   # a hook made a commit and then failed, or the script was interrupted just after its own
                raise Stopped(f"git commit did not end well, and the branch has a new commit (it was at {before or 'no commit'})") from None
            self.git("reset", "-q", "--", base, may_fail=True)
            shutil.rmtree(top, ignore_errors=True)
            for folder in new:
                if folder.is_dir():
                    folder.rmdir()
            raise
        try:
            wrong = self.differences(before, {f"{base}/{name}": data for name, data in files.items()}, stored, message, show)
        except Exception:
            wrong = ["it could not be read back"]
        if wrong:
            more = [f"and {len(wrong) - MOST_FINDINGS} more"] if len(wrong) > MOST_FINDINGS else []
            raise Stopped("\n  ".join(["the new commit is not what was checked. A hook of the destination can do that:", *wrong[:MOST_FINDINGS], *more,
                                       f"(the branch was at {before or 'no commit'})"]))

    def differences(self, before: str, files: dict[str, bytes], stored: dict[str, str], message: str, show: Callable[[str], str]) -> list[str]:
        """What HEAD has or lacks, compared with the files, the message and the people that were checked."""
        head, _, text = self.git("cat-file", "commit", "HEAD").partition("\n\n")
        wrong = []
        if re.findall(r"^parent (\S+)$", head, re.MULTILINE) != [before] * bool(before):
            wrong.append("there is more than one commit, or it stands on another one than before")
        if self.git("symbolic-ref", "--quiet", "--short", "HEAD", may_fail=True).strip() != self.branch:
            wrong.append("the destination is on another branch now")
        if text.rstrip("\n") != message:
            wrong.append("the commit message is another one")
        if [who.rsplit(" ", 2)[0] for who in re.findall(r"^(?:author|committer) (.*)$", head, re.MULTILINE)] != self.people:
            wrong.append("the name or the address of the author or committer is another one")
        fields = self.git("diff-tree", "-r", "--no-renames", "-z", *([before, "HEAD"] if before else ["--root", "--no-commit-id", "HEAD"])).split("\0")
        got = {name: about.split() for about, name in zip(fields[::2], fields[1::2])}   # name -> old mode, new mode, old id, new id, what happened
        wrong += [f"{show(name)}: was not checked" for name in sorted(got.keys() - files.keys())]
        wrong += [f"{show(name)}: is not in the commit" for name in sorted(files.keys() - got.keys())]
        both = sorted(files.keys() & got.keys())
        reply = io.BytesIO(self.raw("cat-file", "--batch", given="".join(f"{got[name][3]}\n" for name in both).encode()))
        for name in both:
            kind, size = reply.readline().split()[1:]
            data = reply.read(int(size) + 1)[:-1]
            if kind != b"blob" or data != files[name] or got[name][1] != stored[name].split()[0]:
                wrong.append(f"{show(name)}: is not the file that was checked")
        return wrong


def only_one(given: list[Path]) -> Path:
    if len(given) > 1:
        raise Refused("give --private-values once: the values of a second file would not be compared")
    return given[0]


def publish(args: argparse.Namespace) -> None:
    rules = [*RULES, *private_rules(only_one(args.private_values))]
    run = Run(args.run.resolve())
    if args.state:
        rules.append(value_rule("bucket name", bucket_name(args.state, run.id)[1]))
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
    if args.leave_out_repeated_phases and args.incomplete:
        raise Refused("--leave-out-repeated-phases does not go with --incomplete: only a whole run can leave a phase out")
    base = f"results/{run.round}/{run.id}"
    files = {**run.files, "NOTE.md": b""}
    found = [f"{shown(name, [*rules, BARE_ID])}: a link or a special file" for name in run.links] + findings({base: b""}, rules) + findings(files, rules)
    if not found:   # check_rows and the note read index.csv and env.txt, which are known to be text now
        if args.leave_out_repeated_phases:   # what stays behind was checked too
            run.leave_out_repeated()
            files = {**run.files, "NOTE.md": b""}
        run.check_rows()   # a phase that was left out has nothing that the last one does not have
        files["NOTE.md"] = run.note(checked).encode("utf-8", "replace")
        found = findings({"NOTE.md": files["NOTE.md"]}, rules)
    if found:
        more = [f"and {len(found) - MOST_FINDINGS} more"] if len(found) > MOST_FINDINGS else []
        raise Refused("\n  ".join([f"{len(found)} finding(s), the values are not shown:", *found[:MOST_FINDINGS], *more]))
    files["SHA256SUMS"] = checksums(files)
    message = f"results: {run.round}, run {run.id}, {run.hosts} host{'s' if run.hosts > 1 else ''}{', incomplete' if run.missing else ''}"
    if bad := kinds(message, [*rules, BARE_ID]):
        raise Refused(f"the commit message holds a private value: {', '.join(bad)}")
    dest = Checkout(args.checkout.resolve())
    if bad := kinds(dest.branch, [*rules, BARE_ID]):
        raise Refused(f"the name of the destination's branch holds a private value: {', '.join(bad)}")
    dest.check_free(base)
    dest.commit(base, files, message, lambda name: shown(name, [*rules, BARE_ID]))
    print(f"{dest.folder / base}\n{len(files)} files in one local commit; {run.left_out} others of the unpacked run left out.")
    at = f"git -C {shlex.quote(str(dest.folder))}"
    print(f"Nothing was pushed. First read the commit:\n  {at} show --stat\n  {at} show")
    print(f"Then a person, and nobody else, runs:\n  {at} push origin {shlex.quote(dest.branch)}:{shlex.quote(dest.branch)}")


PNG_START = b"\x89PNG\r\n\x1a\n"
DREW_IT = re.compile(rb"Software\0Matplotlib version\d{1,2}\.\d{1,3}\.\d{1,3}, https://matplotlib\.org/")
MOST_PIXELS = 400_000_000   # bytes; a figure here has about 10 million
CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}   # by color type. A picture with a palette has one more chunk, and matplotlib writes none


def png_problem(data: bytes) -> str | None:
    """A picture may hold its pixels, its size and the name of the program that drew it, and no other byte: not in a header, in a checksum,
    or behind the pixels. What the pixels show, only a person can see."""
    if not data.startswith(PNG_START):
        return "not a PNG"
    at, seen, pixels = len(PNG_START), [], []
    while not seen or seen[-1] != b"IEND":
        size, kind = int.from_bytes(data[at:at + 4], "big"), data[at + 4:at + 8]
        body, crc = data[at + 8:at + 8 + size], data[at + 8 + size:at + 12 + size]
        at += size + 12
        if at > len(data):
            return "a PNG that is cut off"
        if zlib.crc32(kind + body) != int.from_bytes(crc, "big"):
            return "a PNG with a wrong checksum"
        fits = {b"IHDR": size == 13 and not seen, b"tEXt": DREW_IT.fullmatch(body), b"IDAT": True, b"IEND": size == 0,
                b"pHYs": size == 9 and body[:4] == body[4:8] and body[8] == 1}   # the same number of pixels a meter both ways
        if not fits.get(kind) or (kind in seen and kind != b"IDAT") or (not seen and kind != b"IHDR"):
            return "a PNG with more in it than a picture"
        seen.append(kind)
        if kind == b"IHDR":
            wide, high, (depth, color, *rest) = int.from_bytes(body[:4], "big"), int.from_bytes(body[4:8], "big"), body[8:]
            if not wide or not high or depth != 8 or color not in CHANNELS or any(rest):
                return "a PNG of a form that matplotlib does not write"
            row = 1 + wide * CHANNELS[color]   # one byte for the filter, then the pixels
        elif kind == b"IDAT":
            pixels.append(body)
    if at != len(data):
        return "a PNG with more behind its end"
    if row * high > MOST_PIXELS:
        return "a PNG too large to be read"
    unpack = zlib.decompressobj()
    try:
        raw = unpack.decompress(b"".join(pixels), row * high + 1)
    except zlib.error:
        return "a PNG whose pixels cannot be unpacked"
    if len(raw) != row * high or not unpack.eof or unpack.unused_data or max(raw[::row]) > 4:   # there are five filters
        return "a PNG with more or less in it than its pixels"
    return None


def place(path: Path) -> tuple[str, bool]:
    """The name of a file that is given by hand: its path in the git checkout it is in, as git would have it, and whether it is in one."""
    folder = path.parent.resolve()
    for top in (folder, *folder.parents):
        if os.path.lexists(top / ".git"):
            return (folder / path.name).relative_to(top).as_posix(), True
    return path.name, False


def check(args: argparse.Namespace) -> None:
    rules = [*RULES, *private_rules(only_one(args.private_values))]
    states = [bucket_name(state) for state in args.state or []]
    rules += [value_rule("bucket name", bucket) for _, bucket in states]
    if not states and not " ".join((args.no_bucket_check or "").split()):
        raise Refused("give --state <file>, or --no-bucket-check with a reason")
    strict = [*rules, BARE_ID]
    files: dict[str, bytes] = {}
    found, loose, runs = [], [], {}   # loose: files in no checkout; runs: the run ids that each file names
    given = {path.name for path in args.files}
    if len(given) < len(args.files):
        raise Refused("two of the files have the same name: check them one at a time")
    for path in args.files:
        name, inside = place(path)
        if not inside:
            loose.append(name)
        if path.is_symlink() or not path.is_file():
            files[name] = b""   # its name is checked with the others
            found.append(f"{shown(name, strict)}: a link or a special file, or not there")
            continue
        data = path.read_bytes()
        files[name] = b"" if path.suffix == ".png" else data
        runs[name] = set(RUN_ID.findall(f"{path.parent.resolve()}/{path.name}\n{files[name].decode('utf-8', 'replace')}"))
        if path.suffix == ".png":
            if problem := png_problem(data):
                found.append(f"{shown(name, strict)}: {problem}")
            if path.with_suffix(".svg").name not in given:
                found.append(f"{shown(name, strict)}: a picture cannot be read, so give the SVG of the same figure too")
    found += findings(files, rules)
    if states:
        for run in sorted(set().union(*runs.values()) - {run for run, _ in states}):
            names = [shown(name, strict) for name in sorted(runs) if run in runs[name]]
            found.append(f"{names[0]}{f' and {len(names) - 1} more' if len(names) > 1 else ''}: names {run}, so give --state with the state file of that run too")
    if found:
        more = [f"and {len(found) - MOST_FINDINGS} more"] if len(found) > MOST_FINDINGS else []
        raise Refused("\n  ".join([f"{len(found)} finding(s), the values are not shown:", *found[:MOST_FINDINGS], *more]))
    listed = lambda names: "".join(f"\n  {name}" for name in names)
    print(f"{len(args.files)} file(s) checked, nothing found. " + ("" if states else "NOT compared with the bucket name. ") + f"Nothing was written.{listed(sorted(files))}")
    if states:
        print(f"Each was compared with the bucket name of: {', '.join(sorted({run for run, _ in states}))}")
        if unknown := sorted(name for name in runs if not runs[name] and not name.endswith(".png")):   # a PNG has its SVG beside it
            print(f"These name no run, so only you can tell that they were made from the runs above:{listed(unknown)}")
    if loose:
        print(f"These are in no git checkout, so only their names were checked and not their folders. Check them again where they are committed:{listed(sorted(loose))}")


def check_main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(prog="publish_results.sh", allow_abbrev=False)
    p.add_argument("--check", dest="files", nargs="+", action="extend", type=Path, required=True, metavar="FILE")
    bucket = p.add_mutually_exclusive_group()
    bucket.add_argument("--state", type=Path, action="append", help="state file of a run the files were made from; once for each run")
    bucket.add_argument("--no-bucket-check", metavar="REASON")
    p.add_argument("--private-values", type=Path, action="append", required=True, metavar="FILE")
    try:
        check(p.parse_args(argv))
    except Refused as e:
        print(f"REFUSED: {e}", file=sys.stderr)
        return 1
    except Exception as e:   # its text could hold a value from a file or a file name
        print(f"error: {type(e).__name__}; the files are not checked", file=sys.stderr)
        return 1
    return 0


def main() -> int:
    if "--check" in sys.argv[1:]:
        return check_main(sys.argv[1:])
    p = argparse.ArgumentParser(prog="publish_results.sh", description=__doc__, allow_abbrev=False, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("run", type=Path, metavar="RUN")
    p.add_argument("checkout", type=Path, metavar="CHECKOUT")
    bucket = p.add_mutually_exclusive_group()
    bucket.add_argument("--state", type=Path, help="state file of the run (.round2/<run id>.state), for the bucket name")
    bucket.add_argument("--no-bucket-check", metavar="REASON", help="go on without the bucket name; the reason goes into NOTE.md")
    p.add_argument("--private-values", type=Path, action="append", required=True, metavar="FILE",
                   help="your own private values, one per line, in a file outside every repository that only you can read (chmod 600)")
    p.add_argument("--incomplete", action="store_true", help="publish a run with a missing host or phase, and say so in NOTE.md")
    p.add_argument("--leave-out-repeated-phases", action="store_true",
                   help="publish only the last phase of each host; refused unless that one holds every file of the earlier ones. NOTE.md says so")
    try:
        publish(p.parse_args())
    except Refused as e:
        print(f"REFUSED: {e}\nNothing was published.", file=sys.stderr)
        return 1
    except Stopped as e:
        print(f"STOPPED: {e}\nThe commit is in the destination and was not undone. Do not push it. Look at it and at the hooks, then start again from a fresh checkout.", file=sys.stderr)
        return 1
    except Exception as e:   # its text could hold a value from a file or a file name
        print(f"error: {type(e).__name__}; nothing was published", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

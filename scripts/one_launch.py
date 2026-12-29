"""Whether the host files that a scorer reads together are of one launch and one commit, and of a host each.

A host writes run_id, sha and host_index into env.txt before its first run. Older files have no run_id, and a host file can have been moved away from
its env.txt. What a file cannot show is said and not refused; only values that contradict each other are wrong.
"""
import itertools, os

KEYS = ("run_id", "sha", "host_index")


def values(text, key):
    """Every value that the text of an env.txt has for a key, as it stands there. Space or a byte order mark before the key must not hide a second one.
    A line ends at \\n. Python also ends one at \\r, \\v, \\f, U+0085, U+2028 and others. A key can stand behind each of these, and its value is read twice:
    up to the \\n, since what follows is part of it ("<commit>\\v-dirty"), and up to the next of these, so that a second value is not hidden either.
    Of a line with two different values the rest is not read: it is wrong already, and the values of a damaged line could fill the memory."""
    found = []
    for ln in text.split("\n"):
        at, name, seen = 0, "", {}
        for part in ln.splitlines(keepends=True):
            head, equals, value = part.splitlines()[0].partition("=")
            here = head.replace("\ufeff", "").strip()
            name = here or name   # between a key and its "=" can be space, and so such a line break
            if equals:
                if name == key:
                    seen[ln[at + len(head) + 1:]] = None
                    if here:
                        seen[value] = None
                    if len({v.strip() for v in seen} - {""}) > 1:
                        break
                name = ""
            at += len(part)
        found += seen
    return found


def facts(path):
    """{key: its values in env.txt, each once}, or None when there is no such file that can be read."""
    try:
        with open(path or "", encoding="utf-8", newline="") as f:   # newline="": \r stays what it is
            text = f.read()
    except (OSError, UnicodeDecodeError):
        return None
    return {key: list(dict.fromkeys(v.strip() for v in values(text, key) if v.strip())) for key in KEYS}


def shown(value):
    """A value for a message: it can hold anything, and the message goes to a terminal."""
    return ascii(value)[1:-1][:80]


def compare(hosts):
    """hosts: {name: path of its env.txt, or None}. Gives (what is wrong, what could not be checked), a text each."""
    wrong, unchecked, found, files = [], [], {}, {}
    for name, path in hosts.items():
        env = facts(path)
        if env is None:
            unchecked.append(f"{name} has no env.txt that can be read")
            continue
        first = files.setdefault(os.path.realpath(path), name)
        if first != name:
            unchecked.append(f"{first} and {name} have the same env.txt file")
            continue
        found[name] = env
        wrong += [f"the env.txt of {name} has {len(v)} values of {k}: {', '.join(map(shown, v))}" for k, v in env.items() if len(v) > 1]
        if len(hosts) > 1:
            unchecked += [f"the env.txt of {name} has no {k}" for k, v in env.items() if not v]
    one = {k: {name: env[k][0] for name, env in found.items() if len(env[k]) == 1} for k in KEYS}
    for k, what in (("run_id", "launches"), ("sha", "commits")):
        if len(found := list(dict.fromkeys(one[k].values()))) > 1:
            wrong.append(f"the hosts are of {len(found)} {what} ({k}): {', '.join(map(shown, found))}")
    wrong += [f"{a} and {b} have the same host_index {shown(x)}" for (a, x), (b, y) in itertools.combinations(one["host_index"].items(), 2) if x == y]
    return wrong, unchecked


def note(unchecked):
    """The line of a report that says what was not checked, or nothing."""
    return f"Not checked in full, whether the hosts are of one launch and commit: {'; '.join(unchecked)}." if unchecked else ""

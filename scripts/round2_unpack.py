#!/usr/bin/env python3
"""Unpack a collected round-2 run. Usage: round2_unpack.py RUN_DIR   (RUN_DIR = results/round2/<run>, from round2_launch.sh collect)
RUN_DIR/host-<i>/phase<n>.tgz -> RUN_DIR/unpacked/host-<i>/phase<n>/. The tarballs are only read.
A tarball may hold plain files and folders inside its own target; an absolute path, "..", a link or a device stops the script and
leaves nothing of that tarball behind. So does a damaged tarball (gzip checksum). Running it again reuses a folder that came from the same tarball (by SHA-256).
phase2.tgz repeats the phase-1 rows; they stay in both folders, and the analysis scripts count an identical row of one host once."""
import glob, gzip, hashlib, os, shutil, sys, tarfile, tempfile, zlib

def check(m):
    parts = m.name.split("/")
    if m.name.startswith("/") or ".." in parts: return "path outside the target"
    if not (m.isreg() or m.isdir()): return "not a plain file or folder"

def unpack(tgz, dst):
    with open(tgz, "rb") as fh: sha = hashlib.sha256(fh.read()).hexdigest()
    mark = os.path.join(dst, ".tarball.sha256")
    if os.path.lexists(dst):
        if os.path.isfile(mark) and open(mark).read() == sha: return
        sys.exit(f"error: {dst} was unpacked from another tarball than {tgz}; move it away first")
    try:  # tarfile stops at the end of the tar data; only reading the gzip stream to its end checks its checksum
        with gzip.open(tgz) as g:
            while g.read(1 << 20): pass
    except (EOFError, OSError, zlib.error) as e: sys.exit(f"error: {tgz}: damaged or cut off, not unpacked: {e}")
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    tmp = tempfile.mkdtemp(prefix=".part-", dir=os.path.dirname(dst))
    try:
        with tarfile.open(tgz, "r:gz") as t:
            members = t.getmembers()
            for m in members:
                if why := check(m): sys.exit(f"error: {tgz}: {m.name!r}: {why}")
            t.extractall(tmp, members, filter="data")
        with open(os.path.join(tmp, os.path.basename(mark)), "w") as fh: fh.write(sha)
        os.rename(tmp, dst)
    except (tarfile.TarError, EOFError, OSError, zlib.error) as e: sys.exit(f"error: {tgz}: {e}")
    finally: shutil.rmtree(tmp, ignore_errors=True)

def main(a):
    if len(a) != 1: sys.exit(__doc__)
    if not hasattr(tarfile, "data_filter"): sys.exit("error: this Python has no safe tar filter; use 3.12 or newer")
    out = os.path.join(a[0], "unpacked"); tgzs = sorted(glob.glob(os.path.join(glob.escape(a[0]), "host-*", "phase*.tgz")))
    if not tgzs: sys.exit(f"error: no host-*/phase*.tgz in {a[0]}")
    for f in tgzs:
        dst = os.path.join(out, os.path.basename(os.path.dirname(f)), os.path.basename(f)[:-4])
        for d in (out, os.path.dirname(dst)):
            if os.path.islink(d): sys.exit(f"error: {d} is a link")
        unpack(f, dst); print(dst)

if __name__ == "__main__": main(sys.argv[1:])

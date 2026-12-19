#!/usr/bin/env python3
"""Score a collected ROUND=next run, one pass label at a time.
Usage: screening_next_score.py RUN_DIR [--passes configs/screening-next/passes] [--out RUN_DIR/report]
RUN_DIR is results/screening-next/<run> after `round2_launch.sh collect` (host-<i>/phase1.tgz). It is unpacked into RUN_DIR/unpacked
(scripts/round2_unpack.py; the tarballs are only read). For every pass line of the passes file (label|trials file|WORKLOADS|settings) it
writes OUT/<label>/VERDICTS.md: round2_verdict.py on that label's rows alone, with that pass's trials file (its "# contrast: A|B" lines,
or each knob against its own -base) and its workloads, one family per host. OUT/SUMMARY.md has the p50, p99, p99.9 and mean of every cell
(screening_next_summary.py). The passes file must be the one the run was launched from (git show <GIT_SHA>:configs/screening-next/passes);
its trials files are read from the repository root above it, so a run launched from an older commit is scored from a checkout of that commit."""
import glob, os, re, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import round2_unpack, screening_next_summary

LINE = re.compile(r"aws-[a-z0-9-]+")


def read_passes(path):
    """[(label, trials file, [workloads])] of a passes file; the trials path is made absolute from the repository root above the file."""
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(path)))); out = []
    for ln in open(path).read().splitlines():
        if not ln or ln.startswith("#"): continue
        f = ln.split("|")
        if len(f) != 4 or not LINE.fullmatch(f[0]): sys.exit(f"error: {path}: not label|trials file|WORKLOADS|settings: {ln}")
        tf = os.path.join(root, f[1])
        if not os.path.isfile(tf): sys.exit(f"error: {path}: pass {f[0]}: no trials file {tf}")
        out.append((f[0], tf, f[2].split()))
    if not out: sys.exit(f"error: {path} has no pass")
    return out


def main(a):
    if not a or a[0].startswith("--"): sys.exit(__doc__)
    run = a[0]; opts = {}
    for k, v in zip(a[1::2], a[2::2]):
        if k not in ("--passes", "--out"): sys.exit(f"error: unknown option {k}")
        opts[k] = v
    if len(a) % 2 == 0: sys.exit(f"error: {a[-1]} needs a value")
    passes = read_passes(opts.get("--passes", "configs/screening-next/passes")); out = opts.get("--out", os.path.join(run, "report"))
    round2_unpack.main([run])
    idx = sorted(glob.glob(os.path.join(glob.escape(run), "unpacked", "host-*", "phase*", "results", "*", "index.csv")))
    if not idx: sys.exit(f"error: no index.csv under {run}/unpacked")
    have = set()
    for f in idx:
        for ln in open(f).read().splitlines()[1:]:
            if "," not in ln: sys.exit(f"error: {f}: line without a comma: {ln[:60]}")
            have.add(ln.split(",")[1])
    for label, _, _ in passes:
        if label not in have: print(f"warning: pass {label} has no rows in {run}", file=sys.stderr)
    os.makedirs(out, exist_ok=True)
    for label, tf, wls in passes:
        d = os.path.join(out, label); os.makedirs(d, exist_ok=True)
        r = subprocess.run([sys.executable, os.path.join(HERE, "round2_verdict.py"), *idx, "--trials", tf, "--workloads", " ".join(wls),
                            "--only-labels", label, "--labels", label, "--out", d], capture_output=True, text=True)
        if r.returncode: sys.exit(f"error: verdict of {label}: {r.stderr.strip()}")
        sys.stderr.write("".join(l + "\n" for l in r.stderr.splitlines() if l.startswith("warning")))
    with tempfile.TemporaryDirectory() as t:   # screening_next_summary reads index-host<i>.csv files from one folder
        for f in idx:
            h = re.match(r"host-(\d+)/", os.path.relpath(f, os.path.join(run, "unpacked")))[1]; p = os.path.join(t, f"index-host{h}.csv")
            with open(p, "a") as o, open(f) as i: o.write(i.read() if not os.path.exists(p) or not os.path.getsize(p) else "".join(i.readlines()[1:]))
        with open(os.path.join(out, "SUMMARY.md"), "w") as fh: fh.write(screening_next_summary.report(t))
    print(f"scored {len(passes)} pass(es) of {run}: {out}/<label>/VERDICTS.md and {out}/SUMMARY.md")


if __name__ == "__main__": main(sys.argv[1:])

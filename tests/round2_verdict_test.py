"""Tests for the pre-registered round-2 confirmatory verdict (docs/round2-preregistration.md)."""
import os, sys, math, subprocess, csv, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import round2_verdict as v
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SCRIPT = os.path.join(ROOT, "scripts", "round2_verdict.py")

# Holm: classic worked example, adjusted p is monotone and capped at 1
adj = v.holm([0.01, 0.04, 0.03, 0.005])
assert [round(x, 6) for x in adj] == [0.03, 0.06, 0.06, 0.02], adj
assert v.holm([0.9, 0.8]) == [1.0, 1.0], v.holm([0.9, 0.8])

# Own-runtime base: nic-busypoll (tokio-knob) compares against tokio-base, not a global baseline
T = ["tokio-base|b|tokio-knob|", "tokio-mimalloc|b|tokio-knob|", "smol-base|b|smol|", "smol-mimalloc|b|smol|",
     "# NOT RUN (x): nic-busypoll|b|tokio-knob|X=1", "monoio-base|b|monoio-knob|"]
pairs, notrun = v.contrasts(T)
assert ("tokio-mimalloc", "tokio-base") in pairs and ("smol-mimalloc", "smol-base") in pairs, pairs
assert ("nic-busypoll", "tokio-base") in notrun and len(pairs) == 2, (pairs, notrun)

def runs(m, n=10, jitter=0.01):
    return [1000.0 * m * (1 + jitter * ((i * 7) % 10 - 4.5) / 4.5) for i in range(n)]

# 1) clear 30% p99 improvement -> BETTER; 2) 30% worse -> WORSE; 3) identical -> NO PRACTICAL DIFFERENCE
# 4) 3% shift: significant but inside the 10% margin -> never BETTER
# 5) too few runs -> INSUFFICIENT
fam = {("L", "k1", "spawn"): (runs(0.7), runs(1.0)), ("L", "k2", "spawn"): (runs(1.3), runs(1.0)),
       ("L", "k3", "spawn"): (runs(1.0), runs(1.0)), ("L", "k4", "spawn"): (runs(0.97), runs(1.0)),
       ("L", "k5", "spawn"): (runs(0.5, 3), runs(1.0, 3))}
res = {r["key"]: r for r in v.verdicts(fam, seed=1)}
assert res[("L", "k1", "spawn")]["verdict"] == "BETTER", res[("L", "k1", "spawn")]
assert res[("L", "k2", "spawn")]["verdict"] == "WORSE"
assert res[("L", "k3", "spawn")]["verdict"] == "NO PRACTICAL DIFFERENCE", res[("L", "k3", "spawn")]
assert res[("L", "k4", "spawn")]["verdict"] in ("NO PRACTICAL DIFFERENCE", "SIGNIFICANT, BELOW MARGIN"), res[("L", "k4", "spawn")]
assert res[("L", "k5", "spawn")]["verdict"] == "INSUFFICIENT DATA"
# family size = contrasts with enough data (k5 excluded), Holm applied over it
assert all(r["m"] == 4 for r in res.values() if r["verdict"] != "INSUFFICIENT DATA")
assert abs(res[("L", "k1", "spawn")]["ratio"] - 0.7) < 0.02

# Noisy 30% gain on n=10 with huge spread -> INCONCLUSIVE, not BETTER
noisy = {("L", "n", "spawn"): ([1000 * x for x in (0.2, 1.6, 0.3, 1.5, 0.4, 1.4, 0.2, 1.3, 0.3, 0.9)], runs(1.0))}
assert v.verdicts(noisy, seed=1)[0]["verdict"] == "INCONCLUSIVE", v.verdicts(noisy, seed=1)

# Determinism
assert v.verdicts(fam, seed=1) == v.verdicts(fam, seed=1)

# CLI end to end: NOT RUN rows, placeholder note when empty, labels never pooled
d = tempfile.mkdtemp(); tf = d + "/trials"; open(tf, "w").write("\n".join(T) + "\n")
H = "version label trial runtime workload rep settings p50_ns p99_ns p999_ns count host commit file".split()
with open(d + "/i.csv", "w", newline="") as h:
    w = csv.writer(h); w.writerow(H)
    for lb in ("aws-pinned", "aws-unpinned"):
        for t, m in (("tokio-base", 1.0), ("tokio-mimalloc", 0.7)):
            for r, x in enumerate(runs(m)): w.writerow(["v1", lb, t, "tokio-knob", "spawn", r, "", 1, x, 1, 200000, "h", "c", "f"])
o = subprocess.run(["python3", SCRIPT, d + "/i.csv", "--trials", tf, "--workloads", "spawn"], capture_output=True, text=True, cwd=tempfile.gettempdir())
assert o.returncode == 0, o.stderr
out = o.stdout
assert "| aws-pinned | tokio-mimalloc | tokio-base | spawn |" in out and "BETTER" in out, out
assert "| aws-unpinned | tokio-mimalloc | tokio-base | spawn |" in out, out
assert "nic-busypoll" in out and "NOT RUN" in out, out
assert "smol-mimalloc" in out and "INSUFFICIENT DATA" in out, out
e = subprocess.run(["python3", SCRIPT, "--trials", tf], capture_output=True, text=True, cwd=tempfile.gettempdir()).stdout
assert "PLACEHOLDER" in e, e
# Knob with no base row -> NO BASE (typo visible); same knob name under two runtimes keeps both bases
p2, _ = v.contrasts(["a-base|b|ra|", "x|b|ra|", "b-base|b|rb|", "x|b|rb|", "y|b|rc|"])
assert ("x", "a-base") in p2 and ("x", "b-base") in p2 and ("y", "(no base)") in p2, p2
tf2 = d + "/t2"; open(tf2, "w").write("a-base|b|ra|\nx|b|ra|\nb-base|b|rb|\nx|b|rb|\ny|b|rc|\n")
with open(d + "/j.csv", "w", newline="") as h:
    w = csv.writer(h); w.writerow(H)
    for t, m in (("a-base", 1.0), ("x", 0.7), ("b-base", 1.0)):
        for r, x in enumerate(runs(m)): w.writerow(["v1", "L", t, "r", "spawn", r, "", 1, x, 1, 1, "h", "c", "f"])
    w.writerow(["v1", "L", "x", "r", "spawn", 99, "", 1, "0", 1, 1, "h", "c", "f"])
    w.writerow(["v1", "L", "x", "r", "spawn", 98, "", 1, "", 1, 1, "h", "c", "f"])
o = subprocess.run(["python3", SCRIPT, d + "/j.csv", "--trials", tf2, "--workloads", "spawn"], capture_output=True, text=True, cwd=tempfile.gettempdir())
assert o.returncode == 0, o.stderr
assert "| L | x | a-base |" in o.stdout and "| L | x | b-base |" in o.stdout, o.stdout
assert "| L | y | (no base) |" in o.stdout and "NO BASE" in o.stdout, o.stdout
assert "dropped 2" in o.stderr, o.stderr
print("OK-verdict")

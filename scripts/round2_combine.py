#!/usr/bin/env python3
"""Build Round 2 combination trials from Round 1 winners.

Input: the Round 1 trials file and a CSV with columns trial,workload,p99_ns
(median p99 per trial and workload). A knob wins for its runtime when its p99
beats that runtime's baseline by at least --min-gain on at least --min-workloads
workloads. Output: each runtime's baseline, every winner alone, and one trial
stacking all of that runtime's winners. Knobs that set the same env var or the
same ARL_KNOBS key conflict; the better one is kept.
"""
import argparse, csv, json, sys
from collections import defaultdict


def parse_trials(path):
    out = {}
    for line in open(path):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        name, binary, rt, env = (line.split("|") + [""])[:4]
        knobs, envs = None, {}
        for e in filter(None, env.split(";")):
            k, v = e.split("=", 1)
            if k == "ARL_KNOBS":
                knobs = json.loads(v)
            else:
                envs[k] = v
        out[name] = {"binary": binary, "rt": rt, "knobs": knobs, "env": envs}
    return out


def winners(trials, rows, min_gain, min_workloads):
    p99 = defaultdict(dict)
    for r in rows:
        if r["workload"] in p99[r["trial"]]:
            sys.exit(f"error: several rows for trial {r['trial']}, workload {r['workload']}: give one label and one host")
        p99[r["trial"]][r["workload"]] = float(r["p99_ns"])
    found = defaultdict(list)
    for name in trials:
        rt_key = name.split("-", 1)[0]
        base = p99.get(f"{rt_key}-base")
        if name.endswith("-base") or not base or name not in p99:
            continue
        gains = [1 - p99[name][w] / base[w] for w in p99[name] if w in base and base[w] > 0]
        wins = sum(g >= min_gain for g in gains)
        if wins >= min_workloads:
            found[rt_key].append((sum(gains) / len(gains), name))
    return {rt: [n for _, n in sorted(v, reverse=True)] for rt, v in found.items()}


def line(name, t):
    envs = [] if t["knobs"] is None else ["ARL_KNOBS=" + json.dumps(t["knobs"], separators=(",", ":"))]
    envs += [f"{k}={v}" for k, v in t["env"].items()]
    return f"{name}|{t['binary']}|{t['rt']}|{';'.join(envs)}"


def combine(trials, ranked, rt_key):
    base = trials[f"{rt_key}-base"]
    combo = {"binary": base["binary"], "rt": base["rt"],
             "knobs": None if base["knobs"] is None else dict(base["knobs"]), "env": dict(base["env"])}
    used, kept, dropped = set(), [], []
    for name in ranked:
        t = trials[name]
        delta = {k for k, v in (t["knobs"] or {}).items() if (base["knobs"] or {}).get(k) != v}
        keys = {("k", k) for k in delta} | {("e", k) for k in t["env"]}
        if t["binary"] != base["binary"]:
            keys.add(("bin", ""))
        if keys & used:
            dropped.append(name)
            continue
        used |= keys
        kept.append(name)
        for k in delta:
            combo["knobs"][k] = t["knobs"][k]
        combo["env"].update(t["env"])
        if t["binary"] != base["binary"]:
            combo["binary"] = t["binary"]
    return combo, kept, dropped


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("trials")
    ap.add_argument("summary_csv")
    ap.add_argument("--min-gain", type=float, default=0.05)
    ap.add_argument("--min-workloads", type=int, default=2)
    a = ap.parse_args(argv)
    trials = parse_trials(a.trials)
    ranked = winners(trials, list(csv.DictReader(open(a.summary_csv))), a.min_gain, a.min_workloads)
    for rt_key in sorted({n.split("-", 1)[0] for n in trials}):
        print(line(f"{rt_key}-base", trials[f"{rt_key}-base"]))
        for n in ranked.get(rt_key, []):
            print(line(n, trials[n]))
        if len(ranked.get(rt_key, [])) > 1:
            combo, kept, dropped = combine(trials, ranked[rt_key], rt_key)
            print(f"# {rt_key}-combo stacks: {', '.join(kept)}" + (f"; dropped (conflict): {', '.join(dropped)}" if dropped else ""))
            print(line(f"{rt_key}-combo", combo))


if __name__ == "__main__":
    main(sys.argv[1:])

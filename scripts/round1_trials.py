#!/usr/bin/env python3
"""Turn configs/round1/knobs.json into a knob_sweep.sh TRIALS file.

Each runtime gets its baseline trial plus one trial per wired knob, each changing
exactly one thing. Unwired knobs are written as comments so nobody thinks they ran.
"""
import json
import sys

DEFAULT_BIN = "target/release/async-runtime-latency"


def trial_lines(catalog):
    out = []
    for rt, base in catalog["baselines"].items():
        def line(name, knobs, binary=DEFAULT_BIN, env=""):
            envs = [] if knobs is None else ["ARL_KNOBS=" + json.dumps(knobs, separators=(",", ":"))]
            if env:
                envs.append(env)
            return f"{name}|{binary}|{base['runtime']}|{';'.join(envs)}"

        out.append(line(f"{rt}-base", base["knobs"]))
        for k in (k for k in catalog["knobs"] if k["rt"] == rt):
            if base["knobs"] is None and k["set"]:
                raise ValueError(f"{rt}-{k['name']}: {rt} takes no ARL_KNOBS")
            knobs = None if base["knobs"] is None else {**base["knobs"], **k["set"]}
            text = line(f"{rt}-{k['name']}", knobs, k.get("binary", DEFAULT_BIN), k.get("env", ""))
            out.append(text if k["wired"] else "# NOT WIRED: " + text)
    return out


def main(argv):
    path = argv[1] if len(argv) > 1 else "configs/round1/knobs.json"
    with open(path) as f:
        print("\n".join(trial_lines(json.load(f))))


if __name__ == "__main__":
    main(sys.argv)

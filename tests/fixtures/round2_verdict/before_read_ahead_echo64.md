# A22 verdicts per host: 3 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 3 hosts is 3 families of 0.05: up to 0.15; all 1 label(s): up to 0.15. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A22 columns (docs/round3-registration.md, amendment A22, point 5): floor = the larger one of the two A/A twins, tokio and rt2, of this host, pass and workload, each max(r, 1/r, hi, 1/lo); beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| L | rt2-base | smol-base | echo64 | 10/10 | 0.700 [0.695, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-base | tokio-final | echo64 | 10/10 | 0.700 [0.694, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-noahead | smol-base | echo64 | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-noahead | tokio-final | echo64 | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-park | rt2-base | echo64 | 10/10 | 0.714 [0.709, 0.721] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-park | tokio-final | echo64 | 10/10 | 0.500 [0.496, 0.504] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A22 columns (docs/round3-registration.md, amendment A22, point 5): floor = the larger one of the two A/A twins, tokio and rt2, of this host, pass and workload, each max(r, 1/r, hi, 1/lo); beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| L | rt2-base | smol-base | echo64 | 10/10 | 0.700 [0.695, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-base | tokio-final | echo64 | 10/10 | 0.700 [0.694, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-noahead | smol-base | echo64 | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-noahead | tokio-final | echo64 | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-park | rt2-base | echo64 | 10/10 | 0.714 [0.709, 0.721] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-park | tokio-final | echo64 | 10/10 | 0.500 [0.496, 0.504] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |

## host-2

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

A22 columns (docs/round3-registration.md, amendment A22, point 5): floor = the larger one of the two A/A twins, tokio and rt2, of this host, pass and workload, each max(r, 1/r, hi, 1/lo); beyond = the pair's gap max(r, 1/r) is above it; tie = within it (printed even when the verdict says BETTER or WORSE); hosts = the reading over all hosts (ranked only when BETTER or WORSE and beyond the floor on all three hosts).

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict | floor | beyond | tie | hosts |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| L | rt2-base | smol-base | echo64 | 10/10 | 0.700 [0.695, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-base | tokio-final | echo64 | 10/10 | 0.700 [0.694, 0.706] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-noahead | smol-base | echo64 | 10/10 | 1.000 [0.991, 1.008] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-noahead | tokio-final | echo64 | 10/10 | 1.000 [0.992, 1.009] | 1.0000 | 1.0000 (6) | NO PRACTICAL DIFFERENCE | 1.009 | no | tie | tie |
| L | rt2-park | rt2-base | echo64 | 10/10 | 0.714 [0.709, 0.721] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |
| L | rt2-park | tokio-final | echo64 | 10/10 | 0.500 [0.496, 0.504] | 0.0000 | 0.0001 (6) | BETTER | 1.009 | yes | - | ranked BETTER |


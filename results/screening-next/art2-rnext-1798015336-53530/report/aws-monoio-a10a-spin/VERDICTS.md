# Screening-next verdicts per host: 2 hosts, exploratory

EXPLORATORY: the rule for several hosts (each host is its own family with its own table, never pooled) was added after the pre-registration was frozen and is not part of it.
Explicit contrasts from the trials file.
The error rate adds up: one label over 2 hosts is 2 families of 0.05: up to 0.10; all 1 label(s): up to 0.10. There is no combined verdict.

## host-0

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-monoio-a10a-spin | monoio-aa | monoio-base | timer1ms | 10/10 | 0.999 [0.996, 1.005] | 0.9291 | 0.9291 (4) | NO PRACTICAL DIFFERENCE |
| aws-monoio-a10a-spin | monoio-final | monoio-base | timer1ms | 10/10 | 0.157 [0.154, 0.158] | 0.0000 | 0.0000 (4) | BETTER |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0000 (4) | BETTER |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-final | timer1ms | 10/10 | 0.022 [0.022, 0.022] | 0.0000 | 0.0000 (4) | BETTER |

## host-1

Metric p99 per run; explicit contrasts from the trials file, the knob column against the base column; margin 10%; Holm alpha 0.05 per label; seed 20261211.

| label | knob | base | workload | n knob/base | p99 ratio [95% CI] | p | Holm p (m) | verdict |
|---|---|---|---|---|---|---|---|---|
| aws-monoio-a10a-spin | monoio-aa | monoio-base | timer1ms | 10/10 | 1.000 [0.998, 1.004] | 0.5146 | 0.5146 (4) | NO PRACTICAL DIFFERENCE |
| aws-monoio-a10a-spin | monoio-final | monoio-base | timer1ms | 10/10 | 0.217 [0.215, 0.222] | 0.0000 | 0.0000 (4) | BETTER |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-base | timer1ms | 10/10 | 0.003 [0.003, 0.003] | 0.0000 | 0.0000 (4) | BETTER |
| aws-monoio-a10a-spin | monoio-final-spin1000 | monoio-final | timer1ms | 10/10 | 0.016 [0.015, 0.016] | 0.0000 | 0.0000 (4) | BETTER |

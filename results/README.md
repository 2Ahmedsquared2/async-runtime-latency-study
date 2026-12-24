# Results

The files behind the article on tuning tokio, smol, glommio, monoio and compio, and where each part of the article finds its numbers.

## How to read a report

- **Ordinary setup** in the article is the label `aws-unpinned`. **Quiet mode** is `aws-pinned`.
- **The first machine** is `host-0` (in a `SUMMARY.md`, the tables headed `index-host0.csv`).
- Latency numbers are p99 in microseconds unless the article says otherwise. Throughput is requests per second.
- A setup that ends in `-base` is the runtime's default.

## Where each part of the article is

| In the article | File | Read |
|---|---|---|
| Round 1, all five runtimes | `reports/art2-r1-1797225983-64029/PERCENTILES.md`, `VERDICTS.md` | `aws-unpinned`, `host-0` |
| Round 2: compio, monoio, smol, tokio | `reports/art2-r3-1797570437-75586/PERCENTILES.md` (headed "Round-3") | `aws-unpinned`; the quiet-mode row is `aws-pinned` |
| Round 2: glommio | `screening-next/art2-rnext-1797625502-51243/report/SUMMARY.md` | pass `aws-glommio-r2` |
| Round 3: compio, monoio | `reports/art2-r4-1797583467-52654/PERCENTILES.md` (headed "Round-4") | `aws-unpinned` |
| Round 3: glommio | `screening-next/art2-rnext-1797639637-9013/report/SUMMARY.md` | pass `aws-glommio-r3` |
| Round 3: smol, tokio. Round 4: monoio | `screening-next/art2-rnext-1797649657-38177/report/SUMMARY.md` | passes `aws-smol-r3`, `aws-tokio-r3`, `aws-monoio-r4` |
| Round 4: compio | `round5/art2-r5-1797598265-87278/report/PERCENTILES.md` (headed "Round-5") | `aws-unpinned` |
| Round 4: glommio | `screening-next/art2-rnext-1797644667-51565/report/SUMMARY.md` | pass `aws-glommio-r4` |
| Round 4: smol, tokio. One trick for all three | `screening-next/art2-rnext-1798015336-53530/report/SUMMARY.md`, and `CPU.md` in the folder of each pass | passes `aws-smol-r4`, `aws-tokio-r4`, `aws-*-a10a`, `aws-*-a10a-spin` |
| Running tokio like thread per core | `screening-next/art2-rnext-1797715736-55138/report/SUMMARY.md` | passes `aws-tokio-a10a`, `aws-tokio-a10a-timer` |
| The final comparison of default against tuned | `comparison/art2-rcmp-1797662893-4931/report/PERCENTILES.md`, `VERDICTS.md` | `host-0`, `aws-pinned`; `aws-unpinned` for an ordinary machine |
| Throughput | `throughput/art2-rtput-1798021656-24936/report/t1-echo64r.md` (64 bytes), `throughput/art2-rtput-1798021665-25084/report/t1-echo4kr.md` (4 KB) | the first host file of each |
| TCP NODELAY on the others | `throughput/art2-rtput-1798061132-29923/report/nagle-echo64r.md`, `throughput/art2-rtput-1798061130-29820/report/nagle-echo4kr.md` | the first host file of each |
| Throughput of the setups tried in the rounds | `throughput/art2-rtput-1798086019-73881/report/rounds-echo64r.md` (64 bytes), `throughput/art2-rtput-1798086029-74038/report/rounds-echo4kr.md` (4 KB) | the table "Both hosts" at the end of each; the rates are in the tables of the first host file |

Not used by the article: `reports/art2-r2-1797226410-60311`, `round1`, `round2`, `sweep2`, `v1-pilot`, `v2-pilot`, `mini-local` and `tables/base-final-percentiles.md`. They are earlier runs and pilots.

## Things that can mislead

- **The headings count differently from the article.** The search rounds were numbered as they were launched, and the article numbers them as it tells them. The article's Round 2 is the file headed "Round-3", its Round 3 the one headed "Round-4", and compio's Round 4 the one headed "Round-5". The file headed "Round-2" is an earlier run that the article does not use. Every `SUMMARY.md` under `screening-next` is headed "Round-1", whatever round it holds.
- **`reports/` has reports only.** For the three search rounds there, the files of the single runs are not published, so these reports cannot be made again from this branch. Every other folder with a `NOTE.md` has its raw files and a `SHA256SUMS`.
- **"host mismatch ... results are not comparable with the plan"** at the top of a `PERCENTILES.md` does not mean two machines. Each host is one machine with 8 CPUs. The quiet pass sets CPUs aside and sees 6 of the 8 (`host-<i>/phase<n>/tune.txt`), the ordinary pass sees all 8, and the report counts those as two kinds of host.
- **"EXPLORATORY" and "3 hosts, exploratory"** at the top of the comparison report. The scorer prints these words on every report with more than one host, because the rule for several hosts is younger than the first pre-registration. For the comparison the registered reading is that a pair counts when all three hosts agree (amendment A7).
- **The throughput of the rounds is a run of its own** (amendment A23 in `docs/round3-registration.md`). It was made after the rounds and guided none of them. Compare a setup only with the `-base` of the same report, and not
  with the rates of the final throughput test. The whole server has one core there, so `tokio-workers4`, `smol-threads4` and `monoio-sqpoll` show what extra threads cost on one core, and nothing about more cores.
- **"The last phase repeats the rows of the one before it"** in the `NOTE.md` files under `screening-next`: these runs have one phase per host, so there is nothing before it.

How a run is checked and scored again is in its `NOTE.md` and in `docs/publishing-results.md`.

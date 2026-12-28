# Publishing a collected run

The raw files of a run go to a public branch. A collected folder can hold private values (the bucket name, instance ids, addresses),
and a value that was public once cannot be taken back. `scripts/publish_results.sh` checks every file first, then copies them into a
checkout of the results branch and makes one local commit. It sends nothing: it prints the command that a person runs after reading the
commit. It changes no branch but the one that the given checkout is on, and that one has to start with `results-`.

## The second run, rounds 1 and 2
Both rounds go to the branch `results-second-run`, one commit per round. Make it once, from the head of `a2-launch`, in a checkout of
its own (the folder that `collect` wrote to does not work: the run is already there):

```
git worktree add -b results-second-run ../results-second-run origin/a2-launch
```

Write your own private values in a file outside every repository, one per line, and make it yours alone (`chmod 600`): the AWS account
number, the names of roles, profiles and key pairs, your user name on each machine, host names, the addresses you work from. The shapes
below cannot know these words.

Then, for each round, after `round2_launch.sh collect` and `round2_all.sh` (which writes the report), from the checkout that has both:

```
scripts/publish_results.sh results/round1/<round 1 run id> ../results-second-run --state .round2/<round 1 run id>.state --private-values <file>
scripts/publish_results.sh results/round2/<round 2 run id> ../results-second-run --state .round2/<round 2 run id>.state --private-values <file>
```

For round 2, `round2_all.sh` writes only the percentiles. Run `round2_verdict.py` as the header of `round2_all.sh` says, with
`--trials configs/round2/trials --out results/round2/<round 2 run id>/report`, before the second command.

A person reads each commit and then runs the command that the script printed. No script and no agent does that step.

- `--state` is the file that `launch` wrote. The script reads the bucket name from it, to look for it in the files. Without that file, give
  `--no-bucket-check "<reason>"`; the reason goes into `NOTE.md`.
- `--private-values` is always needed. A file that is empty, open to other users or inside a git checkout is refused, and so is a value of
  fewer than 4 letters and digits. Each value, and the bucket name, is looked for in the files, their names and paths, the commit message
  and the branch name: in any letter case, with or without its hyphens and colons, reversed, in hex, URL-encoded and in base64. The message
  gives the line of the values file, not the value. A very short value can also turn up by chance in a histogram, and is refused there too.
- `--incomplete` is for a run with a missing host or phase. **Such a run is not published until a decision to do so is written down**, with
  its reason: `round2_all.sh` stops before it writes a report when a host is missing, so the report would have to be made by hand.
  `NOTE.md` then says that the run is incomplete and names the host, and what was uploaded of it (`partial-host-<i>/`, without
  tarballs) is published too.
- `--leave-out-repeated-phases` publishes only the last phase of each host. The host packs its folder after each pass, so the last phase
  holds the earlier ones again. The option is refused unless the last phase holds every file of the earlier ones: byte for byte, or, for
  `index.csv` and `status.txt`, which grow, as its first lines. It is also refused for a host with a missing phase, and when every host has
  one phase. The files left out are checked for private values too. `NOTE.md` names each phase that was left out.

Published: `host-<i>/phase<n>/` (index, status, env, tune and order files, the JSON file of each run, `.err` files that are not empty),
`report/`, `report-aa/` when there is one, `hosts_launched`, a `NOTE.md` and `SHA256SUMS`. The rest stays behind, and the script says how many files that is. Each file is
published byte for byte, and the script compares what git stored with what it read. To check a copy: `shasum -a 256 -c SHA256SUMS` in the folder.

Archives: the script opens none and publishes none. The tarballs of a run stay behind, and their files come from `unpacked/`, where each
is checked. An archive that stands among the files to publish (a zip in `report/`, say) is refused whole, whatever it holds.

## What it refuses
All of it before a file is copied. The message names the file, the line and the kind, and never shows the value.

- **In the contents or the name of a file:** an IPv4 address (the rule of `scripts/check_no_addresses.py`) or an IPv6 one, an EC2 host name,
  another internal one (`.internal`, `.local`, `.lan`, `.corp`), an AWS account id (also as `nnnn-nnnn-nnnn`),
  any ARN, an AWS resource id (instance, reservation, spot request, volume and its serial number, snapshot, image, network), the id of a role or a user,
  a MAC address, an access key id, a private key or token (GitHub, `sk-ant-`, `Bearer ...`), a password with its label, an IPv4 address written with `_` or `-`,
  a home folder (`/home/<name>`, also as `/Home/` and `/HOME/`, and `/Users/<name>` in any letter case; `ec2-user` and `runner` are allowed), any email address, `user@host`, an S3 URL, the bucket name, a private value. Loopback addresses (127.x, `::1`) are allowed,
  since they name no host.
- **Files:** one that is not plain UTF-8 text (so every archive and picture), a link to a file or a folder, a name with a line break.
- **The run folder:** no `report/`, results of more than one round, a run id of another round, hosts with different commits, tarballs that do not
  match `unpacked/`, a host number above `hosts_launched`, a missing host or phase without `--incomplete`. Also an `index.csv` that does not fit the
  rest: a row that stands twice, that has no JSON file or other figures than that file, or that names another commit than `env.txt`; and an `env.txt`
  with the id of another run or a second commit. A JSON file without a row is not refused: `NOTE.md` counts them. Nor is an `env.txt` without a
  `run_id`, which older hosts did not write: `NOTE.md` names it.
- **The destination:** not a git checkout, a branch whose name does not start with `results-`, staged changes, a run id that is already
  there, a commit address that is not GitHub's no-reply one, a private value in the branch name. Git settings that would change the bytes
  show only after the copy; it is then taken back, and nothing is committed.

**After the commit** the script reads it back: every file byte for byte, the message, the author, and that it is the only new commit. Hooks of
the destination run as usual, and one that added or changed something makes the script stop with `STOPPED` and a non-zero exit. That commit
stays where it is, so that a person can look at it. Do not push it.

It does not see a private word that is not in the values file, or an encoded value that is not there either. Of the ones in the file it misses
a value broken over two lines (long base64 often is), encoded twice, compressed, or in an encoding not named above. The author's name and
no-reply address are public and are not compared with the values.

These pass too, unless they are in the values file: a plain host name without a known ending, a user name that is not in a path or before an `@`, a
home folder written with backslashes or in another mix of cases (`/hOME/`, which base64 has by chance), a
password or token without its label or a known beginning, and an id of an AWS service that is not in the list above.

In a JSON, CSV or SVG file a bare number of 12 digits passes, because measured counts look the same; with a label, in quotes, in an ARN or
in any other file it is refused. That is why a person reads the commit.

## After a refusal
Copy the run folder (keep its name, which is the run id), fix the file in the copy under `unpacked/` or `report/`, and publish the copy.
The collected folder stays as it was. Say in the pull request of the results which file was changed and why: that file is no longer raw.
Never loosen a rule to get a file through.

## Scoring the published comparison again
`results/comparison/<run id>/` holds the comparison run: 3 hosts, both passes, 30 runs per cell.

```
scripts/reproduce_tables.sh results/comparison/<run id>
```

It needs `python3` and `shasum`, no build and no network, and it only reads the folder. It checks every file against `SHA256SUMS`, stops at a file that is not listed there, makes
the reports again from the `index.csv` files with the same scripts and arguments as `round2_all.sh`, and compares them with the published
ones, byte for byte. It prints `REPRODUCED` and ends with status 0 when the difference is empty. Otherwise it prints the difference.

One value is not compared when `NOTE.md` says that a phase was left out: `index_sha256` in `report/PERCENTILES.md`. It is a checksum of all
the `index.csv` files that were read, and the published report read those of the repeated phases too. Identical rows count once, so the
tables do not depend on it. The script prints both values. When no phase was left out, that line has to be the same as well.

- `host-<i>/phase<n>/index.csv`: one row per run, with its p50, p99 and p99.9 in nanoseconds. The tables of the reports are made from these files alone.
- `host-<i>/phase<n>/<label>/<trial>/<workload>/rep<k>.json`: the result file of one run, with its histogram. `label` is the pass
  (`aws-unpinned`, `aws-pinned`), `trial` a line of `configs/comparison/trials`. The CPU table is made from these files.
- `order-<label>-seed<n>.txt`: the order in which the runs were made. `env.txt`: commit, compiler and kernel, and in newer runs the state of the
  host in each pass but the pinned one (clock source, turbo, CPU model, governors, idle states). `tune.txt`: the state of the host before the pinned pass. `status.txt`: failed runs, if any, and how the pass ended.
- `report/PERCENTILES.md`, `report/p99-host-<i>.svg`: percentiles per cell and host. `report/VERDICTS.md`: the planned contrasts.
- `report-aa/VERDICTS.md`: the contrasts of `configs/comparison/aa.trials`, a setup against its own copy.
- `hosts_launched`: the number of hosts. `NOTE.md`: what was published and what was left out. `SHA256SUMS`: a checksum of every other file.

**The CPU table.** `results/tables/<run id>-cpu.csv`, when it is published with the run, has the CPU time, the operation count and the CPU time per operation beside every cell, made
by `scripts/latency_tables.py cpu` from the JSON files. `reproduce_tables.sh` makes it again too, or says that the run has none. It is committed
by hand, after the check below.

## Files that are committed by hand
The CPU table, a figure, and the host files and report of a throughput run (`art2-rtput-...`) do not go through the copy above. Check them with
the same rules first:

```
scripts/publish_results.sh --check <file>... --state .round2/<run id>.state --private-values <file>
```

It writes nothing, and it prints the names of the files that it checked. `--check` can be given more than once, `--private-values` only once.

- **State files.** Give `--state` once for each run that the files were made from. A run id that stands in a file, its name or its folder needs the state file of that
  run, or the check refuses. It prints the runs whose bucket names were compared, and the files that name no run: for those only you can tell that the state files are the right ones.
- **Folders.** Run it on the files where they will be committed. In a git checkout the path from its top folder is checked like the file name. For a file outside a
  checkout only the name is checked, and the output says so.
- **A PNG** cannot be read, so it passes only when the SVG of the same figure is given too (`tput_figures.py --format svg` on the same report), and when the PNG holds
  nothing but its pixels, its size and the name of the program that drew it: no other text, also not in a header, in a checksum or behind the pixels. Only a person can
  see that the two show the same.
- **An SVG** with a picture, a file, HTML or an entity definition in it is refused, here and in a `report/` folder, because no rule can read what is inside.

**One exception: the histograms of a throughput host file.** They are base64, and base64 holds every short run of capital letters by chance: one host file of T1
was refused for 20 characters in a histogram that have the shape of an AWS key. So in a file named `host-<i>.jsonl`, the fields `histogram` and `uncorrected_histogram` of a point (`points[]`) are read
as histograms and not as text. The rule for keys is not changed, and it holds everywhere else.

- The text has to be exactly what the harness writes: strict base64, the one header that `hist()` in `src/workloads.rs` gives, the right length, counts only from 1 ns to 60 s, which is all that
  `record_ns()` keeps, and nothing behind them. The
  counts are written again, and that has to give the same text.
- It has to fit its record: p50, p75, p99 and p99.9, or the uncorrected p99, are those of the histogram, and it holds no more echoes than the step had, where the record has that number.
- A file with a histogram that fails any of this is refused. An empty field, as a step that timed out has, passes.
- Its decoded bytes are searched for the private values, the bucket name and every pattern but five: IP addresses (v4 and v6), email addresses, `user@host` and bare 12-digit numbers. Those are so short
  that counts give them by chance (`b@d` is 49, 32 and 50 echoes); every T1 host file has some.
- Its base64 text is still searched for the bucket name and for each private value of 8 or more letters and digits. **What is not looked for in that text:** a shorter private value, and the patterns, an
  AWS key among them. Both stand there by chance. So a person who builds a histogram on purpose can spell one of these in its letters, and the check does not see it. The harness cannot: it writes counts.
- The same text in another field, or once more in the line, is read as text like the rest.

It takes about a minute for a host file of T1.

`.gitignore` lets `git add` take only these of `results/throughput/<run id>/`: `*.md`, `hosts_launched`, `SHA256SUMS`, `report/*.md`, `figures/c10-` to `c12-` as SVG or PNG,
and in `host-<i>/` the host file `host-<i>.jsonl`, `env.txt`, `status.txt` and `order-tput-*.txt`. The archives, logs, `.state` files and `unpacked/` that `collect` leaves there
stay out. Never use `git add -f` on them.

That list is what git would accept, not what is committed. The host files are too large for git: they go into a GitHub release, one for each run (`data-<run id>`), and the run's `NOTE.md` has their checksum
and the steps to score them again. The rest stays on a public results branch (`results-article-data` for Article 2) and is not merged into `main`.

A throughput report names each host file from its run folder on, and not by its full path. A report that was made before that has the full
path, with a user name: score the run again, and do not commit the old one.

## Base and final percentiles
`results/tables/base-final-percentiles.md` has p50, p75 and p99 of each runtime's base and final, from the search runs that
`configs/tables/base-final` names. It is descriptive: the comparison run is the source of latency claims. The raw files of the search runs are not
in this repository. Whoever has them makes the table again with the folders that hold them:

```
scripts/reproduce_tables.sh --percentiles <folder with the run folders>...
```

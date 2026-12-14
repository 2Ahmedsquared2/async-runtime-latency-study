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

Published: `host-<i>/phase<n>/` (index, status, env, tune and order files, the JSON file of each run, `.err` files that are not empty),
`report/`, `hosts_launched`, a `NOTE.md` and `SHA256SUMS`. The rest stays behind, and the script says how many files that is. Each file is
published byte for byte, and the script compares what git stored with what it read. To check a copy: `shasum -a 256 -c SHA256SUMS` in the folder.

Archives: the script opens none and publishes none. The tarballs of a run stay behind, and their files come from `unpacked/`, where each
is checked. An archive that stands among the files to publish (a zip in `report/`, say) is refused whole, whatever it holds.

## What it refuses
All of it before a file is copied. The message names the file, the line and the kind, and never shows the value.

- **In the contents or the name of a file:** an IPv4 address (the rule of `scripts/check_no_addresses.py`) or an IPv6 one, an EC2 host name,
  another internal one (`.internal`, `.local`, `.lan`, `.corp`), an AWS account id (also as `nnnn-nnnn-nnnn`),
  any ARN, an AWS resource id (instance, volume and its serial number, snapshot, image, network), a MAC address, an access key id, a private
  key or token, any email address, `user@host`, an S3 URL, the bucket name, a private value. Loopback addresses (127.x, `::1`) are allowed,
  since they name no host.
- **Files:** one that is not plain UTF-8 text (so every archive and picture), a link to a file or a folder, a name with a line break.
- **The run folder:** no `report/`, results of more than one round, a run id of another round, hosts with different commits, tarballs that do not
  match `unpacked/`, a host number above `hosts_launched`, a missing host or phase without `--incomplete`.
- **The destination:** not a git checkout, a branch whose name does not start with `results-`, staged changes, a run id that is already
  there, a commit address that is not GitHub's no-reply one, a private value in the branch name. Git settings that would change the bytes
  show only after the copy; it is then taken back, and nothing is committed.

**After the commit** the script reads it back: every file byte for byte, the message, the author, and that it is the only new commit. Hooks of
the destination run as usual, and one that added or changed something makes the script stop with `STOPPED` and a non-zero exit. That commit
stays where it is, so that a person can look at it. Do not push it.

It does not see a private word that is not in the values file, or an encoded value that is not there either. Of the ones in the file it misses
a value broken over two lines (long base64 often is), encoded twice, compressed, or in an encoding not named above. The author's name and
no-reply address are public and are not compared with the values.

In a JSON, CSV or SVG file a bare number of 12 digits passes, because measured counts look the same; with a label, in quotes, in an ARN or
in any other file it is refused. That is why a person reads the commit.

## After a refusal
Copy the run folder (keep its name, which is the run id), fix the file in the copy under `unpacked/` or `report/`, and publish the copy.
The collected folder stays as it was. Say in the pull request of the results which file was changed and why: that file is no longer raw.
Never loosen a rule to get a file through.

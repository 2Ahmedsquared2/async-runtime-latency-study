# Publishing a collected run

The raw files of a run go to a public branch. A collected folder can hold private values (the bucket name, instance ids, addresses),
and a value that was public once cannot be taken back. `scripts/publish_results.sh` checks every file first, then copies them into a
checkout of the results branch and makes one local commit. It sends nothing.

## The second run, rounds 1 and 2
Both rounds go to the branch `results-second-run`, one commit per round. Make it once, from the head of `a2-launch`, in a checkout of
its own (the folder that `collect` wrote to does not work: the run is already there):

```
git worktree add -b results-second-run ../results-second-run origin/a2-launch
```

Then, for each round, after `round2_launch.sh collect` and `round2_all.sh` (which writes the report), from the checkout that has both:

```
scripts/publish_results.sh results/round1/<round 1 run id> ../results-second-run --state .round2/<round 1 run id>.state
scripts/publish_results.sh results/round2/<round 2 run id> ../results-second-run --state .round2/<round 2 run id>.state
```

A person reads each commit (`git -C ../results-second-run show`) and then pushes the branch. No script and no agent does that step.

- `--state` is the file that `launch` wrote. The script reads the bucket name from it, to look for it in the files. Without that file, give
  `--no-bucket-check "<reason>"`; the reason goes into `NOTE.md`.
- `--incomplete` is for a run with a missing host or phase. `NOTE.md` then says so and names the host, and what was uploaded of
  it (`partial-host-<i>/`, without tarballs) is published too.

Published: `host-<i>/phase<n>/` (index, status, env, tune and order files, the JSON file of each run, `.err` files that are not empty),
`report/`, `hosts_launched` and a `NOTE.md`. The rest stays behind, and the script says how many files that is.

## What it refuses
All of it before a file is copied. The message names the file, the line and the kind, and never shows the value.

- **In the contents or the name of a file:** an IPv4 address (the rule of `scripts/check_no_addresses.py`) or an IPv6 one, an EC2 host name,
  an AWS account id, any ARN, an AWS resource id (instance, volume, image, network), an access key id, any email address, an S3 URL,
  the bucket name. Loopback addresses (127.x, `::1`) are allowed, since they name no host.
- **Files:** one that is not plain UTF-8 text, or a link.
- **The run folder:** no `report/`, results of more than one round, a run id of another round, hosts with different commits, tarballs that do not
  match `unpacked/`, a missing host or phase without `--incomplete`.
- **The destination:** not a git checkout, a branch whose name does not start with `results-`, staged changes, a run id that is already
  there, a commit address that is not GitHub's no-reply one.

It does not see a value that is encoded, for example in base64, and it cannot know other private words. That is why a person reads the commit.

## After a refusal
Copy the run folder (keep its name, which is the run id), fix the file in the copy under `unpacked/` or `report/`, and publish the copy.
The collected folder stays as it was. Never loosen a rule to get a file through.
